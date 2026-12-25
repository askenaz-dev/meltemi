// SPDX-License-Identifier: Apache-2.0

//! What the open session changed in its folder, in the shell
//! (paneles-a-un-gesto D3).
//!
//! `c` in a session's detail opens the list of files that differ from its
//! restore point, and the file in focus opens its diff — the reading of the
//! race board: one row per item, the focused one unfolded and capped, `j`/`k`
//! to walk and the arrows to pan. It is read by contract (`session/changes`,
//! `session/diff`): the shell never looks at the folder itself.
//!
//! This module holds what the view keeps and what it asks for; drawing it is
//! `render::changes`. Its words live here, in both languages, with the same
//! completeness check the shell's catalog has.

use std::collections::HashMap;

use tokio::sync::mpsc::UnboundedSender;

use meltemi_client::rpc::Peer;
use meltemi_proto::{
    ChangeKind, ChangedFile, NoPointReason, SessionChangesParams, SessionChangesResult,
    SessionDiffParams, SessionDiffResult, methods,
};

use crate::shell::conn::Command;
use crate::shell::keymap::{Action, Direction};
use crate::shell::live::{LiveData, Update};
use crate::shell::messages::Lang;
use crate::shell::state::{Drill, ShellState};

/// The changes of one session, as the shell holds them while the view is open.
#[derive(Debug, Clone, Default)]
pub struct ChangesView {
    /// The session they were asked of.
    pub session_id: String,
    /// The daemon's answer; absent while the first one is on its way.
    pub answer: Option<SessionChangesResult>,
    /// Why the last reading failed, in the daemon's words, when it did.
    pub failed: Option<String>,
    /// The file the keyboard is on.
    pub selected: usize,
    /// The diffs read so far, by path. A reading of the list forgets them: a
    /// file that changed again has another diff.
    pub diffs: HashMap<String, SessionDiffResult>,
}

impl ChangesView {
    fn files(&self) -> &[ChangedFile] {
        self.answer.as_ref().map_or(&[], |answer| &answer.files)
    }

    /// The file in focus, when there is one.
    #[must_use]
    pub fn focused(&self) -> Option<&ChangedFile> {
        self.files().get(self.selected)
    }

    /// Whether the focused file has a diff to ask for: there is a point to
    /// take it from, and it was not read yet.
    fn wants_diff(&self) -> Option<&str> {
        let answer = self.answer.as_ref()?;
        answer.point.as_ref()?;
        let path = self.focused()?.path.as_str();
        (!self.diffs.contains_key(path)).then_some(path)
    }

    /// Takes a reading of the list. The selection stays on the same file when
    /// it is still there, and never points past the end.
    pub fn read(&mut self, answer: Result<SessionChangesResult, String>) {
        match answer {
            Ok(answer) => {
                let on = self.focused().map(|file| file.path.clone());
                let at = on.and_then(|on| answer.files.iter().position(|file| file.path == on));
                self.selected = at
                    .unwrap_or(self.selected)
                    .min(answer.files.len().saturating_sub(1));
                self.answer = Some(answer);
                self.failed = None;
                self.diffs.clear();
            }
            Err(error) => self.failed = Some(error),
        }
    }

    /// Walks the files, clamped at both ends.
    fn walk(&mut self, down: bool) {
        let last = self.files().len().saturating_sub(1);
        self.selected = if down {
            (self.selected + 1).min(last)
        } else {
            self.selected.saturating_sub(1)
        };
    }
}

/// Opens the view on the selected session, or reads it again: the list is
/// asked for, and the diff of the file in focus with it.
pub fn open(live: &mut LiveData, commands: &UnboundedSender<Command>) {
    let Some(session_id) = live.selected_session().map(|row| row.id.clone()) else {
        return;
    };
    // The same session read again keeps what is on screen until the answer
    // comes; another session starts from nothing.
    let view = live
        .changes
        .take()
        .filter(|view| view.session_id == session_id)
        .unwrap_or_else(|| ChangesView {
            session_id: session_id.clone(),
            ..ChangesView::default()
        });
    let focus = view.focused().map(|file| file.path.clone());
    live.changes = Some(view);
    live.h_scroll = 0;
    let _ = commands.send(Command::SessionChanges { session_id, focus });
}

/// Takes the keys the view owns while it is open: `j`/`k` and the vertical
/// arrows walk the files, the horizontal ones pan. `true` when the key was one
/// of them, and then nothing else acts on it.
pub fn owns(
    state: &ShellState,
    live: &mut LiveData,
    action: &Action,
    commands: &UnboundedSender<Command>,
) -> bool {
    if state.top_overlay().is_some() || !matches!(state.drill(), Some(Drill::Changes)) {
        return false;
    }
    let down = match action {
        Action::Move(Direction::Down) | Action::Local('j') => true,
        Action::Move(Direction::Up) | Action::Local('k') => false,
        Action::Move(Direction::Right) => {
            live.scroll_horizontal(true);
            return true;
        }
        Action::Move(Direction::Left) => {
            live.scroll_horizontal(false);
            return true;
        }
        _ => return false,
    };
    if let Some(view) = live.changes.as_mut() {
        view.walk(down);
        // The diff of a file is read the first time the focus lands on it.
        if let Some(path) = view.wants_diff() {
            let _ = commands.send(Command::SessionDiff {
                session_id: view.session_id.clone(),
                path: path.to_string(),
            });
        }
    }
    true
}

/// Reads the list for the view (`session/changes`) and, with it, the diff of
/// the file that will be in focus: `focus` when it is still listed, the first
/// file otherwise. One request from the shell, so the view never shows a list
/// whose focused row is still waiting to be asked for.
pub async fn fetch(
    peer: &Peer,
    updates: &UnboundedSender<Update>,
    session_id: &str,
    focus: Option<&str>,
) {
    let params = SessionChangesParams {
        project_root: None,
        session_id: session_id.to_string(),
    };
    let answer = match peer.request(methods::SESSION_CHANGES, &params).await {
        Ok(value) => {
            serde_json::from_value::<SessionChangesResult>(value).map_err(|e| e.to_string())
        }
        Err(error) => Err(error.to_string()),
    };
    let first = answer.as_ref().ok().and_then(|answer| {
        answer.point.as_ref()?;
        let listed = |path: &&str| answer.files.iter().any(|file| file.path == *path);
        focus
            .filter(listed)
            .or_else(|| answer.files.first().map(|file| file.path.as_str()))
            .map(str::to_string)
    });
    let _ = updates.send(Update::Changes {
        session_id: session_id.to_string(),
        answer: answer.map(Box::new),
    });
    if let Some(path) = first {
        fetch_diff(peer, updates, session_id, &path).await;
    }
}

/// Reads the diff of one file for the view (`session/diff`).
pub async fn fetch_diff(
    peer: &Peer,
    updates: &UnboundedSender<Update>,
    session_id: &str,
    path: &str,
) {
    let params = SessionDiffParams {
        project_root: None,
        session_id: session_id.to_string(),
        path: path.to_string(),
    };
    match peer.request(methods::SESSION_DIFF, &params).await {
        Ok(value) => {
            if let Ok(diff) = serde_json::from_value::<SessionDiffResult>(value) {
                let _ = updates.send(Update::ChangesDiff {
                    session_id: session_id.to_string(),
                    diff: Box::new(diff),
                });
            }
        }
        Err(error) => {
            let _ = updates.send(Update::Notice(format!("session/diff: {error}")));
        }
    }
}

/// The words of the view.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Word {
    Title,
    Loading,
    Failed,
    Files,
    Since,
    SinceEarlier,
    LaneBase,
    IncludesYours,
    IncludesByHand,
    Nothing,
    NoPoint,
    NotAGitRepo,
    NoHistory,
    NotTaken,
    Gone,
    TreeGone,
    Touched,
    NothingTouched,
    Cut,
    Added,
    Modified,
    Deleted,
    Renamed,
    TouchedKind,
    Binary,
    Secret,
    NotCounted,
    DiffLoading,
    DiffBinary,
    DiffSecret,
    DiffCut,
    DiffNone,
    Hint,
    Key,
}

/// Every word, for the completeness test.
pub const WORDS: &[Word] = &[
    Word::Title,
    Word::Loading,
    Word::Failed,
    Word::Files,
    Word::Since,
    Word::SinceEarlier,
    Word::LaneBase,
    Word::IncludesYours,
    Word::IncludesByHand,
    Word::Nothing,
    Word::NoPoint,
    Word::NotAGitRepo,
    Word::NoHistory,
    Word::NotTaken,
    Word::Gone,
    Word::TreeGone,
    Word::Touched,
    Word::NothingTouched,
    Word::Cut,
    Word::Added,
    Word::Modified,
    Word::Deleted,
    Word::Renamed,
    Word::TouchedKind,
    Word::Binary,
    Word::Secret,
    Word::NotCounted,
    Word::DiffLoading,
    Word::DiffBinary,
    Word::DiffSecret,
    Word::DiffCut,
    Word::DiffNone,
    Word::Hint,
    Word::Key,
];

/// A word in a language. `{…}` marks what the view fills in.
#[must_use]
pub fn word(word: Word, lang: Lang) -> &'static str {
    match (word, lang) {
        (Word::Title, Lang::Es) => "Cambios",
        (Word::Title, Lang::En) => "Changes",
        (Word::Loading, Lang::Es) => "leyendo los cambios de la sesión...",
        (Word::Loading, Lang::En) => "reading the session's changes...",
        (Word::Failed, Lang::Es) => "no se pudieron leer los cambios: {why}",
        (Word::Failed, Lang::En) => "the changes could not be read: {why}",
        (Word::Files, Lang::Es) => "{n} archivo(s)",
        (Word::Files, Lang::En) => "{n} file(s)",
        (Word::Since, Lang::Es) => "desde {when}",
        (Word::Since, Lang::En) => "since {when}",
        (Word::SinceEarlier, Lang::Es) => "desde {when}, el punto del tramo anterior {session}",
        (Word::SinceEarlier, Lang::En) => {
            "since {when}, the point of the earlier stretch {session}"
        }
        (Word::LaneBase, Lang::Es) => "contra la base de su calle",
        (Word::LaneBase, Lang::En) => "against the base of its lane",
        (Word::IncludesYours, Lang::Es) => {
            "Incluye lo que tú cambiaste en la carpeta desde entonces."
        }
        (Word::IncludesYours, Lang::En) => "It includes what you changed in the folder since then.",
        (Word::IncludesByHand, Lang::Es) => "Incluye lo que se cambió a mano en la calle.",
        (Word::IncludesByHand, Lang::En) => "It includes what was changed in the lane by hand.",
        (Word::Nothing, Lang::Es) => "Esta sesión no ha cambiado ningún archivo.",
        (Word::Nothing, Lang::En) => "This session has not changed any file.",
        (Word::NoPoint, Lang::Es) => "Esta sesión no tiene punto de restauración: {why}.",
        (Word::NoPoint, Lang::En) => "This session has no restore point: {why}.",
        (Word::NotAGitRepo, Lang::Es) => "la carpeta no es un repositorio git",
        (Word::NotAGitRepo, Lang::En) => "the folder is not a git repository",
        (Word::NoHistory, Lang::Es) => "el repositorio todavía no tiene ningún commit",
        (Word::NoHistory, Lang::En) => "the repository has no commit yet",
        (Word::NotTaken, Lang::Es) => "la sesión no tomó ninguno",
        (Word::NotTaken, Lang::En) => "the session took none",
        (Word::Gone, Lang::Es) => "el que tomó ya no existe",
        (Word::Gone, Lang::En) => "the one it took no longer exists",
        (Word::TreeGone, Lang::Es) => "la carpeta en que corrió ya no existe",
        (Word::TreeGone, Lang::En) => "the folder it ran in no longer exists",
        (Word::Touched, Lang::Es) => {
            "Se listan los archivos que el agente tocó, según el registro. No hay diff."
        }
        (Word::Touched, Lang::En) => {
            "These are the files the agent touched, by its log. There is no diff."
        }
        (Word::NothingTouched, Lang::Es) => {
            "El registro no nombra ningún archivo que el agente haya tocado."
        }
        (Word::NothingTouched, Lang::En) => "Its log names no file the agent touched.",
        (Word::Cut, Lang::Es) => "{total} archivos cambiaron; se listan los primeros {n}.",
        (Word::Cut, Lang::En) => "{total} files changed; the first {n} are listed.",
        (Word::Added, Lang::Es) => "añadido",
        (Word::Added, Lang::En) => "added",
        (Word::Modified, Lang::Es) => "modificado",
        (Word::Modified, Lang::En) => "modified",
        (Word::Deleted, Lang::Es) => "borrado",
        (Word::Deleted, Lang::En) => "deleted",
        (Word::Renamed, Lang::Es) => "renombrado",
        (Word::Renamed, Lang::En) => "renamed",
        (Word::TouchedKind, Lang::Es) => "tocado",
        (Word::TouchedKind, Lang::En) => "touched",
        (Word::Binary, Lang::Es) => "binario",
        (Word::Binary, Lang::En) => "binary",
        (Word::Secret, Lang::Es) => "guarda secretos",
        (Word::Secret, Lang::En) => "holds secrets",
        (Word::NotCounted, Lang::Es) => "sin contar",
        (Word::NotCounted, Lang::En) => "not counted",
        (Word::DiffLoading, Lang::Es) => "leyendo el diff...",
        (Word::DiffLoading, Lang::En) => "reading the diff...",
        (Word::DiffBinary, Lang::Es) => "binario: no hay texto que mostrar",
        (Word::DiffBinary, Lang::En) => "binary: there is no text to show",
        (Word::DiffSecret, Lang::Es) => {
            "no se muestra: su nombre dice que guarda secretos; ábrelo en tu editor"
        }
        (Word::DiffSecret, Lang::En) => {
            "not shown: its name says it holds secrets; open it in your editor"
        }
        (Word::DiffCut, Lang::Es) => "el diff se cortó en el tope del daemon",
        (Word::DiffCut, Lang::En) => "the diff was cut at the daemon's bound",
        (Word::DiffNone, Lang::Es) => "(sin diff)",
        (Word::DiffNone, Lang::En) => "(no diff)",
        (Word::Hint, Lang::Es) => {
            "j/k archivo | flechas panear | r actualizar | Esc volver a la sesión"
        }
        (Word::Hint, Lang::En) => "j/k file | arrows pan | r refresh | Esc back to the session",
        (Word::Key, Lang::Es) => "c cambios",
        (Word::Key, Lang::En) => "c changes",
    }
}

/// The word that goes with a file's sign: a state is never a sign alone.
#[must_use]
pub fn kind_word(kind: ChangeKind) -> Word {
    match kind {
        ChangeKind::Added => Word::Added,
        ChangeKind::Modified => Word::Modified,
        ChangeKind::Deleted => Word::Deleted,
        ChangeKind::Renamed => Word::Renamed,
        ChangeKind::Touched => Word::TouchedKind,
    }
}

/// The sign of a file, the one `meltemi changes` prints.
#[must_use]
pub fn kind_sign(kind: ChangeKind) -> char {
    match kind {
        ChangeKind::Added => 'A',
        ChangeKind::Modified => 'M',
        ChangeKind::Deleted => 'D',
        ChangeKind::Renamed => 'R',
        ChangeKind::Touched => '?',
    }
}

/// Why there is no point, as a word.
#[must_use]
pub fn reason_word(reason: NoPointReason) -> Word {
    match reason {
        NoPointReason::NotAGitRepo => Word::NotAGitRepo,
        NoPointReason::NoHistory => Word::NoHistory,
        NoPointReason::NotTaken => Word::NotTaken,
        NoPointReason::Gone => Word::Gone,
        NoPointReason::TreeGone => Word::TreeGone,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shell::live::SessionRow;
    use meltemi_proto::{ChangesPoint, ChangesPointKind};
    use tokio::sync::mpsc::unbounded_channel;

    fn file(path: &str) -> ChangedFile {
        ChangedFile {
            path: path.into(),
            kind: ChangeKind::Modified,
            old_path: None,
            added: Some(1),
            removed: Some(0),
            binary: false,
            secret: false,
        }
    }

    fn answer(paths: &[&str], point: bool) -> SessionChangesResult {
        SessionChangesResult {
            session_id: "s1".into(),
            tree: "/repo".into(),
            point: point.then(|| ChangesPoint {
                kind: ChangesPointKind::Checkpoint,
                rev: "0123456789abcdef".into(),
                git_ref: None,
                taken_at: Some("2026-12-24T10:42:00Z".into()),
                session_id: Some("s1".into()),
            }),
            no_point: (!point).then_some(NoPointReason::NotAGitRepo),
            files: paths.iter().map(|path| file(path)).collect(),
            total: u32::try_from(paths.len()).unwrap(),
            added: 0,
            removed: 0,
            truncated: false,
        }
    }

    /// A shell drilled into the detail of its one session.
    fn in_the_detail() -> (ShellState, LiveData) {
        let mut state = ShellState::new();
        let mut live = LiveData::new();
        live.apply(Update::Sessions(vec![SessionRow {
            id: "s1".into(),
            agent: "mock-agent".into(),
            state: meltemi_proto::SessionState::Active,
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
        state.reduce(Action::DrillIn);
        assert_eq!(state.drill(), Some(&Drill::Session));
        (state, live)
    }

    // Scenario: La tecla abre los cambios
    #[test]
    fn the_key_opens_the_changes_of_the_open_session_and_esc_returns_to_it() {
        let (mut state, mut live) = in_the_detail();
        let (commands, mut sent) = unbounded_channel();

        // `c` is the key: it opens the view and asks the daemon by contract.
        let effect = state.reduce(Action::Local('c'));
        assert_eq!(effect, Some(crate::shell::state::Effect::SessionChanges));
        assert_eq!(state.drill(), Some(&Drill::Changes));
        open(&mut live, &commands);
        match sent.try_recv().expect("the list is asked for") {
            Command::SessionChanges { session_id, focus } => {
                assert_eq!(session_id, "s1");
                assert_eq!(focus, None, "nothing was in focus yet");
            }
            other => panic!("expected the changes to be read, got {other:?}"),
        }
        assert!(live.changes.as_ref().is_some_and(|v| v.answer.is_none()));

        // The list arrives; the keys the view owns walk it and ask for the
        // diff of each file the first time the focus lands on it.
        live.apply(Update::Changes {
            session_id: "s1".into(),
            answer: Ok(Box::new(answer(&["a.rs", "b.rs", "c.rs"], true))),
        });
        assert!(owns(&state, &mut live, &Action::Local('j'), &commands));
        assert_eq!(live.changes.as_ref().unwrap().selected, 1);
        match sent.try_recv().expect("the diff of the focused file") {
            Command::SessionDiff { session_id, path } => {
                assert_eq!((session_id.as_str(), path.as_str()), ("s1", "b.rs"));
            }
            other => panic!("expected a diff to be read, got {other:?}"),
        }
        live.apply(Update::ChangesDiff {
            session_id: "s1".into(),
            diff: Box::new(SessionDiffResult {
                session_id: "s1".into(),
                path: "b.rs".into(),
                diff: "+b\n".into(),
                truncated: false,
                binary: false,
                secret: false,
                no_point: None,
            }),
        });
        // Back on a file already read: nothing is asked again. And the walk
        // stops at both ends.
        assert!(owns(&state, &mut live, &Action::Local('k'), &commands));
        assert!(matches!(
            sent.try_recv(),
            Ok(Command::SessionDiff { path, .. }) if path == "a.rs"
        ));
        assert!(owns(&state, &mut live, &Action::Local('j'), &commands));
        assert!(sent.try_recv().is_err(), "b.rs was read already");
        for _ in 0..5 {
            owns(&state, &mut live, &Action::Move(Direction::Down), &commands);
        }
        assert_eq!(live.changes.as_ref().unwrap().selected, 2);
        // The arrows pan, as on the board.
        assert!(owns(
            &state,
            &mut live,
            &Action::Move(Direction::Right),
            &commands
        ));
        assert!(live.h_scroll > 0);

        // `r` reads again, keeping the focus on its file; Esc goes back to the
        // session, not out to the list; and the keys are the session's again.
        assert_eq!(
            state.reduce(Action::Local('r')),
            Some(crate::shell::state::Effect::SessionChanges)
        );
        while sent.try_recv().is_ok() {}
        open(&mut live, &commands);
        assert!(matches!(
            sent.try_recv(),
            Ok(Command::SessionChanges { focus: Some(focus), .. }) if focus == "c.rs"
        ));
        assert_eq!(state.reduce(Action::Back), None);
        assert_eq!(state.drill(), Some(&Drill::Session));
        assert!(!owns(&state, &mut live, &Action::Local('j'), &commands));
        // The mode key of the session is not the view's: there it does nothing.
        state.reduce(Action::Local('c'));
        assert_eq!(state.reduce(Action::Local('m')), None);
        assert_eq!(state.drill(), Some(&Drill::Changes));
    }

    #[test]
    fn the_key_belongs_to_the_session_detail_and_to_nowhere_else() {
        // On the list of sessions, in another view and in a field, `c` is not
        // the key of the changes.
        let mut state = ShellState::new();
        assert_eq!(state.reduce(Action::Local('c')), None);
        assert_eq!(state.drill(), None);
        state.reduce(Action::SwitchView(3));
        assert_eq!(state.reduce(Action::Local('c')), None);
        // And a digit leaves the view like any other drill.
        let (mut state, _) = in_the_detail();
        state.reduce(Action::Local('c'));
        state.reduce(Action::SwitchView(2));
        assert_eq!(state.drill(), None);
    }

    #[test]
    fn a_reading_keeps_the_focus_on_its_file_and_forgets_the_diffs() {
        let mut view = ChangesView {
            session_id: "s1".into(),
            ..ChangesView::default()
        };
        view.read(Ok(answer(&["a.rs", "b.rs", "c.rs"], true)));
        view.selected = 2;
        view.diffs.insert(
            "c.rs".into(),
            SessionDiffResult {
                session_id: "s1".into(),
                path: "c.rs".into(),
                diff: "+old\n".into(),
                truncated: false,
                binary: false,
                secret: false,
                no_point: None,
            },
        );
        // A file appeared before it: the focus follows the file, not the row.
        view.read(Ok(answer(&["a.rs", "b.rs", "b2.rs", "c.rs"], true)));
        assert_eq!(view.focused().map(|f| f.path.as_str()), Some("c.rs"));
        assert!(
            view.diffs.is_empty(),
            "a file that changed has another diff"
        );
        assert_eq!(view.wants_diff(), Some("c.rs"));
        // Its file is gone and the list is shorter: the focus is clamped.
        view.read(Ok(answer(&["a.rs"], true)));
        assert_eq!(view.selected, 0);
        // With no point there is no diff to ask for.
        view.read(Ok(answer(&["a.rs"], false)));
        assert_eq!(view.wants_diff(), None);
        // A reading that failed keeps what was on screen and says why.
        view.read(Err("the daemon said no".into()));
        assert!(view.answer.is_some());
        assert_eq!(view.failed.as_deref(), Some("the daemon said no"));
    }

    #[test]
    fn every_word_has_both_languages_and_the_same_blanks() {
        fn blanks(text: &str) -> Vec<&str> {
            let mut found: Vec<&str> = text
                .split('{')
                .skip(1)
                .filter_map(|rest| rest.split_once('}').map(|(name, _)| name))
                .collect();
            found.sort_unstable();
            found
        }
        for &w in WORDS {
            assert!(!word(w, Lang::Es).is_empty(), "missing ES for {w:?}");
            assert!(!word(w, Lang::En).is_empty(), "missing EN for {w:?}");
            assert_eq!(
                blanks(word(w, Lang::Es)),
                blanks(word(w, Lang::En)),
                "{w:?}"
            );
        }
        // Every kind and every reason the contract names has its word.
        for kind in [
            ChangeKind::Added,
            ChangeKind::Modified,
            ChangeKind::Deleted,
            ChangeKind::Renamed,
            ChangeKind::Touched,
        ] {
            assert!(WORDS.contains(&kind_word(kind)));
            assert!(kind_sign(kind).is_ascii());
        }
        for reason in [
            NoPointReason::NotAGitRepo,
            NoPointReason::NoHistory,
            NoPointReason::NotTaken,
            NoPointReason::Gone,
            NoPointReason::TreeGone,
        ] {
            assert!(WORDS.contains(&reason_word(reason)));
        }
    }
}
