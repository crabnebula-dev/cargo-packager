// Copyright 2023-2023 CrabNebula Ltd.
// SPDX-License-Identifier: Apache-2.0
// SPDX-License-Identifier: MIT

//! Generates the `latest.json` summary consumed by the updater.

use std::{
    collections::{btree_map::Entry, BTreeMap},
    fs,
    path::{Path, PathBuf},
};

use percent_encoding::{utf8_percent_encode, AsciiSet, NON_ALPHANUMERIC};
use serde::Serialize;
use url::Url;

use crate::{util::PathExt, Config, Error, PackageFormat, PackageOutput};

/// Everything except the characters that never need encoding in a URL.
const ENCODE_SET: &AsciiSet = &NON_ALPHANUMERIC
    .remove(b'-')
    .remove(b'.')
    .remove(b'_')
    .remove(b'~');

#[derive(Debug, Serialize)]
struct Summary<'a> {
    version: &'a str,
    pub_date: String,
    platforms: BTreeMap<String, PlatformSummary>,
}

#[derive(Debug, Clone, Serialize)]
struct PlatformSummary {
    url: Url,
    signature: String,
    format: &'static str,
}

/// Create a `latest.json` output summarising the signed packages.
///
/// `signatures` are the paths returned by [`sign_outputs_with_version`](crate::sign_outputs_with_version).
/// Packages without a signature and formats other than app, appimage, nsis and wix are left out
/// because the updater cannot install them. The updater only accepts one package per platform, so
/// the first one is used when there are several, e.g. both nsis and wix.
///
/// Returns `None` without writing anything if [`Config::endpoint`] is not set
/// or if there is no package to include.
pub fn summarise_outputs(
    config: &Config,
    packages: &[PackageOutput],
    signatures: &[PathBuf],
) -> crate::Result<Option<PathBuf>> {
    let Some(endpoint) = &config.endpoint else {
        return Ok(None);
    };

    validate_version(config)?;

    let mut platforms = BTreeMap::new();

    for package in packages {
        let format = package.format.short_name();

        if !is_supported_by_updater(package.format) {
            tracing::debug!(
                "Skipping {format} in latest.json because the updater does not support it"
            );
            continue;
        }

        let signed = package
            .paths
            .iter()
            .filter_map(|path| Some((path, find_signature(path, signatures)?)))
            .collect::<Vec<_>>();
        let (path, signature_path) = match signed.as_slice() {
            [signed] => *signed,
            [] => {
                tracing::warn!("Skipping {format} in latest.json because it is not signed");
                continue;
            }
            _ => {
                tracing::warn!(
                    "Skipping {format} in latest.json because it produced more than one package"
                );
                continue;
            }
        };

        let targets = platforms_for_target(config);
        if targets.is_empty() {
            tracing::warn!(
                "Skipping {format} in latest.json because the updater does not support the target {}",
                config.target_triple()
            );
            continue;
        }

        let summary = PlatformSummary {
            url: artefact_url(endpoint, &config.version, path)?,
            signature: fs::read_to_string(signature_path)
                .map_err(|e| Error::IoWithPath(signature_path.to_path_buf(), e))?,
            format,
        };

        for target in targets {
            match platforms.entry(target) {
                Entry::Vacant(entry) => {
                    entry.insert(summary.clone());
                }
                Entry::Occupied(entry) => tracing::warn!(
                    "Skipping {format} in latest.json because {} is already used for {}",
                    entry.get().format,
                    entry.key()
                ),
            }
        }
    }

    if platforms.is_empty() {
        tracing::warn!("Not writing latest.json because there are no packages to include");
        return Ok(None);
    }

    let summary = Summary {
        version: &config.version,
        pub_date: time::OffsetDateTime::now_utc()
            .format(&time::format_description::well_known::Rfc3339)
            .expect("failed to format the current date"),
        platforms,
    };

    let path = config.out_dir().join("latest.json");
    fs::write(&path, serde_json::to_string_pretty(&summary)?)
        .map_err(|e| Error::IoWithPath(path.clone(), e))?;

    Ok(Some(path))
}

/// The updater rejects a `latest.json` whose version is not valid semver.
pub(crate) fn validate_version(config: &Config) -> crate::Result<()> {
    if config.endpoint.is_some() {
        // the updater also accepts a leading `v`
        semver::Version::parse(config.version.trim_start_matches('v'))
            .map_err(|e| Error::InvalidEndpointVersion(config.version.clone(), e))?;
    }
    Ok(())
}

fn is_supported_by_updater(format: PackageFormat) -> bool {
    matches!(
        format,
        PackageFormat::App | PackageFormat::AppImage | PackageFormat::Nsis | PackageFormat::Wix
    )
}

/// Finds the signature created for `path`. Only looks at the given signatures
/// so a stale `.sig` file from an earlier run is never used.
fn find_signature<'a>(path: &Path, signatures: &'a [PathBuf]) -> Option<&'a Path> {
    let expected = dunce::canonicalize(path)
        .ok()?
        .with_additional_extension("sig");
    signatures
        .iter()
        .find(|signature| **signature == expected)
        .map(PathBuf::as_path)
}

/// The keys the updater uses to look up the target we are packaging for.
/// Empty if the updater does not support the target.
fn platforms_for_target(config: &Config) -> Vec<String> {
    let (Some(os), Ok(arch)) = (config.target_os(), config.target_arch()) else {
        return Vec::new();
    };
    let archs: &[&str] = match arch {
        "x86" => &["i686"],
        "arm" => &["armv7"],
        "x86_64" => &["x86_64"],
        "aarch64" => &["aarch64"],
        "universal" => &["x86_64", "aarch64"],
        _ => &[],
    };
    archs.iter().map(|arch| format!("{os}-{arch}")).collect()
}

fn artefact_url(endpoint: &Url, version: &str, path: &Path) -> crate::Result<Url> {
    let artefact = path
        .file_name()
        .ok_or_else(|| Error::FailedToExtractFilename(path.to_path_buf()))?
        .to_string_lossy();
    let artefact = utf8_percent_encode(&artefact, ENCODE_SET).to_string();
    let version = utf8_percent_encode(version, ENCODE_SET).to_string();

    endpoint
        .to_string()
        // url::Url automatically url-encodes the path components
        .replace("%7B%7Bversion%7D%7D", &version)
        .replace("%7B%7Bartefact%7D%7D", &artefact)
        // but not query parameters
        .replace("{{version}}", &version)
        .replace("{{artefact}}", &artefact)
        .parse()
        .map_err(Into::into)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn config(out_dir: &Path, target: &str) -> Config {
        let mut config = Config::default();
        config.version = "1.0.0".into();
        config.out_dir = out_dir.to_path_buf();
        config.target_triple = Some(target.into());
        config.endpoint = Some(
            "https://example.com/v{{version}}/{{artefact}}"
                .parse()
                .unwrap(),
        );
        config
    }

    /// Creates an artefact and its signature.
    fn signed(dir: &Path, name: &str) -> (PathBuf, PathBuf) {
        let dir = dunce::canonicalize(dir).unwrap();
        let path = dir.join(name);
        let signature = dir.join(format!("{name}.sig"));
        fs::write(&path, name).unwrap();
        fs::write(&signature, format!("signature of {name}")).unwrap();
        (path, signature)
    }

    fn read(path: Option<PathBuf>) -> serde_json::Value {
        serde_json::from_slice(&fs::read(path.expect("no latest.json")).unwrap()).unwrap()
    }

    #[test]
    fn writes_nothing_without_endpoint() {
        let dir = tempfile::tempdir().unwrap();
        let mut config = config(dir.path(), "x86_64-unknown-linux-gnu");
        config.endpoint = None;
        let (path, signature) = signed(dir.path(), "app.AppImage");
        let packages = [PackageOutput::new(PackageFormat::AppImage, vec![path])];

        assert!(summarise_outputs(&config, &packages, &[signature])
            .unwrap()
            .is_none());
        assert!(!dir.path().join("latest.json").exists());
    }

    #[test]
    fn skips_unsigned_packages() {
        let dir = tempfile::tempdir().unwrap();
        let config = config(dir.path(), "x86_64-unknown-linux-gnu");
        // the signature file exists but was not created by this run
        let (path, _) = signed(dir.path(), "app.AppImage");
        let packages = [PackageOutput::new(PackageFormat::AppImage, vec![path])];

        assert!(summarise_outputs(&config, &packages, &[])
            .unwrap()
            .is_none());
        assert!(!dir.path().join("latest.json").exists());
    }

    #[test]
    fn points_macos_at_the_signed_archive() {
        let dir = tempfile::tempdir().unwrap();
        let config = config(dir.path(), "aarch64-apple-darwin");
        let app = dir.path().join("App.app");
        fs::create_dir(&app).unwrap();
        let (archive, signature) = signed(dir.path(), "App.app.tar.gz");
        let packages = [PackageOutput::new(PackageFormat::App, vec![app, archive])];

        let summary = read(summarise_outputs(&config, &packages, &[signature]).unwrap());
        assert_eq!(summary["version"], "1.0.0");
        assert_eq!(
            summary["platforms"],
            serde_json::json!({
                "macos-aarch64": {
                    "url": "https://example.com/v1.0.0/App.app.tar.gz",
                    "signature": "signature of App.app.tar.gz",
                    "format": "app",
                }
            })
        );
    }

    #[test]
    fn only_includes_formats_supported_by_the_updater() {
        let dir = tempfile::tempdir().unwrap();
        let config = config(dir.path(), "x86_64-unknown-linux-gnu");
        let (deb, deb_sig) = signed(dir.path(), "app.deb");
        let (appimage, appimage_sig) = signed(dir.path(), "app.AppImage");
        let (pacman, pacman_sig) = signed(dir.path(), "app.tar.gz");
        let packages = [
            PackageOutput::new(PackageFormat::Deb, vec![deb]),
            PackageOutput::new(PackageFormat::AppImage, vec![appimage]),
            PackageOutput::new(PackageFormat::Pacman, vec![pacman]),
        ];
        let signatures = [deb_sig, appimage_sig, pacman_sig];

        let summary = read(summarise_outputs(&config, &packages, &signatures).unwrap());
        assert_eq!(summary["platforms"]["linux-x86_64"]["format"], "appimage");
    }

    #[test]
    fn uses_the_first_package_of_a_platform() {
        let dir = tempfile::tempdir().unwrap();
        let config = config(dir.path(), "i686-pc-windows-msvc");
        let (nsis, nsis_sig) = signed(dir.path(), "app-setup.exe");
        let (wix, wix_sig) = signed(dir.path(), "app.msi");
        let packages = [
            PackageOutput::new(PackageFormat::Nsis, vec![nsis]),
            PackageOutput::new(PackageFormat::Wix, vec![wix]),
        ];

        let summary = read(summarise_outputs(&config, &packages, &[nsis_sig, wix_sig]).unwrap());
        assert_eq!(summary["platforms"]["windows-i686"]["format"], "nsis");
    }

    #[test]
    fn requires_a_semver_version_with_endpoint() {
        let mut config = config(Path::new(""), "x86_64-unknown-linux-gnu");
        for version in ["", "1.0"] {
            config.version = version.into();
            assert!(matches!(
                crate::package(&config),
                Err(Error::InvalidEndpointVersion(v, _)) if v == version
            ));
        }

        config.version = "v1.0.0".into();
        assert!(validate_version(&config).is_ok());

        config.version = String::new();
        config.endpoint = None;
        assert!(validate_version(&config).is_ok());
    }

    #[test]
    fn universal_macos_is_used_for_both_architectures() {
        let dir = tempfile::tempdir().unwrap();
        let config = config(dir.path(), "universal-apple-darwin");
        let (archive, signature) = signed(dir.path(), "App.app.tar.gz");
        let packages = [PackageOutput::new(PackageFormat::App, vec![archive])];

        let summary = read(summarise_outputs(&config, &packages, &[signature]).unwrap());
        let platforms = summary["platforms"].as_object().unwrap();
        assert_eq!(
            platforms.keys().collect::<Vec<_>>(),
            ["macos-aarch64", "macos-x86_64"]
        );
        assert_eq!(platforms["macos-aarch64"], platforms["macos-x86_64"]);
    }

    #[test]
    fn encodes_url_values() {
        let path = Path::new("C# Tool & More_1.0.0+1.exe");

        let endpoint = "https://example.com/v{{version}}/{{artefact}}"
            .parse()
            .unwrap();
        assert_eq!(
            artefact_url(&endpoint, "1.0.0+1", path).unwrap().as_str(),
            "https://example.com/v1.0.0%2B1/C%23%20Tool%20%26%20More_1.0.0%2B1.exe"
        );

        let endpoint = "https://example.com/?v={{version}}&file={{artefact}}"
            .parse()
            .unwrap();
        assert_eq!(
            artefact_url(&endpoint, "1.0.0+1", path).unwrap().as_str(),
            "https://example.com/?v=1.0.0%2B1&file=C%23%20Tool%20%26%20More_1.0.0%2B1.exe"
        );
    }
}
