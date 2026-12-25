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

/// The longest identifier the daemon derives, in characters.
pub const ID_MAX_CHARS: usize = 40;

/// The identifier of a name out of which nothing usable is left.
pub const ID_FALLBACK: &str = "config";

/// Whether a name is a device name Windows reserves in every directory: a
/// folder called `con` or `com1` cannot be created there, so the name is never
/// used on any platform — a configuration made on Linux has to survive being
/// read from a Windows machine's data directory too.
#[must_use]
pub fn is_reserved_device(name: &str) -> bool {
    let name = name.to_ascii_lowercase();
    if matches!(name.as_str(), "con" | "prn" | "aux" | "nul") {
        return true;
    }
    let numbered = |prefix: &str| {
        name.strip_prefix(prefix)
            .is_some_and(|rest| rest.len() == 1 && rest.as_bytes()[0].is_ascii_digit())
    };
    numbered("com") || numbered("lpt")
}

/// Whether a client's own identifier can name a context directory: the kebab
/// shape of [`is_valid_name`] and not a reserved device name.
#[must_use]
pub fn is_valid_id(name: &str) -> bool {
    is_valid_name(name) && !is_reserved_device(name)
}

/// A Latin letter without its diacritic: the tilde, the diaeresis and the
/// accents of the languages this interface speaks and their neighbours. A table
/// of its own, and short, rather than a dependency (design D4). A letter that
/// is not here becomes a hyphen like any other character.
fn without_diacritic(c: char) -> Option<&'static str> {
    Some(match c {
        'á' | 'à' | 'â' | 'ä' | 'ã' | 'å' | 'ā' | 'ă' | 'ą' => "a",
        'ç' | 'ć' | 'č' | 'ĉ' | 'ċ' => "c",
        'ď' | 'đ' => "d",
        'é' | 'è' | 'ê' | 'ë' | 'ē' | 'ė' | 'ę' | 'ě' => "e",
        'ğ' | 'ĝ' | 'ġ' => "g",
        'í' | 'ì' | 'î' | 'ï' | 'ī' | 'į' | 'ı' => "i",
        'ł' | 'ĺ' | 'ľ' => "l",
        'ñ' | 'ń' | 'ň' => "n",
        'ó' | 'ò' | 'ô' | 'ö' | 'õ' | 'ø' | 'ō' | 'ő' => "o",
        'ŕ' | 'ř' => "r",
        'ś' | 'š' | 'ş' | 'ŝ' => "s",
        'ť' | 'ţ' => "t",
        'ú' | 'ù' | 'û' | 'ü' | 'ū' | 'ů' | 'ű' | 'ų' => "u",
        'ý' | 'ÿ' => "y",
        'ź' | 'ż' | 'ž' => "z",
        'ß' => "ss",
        'æ' => "ae",
        'œ' => "oe",
        _ => return None,
    })
}

/// The identifier a free name gives, before asking whether it is taken
/// (design D4): lowercase; a letter loses its diacritic; whatever is not a
/// letter from a to z or a digit becomes a hyphen; hyphens never repeat and
/// never sit at an end; forty characters at most. A name that leaves nothing
/// gives [`ID_FALLBACK`].
#[must_use]
pub fn slug(label: &str) -> String {
    let mut out = String::new();
    let push = |text: &str, out: &mut String| {
        for c in text.chars() {
            if c.is_ascii_lowercase() || c.is_ascii_digit() {
                out.push(c);
            } else if !out.is_empty() && !out.ends_with('-') {
                out.push('-');
            }
        }
    };
    for c in label.chars().flat_map(char::to_lowercase) {
        // A combining mark is the sign of the letter before it, written apart
        // (`n` + U+0303 is `ñ`): it is dropped, not turned into a hyphen.
        if ('\u{0300}'..='\u{036f}').contains(&c) {
            continue;
        }
        match without_diacritic(c) {
            Some(plain) => push(plain, &mut out),
            None => push(c.encode_utf8(&mut [0; 4]), &mut out),
        }
    }
    let mut out: String = out.chars().take(ID_MAX_CHARS).collect();
    while out.ends_with('-') {
        out.pop();
    }
    if out.is_empty() {
        out.push_str(ID_FALLBACK);
    }
    out
}

/// The identifier a new configuration gets from its free name — the one place
/// that decides it, for every surface (design D4). `is_taken` answers for the
/// catalog's agents and the existing profiles; a reserved device name counts as
/// taken. A taken identifier gains `-2`, `-3`… and still fits in forty
/// characters.
#[must_use]
pub fn derive_id(label: &str, is_taken: impl Fn(&str) -> bool) -> String {
    let base = slug(label);
    let free = |candidate: &str| !is_reserved_device(candidate) && !is_taken(candidate);
    if free(&base) {
        return base;
    }
    let mut n: u32 = 2;
    loop {
        let suffix = format!("-{n}");
        let mut stem: String = base
            .chars()
            .take(ID_MAX_CHARS.saturating_sub(suffix.len()))
            .collect();
        while stem.ends_with('-') {
            stem.pop();
        }
        let candidate = format!("{stem}{suffix}");
        if free(&candidate) {
            return candidate;
        }
        n += 1;
    }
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
                origin: crate::config::ProfileOrigin::Managed,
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

/// Why a link could not be renamed.
#[derive(Debug, PartialEq, Eq)]
pub enum RenameError {
    /// The store holds no link by that identifier.
    NotLinked,
    /// The free name cannot be stored.
    InvalidLabel(LabelError),
    /// The updated store could not be written.
    Storage(String),
}

/// Changes the free name of a link, and nothing else (flota-en-arbol design
/// D4): the identifier, the agent and the context directory its env names are
/// written back exactly as they were. Session records cite the identifier and
/// the provider's CLI signed in to that directory, so neither may move.
/// Returns the profile as it is stored now.
pub fn rename(config_dir: &Path, name: &str, label: &str) -> Result<FleetProfile, RenameError> {
    let label = clean_label(label).map_err(RenameError::InvalidLabel)?;
    let mut profiles = load(config_dir);
    let Some(profile) = profiles.iter_mut().find(|p| p.name == name) else {
        return Err(RenameError::NotLinked);
    };
    // A name equal to the identifier is not written twice.
    profile.label = Some(label).filter(|label| label != name);
    let renamed = profile.clone();
    write(config_dir, &profiles).map_err(|error| RenameError::Storage(error.to_string()))?;
    Ok(renamed)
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
        // Scenario: El identificador inválido como ruta rehúsa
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

    #[test]
    fn the_identifier_is_derived_from_the_name_in_one_place() {
        // Scenario: Un nombre con mayúsculas y espacios se acepta
        // Scenario: Las letras con signo lo pierden en el identificador
        // Scenario: Un nombre sin letras latinas recibe un identificador
        // Scenario: Un identificador ocupado recibe un sufijo
        // Scenario: Un nombre reservado por Windows no nombra una carpeta
        //
        // No `cfg` anywhere in the derivation: the table below runs, and must
        // give the same identifiers, on Windows, macOS and Linux.
        let agents = ["claude-code", "codex-cli"];
        let profiles = ["trabajo", "equipo-b", "equipo-b-2"];
        let taken = |id: &str| agents.contains(&id) || profiles.contains(&id);
        let eighty =
            "Configuración de la cuenta del trabajo con un nombre que no termina nunca jamás.";
        assert_eq!(eighty.chars().count(), 80);
        for (label, expected) in [
            ("Test", "test"),
            ("Cuenta del trabajo", "cuenta-del-trabajo"),
            ("Ñandú 2", "nandu-2"),
            // The same letters, written with combining marks.
            ("N\u{0303}andu\u{0301} 2", "nandu-2"),
            ("  --Mi   cuenta!!  ", "mi-cuenta"),
            ("Über Straße", "uber-strasse"),
            // Only symbols: nothing is left.
            ("¡¿…?!", "config"),
            ("日本語", "config"),
            ("🚀", "config"),
            // Eighty characters: cut at forty, never ending in a hyphen.
            (eighty, "configuracion-de-la-cuenta-del-trabajo-c"),
            // Taken by an agent of the catalog.
            ("Claude Code", "claude-code-2"),
            // Taken by another profile, once and twice.
            ("Trabajo", "trabajo-2"),
            ("Equipo B", "equipo-b-3"),
            // Reserved by Windows, whatever the case.
            ("con", "con-2"),
            ("COM1", "com1-2"),
            ("Nul", "nul-2"),
            ("lpt9", "lpt9-2"),
            // Not reserved: only the bare device names are.
            ("console", "console"),
            ("com10", "com10"),
        ] {
            let id = derive_id(label, taken);
            assert_eq!(id, expected, "{label:?}");
            assert!(is_valid_id(&id), "{id:?} must be a safe path component");
            assert!(id.chars().count() <= ID_MAX_CHARS, "{id:?}");
        }
    }

    #[test]
    fn a_taken_long_identifier_keeps_its_suffix_within_the_limit() {
        let long = "a".repeat(60);
        let forty = "a".repeat(ID_MAX_CHARS);
        assert_eq!(derive_id(&long, |_| false), forty);
        let second = derive_id(&long, |id| id == forty);
        assert_eq!(second, format!("{}-2", "a".repeat(ID_MAX_CHARS - 2)));
        assert_eq!(second.chars().count(), ID_MAX_CHARS);
        // The fallback is taken like any other identifier.
        assert_eq!(derive_id("???", |id| id == ID_FALLBACK), "config-2");
    }

    #[test]
    fn a_reserved_device_name_is_not_a_valid_identifier() {
        for reserved in [
            "con", "prn", "aux", "nul", "com0", "com1", "com9", "lpt1", "lpt9",
        ] {
            assert!(is_reserved_device(reserved), "{reserved}");
            assert!(is_reserved_device(&reserved.to_uppercase()), "{reserved}");
            assert!(
                !is_valid_id(reserved),
                "{reserved} must not name a directory"
            );
        }
        for fine in ["cone", "com", "com10", "lpt", "null", "work", "aux-2"] {
            assert!(!is_reserved_device(fine), "{fine}");
            assert!(is_valid_id(fine), "{fine}");
        }
    }

    #[test]
    fn renaming_changes_the_name_and_nothing_else() {
        // Scenario: Renombrar conserva el identificador y la carpeta
        let d = dir("rename");
        add(&d, labelled("trabajo", "Trabajo")).unwrap();
        add(&d, profile("other")).unwrap();
        let before = load(&d);

        let renamed = rename(&d, "trabajo", "  Cliente A ").unwrap();
        assert_eq!(renamed.name, "trabajo");
        assert_eq!(renamed.label.as_deref(), Some("Cliente A"));
        let after = load(&d);
        assert_eq!(after.len(), 2);
        assert_eq!(after[0].name, before[0].name, "the identifier stays");
        assert_eq!(after[0].agent, before[0].agent);
        assert_eq!(after[0].env, before[0].env, "the context path is untouched");
        assert_eq!(after[0].display_name(), "Cliente A");
        assert_eq!(
            after[1], before[1],
            "the other link is written back as it was"
        );

        // Renamed to its own identifier, it is called by it and stores no key.
        let plain = rename(&d, "trabajo", "trabajo").unwrap();
        assert_eq!(plain.label, None);
        assert_eq!(load(&d)[0].display_name(), "trabajo");

        // What cannot be a name changes nothing, and neither does a stranger.
        let stored = std::fs::read_to_string(store_path(&d)).unwrap();
        assert_eq!(
            rename(&d, "trabajo", " "),
            Err(RenameError::InvalidLabel(LabelError::Empty))
        );
        assert_eq!(
            rename(&d, "trabajo", "dos\nlíneas"),
            Err(RenameError::InvalidLabel(LabelError::Invalid))
        );
        assert_eq!(rename(&d, "ghost", "Fantasma"), Err(RenameError::NotLinked));
        assert_eq!(std::fs::read_to_string(store_path(&d)).unwrap(), stored);
        let _ = std::fs::remove_dir_all(&d);
    }
}
