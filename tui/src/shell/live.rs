// SPDX-License-Identifier: Apache-2.0

//! Live daemon-backed data and the update it receives from the connection actor
//! (design D1, D5). Kept separate from the pure navigation [`ShellState`] so the
//! reducer stays testable, and so rendering reads one coherent snapshot.

use std::collections::HashMap;

use meltemi_proto::{
    AutonomyMode, AutonomyUntil, FleetAgent, FleetAgentSource, PendingPermission, PermissionRule,
    PermissionRuleScope, SessionInfo, SessionState,
};

use crate::approver::offered_by;
use crate::full::{Change, Facts};
use crate::shell::pulse::Pulse;
use crate::shell::render::ConnState;

#[derive(Clone, Debug, Default, serde::Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct LeadTree {
    pub enabled: bool,
    pub running: bool,
    pub workers: Vec<LeadWorker>,
    pub questions: Vec<String>,
}

#[derive(Clone, Debug, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LeadWorker {
    id: String,
    parent_id: Option<String>,
    #[serde(default)]
    pub depth: usize,
    pub task: String,
    pub agent: String,
    pub status: String,
    pub session_id: Option<String>,
    pub summary: Option<String>,
}

impl LeadTree {
    pub fn ordered_workers(&self) -> Vec<&LeadWorker> {
        fn visit<'a>(
            rows: &'a [LeadWorker],
            parent: Option<&str>,
            out: &mut Vec<&'a LeadWorker>,
            depth: usize,
        ) {
            if depth > 3 {
                return;
            }
            for worker in rows
                .iter()
                .filter(|worker| worker.parent_id.as_deref() == parent)
            {
                out.push(worker);
                visit(rows, Some(&worker.id), out, depth + 1);
            }
        }
        let mut rows = Vec::new();
        visit(&self.workers, None, &mut rows, 1);
        rows
    }
}

/// One session row materialized from `session/list` (active or historical).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SessionRow {
    pub id: String,
    pub agent: String,
    pub state: SessionState,
    /// The project root, needed to read the session's log by contract.
    pub project_root: String,
    /// Whether the session can be resumed (agent supports load).
    pub resumable: bool,
    /// The catalog id the agent resolved to, when the daemon recorded one
    /// (multiproyecto-suscripciones D5).
    pub agent_id: Option<String>,
    /// The launch profile — the configuration the session runs with — by its
    /// identifier only, never its env.
    pub profile: Option<String>,
    /// The name that configuration goes by today, as the daemon resolved it
    /// when listing; `None` when it no longer exists or the daemon does not
    /// say (flota-en-arbol design D10).
    pub profile_label: Option<String>,
    /// What the session is about, when the daemon could derive it from the
    /// instruction that opened it (titulo-de-sesion D6).
    pub title: Option<String>,
    /// How much the session was told it may decide on its own. `None` is not a
    /// fourth mode: it means the user's rules decide alone (modos-de-autonomia).
    pub mode: Option<meltemi_proto::AutonomyMode>,
    /// The model that effectively governed, when one did. Absent is shown as
    /// absent: a session without a declared model has none, and inventing one
    /// would be the shell answering a question the daemon did not.
    pub model: Option<String>,
    /// When the session started (RFC 3339, UTC), for the time its detail
    /// shows (senales-de-vida D5).
    pub started_at: String,
    /// When it ended, once it did.
    pub ended_at: Option<String>,
}

impl SessionRow {
    /// The agent identity to show: the resolved catalog id when the daemon
    /// recorded one, else the leaf of the command — never a guess dressed up
    /// as a catalog id.
    #[must_use]
    pub fn agent_label(&self) -> &str {
        if let Some(id) = &self.agent_id {
            return id;
        }
        let program = self.agent.split_whitespace().next().unwrap_or(&self.agent);
        let leaf = program.rsplit(['/', '\\']).next().unwrap_or(program);
        leaf.strip_suffix(".exe")
            .or_else(|| leaf.strip_suffix(".cmd"))
            .or_else(|| leaf.strip_suffix(".bat"))
            .unwrap_or(leaf)
    }

    /// Whether the session is historical (finished or interrupted) rather than
    /// currently live.
    #[must_use]
    pub fn is_historical(&self) -> bool {
        // Asked of the contract, which answers with an exhaustive match: a
        // session waiting for its next instruction is alive, and reading it as
        // history would offer resuming where directing is what works.
        !self.state.is_live()
    }

    /// Whether an instruction has anywhere to go: a live session queues it as
    /// its next turn, an ended-but-resumable one is resumed with it, and an
    /// ended session whose agent cannot be resumed can do neither. Knowing this
    /// before the field is filled is what keeps the shell from offering a send
    /// it cannot serve. A live session that drives its own turn loop still
    /// refuses — only the daemon knows that, and it says so with a remedy.
    #[must_use]
    pub fn accepts_instruction(&self) -> bool {
        !self.is_historical() || self.resumable
    }

    /// Whether a turn is running RIGHT NOW, which is narrower than being alive:
    /// a session waiting for its next instruction holds an agent but is running
    /// nothing, and a session waiting on a decision has stopped.
    #[must_use]
    pub fn is_working(&self) -> bool {
        matches!(self.state, SessionState::Active | SessionState::Starting)
    }
}

impl SessionRow {
    /// The configuration the session runs with, as it is shown: its name, and
    /// its identifier when the name is not known. `None` for a session that
    /// runs with its agent's default.
    #[must_use]
    pub fn configuration(&self) -> Option<&str> {
        self.profile_label.as_deref().or(self.profile.as_deref())
    }
}

impl From<SessionInfo> for SessionRow {
    fn from(s: SessionInfo) -> Self {
        Self {
            id: s.session_id,
            agent: s.agent_command.join(" "),
            state: s.state,
            project_root: s.project_root,
            resumable: s.resumable,
            agent_id: s.agent_id,
            profile_label: s.profile_label,
            profile: s.profile,
            title: s.title,
            mode: s.mode,
            model: s.model,
            started_at: s.started_at,
            ended_at: s.ended_at,
        }
    }
}

/// What the mode that stops asking takes to be shown and asked for, for one
/// live session: its reach while it is in force, and what its warning says.
///
/// The mode itself is not here. The row has it, from the affirmation the
/// daemon sends every connection whenever it changes; that affirmation does
/// not say until when, and this is where the answer is kept. It is read from
/// the daemon (`permission/rules`, and the project's restore points) when a
/// session's detail or its autonomy list is opened and when a session is
/// affirmed in the mode with no reach known, and it follows the session's own
/// `autonomy_changed` events where those arrive (modo-sin-preguntas D7).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Governing {
    /// The session this is about.
    pub session_id: String,
    /// Until when the mode that stops asking lasts; present exactly while it
    /// is in force.
    pub until: Option<AutonomyUntil>,
    /// The mode it goes back to. Read only beside `until`, where absent means
    /// the rules alone.
    pub returns_to: Option<AutonomyMode>,
    /// What stays the same under that mode, for its warning.
    pub facts: Facts,
}

/// One known project from `project/list` (multiproyecto-suscripciones D2).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectRow {
    pub root: String,
    /// False when the root no longer exists on disk; the entry stays listed.
    pub exists: bool,
    pub sessions_total: u32,
    /// Sessions of this project running right now. Zero is a fact, not an
    /// omission (multiproyecto-suscripciones).
    pub active_sessions: u32,
}

impl From<meltemi_proto::ProjectInfo> for ProjectRow {
    fn from(p: meltemi_proto::ProjectInfo) -> Self {
        Self {
            root: p.root,
            exists: p.exists,
            sessions_total: p.sessions_total,
            active_sessions: p.active_sessions,
        }
    }
}

/// One fleet catalog row materialized from `fleet/list`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FleetRow {
    /// The composed install state, when the daemon reports one
    /// (flota-deteccion-guia D8).
    pub install_state: Option<meltemi_proto::FleetInstallState>,
    /// The layers with their per-layer detection.
    pub layers: Vec<meltemi_proto::FleetLayer>,
    /// Which layer is missing and how to install it.
    pub remedy: Option<String>,
    /// The provider's legal note for this integration path.
    pub legal_note: Option<String>,
    pub id: String,
    pub name: String,
    pub level: u8,
    /// The level verified by conformance, when one is recorded.
    pub verified_level: Option<u8>,
    /// The agent version that level was measured against (codex-al-dia D11).
    pub verified_version: Option<String>,
    pub detected: bool,
    pub binary_path: Option<String>,
    pub configured: bool,
    pub custom: bool,
    /// Whether the row is a launch profile — a configuration of an agent — and
    /// not an agent of the catalog.
    pub profile: bool,
    /// For a launch profile, which file declares it; `None` when the daemon
    /// does not say (flota-en-arbol design D8).
    pub origin: Option<meltemi_proto::FleetProfileOrigin>,
    /// For a launch profile, the underlying agent it runs (flota-multiproveedor
    /// D4 parity); `None` for registry/custom rows.
    pub underlying_agent: Option<String>,
}

impl From<FleetAgent> for FleetRow {
    fn from(a: FleetAgent) -> Self {
        Self {
            id: a.id,
            name: a.display_name,
            level: a.integration_level,
            verified_level: a.verified_level,
            verified_version: a.verified_version,
            detected: a.detected,
            binary_path: a.binary_path,
            configured: a.configured,
            custom: a.source == FleetAgentSource::Custom,
            profile: a.source == FleetAgentSource::Profile,
            origin: a.origin,
            underlying_agent: a.underlying_agent,
            install_state: a.install_state,
            layers: a.layers,
            remedy: a.remedy,
            legal_note: a.legal_note,
        }
    }
}

/// What the daemon would make of a new configuration's name, asked while the
/// name is being typed: the identifier it would derive and whether a folder
/// left by an earlier configuration would be reused. Nothing was created.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LinkPreview {
    /// The capture field as it stood when this was asked: an answer is shown
    /// only while the field still says this.
    pub input: String,
    /// The identifier; `None` when the daemon refused, which a name half
    /// typed is no reason to announce.
    pub id: Option<String>,
    pub reuses_folder: bool,
}

/// The fleet catalog as last reported by the daemon.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FleetSnapshot {
    pub registry_version: String,
    pub rows: Vec<FleetRow>,
}

/// The effective harness as last read, with what the reading was narrowed to.
///
/// The answer travels whole — including the rules that do NOT govern and why —
/// because "why is mine not the one applying" is the question people arrive
/// with, and a listing of only what governs leaves it unanswered
/// (harness-global-y-por-agente design D5/D8).
/// One machine, as the terminal shows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MachineRow {
    pub name: String,
    /// What the user wrote, which is what they recognise.
    pub configured: String,
    /// `ssh my-pc`, when the way in is a command.
    pub via: Option<String>,
    pub active: bool,
}

/// The machines, read when asked for and never polled.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MachinesSnapshot {
    pub rows: Vec<MachineRow>,
    /// The name of the active machine, when it is one of the configured ones.
    pub active: Option<String>,
    pub diagnostics: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HarnessSnapshot {
    /// The agent the reading was narrowed to, when it was.
    pub agent: Option<String>,
    /// Whether a project took part: without one only the user's own scopes are
    /// read, and a surface that did not say so would look empty instead of
    /// global.
    pub scoped_to_project: bool,
    /// The answer, verbatim from the contract.
    pub answer: meltemi_proto::HarnessEffectiveResult,
}

/// One lane of a race, as the board reads it: who ran it, under which
/// subscription, how it ended, and its diff against its own base. Every
/// provenance field is optional because the contract makes it optional — a lane
/// nobody dispatched states nothing rather than borrowing a neighbour's
/// (tablero-de-carrera design D1).
#[derive(Debug, Clone, Default)]
pub struct RaceLane {
    pub agent: String,
    pub path: String,
    pub changed_files: usize,
    pub diff: String,
    pub source: Option<String>,
    pub profile: Option<String>,
    pub level: Option<u8>,
    pub session_id: Option<String>,
    pub committed: Option<bool>,
    pub sha: Option<String>,
    pub base_rev: Option<String>,
}

/// The board of one task: its lanes and the base they were taken against.
#[derive(Debug, Clone, Default)]
pub struct RaceBoard {
    pub change: String,
    pub task: String,
    pub base_rev: String,
    pub lanes: Vec<RaceLane>,
    /// The lane the keyboard is on.
    pub selected: usize,
}

/// The change asking for a decision, for the chrome. The gate belongs to a
/// change and not to a session — the contract has no such session state
/// (barra-de-estado-agentica design D2).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GateRow {
    pub change: String,
    pub artifact: String,
}

/// What became of the last thing done with a project's rules, said in the list
/// in the reader's language (reglas-de-un-repositorio-ajeno).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RulesStatus {
    /// It was done.
    Done(meltemi_proto::ProjectRulesAction),
    /// The file changed since the list was read: nothing was done, and the list
    /// was read again.
    Changed,
    /// The key takes a rule that waits, and that one does not.
    NotWaiting,
    /// The key takes an accepted rule, and that one is not.
    NotAccepted,
    /// No rule waits.
    NoneWaiting,
    /// The daemon refused, in its words.
    Failed(String),
}

/// An update pushed from the connection actor to the UI.
#[derive(Debug, Clone)]
pub enum Update {
    /// The connection status changed.
    Conn(ConnState),
    /// The full session list was refreshed.
    Sessions(Vec<SessionRow>),
    /// The fleet catalog was (re)queried.
    Fleet(FleetSnapshot),
    /// The identifier a name being typed would get (`subscription/link` with
    /// `dryRun`).
    LinkPreview(LinkPreview),
    /// The effective harness was (re)read.
    Harness(HarnessSnapshot),
    /// Who the user is on their own mesh, as the mesh's client answered it.
    Identity(meltemi_proto::IdentityStatusResult),
    /// The machines this user configured, and which one is active.
    Machines(MachinesSnapshot),
    /// The diagnosis, composed in the client (meltemi-doctor).
    Doctor(meltemi_client::doctor::Report),
    WorktreeSetup(serde_json::Value),
    /// The rules a project brings were (re)read (reglas-de-un-repositorio-ajeno).
    ProjectRules(meltemi_proto::PermissionProjectRulesResult),
    /// What became of the last thing done with them.
    ProjectRulesStatus(RulesStatus),
    /// The known-project registry was (re)queried.
    Projects(Vec<ProjectRow>),
    /// The lanes of a race were (re)read for the board.
    Race(RaceBoard),
    /// What a session changed in its folder was (re)read, or could not be.
    Changes {
        session_id: String,
        answer: Result<Box<meltemi_proto::SessionChangesResult>, String>,
    },
    /// The diff of one of those files was read.
    ChangesDiff {
        session_id: String,
        diff: Box<meltemi_proto::SessionDiffResult>,
    },
    /// The pending-permission queue snapshot (from `permission/pending` on
    /// connect, or a `permission/changed` broadcast). Drives the tray and the
    /// chrome counter, so it survives reconnection.
    PermissionQueue(Vec<PendingPermission>),
    /// The count of pending permission requests changed.
    Pending(usize),
    /// The change awaiting a decision, or `None` when none is.
    Gate(Option<GateRow>),
    /// A streamed transcript line, with the session it belongs to: the daemon
    /// can now stream more than one session to a connection, so the line says
    /// whose it is (eventos-para-tardios D7).
    TranscriptLine {
        session_id: String,
        line: String,
    },
    Lead {
        session_id: String,
        tree: LeadTree,
    },
    /// The fetched log of a historical session (summarized lines).
    SessionLog {
        session_id: String,
        lines: Vec<String>,
    },
    /// A labeled notice (e.g. a permission expiry). It is shown on the alert
    /// line for its life and stays in the list, unseen until the list is opened.
    Notice(String),
    /// What the daemon answered when asked about a live session for the mode
    /// that stops asking: its reach, and what its warning says.
    Governing(Governing),
    /// A session's autonomy changed, as its own log records it. It arrives
    /// only for the sessions this connection started or watches, and it says
    /// the reach; the mode of every session comes with [`Update::SessionState`].
    AutonomyChanged {
        session_id: String,
        change: Change,
    },
    /// Where one session stands, as the daemon affirmed it.
    ///
    /// The whole state of that session, not a difference, so applying it twice
    /// or out of order converges — which is what lets the reconciling refresh
    /// and this coexist without either having to win (estado-en-vivo design
    /// D1).
    SessionState(meltemi_proto::SessionStateParams),
    /// The pause of every row that stands for a conversation with no process,
    /// by row id, as `conversation/list` declared it (conversacion-que-continua
    /// D3). Sent with each refresh of the list, before the rows.
    Pauses(HashMap<String, meltemi_proto::ConversationPause>),
    /// A text to read in its own window: the hand-off report, or what the
    /// agent said of a failure (conversacion-que-continua D7, D9).
    Reading {
        title: String,
        body: String,
    },
    /// The instruction of the open conversation that did not go out and may be
    /// sent again: nothing was sent after it (conversacion-que-continua D6).
    Resendable {
        session_id: String,
        instruction: Option<String>,
    },
}

/// How many notices the list remembers of this run (avisos-que-se-van D10).
pub const NOTICE_CAP: usize = 50;

fn life_secs(life: u64) -> i64 {
    i64::try_from(life).unwrap_or(i64::MAX)
}

/// The live snapshot the renderer reads. Mutated only by [`LiveData::apply`] and
/// by local navigation (selection, scroll).
#[derive(Debug, Clone)]
pub struct LiveData {
    pub conn: ConnState,
    pub sessions: Vec<SessionRow>,
    /// The known projects, most recently used first; the spine of the grouped
    /// Sessions view. Empty until the first `project/list` answer arrives.
    pub projects: Vec<ProjectRow>,
    /// The fleet catalog; `None` until the first `fleet/list` answer arrives.
    pub fleet: Option<FleetSnapshot>,
    /// The last answer about the identifier of a name being typed.
    pub link_preview: Option<LinkPreview>,
    /// The effective harness; `None` until it is asked for. It is asked for,
    /// never polled: reading four scopes off disk is not chrome.
    pub harness: Option<HarnessSnapshot>,
    /// The last identity answer, absent until asked for: reading the mesh client
    /// on every refresh would be chrome nobody requested (design D6).
    pub identity: Option<meltemi_proto::IdentityStatusResult>,
    /// The machines, absent until asked for. The active one survives the list
    /// being closed, because the header names it.
    pub machines: Option<MachinesSnapshot>,
    /// The diagnosis, absent until asked for.
    pub doctor: Option<meltemi_client::doctor::Report>,
    /// The race board currently open, when the shell is drilled into one.
    pub race: Option<RaceBoard>,
    /// What the open session changed in its folder, once that view was opened.
    pub changes: Option<crate::shell::changes::ChangesView>,
    pub selected: usize,
    /// The pending-permission queue (tray). The daemon owns it, so it survives
    /// reconnection.
    pub permission_queue: Vec<PendingPermission>,
    /// Selection index within the permission tray.
    pub permission_selected: usize,
    pub pending_permissions: usize,
    /// The change awaiting a decision, when the project carries the method.
    pub gate: Option<GateRow>,
    pub transcript: Vec<String>,
    /// Whether the transcript auto-follows its tail.
    pub follow_tail: bool,
    /// Scroll offset from the top of the transcript when not following.
    pub scroll: usize,
    /// Horizontal scroll offset (columns) for wide tables.
    pub h_scroll: usize,
    /// What this run said, oldest first, and no more than [`NOTICE_CAP`]: the
    /// list of notices. The alert line shows the newest for its life only.
    pub notices: Vec<String>,
    /// How many of them arrived since the list was last opened.
    pub notices_unseen: usize,
    /// How long the alert line shows a notice, in seconds. Zero switches the
    /// life off: it stays until the list is opened.
    pub notice_life: u64,
    /// When the newest notice arrived, in Unix seconds. `None` until the loop
    /// stamps it with the instant of its first frame.
    pub notice_at: Option<i64>,
    /// The fetched transcript of a historical session being inspected, and the
    /// session id it belongs to (so a stale fetch is ignored).
    pub session_log: Vec<String>,
    pub session_log_for: Option<String>,
    pub lead: Option<LeadTree>,
    pub lead_scope: Option<String>,
    pub lead_selected: usize,
    pub lead_return: Option<String>,
    pub worktree_setup: Option<serde_json::Value>,
    /// The rules a project brings, as the daemon listed them last.
    pub project_rules: Option<meltemi_proto::PermissionProjectRulesResult>,
    /// What became of the last thing done with them, said in the list.
    pub project_rules_status: Option<RulesStatus>,
    /// The live session the detail view is showing, when one is open. While
    /// set, transcript lines of any other session are dropped instead of
    /// interleaving two transcripts in one buffer.
    pub observed_live: Option<String>,
    /// What was read of each live session for the mode that stops asking, by
    /// session id. A session with no entry has a reach nobody read, and none
    /// is shown for it.
    pub governing: HashMap<String, Governing>,
    /// The spinner's frame and the instant the clocks count against, fixed by
    /// the event loop before each draw (senales-de-vida D5).
    pub pulse: Pulse,
    /// The pause of each row whose conversation has no process, by row id.
    pub pauses: HashMap<String, meltemi_proto::ConversationPause>,
    /// What the reading window shows, when it is open: its title and its text.
    pub reading: Option<(String, String)>,
    /// The open conversation's instruction that did not go out, and whose.
    pub resendable: Option<(String, String)>,
}

impl Default for LiveData {
    fn default() -> Self {
        Self::new()
    }
}

impl LiveData {
    #[must_use]
    pub fn new() -> Self {
        Self {
            conn: ConnState::Connecting,
            sessions: Vec::new(),
            projects: Vec::new(),
            fleet: None,
            link_preview: None,
            harness: None,
            identity: None,
            machines: None,
            doctor: None,
            race: None,
            changes: None,
            selected: 0,
            permission_queue: Vec::new(),
            permission_selected: 0,
            pending_permissions: 0,
            gate: None,
            transcript: Vec::new(),
            follow_tail: true,
            scroll: 0,
            h_scroll: 0,
            notices: Vec::new(),
            notices_unseen: 0,
            notice_life: meltemi_client::notices::DEFAULT_LIFE_SECS,
            notice_at: None,
            session_log: Vec::new(),
            session_log_for: None,
            lead: None,
            lead_scope: None,
            lead_selected: 0,
            lead_return: None,
            worktree_setup: None,
            project_rules: None,
            project_rules_status: None,
            observed_live: None,
            governing: HashMap::new(),
            pulse: Pulse::default(),
            pauses: HashMap::new(),
            reading: None,
            resendable: None,
        }
    }

    /// The pause of a row that stands for a conversation with no process.
    #[must_use]
    pub fn pause_of(&self, row: &SessionRow) -> Option<&meltemi_proto::ConversationPause> {
        if row.is_historical() {
            self.pauses.get(&row.id)
        } else {
            None
        }
    }

    /// Whether an instruction has anywhere to go: a live session takes it, a
    /// paused conversation is continued by what the daemon declared, and one a
    /// flow opened is continued from its flow (conversacion-que-continua D5).
    #[must_use]
    pub fn accepts(&self, row: &SessionRow) -> bool {
        match self.pause_of(row) {
            Some(pause) => pause.continuation != meltemi_proto::Continuation::None,
            None => row.accepts_instruction(),
        }
    }

    /// What was read of this session, when the daemon was asked about it.
    #[must_use]
    pub fn governing_of(&self, session_id: &str) -> Option<&Governing> {
        self.governing.get(session_id)
    }

    /// Until when the mode that stops asking lasts for this row: only for a
    /// live session in that mode, and only once its reach is known.
    #[must_use]
    pub fn full_reach(&self, row: &SessionRow) -> Option<AutonomyUntil> {
        if row.mode != Some(AutonomyMode::Full) || row.is_historical() {
            return None;
        }
        self.governing_of(&row.id).and_then(|one| one.until)
    }

    /// The row of this session when it runs with no questions and nobody has
    /// read until when: the one to ask the daemon about. The affirmation that
    /// says the mode reaches every connection and says nothing of the reach,
    /// so a session another client put in the mode arrives exactly like this.
    #[must_use]
    pub fn unread_reach(&self, session_id: &str) -> Option<&SessionRow> {
        self.sessions
            .iter()
            .find(|row| row.id == session_id)
            .filter(|row| row.mode == Some(AutonomyMode::Full) && !row.is_historical())
            .filter(|row| self.full_reach(row).is_none())
    }

    /// What the selected session goes back to when it leaves the mode that
    /// stops asking (`Some(None)` is the rules alone). `None` when it is not
    /// in that mode, or when its reach was never read: a way back to a mode
    /// nobody named is not offered.
    #[must_use]
    pub fn leaving_full(&self) -> Option<Option<AutonomyMode>> {
        let row = self.selected_session()?;
        self.full_reach(row)?;
        self.governing_of(&row.id).map(|one| one.returns_to)
    }

    /// What the warning of the mode that stops asking says of the selected
    /// session. What was never read stays unknown, and is left unsaid.
    #[must_use]
    pub fn warning_facts(&self) -> Facts {
        self.selected_session()
            .and_then(|row| self.governing_of(&row.id))
            .map(|one| one.facts.clone())
            .unwrap_or_default()
    }

    /// Applies a change of autonomy a session's log recorded: the reach
    /// follows the stretch.
    ///
    /// The row is not touched. The mode is what the daemon affirms of the
    /// session's state, to every connection; this event reaches only the ones
    /// that started the session or watch it, and it is the one that says until
    /// when.
    fn autonomy_changed(&mut self, session_id: String, change: &Change) {
        let stretch = if !change.enters() {
            Some((None, None))
        } else if change.from != Some(AutonomyMode::Full) {
            Some((change.until, change.from))
        } else {
            // Asked for again with another reach it is the same stretch: what
            // it goes back to is still what the daemon said the first time.
            // When nobody read that, nothing is made up — the next reading
            // says it.
            self.governing_of(&session_id)
                .filter(|one| one.until.is_some())
                .map(|one| (change.until, one.returns_to))
        };
        let Some((until, returns_to)) = stretch else {
            return;
        };
        let one = self
            .governing
            .entry(session_id.clone())
            .or_insert_with(|| Governing {
                session_id,
                until: None,
                returns_to: None,
                facts: Facts::default(),
            });
        one.until = until;
        one.returns_to = returns_to;
    }

    /// Scrolls the table horizontally (columns), offered instead of truncating.
    pub fn scroll_horizontal(&mut self, right: bool) {
        const STEP: usize = 4;
        const MAX: usize = 200;
        self.h_scroll = if right {
            (self.h_scroll + STEP).min(MAX)
        } else {
            self.h_scroll.saturating_sub(STEP)
        };
    }

    /// Applies an update from the connection actor.
    pub fn apply(&mut self, update: Update) {
        match update {
            Update::Conn(conn) => {
                // Daemon lost while we had a live transcript: freeze it honestly
                // with a cut marker instead of pretending the turn will resume.
                let was_up = matches!(self.conn, ConnState::Connected { .. });
                let now_down = matches!(conn, ConnState::Unreachable { .. });
                if was_up && now_down && !self.transcript.is_empty() {
                    self.transcript
                        .push("--- sesión cortada: daemon inalcanzable ---".into());
                    self.follow_tail = false;
                }
                self.conn = conn;
            }
            Update::Pauses(pauses) => self.pauses = pauses,
            Update::Reading { title, body } => self.reading = Some((title, body)),
            Update::Resendable {
                session_id,
                instruction,
            } => self.resendable = instruction.map(|text| (session_id, text)),
            Update::Sessions(rows) => {
                self.sessions = rows;
                if self.selected >= self.sessions.len() {
                    self.selected = self.sessions.len().saturating_sub(1);
                }
            }
            Update::SessionState(affirmation) => {
                // Patched by id, and nothing else touched: what arrived says
                // where the session stands, not everything a row shows. A row
                // this surface does not hold is left alone — the connection
                // actor asks for the list when it sees one, because a row built
                // out of five fields would show an agent with no name.
                if let Some(row) = self
                    .sessions
                    .iter_mut()
                    .find(|row| row.id == affirmation.session_id)
                {
                    row.state = affirmation.state;
                    // How much it decides on its own is part of where it
                    // stands, and it arrives here for every session — one this
                    // surface neither started nor watches included. It is what
                    // marks the row and the header the moment another client
                    // puts a session in the mode that stops asking, and what
                    // takes the mark off when that ends (modo-sin-preguntas
                    // D7).
                    row.mode = affirmation.mode;
                }
                // The reach is of a stretch: a session affirmed out of the
                // mode has none left.
                if affirmation.mode != Some(AutonomyMode::Full)
                    && let Some(one) = self.governing.get_mut(&affirmation.session_id)
                {
                    one.until = None;
                    one.returns_to = None;
                }
            }
            Update::Governing(read) => {
                self.governing.insert(read.session_id.clone(), read);
            }
            Update::AutonomyChanged { session_id, change } => {
                self.autonomy_changed(session_id, &change);
            }
            Update::Fleet(snapshot) => self.fleet = Some(snapshot),
            Update::LinkPreview(preview) => self.link_preview = Some(preview),
            Update::Harness(snapshot) => self.harness = Some(snapshot),
            Update::Identity(answer) => self.identity = Some(answer),
            Update::Machines(snapshot) => self.machines = Some(snapshot),
            Update::Doctor(report) => self.doctor = Some(report),
            Update::Race(board) => {
                // Selection survives a re-read as long as the lane still exists;
                // a lane that vanished clamps rather than pointing past the end.
                let previous = self.race.as_ref().map(|b| b.selected).unwrap_or(0);
                let mut board = board;
                board.selected = previous.min(board.lanes.len().saturating_sub(1));
                self.race = Some(board);
            }
            // An answer for a session the view no longer shows is dropped.
            Update::Changes { session_id, answer } => {
                if let Some(view) = self.changes.as_mut().filter(|v| v.session_id == session_id) {
                    view.read(answer.map(|answer| *answer));
                }
            }
            Update::ChangesDiff { session_id, diff } => {
                if let Some(view) = self.changes.as_mut().filter(|v| v.session_id == session_id) {
                    view.diffs.insert(diff.path.clone(), *diff);
                }
            }
            Update::Projects(rows) => self.projects = rows,
            Update::PermissionQueue(queue) => {
                self.permission_queue = queue;
                if self.permission_selected >= self.permission_queue.len() {
                    self.permission_selected = self.permission_queue.len().saturating_sub(1);
                }
                // The chrome counter reflects the live queue (unexpired).
                self.pending_permissions =
                    self.permission_queue.iter().filter(|p| !p.expired).count();
            }
            Update::Pending(n) => self.pending_permissions = n,
            Update::Gate(gate) => self.gate = gate,
            Update::TranscriptLine { session_id, line } => {
                // A detail view showing one live session takes only its lines.
                if self
                    .observed_live
                    .as_deref()
                    .is_some_and(|observed| observed != session_id)
                {
                    return;
                }
                self.transcript.push(line);
                if self.transcript.len() > TRANSCRIPT_CAP {
                    self.transcript.remove(0);
                }
                if self.follow_tail {
                    self.scroll = self.transcript.len();
                }
            }
            Update::SessionLog { session_id, lines } => {
                // Ignore a fetch for a session we are no longer inspecting.
                if self.session_log_for.as_deref() == Some(session_id.as_str()) {
                    self.session_log = lines;
                }
            }
            Update::Lead { session_id, tree } => {
                if self.lead_scope.as_deref() == Some(session_id.as_str()) {
                    self.lead_selected =
                        self.lead_selected.min(tree.workers.len().saturating_sub(1));
                    self.lead = tree.enabled.then_some(tree);
                }
            }
            Update::WorktreeSetup(setup) => self.worktree_setup = Some(setup),
            Update::ProjectRules(listing) => self.project_rules = Some(listing),
            Update::ProjectRulesStatus(status) => self.project_rules_status = Some(status),
            Update::Notice(text) => {
                self.notices.push(text);
                // Bounded: the oldest leave, and the count never exceeds the list.
                if self.notices.len() > NOTICE_CAP {
                    self.notices.remove(0);
                }
                self.notices_unseen = (self.notices_unseen + 1).min(self.notices.len());
                // Stamped by the loop with the instant of the next frame: the
                // instant this state holds is the one of the LAST frame, which
                // on a shell at rest can be minutes old.
                self.notice_at = None;
            }
        }
    }

    /// Fixes the instant this frame counts against, and stamps with it a
    /// notice that arrived since the last one. A function of what it is
    /// handed, so a test fixes the clock instead of waiting for it.
    pub fn clock(&mut self, now: i64) {
        self.pulse.now = Some(now);
        if self.notice_at.is_none() && !self.notices.is_empty() {
            self.notice_at = Some(now);
        }
    }

    /// The notice the alert line shows: the newest, while its life lasts and
    /// nobody has opened the list. With the life switched off only opening the
    /// list retires it.
    #[must_use]
    pub fn alert_notice(&self) -> Option<&str> {
        let newest = self.notices.last()?;
        if self.notices_unseen == 0 {
            return None;
        }
        if self.notice_life == 0 {
            return Some(newest);
        }
        match (self.notice_at, self.pulse.now) {
            (Some(at), Some(now)) => (now - at < life_secs(self.notice_life)).then_some(newest),
            // No frame has counted it yet: it has not had its life.
            _ => Some(newest),
        }
    }

    /// In how many seconds the alert line will retire its notice, when it shows
    /// one that has a life: the one moment a shell at rest has to wake for.
    #[must_use]
    pub fn alert_remaining(&self) -> Option<u64> {
        self.alert_notice()?;
        if self.notice_life == 0 {
            return None;
        }
        let (at, now) = (self.notice_at?, self.pulse.now?);
        u64::try_from(at + life_secs(self.notice_life) - now)
            .ok()
            .map(|left| left.max(1))
    }

    /// The list of notices was opened: all of them are seen.
    pub fn see_notices(&mut self) {
        self.notices_unseen = 0;
    }

    /// Marks which historical session's log the detail view is showing, so the
    /// event loop can fetch it and stale answers are dropped.
    pub fn observe_session_log(&mut self, session_id: Option<String>) {
        if self.session_log_for != session_id {
            self.session_log.clear();
        }
        self.session_log_for = session_id;
    }

    /// Moves the session selection by one row (clamped).
    pub fn move_selection(&mut self, down: bool) {
        if self.sessions.is_empty() {
            return;
        }
        if down {
            self.selected = (self.selected + 1).min(self.sessions.len() - 1);
        } else {
            self.selected = self.selected.saturating_sub(1);
        }
    }

    /// The currently selected session row, if any.
    #[must_use]
    pub fn selected_session(&self) -> Option<&SessionRow> {
        self.sessions.get(self.selected)
    }

    /// Moves the tray selection by one row (clamped).
    pub fn move_permission_selection(&mut self, down: bool) {
        if self.permission_queue.is_empty() {
            return;
        }
        if down {
            self.permission_selected =
                (self.permission_selected + 1).min(self.permission_queue.len() - 1);
        } else {
            self.permission_selected = self.permission_selected.saturating_sub(1);
        }
    }

    /// The currently selected pending permission, if any.
    #[must_use]
    pub fn selected_permission(&self) -> Option<&PendingPermission> {
        self.permission_queue.get(self.permission_selected)
    }

    /// The option id of the selected request that grants it, if the agent
    /// offered one (a tray "approve" never invents an option). The choice is
    /// the one the terminal approver makes too (aprobador-en-el-cli D5).
    #[must_use]
    pub fn selected_allow_option(&self) -> Option<(String, String)> {
        let row = self.selected_permission()?;
        let option = crate::approver::allow_option(&row.options)?;
        Some((row.request_id.clone(), option.option_id.clone()))
    }

    /// The option id of the selected request that refuses it (or `None` to
    /// cancel when the agent offered no reject option).
    #[must_use]
    pub fn selected_deny(&self) -> Option<(String, Option<String>)> {
        let row = self.selected_permission()?;
        let option = crate::approver::reject_option(&row.options).map(|o| o.option_id.clone());
        Some((row.request_id.clone(), option))
    }

    /// The rule the daemon offers for the selected request, of one scope. This
    /// surface builds none: what it cannot show is not offered
    /// (permisos-sin-ruido D5).
    #[must_use]
    pub fn selected_rule(&self, scope: PermissionRuleScope) -> Option<PermissionRule> {
        offered_by(self.selected_permission()).rule(scope).cloned()
    }

    /// Walks the lanes of the open race board, clamped at both ends.
    pub fn move_race_lane(&mut self, down: bool) {
        let Some(board) = self.race.as_mut() else {
            return;
        };
        if board.lanes.is_empty() {
            return;
        }
        board.selected = if down {
            (board.selected + 1).min(board.lanes.len() - 1)
        } else {
            board.selected.saturating_sub(1)
        };
    }

    /// Scrolls the transcript up, suspending auto-follow.
    pub fn scroll_up(&mut self) {
        self.follow_tail = false;
        self.scroll = self.scroll.saturating_sub(1);
    }

    /// Scrolls the transcript down; reaching the tail re-enables auto-follow.
    pub fn scroll_down(&mut self) {
        self.scroll = (self.scroll + 1).min(self.transcript.len());
        if self.scroll >= self.transcript.len() {
            self.follow_tail = true;
        }
    }
}

/// Maximum retained transcript lines (append-only, bounded).
const TRANSCRIPT_CAP: usize = 5000;

#[cfg(test)]
mod tests {
    use super::*;

    fn row(id: &str, state: SessionState) -> SessionRow {
        SessionRow {
            started_at: String::new(),
            ended_at: None,
            mode: None,
            model: None,
            id: id.into(),
            agent: "mock".into(),
            state,
            project_root: "/repo".into(),
            resumable: false,
            agent_id: None,
            profile: None,
            profile_label: None,
            title: None,
        }
    }

    // Scenario: La fila cambia al llegar la transición
    #[test]
    fn an_affirmation_moves_the_row_it_names_and_leaves_the_rest_alone() {
        let mut live = LiveData::default();
        live.apply(Update::Sessions(vec![
            row("s-1", SessionState::Active),
            row("s-2", SessionState::Active),
        ]));

        live.apply(Update::SessionState(meltemi_proto::SessionStateParams {
            session_id: "s-2".into(),
            project_root: "/repo".into(),
            state: SessionState::WaitingPermission,
            since: "2026-09-26T12:00:00Z".into(),
            pending_permissions: 1,
            mode: None,
        }));

        assert_eq!(
            live.sessions[0].state,
            SessionState::Active,
            "s-1 untouched"
        );
        assert_eq!(live.sessions[1].state, SessionState::WaitingPermission);
        // Nothing else of the row moved: the affirmation says where the session
        // stands, not what it is.
        assert_eq!(live.sessions[1].agent, "mock");
        assert_eq!(live.sessions[1].project_root, "/repo");

        // A session this surface holds no row for is left alone rather than
        // invented: the connection actor is what asks for the list.
        live.apply(Update::SessionState(meltemi_proto::SessionStateParams {
            session_id: "s-9".into(),
            project_root: "/elsewhere".into(),
            state: SessionState::Active,
            since: "2026-09-26T12:00:01Z".into(),
            pending_permissions: 0,
            mode: None,
        }));
        assert_eq!(live.sessions.len(), 2, "no phantom row appeared");
    }

    fn governing(until: Option<AutonomyUntil>, returns_to: Option<AutonomyMode>) -> Governing {
        Governing {
            session_id: "s-1".into(),
            until,
            returns_to,
            facts: Facts {
                denies: Some(2),
                restore: crate::full::RestorePoint::None,
            },
        }
    }

    fn change(value: serde_json::Value) -> Change {
        Change::of(&value).expect("a change as the daemon writes it")
    }

    /// What the daemon affirms of a session: where it stands and its mode.
    fn affirmed(id: &str, state: SessionState, mode: Option<AutonomyMode>) -> Update {
        Update::SessionState(meltemi_proto::SessionStateParams {
            session_id: id.into(),
            project_root: "/repo".into(),
            state,
            since: "2026-12-21T10:42:00Z".into(),
            pending_permissions: 0,
            mode,
        })
    }

    // Scenario: La cabecera lo dice sin color
    #[test]
    fn a_session_another_client_put_in_no_questions_is_marked_by_its_affirmation_and_unmarked_by_the_next()
     {
        // The gap this closes: the shell neither started `s-2` nor watches it,
        // so none of its events arrive. What the daemon affirms of its state
        // does, to every connection, and it carries the mode.
        let mut live = LiveData::default();
        live.apply(Update::Sessions(vec![
            row("s-1", SessionState::Active),
            row("s-2", SessionState::Active),
        ]));
        assert_eq!(
            live.unread_reach("s-2"),
            None,
            "it asks, so nothing to read"
        );

        live.apply(affirmed(
            "s-2",
            SessionState::Active,
            Some(AutonomyMode::Full),
        ));
        assert_eq!(live.sessions[1].mode, Some(AutonomyMode::Full));
        assert_eq!(live.sessions[0].mode, None, "the other row is left alone");
        // The affirmation says the mode and not until when: the reach is the
        // one thing left to ask, and none is shown until it is read.
        assert_eq!(live.full_reach(&live.sessions[1]), None);
        assert_eq!(
            live.unread_reach("s-2").map(|row| row.id.as_str()),
            Some("s-2")
        );
        assert_eq!(live.unread_reach("s-1"), None);

        // Read, it is known, and nothing is left to ask.
        live.apply(Update::Governing(Governing {
            session_id: "s-2".into(),
            ..governing(Some(AutonomyUntil::Turn), Some(AutonomyMode::Semi))
        }));
        assert_eq!(
            live.full_reach(&live.sessions[1]),
            Some(AutonomyUntil::Turn)
        );
        assert_eq!(live.unread_reach("s-2"), None);

        // Its turn ends on the other client's side: the next affirmation says
        // the mode it went back to. The mark and the reach go with it, and no
        // account is made up — the line with what it granted belongs to the
        // session's own events, which never came here.
        live.apply(affirmed(
            "s-2",
            SessionState::WaitingInstruction,
            Some(AutonomyMode::Semi),
        ));
        assert_eq!(live.sessions[1].mode, Some(AutonomyMode::Semi));
        assert_eq!(live.sessions[1].state, SessionState::WaitingInstruction);
        assert_eq!(live.full_reach(&live.sessions[1]), None);
        assert_eq!(live.unread_reach("s-2"), None);
        assert_eq!(
            live.governing_of("s-2")
                .map(|one| (one.until, one.returns_to)),
            Some((None, None)),
            "nothing of the stretch is kept"
        );
        assert_eq!(
            live.governing_of("s-2").map(|one| one.facts.denies),
            Some(Some(2)),
            "what was read for its warning is"
        );
        assert!(live.notices.is_empty() && live.transcript.is_empty());

        // Back to the rules alone is said the same way, by a mode that is
        // absent; and a session that is over is in no mode.
        live.apply(affirmed(
            "s-2",
            SessionState::Active,
            Some(AutonomyMode::Full),
        ));
        assert_eq!(live.sessions[1].mode, Some(AutonomyMode::Full));
        live.apply(affirmed("s-2", SessionState::Ended, None));
        assert_eq!(live.sessions[1].mode, None);
        assert_eq!(live.unread_reach("s-2"), None);
    }

    // Scenario: La cabecera lo dice sin color
    #[test]
    fn what_the_daemon_says_governs_a_session_reaches_its_row_and_its_reach() {
        let mut live = LiveData::default();
        live.apply(Update::Sessions(vec![
            row("s-1", SessionState::Active),
            row("s-2", SessionState::Active),
        ]));
        assert_eq!(live.full_reach(&live.sessions[0]), None);
        assert_eq!(live.leaving_full(), None);
        assert_eq!(live.warning_facts(), Facts::default(), "nothing read yet");

        // The mode comes with the affirmation, the reach with the reading.
        live.apply(affirmed(
            "s-1",
            SessionState::Active,
            Some(AutonomyMode::Full),
        ));
        live.apply(Update::Governing(governing(
            Some(AutonomyUntil::Turn),
            Some(AutonomyMode::Semi),
        )));
        assert_eq!(live.sessions[0].mode, Some(AutonomyMode::Full));
        assert_eq!(live.sessions[1].mode, None, "the other row is left alone");
        assert_eq!(
            live.full_reach(&live.sessions[0]),
            Some(AutonomyUntil::Turn)
        );
        assert_eq!(live.leaving_full(), Some(Some(AutonomyMode::Semi)));
        assert_eq!(live.warning_facts().denies, Some(2));

        // The reach is this session's: another row borrows nothing from it,
        // and a session that is over has no reach whatever its record says.
        live.selected = 1;
        assert_eq!(live.leaving_full(), None);
        assert_eq!(live.warning_facts(), Facts::default());
        live.selected = 0;
        live.sessions[0].state = SessionState::Ended;
        assert_eq!(live.full_reach(&live.sessions[0]), None);
        assert_eq!(live.leaving_full(), None);

        // A reading does not move the row: the affirmation is what says the
        // mode, and a reach read for a session that asks is not shown.
        let mut live = LiveData::default();
        live.apply(Update::Sessions(vec![row("s-1", SessionState::Active)]));
        live.apply(Update::Governing(governing(
            Some(AutonomyUntil::Session),
            None,
        )));
        assert_eq!(live.sessions[0].mode, None);
        assert_eq!(live.full_reach(&live.sessions[0]), None);
    }

    // Scenario: El recuento llega al terminar el turno
    #[test]
    fn the_end_of_a_stretch_takes_the_mode_and_the_reach_off_the_session() {
        // A session whose detail is open: its events arrive beside what the
        // daemon affirms of it, in whichever order.
        let mut live = LiveData::default();
        live.apply(Update::Sessions(vec![SessionRow {
            mode: Some(AutonomyMode::Semi),
            ..row("s-1", SessionState::Active)
        }]));
        live.apply(Update::Governing(governing(None, None)));

        // Entering: the event says the reach and what it goes back to — the
        // mode it had — and the affirmation says the mode.
        live.apply(Update::AutonomyChanged {
            session_id: "s-1".into(),
            change: change(serde_json::json!({
                "from": "semi", "to": "full", "until": "turn", "declaredBy": "meltemi"
            })),
        });
        assert_eq!(
            live.sessions[0].mode,
            Some(AutonomyMode::Semi),
            "an event moves no row"
        );
        live.apply(affirmed(
            "s-1",
            SessionState::Active,
            Some(AutonomyMode::Full),
        ));
        assert_eq!(live.sessions[0].mode, Some(AutonomyMode::Full));
        assert_eq!(
            live.full_reach(&live.sessions[0]),
            Some(AutonomyUntil::Turn)
        );
        assert_eq!(live.unread_reach("s-1"), None, "the event already said it");
        assert_eq!(live.leaving_full(), Some(Some(AutonomyMode::Semi)));
        assert_eq!(
            live.warning_facts().denies,
            Some(2),
            "what was read of the session is kept"
        );

        // Asked for again with another reach: the same stretch, going back to
        // the same mode.
        live.apply(Update::AutonomyChanged {
            session_id: "s-1".into(),
            change: change(serde_json::json!({
                "from": "full", "to": "full", "until": "session"
            })),
        });
        assert_eq!(
            live.full_reach(&live.sessions[0]),
            Some(AutonomyUntil::Session)
        );
        assert_eq!(live.leaving_full(), Some(Some(AutonomyMode::Semi)));

        // The turn ends: the row is back in its mode and no reach is left,
        // whichever of the two arrives first.
        let ended = || Update::AutonomyChanged {
            session_id: "s-1".into(),
            change: change(serde_json::json!({
                "from": "full", "to": "semi", "cause": "turn_ended",
                "granted": {
                    "governing": 0, "commands": 1, "network": 0, "outside": 0, "removals": 0,
                    "other": 0
                }
            })),
        };
        let back = || {
            affirmed(
                "s-1",
                SessionState::WaitingInstruction,
                Some(AutonomyMode::Semi),
            )
        };
        for event_first in [true, false] {
            let mut live = live.clone();
            if event_first {
                live.apply(ended());
                assert_eq!(live.full_reach(&live.sessions[0]), None);
                live.apply(back());
            } else {
                live.apply(back());
                assert_eq!(live.full_reach(&live.sessions[0]), None);
                live.apply(ended());
            }
            assert_eq!(live.sessions[0].mode, Some(AutonomyMode::Semi));
            assert_eq!(live.full_reach(&live.sessions[0]), None);
            assert_eq!(live.leaving_full(), None);
            assert_eq!(live.unread_reach("s-1"), None);
        }
    }

    #[test]
    fn each_session_keeps_the_reach_of_its_own_stretch() {
        let mut live = LiveData::default();
        live.apply(Update::Sessions(vec![
            SessionRow {
                mode: Some(AutonomyMode::Full),
                ..row("s-1", SessionState::Active)
            },
            SessionRow {
                mode: Some(AutonomyMode::Full),
                ..row("s-2", SessionState::Active)
            },
        ]));
        live.apply(Update::Governing(governing(
            Some(AutonomyUntil::Session),
            None,
        )));
        live.apply(Update::AutonomyChanged {
            session_id: "s-2".into(),
            change: change(serde_json::json!({ "to": "full", "until": "turn" })),
        });
        // What is known of one is not moved by what is learned of the other.
        assert_eq!(
            live.full_reach(&live.sessions[0]),
            Some(AutonomyUntil::Session)
        );
        assert_eq!(
            live.full_reach(&live.sessions[1]),
            Some(AutonomyUntil::Turn)
        );
        assert_eq!(live.warning_facts().denies, Some(2));
        live.selected = 1;
        assert_eq!(
            live.warning_facts(),
            Facts::default(),
            "what was read for one warning is not said in another's"
        );

        // A stretch asked for again in a session nobody read says nothing of
        // what it goes back to, so nothing is made up for it: the reach stays
        // unread, which is what gets it asked.
        let mut live = LiveData::default();
        live.apply(Update::Sessions(vec![SessionRow {
            mode: Some(AutonomyMode::Full),
            ..row("s-1", SessionState::Active)
        }]));
        live.apply(Update::AutonomyChanged {
            session_id: "s-1".into(),
            change: change(serde_json::json!({
                "from": "full", "to": "full", "until": "session"
            })),
        });
        assert_eq!(live.leaving_full(), None);
        assert!(live.unread_reach("s-1").is_some());
    }

    #[test]
    fn sessions_update_clamps_selection() {
        let mut live = LiveData::new();
        live.apply(Update::Sessions(vec![
            row("a", SessionState::Active),
            row("b", SessionState::Active),
        ]));
        live.selected = 1;
        live.apply(Update::Sessions(vec![row("a", SessionState::Active)]));
        assert_eq!(live.selected, 0, "selection clamps when the list shrinks");
    }

    #[test]
    fn selection_moves_and_clamps() {
        let mut live = LiveData::new();
        live.apply(Update::Sessions(vec![
            row("a", SessionState::Active),
            row("b", SessionState::Active),
        ]));
        live.move_selection(false); // already at top, stays
        assert_eq!(live.selected, 0);
        live.move_selection(true);
        assert_eq!(live.selected, 1);
        live.move_selection(true); // clamps at the bottom
        assert_eq!(live.selected, 1);
        assert_eq!(live.selected_session().unwrap().id, "b");
    }

    #[test]
    fn horizontal_scroll_steps_and_clamps_at_zero() {
        let mut live = LiveData::new();
        live.scroll_horizontal(false);
        assert_eq!(live.h_scroll, 0, "cannot scroll left of the origin");
        live.scroll_horizontal(true);
        let after = live.h_scroll;
        assert!(after > 0, "scrolling right advances");
        live.scroll_horizontal(false);
        assert!(live.h_scroll < after, "scrolling left retreats");
    }

    #[test]
    fn transcript_follows_tail_until_scrolled() {
        // Scenario: Desplazarse suspende el seguimiento; volver al final lo reanuda.
        let mut live = LiveData::new();
        live.apply(Update::TranscriptLine {
            session_id: "s1".into(),
            line: "l1".into(),
        });
        live.apply(Update::TranscriptLine {
            session_id: "s1".into(),
            line: "l2".into(),
        });
        assert!(live.follow_tail);
        assert_eq!(live.scroll, 2);
        live.scroll_up();
        assert!(!live.follow_tail, "scrolling up suspends auto-follow");
        // A new line arrives but does not yank the view because we are scrolled.
        live.apply(Update::TranscriptLine {
            session_id: "s1".into(),
            line: "l3".into(),
        });
        assert!(!live.follow_tail);
        // Scrolling back to the tail re-enables following.
        live.scroll_down();
        live.scroll_down();
        assert!(live.follow_tail, "returning to the tail resumes following");
    }

    #[test]
    fn fleet_update_replaces_the_snapshot() {
        let mut live = LiveData::new();
        assert!(live.fleet.is_none(), "no snapshot before the first answer");
        live.apply(Update::Fleet(FleetSnapshot {
            registry_version: "fixture-1".into(),
            rows: vec![FleetRow {
                id: "one".into(),
                name: "One".into(),
                level: 1,
                verified_level: None,
                verified_version: None,
                detected: true,
                binary_path: Some("/bin/one".into()),
                configured: false,
                custom: false,
                profile: false,
                origin: None,
                underlying_agent: None,
                install_state: None,
                layers: Vec::new(),
                remedy: None,
                legal_note: None,
            }],
        }));
        let snapshot = live.fleet.as_ref().expect("snapshot stored");
        assert_eq!(snapshot.registry_version, "fixture-1");
        assert_eq!(snapshot.rows.len(), 1);
    }

    // Scenario: La lista no crece sin tope
    #[test]
    fn the_list_of_notices_is_bounded_and_the_oldest_leave() {
        let mut live = LiveData::new();
        for n in 1..=NOTICE_CAP + 7 {
            live.apply(Update::Notice(format!("aviso {n}")));
        }
        assert_eq!(live.notices.len(), NOTICE_CAP);
        assert_eq!(live.notices.first().map(String::as_str), Some("aviso 8"));
        assert_eq!(
            live.notices.last().map(String::as_str),
            Some(format!("aviso {}", NOTICE_CAP + 7).as_str())
        );
        // The count of unseen never exceeds what the list holds.
        assert_eq!(live.notices_unseen, NOTICE_CAP);
        live.see_notices();
        assert_eq!(live.notices_unseen, 0);
    }

    #[test]
    fn a_notice_gets_its_life_from_the_frame_that_first_shows_it() {
        let mut live = LiveData::new();
        // A shell at rest: the last frame was drawn long ago.
        live.clock(500);
        live.apply(Update::Notice("permiso vencido".into()));
        // Its life starts at the next frame, not at that old instant.
        live.clock(2_000);
        assert_eq!(live.alert_notice(), Some("permiso vencido"));
        live.clock(2_009);
        assert_eq!(live.alert_notice(), Some("permiso vencido"));
        live.clock(2_010);
        assert_eq!(live.alert_notice(), None);

        // Another one restarts the line, with a life of its own.
        live.apply(Update::Notice("otro aviso".into()));
        live.clock(2_011);
        assert_eq!(live.alert_notice(), Some("otro aviso"));
        assert_eq!(live.notices_unseen, 2, "both wait in the list, unseen");
    }

    #[test]
    fn with_the_life_switched_off_a_notice_stays_until_the_list_is_opened() {
        let mut live = LiveData::new();
        live.notice_life = 0;
        live.apply(Update::Notice("permiso vencido".into()));
        live.clock(1_000);
        live.clock(99_000);
        assert_eq!(live.alert_notice(), Some("permiso vencido"));
        assert_eq!(live.alert_remaining(), None, "no clock to wake for");
        live.see_notices();
        assert_eq!(
            live.alert_notice(),
            None,
            "opening the list is what retires it"
        );
    }

    #[test]
    fn the_life_the_user_chose_is_the_life_of_the_alert_line() {
        let mut live = LiveData::new();
        live.notice_life = 20;
        live.apply(Update::Notice("permiso vencido".into()));
        live.clock(100);
        live.clock(119);
        assert_eq!(live.alert_notice(), Some("permiso vencido"));
        live.clock(120);
        assert_eq!(live.alert_notice(), None);
    }

    #[test]
    fn pending_and_notice_updates() {
        let mut live = LiveData::new();
        live.apply(Update::Pending(3));
        assert_eq!(live.pending_permissions, 3);
        live.apply(Update::Notice("permiso vencido".into()));
        assert_eq!(live.notices, vec!["permiso vencido".to_string()]);
    }

    #[test]
    fn daemon_loss_freezes_the_transcript_with_a_cut_marker() {
        // Scenario: Caída durante el streaming
        // marca de corte, sin auto-follow.
        let mut live = LiveData::new();
        live.apply(Update::Conn(ConnState::Connected {
            version: "0.1.0".into(),
            uptime_s: 1,
            sessions: 1,
        }));
        live.apply(Update::TranscriptLine {
            session_id: "s1".into(),
            line: "[s1] agent_message".into(),
        });
        live.apply(Update::Conn(ConnState::Unreachable {
            detail: "closed".into(),
        }));
        assert!(!live.follow_tail, "auto-follow stops on daemon loss");
        assert!(
            live.transcript.last().unwrap().contains("cortada"),
            "a cut marker is appended: {:?}",
            live.transcript
        );
    }

    #[test]
    fn a_detail_view_takes_only_its_own_sessions_transcript() {
        // Scenario: Cliente que llega a mitad de sesión — with more than one
        // session streaming to a connection, the open detail must not
        // interleave a foreign transcript into the one on screen.
        let mut live = LiveData::new();
        // No detail open: whatever streams is shown (the pre-existing shape).
        live.apply(Update::TranscriptLine {
            session_id: "s1".into(),
            line: "before".into(),
        });
        assert_eq!(live.transcript.len(), 1);

        // Drilled into s1: its lines land, another session's are dropped.
        live.observed_live = Some("s1".into());
        live.apply(Update::TranscriptLine {
            session_id: "s1".into(),
            line: "mine".into(),
        });
        live.apply(Update::TranscriptLine {
            session_id: "s2".into(),
            line: "someone else's".into(),
        });
        assert_eq!(
            live.transcript,
            vec!["before".to_string(), "mine".to_string()],
            "only the observed session's lines are kept"
        );

        // Leaving the detail stops filtering.
        live.observed_live = None;
        live.apply(Update::TranscriptLine {
            session_id: "s2".into(),
            line: "after".into(),
        });
        assert_eq!(live.transcript.len(), 3);
    }
}
