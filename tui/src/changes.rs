// SPDX-License-Identifier: Apache-2.0

//! `meltemi changes <session>`: what a session changed in its folder since its
//! restore point, from any shell (paneles-a-un-gesto D3).
//!
//! stdout carries what was asked for and nothing else: one line per file, or
//! the diff, or under a machine format the daemon's own answer. What it was
//! compared with, what was left out and why, and the absence of a restore
//! point are said on stderr, so a pipe reads only files or only a diff.
//!
//! The daemon already sends a diff no terminal would obey; the lines are
//! printed as they come, with the characters that reorder a line or hide in it
//! written as escapes, and a path is printed the way the approver prints one.

use std::io::Write;

use serde_json::Value;

use meltemi_client::rpc::Peer;
use meltemi_proto::{
    ChangeKind, ChangedFile, ChangesPointKind, NoPointReason, SessionChangesParams,
    SessionChangesResult, SessionDiffParams, SessionDiffResult, methods,
};

use crate::approver::{clean, is_invisible_format};
use crate::cli::DiffOf;
use crate::format::Format;
use crate::output::{CliError, render_value};

/// Runs the verb against the daemon at `endpoint`.
///
/// # Errors
///
/// An unknown session, a daemon that does not answer, or a stdout that cannot
/// be written.
pub async fn run(
    session: &str,
    diff: Option<&DiffOf>,
    endpoint: &str,
    format: Format,
    out: &mut impl Write,
    err: &mut impl Write,
) -> Result<(), CliError> {
    // The receiver is held while the connection is used: dropping it would
    // stop the connection's reader at the first thing the daemon sends unasked.
    let (peer, _incoming) = crate::run::connect_reading(endpoint).await?;
    let result = read(&peer, session, diff, format, out, err).await;
    peer.close();
    result
}

async fn read(
    peer: &Peer,
    session: &str,
    diff: Option<&DiffOf>,
    format: Format,
    out: &mut impl Write,
    err: &mut impl Write,
) -> Result<(), CliError> {
    let wrote = |result: std::io::Result<()>| result.map_err(CliError::internal);

    // The diff of one file is one question, and its answer is the output.
    if let Some(DiffOf::One(path)) = diff {
        let (value, answer) = diff_of(peer, session, path).await?;
        if format.is_machine() {
            return wrote(render_value(&value, format, out));
        }
        if let Some(reason) = answer.no_point {
            wrote(writeln!(err, "{}", no_point_line(reason)))?;
        }
        return wrote(print_diff(&answer, out, err));
    }

    let value = peer
        .request(
            methods::SESSION_CHANGES,
            &SessionChangesParams {
                project_root: None,
                session_id: session.to_string(),
            },
        )
        .await
        .map_err(CliError::contract)?;
    let changes: SessionChangesResult =
        serde_json::from_value(value.clone()).map_err(CliError::internal)?;

    if diff.is_none() {
        if format.is_machine() {
            return wrote(render_value(&value, format, out));
        }
        for line in standing_lines(&changes) {
            wrote(writeln!(err, "{line}"))?;
        }
        for file in &changes.files {
            wrote(writeln!(out, "{}", file_line(file)))?;
        }
        return Ok(());
    }

    // Every diff: one question per file the daemon listed. With no point there
    // is none to ask for, and the files the log names are said beside the
    // reason rather than printed where a diff was asked for.
    let mut answers = Vec::new();
    if changes.point.is_some() {
        for file in &changes.files {
            answers.push(diff_of(peer, session, &file.path).await?);
        }
    }
    if format.is_machine() {
        let all = Value::Array(answers.into_iter().map(|(value, _)| value).collect());
        return wrote(render_value(&all, format, out));
    }
    for line in standing_lines(&changes) {
        wrote(writeln!(err, "{line}"))?;
    }
    if changes.point.is_none() {
        for file in &changes.files {
            wrote(writeln!(err, "  {}", file_line(file)))?;
        }
    }
    for (_, answer) in &answers {
        wrote(print_diff(answer, out, err))?;
    }
    Ok(())
}

/// Asks for the diff of one file: the answer as it came, and read.
async fn diff_of(
    peer: &Peer,
    session: &str,
    path: &str,
) -> Result<(Value, SessionDiffResult), CliError> {
    let value = peer
        .request(
            methods::SESSION_DIFF,
            &SessionDiffParams {
                project_root: None,
                session_id: session.to_string(),
                path: path.to_string(),
            },
        )
        .await
        .map_err(CliError::contract)?;
    let answer = serde_json::from_value(value.clone()).map_err(CliError::internal)?;
    Ok((value, answer))
}

/// Writes one diff to stdout, and to stderr why any of it is missing.
fn print_diff(
    answer: &SessionDiffResult,
    out: &mut impl Write,
    err: &mut impl Write,
) -> std::io::Result<()> {
    let path = clean(&answer.path);
    if answer.secret {
        writeln!(
            err,
            "{path}: not printed: its name says it holds secrets; open it in your editor"
        )?;
    } else if answer.binary {
        writeln!(err, "{path}: binary, there is no text to print")?;
    }
    for line in answer.diff.lines() {
        writeln!(out, "{}", printable(line))?;
    }
    if answer.truncated {
        writeln!(err, "{path}: the diff was cut at the daemon's bound")?;
    }
    Ok(())
}

/// One file as one line: how it differs, its path and its counts.
#[must_use]
pub fn file_line(file: &ChangedFile) -> String {
    let sign = match file.kind {
        ChangeKind::Added => 'A',
        ChangeKind::Modified => 'M',
        ChangeKind::Deleted => 'D',
        ChangeKind::Renamed => 'R',
        ChangeKind::Touched => '?',
    };
    let mut line = match &file.old_path {
        Some(old) => format!("{sign} {} -> {}", clean(old), clean(&file.path)),
        None => format!("{sign} {}", clean(&file.path)),
    };
    match (file.added, file.removed) {
        (Some(added), Some(removed)) => line.push_str(&format!("  +{added} -{removed}")),
        // What was not counted is not shown as zero.
        _ if file.binary => line.push_str("  binary"),
        _ if file.kind == ChangeKind::Touched => {}
        _ => line.push_str("  not counted"),
    }
    if file.secret {
        line.push_str("  (holds secrets)");
    }
    line
}

/// What goes to stderr about a list: what it was compared with, or why with
/// nothing, and whether it is whole.
#[must_use]
pub fn standing_lines(changes: &SessionChangesResult) -> Vec<String> {
    let mut lines = Vec::new();
    match (&changes.point, changes.no_point) {
        (Some(point), _) => {
            let rev: String = point.rev.chars().take(12).collect();
            lines.push(match point.kind {
                ChangesPointKind::Checkpoint => {
                    let taken = point.taken_at.as_deref().unwrap_or("an unknown moment");
                    let by = match point.session_id.as_deref() {
                        Some(earlier) if earlier != changes.session_id => {
                            format!(" by the session it continues ({})", clean(earlier))
                        }
                        _ => String::new(),
                    };
                    format!(
                        "compared with the restore point taken at {}{by} ({rev}); it includes \
                         what you changed in the folder since then",
                        clean(taken)
                    )
                }
                ChangesPointKind::LaneBase => format!(
                    "compared with the base of its lane ({rev}); it includes what was changed \
                     in the lane by hand"
                ),
            });
            if changes.files.is_empty() {
                lines.push("this session has not changed any file".into());
            }
        }
        (None, reason) => {
            let reason = reason.unwrap_or(NoPointReason::NotTaken);
            lines.push(no_point_line(reason));
            lines.push(if changes.files.is_empty() {
                "its log names no file the agent wrote to".into()
            } else {
                "these are the files its log says the agent wrote to; there is no diff of them"
                    .into()
            });
        }
    }
    if changes.truncated {
        lines.push(format!(
            "{} files changed; the first {} are listed",
            changes.total,
            changes.files.len()
        ));
    }
    lines
}

/// Why there is no restore point, in words.
#[must_use]
pub fn no_point_line(reason: NoPointReason) -> String {
    let why = match reason {
        NoPointReason::NotAGitRepo => "the folder is not a git repository",
        NoPointReason::NoHistory => "the repository has no commit yet",
        NoPointReason::NotTaken => "this session took none",
        NoPointReason::Gone => "the one it took no longer exists",
        NoPointReason::TreeGone => "the folder the session ran in no longer exists",
    };
    format!("no restore point: {why}")
}

/// A line of a diff as a terminal can show it: the daemon already took the
/// control characters out, and what reorders a line or hides in it is written
/// as an escape. A tab stays a tab.
fn printable(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    for c in line.chars() {
        if (c.is_control() && c != '\t') || is_invisible_format(c) {
            out.push_str(&format!("\\u{{{:04x}}}", u32::from(c)));
        } else {
            out.push(c);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use meltemi_proto::ChangesPoint;

    fn file(path: &str, kind: ChangeKind) -> ChangedFile {
        ChangedFile {
            path: path.into(),
            kind,
            old_path: None,
            added: None,
            removed: None,
            binary: false,
            secret: false,
        }
    }

    fn answer(point: Option<ChangesPoint>, files: Vec<ChangedFile>) -> SessionChangesResult {
        SessionChangesResult {
            session_id: "sess-2".into(),
            tree: "/repo".into(),
            no_point: point.is_none().then_some(NoPointReason::NotAGitRepo),
            point,
            total: u32::try_from(files.len()).unwrap(),
            files,
            added: 0,
            removed: 0,
            truncated: false,
        }
    }

    #[test]
    fn a_file_is_one_line_with_its_kind_and_its_counts() {
        let counted = |kind, added, removed| ChangedFile {
            added: Some(added),
            removed: Some(removed),
            ..file("src/a.rs", kind)
        };
        assert_eq!(
            file_line(&counted(ChangeKind::Modified, 12, 3)),
            "M src/a.rs  +12 -3"
        );
        assert_eq!(
            file_line(&counted(ChangeKind::Added, 30, 0)),
            "A src/a.rs  +30 -0"
        );
        assert_eq!(
            file_line(&counted(ChangeKind::Deleted, 0, 40)),
            "D src/a.rs  +0 -40"
        );
        assert_eq!(
            file_line(&ChangedFile {
                old_path: Some("docs/draft.md".into()),
                added: Some(0),
                removed: Some(0),
                ..file("docs/final.md", ChangeKind::Renamed)
            }),
            "R docs/draft.md -> docs/final.md  +0 -0"
        );
        // What was not counted is said, never shown as zero.
        assert_eq!(
            file_line(&ChangedFile {
                binary: true,
                ..file("logo.png", ChangeKind::Added)
            }),
            "A logo.png  binary"
        );
        assert_eq!(
            file_line(&file("huge.sql", ChangeKind::Added)),
            "A huge.sql  not counted"
        );
        assert_eq!(
            file_line(&file("notes.md", ChangeKind::Touched)),
            "? notes.md"
        );
        assert_eq!(
            file_line(&ChangedFile {
                secret: true,
                ..counted(ChangeKind::Modified, 1, 1)
            }),
            "M src/a.rs  +1 -1  (holds secrets)"
        );
        // A name that would move the cursor is shown, not obeyed.
        assert_eq!(
            file_line(&file("a\u{1b}[2Jb\n.rs", ChangeKind::Touched)),
            "? a\\u{001b}[2Jb\\n.rs"
        );
    }

    #[test]
    fn what_it_was_compared_with_is_said_beside_the_list() {
        let point = |kind, session: Option<&str>| ChangesPoint {
            kind,
            rev: "0123456789abcdef0123456789abcdef01234567".into(),
            git_ref: None,
            taken_at: (kind == ChangesPointKind::Checkpoint)
                .then(|| "2026-12-24T10:42:00Z".to_string()),
            session_id: session.map(str::to_string),
        };
        let own = standing_lines(&answer(
            Some(point(ChangesPointKind::Checkpoint, Some("sess-2"))),
            vec![file("a.rs", ChangeKind::Modified)],
        ));
        assert_eq!(own.len(), 1, "{own:?}");
        assert!(
            own[0].contains("taken at 2026-12-24T10:42:00Z (0123456789ab)")
                && own[0].contains("what you changed in the folder"),
            "{own:?}"
        );
        assert!(!own[0].contains("continues"), "its own point: {own:?}");

        // A continuation says whose point it is; a lane says it is a base.
        let continued = standing_lines(&answer(
            Some(point(ChangesPointKind::Checkpoint, Some("sess-1"))),
            vec![],
        ));
        assert!(continued[0].contains("by the session it continues (sess-1)"));
        assert_eq!(continued[1], "this session has not changed any file");
        let lane = standing_lines(&answer(
            Some(point(ChangesPointKind::LaneBase, None)),
            vec![file("a.rs", ChangeKind::Added)],
        ));
        assert!(
            lane[0].contains("the base of its lane (0123456789ab)"),
            "{lane:?}"
        );

        // No point: why, and what the list then is.
        let none = standing_lines(&answer(None, vec![file("a.rs", ChangeKind::Touched)]));
        assert_eq!(
            none[0],
            "no restore point: the folder is not a git repository"
        );
        assert!(none[1].contains("the agent wrote to") && none[1].contains("no diff"));
        let nothing = standing_lines(&answer(None, vec![]));
        assert_eq!(nothing[1], "its log names no file the agent wrote to");

        // A list that was cut says how many there were.
        let mut cut = answer(
            Some(point(ChangesPointKind::Checkpoint, None)),
            vec![file("a.rs", ChangeKind::Modified)],
        );
        cut.truncated = true;
        cut.total = 5000;
        assert_eq!(
            standing_lines(&cut).last().map(String::as_str),
            Some("5000 files changed; the first 1 are listed")
        );
    }

    #[test]
    fn a_diff_is_printed_whole_and_what_is_missing_is_said_on_stderr() {
        let shown = SessionDiffResult {
            session_id: "sess-1".into(),
            path: "src/a.rs".into(),
            diff: "@@ -1 +1 @@\n-a\tb\n+a\u{202e}b\n".into(),
            truncated: true,
            binary: false,
            secret: false,
            no_point: None,
        };
        let (mut out, mut err) = (Vec::new(), Vec::new());
        print_diff(&shown, &mut out, &mut err).unwrap();
        assert_eq!(
            String::from_utf8(out).unwrap(),
            "@@ -1 +1 @@\n-a\tb\n+a\\u{202e}b\n",
            "a tab is a tab, and what would reorder the line is shown"
        );
        assert_eq!(
            String::from_utf8(err).unwrap(),
            "src/a.rs: the diff was cut at the daemon's bound\n"
        );

        for (binary, secret, said) in [(true, false, "binary"), (false, true, "holds secrets")] {
            let withheld = SessionDiffResult {
                diff: String::new(),
                truncated: false,
                binary,
                secret,
                ..shown.clone()
            };
            let (mut out, mut err) = (Vec::new(), Vec::new());
            print_diff(&withheld, &mut out, &mut err).unwrap();
            assert!(out.is_empty(), "nothing of it reaches stdout");
            assert!(String::from_utf8(err).unwrap().contains(said));
        }
    }
}
