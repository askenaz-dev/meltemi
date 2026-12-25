// SPDX-License-Identifier: Apache-2.0

//! Shared session finalization (control-remoto-asistido).
//!
//! Every single-turn session run shares the same tail: emit the turn's terminal
//! events, write the end record that carries the resume metadata (so the session
//! can later be resumed), and deregister from the live registry. `propose` and
//! the `session/direct` resume branch both use it — the latter records
//! `resumed_from` here, which is the reason this was extracted. The multi-turn
//! runners (`sdd/implement`, `worktree/dispatch`) keep their own task-loop
//! finalization; they end with `set_state(Ended)` rather than deregistering.

use std::path::Path;
use std::sync::Arc;

use tokio::sync::Mutex;

use meltemi_proto::{SessionEventKind, TurnStatus};

use crate::acp::SessionOutcome;
use crate::session::SessionRegistry;
use crate::session_index::{self, SessionRecord};
use crate::session_log::SessionLog;

/// The session facts that are fixed for its whole lifetime, borrowed for the
/// duration of finalization.
pub struct SessionContext<'a> {
    pub data_dir: &'a Path,
    pub sessions: &'a SessionRegistry,
    pub log: &'a Arc<Mutex<SessionLog>>,
    pub project_key: &'a str,
    pub session_id: &'a str,
    pub agent_command: &'a [String],
    pub project_root: &'a str,
    pub level: u8,
    pub started_at: &'a str,
    /// The original session, when this run resumed another; recorded on the end
    /// record so the resume chain stays auditable.
    pub resumed_from: Option<String>,
    /// The catalog id and profile the agent resolved to, so the record states
    /// which agent and which subscription ran (multiproyecto-suscripciones D4).
    pub agent_id: Option<String>,
    pub profile: Option<String>,
    /// How the agent resolved, when the caller resolved through the fleet
    /// (tablero-de-carrera design D2).
    pub source: Option<meltemi_proto::FleetResolutionSource>,
    /// The autonomy mode the session declared, so the record it leaves behind
    /// can say what the session was allowed to decide (modos-de-autonomia).
    pub mode: Option<meltemi_proto::AutonomyMode>,
    /// The model and the effort that went by launch flag, which governed from
    /// the start. Those set on the agent's announcement arrive with the outcome,
    /// once confirmed (modelo-por-opcion-anunciada design D6).
    pub model: Option<String>,
    pub effort: Option<String>,
}

/// The pieces a caller reports after a finalized successful turn.
pub struct Finalized {
    pub status: TurnStatus,
    pub denied_permissions: u32,
    pub agent_session_id: Option<String>,
    pub supports_load: bool,
    /// Whether the turn this reports was declared empty (turno-vacio-es-error
    /// design D3).
    pub empty_turn: bool,
    /// The model and the effort that governed, whichever way they reached the
    /// agent (modelo-por-opcion-anunciada design D6).
    pub model: Option<String>,
    pub effort: Option<String>,
}

async fn append(log: &Arc<Mutex<SessionLog>>, kind: SessionEventKind) {
    let mut log = log.lock().await;
    let _ = log.append(kind);
}

/// Closes the session's queue and records what it accepted and never sent,
/// each with its text, in the order it was accepted and before the session's
/// end is written. Nothing is sent later on its own: a surface offers it
/// (conversacion-que-continua design D6). Answers how many there were.
async fn record_unsent(ctx: &SessionContext<'_>, reason: &str) -> u32 {
    let unsent = ctx.sessions.unsent(ctx.session_id).await;
    let count = unsent.len() as u32;
    for accepted in unsent {
        append(
            ctx.log,
            SessionEventKind::InstructionUnsent {
                instruction: accepted.text,
                id: Some(accepted.id),
                reason: reason.to_string(),
            },
        )
        .await;
    }
    count
}

/// Keeps the rules a person made for the session that is closing, for the next
/// stretch of its conversation: in the daemon's memory and nowhere else, so
/// that a pause does not bring the questions back (conversacion-que-continua
/// design D8). The mode is not kept here, and `full` ended with the run.
///
/// They are kept under what the stretch ran as, said by whoever closes it: the
/// project of the governance that held them, the root, the configuration of
/// the agent and the command that was launched. A stretch that runs as
/// anything else is handed none. A flow with rules of its own has none of a
/// person's to keep, and a session nothing governed made none.
///
/// Answers whether the session ran under a posture of its own, for the record
/// of its end to say so: such a session is continued from its flow, and the
/// record must say it even if the one that opened it did not.
async fn keep_rules(ctx: &SessionContext<'_>) -> bool {
    let Some(governed) = ctx.sessions.governed(ctx.session_id).await else {
        return false;
    };
    let governance = &governed.governance;
    if governance.is_fixed() {
        return true;
    }
    let of_the_session = governance
        .rules()
        .into_iter()
        .filter(|rule| rule.scope == meltemi_proto::PermissionRuleScope::Session)
        .collect();
    let ran = crate::session::RanAs::new(
        governance.project(),
        Path::new(ctx.project_root),
        ctx.profile.clone(),
        ctx.agent_id.clone(),
        ctx.agent_command.to_vec(),
    );
    ctx.sessions
        .keep_session_rules(ctx.session_id, ran, of_the_session)
        .await;
    false
}

/// How a session ended, for the record that closes it.
fn ended(reason: &str, unsent: u32, own_posture: bool) -> crate::session_index::StretchFacts {
    crate::session_index::StretchFacts {
        own_posture,
        ..crate::session_index::StretchFacts::ended(reason, unsent)
    }
}

/// Finalize a completed turn: emit `TurnCompleted` + `SessionEnded("completed")`,
/// write the end record carrying the resume metadata (agent session id + load
/// capability), deregister, and return the outcome pieces the caller reports.
pub async fn finalize_ok(ctx: &SessionContext<'_>, outcome: SessionOutcome) -> Finalized {
    let own_posture = keep_rules(ctx).await;
    let status = outcome.status;
    // A lever goes one way only, so the two never compete: what the agent
    // confirmed on its announcement, else what travelled by flag.
    let model = outcome
        .levers_applied
        .model
        .clone()
        .or_else(|| ctx.model.clone());
    let effort = outcome
        .levers_applied
        .effort
        .clone()
        .or_else(|| ctx.effort.clone());
    append(
        ctx.log,
        SessionEventKind::TurnCompleted {
            stop_reason: status,
        },
    )
    .await;
    // Whatever actually ended it. A session whose wait expired did not
    // complete, and saying "completed" would be the record agreeing with a
    // story nobody told it (sesion-que-espera design D5). The identifier is
    // stable English; the surfaces translate it.
    let reason = outcome
        .ended_reason
        .clone()
        .unwrap_or_else(|| "completed".to_string());
    let unsent = record_unsent(ctx, &reason).await;
    let ended = ended(&reason, unsent, own_posture);
    append(ctx.log, SessionEventKind::SessionEnded { reason }).await;
    let _ = session_index::append(
        ctx.data_dir,
        ctx.project_key,
        &SessionRecord {
            session_id: ctx.session_id.to_string(),
            agent_command: ctx.agent_command.to_vec(),
            project_root: ctx.project_root.to_string(),
            level: ctx.level,
            started_at: ctx.started_at.to_string(),
            ended_at: Some(crate::clock::now_rfc3339()),
            final_status: Some(status),
            agent_session_id: outcome.agent_session_id.clone(),
            supports_load: outcome.supports_load,
            resumed_from: ctx.resumed_from.clone(),
            agent_id: ctx.agent_id.clone(),
            profile: ctx.profile.clone(),
            mode: ctx.mode,
            // What governed: the index takes it from here, because a lever set
            // on the announcement was confirmed after the start record.
            model: model.clone(),
            effort: effort.clone(),
            source: ctx.source,
            // The fold keeps the title the opening record set (design D4).
            title: None,
            // And which conversation the session is a stretch of. What this
            // record adds is how the stretch ended.
            stretch: ended,
        },
    );
    ctx.sessions.deregister(ctx.session_id).await;
    Finalized {
        status,
        denied_permissions: outcome.denied_permissions,
        agent_session_id: outcome.agent_session_id,
        supports_load: outcome.supports_load,
        empty_turn: outcome.last_turn_empty,
        model,
        effort,
    }
}

/// Finalize a session whose lever was refused when it opened
/// (modelo-por-opcion-anunciada design D4): `SessionEnded("lever_refused")`
/// and NO `TurnCompleted`, because no turn ran; an end record with no final
/// status and nothing to resume; deregister. The refusal itself is already in
/// the log — `run_session` wrote it before handing it back.
pub async fn finalize_refused(ctx: &SessionContext<'_>) {
    let own_posture = keep_rules(ctx).await;
    let unsent = record_unsent(ctx, "lever_refused").await;
    let ended = ended("lever_refused", unsent, own_posture);
    append(
        ctx.log,
        SessionEventKind::SessionEnded {
            reason: "lever_refused".into(),
        },
    )
    .await;
    let _ = session_index::append(
        ctx.data_dir,
        ctx.project_key,
        &SessionRecord {
            session_id: ctx.session_id.to_string(),
            agent_command: ctx.agent_command.to_vec(),
            project_root: ctx.project_root.to_string(),
            level: ctx.level,
            started_at: ctx.started_at.to_string(),
            ended_at: Some(crate::clock::now_rfc3339()),
            final_status: None,
            agent_session_id: None,
            supports_load: false,
            resumed_from: ctx.resumed_from.clone(),
            agent_id: ctx.agent_id.clone(),
            profile: ctx.profile.clone(),
            mode: ctx.mode,
            // What was asked lives in `lever_refused`; nothing governed
            // (design D6).
            model: None,
            effort: None,
            source: ctx.source,
            // The fold keeps the title the opening record set (design D4).
            title: None,
            // And which conversation the session is a stretch of. What this
            // record adds is how the stretch ended.
            stretch: ended,
        },
    );
    ctx.sessions.deregister(ctx.session_id).await;
}

/// Finalize a failed turn: emit `Error` + `SessionEnded("error")`, write an end
/// record with no final status (a failed session is neither mislabeled
/// interrupted nor advertised resumable), and deregister.
pub async fn finalize_err(ctx: &SessionContext<'_>, kind: &str, detail: String) {
    let own_posture = keep_rules(ctx).await;
    // Where it failed and why, as the agent gave it: whoever ran the session
    // left the account when it happened (conversacion-que-continua design D7).
    let failure = ctx.sessions.take_failure(ctx.session_id).await;
    let (phase, cause) = failure.map_or((None, None), |failure| {
        (Some(failure.phase), Some(failure.cause))
    });
    append(
        ctx.log,
        SessionEventKind::Error {
            kind: kind.to_string(),
            detail,
            phase,
            cause: cause.clone(),
        },
    )
    .await;
    let unsent = record_unsent(ctx, "error").await;
    let ended = crate::session_index::StretchFacts {
        failure_phase: phase,
        failure_cause: cause.clone(),
        ..ended("error", unsent, own_posture)
    };
    append(
        ctx.log,
        SessionEventKind::SessionEnded {
            reason: "error".into(),
        },
    )
    .await;
    let _ = session_index::append(
        ctx.data_dir,
        ctx.project_key,
        &SessionRecord {
            session_id: ctx.session_id.to_string(),
            agent_command: ctx.agent_command.to_vec(),
            project_root: ctx.project_root.to_string(),
            level: ctx.level,
            started_at: ctx.started_at.to_string(),
            ended_at: Some(crate::clock::now_rfc3339()),
            final_status: None,
            agent_session_id: None,
            supports_load: false,
            resumed_from: ctx.resumed_from.clone(),
            agent_id: ctx.agent_id.clone(),
            profile: ctx.profile.clone(),
            mode: ctx.mode,
            model: None,
            effort: None,
            source: ctx.source,
            // The fold keeps the title the opening record set (design D4).
            title: None,
            // And which conversation the session is a stretch of. What this
            // record adds is how the stretch ended.
            stretch: ended,
        },
    );
    ctx.sessions.deregister(ctx.session_id).await;
}
