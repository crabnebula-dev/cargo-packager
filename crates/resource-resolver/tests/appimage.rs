// Copyright 2023-2023 CrabNebula Ltd.
// SPDX-License-Identifier: Apache-2.0
// SPDX-License-Identifier: MIT

#![cfg(target_os = "linux")]

use std::{fs, path::Path, process::Command};

use cargo_packager_resource_resolver::{resources_dir, PackageFormat};

/// Runs this test binary from `$TMPDIR/<dir>`, like the AppImage runtime does,
/// and returns whether `resources_dir` succeeded there.
fn resolves_from(tmpdir: &Path, dir: &str) -> bool {
    let appdir = tmpdir.join(dir);
    let exe = appdir.join("app");
    fs::create_dir_all(&appdir).unwrap();
    fs::hard_link(std::env::current_exe().unwrap(), &exe).unwrap();

    let output = Command::new(exe)
        .args(["--exact", "app", "--nocapture"])
        .env("TMPDIR", tmpdir)
        .env("APPDIR", &appdir)
        .output()
        .unwrap();
    fs::remove_dir_all(&appdir).unwrap();

    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("running 1 test"), "{stdout}");
    output.status.success()
}

/// Started by the other tests, does nothing on its own.
#[test]
fn app() {
    let Ok(appdir) = std::env::var("APPDIR") else {
        return;
    };
    let resources = resources_dir(PackageFormat::AppImage).unwrap();
    assert_eq!(resources, Path::new(&appdir).join("usr/lib/app"));
}

#[test]
fn mounted() {
    let tmpdir = Path::new(env!("CARGO_TARGET_TMPDIR"));
    assert!(resolves_from(tmpdir, ".mount_appXXXXXX"));
    assert!(!resolves_from(tmpdir, "other"));
}

#[test]
fn extracted_without_fuse() {
    let tmpdir = Path::new(env!("CARGO_TARGET_TMPDIR"));
    assert!(resolves_from(tmpdir, "appimage_extracted_0123"));
}

#[test]
fn tmpdir_is_not_canonical() {
    let tmpdir = Path::new(env!("CARGO_TARGET_TMPDIR"));
    assert!(resolves_from(&tmpdir.join(""), ".mount_appSLASH"));

    let link = tmpdir.join("link");
    let _ = fs::remove_file(&link);
    std::os::unix::fs::symlink(tmpdir, &link).unwrap();
    assert!(resolves_from(&link, ".mount_appLINK"));
}
