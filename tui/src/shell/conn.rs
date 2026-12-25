// SPDX-License-Identifier: Apache-2.0

//! The connection actor (design D5): a background task that keeps a live
//! connection to the daemon, reconnects with backoff, refreshes `status`,
//! forwards session events to the transcript, and surfaces pending permission
//! requests. It never auto-approves: interactive approval is the permission
//! tray (#9), and an unanswered request is denied by the daemon's timeout
//! (acp-session "cliente que no responde").

use std::time::Duration;

use serde_json::{Value, json};
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender};
use tokio::time::interval;

use meltemi_client::bootstrap;
use meltemi_client::rpc::{Incoming, Peer, RpcError};
use meltemi_proto::{
    AutonomyMode, AutonomyUntil, ChangeListParams, ChangeListResult, ContextProjectParams,
    ContextProjectResult, FleetListParams, FleetListResult, HarnessEffectiveParams,
    HarnessEffectiveResult, InitializeParams, LeverRefusal, PROTOCOL_VERSION, PeerInfo,
    PermissionChangedParams, PermissionDecideParams, PermissionPendingResult, PermissionRule,
    PermissionRulesParams, PermissionRulesResult, SessionCancelParams, SessionDirectParams,
    SessionListParams, SessionListResult, SessionLogParams, SessionLogResult,
    SessionSetAutonomyParams, StatusResult, WorktreeDiffResult, methods,
};

use crate::full::{self, Change, Facts};
use crate::shell::glyphs;
use crate::shell::live::{
    FleetRow, FleetSnapshot, GateRow, Governing, HarnessSnapshot, MachineRow, MachinesSnapshot,
    ProjectRow, RaceBoard, RaceLane, SessionRow, Update,
};
use crate::shell::messages::{Lang, Msg, text};
use crate::shell::present::Presentation;
use crate::shell::render::ConnState;

/// A command from the UI to the connection actor.
#[derive(Debug, Clone)]
pub enum Command {
    /// Cancel a session by id (`session/cancel`).
    CancelSession(String),
    /// Shut the daemon down (`shutdown`).
    Shutdown,
    /// Rehearse the waiting notice. Not a daemon method: the notice is the
    /// client's own doing, and the daemon takes no part in it
    /// (aviso-de-espera-opt-in design D2).
    TestNotice,
    /// Force a status refresh.
    Refresh,
    /// Query the fleet catalog (`fleet/list`).
    FleetList,
    /// Read the effective harness (`harness/effective`), optionally narrowed
    /// to one catalog agent.
    Harness {
        agent: Option<String>,
    },
    /// Read the user's mesh identity (identidad-propia design D6).
    Identity,
    /// List the machines this user configured (maquinas-remotas design D6).
    Machines,
    /// Compose the diagnosis (meltemi-doctor): this machine's facts and the
    /// daemon's answers, asked on a connection of its own that never starts a
    /// daemon. Works connected or not.
    Doctor,
    /// Talk to another machine from now on.
    SwitchMachine {
        name: String,
    },
    /// Ask for the linking gesture. The terminal prints it and never runs it.
    IdentityLink {
        hostname: Option<String>,
    },
    /// Query the known-project registry (`project/list`).
    ProjectList,
    /// Set the project every scoped call is made against; `None` returns to the
    /// working directory (multiproyecto-suscripciones D6).
    SetScope(Option<String>),
    /// Regenerate the projected context (`context/project`).
    ProjectContext,
    WorktreeSetup {
        action: String,
        fingerprint: Option<String>,
    },
    /// Read the rules a project brings (`permission/project-rules`): of this
    /// root, or of the project the shell works in.
    ProjectRules {
        root: Option<String>,
    },
    /// Accept, leave or withdraw rules of a project with the fingerprint of the
    /// list that was on screen (`permission/accept-rules`).
    ChangeProjectRules {
        root: String,
        fingerprint: String,
        action: meltemi_proto::ProjectRulesAction,
        rules: Vec<meltemi_proto::PermissionRule>,
    },
    WatchLead(Option<(String, String)>),
    StopLead {
        session_id: String,
        project_root: String,
    },
    /// Fetch a historical session's log (`session/log`) for the detail view.
    FetchSessionLog {
        session_id: String,
        project_root: String,
    },
    /// Read the hand-off report a conversation would be continued with
    /// (`conversation/handoff-report`), to be read and never edited here
    /// (conversacion-que-continua D9).
    HandoffReport {
        conversation_id: String,
    },
    /// Steer a session with an instruction (`session/direct`): queued as the
    /// next turn of a live session, or resumed when it has ended and can be.
    Direct {
        interrupt: bool,
        session_id: String,
        project_root: String,
        instruction: String,
    },
    /// Add a configuration to an agent (`subscription/link`). The free name
    /// travels verbatim; the daemon derives the identifier.
    LinkSubscription {
        agent: String,
        label: String,
    },
    /// Ask what identifier a name would get, creating nothing
    /// (`subscription/link` with `dryRun`). `input` is the capture field the
    /// question was read from.
    PreviewLink {
        input: String,
        agent: String,
        label: String,
    },
    /// Give a configuration another name (`subscription/rename`).
    RenameSubscription {
        id: String,
        label: String,
    },
    /// Unlink a subscription (`subscription/unlink`).
    UnlinkSubscription(String),
    /// Read the lanes of a task for the race board (`worktree/diff`).
    RaceDiff {
        change: String,
        task: String,
    },
    /// Read what a session changed in its folder (`session/changes`), and with
    /// it the diff of the file in focus.
    SessionChanges {
        session_id: String,
        focus: Option<String>,
    },
    /// Read the diff of one of those files (`session/diff`).
    SessionDiff {
        session_id: String,
        path: String,
    },
    /// Run a competitor's turn over its worktree (`worktree/dispatch`).
    RaceDispatch {
        change: String,
        task: String,
        agent: String,
    },
    /// Add a root to the project registry (`project/register`).
    RegisterProject(String),
    /// Drop a project from the registry's listing (`project/forget`).
    ForgetProject(String),
    /// Resolve a pending permission by id (`permission/decide`), optionally
    /// persisting a rule ("allow/deny always").
    DecidePermission {
        request_id: String,
        option_id: Option<String>,
        persist_rule: Option<PermissionRule>,
    },
    /// Change how much a live session decides on its own
    /// (`session/set-autonomy`), to a mode a list offers or to the rules alone.
    /// It carries no declaration: the mode that stops asking is not asked for
    /// through here.
    SetAutonomy {
        session_id: String,
        mode: Option<AutonomyMode>,
    },
    /// Put the mode that stops asking in force for a live session, until this.
    /// The request carries the declaration that a person saw its warning and
    /// asked for it, so only the yes to that warning may send this
    /// (modo-sin-preguntas D3).
    EnterFull {
        session_id: String,
        project_root: String,
        until: AutonomyUntil,
    },
    /// Read what governs a live session (`permission/rules`) and whether it
    /// has a restore point: the reach its header says while it runs with no
    /// questions, the way back its autonomy list offers, and what the warning
    /// of that mode says.
    Governing {
        session_id: String,
        project_root: String,
    },
}

const MIN_BACKOFF: Duration = Duration::from_millis(200);
const MAX_BACKOFF: Duration = Duration::from_secs(5);
const REFRESH_EVERY: Duration = Duration::from_secs(2);

/// Runs the connection actor until the UI drops its command sender. `lang` is
/// carried because some answers are reported as notices and the words are the
/// surface's, never the daemon's (constitution §11).
pub async fn connection_actor(
    endpoint: String,
    lang: Lang,
    mut commands: UnboundedReceiver<Command>,
    updates: UnboundedSender<Update>,
) {
    // What the terminal can draw, read as the shell reads it: a line of the
    // conversation that carries a symbol is written here.
    let present = Presentation::from_env();
    // A variable, not the constant it used to be: changing machines is
    // reconnecting, and this loop already reconnects (maquinas-remotas D2).
    let mut endpoint = endpoint;
    let mut backoff = MIN_BACKOFF;
    loop {
        let _ = updates.send(Update::Conn(ConnState::Connecting));
        let stream = match bootstrap::connect_or_start(&endpoint).await {
            Ok(stream) => stream,
            Err(error) => {
                let _ = updates.send(Update::Conn(ConnState::Unreachable {
                    detail: error.to_string(),
                }));
                match backoff_or_stop(&mut commands, backoff, &updates, lang, &endpoint).await {
                    Waited::UiGone => return,
                    // The machine chosen during a wait starts its own attempt at
                    // once: the new one inherits nothing from the old one's bad
                    // luck.
                    Waited::Switch(next) => {
                        endpoint = next;
                        backoff = MIN_BACKOFF;
                        continue;
                    }
                    Waited::Elapsed => {}
                }
                backoff = (backoff * 2).min(MAX_BACKOFF);
                continue;
            }
        };
        backoff = MIN_BACKOFF;

        // A dropped UI sender ends the actor entirely; a dropped connection just
        // reconnects.
        match serve_connection(stream, lang, present, &mut commands, &updates, &endpoint).await {
            ConnExit::UiGone => return,
            ConnExit::Disconnected => continue,
            ConnExit::Switch(next) => {
                endpoint = next;
                continue;
            }
        }
    }
}

enum ConnExit {
    /// The UI dropped its command sender: stop the actor.
    UiGone,
    /// The connection closed: reconnect.
    Disconnected,
    /// The user chose another machine; dial this one instead.
    Switch(String),
}

/// How a backoff ended.
enum Waited {
    /// The wait ran out; try the same endpoint again.
    Elapsed,
    /// The UI dropped its command sender.
    UiGone,
    /// The user chose another machine while we were waiting.
    Switch(String),
}

async fn serve_connection(
    stream: meltemi_client::transport::Stream,
    lang: Lang,
    present: Presentation,
    commands: &mut UnboundedReceiver<Command>,
    updates: &UnboundedSender<Update>,
    endpoint: &str,
) -> ConnExit {
    let (peer, mut incoming) = Peer::start(stream);

    if peer
        .request(methods::INITIALIZE, &init_params())
        .await
        .is_err()
    {
        let _ = updates.send(Update::Conn(ConnState::Unreachable {
            detail: "initialize failed".into(),
        }));
        peer.close();
        return ConnExit::Disconnected;
    }
    refresh_status(&peer, updates).await;
    let seeded = refresh_sessions(&peer, updates).await;
    // Seed the tray from the daemon's queue so it survives reconnection
    // (the count no longer lives per-connection).
    refresh_pending(&peer, updates).await;

    // The sessions this connection has a row for. Local to the actor, like
    // `watched`: it exists only to tell an affirmation about a session we know
    // from one about a session we have never seen, which is the only case that
    // still needs the list (estado-en-vivo design D7).
    //
    // Seeded from the list fetched a moment ago, which is what keeps the
    // daemon's opening snapshot from costing one query per session: every id in
    // it is already known.
    let mut known_sessions: std::collections::HashSet<String> = seeded.into_iter().collect();

    // One emitter for the actor's life, so the record of when the last notice went
    // out survives a reconnection: a daemon that drops and comes back must not
    // reset the floor (aviso-de-espera-opt-in design D5).
    let mut notices = meltemi_client::notices::Emitter::new(meltemi_client::paths::config_dir());

    let mut ticker = interval(REFRESH_EVERY);
    ticker.tick().await; // consume the immediate first tick

    // The project every scoped call is made against; `None` means the working
    // directory the surface was started in.
    let mut scope: Option<String> = None;
    let mut observed: Option<(String, String)> = None;
    refresh_gate(&peer, updates, scope.as_ref()).await;
    loop {
        tokio::select! {
            message = incoming.recv() => match message {
                None => {
                    peer.close();
                    return ConnExit::Disconnected;
                }
                Some(Incoming::Request { id, method, params }) if method == methods::PERMISSION_REQUEST => {
                    // The request also entered the daemon's queue (permission/
                    // changed drives the tray and the counter). We hold the
                    // live push unanswered and resolve via `permission/decide`
                    // from the tray; an unanswered push is denied by timeout.
                    let _ = updates.send(Update::Notice(permission_notice(&params)));
                    let _ = id;
                }
                Some(Incoming::Request { id, method, .. }) => {
                    peer.respond(id, Err(RpcError::method_not_found(&method)));
                }
                Some(Incoming::Notification { method, params }) if method == methods::PERMISSION_CHANGED => {
                    if let Ok(changed) = serde_json::from_value::<PermissionChangedParams>(params) {
                        if changed.pending.is_empty() {
                            // Somebody decided. Saying so would be noise arriving
                            // while the person is already on their way.
                            notices.resolved();
                        } else {
                            let session = changed
                                .pending
                                .first()
                                .map(|p| p.session_id.clone())
                                .unwrap_or_default();
                            notices.waiting(
                                meltemi_client::notices::Waiting::Permission,
                                &session,
                                u32::try_from(changed.pending.len()).unwrap_or(u32::MAX),
                            );
                        }
                        let _ = updates.send(Update::PermissionQueue(changed.pending));
                    }
                }
                Some(Incoming::Notification { method, .. }) if method == methods::PERMISSION_TIMEOUT => {
                    let _ = updates.send(Update::Notice("permiso vencido: denegado por plazo".into()));
                }
                Some(Incoming::Notification { method, params }) if method == methods::SESSION_EVENT => {
                    if let Some((id, project)) = observed.as_ref()
                        && params["sessionId"].as_str() == Some(id)
                        && params["event"]["type"].as_str().is_some_and(|kind| kind.starts_with("lead_") || kind == "session_ended")
                    {
                        fetch_lead(&peer, updates, id, project).await;
                    }
                    let session_id = params
                        .get("sessionId")
                        .and_then(Value::as_str)
                        .unwrap_or_default()
                        .to_string();
                    // A change of autonomy, as the log of a session this
                    // connection started or watches records it: the one place
                    // that says until when the mode lasts and what it granted.
                    // Leaving the mode that stops asking is also said where it
                    // is seen from any view: its account is the line nobody
                    // should have to go looking for (design D8). A session
                    // nobody watches sends none of this, and no account is
                    // made up for it.
                    if let Some(change) = autonomy_change(&params) {
                        if change.leaves() {
                            let _ = updates.send(Update::Notice(format!(
                                "[{session_id}] {}",
                                full::change_line(&change, lang)
                            )));
                        }
                        let _ = updates.send(Update::AutonomyChanged {
                            session_id: session_id.clone(),
                            change,
                        });
                    }
                    if let Some(line) = summarize_event(&params, lang, &present) {
                        let _ = updates.send(Update::TranscriptLine { session_id, line });
                    }
                }
                Some(Incoming::Notification { method, params }) if method == methods::SESSION_STATE => {
                    if let Ok(affirmation) =
                        serde_json::from_value::<meltemi_proto::SessionStateParams>(params)
                    {
                        // A session this surface holds no row for — one another
                        // client just opened — is fetched once. The affirmation
                        // is deliberately thin, and a row invented from it would
                        // show an agent with no name.
                        if known_sessions.insert(affirmation.session_id.clone()) {
                            known_sessions.extend(refresh_sessions(&peer, updates).await);
                        }
                        // A session parked between turns is waiting for a person
                        // to type, which is exactly what the notice is for.
                        if affirmation.state == meltemi_proto::SessionState::WaitingInstruction {
                            notices.waiting(
                                meltemi_client::notices::Waiting::Instruction,
                                &affirmation.session_id,
                                1,
                            );
                        }
                        let _ = updates.send(Update::SessionState(affirmation));
                    }
                }
                Some(Incoming::Notification { .. }) => {}
            },
            command = commands.recv() => match command {
                None => {
                    peer.close();
                    return ConnExit::UiGone;
                }
                Some(Command::CancelSession(session_id)) => {
                    peer.notify(methods::SESSION_CANCEL, &SessionCancelParams { session_id });
                }
                Some(Command::TestNotice) => {
                    // The same emitter and the same command as a real notice: a
                    // rehearsal that took a shortcut would prove nothing about
                    // the thing it rehearses.
                    let sent = notices.test("test");
                    let _ = updates.send(Update::Notice(
                        if sent {
                            "aviso de prueba lanzado; si no llegó, revisa el comando o tu servicio"
                        } else {
                            "no hay aviso configurado: [notices] on-waiting en tu config.toml de usuario"
                        }
                        .into(),
                    ));
                }
                Some(Command::Shutdown) => {
                    let _ = peer.request(methods::SHUTDOWN, &json!({})).await;
                }
                Some(Command::Refresh) => {
                    refresh_status(&peer, updates).await;
                    known_sessions.extend(refresh_sessions(&peer, updates).await);
                }
                Some(Command::FleetList) => refresh_fleet(&peer, updates, scope.as_deref()).await,
                Some(Command::Harness { agent }) => {
                    read_harness(&peer, updates, scope.as_deref(), agent).await;
                }
                Some(Command::Identity) => read_identity(&peer, updates).await,
                Some(Command::Machines) => send_machines(updates, Some(endpoint)),
                Some(Command::Doctor) => send_doctor(updates, endpoint),
                Some(Command::SwitchMachine { name }) => {
                    if let Some(endpoint) = resolve_machine(&name, updates, lang) {
                        // Dropped, not drained: what is in flight belongs to the
                        // machine being left.
                        peer.close();
                        return ConnExit::Switch(endpoint);
                    }
                }
                Some(Command::IdentityLink { hostname }) => {
                    let mut params = json!({});
                    if let Some(hostname) = &hostname {
                        params["hostname"] = json!(hostname);
                    }
                    let notice = match peer.request(methods::IDENTITY_LINK, &params).await {
                        // The gesture leads with the platform's own shell form:
                        // the plain reading is the one that breaks when pasted.
                        Ok(value) => {
                            let gesture = if cfg!(windows) {
                                value["powershell"].as_str().unwrap_or("")
                            } else {
                                value["posix"].as_str().unwrap_or("")
                            };
                            format!(
                                "{gesture}  ({})",
                                text(Msg::IdentityGestureHint, lang)
                            )
                        }
                        // The daemon's own detail and remedy travel as they are.
                        Err(error) => format!("identity/link: {error}"),
                    };
                    let _ = updates.send(Update::Notice(notice));
                }
                Some(Command::ProjectList) => refresh_projects(&peer, updates).await,
                Some(Command::LinkSubscription { agent, label }) => {
                    let params = serde_json::json!({ "agent": agent, "label": label });
                    let notice = match peer.request(methods::SUBSCRIPTION_LINK, &params).await {
                        // The gesture is the one thing the user must run; the
                        // notice leads with the platform's own shell form.
                        Ok(value) => {
                            let gesture = if cfg!(windows) {
                                value["gesture"]["powershell"].as_str().unwrap_or("")
                            } else {
                                value["gesture"]["posix"].as_str().unwrap_or("")
                            };
                            let id = value["profile"].as_str().unwrap_or("?");
                            text(Msg::LinkCreated, lang)
                                .replace("{name}", value["label"].as_str().unwrap_or(id))
                                .replace("{id}", id)
                                .replace("{gesture}", gesture)
                        }
                        Err(error) => text(Msg::LinkNotCreated, lang)
                            .replace("{name}", &label)
                            .replace("{why}", &subscription_refusal(&error, &agent, &label, lang)),
                    };
                    let _ = updates.send(Update::Notice(notice));
                    refresh_fleet(&peer, updates, scope.as_deref()).await;
                }
                Some(Command::PreviewLink {
                    input,
                    agent,
                    label,
                }) => {
                    // The query that creates nothing. Without an identifier of
                    // its own it is no link to a daemon that predates the
                    // query: that daemon refuses it, and nothing is shown.
                    let params =
                        serde_json::json!({ "agent": agent, "label": label, "dryRun": true });
                    let answer = peer.request(methods::SUBSCRIPTION_LINK, &params).await.ok();
                    let asked = answer
                        .as_ref()
                        .filter(|value| value["dryRun"].as_bool() == Some(true));
                    let _ = updates.send(Update::LinkPreview(crate::shell::live::LinkPreview {
                        input,
                        id: asked
                            .and_then(|value| value["profile"].as_str())
                            .map(str::to_string),
                        reuses_folder: asked
                            .is_some_and(|value| value["reusesContextDir"].as_bool() == Some(true)),
                    }));
                }
                Some(Command::RenameSubscription { id, label }) => {
                    let params = serde_json::json!({ "name": id, "label": label });
                    let notice = match peer.request(methods::SUBSCRIPTION_RENAME, &params).await {
                        Ok(value) => text(Msg::ConfigRenamed, lang)
                            .replace("{id}", value["profile"].as_str().unwrap_or(&id))
                            .replace("{name}", value["label"].as_str().unwrap_or(&label)),
                        Err(error) => text(Msg::ConfigNotRenamed, lang)
                            .replace("{id}", &id)
                            .replace("{name}", &label)
                            .replace("{why}", &subscription_refusal(&error, &id, &label, lang)),
                    };
                    let _ = updates.send(Update::Notice(notice));
                    refresh_fleet(&peer, updates, scope.as_deref()).await;
                }
                Some(Command::UnlinkSubscription(name)) => {
                    let params = serde_json::json!({ "name": name });
                    let notice = match peer.request(methods::SUBSCRIPTION_UNLINK, &params).await {
                        Ok(value) => text(Msg::ConfigRemoved, lang)
                            .replace("{id}", value["profile"].as_str().unwrap_or("?"))
                            .replace("{dir}", value["contextDir"].as_str().unwrap_or("?")),
                        Err(error) => text(Msg::ConfigNotRemoved, lang)
                            .replace("{id}", &name)
                            .replace("{why}", &subscription_refusal(&error, &name, &name, lang)),
                    };
                    let _ = updates.send(Update::Notice(notice));
                    refresh_fleet(&peer, updates, scope.as_deref()).await;
                }
                Some(Command::RaceDiff { change, task }) => {
                    refresh_race(&peer, updates, scope.as_deref(), &change, &task).await;
                }
                Some(Command::SessionChanges { session_id, focus }) => {
                    crate::shell::changes::fetch(&peer, updates, &session_id, focus.as_deref())
                        .await;
                }
                Some(Command::SessionDiff { session_id, path }) => {
                    crate::shell::changes::fetch_diff(&peer, updates, &session_id, &path).await;
                }
                Some(Command::SetScope(root)) => {
                    scope = root;
                    // The scope changed: re-answer what depends on it.
                    refresh_fleet(&peer, updates, scope.as_deref()).await;
                    refresh_gate(&peer, updates, scope.as_ref()).await;
                }
                Some(Command::ProjectContext) => {
                    project_context(&peer, updates, scope.as_deref()).await
                }
                Some(Command::WorktreeSetup { action, fingerprint }) => {
                    if let Some(root) = scope.clone().or_else(|| std::env::current_dir().ok().map(|path| path.display().to_string())) {
                        match peer.request(methods::WORKTREE_SETUP, &serde_json::json!({
                            "action":action,"fingerprint":fingerprint,"projectRoot":root,
                        })).await {
                            Ok(value) => {
                                let _ = updates.send(Update::WorktreeSetup(value));
                            }
                            Err(error) => {
                                let _ = updates.send(Update::Notice(error.message));
                            }
                        }
                    }
                }
                Some(Command::ProjectRules { root }) => {
                    let root = root.or_else(|| scope.clone()).or_else(|| {
                        std::env::current_dir()
                            .ok()
                            .map(|path| path.display().to_string())
                    });
                    if let Some(root) = root {
                        read_project_rules(&peer, updates, &root).await;
                    }
                }
                Some(Command::ChangeProjectRules {
                    root,
                    fingerprint,
                    action,
                    rules,
                }) => {
                    change_project_rules(&peer, updates, root, fingerprint, action, rules).await;
                }
                Some(Command::WatchLead(next)) => {
                    if let Some((id, _)) = observed.take() {
                        let _ = peer.request(methods::SESSION_WATCH, &serde_json::json!({"sessionId":id,"watch":false})).await;
                    }
                    if let Some((id, project)) = next.as_ref() {
                        let _ = peer.request(methods::SESSION_WATCH, &serde_json::json!({"sessionId":id,"watch":true})).await;
                        fetch_lead(&peer, updates, id, project).await;
                    }
                    observed = next;
                }
                Some(Command::StopLead { session_id, project_root }) => {
                    if let Err(error) = peer.request(methods::LEAD_STOP, &serde_json::json!({
                        "sessionId":session_id,"projectRoot":project_root
                    })).await {
                        let _ = updates.send(Update::Notice(error.message));
                    }
                }
                Some(Command::FetchSessionLog { session_id, project_root }) => {
                    fetch_session_log(&peer, updates, &session_id, &project_root, lang, &present)
                        .await;
                }
                Some(Command::HandoffReport { conversation_id }) => {
                    let title = crate::shell::thread::report_title(lang).to_string();
                    let update = match peer
                        .request(
                            methods::CONVERSATION_HANDOFF_REPORT,
                            &json!({ "conversationId": conversation_id }),
                        )
                        .await
                    {
                        Ok(value) => Update::Reading {
                            title,
                            body: format!(
                                "{}\n\n{}",
                                crate::shell::thread::report_lead(lang),
                                crate::approver::clean(value["report"].as_str().unwrap_or(""))
                            ),
                        },
                        Err(error) => Update::Notice(error.message),
                    };
                    let _ = updates.send(update);
                }
                Some(Command::Direct { session_id, project_root, instruction, interrupt }) => {
                    // Not awaited here, and the reason is the resume branch:
                    // directing an ended session runs a whole turn before it
                    // answers, and this loop is what keeps the shell breathing —
                    // status, events, the permission tray. A cloned peer answers
                    // on its own task and reports back as a notice.
                    let peer = peer.clone();
                    let updates = updates.clone();
                    tokio::spawn(async move {
                        let params = SessionDirectParams {
                            mode: None,
                            handoff: None,
                            session_id,
                            instruction,
                            project_root: Some(project_root),
                            interrupt,
                            // The scriptable shell waits for the answer, so it
                            // is not staying: a resumed session ends with its
                            // turn, as it always did (design D3).
                            detach: false,
                        };
                        let notice = match peer.request(methods::SESSION_DIRECT, &params).await {
                            Ok(value) => direct_notice(&value, lang),
                            Err(error) => refusal_notice(&error, lang),
                        };
                        let _ = updates.send(Update::Notice(notice));
                    });
                }
                Some(Command::RaceDispatch { change, task, agent }) => {
                    // A dispatch answers only when the competitor's whole turn
                    // is over — minutes, not milliseconds. Awaiting it here
                    // would stop the status tick, the event stream and the
                    // permission tray for exactly as long, which is the one
                    // thing the shell must never do. Same shape as `direct`.
                    let peer = peer.clone();
                    let updates = updates.clone();
                    let scope = scope.clone();
                    tokio::spawn(async move {
                        let root = match scope {
                            Some(root) => root,
                            None => std::env::current_dir()
                                .map(|d| d.display().to_string())
                                .unwrap_or_default(),
                        };
                        let params = serde_json::json!({
                            "projectRoot": root,
                            "change": change,
                            "task": task,
                            "agent": agent,
                        });
                        let notice = match peer.request(methods::WORKTREE_DISPATCH, &params).await {
                            Ok(value) => dispatch_notice(&value, &agent, lang),
                            // A lever refused as the lane opened is said in
                            // words, with the agent's text escaped
                            // (modelo-por-opcion-anunciada D4).
                            Err(error) => match lever_refusal(&error, lang) {
                                Some(line) => format!("worktree/dispatch: {line}"),
                                None => format!("worktree/dispatch: {error}"),
                            },
                        };
                        let _ = updates.send(Update::Notice(notice));
                        // The turn is over: the lane has a new diff and a new
                        // commit state, so the board re-reads itself.
                        refresh_race(&peer, &updates, Some(root.as_str()), &change, &task).await;
                    });
                }
                Some(Command::RegisterProject(root)) => {
                    register_project(&peer, updates, lang, root).await;
                }
                Some(Command::ForgetProject(root)) => {
                    forget_project(&peer, updates, lang, root).await;
                }
                Some(Command::DecidePermission { request_id, option_id, persist_rule }) => {
                    let params = PermissionDecideParams { request_id, option_id, persist_rule };
                    // The daemon broadcasts permission/changed on resolution;
                    // refresh too so a lost broadcast still updates the tray.
                    match peer.request(methods::PERMISSION_DECIDE, &params).await {
                        Ok(answer) if answer["ruleSaved"] == false => {
                            let file = answer["ruleFile"].as_str().unwrap_or_default();
                            let _ = updates.send(Update::Notice(format!(
                                "{} {file}",
                                text(Msg::RuleNotSaved, lang)
                            )));
                        }
                        Ok(_) => {}
                        Err(error) => {
                            let _ = updates.send(Update::Notice(error.to_string()));
                        }
                    }
                    refresh_pending(&peer, updates).await;
                }
                Some(Command::SetAutonomy { session_id, mode }) => {
                    let params = SessionSetAutonomyParams {
                        session_id,
                        mode,
                        until: None,
                        acknowledged: false,
                    };
                    let notice = match peer.request(methods::SESSION_SET_AUTONOMY, &params).await {
                        Ok(_) => text(Msg::AutonomyChanged, lang).to_string(),
                        Err(error) => error.to_string(),
                    };
                    let _ = updates.send(Update::Notice(notice));
                    refresh_sessions(&peer, updates).await;
                }
                Some(Command::EnterFull { session_id, project_root, until }) => {
                    let params = declared_full(&session_id, until);
                    let notice = match peer.request(methods::SESSION_SET_AUTONOMY, &params).await {
                        Ok(_) => full::change_line(
                            &Change {
                                to: params.mode,
                                until: params.until,
                                ..Change::default()
                            },
                            lang,
                        ),
                        Err(error) => error.to_string(),
                    };
                    let _ = updates.send(Update::Notice(notice));
                    // The daemon affirms the mode to every connection, so the
                    // row follows on its own. The reach is read here because
                    // asking again for a mode already in force changes only
                    // that, and nothing would affirm it.
                    read_governing(&peer, updates, &session_id, &project_root).await;
                }
                Some(Command::Governing { session_id, project_root }) => {
                    read_governing(&peer, updates, &session_id, &project_root).await;
                }
            },
            _ = ticker.tick() => {
                // The clocks, and the daemon's own vitals. NOT the session
                // list: the state arrives as it changes now, and polling for it
                // was what made "0 working" possible with an agent working
                // (estado-en-vivo design D7). The list is still asked for on
                // connect, on an explicit refresh, and when an affirmation
                // names a session this connection has no row for.
                refresh_status(&peer, updates).await;
            }
        }
    }
}

/// Sleeps for `backoff`, returning `true` if the UI went away meanwhile.
async fn backoff_or_stop(
    commands: &mut UnboundedReceiver<Command>,
    backoff: Duration,
    updates: &UnboundedSender<Update>,
    lang: Lang,
    endpoint: &str,
) -> Waited {
    let sleep = tokio::time::sleep(backoff);
    tokio::pin!(sleep);
    loop {
        tokio::select! {
            _ = &mut sleep => return Waited::Elapsed,
            command = commands.recv() => match command {
                None => return Waited::UiGone,
                // Listing the machines works while unreachable, and that is when
                // somebody most wants it: the list is configuration, not an
                // answer from a daemon.
                Some(Command::Machines) => send_machines(updates, None),
                // The diagnosis too: a daemon that does not answer is exactly
                // when somebody asks for it.
                Some(Command::Doctor) => send_doctor(updates, endpoint),
                Some(Command::SwitchMachine { name }) => {
                    if let Some(endpoint) = resolve_machine(&name, updates, lang) {
                        return Waited::Switch(endpoint);
                    }
                }
                Some(_) => {}
            },
        }
    }
}

/// Composes the diagnosis off the loop and sends it when it is ready. Its own
/// task, because gathering it can take seconds (meltemi-doctor design D4) and
/// the loop must keep answering meanwhile.
fn send_doctor(updates: &UnboundedSender<Update>, endpoint: &str) {
    use meltemi_client::doctor;
    let updates = updates.clone();
    let endpoint = endpoint.to_string();
    tokio::spawn(async move {
        let at = endpoint.clone();
        let Ok(local) = tokio::task::spawn_blocking(move || doctor::Local::gather_for(&at)).await
        else {
            return;
        };
        let daemon = doctor::ask_daemon(&endpoint).await;
        let _ = updates.send(Update::Doctor(doctor::compose(&local, &daemon)));
    });
}

/// Sends the configured machines, marking `active` when there is one.
fn send_machines(updates: &UnboundedSender<Update>, active: Option<&str>) {
    let read = meltemi_client::machines::read(&meltemi_client::paths::config_dir());
    let rows: Vec<MachineRow> = read
        .machines
        .iter()
        .map(|machine| MachineRow {
            name: machine.name.clone(),
            configured: machine.configured.clone(),
            via: machine.via(),
            active: active.is_some_and(|at| at == machine.endpoint),
        })
        .collect();
    let named = active.and_then(|at| read.named(at)).map(|m| m.name.clone());
    let _ = updates.send(Update::Machines(MachinesSnapshot {
        rows,
        active: named,
        diagnostics: read.diagnostics,
    }));
}

/// The endpoint of the machine called `name`, or a notice naming the ones there
/// are.
///
/// A refusal that lists the alternatives, because the mistake this answers is
/// almost always a typo or a half-remembered name.
fn resolve_machine(name: &str, updates: &UnboundedSender<Update>, lang: Lang) -> Option<String> {
    let read = meltemi_client::machines::read(&meltemi_client::paths::config_dir());
    match read.by_name(name) {
        Some(machine) => Some(machine.endpoint.clone()),
        None => {
            let names = read.names().join(", ");
            let notice = match lang {
                Lang::Es if names.is_empty() => {
                    "no hay máquinas configuradas en tu config.toml de usuario".to_string()
                }
                Lang::Es => format!("no hay ninguna máquina `{name}`; tienes: {names}"),
                Lang::En if names.is_empty() => {
                    "no machines are configured in your user config.toml".to_string()
                }
                Lang::En => format!("there is no machine `{name}`; you have: {names}"),
            };
            let _ = updates.send(Update::Notice(notice));
            None
        }
    }
}

async fn refresh_status(peer: &Peer, updates: &UnboundedSender<Update>) {
    match peer.request(methods::STATUS, &json!({})).await {
        Ok(value) => {
            if let Ok(status) = serde_json::from_value::<StatusResult>(value) {
                let _ = updates.send(Update::Conn(ConnState::Connected {
                    version: status.daemon_version,
                    uptime_s: status.uptime_seconds,
                    sessions: status.sessions.len(),
                }));
            }
        }
        Err(error) => {
            let _ = updates.send(Update::Conn(ConnState::Unreachable {
                detail: error.to_string(),
            }));
        }
    }
}

/// Populates the Sessions table from `session/list` (active and historical) for
/// the current project, so the table shows history and survives reconnection.
/// Queries `change/list` for the scope and pushes the change awaiting a
/// decision, so the chrome can say it without opening a view. A directory
/// without `.meltemi/` answers with an empty list, which resolves to no gate —
/// the honest outcome, not an error.
async fn refresh_gate(peer: &Peer, updates: &UnboundedSender<Update>, scope: Option<&String>) {
    let Some(root) = scope else {
        let _ = updates.send(Update::Gate(None));
        return;
    };
    let params = ChangeListParams {
        project_root: root.clone(),
        limit: None,
    };
    if let Ok(value) = peer.request(methods::CHANGE_LIST, &params).await
        && let Ok(result) = serde_json::from_value::<ChangeListResult>(value)
    {
        let gate = result
            .changes
            .into_iter()
            .find(|change| change.gate_pending)
            .map(|change| GateRow {
                change: change.name,
                artifact: change.gate_artifact.unwrap_or_default(),
            });
        let _ = updates.send(Update::Gate(gate));
    }
}

/// Refreshes the session table, answering the ids it brought back.
///
/// The ids matter because the caller keeps track of which sessions it has a row
/// for: an affirmation about one of those is applied in place, and only an
/// affirmation about a session nobody has heard of costs a query
/// (estado-en-vivo design D7).
async fn refresh_sessions(peer: &Peer, updates: &UnboundedSender<Update>) -> Vec<String> {
    // Unfiltered on purpose (multiproyecto-suscripciones D7): one query brings
    // every session with its own root, and the shell groups by project.
    let params = SessionListParams::default();
    if let Ok(value) = peer.request(methods::SESSION_LIST, &params).await
        && let Ok(result) = serde_json::from_value::<SessionListResult>(value)
    {
        // One row per conversation, with its pause (conversacion-que-continua
        // D2, D10). A daemon that does not know conversations answers nothing,
        // and the rows stay one per session.
        let conversations = match peer
            .request(methods::CONVERSATION_LIST, &json!({}))
            .await
            .ok()
            .and_then(|value| {
                serde_json::from_value::<meltemi_proto::ConversationListResult>(value).ok()
            }) {
            Some(listed) => listed.conversations,
            None => Vec::new(),
        };
        let (sessions, pauses) =
            crate::shell::thread::one_per_conversation(result.sessions, &conversations);
        let _ = updates.send(Update::Pauses(pauses));
        let rows: Vec<SessionRow> = sessions.into_iter().map(SessionRow::from).collect();
        let ids = rows.iter().map(|row| row.id.clone()).collect();
        let _ = updates.send(Update::Sessions(rows));
        return ids;
    }
    Vec::new()
}

/// The one request of this shell that declares the mode that stops asking: the
/// mode, until when, and that a person saw its warning and asked for it.
fn declared_full(session_id: &str, until: AutonomyUntil) -> SessionSetAutonomyParams {
    SessionSetAutonomyParams {
        session_id: session_id.to_string(),
        mode: Some(AutonomyMode::Full),
        until: Some(until),
        acknowledged: true,
    }
}

/// Reads what the mode that stops asking takes of a live session: its reach
/// while it is in force and what it goes back to (`permission/rules`), how
/// many written denies reach it, and whether it has a restore point. A session
/// that is not live governs nothing, and nothing is said of it.
async fn read_governing(
    peer: &Peer,
    updates: &UnboundedSender<Update>,
    session_id: &str,
    project_root: &str,
) {
    let params = PermissionRulesParams {
        session_id: session_id.to_string(),
    };
    let Ok(value) = peer.request(methods::PERMISSION_RULES, &params).await else {
        return;
    };
    let Ok(read) = serde_json::from_value::<PermissionRulesResult>(value) else {
        return;
    };
    let restore = full::restore_point(peer, project_root, session_id).await;
    let _ = updates.send(Update::Governing(Governing {
        session_id: session_id.to_string(),
        until: read.until,
        returns_to: read.returns_to,
        facts: Facts {
            denies: Some(full::denies_in(&read.rules)),
            restore,
        },
    }));
}

/// The change of autonomy a `session/event` carries, when it is one this
/// client can read.
fn autonomy_change(params: &Value) -> Option<Change> {
    let event = params.get("event")?;
    if event.get("type")?.as_str()? != "autonomy_changed" {
        return None;
    }
    Change::of(event.get("payload")?)
}

/// What a change of autonomy says, in words; `None` for any other event, and
/// for a change this client cannot read.
fn autonomy_said(kind: &str, payload: Option<&Value>, lang: Lang) -> Option<String> {
    if kind != "autonomy_changed" {
        return None;
    }
    Some(full::change_line(&Change::of(payload?)?, lang))
}

/// What a decision says when the daemon granted the request for being a tool of
/// the agent's own: that nobody was asked, and why, with a symbol and its word
/// (herramientas-internas-del-agente, Pantallas). `None` for every other
/// decision, which keeps its line as it was.
///
/// The provenance is the daemon's, read by its exact name and only on a grant
/// no person made: a rule somebody wrote, a refusal and an answer are not it.
fn internal_said(
    kind: &str,
    payload: Option<&Value>,
    lang: Lang,
    present: &Presentation,
) -> Option<String> {
    let payload = payload.filter(|_| kind == "permission_decided")?;
    let rule = payload.get("rule")?;
    // The ledger's own entry and nothing that only names the same tool: a
    // rule somebody made says what it reaches, and this one reaches nothing.
    let granted = payload["decidedBy"] == "rule"
        && payload["denied"] != true
        && rule["effect"] == "allow"
        && rule["tool"] == "internal"
        && rule.get("commandPrefix").is_none_or(Value::is_null)
        && rule.get("pathPrefix").is_none_or(Value::is_null);
    let not_asked = match lang {
        Lang::Es => "sin preguntar",
        Lang::En => "not asked",
    };
    granted.then(|| {
        format!(
            "{} {not_asked}: {}",
            glyphs::INTERNAL.text(present),
            glyphs::internal_word(lang)
        )
    })
}

/// Queries `project/list` and pushes the known-project registry, so the
/// Sessions view can group by project and mark a root that vanished.
async fn refresh_projects(peer: &Peer, updates: &UnboundedSender<Update>) {
    let params = meltemi_proto::ProjectListParams::default();
    match peer.request(methods::PROJECT_LIST, &params).await {
        Ok(value) => {
            if let Ok(result) = serde_json::from_value::<meltemi_proto::ProjectListResult>(value) {
                let rows = result.projects.into_iter().map(ProjectRow::from).collect();
                let _ = updates.send(Update::Projects(rows));
            }
        }
        Err(error) => {
            let _ = updates.send(Update::Notice(format!("project/list: {error}")));
        }
    }
}

/// Registers a project root and re-queries the registry, so the view shows the
/// new entry without the shell being restarted. A refusal — the path does not
/// exist, or is not a directory — arrives with the daemon's remedy attached.
async fn register_project(
    peer: &Peer,
    updates: &UnboundedSender<Update>,
    lang: Lang,
    root: String,
) {
    let params = meltemi_proto::ProjectRegisterParams { root };
    match peer.request(methods::PROJECT_REGISTER, &params).await {
        Ok(value) => {
            let registered = value["project"]["root"].as_str().unwrap_or_default();
            let _ = updates.send(Update::Notice(format!(
                "{}: {registered}",
                text(Msg::ProjectRegistered, lang)
            )));
            refresh_projects(peer, updates).await;
        }
        Err(error) => {
            let _ = updates.send(Update::Notice(refusal_line(&error)));
        }
    }
}

/// Forgets a project and re-queries the registry. The notice says what was NOT
/// done, because "forget" is one keystroke away from being read as "delete".
async fn forget_project(peer: &Peer, updates: &UnboundedSender<Update>, lang: Lang, root: String) {
    let params = meltemi_proto::ProjectForgetParams { root: root.clone() };
    match peer.request(methods::PROJECT_FORGET, &params).await {
        Ok(value) => {
            let key = if value["forgotten"].as_bool().unwrap_or(false) {
                Msg::ProjectForgotten
            } else {
                Msg::ProjectNotListed
            };
            let _ = updates.send(Update::Notice(format!("{root}: {}", text(key, lang))));
            refresh_projects(peer, updates).await;
        }
        Err(error) => {
            let _ = updates.send(Update::Notice(refusal_line(&error)));
        }
    }
}

/// Fetches a historical session's log (tail page) and forwards a summarized
/// transcript for the detail view.
async fn fetch_lead(peer: &Peer, updates: &UnboundedSender<Update>, id: &str, project: &str) {
    if let Ok(value) = peer
        .request(
            methods::LEAD_STATUS,
            &serde_json::json!({
                "sessionId":id,"projectRoot":project
            }),
        )
        .await
        && let Ok(tree) = serde_json::from_value(value)
    {
        let _ = updates.send(Update::Lead {
            session_id: id.to_string(),
            tree,
        });
    }
}

async fn fetch_session_log(
    peer: &Peer,
    updates: &UnboundedSender<Update>,
    session_id: &str,
    project_root: &str,
    lang: Lang,
    present: &Presentation,
) {
    // The whole conversation, every stretch, with a line at each pause
    // (conversacion-que-continua D2). A daemon that does not know
    // conversations is read by session, as before.
    let thread = peer
        .request(
            methods::CONVERSATION_LOG,
            &json!({ "conversationId": session_id, "projectRoot": project_root }),
        )
        .await
        .ok()
        .and_then(|value| {
            serde_json::from_value::<meltemi_proto::ConversationLogResult>(value).ok()
        });
    if let Some(result) = thread {
        let read = summarize_thread(
            &result.lines,
            crate::shell::pulse::now_secs(),
            lang,
            present,
        );
        let _ = updates.send(Update::Resendable {
            session_id: session_id.to_string(),
            instruction: read.resendable,
        });
        let _ = updates.send(Update::SessionLog {
            session_id: session_id.to_string(),
            lines: read.lines,
        });
        return;
    }
    let params = SessionLogParams {
        project_root: project_root.to_string(),
        session_id: session_id.to_string(),
        offset: None,
        limit: None,
    };
    if let Ok(value) = peer.request(methods::SESSION_LOG, &params).await
        && let Ok(result) = serde_json::from_value::<SessionLogResult>(value)
    {
        let lines = result
            .lines
            .iter()
            .map(|l| summarize_log_line(l, lang, present))
            .collect();
        let _ = updates.send(Update::SessionLog {
            session_id: result.session_id,
            lines,
        });
    }
}

/// A conversation's thread read for the drill-in: every line summarized, a
/// pause line where a stretch ended and the next began, a failure said by its
/// class and its phase, an instruction that did not go out said as such, and
/// the last of those while nothing was sent after it.
pub(super) struct ThreadRead {
    pub lines: Vec<String>,
    pub resendable: Option<String>,
}

pub(super) fn summarize_thread(
    raw: &[String],
    now: i64,
    lang: Lang,
    present: &Presentation,
) -> ThreadRead {
    use crate::shell::thread::{
        Continued, PauseFacts, failure_line, pause_line, reason_of_ending, unsent_words,
    };
    use meltemi_proto::{Continuity, FailurePhase};
    let mut lines = Vec::new();
    let mut resendable: Option<String> = None;
    let mut started = false;
    let mut prompts = 0u32;
    let mut prompt_open = false;
    let mut phase: Option<FailurePhase> = None;
    let mut last_ts = String::new();
    let mut last_activity = String::new();
    // The pause the last ending left, until a stretch continues it.
    let mut ended: Option<(String, meltemi_proto::PauseReason, Option<i64>, usize)> = None;
    for line in raw {
        let Ok(event) = serde_json::from_str::<Value>(line) else {
            lines.push(line.clone());
            continue;
        };
        let kind = event["type"].as_str().unwrap_or("event");
        let ts = event["ts"].as_str().unwrap_or("").to_string();
        let payload = &event["payload"];
        match kind {
            "session_started" if started => {
                let continuity = payload["continuity"]
                    .as_str()
                    .and_then(|said| serde_json::from_value::<Continuity>(json!(said)).ok())
                    .or(payload["resumedFrom"].as_str().map(|_| Continuity::Resumed));
                let continued = Some(Continued {
                    at: ts.as_str(),
                    continuity,
                    model: payload["model"].as_str(),
                    effort: payload["effort"].as_str(),
                });
                let said = match ended.take() {
                    Some((since, reason, idle_minutes, at)) => {
                        let said = pause_line(
                            &PauseFacts {
                                since: &since,
                                reason,
                                lost_turn: false,
                                idle_minutes,
                                continued,
                            },
                            now,
                            true,
                            lang,
                        );
                        lines.truncate(at);
                        said
                    }
                    // No end on record: the daemon ended without closing it.
                    None => pause_line(
                        &PauseFacts {
                            since: &last_ts,
                            reason: meltemi_proto::PauseReason::DaemonCrashed,
                            lost_turn: prompt_open,
                            idle_minutes: None,
                            continued,
                        },
                        now,
                        true,
                        lang,
                    ),
                };
                lines.push(said);
                prompts = 0;
                prompt_open = false;
                phase = None;
            }
            "session_ended" => {
                let reason = reason_of_ending(payload["reason"].as_str(), phase, prompts);
                let idle = (reason == meltemi_proto::PauseReason::IdleTimeout)
                    .then(|| {
                        let from = crate::shell::pulse::epoch_secs(&last_activity)?;
                        let to = crate::shell::pulse::epoch_secs(&ts)?;
                        Some((to - from) / 60)
                    })
                    .flatten();
                ended = Some((ts.clone(), reason, idle, lines.len()));
                lines.push(pause_line(
                    &PauseFacts {
                        since: &ts,
                        reason,
                        lost_turn: false,
                        idle_minutes: idle,
                        continued: None,
                    },
                    now,
                    true,
                    lang,
                ));
            }
            "error" => {
                phase = payload["phase"]
                    .as_str()
                    .and_then(|said| serde_json::from_value::<FailurePhase>(json!(said)).ok())
                    .or(phase);
                let kind = payload["cause"]["kind"].as_str();
                lines.push(format!(
                    "{ts}  ▲ {}",
                    failure_line(crate::shell::thread::agent_word(lang), kind, phase, lang)
                ));
            }
            "instruction_unsent" => {
                let reason = reason_of_ending(payload["reason"].as_str(), phase, prompts);
                let instruction = payload["instruction"].as_str().unwrap_or("").to_string();
                lines.push(format!(
                    "{ts}  {} — {}",
                    unsent_words(reason, lang),
                    crate::approver::clean(&instruction)
                ));
                resendable = Some(instruction);
            }
            "prompt_sent" => {
                prompts += 1;
                prompt_open = true;
                resendable = None;
                lines.push(summarize_log_line(line, lang, present));
            }
            _ => {
                if kind == "session_started" {
                    started = true;
                }
                if kind == "turn_completed" {
                    prompt_open = false;
                }
                lines.push(summarize_log_line(line, lang, present));
            }
        }
        last_ts = ts.clone();
        if kind != "session_ended" && kind != "instruction_unsent" {
            last_activity = ts;
        }
    }
    ThreadRead { lines, resendable }
}

/// Summarizes one raw JSONL session-event line into a transcript row. An
/// empty turn is said in words, as in the live transcript, and never left as
/// the raw event name (turno-vacio-es-error design D6).
fn summarize_log_line(line: &str, lang: Lang, present: &Presentation) -> String {
    match serde_json::from_str::<Value>(line) {
        Ok(event) => {
            let kind = event.get("type").and_then(Value::as_str).unwrap_or("event");
            let ts = event.get("ts").and_then(Value::as_str).unwrap_or("");
            if kind == "turn_empty" {
                return format!("{ts}  {}", text(Msg::EmptyTurn, lang));
            }
            if kind == "worktree_setup" {
                let stage = event["payload"]["stage"].as_str().unwrap_or("");
                let detail = event["payload"]["detail"].as_str().unwrap_or("");
                return format!("{ts}  Worktree setup · {stage} {detail}");
            }
            if kind == "lead_worker" {
                let worker = &event["payload"]["worker"];
                let task = worker["task"].as_str().unwrap_or("");
                let agent = worker["agent"].as_str().unwrap_or("");
                let status = worker["status"].as_str().unwrap_or("");
                return format!("{ts}  Lead Agent · {task} · {agent} · {status}");
            }
            if kind == "lead_question"
                && let Some(question) = event["payload"]["question"].as_str()
            {
                return format!("{ts}  Lead Agent · {question}");
            }
            if let Some(line) = lever_said(kind, event.get("payload"), lang) {
                return format!("{ts}  {line}");
            }
            // The account of a stretch, and a conversation continued without
            // the mode, read the same in history as when they happened.
            if let Some(line) = autonomy_said(kind, event.get("payload"), lang) {
                return format!("{ts}  {line}");
            }
            if let Some(line) = internal_said(kind, event.get("payload"), lang, present) {
                return format!("{ts}  {line}");
            }
            format!("{ts}  {kind}")
        }
        Err(_) => line.to_string(),
    }
}

/// Queries `fleet/list` and pushes the snapshot. The current directory names
/// the project whose config marks the configured agent.
async fn refresh_fleet(peer: &Peer, updates: &UnboundedSender<Update>, scope: Option<&str>) {
    let params = FleetListParams {
        project_root: scope.map(str::to_string).or_else(|| {
            std::env::current_dir()
                .ok()
                .map(|root| root.display().to_string())
        }),
    };
    match peer.request(methods::FLEET_LIST, &params).await {
        Ok(value) => {
            if let Ok(result) = serde_json::from_value::<FleetListResult>(value) {
                let _ = updates.send(Update::Fleet(FleetSnapshot {
                    registry_version: result.registry_version,
                    rows: result.agents.into_iter().map(FleetRow::from).collect(),
                }));
            }
        }
        Err(error) => {
            let _ = updates.send(Update::Notice(format!("fleet/list: {error}")));
        }
    }
}

/// Reads the effective harness (`harness/effective`) and pushes the snapshot.
///
/// The project is the scope in force, or the working directory — the same rule
/// every other scoped call here follows. Without either, the request goes out
/// with no project at all and the answer is the user's own scopes, which the
/// view then says out loud instead of looking empty.
/// Reads the user's mesh identity into the live data.
///
/// A refusal is an ANSWER here — `available: false` with a reason — so it is
/// stored like any other, and the view says what is missing rather than showing
/// an empty block (identidad-propia design D5).
async fn read_identity(peer: &Peer, updates: &UnboundedSender<Update>) {
    match peer.request(methods::IDENTITY_STATUS, &json!({})).await {
        Ok(value) => match serde_json::from_value::<meltemi_proto::IdentityStatusResult>(value) {
            Ok(answer) => {
                let _ = updates.send(Update::Identity(answer));
            }
            Err(error) => {
                let _ = updates.send(Update::Notice(format!("identity/status: {error}")));
            }
        },
        Err(error) => {
            let _ = updates.send(Update::Notice(format!("identity/status: {error}")));
        }
    }
}

async fn read_harness(
    peer: &Peer,
    updates: &UnboundedSender<Update>,
    scope: Option<&str>,
    agent: Option<String>,
) {
    let project_root = scope.map(str::to_string).or_else(|| {
        std::env::current_dir()
            .ok()
            .map(|root| root.display().to_string())
    });
    let params = HarnessEffectiveParams {
        project_root: project_root.clone(),
        agent: agent.clone(),
    };
    match peer.request(methods::HARNESS_EFFECTIVE, &params).await {
        Ok(value) => match serde_json::from_value::<HarnessEffectiveResult>(value) {
            Ok(answer) => {
                let _ = updates.send(Update::Harness(HarnessSnapshot {
                    agent,
                    scoped_to_project: project_root.is_some(),
                    answer,
                }));
            }
            Err(error) => {
                let _ = updates.send(Update::Notice(format!("harness/effective: {error}")));
            }
        },
        Err(error) => {
            let _ = updates.send(Update::Notice(format!("harness/effective: {error}")));
        }
    }
}

/// Reads the lanes of one task for the race board (`worktree/diff`). The
/// provenance rides on the same answer, so the board is one round trip and the
/// shell never joins sessions to worktrees itself (design D1).
async fn refresh_race(
    peer: &Peer,
    updates: &UnboundedSender<Update>,
    scope: Option<&str>,
    change: &str,
    task: &str,
) {
    let root = match scope {
        Some(root) => root.to_string(),
        None => match std::env::current_dir() {
            Ok(dir) => dir.display().to_string(),
            Err(e) => {
                let _ = updates.send(Update::Notice(format!("worktree/diff: {e}")));
                return;
            }
        },
    };
    let params = serde_json::json!({ "projectRoot": root, "change": change, "task": task });
    match peer.request(methods::WORKTREE_DIFF, &params).await {
        Ok(value) => match serde_json::from_value::<WorktreeDiffResult>(value) {
            Ok(result) => {
                let _ = updates.send(Update::Race(RaceBoard {
                    change: change.to_string(),
                    task: task.to_string(),
                    base_rev: result.base_rev,
                    lanes: result
                        .competitors
                        .into_iter()
                        .map(|c| RaceLane {
                            agent: c.agent,
                            path: c.path,
                            changed_files: c.changed_files.len(),
                            diff: c.diff,
                            source: c
                                .source
                                .and_then(|s| serde_json::to_value(s).ok())
                                .and_then(|v| v.as_str().map(str::to_string)),
                            profile: c.profile,
                            level: c.level,
                            session_id: c.session_id,
                            committed: c.committed,
                            sha: c.sha,
                            base_rev: c.base_rev,
                        })
                        .collect(),
                    selected: 0,
                }));
            }
            Err(e) => {
                let _ = updates.send(Update::Notice(format!("worktree/diff: {e}")));
            }
        },
        Err(error) => {
            let _ = updates.send(Update::Notice(format!("worktree/diff: {error}")));
        }
    }
}

/// What a finished dispatch says in one line: the lane, how the turn ended and
/// whether it left a commit. Never a bare "ok": the two facts differ.
fn dispatch_notice(value: &serde_json::Value, agent: &str, lang: Lang) -> String {
    let status = value["status"].as_str().unwrap_or("?");
    let committed = value["committed"].as_bool().unwrap_or(false);
    let sha = value["sha"].as_str().unwrap_or("");
    let short: String = sha.chars().take(12).collect();
    match (lang, committed) {
        (Lang::Es, true) => format!("{agent}: turno {status}, commit {short}"),
        (Lang::Es, false) => format!("{agent}: turno {status}, sin commit"),
        (Lang::En, true) => format!("{agent}: turn {status}, commit {short}"),
        (Lang::En, false) => format!("{agent}: turn {status}, no commit"),
    }
}

/// Regenerates the projected context and reports the result as a notice.
/// Reads the rules a project brings and hands them to the list.
async fn read_project_rules(peer: &Peer, updates: &UnboundedSender<Update>, root: &str) {
    use crate::shell::live::RulesStatus;
    let params = meltemi_proto::PermissionProjectRulesParams {
        project_root: root.to_string(),
    };
    match peer
        .request(methods::PERMISSION_PROJECT_RULES, &params)
        .await
    {
        Ok(value) => match serde_json::from_value(value) {
            Ok(listing) => {
                let _ = updates.send(Update::ProjectRules(listing));
            }
            Err(error) => {
                let _ = updates.send(Update::ProjectRulesStatus(RulesStatus::Failed(
                    error.to_string(),
                )));
            }
        },
        Err(error) => {
            let _ = updates.send(Update::ProjectRulesStatus(RulesStatus::Failed(
                error.message,
            )));
        }
    }
}

/// Accepts, leaves or withdraws rules of a project. When the file changed
/// since the list was read nothing is done, and the list is read again.
async fn change_project_rules(
    peer: &Peer,
    updates: &UnboundedSender<Update>,
    root: String,
    fingerprint: String,
    action: meltemi_proto::ProjectRulesAction,
    rules: Vec<meltemi_proto::PermissionRule>,
) {
    use crate::shell::live::RulesStatus;
    let params = meltemi_proto::PermissionAcceptRulesParams {
        project_root: root.clone(),
        fingerprint,
        action,
        rules,
    };
    match peer
        .request(methods::PERMISSION_ACCEPT_RULES, &params)
        .await
    {
        Ok(value) => {
            if let Ok(done) =
                serde_json::from_value::<meltemi_proto::PermissionAcceptRulesResult>(value)
            {
                let _ = updates.send(Update::ProjectRules(done.listing));
                let _ = updates.send(Update::ProjectRulesStatus(RulesStatus::Done(action)));
            }
        }
        Err(error) if error.code == meltemi_proto::error_codes::PROJECT_RULES_CHANGED => {
            let _ = updates.send(Update::ProjectRulesStatus(RulesStatus::Changed));
            read_project_rules(peer, updates, &root).await;
        }
        Err(error) => {
            let _ = updates.send(Update::ProjectRulesStatus(RulesStatus::Failed(
                error.message,
            )));
        }
    }
}

async fn project_context(peer: &Peer, updates: &UnboundedSender<Update>, scope: Option<&str>) {
    let root = match scope {
        Some(root) => root.to_string(),
        None => match std::env::current_dir() {
            Ok(cwd) => cwd.display().to_string(),
            Err(_) => return,
        },
    };
    let params = ContextProjectParams {
        project_root: root,
        consent_user_scope: Vec::new(),
    };
    match peer.request(methods::CONTEXT_PROJECT, &params).await {
        Ok(value) => {
            if let Ok(result) = serde_json::from_value::<ContextProjectResult>(value) {
                let written = result.targets.iter().filter(|t| t.written).count();
                let _ = updates.send(Update::Notice(format!(
                    "proyección: {} destino(s), {written} escritos",
                    result.targets.len()
                )));
            }
        }
        Err(error) => {
            let _ = updates.send(Update::Notice(format!("context/project: {error}")));
        }
    }
}

/// Queries `permission/pending` and pushes the tray snapshot. Used on connect
/// (seed) and after a decide (belt-and-suspenders vs the broadcast).
async fn refresh_pending(peer: &Peer, updates: &UnboundedSender<Update>) {
    if let Ok(value) = peer.request(methods::PERMISSION_PENDING, &json!({})).await
        && let Ok(result) = serde_json::from_value::<PermissionPendingResult>(value)
    {
        let _ = updates.send(Update::PermissionQueue(result.pending));
    }
}

/// What became of a directed instruction, in the surface's own words. The three
/// dispositions are told apart out loud: a queued instruction has NOT been
/// attended yet, and saying otherwise would be the shell inventing progress; a
/// relayed one stopped a turn that was running, which is a different fact and
/// the user is the one who asked for it.
pub(super) fn direct_notice(value: &Value, lang: Lang) -> String {
    use meltemi_proto::{DirectDisposition, SessionDirectResult};
    let Ok(result) = serde_json::from_value::<SessionDirectResult>(value.clone()) else {
        return format!("session/direct: {value}");
    };
    match result.disposition {
        DirectDisposition::Queued => format!(
            "{} #{} — {}",
            text(Msg::DirectQueued, lang),
            result.queue_position.unwrap_or(0),
            result.session_id
        ),
        DirectDisposition::Relayed => {
            format!("{} — {}", text(Msg::DirectRelayed, lang), result.session_id)
        }
        // A retry is told apart from a resumption: the agent does not remember
        // what it never opened (conversacion-que-continua D5).
        DirectDisposition::Resumed | DirectDisposition::Retried | DirectDisposition::HandedOff => {
            let said = match result.disposition {
                DirectDisposition::Retried => Msg::DirectRetried,
                DirectDisposition::HandedOff => Msg::DirectHandedOff,
                _ => Msg::DirectResumed,
            };
            let mut notice = format!("{} — {}", text(said, lang), result.session_id);
            if result.denied_permissions > 0 {
                notice.push_str(&format!(" ({} denegado/s)", result.denied_permissions));
            }
            notice
        }
    }
}

/// The daemon's own diagnosis with its remedy, kept together. The sentence that
/// tells the user what to do next is the contract's, and dropping it would leave
/// a dead end where an action used to be.
fn refusal_line(error: &RpcError) -> String {
    let detail = error
        .data
        .as_ref()
        .and_then(|data| data["detail"].as_str())
        .unwrap_or(&error.message);
    match error.data.as_ref().and_then(|data| data["remedy"].as_str()) {
        Some(remedy) => format!("{detail} — {remedy}"),
        None => detail.to_string(),
    }
}

/// What a lever event says, in words: a lever refused as the session opened —
/// the lever, what was asked, why, and what the agent announced — or the
/// levers the agent confirmed (modelo-por-opcion-anunciada D4, D6). `None` for
/// any other event.
fn lever_said(kind: &str, payload: Option<&Value>, lang: Lang) -> Option<String> {
    match kind {
        "lever_refused" => {
            let refusal: LeverRefusal = serde_json::from_value(payload?.clone()).ok()?;
            Some(refusal_words(&refusal, lang))
        }
        "levers_applied" => {
            let payload = payload?;
            crate::lever::governed_line(
                payload.get("model").and_then(Value::as_str),
                payload.get("effort").and_then(Value::as_str),
                lang,
            )
        }
        _ => None,
    }
}

/// A refused lever in one line, with what the agent announced after it.
fn refusal_words(refusal: &LeverRefusal, lang: Lang) -> String {
    let mut line = crate::lever::refusal_line(refusal, lang);
    if let Some(announced) = crate::lever::announced_line(refusal, lang) {
        line.push_str(" — ");
        line.push_str(&announced);
    }
    line
}

/// The refusal a daemon error carries, when it is a lever refused as its
/// session opened.
fn lever_refusal(error: &RpcError, lang: Lang) -> Option<String> {
    let refusal: LeverRefusal =
        serde_json::from_value(error.data.as_ref()?.get("leverRefused")?.clone()).ok()?;
    Some(refusal_words(&refusal, lang))
}

/// A refused direction, behind the surface's own label.
/// Why a configuration was refused, in the language of the shell when the
/// daemon says its reason as data (flota-en-arbol design D5). `whose` is the
/// agent — or, for a configuration that exists, its identifier — and `name` is
/// what the person typed. A reason this shell has no words for, and a daemon
/// that sends none, are said with the daemon's own detail and remedy.
fn subscription_refusal(error: &RpcError, whose: &str, name: &str, lang: Lang) -> String {
    let reason = error
        .data
        .as_ref()
        .and_then(|data| data.get("subscriptionRefused"))
        .and_then(|refused| refused.get("reason"))
        .and_then(Value::as_str);
    let msg = match reason {
        Some("label_empty") => Msg::RefusedLabelEmpty,
        Some("label_too_long") => Msg::RefusedLabelTooLong,
        Some("label_invalid") => Msg::RefusedLabelInvalid,
        Some("label_taken") => Msg::RefusedLabelTaken,
        Some("name_invalid") => Msg::RefusedNameInvalid,
        Some("name_taken") => Msg::RefusedNameTaken,
        Some("context_var_required") => Msg::RefusedContextVarRequired,
        Some("context_var_invalid") => Msg::RefusedContextVarInvalid,
        Some("agent_unknown") => Msg::RefusedAgentUnknown,
        Some("hand_written") => Msg::RefusedHandWritten,
        Some("not_found") => Msg::RefusedNotFound,
        _ => return refusal_line(error),
    };
    text(msg, lang)
        .replace("{whose}", whose)
        .replace("{name}", name)
}

fn refusal_notice(error: &RpcError, lang: Lang) -> String {
    format!(
        "{}: {}",
        text(Msg::DirectRefused, lang),
        refusal_line(error)
    )
}

fn init_params() -> InitializeParams {
    InitializeParams {
        protocol_version: PROTOCOL_VERSION,
        client: PeerInfo {
            name: "meltemi".into(),
            version: env!("CARGO_PKG_VERSION").into(),
        },
    }
}

/// A one-line summary of a session event for the transcript.
///
/// Events that carry something the user came to read say it; the rest keep
/// their type line, which is what they are (pensamiento-a-la-vista design D2).
fn summarize_event(params: &Value, lang: Lang, present: &Presentation) -> Option<String> {
    let session = params
        .get("sessionId")
        .and_then(Value::as_str)
        .unwrap_or("?");
    let event = params.get("event");
    let kind = event
        .and_then(|e| e.get("type"))
        .and_then(Value::as_str)
        .unwrap_or("event");
    // A turn that carried nothing is a state of the turn, said in words with
    // its remedy (turno-vacio-es-error design D6).
    if kind == "turn_empty" {
        return Some(format!("[{session}] {}", text(Msg::EmptyTurn, lang)));
    }
    if let Some(line) = lever_said(kind, event.and_then(|e| e.get("payload")), lang) {
        return Some(format!("[{session}] {line}"));
    }
    if let Some(line) = autonomy_said(kind, event.and_then(|e| e.get("payload")), lang) {
        return Some(format!("[{session}] {line}"));
    }
    // A failure by its class and its phase, an instruction that did not go out,
    // and the pause a stretch leaves: in words, never as the event's name
    // (conversacion-que-continua D3, D6, D7).
    if let Some(line) = conversation_said(kind, event.and_then(|e| e.get("payload")), lang) {
        return Some(format!("[{session}] {line}"));
    }
    if let Some(line) = internal_said(kind, event.and_then(|e| e.get("payload")), lang, present) {
        return Some(format!("[{session}] {line}"));
    }
    let said = event
        .and_then(|e| e.get("payload"))
        .and_then(|p| said_by_agent(p, lang));
    Some(match said {
        Some(text) => format!("[{session}] {text}"),
        None => format!("[{session}] {kind}"),
    })
}

/// What a live event of the conversation says, in words.
fn conversation_said(kind: &str, payload: Option<&Value>, lang: Lang) -> Option<String> {
    use crate::shell::thread::{
        failure_line, pause_mark, reason_of_ending, reason_words, unsent_words,
    };
    let payload = payload?;
    let phase = || {
        payload["phase"].as_str().and_then(|said| {
            serde_json::from_value::<meltemi_proto::FailurePhase>(json!(said)).ok()
        })
    };
    match kind {
        "error" => Some(format!(
            "▲ {}",
            failure_line(
                crate::shell::thread::agent_word(lang),
                payload["cause"]["kind"].as_str(),
                phase(),
                lang
            )
        )),
        "instruction_unsent" => Some(format!(
            "{} — {}",
            unsent_words(reason_of_ending(payload["reason"].as_str(), None, 1), lang),
            crate::approver::clean(payload["instruction"].as_str().unwrap_or(""))
        )),
        "session_ended" => {
            let reason = reason_of_ending(payload["reason"].as_str(), None, 1);
            let (glyph, word) = pause_mark(reason.is_failure(), true, lang);
            Some(format!(
                "{glyph} {word} · {}",
                reason_words(reason, false, None, lang)
            ))
        }
        _ => None,
    }
}

/// What an `agent_update` payload says, if it says anything.
///
/// The update travels verbatim from ACP, so this reads its own vocabulary. The
/// thinking is prefixed with a WORD and not a colour: a terminal that renders
/// no colour at all must still separate what the agent said from what it
/// thought (design D3). Nothing is invented for an update that carries no text
/// — an agent that reports no reasoning has a transcript without it, not one
/// with an empty marker (design D4).
fn said_by_agent(payload: &Value, lang: Lang) -> Option<String> {
    let update = payload.get("update")?;
    let kind = update.get("sessionUpdate").and_then(Value::as_str)?;
    let text = || {
        update
            .get("content")
            .and_then(|c| c.get("text"))
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|t| !t.is_empty())
            .map(str::to_owned)
    };
    let (thought, tool) = match lang {
        Lang::Es => ("piensa", "herramienta"),
        Lang::En => ("thinking", "tool"),
    };
    match kind {
        "agent_message_chunk" => text(),
        "agent_thought_chunk" => text().map(|t| format!("{thought}: {t}")),
        "tool_call" | "tool_call_update" => {
            let title = update
                .get("title")
                .and_then(Value::as_str)
                .or_else(|| update.get("toolCallId").and_then(Value::as_str))?;
            let status = update.get("status").and_then(Value::as_str);
            Some(match status {
                Some(status) => format!("{tool}: {title} ({status})"),
                None => format!("{tool}: {title}"),
            })
        }
        _ => None,
    }
}

/// A labeled notice for an incoming permission request.
fn permission_notice(params: &Value) -> String {
    let session = params
        .get("sessionId")
        .and_then(Value::as_str)
        .unwrap_or("?");
    format!("[{session}] permiso solicitado — aprobación interactiva llega en la bandeja (#9)")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A terminal that draws every symbol, for the lines that carry one.
    fn plain() -> Presentation {
        Presentation {
            color: false,
            unicode: true,
            truecolor: false,
        }
    }
    use meltemi_proto::{DirectDisposition, FullTally, SessionDirectResult, TurnStatus};

    // Scenario: El drill-in muestra los tramos en un hilo
    #[test]
    fn the_thread_of_two_stretches_has_a_pause_line_with_its_reason() {
        let raw: Vec<String> = [
            json!({"type": "session_started", "ts": "2026-12-18T16:00:00Z", "payload": {}}),
            json!({"type": "prompt_sent", "ts": "2026-12-18T16:00:02Z", "payload": {"text": "uno"}}),
            json!({"type": "turn_completed", "ts": "2026-12-18T16:27:00Z", "payload": {}}),
            json!({"type": "session_ended", "ts": "2026-12-18T16:42:00Z", "payload": {"reason": "idle_timeout"}}),
            json!({"type": "session_started", "ts": "2026-12-19T09:10:00Z",
                   "payload": {"continuity": "resumed", "model": "opus"}}),
            json!({"type": "prompt_sent", "ts": "2026-12-19T09:10:02Z", "payload": {"text": "dos"}}),
        ]
        .iter()
        .map(Value::to_string)
        .collect();
        let read = summarize_thread(&raw, 1_798_131_600, Lang::Es, &plain());
        let pauses: Vec<&String> = read
            .lines
            .iter()
            .filter(|line| line.contains("En pausa desde"))
            .collect();
        assert_eq!(pauses.len(), 1, "{:?}", read.lines);
        assert!(
            pauses[0].contains("15 min sin actividad") && pauses[0].contains("retomada 19 dic"),
            "{}",
            pauses[0]
        );
        assert_eq!(
            read.lines.len(),
            5,
            "both stretches, one pause line: {:?}",
            read.lines
        );
    }

    // Scenario: El fallo se lee con palabras en el terminal
    // Scenario: Lo que no salió se reenvía con una tecla
    #[test]
    fn a_failure_and_what_did_not_go_out_are_said_in_words() {
        let raw: Vec<String> = [
            json!({"type": "session_started", "ts": "2026-12-24T07:00:00Z", "payload": {}}),
            json!({"type": "instruction_queued", "ts": "2026-12-24T07:00:01Z",
                   "payload": {"instruction": "Arregla el build", "id": "i1"}}),
            json!({"type": "error", "ts": "2026-12-24T07:00:04Z", "payload": {
                "kind": "acp", "detail": "the CLI refused the connection", "phase": "handshake",
                "cause": {"kind": "provider_handshake_failed", "detail": "no answer"}}}),
            json!({"type": "instruction_unsent", "ts": "2026-12-24T07:00:05Z",
                   "payload": {"instruction": "Arregla el build", "id": "i1", "reason": "error"}}),
            json!({"type": "session_ended", "ts": "2026-12-24T07:00:05Z", "payload": {"reason": "error"}}),
        ]
        .iter()
        .map(Value::to_string)
        .collect();
        let read = summarize_thread(&raw, 1_798_131_600, Lang::Es, &plain());
        let all = read.lines.join("\n");
        assert!(
            all.contains("El agente no arrancó. No se pudo abrir la sesión con el CLI."),
            "{all}"
        );
        assert!(
            !all.contains("rechazó la conexión") && !all.contains("  error"),
            "{all}"
        );
        assert!(
            all.contains("no enviada: el agente no arrancó — Arregla el build"),
            "{all}"
        );
        assert_eq!(read.resendable.as_deref(), Some("Arregla el build"));
        // Live, the same words.
        let live = summarize_event(
            &json!({"sessionId": "s-1", "event": {"type": "error", "payload": {
                "kind": "acp", "detail": "x", "phase": "turn", "cause": {"kind": "provider_turn_failed", "detail": "x"}}}}),
            Lang::En,
            &plain(),
        )
        .unwrap();
        assert!(live.contains("The agent: the turn failed."), "{live}");
    }

    // Scenario: El rehúso llega en el idioma del shell
    #[test]
    fn a_refused_configuration_is_said_in_the_language_of_the_shell() {
        let refused = |reason: Option<&str>| RpcError {
            code: 2005,
            message: "subscription refused".into(),
            data: Some(match reason {
                Some(reason) => serde_json::json!({
                    "kind": "subscription_refused",
                    "detail": "the daemon's own detail",
                    "remedy": "The daemon's own remedy.",
                    "subscriptionRefused": { "reason": reason },
                }),
                None => serde_json::json!({
                    "kind": "subscription_refused",
                    "detail": "the daemon's own detail",
                    "remedy": "The daemon's own remedy.",
                }),
            }),
        };
        // The reason as data becomes a sentence of the shell, with what the
        // person typed in it: nothing typed is dropped in silence.
        assert_eq!(
            subscription_refusal(
                &refused(Some("label_taken")),
                "claude-code",
                "Trabajo",
                Lang::Es
            ),
            "`claude-code` ya tiene una configuración llamada «Trabajo»"
        );
        assert_eq!(
            subscription_refusal(
                &refused(Some("label_taken")),
                "claude-code",
                "Trabajo",
                Lang::En
            ),
            "`claude-code` already has a configuration called “Trabajo”"
        );
        assert_eq!(
            subscription_refusal(&refused(Some("agent_unknown")), "no-such", "x", Lang::Es),
            "`no-such` no está en el catálogo: mira los agentes con `fleet`"
        );

        // Every reason of the contract has words here, in both languages: none
        // falls back on the daemon's English.
        let schema: Value = serde_json::from_str(
            &std::fs::read_to_string(
                std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                    .join("../proto/schemas/v1/error.schema.json"),
            )
            .expect("the error schema is beside the crate"),
        )
        .expect("the schema is JSON");
        let reasons = schema["$defs"]["subscriptionRefusal"]["properties"]["reason"]["enum"]
            .as_array()
            .expect("the reasons are an enum");
        assert_eq!(reasons.len(), 11);
        for reason in reasons {
            let reason = reason.as_str().expect("a word");
            for lang in [Lang::Es, Lang::En] {
                let said = subscription_refusal(&refused(Some(reason)), "agent", "name", lang);
                assert!(
                    !said.contains("the daemon's own") && !said.is_empty(),
                    "`{reason}` has no words in {lang:?}: {said}"
                );
            }
            assert_ne!(
                subscription_refusal(&refused(Some(reason)), "agent", "name", Lang::Es),
                subscription_refusal(&refused(Some(reason)), "agent", "name", Lang::En),
                "`{reason}` is said the same in both languages"
            );
        }

        // A reason this shell has never heard of, and a daemon that sends
        // none: the daemon's own detail and remedy, which are always there.
        for unknown in [refused(Some("key_missing")), refused(None)] {
            let said = subscription_refusal(&unknown, "agent", "name", Lang::Es);
            assert!(
                said.contains("the daemon's own detail")
                    && said.contains("The daemon's own remedy."),
                "{said}"
            );
        }
    }

    // Scenario: Instrucción dirigida desde el drill-in
    #[test]
    fn a_queued_instruction_is_reported_queued_with_its_position() {
        let queued = serde_json::to_value(SessionDirectResult {
            disposition: DirectDisposition::Queued,
            session_id: "s-1".into(),
            resumed_from: None,
            queue_position: Some(2),
            status: None,
            denied_permissions: 0,
            empty_turn: false,
            conversation_id: None,
        })
        .expect("serializes");
        let notice = direct_notice(&queued, Lang::Es);
        assert!(
            notice.contains("encolada") && notice.contains("#2") && notice.contains("s-1"),
            "queued says queued, with its position: {notice}"
        );
        // The turn in flight was not interrupted and the instruction has not
        // been attended: the notice must not suggest either.
        assert!(
            !notice.contains("enviada") && !notice.contains("atendida"),
            "a queued instruction is not an attended one: {notice}"
        );

        let resumed = serde_json::to_value(SessionDirectResult {
            disposition: DirectDisposition::Resumed,
            session_id: "s-2".into(),
            resumed_from: Some("s-1".into()),
            queue_position: None,
            status: Some(TurnStatus::Completed),
            denied_permissions: 0,
            empty_turn: false,
            conversation_id: None,
        })
        .expect("serializes");
        let notice = direct_notice(&resumed, Lang::En);
        assert!(
            notice.contains("resumed") && notice.contains("s-2"),
            "a resume says so, and names the session that continues: {notice}"
        );
    }

    #[test]
    fn a_refusal_keeps_the_daemons_diagnosis_and_its_remedy() {
        let error = RpcError::application(
            meltemi_proto::error_codes::SESSION_NOT_FOUND,
            "session not directable",
            "session_not_found",
            "no session `s-9` is active or resumable",
            Some("List sessions with `meltemi sessions`.".into()),
        );
        let notice = refusal_notice(&error, Lang::Es);
        assert!(notice.contains("no admite"), "{notice}");
        assert!(
            notice.contains("s-9") && notice.contains("meltemi sessions"),
            "the diagnosis and the remedy are the daemon's, and both survive: {notice}"
        );
    }

    fn refused_event() -> Value {
        serde_json::json!({
            "lever": "model",
            "requested": "gpt-x",
            "reason": "not_a_value",
            "values": ["fast", "slow"],
        })
    }

    // Scenario: El terminal dice la palanca rehusada
    #[test]
    fn the_transcript_says_the_refused_lever_what_was_asked_and_why() {
        let event = serde_json::json!({
            "sessionId": "s-1",
            "event": { "type": "lever_refused", "payload": refused_event() }
        });
        let es = summarize_event(&event, Lang::Es, &plain()).expect("a line");
        assert!(
            es.starts_with("[s-1] el agente no tomó el modelo `gpt-x`"),
            "{es}"
        );
        assert!(es.contains("anunció: fast, slow"), "{es}");
        let en = summarize_event(&event, Lang::En, &plain()).expect("a line");
        assert!(
            en.starts_with("[s-1] the agent did not take the model `gpt-x`"),
            "{en}"
        );
        assert!(en.contains("announced: fast, slow"), "{en}");
        assert!(
            !en.contains("lever_refused"),
            "never the raw event name: {en}"
        );

        // The historical detail says it in the same words.
        let line = format!(
            r#"{{"v":1,"ts":"2026-09-25T10:00:00Z","type":"lever_refused","payload":{}}}"#,
            refused_event()
        );
        let es = summarize_log_line(&line, Lang::Es, &plain());
        assert!(
            es.contains("2026-09-25T10:00:00Z  el agente no tomó el modelo"),
            "{es}"
        );

        // And what the agent confirmed is said as what governed.
        let applied = serde_json::json!({
            "sessionId": "s-1",
            "event": { "type": "levers_applied", "payload": { "model": "slow" } }
        });
        assert_eq!(
            summarize_event(&applied, Lang::Es, &plain()).as_deref(),
            Some("[s-1] modelo: slow")
        );

        // A refused dispatch from the board says it too.
        let error = RpcError {
            code: 2007,
            message: "the agent did not take the lever".into(),
            data: Some(serde_json::json!({
                "kind": "lever_refused",
                "detail": "d",
                "leverRefused": refused_event(),
            })),
        };
        let said = lever_refusal(&error, Lang::En).expect("a lever refusal");
        assert!(said.contains("the model `gpt-x`"), "{said}");
    }

    // Scenario: El transcript nombra el turno vacío
    #[test]
    fn the_live_transcript_names_an_empty_turn_with_its_remedy() {
        let event = serde_json::json!({
            "sessionId": "s-1",
            "event": { "type": "turn_empty", "payload": { "stopReason": "completed" } }
        });
        let es = summarize_event(&event, Lang::Es, &plain()).expect("a line");
        assert!(es.starts_with("[s-1] turno vacío"), "{es}");
        assert!(
            es.contains("proveedor") && es.contains("credenciales"),
            "{es}"
        );
        let en = summarize_event(&event, Lang::En, &plain()).expect("a line");
        assert!(en.starts_with("[s-1] empty turn"), "{en}");
        assert!(!en.contains("turn_empty"), "never the raw event name: {en}");
    }

    // Scenario: El detalle histórico nombra el turno vacío
    /// What the daemon writes when a stretch declared for a turn ends.
    fn stretch_ended() -> Value {
        serde_json::json!({
            "from": "full", "to": "semi", "cause": "turn_ended",
            "granted": {
                "governing": 3, "commands": 9, "network": 0, "outside": 2, "removals": 0,
                "other": 0,
                "governingFiles": [".claude/agents/a.md", ".claude/agents/b.md", ".claude/agents/c.md"]
            }
        })
    }

    // Scenario: El recuento llega al terminar el turno
    #[test]
    fn the_transcript_says_what_no_questions_granted_when_its_turn_ends() {
        let event = serde_json::json!({
            "sessionId": "s-1",
            "event": { "type": "autonomy_changed", "payload": stretch_ended() }
        });
        assert_eq!(
            summarize_event(&event, Lang::Es, &plain()).expect("a line"),
            "[s-1] Sin preguntas terminó con el turno. Concedió 14 llamadas: 9 comandos, 2 \
             fuera del proyecto y 3 archivos que cambian lo que el agente puede hacer \
             (.claude/agents/a.md, .claude/agents/b.md, .claude/agents/c.md)."
        );
        let en = summarize_event(&event, Lang::En, &plain()).expect("a line");
        assert!(
            en.starts_with(
                "[s-1] No questions ended with the turn. It granted 14 calls: 9 commands,"
            ),
            "{en}"
        );
        assert!(
            !en.contains("autonomy_changed"),
            "never the raw event name: {en}"
        );

        // The actor reads the same change to move the row and say the notice.
        let change = autonomy_change(&event).expect("a change of autonomy");
        assert!(change.leaves());
        assert_eq!(change.granted.as_ref().map(FullTally::total), Some(14));
        assert_eq!(
            autonomy_change(&serde_json::json!({
                "sessionId": "s-1", "event": { "type": "turn_completed", "payload": {} }
            })),
            None
        );
    }

    #[test]
    fn the_transcript_says_every_change_of_autonomy_in_words_live_and_in_history() {
        let line = |payload: Value, lang: Lang| {
            summarize_event(
                &serde_json::json!({
                    "sessionId": "s-1",
                    "event": { "type": "autonomy_changed", "payload": payload }
                }),
                lang,
                &plain(),
            )
            .expect("a line")
        };
        assert_eq!(
            line(
                serde_json::json!({ "to": "full", "until": "turn", "declaredBy": "meltemi" }),
                Lang::Es
            ),
            "[s-1] Sin preguntas hasta que termine este turno."
        );
        // A conversation continued after it ran with no questions.
        assert_eq!(
            line(
                serde_json::json!({ "from": "full", "to": "semi", "cause": "resumed" }),
                Lang::Es
            ),
            "[s-1] Esta conversación corría sin preguntas. Ahora está en «edita sola»."
        );
        assert_eq!(
            line(serde_json::json!({ "from": "semi" }), Lang::En),
            "[s-1] autonomy: by your rules"
        );
        // A change this client cannot read keeps its type line, as any event
        // nobody put into words does.
        assert_eq!(
            line(serde_json::json!({ "to": "a-mode-of-tomorrow" }), Lang::Es),
            "[s-1] autonomy_changed"
        );

        // The history of a session reads the same as when it happened.
        let recorded = serde_json::json!({
            "v": 1, "ts": "2026-12-21T10:42:00Z", "type": "autonomy_changed",
            "payload": stretch_ended()
        })
        .to_string();
        let es = summarize_log_line(&recorded, Lang::Es, &plain());
        assert!(
            es.starts_with(
                "2026-12-21T10:42:00Z  Sin preguntas terminó con el turno. Concedió 14 llamadas"
            ),
            "{es}"
        );
    }

    #[test]
    fn the_declaration_travels_only_in_the_request_the_warning_sends() {
        // Scenario: Enter cancela
        // (its other half: the one request that says a person saw the warning)
        for until in [AutonomyUntil::Turn, AutonomyUntil::Session] {
            let declared = serde_json::to_value(declared_full("s-1", until)).expect("params");
            assert_eq!(
                declared,
                serde_json::json!({
                    "sessionId": "s-1", "mode": "full", "until": until.as_str(),
                    "acknowledged": true
                })
            );
        }
    }

    #[test]
    fn the_historical_detail_names_an_empty_turn_with_its_remedy() {
        let line = r#"{"v":1,"ts":"2026-09-24T10:00:00Z","type":"turn_empty","payload":{"stopReason":"completed"}}"#;
        let es = summarize_log_line(line, Lang::Es, &plain());
        assert!(es.contains("2026-09-24T10:00:00Z  turno vacío"), "{es}");
        assert!(
            es.contains("credenciales") && !es.contains("turn_empty"),
            "{es}"
        );
        let en = summarize_log_line(line, Lang::En, &plain());
        assert!(
            en.contains("empty turn") && en.contains("credentials"),
            "{en}"
        );
        // Any other event keeps its type line, as before.
        let other = r#"{"v":1,"ts":"2026-09-24T10:00:01Z","type":"turn_completed","payload":{}}"#;
        assert_eq!(
            summarize_log_line(other, Lang::Es, &plain()),
            "2026-09-24T10:00:01Z  turn_completed"
        );
    }

    // Scenario: La conversación del terminal dice la procedencia interna
    #[test]
    fn the_transcript_says_that_an_internal_tool_passed_without_asking() {
        let decided = |payload: Value| {
            serde_json::json!({
                "sessionId": "s-1",
                "event": {
                    "type": "permission_decided",
                    "ts": "2026-12-24T10:00:00Z",
                    "payload": payload,
                },
            })
        };
        let internal = serde_json::json!({
            "decidedBy": "rule",
            "denied": false,
            "outcome": { "outcome": "selected", "optionId": "allow_once" },
            "rule": { "effect": "allow", "tool": "internal", "scope": "project" },
        });
        let ascii = Presentation {
            unicode: false,
            ..plain()
        };

        // Live, with the symbol and the word, in both languages and with the
        // ASCII twin where the terminal draws nothing else.
        let line = |lang, present: &Presentation| {
            summarize_event(&decided(internal.clone()), lang, present).expect("a line")
        };
        assert_eq!(
            line(Lang::Es, &plain()),
            "[s-1] ◇ sin preguntar: herramienta interna"
        );
        assert_eq!(line(Lang::En, &plain()), "[s-1] ◇ not asked: internal tool");
        assert_eq!(
            line(Lang::Es, &ascii),
            "[s-1] <> sin preguntar: herramienta interna"
        );
        assert!(
            line(Lang::Es, &ascii).is_ascii(),
            "the twin leaves nothing a plain terminal cannot draw"
        );

        // And the same when the session is read from its log.
        let recorded = decided(internal.clone())["event"].to_string();
        assert_eq!(
            summarize_log_line(&recorded, Lang::Es, &plain()),
            "2026-12-24T10:00:00Z  ◇ sin preguntar: herramienta interna"
        );
        assert_eq!(
            summarize_log_line(&recorded, Lang::En, &ascii),
            "2026-12-24T10:00:00Z  <> not asked: internal tool"
        );

        // Any other decision keeps the line it had: a person's answer, a rule
        // somebody wrote, the read of the project, a mode, a refusal, and a
        // name that only looks like this one.
        let with = |change: &dyn Fn(&mut Value)| {
            let mut other = internal.clone();
            change(&mut other);
            summarize_event(&decided(other), Lang::Es, &plain()).expect("a line")
        };
        for other in [
            with(&|d| d["decidedBy"] = serde_json::json!("client")),
            with(&|d| d["rule"]["tool"] = serde_json::json!("other")),
            with(&|d| d["rule"]["tool"] = serde_json::json!("read:project")),
            with(&|d| d["rule"]["tool"] = serde_json::json!("mode:semi")),
            with(&|d| d["rule"]["tool"] = serde_json::json!("Internal")),
            with(&|d| d["rule"]["tool"] = serde_json::json!("internal-tools")),
            with(&|d| d["rule"]["effect"] = serde_json::json!("deny")),
            with(&|d| d["rule"]["commandPrefix"] = serde_json::json!("git push")),
            with(&|d| d["rule"]["pathPrefix"] = serde_json::json!("src/")),
            with(&|d| d["denied"] = serde_json::json!(true)),
            with(&|d| d["rule"] = Value::Null),
        ] {
            assert_eq!(other, "[s-1] permission_decided");
        }
    }

    // Scenario: El transcript dice lo que el agente dijo
    // Scenario: El pensamiento se distingue de la prosa
    // Scenario: Un evento sin contenido sigue diciendo su tipo
    #[test]
    fn the_transcript_says_what_the_agent_said_and_marks_what_it_thought() {
        let event = |update: serde_json::Value| {
            serde_json::json!({
                "sessionId": "s-1",
                "event": { "type": "agent_update", "payload": { "update": update } }
            })
        };

        // Prose reaches the line instead of the event's type name.
        let spoke = summarize_event(
            &event(serde_json::json!({
                "sessionUpdate": "agent_message_chunk",
                "content": { "text": "Voy a revisar el login" }
            })),
            Lang::Es,
            &plain(),
        )
        .expect("a line");
        assert!(
            spoke.contains("Voy a revisar el login") && !spoke.contains("agent_update"),
            "the transcript shows what was said: {spoke}"
        );

        // Thinking is separated by a WORD, so a colourless terminal still
        // tells it apart from prose.
        let thought = summarize_event(
            &event(serde_json::json!({
                "sessionUpdate": "agent_thought_chunk",
                "content": { "text": "el fallo esta en la validacion" }
            })),
            Lang::Es,
            &plain(),
        )
        .expect("a line");
        assert!(
            thought.contains("piensa:") && thought.contains("el fallo esta en la validacion"),
            "thinking is marked with a word: {thought}"
        );
        let english = summarize_event(
            &event(serde_json::json!({
                "sessionUpdate": "agent_thought_chunk",
                "content": { "text": "checking" }
            })),
            Lang::En,
            &plain(),
        )
        .expect("a line");
        assert!(
            english.contains("thinking:"),
            "and in both languages: {english}"
        );

        // A tool call says which tool and how it went.
        let tool = summarize_event(
            &event(serde_json::json!({
                "sessionUpdate": "tool_call",
                "title": "read src/lib.rs",
                "status": "completed"
            })),
            Lang::Es,
            &plain(),
        )
        .expect("a line");
        assert!(
            tool.contains("read src/lib.rs") && tool.contains("completed"),
            "a tool call says which and how: {tool}"
        );

        // An update with nothing to read invents nothing, and an event with no
        // content at all keeps the type line, which is what it is.
        let empty = summarize_event(
            &event(serde_json::json!({
                "sessionUpdate": "agent_message_chunk",
                "content": { "text": "   " }
            })),
            Lang::Es,
            &plain(),
        )
        .expect("a line");
        assert!(
            empty.contains("agent_update"),
            "an empty chunk falls back to the type rather than printing nothing: {empty}"
        );
        let plain = summarize_event(
            &serde_json::json!({ "sessionId": "s-1", "event": { "type": "checkpoint_created" } }),
            Lang::Es,
            &plain(),
        )
        .expect("a line");
        assert_eq!(plain, "[s-1] checkpoint_created");
    }
}
