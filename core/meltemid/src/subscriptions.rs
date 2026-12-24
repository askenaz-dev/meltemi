// SPDX-License-Identifier: Apache-2.0

//! The daemon-owned subscription store (vincular-suscripciones design D2/D4).
//!
//! Linked subscriptions are ordinary launch profiles persisted in
//! `<config_dir>/subscriptions.toml` — a machine-managed file of
//! `[[fleet.profile]]` blocks that the existing config parser reads verbatim.
//! It is loaded BEFORE the user's `config.toml`, so with the merge-by-name
//! rule already in force, anything written by hand wins over a homonymous
//! link: the explicit user always outranks the machine.
//!
//! The file is rewritten whole on every change. That is safe because it is
//! OURS: the header says so, and hand-written profiles belong in
//! `config.toml`, where nothing here ever writes.

use std::path::{Path, PathBuf};

use crate::config::FleetProfile;

/// The managed file, beside the user's `config.toml`.
#[must_use]
pub fn store_path(config_dir: &Path) -> PathBuf {
    config_dir.join("subscriptions.toml")
}

/// The header that declares the file machine-managed. Rewritten every time,
/// so a hand edit here is a note left on a whiteboard about to be wiped —
/// the header says where hand edits belong instead.
const HEADER: &str = "\
# Managed by Meltemi (subscription/link). Do not edit: this file is rewritten\n\
# whole on every link/unlink. Hand-written profiles belong in config.toml,\n\
# where they win over links by name.\n";

/// Whether a link name is a safe path component: kebab-case, no separators,
/// no dots, no case surprises on Windows. The name becomes a directory.
#[must_use]
pub fn is_valid_name(name: &str) -> bool {
    !name.is_empty()
        && !name.starts_with('-')
        && !name.ends_with('-')
        && !name.contains("--")
        && name
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

/// The longest free name a configuration can carry, in characters.
pub const LABEL_MAX_CHARS: usize = 60;

/// Why a free name cannot be stored.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LabelError {
    /// Nothing but whitespace.
    Empty,
    /// More than [`LABEL_MAX_CHARS`] characters.
    TooLong,
    /// A control character: a line break, a tab, an escape.
    Invalid,
}

/// The free name of a configuration as it is stored (flota-en-arbol design
/// D4): what the person wrote, without the spaces around it. Anything that is
/// not a control character is allowed — capitals, spaces, accents, quotes,
/// emoji — because the name is shown, never used as a path. A control
/// character refuses rather than being trimmed away: a pasted line break is a
/// mistake worth saying, not one to repair in silence.
pub fn clean_label(raw: &str) -> Result<String, LabelError> {
    if raw.chars().any(char::is_control) {
        return Err(LabelError::Invalid);
    }
    let label = raw.trim();
    if label.is_empty() {
        return Err(LabelError::Empty);
    }
    if label.chars().count() > LABEL_MAX_CHARS {
        return Err(LabelError::TooLong);
    }
    Ok(label.to_string())
}

/// Accepts a provider's directory override, excluding Meltemi's own variables.
pub fn is_context_var(var: &str) -> bool {
    let mut chars = var.bytes();
    var.len() <= 80
        && !var.starts_with("MELTEMI_")
        && chars.next().is_some_and(|c| c.is_ascii_uppercase())
        && chars.all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == b'_')
}

/// The linked profiles, in file order. A missing file is an empty store; an
/// unreadable one is reported by the caller-facing operations, not here.
#[must_use]
pub fn load(config_dir: &Path) -> Vec<FleetProfile> {
    let Ok(contents) = std::fs::read_to_string(store_path(config_dir)) else {
        return Vec::new();
    };
    parse(&contents)
}

/// Parses the store's `[[fleet.profile]]` blocks (same shape the config
/// parser reads; kept lean here to avoid exposing config internals).
fn parse(contents: &str) -> Vec<FleetProfile> {
    #[derive(serde::Deserialize)]
    struct Raw {
        #[serde(default)]
        fleet: RawFleet,
    }
    #[derive(Default, serde::Deserialize)]
    struct RawFleet {
        #[serde(default)]
        profile: Vec<RawProfile>,
    }
    #[derive(serde::Deserialize)]
    struct RawProfile {
        name: String,
        #[serde(default)]
        label: Option<String>,
        agent: String,
        #[serde(default)]
        env: std::collections::BTreeMap<String, String>,
    }
    match toml::from_str::<Raw>(contents) {
        Ok(raw) => raw
            .fleet
            .profile
            .into_iter()
            .map(|p| FleetProfile {
                // A stored name this version would refuse is dropped, not
                // repaired: the profile keeps working under its identifier.
                label: p.label.and_then(|label| clean_label(&label).ok()),
                name: p.name,
                agent: p.agent,
                env: p.env.into_iter().collect(),
                ..FleetProfile::default()
            })
            .collect(),
        Err(e) => {
            tracing::warn!(error = %e, "ignoring unreadable subscriptions store");
            Vec::new()
        }
    }
}

/// Serializes the whole store through the TOML serializer (flota-en-arbol
/// design D4). A free name carries quotes, backslashes and whatever else the
/// person wrote, so nothing here is escaped by hand: the serializer decides how
/// each string is quoted, and the parser that reads it back is its twin.
fn render(profiles: &[FleetProfile]) -> String {
    #[derive(serde::Serialize)]
    struct File<'a> {
        fleet: Fleet<'a>,
    }
    #[derive(serde::Serialize)]
    struct Fleet<'a> {
        profile: Vec<Profile<'a>>,
    }
    // `env` stays last: a table after it would be read as part of it.
    #[derive(serde::Serialize)]
    struct Profile<'a> {
        name: &'a str,
        #[serde(skip_serializing_if = "Option::is_none")]
        label: Option<&'a str>,
        agent: &'a str,
        env: std::collections::BTreeMap<&'a str, &'a str>,
    }
    let mut out = String::from(HEADER);
    if profiles.is_empty() {
        return out;
    }
    let file = File {
        fleet: Fleet {
            profile: profiles
                .iter()
                .map(|profile| Profile {
                    name: &profile.name,
                    label: profile.label.as_deref(),
                    agent: &profile.agent,
                    env: profile
                        .env
                        .iter()
                        .map(|(key, value)| (key.as_str(), value.as_str()))
                        .collect(),
                })
                .collect(),
        },
    };
    out.push('\n');
    out.push_str(&toml::to_string(&file).expect("the store is plain strings and tables"));
    out
}

/// Why a link could not be added to the store.
#[derive(Debug, PartialEq, Eq)]
pub enum AddError {
    /// The name is not a safe kebab-case path component.
    InvalidName,
    /// The free name cannot be stored.
    InvalidLabel(LabelError),
    /// The store already holds a link by that name.
    AlreadyLinked,
    /// The updated store could not be written.
    Storage(String),
}

/// Adds a link, rewriting the store. Refuses before touching anything: an
/// invalid name never names a directory, and a taken name never overwrites a
/// context another link is using.
pub fn add(config_dir: &Path, profile: FleetProfile) -> Result<(), AddError> {
    if !is_valid_name(&profile.name) {
        return Err(AddError::InvalidName);
    }
    if let Some(label) = &profile.label
        && clean_label(label).as_deref() != Ok(label.as_str())
    {
        return Err(AddError::InvalidLabel(
            clean_label(label).err().unwrap_or(LabelError::Invalid),
        ));
    }
    let mut profiles = load(config_dir);
    if profiles.iter().any(|p| p.name == profile.name) {
        return Err(AddError::AlreadyLinked);
    }
    profiles.push(profile);
    write(config_dir, &profiles).map_err(|error| AddError::Storage(error.to_string()))
}

/// Removes a link by name, rewriting the store. Returns the removed profile —
/// its env names the context directory the caller must report as left behind —
/// or `None` when the store holds no such link (a hand-written profile lives
/// elsewhere and is not this store's to remove).
pub fn remove(config_dir: &Path, name: &str) -> std::io::Result<Option<FleetProfile>> {
    let mut profiles = load(config_dir);
    let Some(index) = profiles.iter().position(|p| p.name == name) else {
        return Ok(None);
    };
    let removed = profiles.remove(index);
    write(config_dir, &profiles)?;
    Ok(Some(removed))
}

fn write(config_dir: &Path, profiles: &[FleetProfile]) -> std::io::Result<()> {
    crate::context::atomic_write(&store_path(config_dir), &render(profiles))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dir(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("meltemi-subs-{}-{tag}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    fn profile(name: &str) -> FleetProfile {
        FleetProfile {
            name: name.into(),
            agent: "provider-a".into(),
            env: vec![(
                "PROVIDER_CONTEXT_DIR".into(),
                r"C:\Users\u\meltemi\subscriptions\work".into(),
            )],
            ..FleetProfile::default()
        }
    }

    fn labelled(name: &str, label: &str) -> FleetProfile {
        FleetProfile {
            label: Some(label.into()),
            ..profile(name)
        }
    }

    #[test]
    fn the_store_roundtrips_profiles_with_windows_paths_intact() {
        let d = dir("roundtrip");
        add(&d, profile("work")).unwrap();
        add(&d, profile("personal")).unwrap();
        let loaded = load(&d);
        assert_eq!(loaded.len(), 2);
        assert_eq!(loaded[0].name, "work");
        assert_eq!(
            loaded[0].env[0].1, r"C:\Users\u\meltemi\subscriptions\work",
            "the serializer keeps backslashes whole"
        );
        // The header declares the file machine-managed.
        let raw = std::fs::read_to_string(store_path(&d)).unwrap();
        assert!(raw.starts_with("# Managed by Meltemi"));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn an_invalid_name_is_refused_before_anything_exists() {
        // Scenario: El nombre inválido como ruta rehúsa
        let d = dir("badname");
        for bad in [
            "Work", "wo rk", "wo/rk", r"wo\rk", "..", "-work", "work-", "wo--rk", "",
        ] {
            assert_eq!(
                add(&d, profile(bad)),
                Err(AddError::InvalidName),
                "`{bad}` must not name a directory"
            );
        }
        assert!(!store_path(&d).exists(), "a refusal writes nothing at all");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_taken_name_is_refused_and_removal_reports_the_profile() {
        let d = dir("taken");
        add(&d, profile("work")).unwrap();
        assert_eq!(add(&d, profile("work")), Err(AddError::AlreadyLinked));
        let removed = remove(&d, "work").unwrap().expect("linked, so removable");
        assert_eq!(removed.env[0].0, "PROVIDER_CONTEXT_DIR");
        assert!(load(&d).is_empty());
        assert!(remove(&d, "work").unwrap().is_none(), "already gone");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_free_name_survives_the_store_character_by_character() {
        // Scenario: Un nombre con comillas sobrevive al almacén
        let d = dir("label");
        let names = [
            r#"El "equipo" de C:\trabajo"#,
            "it's 'mine'",
            "Trabajo 🚀 ñandú",
            r"a\\b # not a comment = [x]",
        ];
        for (index, label) in names.iter().enumerate() {
            add(&d, labelled(&format!("config-{index}"), label)).unwrap();
        }
        // Read back by the store's own reader and by the configuration loader,
        // which is the one every other part of the daemon goes through.
        let loaded = load(&d);
        let through_config = crate::config::Config::load(&d, None).fleet_profiles;
        for (index, label) in names.iter().enumerate() {
            assert_eq!(loaded[index].label.as_deref(), Some(*label));
            assert_eq!(through_config[index].label.as_deref(), Some(*label));
            assert_eq!(loaded[index].display_name(), *label);
        }
        assert_eq!(
            loaded[0].env[0].1, r"C:\Users\u\meltemi\subscriptions\work",
            "the context path is untouched by its neighbour's quoting"
        );
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_line_break_in_a_name_is_refused_before_anything_is_written() {
        let d = dir("label-break");
        for bad in ["dos\nlíneas", "retorno\r", "tab\tulado", "escape\u{1b}[0m"] {
            assert_eq!(clean_label(bad), Err(LabelError::Invalid), "{bad:?}");
            assert_eq!(
                add(&d, labelled("work", bad)),
                Err(AddError::InvalidLabel(LabelError::Invalid)),
                "{bad:?} must not reach the file"
            );
        }
        assert!(!store_path(&d).exists(), "a refusal writes nothing at all");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_name_is_stored_without_the_spaces_around_it_and_within_its_length() {
        assert_eq!(
            clean_label("  Cuenta del trabajo "),
            Ok("Cuenta del trabajo".into())
        );
        assert_eq!(clean_label("   "), Err(LabelError::Empty));
        assert_eq!(clean_label(""), Err(LabelError::Empty));
        // Sixty characters, not sixty bytes: an accented name is not shorter.
        let sixty = "ñ".repeat(LABEL_MAX_CHARS);
        assert_eq!(clean_label(&sixty), Ok(sixty.clone()));
        assert_eq!(clean_label(&format!("{sixty}ñ")), Err(LabelError::TooLong));
    }

    #[test]
    fn a_profile_without_a_name_of_its_own_is_called_by_its_identifier() {
        // Scenario: Un cliente anterior sigue vinculando con el identificador
        let d = dir("label-none");
        add(&d, profile("work")).unwrap();
        let loaded = load(&d);
        assert_eq!(loaded[0].label, None);
        assert_eq!(loaded[0].display_name(), "work");
        assert!(
            !std::fs::read_to_string(store_path(&d))
                .unwrap()
                .contains("label"),
            "a profile that declares no name writes no key"
        );
        // A store written before names existed reads the same way.
        std::fs::write(
            store_path(&d),
            "[[fleet.profile]]\nname = \"work\"\nagent = \"provider-a\"\nenv = { PROVIDER_CONTEXT_DIR = 'C:\\ctx\\work' }\n",
        )
        .unwrap();
        let old = load(&d);
        assert_eq!(old[0].display_name(), "work");
        assert_eq!(old[0].env[0].1, r"C:\ctx\work");
        let _ = std::fs::remove_dir_all(&d);
    }
}
