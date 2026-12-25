// SPDX-License-Identifier: Apache-2.0

//! Drawing what the open session changed in its folder (paneles-a-un-gesto
//! D3): the reading of the race board, over files instead of lanes.
//!
//! One row per file with its sign, its word and its counts — never a sign
//! alone, so nothing here depends on colour or on Unicode — and the file in
//! focus unfolds its diff under its row, capped like a lane's. Above the list,
//! what it is compared with and since when; or, with no restore point, that
//! there is none and why, in words.

use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::text::Line;
use ratatui::widgets::{Paragraph, Wrap};

use meltemi_proto::{ChangedFile, ChangesPointKind, NoPointReason, SessionChangesResult};

use super::{RACE_DIFF_CAP, ShellCtx, pan, render_lines, short_rev};
use crate::shell::changes::{ChangesView, Word, kind_sign, kind_word, reason_word, word};
use crate::shell::glyphs;
use crate::shell::live::LiveData;

/// How many rows stay above the file in focus, so the list reads as a list
/// and not as one file at a time.
const ROWS_ABOVE: usize = 3;

pub(super) fn render(frame: &mut Frame, area: Rect, live: &LiveData, ctx: &ShellCtx) {
    let say = |w: Word| word(w, ctx.lang);
    let Some(view) = &live.changes else {
        let text = format!(
            "{} {}",
            glyphs::PENDING.text(&ctx.present),
            say(Word::Loading)
        );
        frame.render_widget(Paragraph::new(text).wrap(Wrap { trim: true }), area);
        return;
    };
    let mut lines: Vec<Line<'static>> = Vec::new();
    let Some(answer) = &view.answer else {
        // Nothing read yet: say it is being read, or why it could not be.
        lines.push(Line::styled(say(Word::Title), ctx.heading()));
        lines.push(Line::from(match &view.failed {
            Some(why) => say(Word::Failed).replace("{why}", why),
            None => format!(
                "{} {}",
                glyphs::PENDING.text(&ctx.present),
                say(Word::Loading)
            ),
        }));
        lines.push(Line::from(say(Word::Hint)));
        render_lines(frame, area, lines);
        return;
    };

    lines.push(Line::styled(heading(answer, view, ctx), ctx.heading()));
    for note in notes(answer, ctx) {
        lines.push(Line::from(note));
    }
    if let Some(why) = &view.failed {
        lines.push(Line::from(say(Word::Failed).replace("{why}", why)));
    }
    // The keys of the view, said where a long diff cannot push them off.
    lines.push(Line::from(say(Word::Hint)));
    lines.push(Line::from(""));

    // The list, from a few rows above the focus: the file in focus and its
    // diff always fit, however long the list is.
    let first = view.selected.saturating_sub(ROWS_ABOVE);
    let room = (area.height as usize).saturating_sub(lines.len());
    for (nth, file) in answer.files.iter().enumerate().skip(first) {
        let focused = nth == view.selected;
        let marker = if focused {
            glyphs::FOCUS.text(&ctx.present)
        } else {
            " "
        };
        let row = pan(&format!("{marker} {}", row(file, ctx)), live.h_scroll);
        lines.push(if focused {
            Line::styled(row, ctx.emphasis())
        } else {
            Line::from(row)
        });
        if focused && answer.point.is_some() {
            // What is left of the screen is the diff's, capped as a lane's is.
            let rows_shown = nth - first + 1;
            let cap = RACE_DIFF_CAP.min(room.saturating_sub(rows_shown + 2).max(4));
            unfold(&mut lines, view, file, cap, live.h_scroll, ctx);
        }
    }
    render_lines(frame, area, lines);
}

/// The first line: how many files, how much, and since when.
fn heading(answer: &SessionChangesResult, view: &ChangesView, ctx: &ShellCtx) -> String {
    let say = |w: Word| word(w, ctx.lang);
    let mut heading = format!(
        "{} — {}",
        say(Word::Title),
        say(Word::Files).replace("{n}", &answer.total.to_string())
    );
    let Some(point) = &answer.point else {
        return heading;
    };
    heading.push_str(&format!(" · +{} -{}", answer.added, answer.removed));
    let since = match point.kind {
        ChangesPointKind::LaneBase => say(Word::LaneBase).to_string(),
        ChangesPointKind::Checkpoint => {
            let when = moment(point.taken_at.as_deref().unwrap_or("?"));
            match point.session_id.as_deref() {
                // A continuation compares from the point of the stretch it
                // continues, and says whose it is.
                Some(earlier) if earlier != view.session_id => say(Word::SinceEarlier)
                    .replace("{when}", &when)
                    .replace("{session}", &earlier.chars().take(8).collect::<String>()),
                _ => say(Word::Since).replace("{when}", &when),
            }
        }
    };
    heading.push_str(&format!(" · {since} ({})", short_rev(&point.rev)));
    if !answer.files.is_empty() {
        heading.push_str(&format!(" · {}/{}", view.selected + 1, answer.files.len()));
    }
    heading
}

/// What is said under the heading: whose changes these are, or that there is
/// no point and why, and whether the list is whole.
fn notes(answer: &SessionChangesResult, ctx: &ShellCtx) -> Vec<String> {
    let say = |w: Word| word(w, ctx.lang);
    let mut notes = Vec::new();
    match &answer.point {
        Some(point) => {
            notes.push(
                say(match point.kind {
                    ChangesPointKind::Checkpoint => Word::IncludesYours,
                    ChangesPointKind::LaneBase => Word::IncludesByHand,
                })
                .to_string(),
            );
            if answer.files.is_empty() {
                notes.push(say(Word::Nothing).to_string());
            }
        }
        None => {
            let reason = answer.no_point.unwrap_or(NoPointReason::NotTaken);
            notes.push(say(Word::NoPoint).replace("{why}", say(reason_word(reason))));
            notes.push(
                say(if answer.files.is_empty() {
                    Word::NothingTouched
                } else {
                    Word::Touched
                })
                .to_string(),
            );
        }
    }
    if answer.truncated {
        notes.push(
            say(Word::Cut)
                .replace("{total}", &answer.total.to_string())
                .replace("{n}", &answer.files.len().to_string()),
        );
    }
    notes
}

/// One file: its sign, its path, its counts and its word.
fn row(file: &ChangedFile, ctx: &ShellCtx) -> String {
    let say = |w: Word| word(w, ctx.lang);
    let path = match &file.old_path {
        Some(old) => format!("{} -> {}", plain(old), plain(&file.path)),
        None => plain(&file.path),
    };
    let mut row = format!("{} {path}", kind_sign(file.kind));
    match (file.added, file.removed) {
        (Some(added), Some(removed)) => row.push_str(&format!("  +{added} -{removed}")),
        _ if file.binary => {}
        _ if file.kind == meltemi_proto::ChangeKind::Touched => {}
        _ => row.push_str(&format!("  {}", say(Word::NotCounted))),
    }
    row.push_str(&format!("  {}", say(kind_word(file.kind))));
    if file.binary {
        row.push_str(&format!(" · {}", say(Word::Binary)));
    }
    if file.secret {
        row.push_str(&format!(" · {}", say(Word::Secret)));
    }
    row
}

/// The diff of the file in focus, under its row: its lines up to the cap and
/// how many are left, or in words why there is nothing to show.
fn unfold(
    lines: &mut Vec<Line<'static>>,
    view: &ChangesView,
    file: &ChangedFile,
    cap: usize,
    h_scroll: usize,
    ctx: &ShellCtx,
) {
    let say = |w: Word| word(w, ctx.lang);
    let Some(diff) = view.diffs.get(&file.path) else {
        lines.push(Line::from(format!("    {}", say(Word::DiffLoading))));
        return;
    };
    for line in diff.diff.lines().take(cap) {
        lines.push(Line::from(pan(&format!("    {}", plain(line)), h_scroll)));
    }
    let withheld = diff.diff.lines().count().saturating_sub(cap);
    if withheld > 0 {
        lines.push(Line::from(format!("    ... +{withheld} ")));
    }
    let why = if diff.secret {
        Some(Word::DiffSecret)
    } else if diff.binary {
        Some(Word::DiffBinary)
    } else if diff.truncated {
        Some(Word::DiffCut)
    } else if diff.diff.trim().is_empty() {
        Some(Word::DiffNone)
    } else {
        None
    };
    if let Some(why) = why {
        lines.push(Line::from(format!("    {}", say(why))));
    }
}

/// A moment of the contract as a person reads it: the day and the minute, in
/// the zone it was given in.
fn moment(taken_at: &str) -> String {
    match taken_at.split_once('T') {
        Some((day, time)) if time.len() >= 5 && time.ends_with('Z') => {
            format!("{day} {} UTC", &time[..5])
        }
        _ => taken_at.to_string(),
    }
}

/// Text from a file's name or content as a cell can hold it: a tab is spaces,
/// and nothing a terminal would obey is passed on.
fn plain(text: &str) -> String {
    text.chars()
        .flat_map(|c| {
            let shown: Vec<char> = match c {
                '\t' => vec![' '; 4],
                c if c.is_control() => vec!['?'],
                c => vec![c],
            };
            shown
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use ratatui::Terminal;
    use ratatui::backend::TestBackend;

    use crate::shell::keymap::Action;
    use crate::shell::live::{SessionRow, Update};
    use crate::shell::messages::Lang;
    use crate::shell::present::{Presentation, PresentationEnv};
    use crate::shell::state::{Drill, ShellState};
    use meltemi_proto::{ChangeKind, ChangesPoint, SessionDiffResult, SessionState};

    fn ctx(lang: Lang, ascii: bool) -> ShellCtx {
        ShellCtx {
            present: Presentation::resolve(&PresentationEnv {
                ascii_flag: ascii,
                no_color: ascii.then(|| "1".to_string()),
                lang: Some("es.UTF-8".into()),
                ..Default::default()
            }),
            lang,
            project: false,
            via: None,
        }
    }

    fn draw(state: &ShellState, live: &LiveData, ctx: &ShellCtx) -> String {
        let mut terminal = Terminal::new(TestBackend::new(120, 40)).unwrap();
        terminal
            .draw(|frame| super::super::render(frame, state, live, ctx))
            .unwrap();
        let buffer = terminal.backend().buffer().clone();
        let mut out = String::new();
        for y in 0..buffer.area.height {
            for x in 0..buffer.area.width {
                out.push_str(buffer[(x, y)].symbol());
            }
            out.push('\n');
        }
        out
    }

    fn file(path: &str, kind: ChangeKind, added: u32, removed: u32) -> ChangedFile {
        ChangedFile {
            path: path.into(),
            kind,
            old_path: None,
            added: Some(added),
            removed: Some(removed),
            binary: false,
            secret: false,
        }
    }

    fn answer(point: Option<ChangesPoint>, files: Vec<ChangedFile>) -> SessionChangesResult {
        SessionChangesResult {
            session_id: "s1".into(),
            tree: "/repo".into(),
            no_point: point.is_none().then_some(NoPointReason::NotAGitRepo),
            point,
            total: u32::try_from(files.len()).unwrap(),
            added: files.iter().filter_map(|f| f.added).map(u64::from).sum(),
            removed: files.iter().filter_map(|f| f.removed).map(u64::from).sum(),
            files,
            truncated: false,
        }
    }

    fn checkpoint() -> ChangesPoint {
        ChangesPoint {
            kind: ChangesPointKind::Checkpoint,
            rev: "0123456789abcdef0123".into(),
            git_ref: None,
            taken_at: Some("2026-12-24T10:42:07Z".into()),
            session_id: Some("s1".into()),
        }
    }

    fn diff_of(path: &str, diff: &str) -> SessionDiffResult {
        SessionDiffResult {
            session_id: "s1".into(),
            path: path.into(),
            diff: diff.into(),
            truncated: false,
            binary: false,
            secret: false,
            no_point: None,
        }
    }

    /// A connected shell on the detail of its one session, `s1`.
    fn in_the_detail() -> (ShellState, LiveData) {
        let mut live = LiveData::new();
        live.apply(Update::Conn(super::super::ConnState::Connected {
            version: "0.2.0".into(),
            uptime_s: 1,
            sessions: 1,
        }));
        live.apply(Update::Sessions(vec![SessionRow {
            id: "s1".into(),
            agent: "mock-agent".into(),
            state: SessionState::Active,
            project_root: "/repo".into(),
            resumable: false,
            agent_id: None,
            profile: None,
            profile_label: None,
            title: None,
            mode: None,
            model: None,
            started_at: "2026-12-24T10:42:00Z".into(),
            ended_at: None,
        }]));
        let mut state = ShellState::new();
        state.reduce(Action::DrillIn);
        (state, live)
    }

    /// The same shell with the changes open and this answer read into them.
    fn with_changes(answer: SessionChangesResult) -> (ShellState, LiveData) {
        let (mut state, mut live) = in_the_detail();
        state.reduce(Action::Local('c'));
        assert_eq!(state.drill(), Some(&Drill::Changes));
        let (commands, _sent) = tokio::sync::mpsc::unbounded_channel();
        crate::shell::changes::open(&mut live, &commands);
        live.apply(Update::Changes {
            session_id: "s1".into(),
            answer: Ok(Box::new(answer)),
        });
        (state, live)
    }

    // Scenario: La tecla abre los cambios
    #[test]
    fn the_key_is_announced_in_the_session_and_lists_the_files_with_kind_and_counts() {
        // The session's own foot announces the key, in both languages.
        let (state, live) = in_the_detail();
        assert!(draw(&state, &live, &ctx(Lang::Es, false)).contains("c cambios"));
        assert!(draw(&state, &live, &ctx(Lang::En, false)).contains("c changes"));

        let (state, mut live) = with_changes(answer(
            Some(checkpoint()),
            vec![
                file("docs/plan.md", ChangeKind::Added, 30, 0),
                file("src/cart/total.ts", ChangeKind::Modified, 12, 3),
                file("src/old.rs", ChangeKind::Deleted, 0, 40),
                ChangedFile {
                    old_path: Some("docs/draft.md".into()),
                    ..file("docs/final.md", ChangeKind::Renamed, 0, 0)
                },
            ],
        ));
        live.apply(Update::ChangesDiff {
            session_id: "s1".into(),
            diff: Box::new(diff_of(
                "docs/plan.md",
                "diff --git a/docs/plan.md b/docs/plan.md\n@@ -0,0 +1,2 @@\n+# Plan\n+\tfirst\n",
            )),
        });
        let out = draw(&state, &live, &ctx(Lang::Es, false));
        // Each file with its sign, its counts and its word.
        for row in [
            "A docs/plan.md  +30 -0  añadido",
            "M src/cart/total.ts  +12 -3  modificado",
            "D src/old.rs  +0 -40  borrado",
            "R docs/draft.md -> docs/final.md  +0 -0  renombrado",
        ] {
            assert!(out.contains(row), "`{row}` is listed: {out}");
        }
        // How many, how much, since when and against what.
        assert!(out.contains("Cambios — 4 archivo(s) · +42 -43"), "{out}");
        assert!(
            out.contains("desde 2026-12-24 10:42 UTC (0123456789ab)"),
            "it says since when it compares: {out}"
        );
        assert!(
            out.contains("Incluye lo que tú cambiaste en la carpeta"),
            "{out}"
        );
        // The file in focus opens its diff under its row, as a lane does.
        assert!(out.contains("▸ A docs/plan.md"), "{out}");
        assert!(
            out.contains("    +# Plan") && out.contains("    +    first"),
            "{out}"
        );
        // And the view says its own keys.
        assert!(
            out.contains("j/k archivo") && out.contains("r actualizar"),
            "{out}"
        );

        // In English, and without Unicode or colour, it reads the same.
        let plain = draw(&state, &live, &ctx(Lang::En, true));
        assert!(
            plain.contains("> A docs/plan.md  +30 -0  added")
                && plain.contains("since 2026-12-24 10:42 UTC"),
            "{plain}"
        );
        assert!(
            !plain.contains('▸'),
            "the focus has its ASCII twin: {plain}"
        );
    }

    // Scenario: Sin punto de restauración se dice en el shell
    #[test]
    fn without_a_restore_point_it_says_so_in_words_and_lists_what_the_agent_touched() {
        let touched = ChangedFile {
            added: None,
            removed: None,
            ..file("docs/plan.md", ChangeKind::Touched, 0, 0)
        };
        let (state, live) = with_changes(answer(None, vec![touched]));
        let out = draw(&state, &live, &ctx(Lang::Es, false));
        assert!(
            out.contains(
                "Esta sesión no tiene punto de restauración: la carpeta no es un repositorio git."
            ),
            "it says there is none, and why: {out}"
        );
        assert!(
            out.contains("Se listan los archivos que el agente tocó, según el registro."),
            "{out}"
        );
        assert!(out.contains("? docs/plan.md  tocado"), "{out}");
        assert!(
            !out.contains("leyendo el diff"),
            "there is no diff to wait for: {out}"
        );

        // A log that names nothing says that too, rather than an empty list.
        let (state, live) = with_changes(answer(None, vec![]));
        let out = draw(&state, &live, &ctx(Lang::En, false));
        assert!(out.contains("This session has no restore point"), "{out}");
        assert!(
            out.contains("Its log names no file the agent touched."),
            "{out}"
        );
    }

    #[test]
    fn what_cannot_be_shown_is_said_in_words_under_its_file() {
        let secret = ChangedFile {
            secret: true,
            ..file(".env", ChangeKind::Modified, 1, 1)
        };
        let binary = ChangedFile {
            binary: true,
            added: None,
            removed: None,
            ..file("logo.png", ChangeKind::Added, 0, 0)
        };
        let (state, mut live) = with_changes(answer(Some(checkpoint()), vec![secret, binary]));
        // Before its diff arrives the focused file says it is being read.
        assert!(draw(&state, &live, &ctx(Lang::Es, false)).contains("leyendo el diff..."));
        live.apply(Update::ChangesDiff {
            session_id: "s1".into(),
            diff: Box::new(SessionDiffResult {
                secret: true,
                ..diff_of(".env", "")
            }),
        });
        let out = draw(&state, &live, &ctx(Lang::Es, false));
        assert!(
            out.contains("M .env  +1 -1  modificado · guarda secretos"),
            "{out}"
        );
        assert!(
            out.contains("no se muestra: su nombre dice que guarda secretos"),
            "{out}"
        );
        assert!(out.contains("A logo.png  añadido · binario"), "{out}");

        // A long diff is capped, says how much is left, and a diff the daemon
        // cut says that as well.
        let long: String = (0..300).map(|n| format!("+line {n}\n")).collect();
        let (state, mut live) = with_changes(answer(
            Some(checkpoint()),
            vec![file("big.txt", ChangeKind::Added, 300, 0)],
        ));
        live.apply(Update::ChangesDiff {
            session_id: "s1".into(),
            diff: Box::new(SessionDiffResult {
                truncated: true,
                ..diff_of("big.txt", &long)
            }),
        });
        let out = draw(&state, &live, &ctx(Lang::Es, false));
        assert!(
            out.contains("+line 0") && !out.contains("+line 299"),
            "{out}"
        );
        assert!(out.contains("... +"), "what is left is counted: {out}");

        // Nothing changed is a sentence, not a blank.
        let (state, live) = with_changes(answer(Some(checkpoint()), vec![]));
        let out = draw(&state, &live, &ctx(Lang::Es, false));
        assert!(
            out.contains("Esta sesión no ha cambiado ningún archivo."),
            "{out}"
        );
    }

    #[test]
    fn a_lane_and_a_continuation_say_what_they_are_compared_with() {
        let lane = ChangesPoint {
            kind: ChangesPointKind::LaneBase,
            taken_at: None,
            session_id: None,
            ..checkpoint()
        };
        let (state, live) = with_changes(answer(
            Some(lane),
            vec![file("task.md", ChangeKind::Added, 3, 0)],
        ));
        let out = draw(&state, &live, &ctx(Lang::Es, false));
        assert!(
            out.contains("contra la base de su calle (0123456789ab)"),
            "{out}"
        );
        assert!(
            out.contains("Incluye lo que se cambió a mano en la calle."),
            "{out}"
        );

        let earlier = ChangesPoint {
            session_id: Some("9f8e7d6c-aaaa".into()),
            ..checkpoint()
        };
        let (state, live) = with_changes(answer(Some(earlier), vec![]));
        let out = draw(&state, &live, &ctx(Lang::Es, false));
        assert!(
            out.contains("el punto del tramo anterior 9f8e7d6c"),
            "it says whose point it is: {out}"
        );
    }

    #[test]
    fn a_name_or_a_line_a_terminal_would_obey_is_shown_plain() {
        assert_eq!(plain("a\tb"), "a    b");
        assert_eq!(plain("x\u{1b}[2Jy\r"), "x?[2Jy?");
        assert_eq!(moment("2026-12-24T10:42:07Z"), "2026-12-24 10:42 UTC");
        assert_eq!(moment("yesterday"), "yesterday");
    }
}
