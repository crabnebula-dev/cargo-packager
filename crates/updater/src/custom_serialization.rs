// Copyright 2019-2023 Tauri Programme within The Commons Conservancy
// Copyright 2023-2023 CrabNebula Ltd.
// SPDX-License-Identifier: Apache-2.0
// SPDX-License-Identifier: MIT

use std::{collections::HashMap, str::FromStr};

use semver::Version;
use serde::{de::Error, Deserialize, Deserializer};
use time::OffsetDateTime;
use url::Url;

use crate::{ReleaseManifestPlatform, RemoteRelease, RemoteReleaseData, UpdateFormat};

fn parse_version<'de, D>(deserializer: D) -> std::result::Result<Version, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let str = String::deserialize(deserializer)?;
    Version::from_str(str.trim_start_matches('v')).map_err(Error::custom)
}

/// Leaves out platforms with a format this updater does not know,
/// so they do not prevent the other platforms from being updated.
fn parse_platforms<'de, D>(
    deserializer: D,
) -> std::result::Result<Option<HashMap<String, ReleaseManifestPlatform>>, D::Error>
where
    D: Deserializer<'de>,
{
    let Some(values) = Option::<HashMap<String, serde_json::Value>>::deserialize(deserializer)?
    else {
        return Ok(None);
    };

    let mut platforms = HashMap::with_capacity(values.len());
    for (target, value) in values {
        if let Some(format) = value.get("format").filter(|format| format.is_string()) {
            if let Err(err) = UpdateFormat::deserialize(format) {
                log::warn!("ignoring platform `{target}` with format {format}: {err}");
                continue;
            }
        }
        let platform = serde_json::from_value(value).map_err(Error::custom)?;
        platforms.insert(target, platform);
    }
    Ok(Some(platforms))
}

impl<'de> Deserialize<'de> for UpdateFormat {
    fn deserialize<D>(deserializer: D) -> std::result::Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        let lower = String::deserialize(deserializer)?.to_lowercase();
        let variant = match lower.as_str() {
            "nsis" => UpdateFormat::Nsis,
            "wix" => UpdateFormat::Wix,
            "app" => UpdateFormat::App,
            "appimage" => UpdateFormat::AppImage,
            _ => {
                return Err(serde::de::Error::custom(
                    "Unkown updater format, expected one of 'nsis', 'wix', 'app' or 'appimage'",
                ))
            }
        };

        Ok(variant)
    }
}

impl<'de> Deserialize<'de> for RemoteRelease {
    fn deserialize<D>(deserializer: D) -> std::result::Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        #[derive(Deserialize)]
        struct InnerRemoteRelease {
            #[serde(alias = "name", deserialize_with = "parse_version")]
            version: Version,
            notes: Option<String>,
            pub_date: Option<String>,
            #[serde(default, deserialize_with = "parse_platforms")]
            platforms: Option<HashMap<String, ReleaseManifestPlatform>>,
            // dynamic platform response
            url: Option<Url>,
            signature: Option<String>,
            format: Option<UpdateFormat>,
        }

        let release = InnerRemoteRelease::deserialize(deserializer)?;

        let pub_date = if let Some(date) = release.pub_date {
            Some(
                OffsetDateTime::parse(&date, &time::format_description::well_known::Rfc3339)
                    .map_err(|e| {
                        serde::de::Error::custom(format!("invalid value for `pub_date`: {e}"))
                    })?,
            )
        } else {
            None
        };

        Ok(RemoteRelease {
            version: release.version,
            notes: release.notes,
            pub_date,
            data: if let Some(platforms) = release.platforms {
                RemoteReleaseData::Static { platforms }
            } else {
                RemoteReleaseData::Dynamic(ReleaseManifestPlatform {
                    url: release.url.ok_or_else(|| {
                        Error::custom("the `url` field was not set on the updater response")
                    })?,
                    signature: release.signature.ok_or_else(|| {
                        Error::custom("the `signature` field was not set on the updater response")
                    })?,
                    format: release.format.ok_or_else(|| {
                        Error::custom("the `format` field was not set on the updater response")
                    })?,
                })
            },
        })
    }
}

#[cfg(test)]
mod tests {
    use crate::{RemoteRelease, UpdateFormat};

    #[test]
    fn ignores_platforms_with_unknown_formats() {
        let release: RemoteRelease =
            serde_json::from_str(include_str!("../tests/latest.json")).unwrap();

        // pacman is not supported by the updater
        assert!(release.format("linux-x86_64").is_err());
        assert!(matches!(
            release.format("macos-aarch64"),
            Ok(UpdateFormat::App)
        ));
        for target in ["windows-x86_64", "windows-i686"] {
            assert!(matches!(release.format(target), Ok(UpdateFormat::Nsis)));
        }
    }

    #[test]
    fn rejects_platforms_without_a_format() {
        let release = serde_json::from_str::<RemoteRelease>(
            r#"{"version":"1.0.0","platforms":{"linux-x86_64":{"url":"https://example.com/app","signature":"sig"}}}"#,
        );
        assert!(release.is_err());
    }
}
