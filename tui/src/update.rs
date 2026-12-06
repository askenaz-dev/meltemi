// SPDX-License-Identifier: Apache-2.0

//! `meltemi update --check` and `meltemi update [--yes]` (actualizar-desde-
//! el-cliente design D8): the updater of `meltemi_client::updates`, in the
//! terminal.
//!
//! The exit code follows the answer's fields, like every other verb:
//! `updatesAvailable` exits 16, `held` (not confirmed, or live sessions under
//! `--yes`) exits 13 and `failed` exits 1.

use std::io::{BufRead, IsTerminal, Write};

use meltemi_client::updates::{
    Action, ApplyError, Outcome as Applied, Report, Row, State, Surface, apply_now, check_now,
};
use serde_json::{Value, json};

use crate::output::{CliError, Outcome};

/// Runs the verb.
///
/// # Errors
///
/// Only when the check itself could not run (a panicked worker).
pub async fn run(check: bool, yes: bool) -> Result<Outcome, CliError> {
    let data_dir = meltemi_client::paths::data_dir();
    let at = data_dir.clone();
    let report = tokio::task::spawn_blocking(move || check_now(Surface::Cli, &at))
        .await
        .map_err(CliError::internal)?;
    let listed = text(&report);
    let mut answer = json!({ "report": report });
    if check {
        answer["updatesAvailable"] = Value::Bool(report.has_newer());
        return Ok(Outcome {
            human: listed,
            json: answer,
        });
    }

    let offered: Vec<Row> = report
        .rows
        .iter()
        .filter(|row| row.is_offered())
        .cloned()
        .collect();
    if offered.is_empty() {
        return Ok(Outcome {
            human: format!("{listed}\nNothing to apply from Meltemi."),
            json: answer,
        });
    }
    let interactive = std::io::stdin().is_terminal() && std::io::stderr().is_terminal();
    if !yes {
        let question = format!("{listed}\nApply {}? [y/N] ", names(&offered));
        if !interactive || !confirm(&question) {
            answer["held"] = Value::Bool(true);
            let why = if interactive {
                "Not confirmed: nothing was applied."
            } else {
                "Without a terminal to confirm, `meltemi update` needs --yes: nothing was applied."
            };
            return Ok(Outcome {
                human: format!("{listed}\n{why}"),
                json: answer,
            });
        }
    }

    let mut lines = Vec::new();
    let mut applied = Vec::new();
    let (mut held, mut failed) = (false, false);
    for row in offered {
        let at = data_dir.clone();
        let first = row.clone();
        let mut result = tokio::task::spawn_blocking(move || apply_now(&first, &at, false))
            .await
            .map_err(CliError::internal)?;
        if let Err(ApplyError::SessionsAlive(sessions)) = &result {
            // Ending sessions takes a person: `--yes` is not enough
            // (cli-contract, "`--yes` no termina sesiones").
            let question = format!(
                "Updating the core stops the daemon, which ends {}:\n  {}\nStop it and update? [y/N] ",
                plural(sessions.len(), "live session"),
                sessions.join("\n  ")
            );
            if interactive && confirm(&question) {
                let at = data_dir.clone();
                let again = row.clone();
                result = tokio::task::spawn_blocking(move || apply_now(&again, &at, true))
                    .await
                    .map_err(CliError::internal)?;
            }
        }
        let id = row.piece.id();
        match result {
            Ok(outcome) => {
                lines.push(format!("{id}: {}", said(&outcome)));
                applied.push(json!({ "piece": row.piece, "outcome": outcome }));
            }
            Err(error) => {
                if matches!(error, ApplyError::SessionsAlive(_)) {
                    held = true;
                } else {
                    failed = true;
                }
                lines.push(format!("{id}: not updated — {error}"));
                applied.push(json!({ "piece": row.piece, "error": error.to_string() }));
            }
        }
    }
    answer["applied"] = Value::Array(applied);
    if held {
        answer["held"] = Value::Bool(true);
    }
    if failed {
        answer["failed"] = Value::Bool(true);
    }
    Ok(Outcome {
        human: format!("{listed}\n{}", lines.join("\n")),
        json: answer,
    })
}

/// Asks on stderr and reads one line from stdin. Only `y` or `yes` is a yes.
fn confirm(question: &str) -> bool {
    let mut err = std::io::stderr().lock();
    let _ = write!(err, "{question}");
    let _ = err.flush();
    let mut line = String::new();
    if std::io::stdin().lock().read_line(&mut line).is_err() {
        return false;
    }
    matches!(line.trim().to_ascii_lowercase().as_str(), "y" | "yes")
}

fn plural(n: usize, what: &str) -> String {
    if n == 1 {
        format!("1 {what}")
    } else {
        format!("{n} {what}s")
    }
}

fn names(rows: &[Row]) -> String {
    rows.iter()
        .map(|row| {
            format!(
                "{} {}",
                row.piece.id(),
                row.latest
                    .as_ref()
                    .map(ToString::to_string)
                    .unwrap_or_default()
            )
        })
        .collect::<Vec<_>>()
        .join(", ")
}

fn said(outcome: &Applied) -> String {
    match outcome {
        Applied::Done { message } | Applied::InstallerOpened { message } => message.clone(),
        Applied::RunThis { message, command } => format!("{message}\n  run: {command}"),
        Applied::NotHere { message, command } => match command {
            Some(command) => format!("{message}\n  run: {command}"),
            None => message.clone(),
        },
    }
}

/// How a channel reads in a sentence.
fn how(row: &Row) -> &'static str {
    use meltemi_client::updates::Channel;
    match row.channel {
        Channel::ForgeBundle => "Forge bundle",
        Channel::Source => "built from source",
        Channel::Homebrew | Channel::HomebrewCask => "Homebrew",
        Channel::Scoop => "Scoop",
        Channel::Winget => "winget",
        Channel::Archive => "installed by script",
        Channel::Msi => "MSI",
        Channel::MacApp => "app",
        Channel::Deb => "deb",
        Channel::Npm => "npm",
        Channel::Unknown => "unknown install",
    }
}

/// The report as the terminal reads it.
#[must_use]
pub fn text(report: &Report) -> String {
    let version = |v: &Option<meltemi_client::updates::Version>| {
        v.as_ref()
            .map_or_else(|| "?".to_string(), ToString::to_string)
    };
    let mut out = Vec::new();
    for row in &report.rows {
        let id = row.piece.id();
        let line = match (row.state, row.action) {
            (_, Action::FromSource) => format!(
                "· {id} {}: built from source, not offered",
                version(&row.installed)
            ),
            (_, Action::WithBundle) => format!(
                "· {id} {}: updated with its Forge bundle",
                version(&row.installed)
            ),
            (State::Newer, _) => format!(
                "↑ {id} {} → {} ({})",
                version(&row.installed),
                version(&row.latest),
                how(row)
            ),
            (State::UpToDate, _) => format!("✓ {id} {}: up to date", version(&row.installed)),
            (State::UnknownVersion, _) => format!(
                "? {id}: its version could not be read; the latest is {}",
                version(&row.latest)
            ),
            (State::Unchecked, _) => format!(
                "? {id} {}: could not check ({})",
                version(&row.installed),
                row.reason.as_deref().unwrap_or("no answer")
            ),
        };
        out.push(line);
        if row.state == State::Newer {
            if let Some(notes) = &row.notes {
                out.push(format!("    notes: {notes}"));
            }
            if matches!(row.action, Action::Command | Action::ReleasesPage)
                && let Some(command) = &row.command
            {
                out.push(format!("    run: {command}"));
            }
        }
    }
    if report.rows.is_empty() {
        out.push("No Meltemi piece was found to check.".to_string());
    }
    out.push(
        "Update by themselves: the web, the hosted MCP, the editor extension and the agent store plugins."
            .to_string(),
    );
    out.join("\n")
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use meltemi_client::updates::{Channel, Piece, Version};

    use super::*;

    fn row(piece: Piece, channel: Channel, state: State, action: Action) -> Row {
        Row {
            piece,
            path: PathBuf::from("/x"),
            channel,
            installed: Version::parse("0.2.30"),
            latest: Version::parse("0.2.38"),
            tag: Some("v0.2.38".into()),
            state,
            reason: None,
            action,
            command: Some("brew upgrade meltemi".into()),
            notes: Some("https://github.com/askenaz-dev/meltemi/releases/tag/v0.2.38".into()),
        }
    }

    #[test]
    fn a_newer_piece_reads_with_both_versions_and_its_notes() {
        let report = Report {
            checked_at: Some(1),
            rows: vec![row(
                Piece::Core,
                Channel::Archive,
                State::Newer,
                Action::Apply,
            )],
            self_updating: vec!["web"],
        };
        let text = text(&report);
        assert!(
            text.contains("↑ core 0.2.30 → 0.2.38 (installed by script)"),
            "{text}"
        );
        assert!(
            text.contains("notes: https://github.com/askenaz-dev/meltemi/releases/tag/v0.2.38")
        );
        assert!(
            !text.contains("run:"),
            "an applied piece has no command to run"
        );
        assert!(text.contains("Update by themselves"));
    }

    #[test]
    fn a_managed_piece_shows_its_command() {
        let report = Report {
            checked_at: Some(1),
            rows: vec![row(
                Piece::Core,
                Channel::Homebrew,
                State::Newer,
                Action::Command,
            )],
            self_updating: vec![],
        };
        assert!(text(&report).contains("run: brew upgrade meltemi"));
    }

    #[test]
    fn source_builds_and_bundles_are_named_not_offered() {
        let report = Report {
            checked_at: Some(1),
            rows: vec![
                row(
                    Piece::Desktop,
                    Channel::Source,
                    State::Newer,
                    Action::FromSource,
                ),
                row(
                    Piece::Desktop,
                    Channel::ForgeBundle,
                    State::Newer,
                    Action::WithBundle,
                ),
            ],
            self_updating: vec![],
        };
        let text = text(&report);
        assert!(text.contains("built from source, not offered"), "{text}");
        assert!(text.contains("updated with its Forge bundle"), "{text}");
        assert!(!text.contains('↑'), "{text}");
    }
}
