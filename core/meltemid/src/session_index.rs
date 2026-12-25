// SPDX-License-Identifier: Apache-2.0

//! Session metadata index (sesiones-reanudables D1).
//!
//! Beyond the per-session JSONL log, the daemon keeps an append-only index of
//! session metadata per project — `sessions/index.jsonl` next to the logs — so
//! sessions can be listed, inspected and resumed after they end or after the
//! daemon restarts. The **logs are the source of truth**: when the index is
//! missing or damaged, it is rebuilt from the logs. A session with no recorded
//! end is `interrupted` (a crash leaves no ghost "active" sessions).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use meltemi_proto::{
    AutonomyExit, AutonomyMode, Continuity, FailureCause, FailurePhase, FleetResolutionSource,
    OpenedBy, SessionEvent, SessionEventKind, TurnStatus,
};

/// What a record knows of its session as one stretch of a conversation
/// (conversacion-que-continua design D2). Its fields are written beside the
/// record's own, so a reader built before them reads the rest as it always did.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StretchFacts {
    /// The conversation the session is a stretch of: the id of its first
    /// stretch. Absent in a record written before conversations existed; the
    /// fold then follows `resumed_from` to the root of the chain.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub conversation_id: Option<String>,
    /// How the session continues the stretch before it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub continuity: Option<Continuity>,
    /// Who opened the conversation. Absent reads as a flow.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub opened_by: Option<OpenedBy>,
    /// Why the session ended: the reason of its `session_ended`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub end_reason: Option<String>,
    /// Where its agent failed, when it did.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub failure_phase: Option<FailurePhase>,
    /// The cause of that failure, as the agent gave it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub failure_cause: Option<FailureCause>,
    /// How many instructions it accepted and never sent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unsent: Option<u32>,
    /// Whether the session was last known waiting for an instruction, with no
    /// turn in flight. The log has no event for a turn that ends while the
    /// session goes on, so this is what tells a daemon that died in the middle
    /// of a turn from one that died while the session waited. Kept in the
    /// index alone, like the level.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub waiting: Option<bool>,
    /// Whether the session ran under a posture of its own: the rules a flow
    /// of the method gives the sessions it opens, which no person's rule and
    /// no mode changes (deliberating, or writing the method's artifacts).
    /// Only its flow can open a session under that posture, so an instruction
    /// opens no stretch of it: one opened here would run under the project's
    /// rules instead. Kept in the index alone, like the level; once said of a
    /// session, no later line takes it back.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub own_posture: bool,
    /// How many prompts the log says went out. Read from the log, never
    /// written to the index.
    #[serde(skip)]
    pub prompts: u32,
    /// When the log recorded its last event. Read from the log only.
    #[serde(skip)]
    pub last_event_at: Option<String>,
}

impl StretchFacts {
    /// The first stretch of a conversation a flow opened.
    #[must_use]
    pub fn first(session_id: &str) -> Self {
        Self {
            conversation_id: Some(session_id.to_string()),
            opened_by: Some(OpenedBy::Flow),
            ..Self::default()
        }
    }

    /// The first stretch of a conversation a person opened.
    #[must_use]
    pub fn by_person(session_id: &str) -> Self {
        Self {
            opened_by: Some(OpenedBy::Person),
            ..Self::first(session_id)
        }
    }

    /// The same stretch, of a session that runs under a posture of its own.
    #[must_use]
    pub fn under_its_own_posture(self) -> Self {
        Self {
            own_posture: true,
            ..self
        }
    }

    /// How a session ended, for the record that closes it.
    #[must_use]
    pub fn ended(reason: &str, unsent: u32) -> Self {
        Self {
            end_reason: Some(reason.to_string()),
            unsent: Some(unsent),
            ..Self::default()
        }
    }

    /// Takes from `later` whatever it knows.
    fn learn(&mut self, later: Self) {
        if later.conversation_id.is_some() {
            self.conversation_id = later.conversation_id;
        }
        if later.continuity.is_some() {
            self.continuity = later.continuity;
        }
        if later.opened_by.is_some() {
            self.opened_by = later.opened_by;
        }
        if later.end_reason.is_some() {
            self.end_reason = later.end_reason;
        }
        if later.failure_phase.is_some() {
            self.failure_phase = later.failure_phase;
        }
        if later.failure_cause.is_some() {
            self.failure_cause = later.failure_cause;
        }
        if later.unsent.is_some() {
            self.unsent = later.unsent;
        }
        if later.waiting.is_some() {
            self.waiting = later.waiting;
        }
        self.own_posture |= later.own_posture;
    }

    /// Takes from the log whatever the index never said, and what only the
    /// log says.
    fn fill(&mut self, from_log: Self) {
        self.conversation_id = self.conversation_id.take().or(from_log.conversation_id);
        self.continuity = self.continuity.or(from_log.continuity);
        self.opened_by = self.opened_by.or(from_log.opened_by);
        self.end_reason = self.end_reason.take().or(from_log.end_reason);
        self.failure_phase = self.failure_phase.or(from_log.failure_phase);
        self.failure_cause = self.failure_cause.take().or(from_log.failure_cause);
        self.unsent = self.unsent.or(from_log.unsent);
        self.prompts = from_log.prompts;
        self.last_event_at = from_log.last_event_at;
    }
}

/// Notes in the index whether a session is waiting for its next instruction,
/// with no turn in flight (conversacion-que-continua design D3). Written when
/// it starts to wait and when a prompt goes out again; the last note is what a
/// daemon that finds the session without an end reads.
///
/// The line is a record of the session like any other of the index: a reader
/// built before the note folds it and ignores what it does not know.
///
/// # Errors
///
/// Returns the I/O error when the index cannot be written.
pub fn note_waiting(
    session_log: &Path,
    session_id: &str,
    agent_command: &[String],
    project_root: &Path,
    waiting: bool,
) -> std::io::Result<()> {
    use std::io::Write;
    let note = SessionRecord {
        session_id: session_id.to_string(),
        agent_command: agent_command.to_vec(),
        project_root: project_root.display().to_string(),
        level: 1,
        // Folded into the record the session already has, which keeps its own
        // start: this one is never the first line of a session that waits.
        started_at: crate::clock::now_rfc3339(),
        ended_at: None,
        final_status: None,
        agent_session_id: None,
        supports_load: false,
        resumed_from: None,
        agent_id: None,
        profile: None,
        mode: None,
        model: None,
        effort: None,
        source: None,
        title: None,
        stretch: StretchFacts {
            waiting: Some(waiting),
            ..StretchFacts::default()
        },
    };
    let mut line = serde_json::to_string(&note).expect("SessionRecord serializes");
    line.push('\n');
    std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(session_log.with_file_name("index.jsonl"))?
        .write_all(line.as_bytes())
}

/// One session's persisted metadata (one JSON line in `index.jsonl`). A start
/// record has no end fields; the end record is complete, so a last-wins fold
/// per session id reconstructs the session.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionRecord {
    pub session_id: String,
    pub agent_command: Vec<String>,
    pub project_root: String,
    /// The integration level the session ran at (1-4); defaults to 1 for
    /// records written before levels existed.
    #[serde(default = "one_level")]
    pub level: u8,
    pub started_at: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ended_at: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub final_status: Option<TurnStatus>,
    /// The agent's own session id (needed to request a resume/load).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agent_session_id: Option<String>,
    /// Whether the agent announced session-load support in its handshake.
    #[serde(default)]
    pub supports_load: bool,
    /// When this session resumed another, the original session id.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub resumed_from: Option<String>,
    /// The catalog id the agent resolved to, when the resolution named one
    /// (multiproyecto-suscripciones design D4).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agent_id: Option<String>,
    /// The launch profile — the subscription — the session ran under: the NAME
    /// only, never its env overlay (§2).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub profile: Option<String>,
    /// The autonomy mode the session declared, when it declared one. Persisted
    /// because a listing that cannot say what a session was allowed to decide
    /// cannot show it, and `#[serde(default)]` because records written before
    /// modes existed declared none (modos-de-autonomia).
    ///
    /// Never `full`, whatever a line of the index says: this is the mode a
    /// continuation starts under, and `full` belongs to the stretch it was
    /// declared for (modo-sin-preguntas D5). The index is a file, and no file
    /// puts that mode in force.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mode: Option<meltemi_proto::AutonomyMode>,
    /// The model that effectively governed, recoverable from the log's own
    /// resolution event like the agent and the title are.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    /// The effort that effectively governed, on the same terms.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub effort: Option<String>,
    /// HOW the agent resolved (profile, catalog id, configured). Recorded by
    /// the writers that resolved through the fleet; absent elsewhere, because
    /// it cannot be derived from the other two — a catalog id and a configured
    /// agent that names one look identical (tablero-de-carrera design D2).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<FleetResolutionSource>,
    /// The title derived from the instruction that opened the session. Absent
    /// for sessions that no user sentence started — a dispatched race lane —
    /// and for every session recorded before titles existed
    /// (titulo-de-sesion design D2).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    /// The session as a stretch of its conversation.
    #[serde(flatten)]
    pub stretch: StretchFacts,
}

/// Serde default for the level field (level 1).
fn one_level() -> u8 {
    1
}

impl SessionRecord {
    /// Whether the session can be resumed: the agent supports load and its
    /// session id is known. One that ran under a posture of its own is not:
    /// it is continued from its flow, whatever its agent can load.
    #[must_use]
    pub fn resumable(&self) -> bool {
        self.supports_load && self.opened_agent_session() && !self.stretch.own_posture
    }

    /// Whether the session opened a session of its agent that a continuation
    /// can go back to. One whose lever was refused opened one and never sent
    /// it a prompt: there is nothing in it to go back to, and going back to
    /// it would be going on with a model nobody chose.
    #[must_use]
    pub fn opened_agent_session(&self) -> bool {
        self.agent_session_id.is_some()
            && self.stretch.end_reason.as_deref() != Some("lever_refused")
    }
}

/// The sessions directory for a project key.
pub fn sessions_dir(data_dir: &Path, project_key: &str) -> PathBuf {
    data_dir.join("projects").join(project_key).join("sessions")
}

fn index_path(data_dir: &Path, project_key: &str) -> PathBuf {
    sessions_dir(data_dir, project_key).join("index.jsonl")
}

/// Appends a metadata record to a project's index (creating it if needed).
pub fn append(data_dir: &Path, project_key: &str, record: &SessionRecord) -> std::io::Result<()> {
    use std::io::Write;
    let path = index_path(data_dir, project_key);
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let mut line = serde_json::to_string(record).expect("SessionRecord serializes");
    line.push('\n');
    let mut file = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&path)?;
    file.write_all(line.as_bytes())
}

/// A change of autonomy, as its own line of the index: the last one is the mode
/// the session has, and none is a mode like any other.
#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct AutonomyNote {
    session_id: String,
    /// The mode a continuation starts under: never `full`.
    autonomy_now: Option<meltemi_proto::AutonomyMode>,
    /// Whether a stretch of `full` is running over that mode. It is only ever
    /// read to SAY that a conversation ran that way; nothing puts the mode in
    /// force from here.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    full: bool,
}

/// Notes that a session's autonomy changed, beside its log: continuing the
/// session later continues under the mode it had, even after a crash. `mode` is
/// the one it goes back to when `full` is what is running.
///
/// # Errors
///
/// Returns the I/O error when the index cannot be written.
pub fn note_autonomy(
    session_log: &Path,
    session_id: &str,
    mode: Option<meltemi_proto::AutonomyMode>,
    full: bool,
) -> std::io::Result<()> {
    use std::io::Write;
    let note = AutonomyNote {
        session_id: session_id.to_string(),
        autonomy_now: AutonomyMode::kept(mode),
        full,
    };
    let mut line = serde_json::to_string(&note).expect("AutonomyNote serializes");
    line.push('\n');
    std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(session_log.with_file_name("index.jsonl"))?
        .write_all(line.as_bytes())
}

/// Whether a session was running in `full` when it was last heard of: for one
/// that is over, whether it ended in it. A continuation says so, and starts
/// without it (modo-sin-preguntas D5).
///
/// Read from the notes of the index, and from the session's own log when the
/// index has none for it.
#[must_use]
pub fn ended_in_full(data_dir: &Path, project_key: &str, session_id: &str) -> bool {
    let noted = std::fs::read_to_string(index_path(data_dir, project_key))
        .ok()
        .and_then(|contents| {
            contents
                .lines()
                // A record of the session reads as a note that says nothing:
                // only what is not a record is one.
                .filter(|line| serde_json::from_str::<SessionRecord>(line).is_err())
                .filter_map(|line| serde_json::from_str::<AutonomyNote>(line).ok())
                .rfind(|note| note.session_id == session_id)
                .map(|note| note.full)
        });
    noted.unwrap_or_else(|| {
        let log = sessions_dir(data_dir, project_key).join(format!("{session_id}.jsonl"));
        let mut full = false;
        for event in std::fs::read_to_string(log)
            .unwrap_or_default()
            .lines()
            .filter_map(|line| serde_json::from_str::<SessionEvent>(line).ok())
        {
            if let SessionEventKind::AutonomyChanged {
                from, to, cause, ..
            } = event.kind
            {
                if to == Some(AutonomyMode::Full) {
                    full = true;
                } else if from == Some(AutonomyMode::Full) {
                    // A session that died in it is one that ended in it.
                    full = cause == Some(AutonomyExit::SessionEnded);
                }
            }
        }
        full
    })
}

/// The metadata records of a project, most recent first. Reads the index and
/// folds it last-wins; when the index is absent, rebuilds from the logs.
pub fn records_for_project(data_dir: &Path, project_key: &str) -> Vec<SessionRecord> {
    let dir = sessions_dir(data_dir, project_key);
    let mut folded: BTreeMap<String, SessionRecord> = BTreeMap::new();

    let index = index_path(data_dir, project_key);
    let from_index = std::fs::read_to_string(&index).ok();
    if let Some(contents) = &from_index {
        for line in contents.lines().filter(|l| !l.trim().is_empty()) {
            if let Ok(record) = serde_json::from_str::<SessionRecord>(line) {
                // Last write wins, but keep an end that a later start would
                // otherwise clobber (records are appended start-then-end).
                merge_into(&mut folded, record);
            } else if let Ok(note) = serde_json::from_str::<AutonomyNote>(line)
                && let Some(record) = folded.get_mut(&note.session_id)
            {
                record.mode = note.autonomy_now;
            }
        }
    }

    // Rebuild from logs when the index gave us nothing (missing/damaged): the
    // logs are the source of truth. Also fills in sessions the index missed,
    // and what the index missed of a session it has: a line of the index is
    // written after the event it repeats, and a daemon can die in between.
    for record in rebuild_from_logs(&dir) {
        match folded.get_mut(&record.session_id) {
            Some(known) => fill_from_log(known, record),
            None => {
                folded.insert(record.session_id.clone(), record);
            }
        }
    }

    // Whoever wrote the line, of the index or of a log, `full` is not a mode a
    // record hands on.
    for record in folded.values_mut() {
        record.mode = AutonomyMode::kept(record.mode);
    }

    let mut records: Vec<SessionRecord> = folded.into_values().collect();
    // Most recent first.
    records.sort_by(|a, b| b.started_at.cmp(&a.started_at));
    records
}

/// Completes what the index knows of a session with what its log says: the end
/// the index never got, and the agent's own session (conversacion-que-continua
/// design D1). The index wins wherever it knows.
fn fill_from_log(known: &mut SessionRecord, from_log: SessionRecord) {
    if known.ended_at.is_none() && from_log.ended_at.is_some() {
        known.ended_at = from_log.ended_at;
        known.final_status = known.final_status.or(from_log.final_status);
    }
    if known.agent_session_id.is_none() {
        known.agent_session_id = from_log.agent_session_id;
    }
    known.supports_load |= from_log.supports_load;
    // And what governed, for a session whose only line of the index is the
    // note of its opening: the agent confirms its levers after it.
    known.model = known.model.take().or(from_log.model);
    known.effort = known.effort.take().or(from_log.effort);
    known.agent_id = known.agent_id.take().or(from_log.agent_id);
    known.profile = known.profile.take().or(from_log.profile);
    known.source = known.source.or(from_log.source);
    known.title = known.title.take().or(from_log.title);
    known.stretch.fill(from_log.stretch);
}

/// Notes in the index, beside a session's log, the agent session that log has
/// just recorded as opened: the id a later load asks for and whether the agent
/// announced load (conversacion-que-continua design D1).
///
/// The line is the session's record as its log tells it, so every reader of
/// the index folds it like any other, including one built before this note
/// existed. A log that names no agent session notes nothing.
///
/// # Errors
///
/// Returns the I/O error when the index cannot be written.
pub fn note_agent_session(session_log: &Path) -> std::io::Result<()> {
    use std::io::Write;
    let Some(record) = record_from_log(session_log).filter(|r| r.agent_session_id.is_some()) else {
        return Ok(());
    };
    let mut line = serde_json::to_string(&record).expect("SessionRecord serializes");
    line.push('\n');
    std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(session_log.with_file_name("index.jsonl"))?
        .write_all(line.as_bytes())
}

/// Merges a record into the fold, preferring recorded ends and known agent
/// ids over the partial start record.
fn merge_into(folded: &mut BTreeMap<String, SessionRecord>, record: SessionRecord) {
    match folded.get_mut(&record.session_id) {
        None => {
            folded.insert(record.session_id.clone(), record);
        }
        Some(existing) => {
            if record.ended_at.is_some() {
                existing.ended_at = record.ended_at;
                existing.final_status = record.final_status;
            }
            if record.agent_session_id.is_some() {
                existing.agent_session_id = record.agent_session_id;
            }
            existing.supports_load |= record.supports_load;
            if record.resumed_from.is_some() {
                existing.resumed_from = record.resumed_from;
            }
            // A known resolution is never clobbered by a record that omits it.
            if record.agent_id.is_some() {
                existing.agent_id = record.agent_id;
            }
            if record.profile.is_some() {
                existing.profile = record.profile;
            }
            if record.source.is_some() {
                existing.source = record.source;
            }
            // Same reason, and the one that bites hardest: the closing record
            // carries no title, so without this the title would show while the
            // session ran and vanish the moment it ended.
            if record.title.is_some() {
                existing.title = record.title;
            }
            // What governed can be known only later: a lever set on the agent's
            // announcement is confirmed after the start record was written, and
            // the closing record is what carries it (modelo-por-opcion-anunciada
            // design D6).
            if record.model.is_some() {
                existing.model = record.model;
            }
            if record.effort.is_some() {
                existing.effort = record.effort;
            }
            existing.stretch.learn(record.stretch);
        }
    }
}

/// Reconstructs metadata from every session log in `dir` (skipping the index).
pub fn rebuild_from_logs(dir: &Path) -> Vec<SessionRecord> {
    let mut records = Vec::new();
    let Ok(entries) = std::fs::read_dir(dir) else {
        return records;
    };
    for entry in entries.filter_map(Result::ok) {
        let path = entry.path();
        let is_log = path.extension().is_some_and(|e| e == "jsonl")
            && path.file_name().is_some_and(|n| n != "index.jsonl");
        if !is_log {
            continue;
        }
        if let Some(record) = record_from_log(&path) {
            records.push(record);
        }
    }
    records
}

/// Builds a metadata record by folding one session's JSONL log.
fn record_from_log(path: &Path) -> Option<SessionRecord> {
    let contents = std::fs::read_to_string(path).ok()?;
    let session_id = path.file_stem()?.to_str()?.to_string();

    let mut resumed_from = None;
    let mut agent_command = Vec::new();
    let mut project_root = String::new();
    let mut started_at = None;
    let mut ended_at = None;
    let mut final_status = None;
    let mut agent_id = None;
    let mut profile = None;
    let mut source = None;
    let mut title = None;
    let mut mode = None;
    let mut model = None;
    let mut effort = None;
    let mut agent_session_id = None;
    let mut supports_load = false;
    let mut stretch = StretchFacts::default();
    // The instructions accepted and not yet sent, by id.
    let mut accepted: Vec<String> = Vec::new();

    for line in contents.lines().filter(|l| !l.trim().is_empty()) {
        let Ok(event) = serde_json::from_str::<SessionEvent>(line) else {
            continue;
        };
        if started_at.is_none() {
            started_at = Some(event.ts.clone());
        }
        stretch.last_event_at = Some(event.ts.clone());
        match event.kind {
            SessionEventKind::SessionStarted {
                resumed_from: parent,
                agent_command: cmd,
                project_root: root,
                title: name,
                mode: declared,
                stretch: stands,
                ..
            } => {
                // Which conversation it is a stretch of, and how it continues
                // it: the log says so too (conversacion-que-continua D2).
                stretch.conversation_id = stands.conversation_id;
                stretch.continuity = stands.continuity;
                stretch.opened_by = stands.opened_by;
                resumed_from = parent;
                agent_command = cmd;
                project_root = root;
                // Recoverable from the log alone, like the title: a rebuilt
                // record that could not say what the session was allowed to
                // decide would be a record missing the fact that matters most.
                mode = declared;
                // The start event is what makes the title recoverable without
                // the index, the same job the resolution event does for the
                // agent (titulo-de-sesion design D3).
                title = name;
            }
            // The resolution event is what makes agent and subscription
            // recoverable without the index (multiproyecto-suscripciones D2).
            SessionEventKind::AgentResolved {
                agent_id: id,
                profile: prof,
                source: src,
                model: ran_model,
                effort: ran_effort,
                ..
            } => {
                agent_id = id;
                profile = prof;
                source = Some(src);
                // Recoverable from the log alone, like the agent itself: a
                // rebuilt record can still say with which model a session ran.
                model = ran_model;
                effort = ran_effort;
            }
            // The levers set on the agent's announcement, once it confirmed
            // them: the resolution event carries only what travelled by flag
            // (modelo-por-opcion-anunciada design D6).
            SessionEventKind::LeversApplied {
                model: set_model,
                effort: set_effort,
            } => {
                if set_model.is_some() {
                    model = set_model;
                }
                if set_effort.is_some() {
                    effort = set_effort;
                }
            }
            // Entering `full` leaves the mode the session goes back to as it
            // is; leaving it says which one that is.
            SessionEventKind::AutonomyChanged { to, .. } => {
                if to != Some(AutonomyMode::Full) {
                    mode = to;
                }
            }
            // What a later load needs, on the record from the moment the agent
            // answered (conversacion-que-continua design D1).
            SessionEventKind::AgentSessionOpened {
                agent_session_id: id,
                supports_load: load,
            } => {
                agent_session_id = Some(id);
                supports_load = load;
            }
            SessionEventKind::TurnCompleted { stop_reason } => final_status = Some(stop_reason),
            SessionEventKind::SessionEnded { reason } => {
                ended_at = Some(event.ts.clone());
                stretch.end_reason = Some(reason);
                stretch.unsent.get_or_insert(0);
            }
            // How the stretch stands as a pause, from the log alone
            // (conversacion-que-continua design D3, D6, D7).
            SessionEventKind::InstructionQueued { id: Some(id), .. } => accepted.push(id),
            SessionEventKind::PromptSent { instruction_id, .. } => {
                stretch.prompts += 1;
                accepted.retain(|id| Some(id) != instruction_id.as_ref());
            }
            SessionEventKind::InstructionUnsent { .. } => {
                stretch.unsent = Some(stretch.unsent.unwrap_or(0) + 1);
            }
            SessionEventKind::Error { phase, cause, .. } => {
                stretch.failure_phase = phase;
                stretch.failure_cause = cause;
            }
            // No prompt went out and the agent did not fail: the daemon's own
            // account of what was refused, for a pause that has to say why.
            SessionEventKind::LeverRefused(refusal) => {
                stretch.failure_phase = Some(FailurePhase::Open);
                stretch.failure_cause = Some(FailureCause {
                    kind: Some("lever_refused".into()),
                    detail: format!(
                        "the agent did not take the {} `{}`",
                        match refusal.lever {
                            meltemi_proto::SessionLever::Model => "model",
                            meltemi_proto::SessionLever::Effort => "effort",
                        },
                        refusal.requested
                    ),
                    ..FailureCause::default()
                });
            }
            _ => {}
        }
    }

    // A session nobody closed wrote no account of what it never sent: what it
    // had accepted and not sent when it was last heard of is that account.
    if ended_at.is_none() && !accepted.is_empty() {
        stretch.unsent = Some(accepted.len() as u32);
    }

    // A log with no start event is not a usable session record.
    let started_at = started_at?;
    if agent_command.is_empty() {
        return None;
    }
    Some(SessionRecord {
        session_id,
        agent_command,
        project_root,
        // The log does not carry the level; a reconstructed record defaults
        // to 1 (the index carries the real level when present).
        level: 1,
        started_at,
        ended_at,
        final_status,
        // The agent's own session and whether it loads, when the log recorded
        // its opening. A log written before that event names neither, and its
        // session is inspectable but not resumable.
        agent_session_id,
        supports_load,
        resumed_from,
        title,
        // Agent, subscription and HOW it resolved come from the resolution
        // event when the log recorded one; a log without it states nothing
        // rather than guessing.
        agent_id,
        profile,
        source,
        mode,
        model,
        effort,
        stretch,
    })
}

/// Every project key that has a sessions directory under `data_dir`.
pub fn all_project_keys(data_dir: &Path) -> Vec<String> {
    let projects = data_dir.join("projects");
    let Ok(entries) = std::fs::read_dir(&projects) else {
        return Vec::new();
    };
    entries
        .filter_map(Result::ok)
        .filter(|e| e.path().join("sessions").is_dir())
        .filter_map(|e| e.file_name().to_str().map(String::from))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("meltemi-sidx-{}-{tag}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    fn started(id: &str, ts: &str) -> SessionRecord {
        SessionRecord {
            mode: None,
            model: None,
            effort: None,
            session_id: id.into(),
            agent_command: vec!["mock-agent".into()],
            project_root: "/repo".into(),
            level: 1,
            started_at: ts.into(),
            ended_at: None,
            final_status: None,
            agent_session_id: None,
            supports_load: false,
            resumed_from: None,
            agent_id: None,
            profile: None,
            source: None,
            title: None,
            stretch: StretchFacts::default(),
        }
    }

    // Scenario: El título sobrevive al cierre de la sesión
    #[test]
    fn the_title_survives_the_record_that_closes_the_session() {
        let data = temp("title-fold");
        let mut opening = started("s-title", "2026-08-09T10:00:00Z");
        opening.title = Some("Corregir el login".into());
        append(&data, "k", &opening).unwrap();

        // The closing record carries no title — that is the ordinary shape, and
        // it is exactly what would erase it without the fold's own branch.
        let mut closing = started("s-title", "2026-08-09T10:00:00Z");
        closing.ended_at = Some("2026-08-09T10:05:00Z".into());
        closing.final_status = Some(TurnStatus::Completed);
        assert!(closing.title.is_none(), "the closing record names nothing");
        append(&data, "k", &closing).unwrap();

        let folded = records_for_project(&data, "k");
        let record = folded.iter().find(|r| r.session_id == "s-title").unwrap();
        assert_eq!(
            record.title.as_deref(),
            Some("Corregir el login"),
            "a title shown while the session ran must not vanish when it ends"
        );
        assert!(
            record.ended_at.is_some(),
            "and the end still won its fields"
        );
    }

    #[test]
    fn append_then_fold_keeps_the_end_over_the_start() {
        let data = temp("fold");
        append(&data, "k", &started("s1", "2026-07-11T10:00:00Z")).unwrap();
        // The end record completes s1.
        append(
            &data,
            "k",
            &SessionRecord {
                mode: None,
                model: None,
                effort: None,
                ended_at: Some("2026-07-11T10:05:00Z".into()),
                final_status: Some(TurnStatus::Completed),
                agent_session_id: Some("agent-s1".into()),
                supports_load: true,
                ..started("s1", "2026-07-11T10:00:00Z")
            },
        )
        .unwrap();

        let records = records_for_project(&data, "k");
        assert_eq!(records.len(), 1);
        assert_eq!(records[0].ended_at.as_deref(), Some("2026-07-11T10:05:00Z"));
        assert!(records[0].resumable(), "load-capable ended session resumes");
        std::fs::remove_dir_all(&data).ok();
    }

    // Scenario: Lo que rigió queda en el registro
    #[test]
    fn what_governed_is_taken_from_the_record_that_knew_it() {
        // A lever set on the agent's announcement is confirmed after the start
        // record was written: the closing record carries it, and the fold must
        // take it rather than keep the start's silence.
        let data = temp("governed-fold");
        append(&data, "k", &started("s-lever", "2026-09-25T10:00:00Z")).unwrap();
        let mut closing = started("s-lever", "2026-09-25T10:00:00Z");
        closing.ended_at = Some("2026-09-25T10:05:00Z".into());
        closing.final_status = Some(TurnStatus::Completed);
        closing.model = Some("slow".into());
        closing.effort = Some("high".into());
        append(&data, "k", &closing).unwrap();

        let records = records_for_project(&data, "k");
        assert_eq!(records[0].model.as_deref(), Some("slow"));
        assert_eq!(records[0].effort.as_deref(), Some("high"));

        // And a later record that knows nothing never erases it.
        let mut silent = started("s-flag", "2026-09-25T11:00:00Z");
        silent.model = Some("gpt-x".into());
        append(&data, "k", &silent).unwrap();
        let mut closing = started("s-flag", "2026-09-25T11:00:00Z");
        closing.ended_at = Some("2026-09-25T11:05:00Z".into());
        append(&data, "k", &closing).unwrap();
        let records = records_for_project(&data, "k");
        let flag = records.iter().find(|r| r.session_id == "s-flag").unwrap();
        assert_eq!(flag.model.as_deref(), Some("gpt-x"));
        std::fs::remove_dir_all(&data).ok();
    }

    #[test]
    fn a_rebuilt_record_reads_what_the_announcement_confirmed() {
        // The resolution event carries only what travelled by flag; the model
        // set on the agent's announcement is recovered from `levers_applied`.
        // A refused lever is recovered from nowhere: it never governed.
        let data = temp("governed-rebuild");
        let dir = sessions_dir(&data, "k");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            dir.join("applied.jsonl"),
            format!(
                "{}\n{}\n{}\n",
                event_line(
                    "session_started",
                    "2026-09-25T10:00:00Z",
                    r#""sessionId":"applied","agentCommand":["mock-agent"],"projectRoot":"/repo""#
                ),
                event_line(
                    "agent_resolved",
                    "2026-09-25T10:00:01Z",
                    r#""binary":"mock-agent","source":"configured","level":1"#
                ),
                event_line(
                    "levers_applied",
                    "2026-09-25T10:00:02Z",
                    r#""model":"slow""#
                ),
            ),
        )
        .unwrap();
        std::fs::write(
            dir.join("refused.jsonl"),
            format!(
                "{}\n{}\n{}\n",
                event_line(
                    "session_started",
                    "2026-09-25T09:00:00Z",
                    r#""sessionId":"refused","agentCommand":["mock-agent"],"projectRoot":"/repo""#
                ),
                event_line(
                    "lever_refused",
                    "2026-09-25T09:00:02Z",
                    r#""lever":"model","requested":"gpt-x","reason":"not_a_value","values":["fast","slow"]"#
                ),
                event_line(
                    "session_ended",
                    "2026-09-25T09:00:03Z",
                    r#""reason":"lever_refused""#
                ),
            ),
        )
        .unwrap();

        let records = records_for_project(&data, "k");
        let applied = records.iter().find(|r| r.session_id == "applied").unwrap();
        assert_eq!(applied.model.as_deref(), Some("slow"));
        let refused = records.iter().find(|r| r.session_id == "refused").unwrap();
        assert_eq!(refused.model, None, "what was refused never governed");
        assert!(refused.ended_at.is_some());
        assert_eq!(refused.final_status, None, "no turn ran");
        std::fs::remove_dir_all(&data).ok();
    }

    #[test]
    fn records_sort_most_recent_first() {
        let data = temp("sort");
        append(&data, "k", &started("old", "2026-07-11T09:00:00Z")).unwrap();
        append(&data, "k", &started("new", "2026-07-11T11:00:00Z")).unwrap();
        let records = records_for_project(&data, "k");
        assert_eq!(records[0].session_id, "new");
        assert_eq!(records[1].session_id, "old");
        std::fs::remove_dir_all(&data).ok();
    }

    // Scenario: El título se recupera del registro
    #[test]
    fn a_rebuilt_record_recovers_the_title_from_the_log() {
        let data = temp("title-rebuild");
        let dir = sessions_dir(&data, "k");
        std::fs::create_dir_all(&dir).unwrap();
        // Two logs and no index: one session named, one not — which is what a
        // dispatched lane and every pre-title session look like.
        std::fs::write(
            dir.join("named.jsonl"),
            format!(
                "{}\n",
                event_line(
                    "session_started",
                    "2026-08-09T10:00:00Z",
                    r#""sessionId":"named","agentCommand":["mock-agent"],"projectRoot":"/repo","title":"Corregir el login""#
                )
            ),
        )
        .unwrap();
        std::fs::write(
            dir.join("unnamed.jsonl"),
            format!(
                "{}\n",
                event_line(
                    "session_started",
                    "2026-08-09T09:00:00Z",
                    r#""sessionId":"unnamed","agentCommand":["mock-agent"],"projectRoot":"/repo""#
                )
            ),
        )
        .unwrap();

        let records = records_for_project(&data, "k");
        let named = records.iter().find(|r| r.session_id == "named").unwrap();
        assert_eq!(
            named.title.as_deref(),
            Some("Corregir el login"),
            "the log is the source of truth, title included"
        );
        let unnamed = records.iter().find(|r| r.session_id == "unnamed").unwrap();
        assert!(
            unnamed.title.is_none(),
            "a log without a title reconstructs without one, never with a guess"
        );
    }

    #[test]
    fn rebuilds_from_logs_when_the_index_is_missing() {
        // Scenario: Índice reconstruible.
        let data = temp("rebuild");
        let dir = sessions_dir(&data, "k");
        std::fs::create_dir_all(&dir).unwrap();
        // A complete log, no index.jsonl.
        let log = format!(
            "{}\n{}\n{}\n",
            event_line(
                "session_started",
                "2026-07-11T10:00:00Z",
                r#""sessionId":"s1","agentCommand":["mock-agent"],"projectRoot":"/repo""#
            ),
            event_line(
                "turn_completed",
                "2026-07-11T10:04:00Z",
                r#""stopReason":"completed""#
            ),
            event_line(
                "session_ended",
                "2026-07-11T10:05:00Z",
                r#""reason":"completed""#
            ),
        );
        std::fs::write(dir.join("s1.jsonl"), log).unwrap();

        let records = records_for_project(&data, "k");
        assert_eq!(records.len(), 1, "the log-only session is listed");
        assert_eq!(records[0].session_id, "s1");
        assert_eq!(records[0].final_status, Some(TurnStatus::Completed));
        assert!(records[0].ended_at.is_some(), "the end was reconstructed");
        assert!(
            !records[0].resumable(),
            "reconstructed sessions are not resumable"
        );
        std::fs::remove_dir_all(&data).ok();
    }

    #[test]
    fn a_log_without_an_end_reconstructs_as_open() {
        // Underpins "interrupted": no session_ended event → no ended_at, which
        // the list handler resolves to interrupted when not active.
        let data = temp("open");
        let dir = sessions_dir(&data, "k");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            dir.join("s2.jsonl"),
            format!(
                "{}\n",
                event_line(
                    "session_started",
                    "2026-07-11T10:00:00Z",
                    r#""sessionId":"s2","agentCommand":["mock-agent"],"projectRoot":"/repo""#
                )
            ),
        )
        .unwrap();
        let records = records_for_project(&data, "k");
        assert_eq!(records.len(), 1);
        assert!(records[0].ended_at.is_none(), "no recorded end");
        std::fs::remove_dir_all(&data).ok();
    }

    #[test]
    fn the_resolution_event_repopulates_agent_and_subscription() {
        // Scenario: Suscripción reconstruida desde el log
        let data = temp("resolution");
        let dir = sessions_dir(&data, "k");
        std::fs::create_dir_all(&dir).unwrap();
        let log = format!(
            "{}
{}
",
            event_line(
                "session_started",
                "2026-07-11T10:00:00Z",
                r#""sessionId":"s3","agentCommand":["claude"],"projectRoot":"/repo""#
            ),
            event_line(
                "agent_resolved",
                "2026-07-11T10:00:01Z",
                r#""binary":"claude","source":"profile","profile":"work","agentId":"claude-code","level":1"#
            ),
        );
        std::fs::write(dir.join("s3.jsonl"), log).unwrap();

        let records = records_for_project(&data, "k");
        assert_eq!(records[0].agent_id.as_deref(), Some("claude-code"));
        assert_eq!(records[0].profile.as_deref(), Some("work"));
        std::fs::remove_dir_all(&data).ok();
    }

    #[test]
    fn a_record_written_before_the_resolution_fields_still_reads() {
        // Older index lines have neither agentId nor profile: the defaults keep
        // them readable instead of dropping the whole session.
        let data = temp("compat");
        let dir = sessions_dir(&data, "k");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            dir.join("index.jsonl"),
            concat!(
                r#"{"sessionId":"s4","agentCommand":["mock-agent"],"#,
                r#""projectRoot":"/repo","level":1,"#,
                r#""startedAt":"2026-07-11T10:00:00Z"}"#,
                "
"
            ),
        )
        .unwrap();
        let records = records_for_project(&data, "k");
        assert_eq!(records.len(), 1, "the pre-field record survives");
        assert!(records[0].agent_id.is_none(), "unknown, not invented");
        assert!(records[0].profile.is_none());
        std::fs::remove_dir_all(&data).ok();
    }

    #[test]
    fn the_fold_keeps_a_known_resolution_over_a_record_that_omits_it() {
        let data = temp("keep-resolution");
        append(
            &data,
            "k",
            &SessionRecord {
                mode: None,
                model: None,
                effort: None,
                agent_id: Some("claude-code".into()),
                profile: Some("work".into()),
                ..started("s5", "2026-07-11T10:00:00Z")
            },
        )
        .unwrap();
        // An end record from a path that does not know the resolution.
        append(
            &data,
            "k",
            &SessionRecord {
                mode: None,
                model: None,
                effort: None,
                ended_at: Some("2026-07-11T10:05:00Z".into()),
                final_status: Some(TurnStatus::Completed),
                ..started("s5", "2026-07-11T10:00:00Z")
            },
        )
        .unwrap();
        let records = records_for_project(&data, "k");
        assert_eq!(records[0].agent_id.as_deref(), Some("claude-code"));
        assert_eq!(records[0].profile.as_deref(), Some("work"));
        std::fs::remove_dir_all(&data).ok();
    }

    // Scenario: Una sesión de un flujo del método no se reintenta
    #[test]
    fn a_posture_of_its_own_is_said_once_and_no_later_line_takes_it_back() {
        let data = temp("own-posture");
        // The record that opens the session says it; the one that closes it
        // may not, and a line added later says the contrary by saying nothing.
        append(
            &data,
            "k",
            &SessionRecord {
                stretch: StretchFacts::first("s-flow").under_its_own_posture(),
                ..started("s-flow", "2026-12-24T10:00:00Z")
            },
        )
        .unwrap();
        append(
            &data,
            "k",
            &SessionRecord {
                ended_at: Some("2026-12-24T10:05:00Z".into()),
                agent_session_id: Some("agent-1".into()),
                supports_load: true,
                stretch: StretchFacts::ended("completed", 0),
                ..started("s-flow", "2026-12-24T10:00:00Z")
            },
        )
        .unwrap();
        // A session of another flow, which carries no posture of its own.
        append(
            &data,
            "k",
            &SessionRecord {
                ended_at: Some("2026-12-24T10:06:00Z".into()),
                agent_session_id: Some("agent-2".into()),
                supports_load: true,
                stretch: StretchFacts::first("s-proposal"),
                ..started("s-proposal", "2026-12-24T10:01:00Z")
            },
        )
        .unwrap();
        let of = |id: &str| {
            records_for_project(&data, "k")
                .into_iter()
                .find(|record| record.session_id == id)
                .expect("the session")
        };
        assert!(of("s-flow").stretch.own_posture);
        assert!(!of("s-flow").resumable(), "its agent loads, and still");
        assert!(!of("s-proposal").stretch.own_posture);
        assert!(of("s-proposal").resumable());

        // On disk it is one more field of the line, absent when it is not so:
        // a reader built before it reads the rest as it always did.
        let index = std::fs::read_to_string(index_path(&data, "k")).unwrap();
        let lines: Vec<&str> = index.lines().collect();
        assert!(lines[0].contains(r#""ownPosture":true"#), "{}", lines[0]);
        assert!(!lines[1].contains("ownPosture"), "{}", lines[1]);
        assert!(!lines[2].contains("ownPosture"), "{}", lines[2]);
        let _ = std::fs::remove_dir_all(&data);
    }

    #[test]
    fn no_line_of_the_index_hands_full_on() {
        // Scenario: Ningún archivo lo activa
        // Scenario: Continuar no devuelve el modo sin preguntas
        let data = temp("full-in-a-file");
        let full = Some(meltemi_proto::AutonomyMode::Full);
        let semi = Some(meltemi_proto::AutonomyMode::Semi);
        // A record somebody wrote by hand, and a note that says the same.
        append(
            &data,
            "k",
            &SessionRecord {
                mode: full,
                ..started("s-record", "2026-12-21T10:00:00Z")
            },
        )
        .unwrap();
        append(&data, "k", &started("s-note", "2026-12-21T10:01:00Z")).unwrap();
        let index = index_path(&data, "k");
        let mut written = std::fs::read_to_string(&index).unwrap();
        written.push_str("{\"sessionId\":\"s-note\",\"autonomyNow\":\"full\"}\n");
        std::fs::write(&index, written).unwrap();
        for record in records_for_project(&data, "k") {
            assert_eq!(record.mode, None, "{}", record.session_id);
        }

        // What the daemon notes of a stretch is the mode it goes back to.
        append(
            &data,
            "k",
            &SessionRecord {
                mode: semi,
                ..started("s-live", "2026-12-21T10:02:00Z")
            },
        )
        .unwrap();
        let log = sessions_dir(&data, "k").join("s-live.jsonl");
        note_autonomy(&log, "s-live", full, true).unwrap();
        let mode_of = |id: &str| {
            records_for_project(&data, "k")
                .into_iter()
                .find(|record| record.session_id == id)
                .and_then(|record| record.mode)
        };
        assert_eq!(mode_of("s-live"), None, "`full` is never what a note keeps");
        note_autonomy(&log, "s-live", semi, true).unwrap();
        assert_eq!(mode_of("s-live"), semi);
        assert!(ended_in_full(&data, "k", "s-live"));
        // Its closing record comes after, and says nothing of the stretch.
        append(
            &data,
            "k",
            &SessionRecord {
                mode: semi,
                ended_at: Some("2026-12-21T10:09:00Z".into()),
                ..started("s-live", "2026-12-21T10:02:00Z")
            },
        )
        .unwrap();
        assert!(ended_in_full(&data, "k", "s-live"), "it ended in it");
        note_autonomy(&log, "s-live", semi, false).unwrap();
        assert!(!ended_in_full(&data, "k", "s-live"));
        assert!(!ended_in_full(&data, "k", "s-record"), "nobody noted it");
        std::fs::remove_dir_all(&data).ok();
    }

    #[test]
    fn a_log_alone_says_whether_a_session_ended_in_full() {
        let data = temp("full-in-a-log");
        let dir = sessions_dir(&data, "k");
        std::fs::create_dir_all(&dir).unwrap();
        let started = event_line(
            "session_started",
            "2026-12-21T10:00:00Z",
            r#""sessionId":"s","agentCommand":["agent"],"projectRoot":"/r","mode":"semi""#,
        );
        let entered = event_line(
            "autonomy_changed",
            "2026-12-21T10:01:00Z",
            r#""from":"semi","to":"full","until":"session","declaredBy":"meltemi""#,
        );
        let left = |cause: &str| {
            event_line(
                "autonomy_changed",
                "2026-12-21T10:02:00Z",
                &format!(r#""from":"full","to":"semi","cause":"{cause}""#),
            )
        };
        let write = |name: &str, lines: &[&str]| {
            std::fs::write(dir.join(format!("{name}.jsonl")), lines.join("\n")).unwrap();
        };
        write("died", &[&started, &entered]);
        write("ended", &[&started, &entered, &left("session_ended")]);
        write("turn", &[&started, &entered, &left("turn_ended")]);
        write("person", &[&started, &entered, &left("person")]);
        write("never", &[&started]);
        for (session, in_full) in [
            ("died", true),
            ("ended", true),
            ("turn", false),
            ("person", false),
            ("never", false),
        ] {
            assert_eq!(ended_in_full(&data, "k", session), in_full, "{session}");
        }
        // And the record rebuilt from any of them goes back to semi.
        for record in records_for_project(&data, "k") {
            assert_eq!(
                record.mode,
                Some(meltemi_proto::AutonomyMode::Semi),
                "{}",
                record.session_id
            );
        }
        std::fs::remove_dir_all(&data).ok();
    }

    // Scenario: El índice reconstruido conserva el id del agente
    #[test]
    fn a_rebuilt_record_keeps_the_agents_session_and_whether_it_loads() {
        let data = temp("opened-rebuild");
        let dir = sessions_dir(&data, "k");
        std::fs::create_dir_all(&dir).unwrap();
        let started = |id: &str| {
            event_line(
                "session_started",
                "2026-12-24T10:00:00Z",
                &format!(r#""sessionId":"{id}","agentCommand":["agent"],"projectRoot":"/r""#),
            )
        };
        let opened = |load: bool| {
            event_line(
                "agent_session_opened",
                "2026-12-24T10:00:01Z",
                &format!(r#""agentSessionId":"agent-1","supportsLoad":{load}"#),
            )
        };
        // No index at all: a turn failed, the daemon died, somebody deleted it.
        std::fs::write(
            dir.join("loads.jsonl"),
            format!("{}\n{}\n", started("loads"), opened(true)),
        )
        .unwrap();
        std::fs::write(
            dir.join("fresh-only.jsonl"),
            format!("{}\n{}\n", started("fresh-only"), opened(false)),
        )
        .unwrap();
        // A log from before the event existed, and one with a line this reader
        // does not know: neither names an agent session, both still rebuild.
        std::fs::write(
            dir.join("older.jsonl"),
            format!(
                "{}\n{}\n",
                started("older"),
                event_line("a_type_of_the_future", "2026-12-24T10:00:02Z", r#""x":1"#)
            ),
        )
        .unwrap();

        let records = records_for_project(&data, "k");
        let of = |id: &str| records.iter().find(|r| r.session_id == id).unwrap();
        assert_eq!(of("loads").agent_session_id.as_deref(), Some("agent-1"));
        assert!(of("loads").supports_load);
        assert!(of("loads").resumable(), "what a later load needs is there");
        assert_eq!(
            of("fresh-only").agent_session_id.as_deref(),
            Some("agent-1")
        );
        assert!(!of("fresh-only").resumable(), "the agent announced no load");
        assert_eq!(of("older").agent_session_id, None);
        assert!(!of("older").resumable());
        std::fs::remove_dir_all(&data).ok();
    }

    // Scenario: Un turno que falla deja la conversación retomable
    #[test]
    fn the_note_of_an_opened_agent_session_outlives_an_end_that_names_none() {
        let data = temp("opened-note");
        let dir = sessions_dir(&data, "k");
        std::fs::create_dir_all(&dir).unwrap();
        append(&data, "k", &started("s", "2026-12-24T10:00:00Z")).unwrap();
        let log = dir.join("s.jsonl");
        std::fs::write(
            &log,
            format!(
                "{}\n{}\n",
                event_line(
                    "session_started",
                    "2026-12-24T10:00:00Z",
                    r#""sessionId":"s","agentCommand":["mock-agent"],"projectRoot":"/repo""#
                ),
                event_line(
                    "agent_session_opened",
                    "2026-12-24T10:00:01Z",
                    r#""agentSessionId":"agent-s","supportsLoad":true"#
                ),
            ),
        )
        .unwrap();
        note_agent_session(&log).unwrap();
        // The session then fails: its closing record names no agent session.
        let mut failed = started("s", "2026-12-24T10:00:00Z");
        failed.ended_at = Some("2026-12-24T10:00:05Z".into());
        append(&data, "k", &failed).unwrap();

        // Read from the index alone, as a daemon that kept its index reads it.
        std::fs::remove_file(&log).unwrap();
        let records = records_for_project(&data, "k");
        assert_eq!(records.len(), 1);
        assert_eq!(records[0].agent_session_id.as_deref(), Some("agent-s"));
        assert!(records[0].resumable());
        assert!(
            records[0].ended_at.is_some(),
            "and the end is still its end"
        );
        std::fs::remove_dir_all(&data).ok();
    }

    #[test]
    fn a_log_completes_what_the_index_missed_of_its_session() {
        // The index holds the start and nothing else: the daemon died before
        // it wrote another line. The log knows the rest.
        let data = temp("index-behind");
        let dir = sessions_dir(&data, "k");
        std::fs::create_dir_all(&dir).unwrap();
        append(&data, "k", &started("s", "2026-12-24T10:00:00Z")).unwrap();
        std::fs::write(
            dir.join("s.jsonl"),
            format!(
                "{}\n{}\n{}\n",
                event_line(
                    "session_started",
                    "2026-12-24T10:00:00Z",
                    r#""sessionId":"s","agentCommand":["mock-agent"],"projectRoot":"/repo""#
                ),
                event_line(
                    "agent_session_opened",
                    "2026-12-24T10:00:01Z",
                    r#""agentSessionId":"agent-s","supportsLoad":true"#
                ),
                event_line(
                    "session_ended",
                    "2026-12-24T10:00:09Z",
                    r#""reason":"completed""#
                ),
            ),
        )
        .unwrap();
        let records = records_for_project(&data, "k");
        assert_eq!(records.len(), 1);
        assert_eq!(records[0].agent_session_id.as_deref(), Some("agent-s"));
        assert_eq!(records[0].ended_at.as_deref(), Some("2026-12-24T10:00:09Z"));
        std::fs::remove_dir_all(&data).ok();
    }

    #[test]
    fn a_session_noted_at_its_opening_still_lists_what_governed_and_how_it_ended() {
        // A flow that keeps no record of its own in the index — `implement`
        // does not — gets one line from the note of its opening. Everything
        // the log learns after it has to reach the listing all the same.
        let data = temp("noted-only");
        let dir = sessions_dir(&data, "k");
        std::fs::create_dir_all(&dir).unwrap();
        let log = dir.join("s.jsonl");
        let opening = format!(
            "{}\n{}\n",
            event_line(
                "session_started",
                "2026-12-24T10:00:00Z",
                r#""sessionId":"s","agentCommand":["mock-agent"],"projectRoot":"/repo""#
            ),
            event_line(
                "agent_session_opened",
                "2026-12-24T10:00:01Z",
                r#""agentSessionId":"agent-s","supportsLoad":false"#
            ),
        );
        std::fs::write(&log, &opening).unwrap();
        note_agent_session(&log).unwrap();
        std::fs::write(
            &log,
            format!(
                "{opening}{}\n{}\n{}\n",
                event_line(
                    "levers_applied",
                    "2026-12-24T10:00:02Z",
                    r#""model":"slow""#
                ),
                event_line(
                    "turn_completed",
                    "2026-12-24T10:00:08Z",
                    r#""stopReason":"completed""#
                ),
                event_line(
                    "session_ended",
                    "2026-12-24T10:00:09Z",
                    r#""reason":"completed""#
                ),
            ),
        )
        .unwrap();
        let records = records_for_project(&data, "k");
        assert_eq!(records.len(), 1);
        assert_eq!(records[0].model.as_deref(), Some("slow"));
        assert_eq!(records[0].final_status, Some(TurnStatus::Completed));
        assert!(
            records[0].ended_at.is_some(),
            "it ended, and lists as ended"
        );
        std::fs::remove_dir_all(&data).ok();
    }

    /// Builds one JSONL session-event line for the tests.
    fn event_line(kind: &str, ts: &str, payload: &str) -> String {
        format!(r#"{{"v":1,"ts":"{ts}","type":"{kind}","payload":{{{payload}}}}}"#)
    }
}

/// The test of the independent review of modo-sin-preguntas (task 1.8). It
/// asserts a promise of the spec delta, failed against the index as it was
/// first written, and holds now.
#[cfg(test)]
mod review {
    use super::*;

    /// permission-rules, "Sin preguntas se activa con un acto explícito": the
    /// mode is read from no file. `SessionRecord::mode` promises it for the
    /// index ("Never `full`, whatever a line of the index says"), and
    /// `session/list` hands a record's mode on as it is for a session that is
    /// not running, on the word that "the index never says `full`". A record
    /// rebuilt from a session's log — which is what a project gets for every
    /// session its index misses — is not passed through the same filter.
    #[test]
    fn no_session_log_hands_full_on_either() {
        // Scenario: Ningún archivo lo activa
        let data = std::env::temp_dir().join(format!(
            "meltemi-sidx-review-{}-full-in-a-log",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&data);
        let dir = sessions_dir(&data, "k");
        std::fs::create_dir_all(&dir).unwrap();
        // A log somebody wrote, or an agent did: it is a file like any other.
        std::fs::write(
            dir.join("written.jsonl"),
            concat!(
                r#"{"v":1,"ts":"2026-12-21T10:00:00Z","type":"session_started","payload":"#,
                r#"{"sessionId":"written","agentCommand":["agent"],"projectRoot":"/r","mode":"full"}}"#,
                "\n"
            ),
        )
        .unwrap();
        let records = records_for_project(&data, "k");
        let record = records
            .iter()
            .find(|record| record.session_id == "written")
            .expect("the session is rebuilt from its log");
        std::fs::remove_dir_all(&data).ok();
        assert_eq!(
            record.mode, None,
            "a record says a session ran in `full` because a file says so, and \
             `session/list` shows it"
        );
    }
}
