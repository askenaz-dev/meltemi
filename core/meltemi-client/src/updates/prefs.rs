// SPDX-License-Identifier: Apache-2.0

//! When the desktop may ask on its own, and what it remembers between asks
//! (actualizar-desde-el-cliente design D5).
//!
//! Two things live here: the `[updates] check` key of the user's
//! `config.toml`, which turns the automatic check off for every client, and
//! `updates.json` in the data directory — when the last check ran, the latest
//! versions it saw and the versions the user dismissed.

use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use super::version::Version;

/// The automatic check runs at most this often.
pub const INTERVAL: Duration = Duration::from_secs(24 * 60 * 60);

/// Whether `config.toml` turns the automatic check off (`[updates] check =
/// false`). A missing file, a missing key or an unreadable file leave it to the
/// desktop's own switch: a typo must not silently stop a security update, and
/// `doctor` already reports an invalid file.
#[must_use]
pub fn config_turns_off(config_dir: &Path) -> bool {
    let Ok(raw) = std::fs::read_to_string(config_dir.join("config.toml")) else {
        return false;
    };
    let Ok(table) = raw.parse::<toml::Table>() else {
        return false;
    };
    table
        .get("updates")
        .and_then(|updates| updates.get("check"))
        .and_then(toml::Value::as_bool)
        == Some(false)
}

/// The IDE release the last check saw.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct IdeRelease {
    pub version: Version,
    pub tag: String,
}

/// What the client remembers between checks.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Memory {
    /// Unix seconds of the last check that reached the network.
    #[serde(default)]
    pub checked_at: Option<u64>,
    #[serde(default)]
    pub ide: Option<IdeRelease>,
    #[serde(default)]
    pub diagrams_cli: Option<Version>,
    /// `piece@version` the user dismissed with "Not now".
    #[serde(default)]
    pub dismissed: Vec<String>,
}

impl Memory {
    fn path(data_dir: &Path) -> PathBuf {
        data_dir.join("updates.json")
    }

    /// The remembered state; a missing or corrupt file is a first run.
    #[must_use]
    pub fn load(data_dir: &Path) -> Self {
        std::fs::read_to_string(Self::path(data_dir))
            .ok()
            .and_then(|raw| serde_json::from_str(&raw).ok())
            .unwrap_or_default()
    }

    /// Writes the state; best-effort, a failure only means asking again.
    pub fn save(&self, data_dir: &Path) {
        let Ok(raw) = serde_json::to_string_pretty(self) else {
            return;
        };
        let _ = std::fs::create_dir_all(data_dir);
        let path = Self::path(data_dir);
        let staging = path.with_extension("json.tmp");
        if std::fs::write(&staging, raw).is_ok() {
            let _ = std::fs::rename(&staging, &path);
        }
    }

    /// Whether the automatic check is due at `now`: never ran, or ran more than
    /// [`INTERVAL`] ago (or, with a clock moved back, "in the future").
    #[must_use]
    pub fn due(&self, now: u64) -> bool {
        match self.checked_at {
            None => true,
            Some(at) => at > now || now - at >= INTERVAL.as_secs(),
        }
    }

    /// Whether `piece@version` was dismissed.
    #[must_use]
    pub fn dismissed(&self, key: &str) -> bool {
        self.dismissed.iter().any(|seen| seen == key)
    }
}

/// Unix seconds now.
#[must_use]
pub fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("meltemi-prefs-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn only_an_explicit_false_turns_the_check_off() {
        let dir = scratch("config");
        assert!(!config_turns_off(&dir), "no file");
        for (body, off) in [
            ("[updates]\ncheck = false\n", true),
            ("[updates]\ncheck = true\n", false),
            ("[updates]\n", false),
            ("[updates]\ncheck = \"no\"\n", false),
            ("not toml [", false),
        ] {
            std::fs::write(dir.join("config.toml"), body).unwrap();
            assert_eq!(config_turns_off(&dir), off, "{body:?}");
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_memory_round_trips_and_a_corrupt_file_is_a_first_run() {
        let dir = scratch("memory");
        assert_eq!(Memory::load(&dir), Memory::default());
        let memory = Memory {
            checked_at: Some(1_000),
            ide: Some(IdeRelease {
                version: Version::parse("0.2.38").unwrap(),
                tag: "v0.2.38".into(),
            }),
            diagrams_cli: Version::parse("1.11.50"),
            dismissed: vec!["desktop@0.2.38".into()],
        };
        memory.save(&dir);
        assert_eq!(Memory::load(&dir), memory);
        std::fs::write(dir.join("updates.json"), "{ nope").unwrap();
        assert_eq!(Memory::load(&dir), Memory::default());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_check_less_than_a_day_old_is_not_due() {
        let day = INTERVAL.as_secs();
        assert!(Memory::default().due(5));
        let memory = Memory {
            checked_at: Some(10_000),
            ..Memory::default()
        };
        assert!(!memory.due(10_000 + day - 1));
        assert!(memory.due(10_000 + day));
        assert!(memory.due(9_000), "a clock moved back asks again");
    }
}
