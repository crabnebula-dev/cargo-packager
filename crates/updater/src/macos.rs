// SPDX-License-Identifier: Apache-2.0 OR MIT

use flate2::read::GzDecoder;
use std::{
    ffi::CString,
    fs, io,
    os::unix::{ffi::OsStrExt, fs::PermissionsExt},
    path::{Component, Path, PathBuf},
};

pub(super) fn install(
    destination: &Path,
    bytes: &[u8],
    max_unpacked_bytes: u64,
    check: impl FnOnce(&Path) -> io::Result<()>,
) -> io::Result<()> {
    if !destination.symlink_metadata()?.is_dir() || !is_app(destination) {
        return Err(invalid("expected an installed .app directory"));
    }
    let parent = destination
        .parent()
        .ok_or_else(|| invalid("missing application parent"))?;
    // The kernel can only exchange paths on the same filesystem. Staging beside the
    // destination also detects insufficient permissions before changing the old app.
    let stage = tempfile::Builder::new()
        .prefix(".packager-")
        .tempdir_in(parent)?;
    let replacement = unpack(bytes, stage.path(), max_unpacked_bytes)?;
    check(&replacement)?;
    // Refresh the bundle's modification time for Launch Services.
    if let Ok(bundle) = fs::File::open(&replacement) {
        let _ = bundle.set_modified(std::time::SystemTime::now());
    }
    // On success the temporary directory owns the previous app. On failure it
    // still owns the candidate. In either case the installed path stays valid.
    exchange(destination, &replacement)
}

fn is_app(path: &Path) -> bool {
    path.extension().is_some_and(|ext| ext == "app")
}

fn invalid(message: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message)
}

fn unpack(bytes: &[u8], stage: &Path, mut remaining: u64) -> io::Result<PathBuf> {
    let mut archive = tar::Archive::new(GzDecoder::new(bytes));
    let mut bundle = None;
    let mut links = Vec::new();
    let mut directories = Vec::new();
    for entry in archive.entries()? {
        let mut entry = entry?;
        remaining = remaining
            .checked_sub(entry.size())
            .ok_or_else(|| invalid("unpacked update exceeds the size limit"))?;
        let path = entry.path()?.into_owned();
        let mut components = path.components();
        let Some(Component::Normal(first)) = components.next() else {
            return Err(invalid("expected a relative bundle path"));
        };
        if !is_app(Path::new(first)) || !components.all(|c| matches!(c, Component::Normal(_))) {
            return Err(invalid("invalid bundle path"));
        }
        let root = bundle.get_or_insert_with(|| stage.join(first));
        if root.file_name() != Some(first) {
            return Err(invalid("expected a single application bundle"));
        }

        let kind = entry.header().entry_type();
        if path == Path::new(first) && !kind.is_dir() {
            return Err(invalid("bundle root must be a directory"));
        }
        if kind.is_dir() {
            // As in tar::Archive::unpack, apply restrictive directory permissions
            // only after their children have been extracted.
            directories.push(entry);
            continue;
        }
        if kind.is_symlink() {
            let link = entry
                .link_name()?
                .ok_or_else(|| invalid("missing link target"))?;
            // A link that leaves the bundle and re-enters under its archive name
            // would change meaning when installed under a different name.
            let mut depth = path.components().count() - 2; // exclude root and link itself
            for component in link.components() {
                match component {
                    Component::Normal(_) => depth += 1,
                    Component::CurDir => {}
                    Component::ParentDir if depth > 0 => depth -= 1,
                    _ => return Err(invalid("link escapes the bundle")),
                }
            }
            links.push(stage.join(&path));
        } else if kind.is_hard_link() {
            let target = entry
                .link_name()?
                .ok_or_else(|| invalid("missing link target"))?;
            if !target.starts_with(first)
                || !target
                    .components()
                    .all(|c| matches!(c, Component::Normal(_)))
            {
                return Err(invalid("invalid hard link target"));
            }
        } else if !kind.is_file() {
            return Err(invalid("unsupported bundle entry"));
        }
        if !entry.unpack_in(stage)? {
            return Err(invalid("entry escapes staging directory"));
        }
    }
    directories.sort_by(|a, b| b.path_bytes().cmp(&a.path_bytes()));
    for mut dir in directories {
        if !dir.unpack_in(stage)? {
            return Err(invalid("directory escapes staging directory"));
        }
    }
    let bundle = bundle.ok_or_else(|| invalid("empty bundle archive"))?;
    // Framework symlinks may refer to later entries. Resolve the full chains now.
    let root = bundle.canonicalize()?;
    for link in links {
        if !link.canonicalize()?.starts_with(&root) {
            return Err(invalid("link escapes the bundle"));
        }
    }
    validate_executable(&bundle)?;
    Ok(bundle)
}

fn validate_executable(bundle: &Path) -> io::Result<()> {
    let contents = bundle.join("Contents");
    let info = plist::Value::from_file(contents.join("Info.plist"))
        .map_err(|_| invalid("missing or invalid Info.plist"))?;
    let name = info
        .as_dictionary()
        .and_then(|dict| dict.get("CFBundleExecutable"))
        .and_then(plist::Value::as_string)
        .filter(|name| Path::new(name).file_name() == Some(std::ffi::OsStr::new(name)))
        .ok_or_else(|| invalid("expected a file name in CFBundleExecutable"))?;
    let binary = fs::metadata(contents.join("MacOS").join(name))?;
    if !binary.is_file() || binary.len() == 0 || binary.permissions().mode() & 0o111 == 0 {
        return Err(invalid("missing or unusable bundle executable"));
    }
    Ok(())
}

fn exchange(installed: &Path, staged: &Path) -> io::Result<()> {
    let installed = CString::new(installed.as_os_str().as_bytes())?;
    let staged = CString::new(staged.as_os_str().as_bytes())?;
    // SAFETY: Both pointers refer to NUL-terminated paths alive for this call.
    if unsafe { libc::renamex_np(installed.as_ptr(), staged.as_ptr(), libc::RENAME_SWAP) } != 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use flate2::{write::GzEncoder, Compression};
    use std::fs;

    const LIMIT: u64 = 4096;

    fn archive(link: &str) -> Vec<u8> {
        archive_with(link, "test", Some(0o755), 0o755)
    }

    fn archive_with(link: &str, executable: &str, mode: Option<u32>, dir_mode: u32) -> Vec<u8> {
        let root = tempfile::tempdir().unwrap();
        let bundle = root.path().join("New.app");
        fs::create_dir_all(bundle.join("Contents/MacOS")).unwrap();
        fs::write(
            bundle.join("Contents/Info.plist"),
            format!(r#"<?xml version="1.0"?><plist version="1.0"><dict><key>CFBundleExecutable</key><string>{executable}</string></dict></plist>"#),
        ).unwrap();
        if let Some(mode) = mode {
            let binary = bundle.join("Contents/MacOS/test");
            fs::write(&binary, b"new").unwrap();
            fs::set_permissions(binary, fs::Permissions::from_mode(mode)).unwrap();
        }
        std::os::unix::fs::symlink(link, bundle.join("Contents/link")).unwrap();
        let mut builder = tar::Builder::new(GzEncoder::new(Vec::new(), Compression::fast()));
        builder.follow_symlinks(false);
        let dir = bundle.join("Contents/MacOS");
        fs::set_permissions(&dir, fs::Permissions::from_mode(dir_mode)).unwrap();
        builder.append_dir_all("New.app", bundle).unwrap();
        fs::set_permissions(dir, fs::Permissions::from_mode(0o755)).unwrap();
        builder.into_inner().unwrap().finish().unwrap()
    }

    fn installed() -> (tempfile::TempDir, PathBuf) {
        let root = tempfile::tempdir().unwrap();
        let bundle = root.path().join("Installed App.app");
        fs::create_dir(&bundle).unwrap();
        fs::write(bundle.join("original"), b"old").unwrap();
        (root, bundle)
    }

    #[test]
    fn validates_before_exchange_and_keeps_internal_links() {
        let (root, app) = installed();
        install(&app, &archive("../Contents/MacOS/test"), LIMIT, |staged| {
            assert_eq!(fs::read(app.join("original"))?, b"old");
            assert_eq!(fs::read(staged.join("Contents/link"))?, b"new");
            Ok(())
        })
        .unwrap();
        assert_eq!(fs::read(app.join("Contents/link")).unwrap(), b"new");
        assert!(!app.join("original").exists());
        assert_eq!(fs::read_dir(root.path()).unwrap().count(), 1);
    }

    #[test]
    fn rejection_and_malformed_input_leave_the_installed_app_in_place() {
        let (root, app) = installed();
        let bytes = archive("Info.plist");
        let err = install(&app, &bytes, LIMIT, |_| {
            Err(io::Error::other("unexpected bundle"))
        })
        .unwrap_err();
        assert_eq!(err.to_string(), "unexpected bundle");
        for (archive, limit) in [
            (bytes, 2),
            (archive("../../outside"), LIMIT),
            (archive("../../New.app/Contents/Info.plist"), LIMIT),
            (archive("/Applications"), LIMIT),
            (vec![], LIMIT),
        ] {
            assert!(install(&app, &archive, limit, |_| panic!("invalid bundle")).is_err());
        }
        assert_eq!(fs::read(app.join("original")).unwrap(), b"old");
        assert_eq!(fs::read_dir(root.path()).unwrap().count(), 1);
    }

    #[test]
    fn missing_or_unusable_executables_never_replace_the_installed_app() {
        let (_root, app) = installed();
        for (name, mode) in [
            ("test", None),
            ("test", Some(0o644)),
            ("../MacOS/test", Some(0o755)),
        ] {
            let bytes = archive_with("Info.plist", name, mode, 0o755);
            assert!(install(&app, &bytes, LIMIT, |_| Ok(())).is_err());
            assert_eq!(fs::read(app.join("original")).unwrap(), b"old");
        }
    }

    #[test]
    fn defers_read_only_directory_modes_until_children_are_extracted() {
        let bytes = archive_with("Info.plist", "test", Some(0o755), 0o555);
        let (_root, app) = installed();
        install(&app, &bytes, LIMIT, |_| Ok(())).unwrap();
        let directory = app.join("Contents/MacOS");
        let mode = directory.metadata().unwrap().permissions().mode();
        fs::set_permissions(directory, fs::Permissions::from_mode(0o755)).unwrap();
        assert_eq!(mode & 0o777, 0o555);
    }

    #[test]
    fn rejects_a_symlink_destination_and_never_removes_the_old_app_on_swap_failure() {
        let (root, app) = installed();
        let link = root.path().join("Link.app");
        std::os::unix::fs::symlink(&app, &link).unwrap();
        assert!(install(&link, &archive("Info.plist"), LIMIT, |_| Ok(())).is_err());
        assert!(exchange(&app, &root.path().join("Missing.app")).is_err());
        assert!(link.is_symlink());
        assert_eq!(fs::read(app.join("original")).unwrap(), b"old");
    }
}
