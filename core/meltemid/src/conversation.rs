// SPDX-License-Identifier: Apache-2.0

//! The conversation: what lasts (conversacion-que-continua design D2).
//!
//! A session is one **stretch** of a conversation — a process, a session of the
//! agent and a log that only grows — and none of that changes here. What this
//! module adds is the thing a person means when they say "that conversation":
//! every stretch of it, in order, under the id of the first.
//!
//! Nothing is migrated. A record written before conversations existed names no
//! conversation, and its chain of `resumed_from` is followed to its root: the
//! chains that already exist are conversations as they stand. A chain that was
//! branched before conversations were linear keeps every branch, ordered by
//! when each started.
//!
//! The daemon does this once so that four surfaces do not each join chains
//! their own way.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::Path;
use std::sync::Arc;

use serde_json::Value;

use meltemi_proto::{
    Continuation, Continuity, ConversationHandoffReportParams, ConversationHandoffReportResult,
    ConversationInfo, ConversationListParams, ConversationListResult, ConversationLogParams,
    ConversationLogResult, ConversationPause, ConversationState, ConversationWatchParams,
    ConversationWatchResult, DirectDisposition, FailurePhase, OpenedBy, PauseReason,
    SessionDirectParams, SessionDirectResult, SessionStateParams, StretchStart,
};

use crate::rpc::{Peer, RpcError};
use crate::server::DaemonState;
use crate::session_index::{self, SessionRecord};

/// What a conversation whose agent cannot load its session is told an
/// instruction will do: continue with the record, in a new session of the same
/// agent, with the report the daemon composes (design D9).
const WITHOUT_LOAD: Continuation = Continuation::Handoff;

/// The most of a report a person may send back. Theirs is not bounded like
/// the daemon's own, and is not unbounded either.
const MOST_OF_A_REPORT: usize = 64 * 1024;

/// A conversation and its stretches, oldest first. Never empty.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Conversation {
    /// The id of its first stretch.
    pub id: String,
    /// Its stretches, in the order they started.
    pub stretches: Vec<SessionRecord>,
}

impl Conversation {
    /// The stretch a continuation continues: the one that started last.
    #[must_use]
    pub fn last(&self) -> &SessionRecord {
        self.stretches.last().expect("a conversation has a stretch")
    }

    /// The stretch the conversation began with, as far as the records go.
    #[must_use]
    pub fn first(&self) -> &SessionRecord {
        self.stretches
            .first()
            .expect("a conversation has a stretch")
    }

    /// Who opened it. Every stretch carries it over from the first, so any of
    /// them says it when the first is not among the records.
    #[must_use]
    pub fn opened_by(&self) -> Option<OpenedBy> {
        self.stretches
            .iter()
            .find_map(|stretch| stretch.stretch.opened_by)
    }

    /// Whether a stretch of it ran under a posture of its own: the rules a
    /// flow of the method gives the sessions it opens, which no instruction
    /// can give the next one. Any stretch says it for the whole conversation.
    #[must_use]
    pub fn own_posture(&self) -> bool {
        self.stretches
            .iter()
            .any(|stretch| stretch.stretch.own_posture)
    }

    /// The last stretch that opened a session of the agent a continuation can
    /// go back to. A start that failed after it does not take its place: an
    /// attempt that fails does not degrade the conversation (design D5).
    #[must_use]
    pub fn last_opened(&self) -> Option<&SessionRecord> {
        self.stretches
            .iter()
            .rev()
            .find(|stretch| stretch.opened_agent_session())
    }

    /// What an instruction will do to it once it is paused (design D5). The
    /// daemon decides, from what it knows; no client chooses.
    #[must_use]
    pub fn continuation(&self) -> Continuation {
        // A session that ran under rules only its flow gives is continued
        // from its flow, whoever a record says opened it and whatever its
        // agent can load.
        if self.own_posture() {
            return Continuation::None;
        }
        let opened = self.last_opened();
        match self.opened_by() {
            Some(OpenedBy::Person) => match opened {
                Some(stretch) if stretch.supports_load => Continuation::Resume,
                Some(_) => WITHOUT_LOAD,
                // No stretch got as far as a session of the agent: there is
                // nothing to go back to, and nothing was lost by starting over.
                None => Continuation::Retry,
            },
            // A flow composed its first prompt, so it is continued from its
            // flow: neither retried nor handed off. It is resumed where its
            // agent loads, as it always was. A record written before anybody
            // said who opened it is read the same way: what it did before is
            // what it still does.
            Some(OpenedBy::Flow) | None => match opened {
                Some(stretch) if stretch.supports_load => Continuation::Resume,
                _ => Continuation::None,
            },
        }
    }

    /// Why it has no process, and what an instruction will do, read from its
    /// last stretch. Meaningful for a conversation none of whose stretches is
    /// alive.
    #[must_use]
    pub fn pause(&self) -> ConversationPause {
        let last = self.last();
        let facts = &last.stretch;
        let (reason, since) = match &last.ended_at {
            Some(ended) => (reason_of(last), ended.clone()),
            // No end on record and no process: the daemon ended without
            // closing it. It paused when it was last heard of.
            None => (
                PauseReason::DaemonCrashed,
                facts
                    .last_event_at
                    .clone()
                    .unwrap_or_else(|| last.started_at.clone()),
            ),
        };
        // What the crash took with it is a turn, when one was in flight: a
        // prompt had gone out and the session was not known to be waiting.
        let lost_a_turn = reason == PauseReason::DaemonCrashed
            && facts.prompts > 0
            && facts.waiting != Some(true);
        let failed = reason.is_failure() || lost_a_turn;
        ConversationPause {
            reason,
            since,
            failed,
            phase: facts.failure_phase.filter(|_| reason.is_failure()),
            cause: facts.failure_cause.clone().filter(|_| reason.is_failure()),
            continuation: self.continuation(),
            unsent: facts.unsent.unwrap_or(0),
        }
    }

    /// Whether `session_id` names this conversation: its own id, or the id of
    /// any of its stretches. Every verb that takes a session takes either.
    #[must_use]
    pub fn is_named_by(&self, session_id: &str) -> bool {
        self.id == session_id
            || self
                .stretches
                .iter()
                .any(|stretch| stretch.session_id == session_id)
    }
}

/// The conversation each session of `records` is a stretch of, by session id.
///
/// A record that names its conversation is believed. One that does not — every
/// record written before conversations existed — belongs to the conversation
/// of the session it resumed, up to the root of the chain; a session that
/// resumed nothing, or whose parent is not among the records, is the first
/// stretch of its own.
#[must_use]
pub fn ids(records: &[SessionRecord]) -> HashMap<String, String> {
    let by_id: HashMap<&str, &SessionRecord> = records
        .iter()
        .map(|record| (record.session_id.as_str(), record))
        .collect();
    records
        .iter()
        .map(|record| (record.session_id.clone(), root_of(record, &by_id)))
        .collect()
}

fn root_of(record: &SessionRecord, by_id: &HashMap<&str, &SessionRecord>) -> String {
    let mut current = record;
    // A chain somebody wrote in a circle ends where it comes back to itself.
    let mut seen: HashSet<&str> = HashSet::from([record.session_id.as_str()]);
    loop {
        if let Some(conversation) = &current.stretch.conversation_id {
            return conversation.clone();
        }
        let parent = current
            .resumed_from
            .as_deref()
            .and_then(|parent| by_id.get(parent));
        match parent {
            Some(parent) if seen.insert(parent.session_id.as_str()) => current = parent,
            _ => return current.session_id.clone(),
        }
    }
}

/// Groups the records of a project into its conversations, the one with the
/// latest activity first.
#[must_use]
pub fn fold(records: Vec<SessionRecord>) -> Vec<Conversation> {
    let conversation_of = ids(&records);
    let mut grouped: BTreeMap<String, Vec<SessionRecord>> = BTreeMap::new();
    for record in records {
        let conversation = conversation_of
            .get(&record.session_id)
            .cloned()
            .unwrap_or_else(|| record.session_id.clone());
        grouped.entry(conversation).or_default().push(record);
    }
    let mut conversations: Vec<Conversation> = grouped
        .into_iter()
        .map(|(id, stretches)| {
            let stretches = in_order(stretches);
            Conversation { id, stretches }
        })
        .collect();
    conversations.sort_by(|a, b| last_heard(b).cmp(last_heard(a)));
    conversations
}

/// The stretches of one conversation in the order they happened: by when each
/// started, and a stretch always after the one it continued. The instant is
/// kept to the second, and two stretches of one second are still one after the
/// other; the link says which.
fn in_order(mut stretches: Vec<SessionRecord>) -> Vec<SessionRecord> {
    stretches.sort_by(|a, b| {
        a.started_at
            .cmp(&b.started_at)
            .then_with(|| a.session_id.cmp(&b.session_id))
    });
    let mut ordered: Vec<SessionRecord> = Vec::with_capacity(stretches.len());
    while !stretches.is_empty() {
        // The earliest one whose parent is not still waiting its turn. A chain
        // written in a circle has none: the earliest goes, and the rest follow.
        let next = stretches
            .iter()
            .position(|stretch| {
                !stretch.resumed_from.as_deref().is_some_and(|parent| {
                    stretches.iter().any(|other| {
                        other.session_id == parent && other.session_id != stretch.session_id
                    })
                })
            })
            .unwrap_or(0);
        ordered.push(stretches.remove(next));
    }
    ordered
}

/// When a conversation was last heard of, as far as its records say: the end
/// of its last stretch, or its start when it has none.
fn last_heard(conversation: &Conversation) -> &str {
    let last = conversation.last();
    last.ended_at.as_deref().unwrap_or(&last.started_at)
}

/// Why a stretch that ended left its conversation paused, from the reason its
/// end recorded.
fn reason_of(last: &SessionRecord) -> PauseReason {
    let facts = &last.stretch;
    match facts.end_reason.as_deref() {
        Some("idle_timeout") => PauseReason::IdleTimeout,
        Some("no_client") => PauseReason::NoClient,
        Some("idle_cap") => PauseReason::IdleCap,
        Some("user") => PauseReason::User,
        Some("daemon_stopped") => PauseReason::DaemonStopped,
        // No prompt went out: the agent did not take what was asked of it.
        Some("lever_refused") => PauseReason::StartFailed,
        Some("error") => match facts.failure_phase {
            Some(FailurePhase::Launch | FailurePhase::Handshake | FailurePhase::Open) => {
                PauseReason::StartFailed
            }
            Some(FailurePhase::Turn) => PauseReason::TurnFailed,
            Some(FailurePhase::Exit) => PauseReason::ProcessExited,
            // A log from before the phase: a session that sent no prompt did
            // not start, and one that did failed in a turn.
            None if facts.prompts == 0 => PauseReason::StartFailed,
            None => PauseReason::TurnFailed,
        },
        // `completed`, the one turn of a caller that was not staying, and any
        // ending a later daemon words that this one does not know.
        _ => PauseReason::TurnDone,
    }
}

/// `conversation/list`: one entry per conversation, with where it stands, why
/// it is paused and what an instruction will do to it. Reading it launches
/// nothing.
///
/// # Errors
///
/// Invalid params.
pub async fn handle_list(params: Value, state: &Arc<DaemonState>) -> Result<Value, RpcError> {
    let params: ConversationListParams = if params.is_null() {
        ConversationListParams::default()
    } else {
        serde_json::from_value(params)
            .map_err(|e| RpcError::invalid_params(format!("conversation/list: {e}")))?
    };
    // Where every session the registry holds stands, by id.
    let live: HashMap<String, SessionStateParams> = state
        .sessions
        .affirmations()
        .await
        .into_iter()
        .map(|affirmation| (affirmation.session_id.clone(), affirmation))
        .collect();
    let keys = match &params.project_root {
        Some(root) => vec![crate::paths::project_key(Path::new(root))],
        None => session_index::all_project_keys(&state.data_dir),
    };

    let mut conversations: Vec<ConversationInfo> = keys
        .iter()
        .flat_map(|key| of_project(&state.data_dir, key))
        .map(|conversation| entry(&conversation, &live))
        .collect();
    if let Some(wanted) = params.state {
        conversations.retain(|conversation| conversation.state == wanted);
    }
    conversations.sort_by(|a, b| b.last_activity_at.cmp(&a.last_activity_at));
    if let Some(limit) = params.limit {
        conversations.truncate(limit as usize);
    }
    Ok(
        serde_json::to_value(ConversationListResult { conversations })
            .expect("ConversationListResult serializes"),
    )
}

/// One conversation as the list reports it, given where the live sessions
/// stand.
fn entry(
    conversation: &Conversation,
    live: &HashMap<String, SessionStateParams>,
) -> ConversationInfo {
    // Its live stretch, when it has one: a conversation has at most one.
    let alive = conversation.stretches.iter().rev().find_map(|stretch| {
        live.get(&stretch.session_id)
            .filter(|standing| standing.state.is_live())
            .map(|standing| (stretch, standing))
    });
    let current = alive.map_or_else(|| conversation.last(), |(stretch, _)| stretch);
    let pause = alive.is_none().then(|| conversation.pause());
    let latest = |of: fn(&SessionRecord) -> Option<&String>| {
        conversation.stretches.iter().rev().find_map(of).cloned()
    };
    ConversationInfo {
        conversation_id: conversation.id.clone(),
        project_root: current.project_root.clone(),
        title: latest(|stretch| stretch.title.as_ref()),
        agent_command: current.agent_command.clone(),
        agent_id: current.agent_id.clone(),
        profile: current.profile.clone(),
        state: alive.map_or(ConversationState::Paused, |(_, standing)| {
            ConversationState::of(standing.state)
        }),
        session_id: current.session_id.clone(),
        stretches: conversation.stretches.len() as u32,
        started_at: conversation.first().started_at.clone(),
        last_activity_at: match (&alive, &pause) {
            (Some((_, standing)), _) => standing.since.clone(),
            (None, Some(pause)) => pause.since.clone(),
            (None, None) => current.started_at.clone(),
        },
        // What governs the live stretch, or what the next one starts under:
        // the record never says `full`.
        mode: alive.map_or(current.mode, |(_, standing)| standing.mode),
        model: latest(|stretch| stretch.model.as_ref()),
        effort: latest(|stretch| stretch.effort.as_ref()),
        pending_permissions: alive.map_or(0, |(_, standing)| standing.pending_permissions),
        pause,
    }
}

/// How long an instruction waits for a stretch that is ending to be gone
/// before it opens the next one. A stretch that ends closes its agent's
/// process first, and that takes a moment.
const ENDING_GRACE: std::time::Duration = std::time::Duration::from_secs(5);

/// The stretch of the conversation `params` names that is alive, when the
/// session it names is not that stretch itself: an instruction addressed to
/// any stretch reaches the one that can take it (design D2).
pub async fn live_stretch(
    state: &Arc<DaemonState>,
    params: &SessionDirectParams,
) -> Option<String> {
    if state.sessions.is_running(&params.session_id).await {
        return None;
    }
    let (_, conversation) = find(
        &state.data_dir,
        params.project_root.as_deref(),
        &params.session_id,
    )?;
    state.sessions.live_stretch_of(&conversation.id).await
}

/// The stretch a stop that names `session_id` reaches, when the session it
/// names is not alive itself: the live stretch of the conversation it is a
/// stretch of. A stop names a conversation by any of its stretches, as an
/// instruction does (design D2), and a client that listed the conversation
/// while it was paused holds the id of a stretch that is over.
///
/// The conversation's own id is its first stretch's, and the registry answers
/// for it. Any other stretch is found in the record, and only the projects in
/// which a continued stretch is alive are read: no other could hold it.
pub async fn stretch_to_stop(state: &Arc<DaemonState>, session_id: &str) -> Option<String> {
    if state.sessions.is_running(session_id).await {
        return None;
    }
    if let Some(live) = state.sessions.live_stretch_of(session_id).await {
        return Some(live);
    }
    for (live, conversation, root) in state.sessions.live_continuations().await {
        let named = find(&state.data_dir, Some(&root), session_id)
            .is_some_and(|(_, found)| found.id == conversation);
        if named {
            return Some(live);
        }
    }
    None
}

/// Refuses an instruction that names a mode for a session that is alive in
/// another one (permission-rules, "La autonomía se puede elegir al
/// continuar"). Naming the mode it already has changes nothing and passes.
///
/// # Errors
///
/// The refusal, which says the mode in force and that nothing was queued.
pub async fn refuse_another_mode(
    state: &Arc<DaemonState>,
    params: &SessionDirectParams,
) -> Result<(), RpcError> {
    refuse_another_mode_of(state, &params.session_id, params).await
}

async fn refuse_another_mode_of(
    state: &Arc<DaemonState>,
    live: &str,
    params: &SessionDirectParams,
) -> Result<(), RpcError> {
    use crate::session::InForce;
    let Some(named) = params.mode else {
        return Ok(());
    };
    let in_force = match state.sessions.in_force(live).await {
        InForce::Governed(governed) => {
            if governed.governance.is_fixed() {
                return Err(crate::full_mode::fixed_posture("session/direct"));
            }
            governed.governance.mode()
        }
        // It takes instructions and its agent has not been launched: nothing
        // governs it yet, and the mode it was opened in is the one that will.
        // Whoever lost the turn to open it and names another is refused as
        // over any live session, not queued into a mode they did not name.
        InForce::Opening(mode) => mode,
        // A flow's session, which no instruction gives a mode to.
        InForce::Undeclared => return Err(crate::full_mode::fixed_posture("session/direct")),
        // It is over: the instruction opens the next stretch, and names its mode.
        InForce::Gone => return Ok(()),
    };
    if in_force == named {
        return Ok(());
    }
    let word = |mode: Option<meltemi_proto::AutonomyMode>| {
        mode.map_or(
            "none (its rules decide alone)",
            meltemi_proto::AutonomyMode::as_str,
        )
    };
    Err(RpcError::invalid_params(format!(
        "session/direct: session `{live}` is alive in mode `{}`, not `{}`; nothing was queued. \
         Change its autonomy with `session/set-autonomy`, then send the instruction",
        word(in_force),
        word(named),
    )))
}

/// `session/direct` on a paused conversation: opens its next stretch with the
/// instruction as its prompt, by the continuation the daemon declares for it
/// (design D4, D5).
///
/// One stretch at a time. An instruction that arrives while another is opening
/// the conversation waits its turn, finds the stretch alive, and queues in it:
/// two processes never load the same session of the agent. And the stretch it
/// continues is always the last, whichever stretch named the conversation: no
/// branch grows from an old one.
///
/// # Errors
///
/// A conversation nobody knows; one that is continued from its flow; one
/// whose configuration no longer launches the same agent; a lever the agent
/// refuses; and the failure of the agent itself, when the caller waits for it.
pub async fn continue_with(
    state: &Arc<DaemonState>,
    peer: &Peer,
    params: &SessionDirectParams,
) -> Result<Value, RpcError> {
    let located = || {
        find(
            &state.data_dir,
            params.project_root.as_deref(),
            &params.session_id,
        )
    };
    let nobody = || {
        crate::server::not_directable(
            &params.session_id,
            format!("no session `{}` is active or resumable", params.session_id),
        )
    };
    let Some((_, known)) = located() else {
        return Err(nobody());
    };
    let opening = state.sessions.opening(&known.id).await;

    // Whoever had the turn may have opened the very stretch this instruction
    // was going to open. Then it is one more instruction of that stretch.
    let deadline = tokio::time::Instant::now() + ENDING_GRACE;
    while let Some(live) = state.sessions.live_stretch_of(&known.id).await {
        let Some((queue, log)) = state.sessions.direct_target(&live).await else {
            return Err(RpcError::application(
                meltemi_proto::error_codes::SESSION_NOT_FOUND,
                "session does not accept direction",
                "session_not_directable",
                format!(
                    "session `{live}` is active but does not accept direction; only \
                     interactive sessions can be steered"
                ),
                Some("Wait for this session to finish, or steer an interactive one.".into()),
            ));
        };
        // It turned out to be alive: a mode named for a paused conversation is
        // not put in force on it, and nothing is queued under another one.
        refuse_another_mode_of(state, &live, params).await?;
        if let Some(position) = queue.enqueue(params.instruction.clone(), &log).await {
            let result = SessionDirectResult {
                disposition: DirectDisposition::Queued,
                session_id: live,
                resumed_from: None,
                queue_position: Some(position as u32),
                status: None,
                denied_permissions: 0,
                empty_turn: false,
                conversation_id: Some(known.id),
            };
            return Ok(serde_json::to_value(result).expect("SessionDirectResult serializes"));
        }
        // Alive and no longer taking instructions: it is ending. The next
        // stretch waits for it to be gone, so that its process is.
        if tokio::time::Instant::now() >= deadline {
            return Err(RpcError::application(
                meltemi_proto::error_codes::SESSION_NOT_FOUND,
                "the conversation is still pausing",
                "session_not_directable",
                format!("session `{live}` is ending and has not left yet"),
                Some("Send the instruction again in a moment.".into()),
            ));
        }
        tokio::time::sleep(std::time::Duration::from_millis(25)).await;
    }

    // Read again, now that nothing of it is alive: a stretch that was ending
    // has written how it ended, and what an instruction does depends on it.
    let Some((key, conversation)) = located() else {
        return Err(nobody());
    };
    let last = conversation.last();
    if let Some(named) = params.mode {
        // `full` is declared for a session that runs, with its reach and a
        // person's acknowledgement: no conversation is continued in it.
        if named.is_some_and(meltemi_proto::AutonomyMode::needs_declaration) {
            return Err(RpcError::invalid_params(
                "session/direct: a conversation is not continued in `full`; continue it, and \
                 declare `full` on the session that runs with `session/set-autonomy`",
            ));
        }
        // A flow carries rules of its own, and no mode changes them.
        if conversation.opened_by() != Some(OpenedBy::Person) {
            return Err(crate::full_mode::fixed_posture("session/direct"));
        }
    }
    let kept = levers_of(
        &session_index::sessions_dir(&state.data_dir, &key),
        &conversation,
    );
    let sessions_dir = session_index::sessions_dir(&state.data_dir, &key);
    // A person who sends a report asks to continue with the record, whatever
    // an instruction alone would have done: after a load the agent refused,
    // both ways out are offered (design D5). A flow's session takes none.
    let asked_to_hand_off = params.handoff.is_some();
    if asked_to_hand_off
        && (conversation.opened_by() != Some(OpenedBy::Person) || conversation.own_posture())
    {
        return Err(not_continued(&conversation, &params.session_id));
    }
    if params
        .handoff
        .as_ref()
        .is_some_and(|report| report.len() > MOST_OF_A_REPORT)
    {
        return Err(RpcError::invalid_params(format!(
            "session/direct: the handoff report is larger than {MOST_OF_A_REPORT} bytes"
        )));
    }
    let continuation = if asked_to_hand_off {
        Continuation::Handoff
    } else {
        conversation.continuation()
    };
    let (continuity, load_session_id, report) = match continuation {
        Continuation::Resume => (
            Continuity::Resumed,
            conversation
                .last_opened()
                .and_then(|stretch| stretch.agent_session_id.clone()),
            None,
        ),
        Continuation::Retry => (Continuity::Retried, None, None),
        // The text as the person left it; none sent, the daemon's own; sent
        // empty, none travels.
        Continuation::Handoff => (
            Continuity::HandedOff,
            None,
            Some(match &params.handoff {
                Some(theirs) => theirs.clone(),
                None => crate::handoff::compose(&sessions_dir, &conversation).text,
            })
            .filter(|report| !report.trim().is_empty()),
        ),
        Continuation::None => {
            return Err(not_continued(&conversation, &params.session_id));
        }
    };
    crate::server::open_stretch(
        state,
        peer,
        crate::server::NextStretch {
            conversation_id: &conversation.id,
            opened_by: conversation.opened_by(),
            own_posture: conversation.own_posture(),
            previous: last,
            continuity,
            load_session_id,
            instruction: &params.instruction,
            // A start that failed is tried again with what it had asked for.
            // Anything else goes on with what the agent last confirmed.
            levers: match continuity {
                Continuity::Retried => kept.asked_by_last,
                Continuity::Resumed | Continuity::HandedOff => kept.confirmed,
            },
            report,
            mode: params.mode,
            detach: params.detach,
            opening,
        },
    )
    .await
}

/// The refusal for a conversation an instruction does nothing to, saying
/// where it is continued from.
fn not_continued(conversation: &Conversation, named: &str) -> RpcError {
    if conversation.own_posture() {
        return own_posture(named);
    }
    if conversation.opened_by() == Some(OpenedBy::Flow) {
        return RpcError::application(
            meltemi_proto::error_codes::SESSION_NOT_FOUND,
            "session not directable",
            "session_not_found",
            format!(
                "session `{named}` was opened by a flow of the method and its agent does not \
                 load its session: it is continued from its flow"
            ),
            Some(
                "Run its flow again (`propose`, `plan`, `implement`) to continue the work.".into(),
            ),
        );
    }
    crate::server::not_directable(
        named,
        format!("session `{named}` has ended and its agent does not support resuming"),
    )
}

/// The refusal for a session that ran under a posture of its own: no
/// instruction opens a stretch of it.
pub(crate) fn own_posture(named: &str) -> RpcError {
    RpcError::application(
        meltemi_proto::error_codes::SESSION_NOT_FOUND,
        "session not directable",
        "session_not_found",
        format!(
            "session `{named}` was opened by a flow of the method that runs under rules of its \
             own, which an instruction cannot give its next stretch: it is continued from its flow"
        ),
        Some("Run its flow again (`explore`, `plan`, `constitution`) to continue the work.".into()),
    )
}

/// A model and an effort, either of which may not have been chosen.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Levers {
    /// The provider's model name, as it was given.
    pub model: Option<String>,
    /// The effort, in the provider's vocabulary.
    pub effort: Option<String>,
}

/// What the logs of a conversation say about its model and its effort.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct KeptLevers {
    /// The last the agent confirmed in the conversation (design D8): what
    /// travelled by launch flag, what it confirmed on its announcement when a
    /// stretch opened, and what it announced after a person changed it with
    /// the session open. A lever nobody ever chose is not one: the agent's own
    /// default is the agent's to keep, and is not pinned here.
    pub confirmed: Levers,
    /// What its last stretch started with, whether or not the agent got to
    /// confirm it: what a start that failed is tried again with.
    pub asked_by_last: Levers,
}

/// Reads the model and the effort of a conversation from the logs of its
/// stretches, in order. Only the logs: no file of the agent is read.
#[must_use]
pub fn levers_of(sessions_dir: &Path, conversation: &Conversation) -> KeptLevers {
    use meltemi_proto::{SessionEvent, SessionEventKind, SessionLever};
    let mut kept = KeptLevers::default();
    for stretch in &conversation.stretches {
        if !safe_id(&stretch.session_id) {
            continue;
        }
        // What the index says travelled by flag, for a log from before the
        // start event said what the session starts with.
        kept.asked_by_last = Levers {
            model: stretch.model.clone(),
            effort: stretch.effort.clone(),
        };
        // What the agent last announced in this stretch, lever by lever: a
        // value that differs from the one before it was changed with the
        // session open, by a person or by the agent, and governs since.
        let mut announced: (Option<String>, Option<String>) = (None, None);
        let mut announcements = 0;
        let log =
            std::fs::read_to_string(sessions_dir.join(format!("{}.jsonl", stretch.session_id)))
                .unwrap_or_default();
        for event in log
            .lines()
            .filter_map(|line| serde_json::from_str::<SessionEvent>(line).ok())
        {
            match event.kind {
                SessionEventKind::SessionStarted {
                    stretch: starts, ..
                } => {
                    if starts.model.is_some() || starts.effort.is_some() {
                        kept.asked_by_last = Levers {
                            model: starts.model,
                            effort: starts.effort,
                        };
                    }
                }
                SessionEventKind::AgentResolved { model, effort, .. }
                | SessionEventKind::LeversApplied { model, effort } => {
                    if model.is_some() {
                        kept.confirmed.model = model;
                    }
                    if effort.is_some() {
                        kept.confirmed.effort = effort;
                    }
                }
                SessionEventKind::ConfigOptionsAnnounced { options } => {
                    let now = (
                        announced_value(&options, SessionLever::Model),
                        announced_value(&options, SessionLever::Effort),
                    );
                    // The first announcement of a stretch is the agent saying
                    // where it starts; only a later one is a change.
                    if announcements > 0 {
                        if now.0.is_some() && now.0 != announced.0 {
                            kept.confirmed.model.clone_from(&now.0);
                        }
                        if now.1.is_some() && now.1 != announced.1 {
                            kept.confirmed.effort.clone_from(&now.1);
                        }
                    }
                    announced = now;
                    announcements += 1;
                }
                _ => {}
            }
        }
    }
    kept
}

/// What the agent's announcement says a lever holds, when exactly one of its
/// options carries the lever's category. None, or more than one, says nothing:
/// which one is "the model" is not guessed.
fn announced_value(
    options: &[meltemi_proto::SessionConfigOption],
    lever: meltemi_proto::SessionLever,
) -> Option<String> {
    let category = crate::lever_options::category(lever);
    let mut carrying = options
        .iter()
        .filter(|option| option.category.as_deref() == Some(category));
    let only = carrying.next()?;
    carrying
        .next()
        .is_none()
        .then(|| crate::lever_options::current_of(only))
}

/// Takes the restore point of a stretch that continues a conversation, as the
/// free session takes its own before its first turn, and records it in the
/// stretch's log. `None` when the folder cannot be snapshotted, which starts
/// the stretch all the same.
pub async fn restore_point(
    project_root: &Path,
    session_id: &str,
    previous: &SessionRecord,
    log: &Arc<tokio::sync::Mutex<crate::session_log::SessionLog>>,
) -> Option<String> {
    if let Some((_, remedy)) = crate::free_session::missing_restore_point(project_root) {
        tracing::info!(
            root = %project_root.display(),
            "a conversation continues without a restore point: {remedy}"
        );
        return None;
    }
    // The agent slot of the triple: the catalog id, or the program's own name.
    let agent = previous.agent_id.clone().unwrap_or_else(|| {
        previous
            .agent_command
            .first()
            .map(|program| {
                Path::new(program).file_stem().map_or_else(
                    || program.clone(),
                    |stem| stem.to_string_lossy().into_owned(),
                )
            })
            .unwrap_or_else(|| "agent".to_string())
    });
    match crate::checkpoints::create(
        project_root,
        project_root,
        crate::free_session::FREE_CHANGE,
        session_id,
        &agent,
    ) {
        Ok(record) => {
            let mut log = log.lock().await;
            let _ = log.append(meltemi_proto::SessionEventKind::CheckpointCreated {
                git_ref: record.git_ref.clone(),
                change: record.change,
                task: record.task,
                agent: record.agent,
            });
            Some(record.git_ref)
        }
        Err(error) => {
            tracing::warn!(error = %error, "the restore point of a continued conversation failed");
            None
        }
    }
}

/// How many lines `conversation/log` returns when the caller names no limit:
/// the page of `session/log`.
const LOG_PAGE: usize = 200;

/// Whether an id is safe as the name of a log file: the alphabet of the ids
/// the daemon mints. An id read from a file is checked before it becomes a
/// path.
pub(crate) fn safe_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 128
        && id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

/// A refusal for a conversation nobody knows, with the standing remedy.
fn unknown(method: &str, id: &str) -> RpcError {
    RpcError::application(
        meltemi_proto::error_codes::SESSION_NOT_FOUND,
        "conversation not found",
        "session_not_found",
        format!("{method}: no conversation is named by `{id}`"),
        Some("List conversations with `conversation/list` and name one of them.".into()),
    )
}

/// `conversation/log`: a page of the whole thread — the lines of the logs of
/// the conversation's stretches, as they are and in order — and where each
/// stretch starts. Nothing is added to what the logs hold, and reading it
/// launches nothing.
///
/// # Errors
///
/// Invalid params, or a conversation nobody knows.
pub fn handle_log(params: Value, state: &Arc<DaemonState>) -> Result<Value, RpcError> {
    let params: ConversationLogParams = serde_json::from_value(params)
        .map_err(|e| RpcError::invalid_params(format!("conversation/log: {e}")))?;
    if !safe_id(&params.conversation_id) {
        return Err(RpcError::invalid_params(
            "conversation/log: invalid conversation id",
        ));
    }
    let Some((key, conversation)) = find(
        &state.data_dir,
        params.project_root.as_deref(),
        &params.conversation_id,
    ) else {
        return Err(unknown("conversation/log", &params.conversation_id));
    };

    let dir = session_index::sessions_dir(&state.data_dir, &key);
    let mut thread: Vec<String> = Vec::new();
    let mut stretches = Vec::with_capacity(conversation.stretches.len());
    for stretch in &conversation.stretches {
        let lines: Vec<String> = if safe_id(&stretch.session_id) {
            std::fs::read_to_string(dir.join(format!("{}.jsonl", stretch.session_id)))
                .unwrap_or_default()
                .lines()
                .map(str::to_string)
                .collect()
        } else {
            Vec::new()
        };
        stretches.push(StretchStart {
            session_id: stretch.session_id.clone(),
            offset: thread.len() as u32,
            lines: lines.len() as u32,
        });
        thread.extend(lines);
    }

    let total = thread.len();
    let start = (params.offset.unwrap_or(0) as usize).min(total);
    let limit = params.limit.map_or(LOG_PAGE, |limit| limit as usize);
    let end = start.saturating_add(limit).min(total);
    let result = ConversationLogResult {
        conversation_id: conversation.id,
        total: total as u32,
        offset: start as u32,
        lines: thread.drain(start..end).collect(),
        stretches,
    };
    Ok(serde_json::to_value(result).expect("ConversationLogResult serializes"))
}

/// `conversation/handoff-report`: the report a conversation is continued with
/// when its agent cannot load its session, composed from the daemon's own
/// record and bounded (design D9). A surface shows it before anything is sent.
/// Reading it opens no stretch and launches nothing.
///
/// # Errors
///
/// Invalid params, or a conversation nobody knows.
pub fn handle_handoff_report(params: Value, state: &Arc<DaemonState>) -> Result<Value, RpcError> {
    let params: ConversationHandoffReportParams = serde_json::from_value(params)
        .map_err(|e| RpcError::invalid_params(format!("conversation/handoff-report: {e}")))?;
    if !safe_id(&params.conversation_id) {
        return Err(RpcError::invalid_params(
            "conversation/handoff-report: invalid conversation id",
        ));
    }
    let Some((key, conversation)) = find(
        &state.data_dir,
        params.project_root.as_deref(),
        &params.conversation_id,
    ) else {
        return Err(unknown(
            "conversation/handoff-report",
            &params.conversation_id,
        ));
    };
    let report = crate::handoff::compose(
        &session_index::sessions_dir(&state.data_dir, &key),
        &conversation,
    );
    Ok(serde_json::to_value(ConversationHandoffReportResult {
        conversation_id: conversation.id,
        report: report.text,
        lines: report.lines,
        omitted: report.omitted,
    })
    .expect("ConversationHandoffReportResult serializes"))
}

/// `conversation/watch`: declare (or drop) a connection's interest in the
/// events of a conversation — of its live stretch and of every stretch opened
/// after, with no further request. Its state is the connection's, like that of
/// `session/watch`, so the set it changes is the caller's.
///
/// A conversation nobody knows is not an error: a client may be asking about
/// one that is about to exist, and it is watched by the id it was given.
///
/// # Errors
///
/// Invalid params.
pub async fn watch(
    params: Value,
    state: &Arc<DaemonState>,
    watched: &mut HashSet<String>,
) -> Result<Value, RpcError> {
    let params: ConversationWatchParams = serde_json::from_value(params)
        .map_err(|e| RpcError::invalid_params(format!("conversation/watch: {e}")))?;
    if !safe_id(&params.conversation_id) {
        return Err(RpcError::invalid_params(
            "conversation/watch: invalid conversation id",
        ));
    }
    // Whichever stretch named it, what is watched is the conversation. A
    // stretch that is alive knows its conversation without reading anything.
    let conversation_id = match state
        .sessions
        .conversation_of(&params.conversation_id)
        .await
    {
        Some(conversation) => conversation,
        None => find(
            &state.data_dir,
            params.project_root.as_deref(),
            &params.conversation_id,
        )
        .map_or_else(
            || params.conversation_id.clone(),
            |(_, conversation)| conversation.id,
        ),
    };
    if params.watch {
        watched.insert(conversation_id.clone());
    } else {
        watched.remove(&conversation_id);
    }
    let session_id = state.sessions.live_stretch_of(&conversation_id).await;
    Ok(serde_json::to_value(ConversationWatchResult {
        conversation_id,
        watching: params.watch,
        session_id,
    })
    .expect("ConversationWatchResult serializes"))
}

/// The conversations of one project, by the key its sessions are logged under.
#[must_use]
pub fn of_project(data_dir: &Path, project_key: &str) -> Vec<Conversation> {
    // A stretch is a session this daemon opened, and its id is one the daemon
    // minted. A line of the index that names any other is no stretch of
    // anything: it is not listed, its id never becomes a path, and nothing is
    // continued from it.
    let mut records = session_index::records_for_project(data_dir, project_key);
    records.retain(|record| safe_id(&record.session_id));
    fold(records)
}

/// Finds the conversation `session_id` names — by its own id or by the id of
/// any of its stretches — within one project when a root is given, or across
/// every project otherwise. Answers it with the key its sessions are logged
/// under.
#[must_use]
pub fn find(
    data_dir: &Path,
    project_root: Option<&str>,
    session_id: &str,
) -> Option<(String, Conversation)> {
    let keys = match project_root {
        Some(root) => vec![crate::worktrees::log_key(Path::new(root))],
        None => session_index::all_project_keys(data_dir),
    };
    keys.into_iter().find_map(|key| {
        of_project(data_dir, &key)
            .into_iter()
            .find(|conversation| conversation.is_named_by(session_id))
            .map(|conversation| (key, conversation))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::session_index::StretchFacts;

    fn stretch(id: &str, started_at: &str, resumed_from: Option<&str>) -> SessionRecord {
        SessionRecord {
            session_id: id.into(),
            agent_command: vec!["mock-agent".into()],
            project_root: "/repo".into(),
            level: 1,
            started_at: started_at.into(),
            ended_at: None,
            final_status: None,
            agent_session_id: None,
            supports_load: false,
            resumed_from: resumed_from.map(str::to_string),
            agent_id: None,
            profile: None,
            mode: None,
            model: None,
            effort: None,
            source: None,
            title: None,
            stretch: StretchFacts::default(),
        }
    }

    fn declared(mut record: SessionRecord, conversation: &str) -> SessionRecord {
        record.stretch.conversation_id = Some(conversation.into());
        record
    }

    fn order(conversation: &Conversation) -> Vec<&str> {
        conversation
            .stretches
            .iter()
            .map(|stretch| stretch.session_id.as_str())
            .collect()
    }

    // Scenario: Tres tramos declaran una conversación
    #[test]
    fn three_stretches_that_declare_one_conversation_are_one() {
        let records = vec![
            declared(stretch("c", "2026-12-24T12:00:00Z", Some("b")), "a"),
            declared(stretch("a", "2026-12-24T10:00:00Z", None), "a"),
            declared(stretch("b", "2026-12-24T11:00:00Z", Some("a")), "a"),
            declared(stretch("other", "2026-12-24T09:00:00Z", None), "other"),
        ];
        let conversations = fold(records);
        assert_eq!(conversations.len(), 2);
        let one = &conversations[0];
        assert_eq!(one.id, "a", "the id of the first stretch");
        assert_eq!(order(one), ["a", "b", "c"]);
        assert_eq!(one.last().session_id, "c");
        // Any of its stretches names it, and so does its own id.
        for name in ["a", "b", "c"] {
            assert!(one.is_named_by(name), "{name}");
        }
        assert!(!one.is_named_by("other"));
    }

    // Scenario: Una cadena anterior al cambio es una conversación
    #[test]
    fn a_chain_written_before_conversations_is_the_conversation_of_its_root() {
        // Two sessions linked by `resumedFrom` and naming no conversation.
        let records = vec![
            stretch("second", "2026-08-16T09:00:00Z", Some("first")),
            stretch("first", "2026-08-16T08:36:00Z", None),
        ];
        let conversation_of = ids(&records);
        assert_eq!(conversation_of["first"], "first");
        assert_eq!(conversation_of["second"], "first");
        let conversations = fold(records);
        assert_eq!(conversations.len(), 1, "nothing was migrated to get here");
        assert_eq!(order(&conversations[0]), ["first", "second"]);

        // And a stretch opened after the change continues that same one.
        let records = vec![
            stretch("first", "2026-08-16T08:36:00Z", None),
            stretch("second", "2026-08-16T09:00:00Z", Some("first")),
            declared(
                stretch("third", "2026-12-24T10:00:00Z", Some("second")),
                "first",
            ),
        ];
        let conversations = fold(records);
        assert_eq!(conversations.len(), 1);
        assert_eq!(order(&conversations[0]), ["first", "second", "third"]);
    }

    #[test]
    fn a_chain_that_was_branched_keeps_every_branch_in_the_order_they_started() {
        // Before conversations were linear, one session could be resumed
        // twice. Both branches are stretches of the root's conversation.
        let records = vec![
            stretch("root", "2026-08-16T08:00:00Z", None),
            stretch("late-branch", "2026-08-16T11:00:00Z", Some("root")),
            stretch("early-branch", "2026-08-16T09:00:00Z", Some("root")),
            stretch("leaf", "2026-08-16T10:00:00Z", Some("early-branch")),
        ];
        let conversations = fold(records);
        assert_eq!(conversations.len(), 1);
        assert_eq!(conversations[0].id, "root");
        assert_eq!(
            order(&conversations[0]),
            ["root", "early-branch", "leaf", "late-branch"]
        );
        assert_eq!(
            conversations[0].last().session_id,
            "late-branch",
            "what a continuation continues is the stretch that started last"
        );
    }

    #[test]
    fn stretches_of_the_same_second_follow_the_chain_not_their_ids() {
        // Three stretches started within one second: the instant cannot order
        // them, and their ids are random. The link does.
        let now = "2026-12-24T10:00:00Z";
        let records = vec![
            declared(stretch("a-third", now, Some("z-second")), "m-first"),
            declared(stretch("m-first", now, None), "m-first"),
            declared(stretch("z-second", now, Some("m-first")), "m-first"),
        ];
        let conversations = fold(records);
        assert_eq!(order(&conversations[0]), ["m-first", "z-second", "a-third"]);
        assert_eq!(conversations[0].last().session_id, "a-third");
    }

    /// Writes the log of a stretch from `(type, payload)` pairs.
    fn write_log(dir: &Path, id: &str, events: &[(&str, serde_json::Value)]) {
        std::fs::create_dir_all(dir).expect("the folder");
        let lines: Vec<String> = events
            .iter()
            .map(|(kind, payload)| {
                serde_json::json!({
                    "v": 1, "ts": "2026-12-24T10:00:00Z", "type": kind, "payload": payload
                })
                .to_string()
            })
            .collect();
        std::fs::write(dir.join(format!("{id}.jsonl")), lines.join("\n")).expect("the log");
    }

    /// What an agent announces: a model selector and an effort toggle.
    fn announced(model: &str, thinking: bool) -> serde_json::Value {
        serde_json::json!({ "options": [
            { "id": "model", "name": "Model", "category": "model", "type": "select",
              "currentValue": model,
              "values": [{ "id": "fast", "name": "Fast" }, { "id": "slow", "name": "Slow" }] },
            { "id": "thinking", "name": "Thinking", "category": "thought_level",
              "type": "boolean", "currentValue": thinking },
        ]})
    }

    fn started_event(id: &str, extra: serde_json::Value) -> (&'static str, serde_json::Value) {
        let mut payload = serde_json::json!({
            "sessionId": id, "agentCommand": ["mock-agent"], "projectRoot": "/repo"
        });
        for (key, value) in extra.as_object().expect("an object") {
            payload[key] = value.clone();
        }
        ("session_started", payload)
    }

    // Scenario: El modelo cambiado en vivo rige al retomar
    #[test]
    fn the_levers_of_a_conversation_are_the_last_its_agent_confirmed() {
        let dir = std::env::temp_dir().join(format!("meltemi-conv-levers-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let conversation = Conversation {
            id: "a".into(),
            stretches: vec![
                declared(stretch("a", "2026-12-24T10:00:00Z", None), "a"),
                declared(stretch("b", "2026-12-24T11:00:00Z", Some("a")), "a"),
            ],
        };
        // Nothing chosen: what the agent announces as it opens is where it
        // starts, not a choice, and nothing is kept.
        write_log(
            &dir,
            "a",
            &[
                started_event("a", serde_json::json!({})),
                ("config_options_announced", announced("fast", false)),
            ],
        );
        write_log(&dir, "b", &[started_event("b", serde_json::json!({}))]);
        assert_eq!(levers_of(&dir, &conversation), KeptLevers::default());

        // Asked when it opened and confirmed; then the person changed the
        // model with the session open, and later the effort in the next
        // stretch. The last word of the agent on each is what is kept.
        write_log(
            &dir,
            "a",
            &[
                started_event("a", serde_json::json!({ "model": "slow" })),
                ("config_options_announced", announced("fast", false)),
                ("config_options_announced", announced("slow", false)),
                ("levers_applied", serde_json::json!({ "model": "slow" })),
                ("config_options_announced", announced("fast", false)),
            ],
        );
        write_log(
            &dir,
            "b",
            &[
                started_event("b", serde_json::json!({ "model": "fast" })),
                ("config_options_announced", announced("fast", false)),
                ("config_options_announced", announced("fast", true)),
            ],
        );
        let kept = levers_of(&dir, &conversation);
        assert_eq!(kept.confirmed.model.as_deref(), Some("fast"));
        assert_eq!(kept.confirmed.effort.as_deref(), Some("true"));
        // What its last stretch started with is its own fact.
        assert_eq!(kept.asked_by_last.model.as_deref(), Some("fast"));
        assert_eq!(kept.asked_by_last.effort, None);

        // What travelled by launch flag is in the resolution, and is kept too.
        write_log(
            &dir,
            "a",
            &[
                started_event("a", serde_json::json!({})),
                (
                    "agent_resolved",
                    serde_json::json!({
                        "binary": "agent", "source": "profile", "level": 1,
                        "model": "gpt-x", "effort": "high"
                    }),
                ),
            ],
        );
        write_log(&dir, "b", &[started_event("b", serde_json::json!({}))]);
        let kept = levers_of(&dir, &conversation);
        assert_eq!(kept.confirmed.model.as_deref(), Some("gpt-x"));
        assert_eq!(kept.confirmed.effort.as_deref(), Some("high"));

        // Two options of the model's category say nothing about which is the
        // model, and nothing is guessed from them.
        let twins = serde_json::json!({ "options": [
            { "id": "model", "name": "Model", "category": "model", "type": "select",
              "currentValue": "fast", "values": [{ "id": "fast", "name": "Fast" }] },
            { "id": "backup", "name": "Backup", "category": "model", "type": "select",
              "currentValue": "slow", "values": [{ "id": "slow", "name": "Slow" }] },
        ]});
        write_log(
            &dir,
            "a",
            &[
                started_event("a", serde_json::json!({})),
                ("config_options_announced", announced("fast", false)),
                ("config_options_announced", twins),
            ],
        );
        assert_eq!(levers_of(&dir, &conversation).confirmed.model, None);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_broken_or_circular_chain_still_folds() {
        // The parent is not among the records: the session is the first
        // stretch it can be.
        let orphan = fold(vec![stretch(
            "orphan",
            "2026-08-16T08:00:00Z",
            Some("gone"),
        )]);
        assert_eq!(orphan[0].id, "orphan");
        // A file somebody wrote in a circle does not hang the fold.
        let circle = fold(vec![
            stretch("x", "2026-08-16T08:00:00Z", Some("y")),
            stretch("y", "2026-08-16T09:00:00Z", Some("x")),
        ]);
        assert_eq!(circle.iter().map(|c| c.stretches.len()).sum::<usize>(), 2);
    }

    // Scenario: Una sesión de un flujo del método no se reintenta
    #[test]
    fn a_session_that_ran_under_a_posture_of_its_own_is_continued_by_no_instruction() {
        // What makes a session resumable: its agent's session, and load.
        let loads = |id: &str, started_at: &str, resumed_from: Option<&str>| {
            let mut record = stretch(id, started_at, resumed_from);
            record.agent_session_id = Some(format!("agent-{id}"));
            record.supports_load = true;
            record.ended_at = Some(started_at.to_string());
            record
        };
        let of = |records: Vec<SessionRecord>| fold(records).remove(0);

        // A flow's session whose agent loads is resumed, as it always was.
        let mut flow = loads("flow", "2026-12-24T10:00:00Z", None);
        flow.stretch = StretchFacts::first("flow");
        assert_eq!(of(vec![flow.clone()]).continuation(), Continuation::Resume);
        assert!(flow.resumable());

        // One that ran under the rules its flow gave it is not: an
        // instruction would open its next stretch under the project's rules.
        let mut deliberated = flow.clone();
        deliberated.stretch = StretchFacts::first("flow").under_its_own_posture();
        let conversation = of(vec![deliberated.clone()]);
        assert!(conversation.own_posture());
        assert_eq!(conversation.continuation(), Continuation::None);
        assert_eq!(conversation.pause().continuation, Continuation::None);
        assert!(
            !deliberated.resumable(),
            "and it is not listed as resumable"
        );

        // Nor when its daemon died before it ended, which is when a record
        // has no end: the mark is in the record that opened it.
        let mut crashed = deliberated.clone();
        crashed.ended_at = None;
        assert_eq!(of(vec![crashed]).continuation(), Continuation::None);

        // Nor when a record says a person opened it, before it or after it,
        // or names a later stretch of it that says nothing of any posture.
        let mut before = loads("before", "2026-12-23T10:00:00Z", None);
        before.stretch = StretchFacts {
            conversation_id: Some("flow".into()),
            opened_by: Some(OpenedBy::Person),
            ..StretchFacts::default()
        };
        let mut after = loads("after", "2026-12-25T10:00:00Z", Some("flow"));
        after.stretch = before.stretch.clone();
        for records in [
            vec![before.clone(), deliberated.clone()],
            vec![deliberated.clone(), after.clone()],
            vec![before, deliberated, after],
        ] {
            let conversation = of(records);
            assert_eq!(conversation.id, "flow");
            assert!(conversation.own_posture(), "{conversation:#?}");
            assert_eq!(conversation.continuation(), Continuation::None);
        }
    }

    #[test]
    fn conversations_are_listed_by_their_latest_activity() {
        let mut old = stretch("old", "2026-12-20T10:00:00Z", None);
        old.ended_at = Some("2026-12-20T10:05:00Z".into());
        // Started long ago, continued today: it is the one heard of last.
        let ancient = stretch("ancient", "2026-08-16T08:00:00Z", None);
        let mut today = stretch("today", "2026-12-24T10:00:00Z", Some("ancient"));
        today.ended_at = Some("2026-12-24T10:10:00Z".into());
        let conversations = fold(vec![old, ancient, today]);
        assert_eq!(
            conversations
                .iter()
                .map(|c| c.id.as_str())
                .collect::<Vec<_>>(),
            ["ancient", "old"]
        );
    }
}
