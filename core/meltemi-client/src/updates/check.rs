// SPDX-License-Identifier: Apache-2.0

//! The check: the latest version of each installed piece, and the report both
//! surfaces show (actualizar-desde-el-cliente design D1, D4, D5).
//!
//! [`ask`] is the only function here that reaches the network, and it asks at
//! most two public URLs: the IDE's latest manifest and the Diagrams CLI's
//! `latest` on npm, each only when a piece that needs it is installed.
//! [`compose`] is pure, so the same report comes out of a fresh answer and out
//! of the remembered one.

use std::path::{Path, PathBuf};

use serde::Serialize;

use super::installed::{Channel, Installed, Piece, Surface, gather};
use super::prefs::{IdeRelease, Memory, now};
use super::source::{Curl, Fetch, Sources};
use super::version::Version;

/// What updates by itself, named so the list is complete (update-channel,
/// "Cada instalación se actualiza a su manera").
pub const SELF_UPDATING: [&str; 4] = ["web", "hostedMcp", "editorExtension", "agentStorePlugins"];

/// Where a piece stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum State {
    UpToDate,
    Newer,
    /// Installed, but its version could not be read.
    UnknownVersion,
    /// Its latest version could not be asked.
    Unchecked,
}

/// What "update" does for a piece (design D3).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Action {
    /// Meltemi applies it.
    Apply,
    /// A command the user runs; Meltemi shows it and touches nothing.
    Command,
    /// It moves with its Forge bundle.
    WithBundle,
    /// A build tree: its owner pulls.
    FromSource,
    /// Only the releases page.
    ReleasesPage,
}

/// One piece in the report.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Row {
    pub piece: Piece,
    pub path: PathBuf,
    pub channel: Channel,
    pub installed: Option<Version>,
    pub latest: Option<Version>,
    /// The IDE tag every download of this row is pinned to.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tag: Option<String>,
    pub state: State,
    /// Why it is unchecked.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
    pub action: Action,
    /// The command, for [`Action::Command`] and as the fallback of the rest.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub command: Option<String>,
    /// The release's page.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub notes: Option<String>,
}

impl Row {
    /// `piece@latest`, the key a dismissal is remembered by.
    #[must_use]
    pub fn key(&self) -> Option<String> {
        self.latest
            .as_ref()
            .map(|latest| format!("{}@{latest}", self.piece.id()))
    }

    /// Whether the notice names this row: newer, and Meltemi can apply it.
    #[must_use]
    pub fn is_offered(&self) -> bool {
        self.state == State::Newer && self.action == Action::Apply
    }
}

/// The report the CLI prints and the desktop draws.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Report {
    /// Unix seconds of the answer this report comes from; `None` if it never
    /// reached the network.
    pub checked_at: Option<u64>,
    pub rows: Vec<Row>,
    pub self_updating: Vec<&'static str>,
}

impl Report {
    /// Whether any piece has a newer version.
    #[must_use]
    pub fn has_newer(&self) -> bool {
        self.rows.iter().any(|row| row.state == State::Newer)
    }

    /// The rows the notice names: offered, and not dismissed at this version.
    #[must_use]
    pub fn notice(&self, memory: &Memory) -> Vec<&Row> {
        self.rows
            .iter()
            .filter(|row| row.is_offered())
            .filter(|row| row.key().is_none_or(|key| !memory.dismissed(&key)))
            .collect()
    }
}

/// What one round of asking found.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Seen {
    pub ide: Option<IdeRelease>,
    pub ide_error: Option<String>,
    pub diagrams_cli: Option<Version>,
    pub diagrams_error: Option<String>,
}

impl Seen {
    /// What a remembered answer says, with no error: the memory only keeps
    /// what was answered.
    #[must_use]
    pub fn from_memory(memory: &Memory) -> Self {
        Self {
            ide: memory.ide.clone(),
            diagrams_cli: memory.diagrams_cli.clone(),
            ..Self::default()
        }
    }
}

/// Asks the latest versions the installed pieces need (design D4).
#[must_use]
pub fn ask(installed: &[Installed], fetch: &dyn Fetch, sources: &Sources) -> Seen {
    let mut seen = Seen::default();
    let needs_ide = installed.iter().any(|item| {
        matches!(item.piece, Piece::Core | Piece::Desktop) && item.channel != Channel::Source
    });
    if needs_ide {
        match fetch
            .text(&sources.ide_manifest())
            .map_err(|e| e.to_string())
            .and_then(|body| {
                ide_release(&body)
                    .ok_or_else(|| "the release manifest could not be read".to_string())
            }) {
            Ok(release) => seen.ide = Some(release),
            Err(why) => seen.ide_error = Some(why),
        }
    }
    let needs_diagrams = installed
        .iter()
        .any(|item| item.piece == Piece::DiagramsCli && item.channel != Channel::ForgeBundle);
    if needs_diagrams {
        match fetch
            .text(&sources.diagrams_latest())
            .map_err(|e| e.to_string())
            .and_then(|body| {
                npm_version(&body).ok_or_else(|| "the npm answer had no version".to_string())
            }) {
            Ok(version) => seen.diagrams_cli = Some(version),
            Err(why) => seen.diagrams_error = Some(why),
        }
    }
    seen
}

fn ide_release(body: &str) -> Option<IdeRelease> {
    let json: serde_json::Value = serde_json::from_str(body).ok()?;
    let version = Version::parse(json["version"].as_str()?)?;
    let tag = json["tag"].as_str()?.to_string();
    // A tag that is not `v<version>` is not a manifest of ours.
    (tag == format!("v{version}")).then_some(IdeRelease { version, tag })
}

fn npm_version(body: &str) -> Option<Version> {
    let json: serde_json::Value = serde_json::from_str(body).ok()?;
    Version::parse(json["version"].as_str()?)
}

/// The report for `installed`, from what was `seen` (design D1). Pure.
#[must_use]
pub fn compose(
    installed: &[Installed],
    seen: &Seen,
    sources: &Sources,
    checked_at: Option<u64>,
) -> Report {
    let rows = installed
        .iter()
        .map(|item| {
            let (latest, tag, error, notes) = match item.piece {
                Piece::Core | Piece::Desktop => (
                    seen.ide.as_ref().map(|r| r.version.clone()),
                    seen.ide.as_ref().map(|r| r.tag.clone()),
                    seen.ide_error.clone(),
                    seen.ide.as_ref().map(|r| sources.ide_notes(&r.tag)),
                ),
                Piece::DiagramsCli => (
                    seen.diagrams_cli.clone(),
                    None,
                    seen.diagrams_error.clone(),
                    seen.diagrams_cli
                        .as_ref()
                        .map(|v| Sources::diagrams_notes(&v.to_string())),
                ),
            };
            let state = match (&item.version, &latest) {
                (_, None) => State::Unchecked,
                (None, Some(_)) => State::UnknownVersion,
                (Some(have), Some(new)) if new > have => State::Newer,
                (Some(_), Some(_)) => State::UpToDate,
            };
            let reason = (state == State::Unchecked).then(|| {
                error.unwrap_or_else(|| match item.channel {
                    Channel::Source => "built from source".to_string(),
                    Channel::ForgeBundle => "updated with its Forge bundle".to_string(),
                    _ => "not asked yet".to_string(),
                })
            });
            let (action, command) = action_of(item, latest.as_ref(), sources);
            Row {
                piece: item.piece,
                path: item.path.clone(),
                channel: item.channel,
                installed: item.version.clone(),
                latest,
                tag,
                state,
                reason,
                action,
                command,
                notes,
            }
        })
        .collect();
    Report {
        checked_at,
        rows,
        self_updating: SELF_UPDATING.to_vec(),
    }
}

/// What "update" means for a piece, and the command that does it by hand.
fn action_of(
    item: &Installed,
    latest: Option<&Version>,
    sources: &Sources,
) -> (Action, Option<String>) {
    let npm = || {
        let at = latest.map_or_else(|| "latest".to_string(), ToString::to_string);
        Some(format!("npm install --global @meltemi/diagrams-cli@{at}"))
    };
    match item.channel {
        Channel::ForgeBundle => (Action::WithBundle, None),
        Channel::Source => (Action::FromSource, None),
        Channel::Homebrew => (Action::Command, Some("brew upgrade meltemi".into())),
        Channel::HomebrewCask => (Action::Command, Some("brew upgrade --cask meltemi".into())),
        Channel::Scoop => (Action::Command, Some("scoop update meltemi".into())),
        Channel::Winget => (
            Action::Command,
            Some("winget upgrade askenaz-dev.Meltemi".into()),
        ),
        Channel::Archive => (Action::Apply, Some(reinstall_command())),
        Channel::Msi | Channel::MacApp => (Action::Apply, None),
        Channel::Deb => (
            Action::Apply,
            Some("sudo apt install ./meltemi-desktop-Linux.deb".into()),
        ),
        Channel::Npm => (Action::Apply, npm()),
        Channel::Unknown if item.piece == Piece::DiagramsCli => (Action::Command, npm()),
        Channel::Unknown => (Action::ReleasesPage, Some(sources.ide_latest_page())),
    }
}

/// The one-line installer, again: what replacing the core by hand means.
fn reinstall_command() -> String {
    if cfg!(windows) {
        "irm https://github.com/askenaz-dev/meltemi/releases/latest/download/install.ps1 -OutFile install.ps1; ./install.ps1".into()
    } else {
        "curl -fsSLO https://github.com/askenaz-dev/meltemi/releases/latest/download/install.sh && sh install.sh".into()
    }
}

/// Gathers, asks with the system `curl`, remembers and reports: the check the
/// user asked for (`meltemi update`, "Check now").
#[must_use]
pub fn check_now(surface: Surface, data_dir: &Path) -> Report {
    let installed = gather(surface);
    let sources = Sources::from_env();
    let seen = ask(&installed, &Curl::system(&sources), &sources);
    let at = now();
    let mut memory = Memory::load(data_dir);
    remember(&mut memory, &seen, at);
    memory.save(data_dir);
    super::verify::sweep(data_dir, &installed);
    compose(&installed, &seen, &sources, memory.checked_at)
}

/// The report from what was remembered, with no request: what the desktop
/// shows when the last check is less than a day old.
#[must_use]
pub fn remembered(surface: Surface, data_dir: &Path) -> Report {
    let memory = Memory::load(data_dir);
    let installed = gather(surface);
    compose(
        &installed,
        &Seen::from_memory(&memory),
        &Sources::from_env(),
        memory.checked_at,
    )
}

/// Keeps what was answered. An answer that failed keeps the previous value,
/// and the time moves only if something was answered.
pub fn remember(memory: &mut Memory, seen: &Seen, at: u64) {
    if let Some(ide) = &seen.ide {
        memory.ide = Some(ide.clone());
    }
    if let Some(version) = &seen.diagrams_cli {
        memory.diagrams_cli = Some(version.clone());
    }
    if seen.ide.is_some() || seen.diagrams_cli.is_some() {
        memory.checked_at = Some(at);
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::collections::HashMap;

    use super::*;
    use crate::updates::source::FetchError;

    /// A network made of a map; every URL asked is recorded.
    #[derive(Default)]
    struct Fake {
        answers: HashMap<String, String>,
        asked: RefCell<Vec<String>>,
    }

    impl Fetch for Fake {
        fn text(&self, url: &str) -> Result<String, FetchError> {
            self.asked.borrow_mut().push(url.to_string());
            self.answers
                .get(url)
                .cloned()
                .ok_or_else(|| FetchError::Failed("Could not resolve host".into()))
        }
        fn file(&self, url: &str, _dest: &Path) -> Result<(), FetchError> {
            self.asked.borrow_mut().push(url.to_string());
            Err(FetchError::Failed("no files here".into()))
        }
    }

    fn manifest(version: &str) -> String {
        format!(
            r#"{{"schema":"meltemi-automatic-release/v1","version":"{version}","tag":"v{version}"}}"#
        )
    }

    fn item(piece: Piece, channel: Channel, version: Option<&str>) -> Installed {
        Installed {
            piece,
            path: PathBuf::from(format!("/x/{}", piece.id())),
            version: version.and_then(Version::parse),
            channel,
        }
    }

    fn net(ide: Option<&str>, mdg: Option<&str>) -> Fake {
        let sources = Sources::default();
        let mut fake = Fake::default();
        if let Some(v) = ide {
            fake.answers.insert(sources.ide_manifest(), manifest(v));
        }
        if let Some(v) = mdg {
            fake.answers.insert(
                sources.diagrams_latest(),
                format!(r#"{{"name":"@meltemi/diagrams-cli","version":"{v}"}}"#),
            );
        }
        fake
    }

    // Scenario: Una versión nueva se nombra con las dos versiones
    #[test]
    fn a_newer_version_is_named_with_both_versions() {
        let installed = [
            item(Piece::Desktop, Channel::Msi, Some("0.2.35")),
            item(Piece::DiagramsCli, Channel::Npm, Some("1.11.50")),
        ];
        let sources = Sources::default();
        let seen = ask(&installed, &net(Some("0.2.38"), Some("1.11.50")), &sources);
        let report = compose(&installed, &seen, &sources, Some(1));
        let desktop = &report.rows[0];
        assert_eq!(desktop.state, State::Newer);
        assert_eq!(desktop.installed.as_ref().unwrap().to_string(), "0.2.35");
        assert_eq!(desktop.latest.as_ref().unwrap().to_string(), "0.2.38");
        assert_eq!(desktop.tag.as_deref(), Some("v0.2.38"));
        assert_eq!(
            desktop.notes.as_deref(),
            Some("https://github.com/askenaz-dev/meltemi/releases/tag/v0.2.38")
        );
        assert_eq!(report.rows[1].state, State::UpToDate);
        assert!(report.has_newer());
        assert_eq!(report.self_updating.len(), 4);
    }

    // Scenario: Al día no hay aviso
    #[test]
    fn up_to_date_offers_nothing() {
        let installed = [item(Piece::Core, Channel::Archive, Some("0.2.38"))];
        let sources = Sources::default();
        let report = compose(
            &installed,
            &ask(&installed, &net(Some("0.2.38"), None), &sources),
            &sources,
            Some(1),
        );
        assert!(!report.has_newer());
        assert!(report.notice(&Memory::default()).is_empty());
    }

    // Scenario: Lo que viaja es la dirección pública
    // Scenario: Consultar sin cambiar nada
    // Scenario: El aviso no actualiza
    #[test]
    fn only_what_is_installed_is_asked() {
        let sources = Sources::default();
        let fake = net(Some("0.2.38"), Some("1.11.50"));
        let _ = ask(
            &[item(Piece::Core, Channel::Archive, Some("0.2.1"))],
            &fake,
            &sources,
        );
        assert_eq!(*fake.asked.borrow(), vec![sources.ide_manifest()]);
        let fake = net(Some("0.2.38"), Some("1.11.50"));
        let _ = ask(
            &[item(Piece::Core, Channel::Source, Some("0.2.0"))],
            &fake,
            &sources,
        );
        assert!(fake.asked.borrow().is_empty(), "a build tree asks nothing");
    }

    // Scenario: Sin red se dice y se sigue
    #[test]
    fn without_an_answer_it_says_it_could_not_ask() {
        let installed = [item(Piece::Core, Channel::Archive, Some("0.2.1"))];
        let sources = Sources::default();
        let report = compose(
            &installed,
            &ask(&installed, &net(None, None), &sources),
            &sources,
            None,
        );
        assert_eq!(report.rows[0].state, State::Unchecked);
        assert_eq!(
            report.rows[0].reason.as_deref(),
            Some("Could not resolve host")
        );
        assert!(!report.has_newer());
    }

    // Scenario: Una compilación desde el código no avisa
    #[test]
    fn a_build_tree_is_named_and_never_offered() {
        let installed = [item(Piece::Desktop, Channel::Source, Some("0.2.0"))];
        let sources = Sources::default();
        let seen = Seen {
            ide: ide_release(&manifest("0.2.38")),
            ..Seen::default()
        };
        let report = compose(&installed, &seen, &sources, Some(1));
        assert_eq!(report.rows[0].action, Action::FromSource);
        assert!(report.notice(&Memory::default()).is_empty());
    }

    // Scenario: Dentro de un paquete de Forge no se actualiza una pieza suelta
    #[test]
    fn a_piece_in_a_forge_bundle_is_never_offered_alone() {
        let installed = [item(Piece::Desktop, Channel::ForgeBundle, Some("0.2.0"))];
        let seen = Seen {
            ide: ide_release(&manifest("0.2.38")),
            ..Seen::default()
        };
        let report = compose(&installed, &seen, &Sources::default(), Some(1));
        assert_eq!(report.rows[0].action, Action::WithBundle);
        assert!(report.notice(&Memory::default()).is_empty());
    }

    #[test]
    fn package_managers_get_their_command_and_no_apply() {
        let installed = [
            item(Piece::Core, Channel::Homebrew, Some("0.2.1")),
            item(Piece::Core, Channel::Scoop, Some("0.2.1")),
            item(Piece::Core, Channel::Winget, Some("0.2.1")),
        ];
        let seen = Seen {
            ide: ide_release(&manifest("0.2.38")),
            ..Seen::default()
        };
        let report = compose(&installed, &seen, &Sources::default(), Some(1));
        let commands: Vec<_> = report
            .rows
            .iter()
            .map(|r| r.command.clone().unwrap())
            .collect();
        assert_eq!(
            commands,
            [
                "brew upgrade meltemi",
                "scoop update meltemi",
                "winget upgrade askenaz-dev.Meltemi"
            ]
        );
        assert!(report.rows.iter().all(|r| r.action == Action::Command));
        assert!(report.notice(&Memory::default()).is_empty());
    }

    // Scenario: Descartado no vuelve con la misma versión
    #[test]
    fn a_dismissed_version_does_not_come_back_but_a_new_one_does() {
        let installed = [item(Piece::Desktop, Channel::Msi, Some("0.2.35"))];
        let sources = Sources::default();
        let at = |v: &str| Seen {
            ide: ide_release(&manifest(v)),
            ..Seen::default()
        };
        let memory = Memory {
            dismissed: vec!["desktop@0.2.38".into()],
            ..Memory::default()
        };
        assert!(
            compose(&installed, &at("0.2.38"), &sources, Some(1))
                .notice(&memory)
                .is_empty()
        );
        assert_eq!(
            compose(&installed, &at("0.2.39"), &sources, Some(1))
                .notice(&memory)
                .len(),
            1
        );
    }

    #[test]
    fn a_manifest_whose_tag_is_not_its_version_is_refused() {
        assert!(ide_release(r#"{"version":"0.2.38","tag":"v0.2.37"}"#).is_none());
        assert!(ide_release("<html>rate limited</html>").is_none());
    }

    #[test]
    fn a_failed_answer_keeps_what_was_remembered() {
        let mut memory = Memory {
            checked_at: Some(5),
            ide: ide_release(&manifest("0.2.30")),
            ..Memory::default()
        };
        remember(&mut memory, &Seen::default(), 99);
        assert_eq!(
            memory.checked_at,
            Some(5),
            "nothing answered, nothing moves"
        );
        remember(
            &mut memory,
            &Seen {
                ide: ide_release(&manifest("0.2.38")),
                ..Seen::default()
            },
            99,
        );
        assert_eq!(memory.checked_at, Some(99));
        assert_eq!(memory.ide.unwrap().tag, "v0.2.38");
    }

    #[test]
    fn the_report_serializes_in_camel_case() {
        let installed = [item(Piece::DiagramsCli, Channel::Npm, Some("1.0.0"))];
        let seen = Seen {
            diagrams_cli: Version::parse("1.11.50"),
            ..Seen::default()
        };
        let json =
            serde_json::to_value(compose(&installed, &seen, &Sources::default(), Some(7))).unwrap();
        assert_eq!(json["checkedAt"], 7);
        assert_eq!(json["rows"][0]["piece"], "diagramsCli");
        assert_eq!(json["rows"][0]["state"], "newer");
        assert_eq!(json["rows"][0]["action"], "apply");
        assert_eq!(
            json["rows"][0]["command"],
            "npm install --global @meltemi/diagrams-cli@1.11.50"
        );
        assert_eq!(json["selfUpdating"][0], "web");
    }
}
