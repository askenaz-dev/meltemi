// SPDX-License-Identifier: Apache-2.0

//! A stretch of `full` on the record (modo-sin-preguntas D3, D4, D8).
//!
//! `full` is the one mode that takes a declaration to enter and that ends on its
//! own. Both ends are written here, and always by whoever holds the session's
//! log: the grant of a request and the end of the stretch are then written in
//! one order, and the account of a stretch holds exactly the grants the log
//! names before it.
//!
//! Nothing here decides a request. [`crate::governance::Governance::decide`]
//! does, for this mode as for the others.

use tokio::sync::Mutex;

use meltemi_proto::{AutonomyExit, AutonomyMode, AutonomyUntil, SessionEventKind};

use crate::governance::Governance;
use crate::rpc::RpcError;
use crate::session::Governed;
use crate::session_log::SessionLog;

/// What a request has to carry to ask for a mode, and the reach it asks for.
///
/// `full` is refused without its reach and without the declaration that a
/// person saw what it does. The daemon cannot know a warning was read: the
/// refusal is what keeps a client from arriving at the mode by leaving a field
/// out. No other mode takes a reach, because none of them ends on its own, and
/// a field that would be ignored is refused instead.
///
/// # Errors
///
/// The refusal, as invalid params that name what is missing.
pub fn declared_reach(
    method: &str,
    mode: Option<AutonomyMode>,
    until: Option<AutonomyUntil>,
    acknowledged: bool,
) -> Result<Option<AutonomyUntil>, RpcError> {
    if !mode.is_some_and(AutonomyMode::needs_declaration) {
        return match until {
            None => Ok(None),
            Some(_) => Err(RpcError::invalid_params(format!(
                "{method}: `until` is only for `full`; no other mode ends on its own"
            ))),
        };
    }
    if !acknowledged {
        return Err(RpcError::invalid_params(format!(
            "{method}: `full` takes `acknowledged: true`, the declaration that a person saw \
             what it grants and asked for it; nothing was changed"
        )));
    }
    until.map(Some).ok_or_else(|| {
        RpcError::invalid_params(format!(
            "{method}: `full` takes `until`, `turn` or `session`; nothing was changed"
        ))
    })
}

/// The refusal of a mode by a flow that carries rules of its own.
pub fn fixed_posture(method: &str) -> RpcError {
    RpcError::invalid_params(format!(
        "{method}: this flow carries rules of its own, and no mode changes them"
    ))
}

/// Puts `full` in force for a session and writes down from what, until when and
/// which client declared it. Whether anything changed: asking again for the
/// reach it already has changes nothing.
///
/// # Errors
///
/// The refusal of a flow with a posture of its own.
pub async fn enter(
    session: &Governed,
    session_id: &str,
    until: AutonomyUntil,
    declared_by: &str,
) -> Result<bool, RpcError> {
    let mut log = session.log.lock().await;
    let Some(entered) = session.governance.enter_full(until) else {
        let method = meltemi_proto::methods::SESSION_SET_AUTONOMY;
        return Err(if session.governance.is_fixed() {
            fixed_posture(method)
        } else {
            RpcError::invalid_params(format!(
                "{method}: the session is over, and `full` is asked of one that is running"
            ))
        });
    };
    if entered.was_until == Some(until) {
        return Ok(false);
    }
    let _ = log.append(SessionEventKind::AutonomyChanged {
        from: entered.from,
        to: Some(AutonomyMode::Full),
        until: Some(until),
        declared_by: Some(declared_by.to_string()),
        cause: None,
        granted: None,
    });
    let goes_back_to = session.governance.full().and_then(|(_, mode)| mode);
    note(&log, session_id, goes_back_to, true);
    Ok(true)
}

/// Puts a mode a list offers in force, or none, and writes the change down. A
/// stretch of `full` that was running ends here, by a person, with its account.
/// Whether anything changed.
pub async fn set(session: &Governed, session_id: &str, mode: Option<AutonomyMode>) -> bool {
    let mut log = session.log.lock().await;
    let changed = session.governance.set_mode(mode);
    if changed.from == changed.to {
        return false;
    }
    let _ = log.append(SessionEventKind::AutonomyChanged {
        from: changed.from,
        to: changed.to,
        until: None,
        declared_by: None,
        cause: changed.granted.is_some().then_some(AutonomyExit::Person),
        granted: changed.granted,
    });
    note(&log, session_id, changed.to, false);
    true
}

/// The turn ended, however it did: a stretch declared for it ends with it, and
/// the log says what it granted. What is queued behind the turn finds the
/// session in the mode it had. Whether the mode in force changed: a caller
/// that holds the registry affirms it then.
pub async fn end_of_turn(
    governance: &Governance,
    log: &Mutex<SessionLog>,
    session_id: &str,
) -> bool {
    let mut log = log.lock().await;
    let Some(ended) = governance.end_turn() else {
        return false;
    };
    let _ = log.append(SessionEventKind::AutonomyChanged {
        from: ended.from,
        to: ended.to,
        until: None,
        declared_by: None,
        cause: Some(AutonomyExit::TurnEnded),
        granted: ended.granted,
    });
    note(&log, session_id, ended.to, false);
    true
}

/// A person asked the turn in flight to stop. A stretch declared for that turn
/// ends at the request, and the log says what it granted; one declared for the
/// session grants nothing more until the turn is over. Either way, what the
/// agent still asks for on its way out is not the mode's to grant. Whether the
/// mode in force changed.
pub async fn turn_stopped(
    governance: &Governance,
    log: &Mutex<SessionLog>,
    session_id: &str,
) -> bool {
    let mut log = log.lock().await;
    let Some(ended) = governance.stop_turn() else {
        return false;
    };
    let _ = log.append(SessionEventKind::AutonomyChanged {
        from: ended.from,
        to: ended.to,
        until: None,
        declared_by: None,
        cause: Some(AutonomyExit::TurnEnded),
        granted: ended.granted,
    });
    note(&log, session_id, ended.to, false);
    true
}

/// The session's process ended: whatever stretch was running ends with it, and
/// the log says what it granted.
///
/// The index is left saying that the session ended in `full`, which is what
/// tells whoever continues the conversation that it ran that way and does not
/// any more. Whether the mode in force changed.
pub async fn end_of_session(governance: &Governance, log: &Mutex<SessionLog>) -> bool {
    let mut log = log.lock().await;
    let Some(ended) = governance.end_session() else {
        return false;
    };
    let _ = log.append(SessionEventKind::AutonomyChanged {
        from: ended.from,
        to: ended.to,
        until: None,
        declared_by: None,
        cause: Some(AutonomyExit::SessionEnded),
        granted: ended.granted,
    });
    true
}

/// Notes the mode beside the log, for whoever continues the session.
fn note(log: &SessionLog, session_id: &str, mode: Option<AutonomyMode>, full: bool) {
    if let Err(error) = crate::session_index::note_autonomy(log.path(), session_id, mode, full) {
        tracing::warn!(%error, "the change of autonomy was not noted in the index");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FULL: Option<AutonomyMode> = Some(AutonomyMode::Full);
    const TURN: Option<AutonomyUntil> = Some(AutonomyUntil::Turn);

    #[test]
    fn full_is_refused_without_its_declaration_or_its_reach() {
        // Scenario: Sin la declaración no se activa
        assert_eq!(declared_reach("m", FULL, TURN, true).ok(), Some(TURN));
        for (until, acknowledged, names) in [
            (TURN, false, "acknowledged"),
            (None, false, "acknowledged"),
            (None, true, "until"),
        ] {
            let refusal = declared_reach("m", FULL, until, acknowledged)
                .expect_err("it takes both")
                .message;
            assert!(refusal.contains(names), "{refusal}");
            assert!(refusal.contains("nothing was changed"), "{refusal}");
        }
    }

    #[test]
    fn no_other_mode_takes_a_reach() {
        for mode in AutonomyMode::BY_LIST.into_iter().map(Some).chain([None]) {
            assert_eq!(declared_reach("m", mode, None, false).ok(), Some(None));
            // Saying a person agreed asks for nothing.
            assert_eq!(declared_reach("m", mode, None, true).ok(), Some(None));
            assert!(declared_reach("m", mode, TURN, true).is_err(), "{mode:?}");
        }
    }
}
