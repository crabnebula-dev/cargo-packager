// Copyright 2024-2024 CrabNebula Ltd.
// SPDX-License-Identifier: Apache-2.0
// SPDX-License-Identifier: MIT

use super::deb;
use crate::{config::Config, package::Context, util, Error};
use base16ct::HexDisplay;
use digest_io::IoWrapper;
use heck::AsKebabCase;
use sha2::{Digest, Sha512};
use std::{
    fs::{self, File},
    io::{self, Write},
    path::{Path, PathBuf},
};

#[tracing::instrument(level = "trace", skip(ctx))]
pub(crate) fn package(ctx: &Context) -> crate::Result<Vec<PathBuf>> {
    let Context {
        config,
        intermediates_path,
        ..
    } = ctx;

    let arch = match config.target_arch()? {
        "x86" => "i386",
        "arm" => "armhf",
        other => other,
    };

    let intermediates_path = intermediates_path.join("pacman");
    util::create_clean_dir(&intermediates_path)?;

    let package_base_name = format!("{}_{}_{}", config.product_name, config.version, arch);
    let package_name = format!("{package_base_name}.tar.gz");

    let pkg_dir = intermediates_path.join(&package_base_name);
    let data_dir = pkg_dir.join("data");
    let pkg_path = config.out_dir().join(&package_name);
    let pkgbuild_path = pkg_path.with_file_name("PKGBUILD");

    tracing::info!("Packaging {} ({})", package_name, pkg_path.display());

    tracing::debug!("Generating data");
    let _ = deb::generate_data(config, &data_dir)?;

    tracing::debug!("Copying files specified in `pacman.files`");
    if let Some(files) = config.pacman().and_then(|d| d.files.as_ref()) {
        deb::copy_custom_files(files, &data_dir)?;
    }

    // Apply tar/gzip to create the final package file.
    tracing::debug!("Creating package archive using tar and gzip");
    let data_tar_gz_path = deb::tar_and_gzip_dir(pkg_dir)?;
    fs::copy(&data_tar_gz_path, &pkg_path)
        .map_err(|e| Error::CopyFile(data_tar_gz_path, pkg_path.clone(), e))?;

    tracing::info!("Generating PKGBUILD: {}", pkgbuild_path.display());
    generate_pkgbuild_file(config, arch, pkgbuild_path.as_path(), pkg_path.as_path())?;

    Ok(vec![pkg_path])
}

/// Converts a version into a valid pacman `pkgver`, which cannot contain hyphens.
///
/// `vercmp` only sorts a pre-release before its final release when the letters
/// follow the version without a separator (`1.0.0beta.1` < `1.0.0` < `1.0.0_beta.1`).
/// A numeric pre-release can't be joined that way (`1.0.0-1` would become `1.0.01`),
/// so it is written as `1.0.0_1` and still sorts after the final release.
fn pacman_version(version: &str) -> String {
    match semver::Version::parse(version) {
        Ok(v) if v.pre.starts_with(|c: char| c.is_ascii_alphabetic()) => {
            let mut pkgver = format!(
                "{}.{}.{}{}",
                v.major,
                v.minor,
                v.patch,
                v.pre.as_str().replace('-', ".")
            );
            if !v.build.is_empty() {
                pkgver.push('+');
                pkgver.push_str(&v.build.as_str().replace('-', "_"));
            }
            pkgver
        }
        _ => version.replace('-', "_"),
    }
}

/// Generates the pacman PKGBUILD file.
/// For more information about the format of this file, see
/// <https://wiki.archlinux.org/title/PKGBUILD>
fn generate_pkgbuild_file(
    config: &Config,
    arch: &str,
    dest_dir: &Path,
    package_path: &Path,
) -> crate::Result<()> {
    let pkgbuild_path = dest_dir.with_file_name("PKGBUILD");
    let mut file = util::create_file(&pkgbuild_path)?;

    if let Some(authors) = &config.authors {
        writeln!(file, "# Maintainer: {}", authors.join(", "))?;
    }
    writeln!(file, "pkgname={}", AsKebabCase(&config.product_name))?;
    writeln!(file, "pkgver={}", pacman_version(&config.version))?;
    writeln!(file, "pkgrel=1")?;
    writeln!(file, "epoch=")?;
    writeln!(
        file,
        "pkgdesc=\"{}\"",
        config.description.as_deref().unwrap_or("")
    )?;
    writeln!(file, "arch=('{arch}')")?;

    if let Some(homepage) = &config.homepage {
        writeln!(file, "url=\"{homepage}\"")?;
    }

    let dependencies = config
        .pacman()
        .and_then(|d| d.depends.as_ref())
        .map_or_else(|| Ok(Vec::new()), |d| d.to_list())?;
    writeln!(file, "depends=({})", format_pkgbuild_array(&dependencies))?;

    let provides = config
        .pacman()
        .and_then(|d| d.provides.clone())
        .unwrap_or_default();
    writeln!(file, "provides=({})", format_pkgbuild_array(&provides))?;

    let conflicts = config
        .pacman()
        .and_then(|d| d.conflicts.clone())
        .unwrap_or_default();
    writeln!(file, "conflicts=({})", format_pkgbuild_array(&conflicts))?;

    let replaces = config
        .pacman()
        .and_then(|d| d.replaces.clone())
        .unwrap_or_default();
    writeln!(file, "replaces=({})", format_pkgbuild_array(&replaces))?;

    writeln!(file, "options=(!lto)")?;
    let source = config
        .pacman()
        .and_then(|d| d.source.clone())
        .unwrap_or_default();

    if source.is_empty() {
        writeln!(file, "source=({:?})", package_path.file_name().unwrap())?;
    } else {
        writeln!(file, "source=({})", source.join(" \n"))?;
    }

    // Generate SHA512 sum of the package
    let mut sha_file =
        File::open(package_path).map_err(|e| Error::IoWithPath(package_path.to_path_buf(), e))?;
    let mut sha512 = IoWrapper(Sha512::new());
    io::copy(&mut sha_file, &mut sha512)?;
    let sha_hash = HexDisplay(&sha512.0.finalize());

    writeln!(file, "sha512sums=(\"{sha_hash:x}\")")?;
    writeln!(
        file,
        "package() {{\n\tcp -a \"${{srcdir}}\"/data/. \"${{pkgdir}}\"/\n}}"
    )?;

    file.flush()?;
    Ok(())
}

/// Quotes a value as a literal bash string, matching tauri-bundler's `quote`.
fn quote(value: &str) -> String {
    format!("'{}'", value.replace('\'', r"'\''"))
}

fn format_pkgbuild_array(items: &[String]) -> String {
    items
        .iter()
        .map(|item| quote(item))
        .collect::<Vec<_>>()
        .join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{Binary, Dependencies, PacmanConfig};
    use std::os::unix::fs::symlink;
    use std::process::Command;

    #[test]
    fn generate_pkgbuild_quotes_versioned_array_entries() {
        let dir = tempfile::tempdir().unwrap();
        let pkg_path = dir.path().join("my-app_1.0.0_x86_64.tar.gz");
        fs::write(&pkg_path, b"dummy archive").unwrap();
        let pkgbuild_path = dir.path().join("PKGBUILD");

        let mut config = Config::default();
        config.product_name = "My App".into();
        config.version = "1.0.0".into();
        config.pacman = Some(PacmanConfig {
            depends: Some(Dependencies::List(vec![
                "glibc>=2.38".into(),
                "zlib".into(),
            ])),
            provides: Some(vec!["my-app=1.0".into()]),
            conflicts: Some(vec!["my-app-old<2.0".into()]),
            replaces: Some(vec!["legacy-app<=1.0".into()]),
            ..Default::default()
        });

        generate_pkgbuild_file(&config, "x86_64", &pkgbuild_path, &pkg_path).unwrap();

        let content = fs::read_to_string(&pkgbuild_path).unwrap();
        assert!(
            content.contains("depends=('glibc>=2.38' 'zlib')"),
            "unexpected depends in PKGBUILD:\n{content}"
        );
        assert!(
            content.contains("provides=('my-app=1.0')"),
            "unexpected provides in PKGBUILD:\n{content}"
        );
        assert!(
            content.contains("conflicts=('my-app-old<2.0')"),
            "unexpected conflicts in PKGBUILD:\n{content}"
        );
        assert!(
            content.contains("replaces=('legacy-app<=1.0')"),
            "unexpected replaces in PKGBUILD:\n{content}"
        );

        let status = Command::new("bash")
            .arg("-n")
            .arg(&pkgbuild_path)
            .status()
            .unwrap();
        assert!(status.success(), "bash -n failed on PKGBUILD:\n{content}");
    }

    #[test]
    fn generate_pkgbuild_prerelease_pkgver() {
        let dir = tempfile::tempdir().unwrap();
        let pkg_path = dir.path().join("my-app_1.0.0_x86_64.tar.gz");
        fs::write(&pkg_path, b"dummy archive").unwrap();
        let pkgbuild_path = dir.path().join("PKGBUILD");

        for (version, expected) in [
            ("1.0.0", "1.0.0"),
            ("1.0.0-beta.1", "1.0.0beta.1"),
            ("1.0.0-rc-1", "1.0.0rc.1"),
            ("1.0.0-rc.1+build-5", "1.0.0rc.1+build_5"),
            ("1.0.0+build-5", "1.0.0+build_5"),
            ("1.0.0-1", "1.0.0_1"),
            ("not-semver", "not_semver"),
        ] {
            let mut config = Config::default();
            config.product_name = "My App".into();
            config.version = version.into();

            generate_pkgbuild_file(&config, "x86_64", &pkgbuild_path, &pkg_path).unwrap();

            let content = fs::read_to_string(&pkgbuild_path).unwrap();
            assert!(
                content.lines().any(|l| l == format!("pkgver={expected}")),
                "expected pkgver={expected} for {version}:\n{content}"
            );
        }
    }

    #[test]
    fn generate_pkgbuild_empty_arrays() {
        let dir = tempfile::tempdir().unwrap();
        let pkg_path = dir.path().join("my-app_1.0.0_x86_64.tar.gz");
        fs::write(&pkg_path, b"dummy archive").unwrap();
        let pkgbuild_path = dir.path().join("PKGBUILD");

        let mut config = Config::default();
        config.product_name = "My App".into();
        config.version = "1.0.0".into();

        generate_pkgbuild_file(&config, "x86_64", &pkgbuild_path, &pkg_path).unwrap();

        let content = fs::read_to_string(&pkgbuild_path).unwrap();
        assert!(content.contains("depends=()"));
        assert!(content.contains("provides=()"));
        assert!(content.contains("conflicts=()"));
        assert!(content.contains("replaces=()"));
    }

    #[test]
    fn generate_pkgbuild_quotes_every_array_entry() {
        let dir = tempfile::tempdir().unwrap();
        let pkg_path = dir.path().join("my-app_1.0.0_x86_64.tar.gz");
        fs::write(&pkg_path, b"dummy archive").unwrap();
        let pkgbuild_path = dir.path().join("PKGBUILD");

        let mut config = Config::default();
        config.product_name = "My App".into();
        config.version = "1.0.0".into();
        config.pacman = Some(PacmanConfig {
            depends: Some(Dependencies::List(vec![
                "'glibc>=2.38'".into(),
                "\"openssl>=3.0\"".into(),
                "zlib>=1.2".into(),
                "it's".into(),
            ])),
            ..Default::default()
        });

        generate_pkgbuild_file(&config, "x86_64", &pkgbuild_path, &pkg_path).unwrap();

        let content = fs::read_to_string(&pkgbuild_path).unwrap();
        assert!(
            content.contains(
                "depends=(''\\''glibc>=2.38'\\''' '\"openssl>=3.0\"' 'zlib>=1.2' 'it'\\''s')"
            ),
            "unexpected depends in PKGBUILD:\n{content}"
        );

        let status = Command::new("bash")
            .arg("-n")
            .arg(&pkgbuild_path)
            .status()
            .unwrap();
        assert!(status.success(), "bash -n failed on PKGBUILD:\n{content}");

        let output = Command::new("bash")
            .arg("-c")
            .arg("source \"$1\" && printf '%s\\n' \"${depends[@]}\"")
            .arg("_")
            .arg(&pkgbuild_path)
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "bash source failed:\n{}",
            String::from_utf8_lossy(&output.stderr)
        );
        let parsed: Vec<&str> = std::str::from_utf8(&output.stdout)
            .unwrap()
            .lines()
            .collect();
        assert_eq!(
            parsed,
            vec!["'glibc>=2.38'", "\"openssl>=3.0\"", "zlib>=1.2", "it's"]
        );
    }

    #[test]
    fn generate_pkgbuild_copies_only_data_dir() {
        let dir = tempfile::tempdir().unwrap();
        let pkg_path = dir.path().join("my-app_1.0.0_x86_64.tar.gz");
        fs::write(&pkg_path, b"dummy archive").unwrap();
        let pkgbuild_path = dir.path().join("PKGBUILD");

        let mut config = Config::default();
        config.product_name = "My App".into();
        config.version = "1.0.0".into();

        generate_pkgbuild_file(&config, "x86_64", &pkgbuild_path, &pkg_path).unwrap();

        let srcdir = dir.path().join("src");
        let pkgdir = dir.path().join("pkg");
        fs::create_dir_all(srcdir.join("data/usr/bin")).unwrap();
        fs::create_dir_all(&pkgdir).unwrap();
        fs::write(srcdir.join("data/usr/bin/my-app"), b"bin").unwrap();
        symlink("my-app", srcdir.join("data/usr/bin/my-app-link")).unwrap();
        symlink(&pkg_path, srcdir.join("my-app_1.0.0_x86_64.tar.gz")).unwrap();

        let status = Command::new("bash")
            .arg("-c")
            .arg("set -euo pipefail; source \"$1\"; package")
            .arg("_")
            .arg(&pkgbuild_path)
            .env("srcdir", &srcdir)
            .env("pkgdir", &pkgdir)
            .status()
            .unwrap();
        assert!(status.success());

        assert!(pkgdir.join("usr/bin/my-app").is_file());
        assert!(pkgdir
            .join("usr/bin/my-app-link")
            .symlink_metadata()
            .unwrap()
            .file_type()
            .is_symlink());
        assert!(!pkgdir.join("my-app_1.0.0_x86_64.tar.gz").exists());
    }

    #[test]
    fn package_archive_installs_through_generated_pkgbuild() {
        let dir = tempfile::tempdir().unwrap();
        let bin_path = dir.path().join("my-app");
        fs::write(&bin_path, b"bin").unwrap();
        let conf_path = dir.path().join("app.conf");
        fs::write(&conf_path, b"conf").unwrap();
        let out_dir = dir.path().join("out");

        let mut config = Config::default();
        config.product_name = "My App".into();
        config.version = "1.0.0".into();
        config.binaries = vec![Binary::new(&bin_path).main(true)];
        config.out_dir = out_dir.clone();
        config.pacman = Some(PacmanConfig::new().files([(
            conf_path.display().to_string(),
            "/etc/my-app/app.conf".to_string(),
        )]));

        let ctx = Context {
            config,
            intermediates_path: out_dir.join(".cargo-packager"),
            tools_path: dir.path().join("tools"),
        };
        let packages = package(&ctx).unwrap();
        let [archive_path] = packages.as_slice() else {
            panic!("expected a single package, got {packages:?}");
        };

        let open_archive = || {
            tar::Archive::new(flate2::read::GzDecoder::new(
                File::open(archive_path).unwrap(),
            ))
        };
        for entry in open_archive().entries().unwrap() {
            let path = entry.unwrap().path().unwrap().into_owned();
            assert!(
                path.starts_with("data"),
                "{} is outside of data/",
                path.display()
            );
        }

        // Mimic makepkg, which links the source archive in `$srcdir` and extracts it there.
        let srcdir = dir.path().join("src");
        let pkgdir = dir.path().join("pkg");
        fs::create_dir_all(&srcdir).unwrap();
        fs::create_dir_all(&pkgdir).unwrap();
        symlink(archive_path, srcdir.join(archive_path.file_name().unwrap())).unwrap();
        open_archive().unpack(&srcdir).unwrap();

        let status = Command::new("bash")
            .arg("-c")
            .arg("set -euo pipefail; source \"$1\"; package")
            .arg("_")
            .arg(archive_path.with_file_name("PKGBUILD"))
            .env("srcdir", &srcdir)
            .env("pkgdir", &pkgdir)
            .status()
            .unwrap();
        assert!(status.success());

        assert_eq!(fs::read(pkgdir.join("usr/bin/my-app")).unwrap(), b"bin");
        assert_eq!(
            fs::read(pkgdir.join("etc/my-app/app.conf")).unwrap(),
            b"conf"
        );
        let mut root_entries: Vec<_> = fs::read_dir(&pkgdir)
            .unwrap()
            .map(|entry| entry.unwrap().file_name())
            .collect();
        root_entries.sort();
        assert_eq!(root_entries, ["etc", "usr"]);
    }
}
