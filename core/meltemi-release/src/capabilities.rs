// SPDX-License-Identifier: Apache-2.0

//! The capability record that accompanies every published IDE version.

use std::collections::HashSet;
use std::fs;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::{Version, archived_changes};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CapabilityRecord {
    capability: Vec<Capability>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Capability {
    id: String,
    state: State,
    #[serde(default)]
    name: Localized,
    #[serde(default)]
    note: Localized,
    published_note: Option<Localized>,
    #[serde(default)]
    assets: Vec<String>,
    #[serde(default)]
    changes: Vec<String>,
}

#[derive(Clone, Copy, Deserialize, Serialize)]
#[serde(rename_all = "kebab-case")]
enum State {
    Published,
    InDevelopment,
    NotYet,
}

#[derive(Default, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
struct Localized {
    en: String,
    es: String,
}

#[derive(Serialize)]
struct ReleaseRecord<'a> {
    version: String,
    capabilities: Vec<ReleaseCapability<'a>>,
}

#[derive(Serialize)]
struct ReleaseCapability<'a> {
    id: &'a str,
    state: State,
    name: &'a Localized,
    note: &'a Localized,
    assets: Vec<ReleaseAsset<'a>>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ReleaseAsset<'a> {
    name: &'a str,
    platform_signed: bool,
}

impl CapabilityRecord {
    /// Reads the source record from the checkout.
    ///
    /// # Errors
    ///
    /// The record is unreadable or its TOML does not match the schema.
    pub fn read(root: &Path) -> Result<Self, String> {
        let path = root.join("docs/capacidades.toml");
        let text =
            fs::read_to_string(&path).map_err(|error| format!("{}: {error}", path.display()))?;
        toml::from_str(&text).map_err(|error| format!("{}: {error}", path.display()))
    }

    /// Checks the capability states against the release job and method artifacts.
    ///
    /// # Errors
    ///
    /// A record entry contradicts the checked-out workflow or method.
    pub fn check(&self, root: &Path) -> Result<(), String> {
        if self.capability.is_empty() {
            return Err("the capability record is empty".into());
        }

        let path = root.join(".github/workflows/release.yml");
        let workflow =
            fs::read_to_string(&path).map_err(|error| format!("{}: {error}", path.display()))?;
        let changes_dir = root.join(".meltemi/changes");
        let archived: HashSet<_> = archived_changes(root)?
            .into_iter()
            .map(|change| change.name)
            .collect();
        let mut ids = HashSet::new();

        for entry in &self.capability {
            let id = &entry.id;
            if !is_id(id) || !ids.insert(id) {
                return Err(format!("invalid or duplicate capability id: {id:?}"));
            }
            for (field, words) in [("name", &entry.name), ("note", &entry.note)] {
                for (language, text) in [("en", &words.en), ("es", &words.es)] {
                    if text.trim().is_empty() {
                        return Err(format!("{id}: {field}.{language} is missing"));
                    }
                }
            }
            if let Some(note) = &entry.published_note
                && (note.en.trim().is_empty()
                    || note.es.trim().is_empty()
                    || entry.assets.is_empty())
            {
                return Err(format!(
                    "{id}: a published note needs both languages and an asset"
                ));
            }
            let mut assets = HashSet::new();
            for asset in &entry.assets {
                if asset.is_empty()
                    || !asset.bytes().all(is_asset_character)
                    || !assets.insert(asset)
                {
                    return Err(format!("{id}: invalid or duplicate asset {asset:?}"));
                }
            }
            for change in &entry.changes {
                if !is_id(change) {
                    return Err(format!("{id}: invalid change {change:?}"));
                }
            }

            match entry.state {
                State::Published => {
                    for asset in &entry.assets {
                        if !produces_asset(&workflow, asset) {
                            return Err(format!("{id}: release.yml does not produce {asset}"));
                        }
                    }
                }
                State::InDevelopment => {
                    if !entry
                        .changes
                        .iter()
                        .any(|change| changes_dir.join(change).is_dir())
                    {
                        return Err(format!("{id}: no named change is open"));
                    }
                }
                State::NotYet => {
                    for change in &entry.changes {
                        if archived.contains(change) {
                            return Err(format!("{id}: {change} is archived"));
                        }
                    }
                    for asset in &entry.assets {
                        if produces_asset(&workflow, asset) {
                            return Err(format!("{id}: release.yml already produces {asset}"));
                        }
                    }
                }
            }
        }
        Ok(())
    }

    /// Serializes an already checked record for the exact publication version.
    ///
    /// # Errors
    ///
    /// A supplied platform-signed asset is absent from the record, or JSON serialization fails.
    pub fn release_json(&self, version: Version, signed: &[&str]) -> Result<String, String> {
        for name in signed {
            if !self
                .capability
                .iter()
                .any(|entry| entry.assets.iter().any(|asset| asset == name))
            {
                return Err(format!("unknown platform-signed asset {name:?}"));
            }
        }
        let record = ReleaseRecord {
            version: version.to_string(),
            capabilities: self
                .capability
                .iter()
                .map(|entry| {
                    let published_note = entry.published_note.as_ref().filter(|_| {
                        !entry.assets.is_empty()
                            && entry
                                .assets
                                .iter()
                                .all(|asset| signed.contains(&asset.as_str()))
                    });
                    let assets_available =
                        entry.published_note.is_none() || published_note.is_some();
                    ReleaseCapability {
                        id: &entry.id,
                        state: if !assets_available && matches!(entry.state, State::Published) {
                            State::InDevelopment
                        } else {
                            entry.state
                        },
                        name: &entry.name,
                        note: published_note.unwrap_or(&entry.note),
                        assets: entry
                            .assets
                            .iter()
                            .filter(|_| assets_available)
                            .map(|asset| ReleaseAsset {
                                name: asset,
                                platform_signed: signed.contains(&asset.as_str()),
                            })
                            .collect(),
                    }
                })
                .collect(),
        };
        serde_json::to_string_pretty(&record)
            .map(|json| json + "\n")
            .map_err(|error| error.to_string())
    }
}

fn is_id(value: &str) -> bool {
    !value.is_empty()
        && value.split('-').all(|part| {
            !part.is_empty()
                && part
                    .bytes()
                    .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit())
        })
}

fn is_asset_character(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'-' | b'_')
}

fn produces_asset(workflow: &str, asset: &str) -> bool {
    workflow
        .lines()
        .filter(|line| !line.trim_start().starts_with('#'))
        .any(|line| {
            ["Windows", "macOS", "Linux"].iter().any(|os| {
                line.replace("${{ runner.os }}", os)
                    .split(|c: char| !c.is_ascii() || !is_asset_character(c as u8))
                    .any(|candidate| candidate == asset)
            })
        })
}
