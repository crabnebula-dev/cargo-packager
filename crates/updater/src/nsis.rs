// SPDX-License-Identifier: Apache-2.0 OR MIT

use crate::{Result, WindowsConfig};
use std::{
    io::{self, Write},
    os::windows::ffi::OsStrExt,
    path::{Path, PathBuf},
};
use windows_sys::Win32::UI::{
    Shell::{ShellExecuteExW, SEE_MASK_FLAG_NO_UI, SEE_MASK_NOASYNC, SHELLEXECUTEINFOW},
    WindowsAndMessaging::SW_SHOWNORMAL,
};

pub(super) fn launch(
    config: Option<&WindowsConfig>,
    bytes: &[u8],
    destination: Option<&Path>,
) -> Result<()> {
    let args = parameters(config.unwrap_or(&WindowsConfig::default()))?;
    let installer = stage(bytes, destination)?;
    if let Err(err) = execute(&installer, &args) {
        let _ = std::fs::remove_file(&installer);
        return Err(err.into());
    }
    Ok(())
}

fn invalid(message: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidInput, message)
}

// NSIS parses the command line itself. GetOptions needs the switch outside
// quotes, and /D= consumes the entire remaining command line without quotes.
// https://nsis.sourceforge.io/Docs/Chapter3.html
fn parameters(config: &WindowsConfig) -> io::Result<String> {
    let mode = config.install_mode.clone().unwrap_or_default();
    let mut args: Vec<String> = mode.nsis_args().iter().map(|s| s.to_string()).collect();
    let mut directory = None;
    for arg in config.installer_args.iter().flatten() {
        if arg.contains('"') || arg.contains(char::is_control) {
            return Err(invalid(
                "NSIS arguments cannot contain quotes or control characters",
            ));
        }
        match arg.split_once('=') {
            Some(("/D", path)) => {
                if directory.is_some() || !Path::new(path).is_absolute() {
                    return Err(invalid("expected one absolute NSIS installation directory"));
                }
                directory = Some(arg.clone());
            }
            // FileFunc.nsh GetOptions treats / as a delimiter and both single
            // quotes and backticks as quote markers outside double quotes.
            Some((switch, value))
                if switch.starts_with('/')
                    && !switch.contains(' ')
                    && value.contains([' ', '/', '\'', '`']) =>
            {
                args.push(format!(r#"{switch}="{value}""#));
            }
            _ if arg.is_empty() || arg.contains(' ') => args.push(format!(r#""{arg}""#)),
            _ => args.push(arg.clone()),
        }
    }
    args.extend(directory);
    Ok(args.join(" "))
}

fn stage(bytes: &[u8], destination: Option<&Path>) -> Result<PathBuf> {
    let mut builder = tempfile::Builder::new();
    builder.suffix(".exe");
    let mut installer = match destination {
        Some(path) => {
            if !path.is_absolute()
                || !path
                    .extension()
                    .is_some_and(|e| e.eq_ignore_ascii_case("exe"))
            {
                return Err(invalid("expected an absolute .exe path").into());
            }
            builder.tempfile_in(
                path.parent()
                    .ok_or_else(|| invalid("missing installer parent"))?,
            )?
        }
        None => builder.tempfile()?,
    };
    installer.write_all(bytes)?;
    if let Some(path) = destination {
        installer.as_file().sync_all()?;
        installer.persist_noclobber(path)?;
        Ok(path.to_owned())
    } else {
        let (_, path) = installer.keep()?;
        Ok(path)
    }
}

fn execute(path: &Path, args: &str) -> io::Result<()> {
    // Keep the executable and parameters separate. Windows handles installers
    // that request elevation, and no command interpreter processes the arguments.
    let file: Vec<u16> = path.as_os_str().encode_wide().chain([0]).collect();
    let parameters: Vec<u16> = args.encode_utf16().chain([0]).collect();
    let mut info = SHELLEXECUTEINFOW {
        cbSize: std::mem::size_of::<SHELLEXECUTEINFOW>() as u32,
        // The default install path exits immediately after a successful launch.
        fMask: SEE_MASK_NOASYNC | SEE_MASK_FLAG_NO_UI,
        lpVerb: windows_sys::w!("open"),
        lpFile: file.as_ptr(),
        lpParameters: parameters.as_ptr(),
        nShow: SW_SHOWNORMAL,
        ..Default::default()
    };
    // SAFETY: The structure has the required size and both NUL-terminated
    // UTF-16 buffers remain valid until the synchronous launch returns.
    if unsafe { ShellExecuteExW(&mut info) } == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::WindowsUpdateInstallMode;
    use std::fs;

    fn config(args: &[&str]) -> WindowsConfig {
        WindowsConfig {
            install_mode: Some(WindowsUpdateInstallMode::Quiet),
            installer_args: Some(args.iter().map(|s| s.to_string()).collect()),
        }
    }

    #[test]
    fn keeps_values_together_and_places_the_unquoted_directory_last() {
        let options = config(&[
            r"/D=C:\Program Files\App Name",
            "/PID=42",
            r"/LOG-FILE=C:\My Logs\R&D $1, today's.log",
        ]);
        assert_eq!(
            parameters(&options).unwrap(),
            r#"/S /R /PID=42 /LOG-FILE="C:\My Logs\R&D $1, today's.log" /D=C:\Program Files\App Name"#
        );
        assert_eq!(parameters(&WindowsConfig::default()).unwrap(), "/P /R");
    }

    #[test]
    fn get_options_preserves_delimiters_and_the_following_switch() {
        let options = config(&[
            r"/OUT=C:\O'Neil\log.txt",
            "/PID=42",
            "/URL=https://example.org/a/b",
            "/LABEL=a`b",
        ]);
        assert_eq!(
            parameters(&options).unwrap(),
            r#"/S /R /OUT="C:\O'Neil\log.txt" /PID=42 /URL="https://example.org/a/b" /LABEL="a`b""#
        );
    }

    #[test]
    fn refuses_ambiguous_arguments() {
        for args in [
            vec!["/D="],
            vec!["/D=relative"],
            vec![r"/D=C:\One", r"/D=C:\Two"],
            vec!["/D=C:\\app\" /S"],
            vec!["/LOG=one\n/S"],
            vec!["/LOG=\"two\""],
        ] {
            assert!(parameters(&config(&args)).is_err(), "{args:?}");
        }
    }

    #[test]
    fn named_installer_never_overwrites_an_existing_file() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("Installer Name.exe");
        assert_eq!(stage(b"first", Some(&path)).unwrap(), path);
        assert!(stage(b"next", Some(&path)).is_err());
        assert_eq!(fs::read(&path).unwrap(), b"first");
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
        assert!(stage(b"data", Some(Path::new("relative.exe"))).is_err());
        assert!(stage(b"data", Some(&dir.path().join("wrong.bat"))).is_err());
    }
}
