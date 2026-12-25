// SPDX-License-Identifier: Apache-2.0

//! Connection handling and method dispatch for `meltemid`.
//!
//! Every connection must start with `initialize` (contract version
//! negotiation). An unsupported version is answered with application error
//! 1000 carrying both versions, and the connection is closed in an orderly
//! fashion; any other method before `initialize` is answered with 1001.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use serde_json::Value;
use tokio::sync::mpsc;

use meltemi_proto::{
    IdentityLinkParams, IdentityUnavailable, InitializeParams, InitializeResult, PROTOCOL_VERSION,
    PeerInfo, PermissionChangedParams, PermissionDecideParams, PermissionDecideResult,
    PermissionPendingResult, SessionCancelParams, StatusResult, error_codes, methods,
};

use crate::pending::PendingQueue;
use crate::rpc::{Incoming, Peer, RpcError};
use crate::session::SessionRegistry;
use crate::transport::Listener;

/// How long `shutdown` waits for agent sessions to terminate before exiting.
const SHUTDOWN_GRACE: Duration = Duration::from_secs(5);

/// Shared daemon state.
pub struct DaemonState {
    /// Daemon semantic version.
    pub version: &'static str,
    /// Start instant, for uptime reporting.
    pub started: Instant,
    /// User data directory (session logs live here).
    pub data_dir: PathBuf,
    /// User config directory (for the user-level config file).
    pub config_dir: PathBuf,
    /// Registry of active agent sessions.
    pub sessions: SessionRegistry,
    /// Shared pending-permission queue (survives reconnection, multi-client).
    pub pending: PendingQueue,
    /// Count of initialized client connections, observed by the permission
    /// wait (espera-humana D3).
    pub clients: crate::clients::ClientRegistry,
    /// Session events published for every interested connection
    /// (eventos-para-tardios).
    pub events: crate::events::EventHub,
    /// Per-tree activity and pending human-edit notes (edit-surface soft lock,
    /// gui-tauri-paridad design D4/D5).
    pub edits: Arc<crate::edits::EditHub>,
    pub(crate) delegation: crate::delegation::Delegation,
    subscription_store: tokio::sync::Mutex<()>,
    /// Signals the accept loop to begin the orderly shutdown.
    shutdown: mpsc::Sender<()>,
}

impl DaemonState {
    /// Builds shared state. `data_dir`/`config_dir` come from [`crate::paths`].
    pub fn new(data_dir: PathBuf, config_dir: PathBuf, shutdown: mpsc::Sender<()>) -> Arc<Self> {
        let events = crate::events::EventHub::default();
        Arc::new(Self {
            version: env!("CARGO_PKG_VERSION"),
            started: Instant::now(),
            data_dir,
            config_dir,
            // One hub, held by both: the registry announces on the very
            // channel every connection listens to. Two hubs would be two
            // silences (estado-en-vivo design D2).
            sessions: SessionRegistry::with_hub(events.clone()),
            pending: PendingQueue::default(),
            clients: crate::clients::ClientRegistry::default(),
            events,
            edits: Arc::default(),
            delegation: crate::delegation::Delegation::default(),
            subscription_store: tokio::sync::Mutex::new(()),
            shutdown,
        })
    }

    /// Convenience constructor for tests and tooling: data/config isolated
    /// under a temp subdirectory no earlier run has used, so a test daemon never
    /// touches the user's real data nor finds another test's
    /// ([`crate::test_state`]).
    pub fn for_test(tag: &str, shutdown: mpsc::Sender<()>) -> Arc<Self> {
        let base = crate::test_state::base(tag);
        Self::new(base.join("data"), base.join("config"), shutdown)
    }
}

/// Serves connections until `shutdown_rx` fires; then returns so the caller
/// can run the orderly cleanup.
pub async fn serve_until_shutdown(
    mut listener: Listener,
    state: Arc<DaemonState>,
    mut shutdown_rx: mpsc::Receiver<()>,
) {
    loop {
        tokio::select! {
            _ = shutdown_rx.recv() => {
                tracing::info!("shutdown requested; leaving accept loop");
                break;
            }
            accepted = listener.accept() => match accepted {
                Ok(stream) => {
                    let state = Arc::clone(&state);
                    tokio::spawn(async move {
                        handle_connection(stream, state).await;
                    });
                }
                Err(e) => {
                    tracing::error!(error = %e, "accept failed");
                }
            }
        }
    }
}

/// Affirms where every session the daemon holds stands, to one connection.
///
/// Sent on `initialize`, and again whenever this connection falls behind the
/// state channel. Both callers want exactly this and for the same reason: an
/// affirmation states the whole standing of a session, so a snapshot is a
/// repair as well as an opening (estado-en-vivo design D3, D4).
async fn push_state_snapshot(peer: &Peer, state: &Arc<DaemonState>) {
    for affirmation in state.sessions.affirmations().await {
        peer.notify(methods::SESSION_STATE, &affirmation);
    }
}

async fn handle_connection(stream: crate::transport::Stream, state: Arc<DaemonState>) {
    let (peer, mut incoming) = Peer::start(stream);
    let mut initialized = false;
    // Counts this connection as a client once it initializes; dropping the
    // guard — however the connection ends — keeps the count honest, which is
    // what the permission wait observes (espera-humana D3).
    let mut client_guard: Option<crate::clients::ClientGuard> = None;
    // Sessions this connection asked to watch (`session/watch`). Its own
    // sessions need no entry — the hub seals every event with the connection
    // that originated it (eventos-para-tardios D1).
    let mut watched: std::collections::HashSet<String> = std::collections::HashSet::new();
    // And the conversations it asked to watch (`conversation/watch`): every
    // stretch of them, those opened after it asked included.
    let mut watched_conversations: std::collections::HashSet<String> =
        std::collections::HashSet::new();
    let mut session_events = state.events.subscribe();
    // Lifecycle state, subscribed BEFORE the snapshot this connection gets on
    // `initialize`. The order is the whole trick: subscribing first means a
    // transition that happens during the snapshot arrives after it and corrects
    // it, and by the affirmation being whole rather than a difference, applying
    // it is idempotent. The other order would lose that transition
    // (estado-en-vivo design D3).
    let mut session_states = state.events.subscribe_state();

    // Forward pending-queue changes to this client as `permission/changed`,
    // so its tray reconciles to one snapshot without a round-trip. The
    // subscription only matters after `initialize`, but starting it now costs
    // nothing and avoids missing an early change.
    let mut queue_changed = state.pending.subscribe();

    loop {
        let message = tokio::select! {
            message = incoming.recv() => match message {
                Some(message) => message,
                None => break,
            },
            tick = queue_changed.recv() => {
                use tokio::sync::broadcast::error::RecvError;
                match tick {
                    // A tick (or a lag we recover from): push a fresh snapshot.
                    Ok(()) | Err(RecvError::Lagged(_)) => {
                        if initialized {
                            peer.notify(
                                methods::PERMISSION_CHANGED,
                                &PermissionChangedParams {
                                    pending: state.delegation.permission_snapshot(state.pending.snapshot().await).await,
                                },
                            );
                        }
                        continue;
                    }
                    // The queue is gone (daemon tearing down): stop forwarding.
                    Err(RecvError::Closed) => break,
                }
            }
            affirmation = session_states.recv() => {
                use tokio::sync::broadcast::error::RecvError;
                match affirmation {
                    Ok(affirmation) => {
                        if initialized {
                            peer.notify(methods::SESSION_STATE, affirmation.as_ref());
                        }
                        continue;
                    }
                    // Fell behind the bounded buffer. The client cannot know —
                    // the lag is reported on THIS side — so leaving a
                    // `tracing::warn!` here and nothing else is what the event
                    // channel does and what makes its gaps silent. State must
                    // not have silent gaps, so the whole snapshot goes again:
                    // the same call the connection makes on `initialize`, and
                    // idempotent for the same reason (design D4).
                    Err(RecvError::Lagged(missed)) => {
                        tracing::warn!(missed, "session state stream lagged; re-affirming");
                        if initialized {
                            push_state_snapshot(&peer, &state).await;
                        }
                        continue;
                    }
                    Err(RecvError::Closed) => break,
                }
            }
            event = session_events.recv() => {
                use tokio::sync::broadcast::error::RecvError;
                match event {
                    Ok(envelope) => {
                        if initialized
                            && crate::events::delivers(
                                &envelope,
                                peer.connection_id(),
                                &watched,
                                &watched_conversations,
                            )
                        {
                            peer.notify(methods::SESSION_EVENT, envelope.params.as_ref());
                        }
                        continue;
                    }
                    // Fell behind the bounded buffer: events were missed. The
                    // complete, paginated source is `session/log` (D4); say so
                    // once rather than pretend the stream was whole.
                    Err(RecvError::Lagged(missed)) => {
                        tracing::warn!(missed, "session event stream lagged; read session/log");
                        continue;
                    }
                    Err(RecvError::Closed) => break,
                }
            }
        };
        match message {
            Incoming::Request { id, method, params } => {
                if method == methods::INITIALIZE {
                    match handle_initialize(&params, &state) {
                        Ok(result) => {
                            initialized = true;
                            if client_guard.is_none() {
                                // By the name it gave: the log says which
                                // client declared what only a person can ask.
                                let name = params
                                    .pointer("/client/name")
                                    .and_then(Value::as_str)
                                    .unwrap_or_default();
                                client_guard =
                                    Some(state.clients.register_as(peer.connection_id(), name));
                            }
                            peer.respond(id, Ok(result));
                            // Where every session stands, before any transition
                            // reaches this connection. A client that had to ask
                            // for this would be a client that shows nothing
                            // until it does (design D3).
                            push_state_snapshot(&peer, &state).await;
                        }
                        Err(err) => {
                            let close = err.code == error_codes::PROTOCOL_VERSION_UNSUPPORTED;
                            peer.respond(id, Err(err));
                            if close {
                                // Orderly close: flush the error response, then
                                // drop the write half so the client sees EOF.
                                peer.close();
                                break;
                            }
                        }
                    }
                    continue;
                }
                if !initialized && method == meltemi_proto::agent_methods::LEAD_TOOL {
                    // The private stdio helper has a scoped session capability.
                    // It must stay outside the set of human approval clients.
                    let result = crate::delegation::tool(params, &state, &peer).await;
                    peer.respond(id, result);
                    continue;
                }
                if !initialized {
                    peer.respond(
                        id,
                        Err(RpcError::application(
                            error_codes::NOT_INITIALIZED,
                            "not initialized",
                            "not_initialized",
                            format!("`{method}` was called before a successful `initialize`"),
                            Some(
                                "Send `initialize` as the first request of the connection.".into(),
                            ),
                        )),
                    );
                    continue;
                }
                // `session/watch` is the one method whose state is the
                // CONNECTION's, not the daemon's, so it is answered here
                // rather than in the shared dispatcher (eventos-para-tardios).
                if method == methods::SESSION_WATCH {
                    peer.respond(id, watch_session(params, &mut watched));
                    continue;
                }
                if method == methods::CONVERSATION_WATCH {
                    let answer =
                        crate::conversation::watch(params, &state, &mut watched_conversations)
                            .await;
                    peer.respond(id, answer);
                    continue;
                }
                let state = Arc::clone(&state);
                let peer_for_task = peer.clone();
                tokio::spawn(async move {
                    let result = dispatch_request(&method, params, &state, &peer_for_task).await;
                    peer_for_task.respond(id, result);
                });
            }
            Incoming::Notification { method, params } => {
                if initialized {
                    dispatch_notification(&method, params, &state).await;
                } else {
                    tracing::warn!(method, "notification before initialize; ignored");
                }
            }
        }
    }
    tracing::debug!("connection closed");
}

/// `session/watch`: declare (or drop) this connection's interest in a
/// session's live event stream. Watching an unknown or finished session is not
/// an error — the client may be reconnecting around a session that just ended,
/// and a refusal would say nothing it cannot read from `session/list`.
fn watch_session(
    params: Value,
    watched: &mut std::collections::HashSet<String>,
) -> Result<Value, RpcError> {
    let params: meltemi_proto::SessionWatchParams = serde_json::from_value(params)
        .map_err(|e| RpcError::invalid_params(format!("session/watch: {e}")))?;
    if params.watch {
        watched.insert(params.session_id.clone());
    } else {
        watched.remove(&params.session_id);
    }
    Ok(serde_json::to_value(meltemi_proto::SessionWatchResult {
        session_id: params.session_id,
        watching: params.watch,
    })
    .expect("SessionWatchResult serializes"))
}

fn handle_initialize(params: &Value, state: &DaemonState) -> Result<Value, RpcError> {
    let params: InitializeParams = serde_json::from_value(params.clone())
        .map_err(|e| RpcError::invalid_params(format!("initialize: {e}")))?;
    if params.protocol_version != PROTOCOL_VERSION {
        return Err(RpcError::application(
            error_codes::PROTOCOL_VERSION_UNSUPPORTED,
            "unsupported protocol version",
            "protocol_version_unsupported",
            format!(
                "client declared protocol version {}; this daemon supports [{}]",
                params.protocol_version, PROTOCOL_VERSION
            ),
            Some(format!(
                "Use a client that speaks protocol version {PROTOCOL_VERSION}."
            )),
        ));
    }
    tracing::info!(
        client = %params.client.name,
        client_version = %params.client.version,
        "client initialized"
    );
    let result = InitializeResult {
        protocol_version: PROTOCOL_VERSION,
        daemon: PeerInfo {
            name: "meltemid".into(),
            version: state.version.into(),
        },
    };
    Ok(serde_json::to_value(result).expect("InitializeResult serializes"))
}

async fn dispatch_request(
    method: &str,
    params: Value,
    state: &Arc<DaemonState>,
    peer: &Peer,
) -> Result<Value, RpcError> {
    match method {
        methods::STATUS => handle_status(state).await,
        methods::SHUTDOWN => handle_shutdown(state).await,
        methods::PROPOSE => crate::propose::handle_propose(params, state, peer).await,
        methods::FLEET_LIST => crate::fleet::handle_fleet_list(params, state),
        methods::CONTEXT_PROJECT => handle_context_project(params, state).await,
        methods::HARNESS_EFFECTIVE => crate::harness::handle_harness_effective(params, state),
        methods::SESSION_LIST => handle_session_list(params, state).await,
        methods::SESSION_LOG => handle_session_log(params, state).await,
        methods::CONVERSATION_LIST => crate::conversation::handle_list(params, state).await,
        methods::CONVERSATION_LOG => crate::conversation::handle_log(params, state),
        methods::CONVERSATION_HANDOFF_REPORT => {
            crate::conversation::handle_handoff_report(params, state)
        }
        methods::SESSION_CHANGES => crate::session_changes::handle_changes(params, state).await,
        methods::SESSION_DIFF => crate::session_changes::handle_diff(params, state).await,
        methods::SESSION_DIRECT => handle_session_direct(params, state, peer).await,
        methods::SESSION_SET_CONFIG_OPTION => handle_session_set_config_option(params, state).await,
        methods::SESSION_SET_AUTONOMY => handle_session_set_autonomy(params, state, peer).await,
        methods::PERMISSION_RULES => handle_permission_rules(params, state).await,
        methods::PERMISSION_FORGET => handle_permission_forget(params, state).await,
        methods::PERMISSION_PROJECT_RULES => handle_project_rules(params, state),
        methods::PERMISSION_ACCEPT_RULES => handle_accept_rules(params, state).await,
        methods::FORGE_PROFILES => {
            let root = params
                .get("projectRoot")
                .and_then(Value::as_str)
                .map(std::path::Path::new)
                .filter(|p| p.is_absolute() && p.is_dir())
                .ok_or_else(|| {
                    RpcError::invalid_params("expected an existing absolute projectRoot")
                })?;
            serde_json::to_value(
                crate::forge::profiles(root)
                    .await
                    .map_err(RpcError::internal)?,
            )
            .map_err(RpcError::internal)
        }
        methods::FORGE_SESSION | methods::FORGE_CAPTURE | methods::FORGE_DRAWING => {
            let field = |name| {
                params
                    .get(name)
                    .and_then(Value::as_str)
                    .filter(|s| !s.is_empty())
                    .ok_or_else(|| RpcError::invalid_params(format!("missing {name}")))
            };
            let id = field("sessionId")?;
            if !is_safe_session_id(id) {
                return Err(RpcError::invalid_params("invalid session id"));
            }
            let record = find_session_record(
                &state.data_dir,
                params.get("projectRoot").and_then(Value::as_str),
                id,
            )
            .ok_or_else(|| not_directable(id, "unknown IDE session".into()))?;
            let root = std::path::Path::new(&record.project_root);
            if !crate::forge::marker(&state.data_dir, &crate::worktrees::log_key(root), id)
                .try_exists()
                .map_err(RpcError::internal)?
            {
                return if method == methods::FORGE_SESSION {
                    if state.sessions.is_running(id).await {
                        Ok(Value::Null)
                    } else {
                        crate::forge::observe(&record)
                            .await
                            .map_err(RpcError::internal)
                    }
                } else {
                    Err(RpcError::invalid_params("session has no Forge profile"))
                };
            }
            match method {
                methods::FORGE_CAPTURE => {
                    crate::forge::capture(
                        root,
                        id,
                        field("phase")?,
                        field("path")?,
                        field("diagram")?,
                        params
                            .get("revision")
                            .map(|v| {
                                v.as_u64().ok_or_else(|| {
                                    RpcError::invalid_params("expected numeric revision")
                                })
                            })
                            .transpose()?,
                    )
                    .await
                }
                methods::FORGE_DRAWING => crate::forge::drawing(root, id, field("phase")?).await,
                _ => crate::forge::session(root, id).await,
            }
            .map_err(RpcError::internal)
        }
        methods::SESSION_START => {
            crate::free_session::handle_session_start(params, state, peer, false).await
        }
        methods::LEAD_START => {
            crate::free_session::handle_session_start(params, state, peer, true).await
        }
        methods::LEAD_LIST => Ok(crate::delegation::list(state).await),
        methods::LEAD_STATUS => crate::delegation::status(params, state).await,
        methods::LEAD_STOP => crate::delegation::stop(params, state).await,
        methods::REPO_MAP => handle_repo_map(params).await,
        methods::SDD_EXPLORE => crate::sdd_flow::handle_explore(params, state, peer).await,
        methods::SDD_CONSTITUTION => {
            crate::sdd_flow::handle_constitution(params, state, peer).await
        }
        methods::SDD_PROPOSE => crate::sdd_flow::handle_propose(params, state, peer).await,
        methods::SDD_PLAN => crate::sdd_flow::handle_plan(params, state, peer).await,
        methods::SDD_GATE => crate::sdd_flow::handle_gate(params, state, peer).await,
        methods::SDD_REVIEW => crate::review::handle_review(params, state).await,
        methods::SDD_REVIEW_DECIDE => {
            crate::review::handle_review_decide(params, state, peer).await
        }
        methods::PERMISSION_PENDING => handle_permission_pending(state).await,
        methods::PERMISSION_DECIDE => handle_permission_decide(params, state).await,
        methods::WORKTREE_ASSIGN => handle_worktree_assign(params).await,
        methods::WORKTREE_LIST => handle_worktree_list(params).await,
        methods::WORKTREE_REMOVE => handle_worktree_remove(params).await,
        methods::WORKTREE_DIFF => handle_worktree_diff(params, state).await,
        methods::WORKTREE_MERGE_FILE => handle_worktree_merge_file(params).await,
        methods::WORKTREE_APPLY_EDIT => handle_worktree_apply_edit(params, state).await,
        methods::WORKTREE_DISPATCH => handle_worktree_dispatch(params, state, peer).await,
        methods::WORKTREE_SETUP => crate::worktree_setup::request(params, &state.config_dir),
        methods::CHECKPOINT_CREATE => handle_checkpoint_create(params).await,
        methods::CHECKPOINT_LIST => handle_checkpoint_list(params).await,
        methods::CHECKPOINT_REVERT => handle_checkpoint_revert(params).await,
        methods::CHECKPOINT_RECORD_OP => handle_checkpoint_record_op(params).await,
        methods::COMMIT_TASK => handle_commit_task(params).await,
        methods::SDD_VERIFY => handle_sdd_verify(params).await,
        methods::SDD_VERIFY_MARK => handle_sdd_verify_mark(params).await,
        methods::SDD_ARCHIVE => handle_sdd_archive(params).await,
        methods::SDD_IMPLEMENT => handle_sdd_implement(params, state, peer).await,
        methods::CHANGE_LIST => crate::navigate::handle_change_list(params).await,
        methods::CHANGE_SHOW => crate::navigate::handle_change_show(params).await,
        methods::CHANGE_WORKSPACE => handle_change_workspace(params).await,
        methods::CHANGE_LAND => handle_change_land(params).await,
        methods::SPEC_LIST => crate::navigate::handle_spec_list(params).await,
        methods::SPEC_SHOW => crate::navigate::handle_spec_show(params).await,
        methods::SDD_VALIDATE => crate::navigate::handle_sdd_validate(params).await,
        methods::PROJECT_LIST => crate::projects::handle_project_list(params, state).await,
        methods::PROJECT_REGISTER => crate::projects::handle_project_register(params, state).await,
        methods::SUBSCRIPTION_LINK => handle_subscription_link(params, state).await,
        methods::SUBSCRIPTION_UNLINK => handle_subscription_unlink(params, state).await,
        methods::SUBSCRIPTION_RENAME => handle_subscription_rename(params, state).await,
        methods::PROJECT_FORGET => crate::projects::handle_project_forget(params, state).await,
        methods::ANALYTICS_USAGE => crate::analytics::handle_analytics_usage(params, state),
        methods::IDENTITY_STATUS => handle_identity_status(state).await,
        methods::IDENTITY_LINK => handle_identity_link(params, state).await,
        other => Err(RpcError::method_not_found(other)),
    }
}

/// Default `session/log` page size when the client gives no limit.
const SESSION_LOG_PAGE: usize = 200;

/// `identity/status`: who the user is on their own mesh, and which of their
/// machines are there (identidad-propia design D1, D2).
///
/// Never an error: the three ways identity cannot be read come back as an answer
/// with a reason and a remedy, because a user who never wanted identity is not in
/// a broken state (design D5).
async fn handle_identity_status(state: &Arc<DaemonState>) -> Result<Value, RpcError> {
    // No project root, deliberately: identity is of the person and the machine,
    // and a versioned file must not decide it (design D5).
    let config = crate::config::Config::load(&state.config_dir, None);
    let result = crate::identity::status(&config).await;
    Ok(serde_json::to_value(result).expect("IdentityStatusResult serializes"))
}

/// `identity/link`: the gesture that links THIS machine, composed and handed
/// back as text (design D3).
///
/// The daemon never runs it. A daemon that executed a login would be a daemon
/// holding somebody's session, and §2 does not allow that even for the user's own
/// mesh.
async fn handle_identity_link(params: Value, state: &Arc<DaemonState>) -> Result<Value, RpcError> {
    // Every field is optional, so a client that sends no params at all is asking
    // the ordinary question.
    let params: IdentityLinkParams = if params.is_null() {
        IdentityLinkParams::default()
    } else {
        serde_json::from_value(params)
            .map_err(|e| RpcError::invalid_params(format!("identity/link: {e}")))?
    };
    let config = crate::config::Config::load(&state.config_dir, None);
    let this_machine = meltemi_client::notices::machine_name();
    match crate::identity::link(&config, &params, &this_machine) {
        Ok(result) => Ok(serde_json::to_value(result).expect("IdentityLinkResult serializes")),
        Err((reason, remedy)) => {
            // The `kind` is a literal at the site of the refusal, not a table:
            // one place to read, and nothing to keep in sync.
            let reason = match reason {
                IdentityUnavailable::NotConfigured => "not_configured",
                IdentityUnavailable::ClientMissing => "client_missing",
                IdentityUnavailable::NotLinked => "not_linked",
            };
            Err(RpcError::application(
                error_codes::IDENTITY_UNAVAILABLE,
                "identity is unavailable",
                "identity_unavailable",
                format!("identity/link cannot be composed: {reason}"),
                Some(remedy),
            ))
        }
    }
}

/// `repo/map`: the repository tree honoring nested gitignore, with sizes and a
/// declared truncation budget (gestion-contexto-repo).
async fn handle_repo_map(params: Value) -> Result<Value, RpcError> {
    use meltemi_proto::RepoMapParams;
    let params: RepoMapParams = serde_json::from_value(params)
        .map_err(|e| RpcError::invalid_params(format!("repo/map: {e}")))?;
    let root = std::path::PathBuf::from(&params.project_root);
    if !root.is_dir() {
        return Err(RpcError::application(
            error_codes::PROJECT_ROOT_INVALID,
            "invalid project root",
            "project_root_invalid",
            format!("`{}` is not an existing directory", root.display()),
            Some("Pass the absolute path to an existing repository root.".into()),
        ));
    }
    let result = crate::repo_map::build_map(&root, params.depth, params.limit);
    Ok(serde_json::to_value(result).expect("RepoMapResult serializes"))
}

/// Validates and returns a project root that must be an existing git repo,
/// refusing with honest degradation (4000) otherwise (orquestacion-worktrees).
fn require_git_root(project_root: &str) -> Result<PathBuf, RpcError> {
    let root = PathBuf::from(project_root);
    if !root.is_dir() {
        return Err(RpcError::application(
            error_codes::PROJECT_ROOT_INVALID,
            "invalid project root",
            "project_root_invalid",
            format!("`{}` is not an existing directory", root.display()),
            Some("Pass the absolute path to an existing repository root.".into()),
        ));
    }
    if !crate::git::is_repo(&root) {
        return Err(RpcError::application(
            error_codes::WORKTREE_UNAVAILABLE,
            "worktree orchestration unavailable",
            "worktree_unavailable",
            format!("`{}` is not a git repository", root.display()),
            Some(
                "Run `git init` (or open an existing repository) to orchestrate worktrees; \
                 simple sessions still run without isolation."
                    .into(),
            ),
        ));
    }
    Ok(root)
}

/// `change/workspace`: the change's workshop — its branch and managed worktree
/// (rama-por-change D2–D4). "Give me", not "create": idempotent by default
/// with the re-encounter declared; `branch` mounts a chosen branch (naming it
/// is consent), `unique` mints a suffixed workshop that never re-encounters.
async fn handle_change_workspace(params: Value) -> Result<Value, RpcError> {
    use meltemi_proto::{ChangeWorkspaceParams, ChangeWorkspaceResult};

    let params: ChangeWorkspaceParams = serde_json::from_value(params)
        .map_err(|e| RpcError::invalid_params(format!("change/workspace: {e}")))?;
    let root = require_git_root(&params.project_root)?;
    let workspace = crate::worktrees::workspace(
        &root,
        &params.change,
        params.branch.as_deref(),
        params.unique,
    )
    .map_err(|e| {
        RpcError::application(
            error_codes::WORKTREE_REFUSED,
            "workshop refused",
            "worktree_refused",
            e,
            Some(
                "Name the branch explicitly to consent to it, or ask for a unique workshop.".into(),
            ),
        )
    })?;
    let result = ChangeWorkspaceResult {
        change: params.change,
        branch: workspace.worktree.branch,
        path: workspace.worktree.path,
        reencountered: workspace.reencountered,
        base_branch: workspace.base_branch,
    };
    Ok(serde_json::to_value(result).expect("ChangeWorkspaceResult serializes"))
}

/// `change/land`: land the workshop branch on the default branch
/// (rama-por-change D5). Without `confirm`, the preview — which commits would
/// land, which files they touch; with it, the `--no-ff` merge. Conflicts are
/// aborted and refused, never resolved.
async fn handle_change_land(params: Value) -> Result<Value, RpcError> {
    use meltemi_proto::{ChangeLandParams, ChangeLandResult, LandCommit};

    let params: ChangeLandParams = serde_json::from_value(params)
        .map_err(|e| RpcError::invalid_params(format!("change/land: {e}")))?;
    let root = require_git_root(&params.project_root)?;
    let landing = crate::worktrees::land(
        &root,
        &params.change,
        params.branch.as_deref(),
        params.confirm,
    )
    .map_err(|e| {
        RpcError::application(
            error_codes::WORKTREE_REFUSED,
            "landing refused",
            "worktree_refused",
            e,
            Some("The remedy is in the diagnostic; conflicts resolve in your git.".into()),
        )
    })?;
    let result = ChangeLandResult {
        change: params.change,
        branch: landing.branch,
        base_branch: landing.base_branch,
        commits: landing
            .commits
            .into_iter()
            .map(|c| LandCommit {
                sha: c.sha,
                title: c.title,
            })
            .collect(),
        files: landing.files,
        landed: landing.landed,
        merge_sha: landing.merge_sha,
    };
    Ok(serde_json::to_value(result).expect("ChangeLandResult serializes"))
}

/// Maps a domain worktree to the wire type, flagging competitors: a worktree
/// races when the daemon manages more than one for the same `(change, task)`.
fn to_proto_worktrees(
    managed: Vec<crate::worktrees::ManagedWorktree>,
) -> Vec<meltemi_proto::Worktree> {
    use std::collections::HashMap;
    let mut counts: HashMap<(String, String), usize> = HashMap::new();
    for w in &managed {
        *counts
            .entry((w.change.clone(), w.task.clone()))
            .or_default() += 1;
    }
    managed
        .into_iter()
        .map(|w| {
            let competitor = counts
                .get(&(w.change.clone(), w.task.clone()))
                .copied()
                .unwrap_or(0)
                > 1;
            meltemi_proto::Worktree {
                change: w.change,
                task: w.task,
                agent: w.agent,
                path: w.path,
                branch: w.branch,
                base_rev: w.base_rev,
                competitor,
            }
        })
        .collect()
}

/// `worktree/assign`: plan the N×M assignment (parallel where declared files
/// don't overlap, serialized where they do) and create one isolated worktree
/// per agent per task from a common fixed base (orquestacion-worktrees D4/D6).
async fn handle_worktree_assign(params: Value) -> Result<Value, RpcError> {
    use meltemi_proto::{WorktreeAssignParams, WorktreeAssignResult, WorktreeBatch};

    let params: WorktreeAssignParams = serde_json::from_value(params)
        .map_err(|e| RpcError::invalid_params(format!("worktree/assign: {e}")))?;
    let root = require_git_root(&params.project_root)?;

    // The common base is fixed for the whole assignment (no drift mid-race).
    let base = crate::git::head_rev(&root).ok_or_else(|| {
        RpcError::application(
            error_codes::WORKTREE_UNAVAILABLE,
            "worktree orchestration unavailable",
            "worktree_unavailable",
            "the repository has no commit to branch worktrees from",
            Some("Make an initial commit, then assign worktrees.".into()),
        )
    })?;

    // Serialize tasks whose declared files overlap; races stay parallel.
    let task_files: Vec<crate::worktrees::TaskFiles> = params
        .tasks
        .iter()
        .map(|t| crate::worktrees::TaskFiles {
            task: t.task.clone(),
            files: t.files.clone(),
        })
        .collect();
    let batches = crate::worktrees::assignment_plan(&task_files)
        .into_iter()
        .map(|b| WorktreeBatch {
            tasks: b.tasks,
            serialized_reason: b.serialized_reason,
        })
        .collect();

    // One worktree per agent per task, all from the same base.
    let mut managed = Vec::new();
    for task in &params.tasks {
        for agent in &task.agents {
            let wt = crate::worktrees::create(&root, &task.change, &task.task, agent, &base)
                .map_err(|e| {
                    RpcError::application(
                        error_codes::WORKTREE_UNAVAILABLE,
                        "could not create worktree",
                        "worktree_unavailable",
                        e,
                        Some("Check the git version and that the base revision exists.".into()),
                    )
                })?;
            managed.push(wt);
        }
    }

    let result = WorktreeAssignResult {
        base_rev: base,
        batches,
        worktrees: to_proto_worktrees(managed),
    };
    Ok(serde_json::to_value(result).expect("WorktreeAssignResult serializes"))
}

/// `worktree/list`: the worktrees the daemon manages for a project — its own
/// registry only, never worktrees it did not create.
async fn handle_worktree_list(params: Value) -> Result<Value, RpcError> {
    use meltemi_proto::{WorktreeListParams, WorktreeListResult};

    let params: WorktreeListParams = serde_json::from_value(params)
        .map_err(|e| RpcError::invalid_params(format!("worktree/list: {e}")))?;
    let root = PathBuf::from(&params.project_root);
    if !root.is_dir() {
        return Err(RpcError::application(
            error_codes::PROJECT_ROOT_INVALID,
            "invalid project root",
            "project_root_invalid",
            format!("`{}` is not an existing directory", root.display()),
            Some("Pass the absolute path to an existing repository root.".into()),
        ));
    }
    let result = WorktreeListResult {
        worktrees: to_proto_worktrees(crate::worktrees::list(&root)),
    };
    Ok(serde_json::to_value(result).expect("WorktreeListResult serializes"))
}

/// `worktree/remove`: safe cleanup of a managed worktree. Refuses a worktree
/// the daemon did not create, and a dirty one unless `force` confirms it.
async fn handle_worktree_remove(params: Value) -> Result<Value, RpcError> {
    use meltemi_proto::{WorktreeRemoveParams, WorktreeRemoveResult};

    let params: WorktreeRemoveParams = serde_json::from_value(params)
        .map_err(|e| RpcError::invalid_params(format!("worktree/remove: {e}")))?;
    let root = PathBuf::from(&params.project_root);
    let path = PathBuf::from(&params.path);
    crate::worktrees::remove(&root, &path, params.force).map_err(|e| {
        RpcError::application(
            error_codes::WORKTREE_REFUSED,
            "worktree removal refused",
            "worktree_refused",
            e,
            Some("Confirm removal of a worktree with uncommitted changes (force).".into()),
        )
    })?;
    Ok(serde_json::to_value(WorktreeRemoveResult { removed: true })
        .expect("WorktreeRemoveResult serializes"))
}

/// `worktree/diff`: every competitor of a task as a diff against the common
/// base — the side-by-side input to assisted merge (orquestacion-worktrees D5)
/// — now with each lane's own base, its commit state and the provenance of the
/// last turn dispatched over it (tablero-de-carrera design D1/D2).
///
/// The provenance is a read-only aggregation of state the daemon already
/// persists (the precedent is `navigate.rs`): the session index is joined to
/// the worktree registry by exact path equality, because both strings are
/// written by this daemon from the same value. The incoming root is
/// canonicalized on the way to the project key — `paths::project_key` does
/// that — and the STORED paths are never re-canonicalized, which is the
/// lesson the multiproject work paid for.
async fn handle_worktree_diff(params: Value, state: &Arc<DaemonState>) -> Result<Value, RpcError> {
    use meltemi_proto::{WorktreeCompetitorDiff, WorktreeDiffParams, WorktreeDiffResult};
    use std::collections::HashMap;

    let params: WorktreeDiffParams = serde_json::from_value(params)
        .map_err(|e| RpcError::invalid_params(format!("worktree/diff: {e}")))?;
    let root = require_git_root(&params.project_root)?;

    let competitors = crate::worktrees::competitors(&root, &params.change, &params.task);
    let base_rev = competitors
        .first()
        .map(|w| w.base_rev.clone())
        .unwrap_or_default();

    // The most recent session record per lane. `records_for_project` answers
    // most recent first, so the first record seen for a tree is the last turn
    // that ran there.
    let key = crate::paths::project_key(&root);
    let mut last_turn: HashMap<String, crate::session_index::SessionRecord> = HashMap::new();
    for record in crate::session_index::records_for_project(&state.data_dir, &key) {
        last_turn
            .entry(record.project_root.clone())
            .or_insert(record);
    }

    let competitors = competitors
        .into_iter()
        .map(|w| {
            let path = PathBuf::from(&w.path);
            // The lane's commit state is a fact about the tree, not about a
            // dispatch: a lane committed by hand counts too. Its head differing
            // from its own fixed base is what "committed" means here.
            let head = crate::git::head_rev(&path);
            let committed = head.as_deref().is_some_and(|head| head != w.base_rev);
            // A lane with no dispatch on record states nothing about who ran
            // it, rather than borrowing another lane's provenance.
            let turn = last_turn.get(&w.path);
            WorktreeCompetitorDiff {
                agent: w.agent,
                changed_files: crate::git::changed_files(&path, &w.base_rev),
                diff: crate::git::diff_against(&path, &w.base_rev),
                path: w.path,
                source: turn.and_then(|r| r.source),
                profile: turn.and_then(|r| r.profile.clone()),
                level: turn.map(|r| r.level),
                session_id: turn.map(|r| r.session_id.clone()),
                committed: Some(committed),
                sha: head.filter(|_| committed),
                // Each lane keeps ITS base. Two lanes of one task normally
                // share it; when an assignment was replayed against a moved
                // HEAD they do not, and folding them into one would misname
                // what every diff on the board is taken against.
                base_rev: Some(w.base_rev),
            }
        })
        .collect();
    let result = WorktreeDiffResult {
        base_rev,
        competitors,
    };
    Ok(serde_json::to_value(result).expect("WorktreeDiffResult serializes"))
}

/// `worktree/merge-file`: apply one file from a source worktree into a target
/// worktree. Nothing is applied without explicit confirmation — every
/// application is a human decision (orquestacion-worktrees D5).
async fn handle_worktree_merge_file(params: Value) -> Result<Value, RpcError> {
    use meltemi_proto::{WorktreeMergeFileParams, WorktreeMergeFileResult};

    let params: WorktreeMergeFileParams = serde_json::from_value(params)
        .map_err(|e| RpcError::invalid_params(format!("worktree/merge-file: {e}")))?;
    if !params.confirm {
        return Err(RpcError::application(
            error_codes::WORKTREE_REFUSED,
            "confirmation required",
            "worktree_refused",
            format!("applying `{}` is an explicit decision", params.file),
            Some("Set confirm to apply the file into the chosen base worktree.".into()),
        ));
    }
    let root = PathBuf::from(&params.project_root);
    crate::worktrees::apply_file(
        &root,
        &PathBuf::from(&params.target),
        &PathBuf::from(&params.source),
        &params.file,
    )
    .map_err(|e| {
        RpcError::application(
            error_codes::WORKTREE_REFUSED,
            "file application refused",
            "worktree_refused",
            e,
            Some(
                "Both worktrees must be managed by Meltemi; the file must live inside the source."
                    .into(),
            ),
        )
    })?;
    Ok(
        serde_json::to_value(WorktreeMergeFileResult { applied: true })
            .expect("WorktreeMergeFileResult serializes"),
    )
}

/// `worktree/dispatch`: run one competitor's turn over its assignment worktree
/// with that competitor's own resolved binary and auth context (flota-
/// multiproveedor). Composes checkpoint → turn → per-task commit, and **never**
/// ticks `tasks.md` — a competitor does not own the task; the human decides via
/// assisted merge.
async fn handle_worktree_dispatch(
    params: Value,
    state: &Arc<DaemonState>,
    peer: &Peer,
) -> Result<Value, RpcError> {
    let params = serde_json::from_value(params)
        .map_err(|e| RpcError::invalid_params(format!("worktree/dispatch: {e}")))?;
    dispatch_worktree(params, state, peer, None).await
}

pub(crate) async fn dispatch_worktree(
    params: meltemi_proto::WorktreeDispatchParams,
    state: &Arc<DaemonState>,
    peer: &Peer,
    assignment: Option<&crate::delegation::Assignment>,
) -> Result<Value, RpcError> {
    use meltemi_proto::{DispatchResolution, SessionEventKind, WorktreeDispatchResult};

    // A session that is born of another does not start in `full`, and neither
    // does a lane: a person asks it of a session that is already theirs.
    if params
        .mode
        .is_some_and(meltemi_proto::AutonomyMode::needs_declaration)
    {
        return Err(RpcError::invalid_params(
            "worktree/dispatch: `full` is asked of a live session, with its declaration; \
             a dispatch does not start in it",
        ));
    }
    let root = require_git_root(&params.project_root)?;
    let mode = assignment.and(params.mode);

    let config = crate::config::Config::load(&state.config_dir, Some(&root));
    for d in &config.fleet_diagnostics {
        tracing::warn!(diagnostic = %d, "fleet profile hygiene");
    }
    let path_var = std::env::var_os("PATH").unwrap_or_default();
    let bundled = crate::fleet::bundled_dir();
    let resolved =
        crate::levels::resolve_fleet_agent(&config, &params.agent, &path_var, bundled.as_deref())?;
    let (agent_command, level) = match &resolved.launch {
        crate::levels::Launch::Acp { argv, level } => (argv.clone(), *level),
        crate::levels::Launch::Headless { level, .. }
        | crate::levels::Launch::Artifacts { level } => {
            return Err(RpcError::application(
                error_codes::AGENT_COMMAND_NOT_CONFIGURED,
                "level not pilotable by dispatch",
                "level_not_pilotable",
                format!("the resolved agent is level {level}; dispatch needs an ACP agent"),
                Some("Select a level 1/2 agent to dispatch.".into()),
            ));
        }
    };
    // The levers, routed BEFORE the worktree exists, the way the free session
    // routes its own: by flag into the environment its adapter reads, by the
    // agent's announcement before the first prompt, or refused (2006) here
    // (modelo-por-opcion-anunciada D4, D5). The contract has carried a model and
    // an effort for this verb all along; what the caller declares overrides the
    // profile's default, and a profile that declares none imposes none.
    let mut resolved =
        resolved.with_session_levers(params.model.as_deref(), params.effort.as_deref());
    let announced_levers = crate::levels::route_levers(&mut resolved, &agent_command)?;

    // The common base is fixed by the assignment; create/reuse the worktree.
    let base = assignment
        .map(|worker| worker.base.clone())
        .or_else(|| crate::git::head_rev(&root))
        .ok_or_else(|| {
            RpcError::application(
                error_codes::WORKTREE_UNAVAILABLE,
                "the repository has no commit to dispatch from",
                "worktree_unavailable",
                "make an initial commit before dispatching",
                Some("Commit something first.".into()),
            )
        })?;
    let wt = crate::worktrees::create(&root, &params.change, &params.task, &params.agent, &base)
        .map_err(|e| {
            RpcError::application(
                error_codes::WORKTREE_UNAVAILABLE,
                "could not create the dispatch worktree",
                "worktree_unavailable",
                e,
                Some("Check the git version and the base revision.".into()),
            )
        })?;
    let worktree = PathBuf::from(&wt.path);

    // Session setup mirroring implement, but for a single competitor turn.
    let session_id = uuid::Uuid::new_v4().to_string();
    let reg = state
        .sessions
        .register(
            &session_id,
            agent_command.clone(),
            root.display().to_string(),
        )
        .await;
    let project_key = crate::paths::project_key(&root);
    // The project registry is fed by real use only (multiproyecto D3).
    crate::projects::touch(&state.data_dir, &root);
    let mut log =
        crate::session_log::SessionLog::create(&state.data_dir, &project_key, &session_id)
            .map_err(RpcError::internal)?
            .streaming(state.events.clone(), peer.connection_id(), &session_id);
    let _ = log.append(SessionEventKind::SessionStarted {
        resumed_from: None,
        mode,
        session_id: session_id.clone(),
        agent_command: agent_command.clone(),
        project_root: worktree.display().to_string(),
        title: None,
        // The first stretch of a conversation of its own (conversacion-que-continua D2).
        stretch: meltemi_proto::Stretch::first(&session_id),
    });
    let _ = log.append(SessionEventKind::AgentResolved {
        // Only what travelled by flag (modelo-por-opcion-anunciada D6).
        model: resolved.model.clone(),
        effort: resolved.effort.clone(),
        binary: agent_command.first().cloned().unwrap_or_default(),
        source: resolved.source,
        profile: resolved.profile.clone(),
        agent_id: resolved.agent_id.clone(),
        level,
    });
    let log = std::sync::Arc::new(tokio::sync::Mutex::new(log));
    let rules = crate::permissions::load_rules(&state.config_dir, Some(&root));

    // The start record, so a dispatch is a first-class session in the index
    // rather than something only reconstructable from its log — reconstruction
    // cannot know the level and would list every competitor's turn at 1
    // (tablero-de-carrera design D2). The end record below completes it, and a
    // crash mid-turn correctly leaves it interrupted.
    let started_at = crate::clock::now_rfc3339();
    let dispatch_record = |ended_at: Option<String>,
                           final_status: Option<meltemi_proto::TurnStatus>,
                           agent_session_id: Option<String>,
                           supports_load: bool,
                           model: Option<String>,
                           effort: Option<String>| {
        crate::session_index::SessionRecord {
            session_id: session_id.clone(),
            agent_command: agent_command.clone(),
            // The lane, not the repository: this is the tree the turn ran in,
            // and it is the key the board joins a lane to its session by.
            project_root: worktree.display().to_string(),
            level,
            started_at: started_at.clone(),
            ended_at,
            final_status,
            agent_session_id,
            supports_load,
            resumed_from: None,
            agent_id: resolved.agent_id.clone(),
            profile: resolved.profile.clone(),
            mode,
            model,
            effort,
            source: Some(resolved.source),
            title: None,
            stretch: crate::session_index::StretchFacts::first(&session_id),
        }
    };
    let _ = crate::session_index::append(
        &state.data_dir,
        &project_key,
        &dispatch_record(
            None,
            None,
            None,
            false,
            resolved.model.clone(),
            resolved.effort.clone(),
        ),
    );

    // The prompt points the agent at a per-task artifact so its work is
    // committable; the task description (best-effort) titles the commit.
    let description = std::fs::read_to_string(
        root.join(".meltemi")
            .join("changes")
            .join(&params.change)
            .join("tasks.md"),
    )
    .ok()
    .and_then(|md| {
        crate::implement::parse_tasks(&md)
            .into_iter()
            .find(|t| t.id == params.task)
            .map(|t| t.description)
    })
    .unwrap_or_else(|| format!("task {}", params.task));
    let artifact = worktree.join(format!("task-{}.md", params.task.replace('.', "-")));
    let mut prompt = assignment.map_or_else(
        || format!(
            "Implement task {} of change {} ({}): {}\nPROPOSAL_PATH: {}",
            params.task, params.change, params.agent, description, artifact.display()
        ),
        |work| format!(
            "A Meltemi Lead Agent delegated this task. Stay in this worktree. The human decides permissions. \
             Summarize what you changed, verification and any blockers in your final response.\n\n{}",
            work.instruction
        ),
    );
    if let Some(worker) = assignment {
        if let Some(spec) = &worker.specification {
            let requirements = crate::commit::requirement_refs(&worker.requirements).join(", ");
            prompt.push_str(&format!(
                "\n\nChange {} · task {} — {}\nRequirements: {requirements}\nRead .meltemi/changes/{}/tasks.md and the named specs. Leave the task checklist for human review.",
                spec.change, spec.task, worker.description, spec.change,
            ));
        }
        worker.started(state, &session_id, &wt.path, &log).await?;
    }

    if let Err(error) = crate::worktree_setup::run(
        &root,
        &worktree,
        &wt.base_rev,
        &state.config_dir,
        &reg,
        &log,
    )
    .await
    {
        append(
            &log,
            SessionEventKind::WorktreeSetup {
                stage: "failed".into(),
                detail: Some(error.clone()),
            },
        )
        .await;
        append(
            &log,
            SessionEventKind::SessionEnded {
                reason: "worktree_setup_failed".into(),
            },
        )
        .await;
        let _ = crate::session_index::append(
            &state.data_dir,
            &project_key,
            &dispatch_record(
                Some(crate::clock::now_rfc3339()),
                Some(meltemi_proto::TurnStatus::Refused),
                None,
                false,
                resolved.model.clone(),
                resolved.effort.clone(),
            ),
        );
        state
            .sessions
            .set_state(&session_id, meltemi_proto::SessionState::Ended)
            .await;
        return Err(RpcError::invalid_params(error));
    }
    let restorable = crate::checkpoints::create(
        &root,
        &worktree,
        &params.change,
        &params.task,
        &params.agent,
    )
    .is_ok();
    let governance = crate::governance::Governance::new(
        crate::tree::SessionTree::new(&worktree, Some(&state.config_dir)).keeping(&state.data_dir),
        &root,
        rules,
        crate::governance::Posture {
            mode,
            restorable,
            reads_ask: config.project_reads_ask,
            internals: crate::governance::Internals {
                own_adapter: resolved.own_adapter,
                ask: config.internal_tools_ask,
            },
        },
    );

    let mut mcp_servers = config.mcp_servers.clone();
    if let Some(worker) = assignment
        && resolved.agent_id.as_deref() == Some("claude-code")
    {
        worker
            .attach_worker_tools(&session_id, &mut resolved.env, &mut mcp_servers)
            .await?;
    }
    if let Some(worker) = assignment {
        worker.ready().await;
    }
    let edit_scope = state.edits.enter(&worktree, &session_id, log.clone());
    let outcome = crate::acp::run_session(crate::acp::SessionParams {
        agent_command: agent_command.clone(),
        project_root: worktree.clone(),
        prompt,
        meltemi_session_id: session_id.clone(),
        peer: peer.clone(),
        log: log.clone(),
        cancel: reg.cancel,
        cancelled: reg.cancelled,
        in_flight: reg.in_flight,
        // A dispatched task has a destination: parking it between turns
        // would hold an agent for a flow with nothing more to say.
        idle_timeout: std::time::Duration::ZERO,
        max_idle_sessions: 0,
        wait: if assignment.is_some() {
            config.interactive_wait()
        } else {
            config.autonomous_wait()
        },
        no_client_grace: config.no_client_grace(),
        clients: state.clients.clone(),
        sessions: state.sessions.clone(),
        governance,
        pending: state.pending.clone(),
        forge: None,
        load_session_id: None,
        mcp_servers,
        env: resolved.env.clone(),
        // A competitor dispatch is a single self-managed turn, not directable.
        instruction_queue: None,
        edit_scope: Some(edit_scope.handle()),
        announced_levers,
        lever_wait: config.lever_wait(),
    })
    .await;
    let outcome = match outcome {
        Ok(crate::acp::SessionRun::Ran(outcome)) => Ok(outcome),
        // No turn ran: nothing to commit, and not the agent refusing to go on.
        // The lane ends on its own reason and the caller gets the refusal
        // itself (modelo-por-opcion-anunciada D4).
        Ok(crate::acp::SessionRun::LeverRefused(refusal)) => {
            append(
                &log,
                SessionEventKind::SessionEnded {
                    reason: "lever_refused".to_string(),
                },
            )
            .await;
            let _ = crate::session_index::append(
                &state.data_dir,
                &project_key,
                &dispatch_record(
                    Some(crate::clock::now_rfc3339()),
                    None,
                    None,
                    false,
                    None,
                    None,
                ),
            );
            state
                .sessions
                .set_state(&session_id, meltemi_proto::SessionState::Ended)
                .await;
            return Err(crate::lever_options::refused_error(refusal));
        }
        Err(e) => Err(e),
    };
    let status = outcome
        .as_ref()
        .map(|o| o.status)
        .unwrap_or(meltemi_proto::TurnStatus::Refused);

    // Commit with traceability, but NEVER tick tasks.md (D3).
    let (commit_change, commit_task) = assignment
        .and_then(|work| work.specification.as_ref())
        .map_or((params.change.as_str(), params.task.as_str()), |spec| {
            (spec.change.as_str(), spec.task.as_str())
        });
    let (commit_title, requirements) = assignment.map_or((description.as_str(), &[][..]), |work| {
        (work.description.as_str(), work.requirements.as_slice())
    });
    let message =
        crate::commit::build_message(commit_change, commit_task, commit_title, None, requirements);
    let cp_ref = crate::checkpoints::ref_for(&params.change, &params.task, &params.agent);
    let (committed, sha, changed_files) = match crate::commit::commit(&worktree, &message, &cp_ref)
    {
        Ok(done) => {
            append(
                &log,
                SessionEventKind::TaskCommitted {
                    change: commit_change.into(),
                    task: commit_task.into(),
                    agent: params.agent.clone(),
                    sha: done.sha.clone(),
                    requirements: crate::commit::requirement_refs(requirements),
                },
            )
            .await;
            (true, Some(done.sha), done.changed_files)
        }
        // Nothing to commit: compare against the worktree's OWN fixed base
        // (not repo HEAD) so a reused assignment worktree diffs correctly.
        Err(_) => (
            false,
            None,
            crate::git::changed_files(&worktree, &wt.base_rev),
        ),
    };

    append(
        &log,
        SessionEventKind::SessionEnded {
            reason: "dispatch finished".to_string(),
        },
    )
    .await;
    // The end record completes the start one: the listing shows the lane's
    // session finished, with the status it finished with, without any surface
    // having to walk the logs to find out.
    let _ = crate::session_index::append(
        &state.data_dir,
        &project_key,
        &dispatch_record(
            Some(crate::clock::now_rfc3339()),
            Some(status),
            outcome
                .as_ref()
                .ok()
                .and_then(|o| o.agent_session_id.clone()),
            outcome.as_ref().is_ok_and(|o| o.supports_load),
            // What governed: confirmed on the announcement, else the flag.
            outcome
                .as_ref()
                .ok()
                .and_then(|o| o.levers_applied.model.clone())
                .or_else(|| resolved.model.clone()),
            outcome
                .as_ref()
                .ok()
                .and_then(|o| o.levers_applied.effort.clone())
                .or_else(|| resolved.effort.clone()),
        ),
    );
    state
        .sessions
        .set_state(&session_id, meltemi_proto::SessionState::Ended)
        .await;

    let result = WorktreeDispatchResult {
        change: params.change,
        task: params.task,
        agent: params.agent,
        resolution: DispatchResolution {
            binary: agent_command.first().cloned().unwrap_or_default(),
            source: resolved.source,
            level,
            profile: resolved.profile,
        },
        worktree: wt.path,
        committed,
        sha,
        changed_files,
        status,
        task_ticked: false,
        session_id: Some(session_id),
        empty_turn: outcome.as_ref().is_ok_and(|o| o.last_turn_empty),
    };
    Ok(serde_json::to_value(result).expect("WorktreeDispatchResult serializes"))
}

/// `worktree/apply-edit`: a traceable human edit through the daemon
/// (edit-surface; gui-tauri-paridad design D4/D5). The target tree is the
/// project root, or a managed worktree when the change/task/agent triple is
/// given. Soft lock: with a session active or a turn in flight on the tree,
/// the write demands `confirm: true` — never a hard lock. Every applied edit
/// is recorded as a `human_edit` event (the active session's JSONL, or the
/// project-scoped edits log) and noted for the agent's next turn.
async fn handle_worktree_apply_edit(
    params: Value,
    state: &Arc<DaemonState>,
) -> Result<Value, RpcError> {
    use meltemi_proto::{
        EditLogDestination, SessionEventKind, WorktreeApplyEditParams, WorktreeApplyEditResult,
    };

    let params: WorktreeApplyEditParams = serde_json::from_value(params)
        .map_err(|e| RpcError::invalid_params(format!("worktree/apply-edit: {e}")))?;
    let root = require_git_root(&params.project_root)?;

    let tree = match (&params.change, &params.task, &params.agent) {
        (Some(change), Some(task), Some(agent)) => resolve_worktree(&root, change, task, agent)?,
        (None, None, None) => root.clone(),
        _ => {
            return Err(RpcError::invalid_params(
                "worktree/apply-edit: change, task and agent go together",
            ));
        }
    };

    // Containment, same discipline as worktree/merge-file: relative path,
    // no parent escapes.
    if params.file.contains("..") || std::path::Path::new(&params.file).is_absolute() {
        return Err(RpcError::application(
            error_codes::WORKTREE_REFUSED,
            "edit refused",
            "path_escape",
            format!("`{}` escapes the target tree", params.file),
            Some("Pass a path relative to the tree, without `..`.".into()),
        ));
    }

    // The soft-lock policy (design D4): the observed activity decides the
    // acknowledgement the save needs.
    let key = crate::edits::tree_key(&tree);
    let tree_state = state.edits.state_of(&key);
    if let Some(kind) = crate::edits::required_ack(tree_state)
        && !params.confirm
    {
        return Err(RpcError::application(
            error_codes::WORKTREE_REFUSED,
            "edit requires confirmation",
            kind,
            format!(
                "a session is running on this tree ({kind}); saving may conflict \
                 with the agent's work"
            ),
            Some("Acknowledge the running session and retry with `confirm: true`.".into()),
        ));
    }

    let target = tree.join(&params.file);
    if let Some(parent) = target.parent() {
        std::fs::create_dir_all(parent).map_err(RpcError::internal)?;
    }
    std::fs::write(&target, params.content.as_bytes()).map_err(RpcError::internal)?;
    state.edits.note_edit(&key, &params.file);

    // Trace: into the active session's JSONL when one runs on the tree,
    // otherwise into the project-scoped edits log.
    let logged_to = match state.edits.active_session(&key) {
        Some((session_id, log)) => {
            let mut log = log.lock().await;
            let _ = log.append(SessionEventKind::HumanEdit {
                file: params.file.clone(),
                session_id: Some(session_id),
            });
            EditLogDestination::Session
        }
        None => {
            crate::edits::log_project_event(
                &root,
                SessionEventKind::HumanEdit {
                    file: params.file.clone(),
                    session_id: None,
                },
            );
            EditLogDestination::Project
        }
    };

    let result = WorktreeApplyEditResult {
        bytes_written: params.content.len() as u64,
        file: params.file,
        tree_state,
        logged_to,
    };
    serde_json::to_value(result).map_err(RpcError::internal)
}

/// Resolves the managed worktree path for a `(change, task, agent)`.
fn resolve_worktree(
    root: &std::path::Path,
    change: &str,
    task: &str,
    agent: &str,
) -> Result<PathBuf, RpcError> {
    crate::worktrees::list(root)
        .into_iter()
        .find(|w| w.change == change && w.task == task && w.agent == agent)
        .map(|w| PathBuf::from(w.path))
        .ok_or_else(|| {
            RpcError::application(
                error_codes::WORKTREE_UNAVAILABLE,
                "no managed worktree for this task",
                "worktree_unavailable",
                format!("no worktree is assigned for {change}/{task}-{agent}"),
                Some("Assign the task first (`worktree/assign`).".into()),
            )
        })
}

/// `checkpoint/create`: snapshot a task's worktree into a technical ref before
/// it runs (checkpoints-rollback D1), recording the lifecycle event.
async fn handle_checkpoint_create(params: Value) -> Result<Value, RpcError> {
    use meltemi_proto::{Checkpoint, CheckpointCreateParams, CheckpointCreateResult};

    let params: CheckpointCreateParams = serde_json::from_value(params)
        .map_err(|e| RpcError::invalid_params(format!("checkpoint/create: {e}")))?;
    let root = require_git_root(&params.project_root)?;
    let worktree = resolve_worktree(&root, &params.change, &params.task, &params.agent)?;

    let record = crate::checkpoints::create(
        &root,
        &worktree,
        &params.change,
        &params.task,
        &params.agent,
    )
    .map_err(|e| {
        RpcError::application(
            error_codes::WORKTREE_UNAVAILABLE,
            "could not create checkpoint",
            "worktree_unavailable",
            e,
            Some("Check the git version and that the worktree has a commit.".into()),
        )
    })?;

    crate::checkpoints::log_event(
        &root,
        meltemi_proto::SessionEventKind::CheckpointCreated {
            git_ref: record.git_ref.clone(),
            change: record.change.clone(),
            task: record.task.clone(),
            agent: record.agent.clone(),
        },
    );

    let checkpoint = Checkpoint {
        change: record.change,
        task: record.task,
        agent: record.agent,
        git_ref: record.git_ref,
        worktree: record.worktree,
        created_at: record.created_at,
        irreversible: Vec::new(),
    };
    Ok(serde_json::to_value(CheckpointCreateResult { checkpoint })
        .expect("CheckpointCreateResult serializes"))
}

/// `checkpoint/list`: the checkpoints the daemon recorded for a project, each
/// with its accumulated irreversible operations.
async fn handle_checkpoint_list(params: Value) -> Result<Value, RpcError> {
    use meltemi_proto::{Checkpoint, CheckpointListParams, CheckpointListResult};

    let params: CheckpointListParams = serde_json::from_value(params)
        .map_err(|e| RpcError::invalid_params(format!("checkpoint/list: {e}")))?;
    let root = PathBuf::from(&params.project_root);
    if !root.is_dir() {
        return Err(RpcError::application(
            error_codes::PROJECT_ROOT_INVALID,
            "invalid project root",
            "project_root_invalid",
            format!("`{}` is not an existing directory", root.display()),
            Some("Pass the absolute path to an existing repository root.".into()),
        ));
    }
    let checkpoints = crate::checkpoints::list(&root, params.change.as_deref())
        .into_iter()
        .map(|r| {
            let irreversible =
                crate::checkpoints::irreversibles_for(&root, &r.change, &r.task, &r.agent);
            Checkpoint {
                change: r.change,
                task: r.task,
                agent: r.agent,
                git_ref: r.git_ref,
                worktree: r.worktree,
                created_at: r.created_at,
                irreversible,
            }
        })
        .collect();
    Ok(serde_json::to_value(CheckpointListResult { checkpoints })
        .expect("CheckpointListResult serializes"))
}

/// `checkpoint/revert`: restore a task's worktree to its checkpoint with an
/// honest scope. Requires explicit confirmation; the reversion is never
/// presented as total when out-of-tree operations remain (D2/D3).
async fn handle_checkpoint_revert(params: Value) -> Result<Value, RpcError> {
    use meltemi_proto::{CheckpointRevertParams, CheckpointRevertResult, RevertScope};

    let params: CheckpointRevertParams = serde_json::from_value(params)
        .map_err(|e| RpcError::invalid_params(format!("checkpoint/revert: {e}")))?;

    // Before anything else, including the confirmation prompt: reverting means
    // `git reset --hard` plus `git clean -fd` over the tree the record names,
    // and until the free session existed every recorded tree was a worktree
    // Meltemi made. A free session's restore point is over the USER's own tree
    // — uncommitted human work and untracked files included — so this verb, the
    // CLI's `revert`, the palette entry and the GUI registry entry all point at
    // a loaded gun. The refusal comes first so no surface can even offer the
    // control: an unconfirmed call is how a surface asks what would happen, and
    // the answer is "nothing, and here is why" (lanzador-conversacional D2).
    if let Some(record) =
        crate::checkpoints::list(&PathBuf::from(&params.project_root), Some(&params.change))
            .into_iter()
            .find(|r| r.task == params.task && r.agent == params.agent)
        && !crate::worktrees::is_managed(
            &PathBuf::from(&params.project_root),
            std::path::Path::new(&record.worktree),
        )
    {
        return Err(RpcError::application(
            error_codes::WORKTREE_REFUSED,
            "reversion refused",
            "worktree_refused",
            format!(
                "the checkpoint `{}` was taken over `{}`, which is not a worktree Meltemi \
                 manages; reverting it would reset that tree and delete its untracked files",
                record.git_ref, record.worktree
            ),
            Some(format!(
                "Restore what you want from the checkpoint yourself, with git: \
                 `git restore --source {} -- <path>`.",
                record.git_ref
            )),
        ));
    }

    if !params.confirm {
        // Report the scope so the surface can show what will (and won't) revert
        // before the user confirms.
        let root = PathBuf::from(&params.project_root);
        let irreversible = crate::checkpoints::irreversibles_for(
            &root,
            &params.change,
            &params.task,
            &params.agent,
        );
        return Err(RpcError::application(
            error_codes::WORKTREE_REFUSED,
            "confirmation required",
            "worktree_refused",
            if irreversible.is_empty() {
                format!(
                    "reverting {}/{}-{} restores the worktree; confirm to proceed",
                    params.change, params.task, params.agent
                )
            } else {
                format!(
                    "reverting {}/{}-{} cannot undo {} out-of-tree operation(s): {}",
                    params.change,
                    params.task,
                    params.agent,
                    irreversible.len(),
                    irreversible.join("; ")
                )
            },
            Some("Set confirm to revert the worktree to its checkpoint.".into()),
        ));
    }

    let root = require_git_root(&params.project_root)?;
    let reverted = crate::checkpoints::revert(&root, &params.change, &params.task, &params.agent)
        .map_err(|e| {
        RpcError::application(
            error_codes::CHECKPOINT_NOT_FOUND,
            "checkpoint not found",
            "checkpoint_not_found",
            e,
            Some("List checkpoints to see what is available (`checkpoint/list`).".into()),
        )
    })?;

    crate::checkpoints::log_event(
        &root,
        meltemi_proto::SessionEventKind::CheckpointRestored {
            git_ref: reverted.git_ref,
            change: params.change.clone(),
            task: params.task.clone(),
            agent: params.agent.clone(),
            irreversible: reverted.irreversible.clone(),
        },
    );

    let complete = reverted.irreversible.is_empty();
    let result = CheckpointRevertResult {
        reverted: true,
        scope: RevertScope {
            worktree_restored: true,
            complete,
            irreversible: reverted.irreversible,
        },
    };
    Ok(serde_json::to_value(result).expect("CheckpointRevertResult serializes"))
}

/// `checkpoint/record-op`: record an approved out-of-tree operation against a
/// task, so its reversion declares the operation irreversible (D3). The proxy
/// classifies operations; this ledger records what it already classified.
async fn handle_checkpoint_record_op(params: Value) -> Result<Value, RpcError> {
    use meltemi_proto::{CheckpointRecordOpParams, CheckpointRecordOpResult};

    let params: CheckpointRecordOpParams = serde_json::from_value(params)
        .map_err(|e| RpcError::invalid_params(format!("checkpoint/record-op: {e}")))?;
    let root = PathBuf::from(&params.project_root);
    crate::checkpoints::record_irreversible(
        &root,
        &params.change,
        &params.task,
        &params.agent,
        &params.operation,
    )
    .map_err(RpcError::internal)?;
    Ok(
        serde_json::to_value(CheckpointRecordOpResult { recorded: true })
            .expect("CheckpointRecordOpResult serializes"),
    )
}

/// `commit/task`: propose (preview) or apply the atomic per-task commit with
/// traceability trailers (git-commit-por-tarea). Supervised previews with
/// `confirm` false; autonomous/approved applies with `confirm` true. Hooks are
/// honored and never bypassed; deviations from the declared scope are reported.
async fn handle_commit_task(params: Value) -> Result<Value, RpcError> {
    use meltemi_proto::{CommitTaskParams, CommitTaskResult};

    let params: CommitTaskParams = serde_json::from_value(params)
        .map_err(|e| RpcError::invalid_params(format!("commit/task: {e}")))?;
    let root = require_git_root(&params.project_root)?;
    let worktree = resolve_worktree(&root, &params.change, &params.task, &params.agent)?;

    let requirements: Vec<crate::commit::Requirement> = params
        .requirements
        .iter()
        .map(|r| crate::commit::Requirement {
            capability: r.capability.clone(),
            requirement: r.requirement.clone(),
        })
        .collect();
    let message = crate::commit::build_message(
        &params.change,
        &params.task,
        &params.title,
        params.body.as_deref(),
        &requirements,
    );

    // The task's checkpoint is the base for scope comparison; without one, fall
    // back to the current HEAD *resolved to a sha now* — after the commit,
    // `HEAD` would name the new commit and the diff would be empty.
    let base = {
        let cp_ref = crate::checkpoints::ref_for(&params.change, &params.task, &params.agent);
        if crate::git::run(&worktree, &["rev-parse", "--verify", "--quiet", &cp_ref]).is_ok() {
            cp_ref
        } else {
            crate::git::head_rev(&worktree).unwrap_or_else(|| "HEAD".to_string())
        }
    };

    if !params.confirm {
        // Supervised preview: show the message and what would be committed,
        // predicting deviations — nothing is applied.
        let changed = crate::commit::pending_files(&worktree);
        let deviations = crate::commit::scope_deviations(&changed, &params.declared_files);
        let result = CommitTaskResult {
            committed: false,
            message,
            sha: None,
            changed_files: changed,
            deviations,
            tree_clean: !crate::git::is_dirty(&worktree),
        };
        return Ok(serde_json::to_value(result).expect("CommitTaskResult serializes"));
    }

    // Apply. A hook rejection (or any git failure) surfaces verbatim; the task
    // stays completed-without-commit.
    let committed = crate::commit::commit(&worktree, &message, &base).map_err(|detail| {
        RpcError::application(
            error_codes::GIT_COMMIT_FAILED,
            "the per-task commit failed",
            "git_commit_failed",
            detail,
            Some(
                "Resolve what your git hook reported, then retry; Meltemi never bypasses hooks."
                    .into(),
            ),
        )
    })?;

    let deviations =
        crate::commit::scope_deviations(&committed.changed_files, &params.declared_files);

    crate::checkpoints::log_event(
        &root,
        meltemi_proto::SessionEventKind::TaskCommitted {
            change: params.change.clone(),
            task: params.task.clone(),
            agent: params.agent.clone(),
            sha: committed.sha.clone(),
            requirements: crate::commit::requirement_refs(&requirements),
        },
    );

    let result = CommitTaskResult {
        committed: true,
        message,
        sha: Some(committed.sha),
        changed_files: committed.changed_files,
        deviations,
        tree_clean: !crate::git::is_dirty(&worktree),
    };
    Ok(serde_json::to_value(result).expect("CommitTaskResult serializes"))
}

/// Validates a project root exists as a directory.
fn require_project_dir(project_root: &str) -> Result<PathBuf, RpcError> {
    let root = PathBuf::from(project_root);
    if root.is_dir() {
        Ok(root)
    } else {
        Err(RpcError::application(
            error_codes::PROJECT_ROOT_INVALID,
            "invalid project root",
            "project_root_invalid",
            format!("`{}` is not an existing directory", root.display()),
            Some("Pass the absolute path to an existing repository root.".into()),
        ))
    }
}

/// `sdd/verify`: the per-requirement verification checklist of a change — each
/// scenario linked to a test, manually marked, or unverified (verify-archive).
async fn handle_sdd_verify(params: Value) -> Result<Value, RpcError> {
    use meltemi_proto::{SddVerifyParams, SddVerifyResult, VerifyScenario};

    let params: SddVerifyParams = serde_json::from_value(params)
        .map_err(|e| RpcError::invalid_params(format!("sdd/verify: {e}")))?;
    let root = require_project_dir(&params.project_root)?;

    let verifications = crate::verify::verify_change(&root, &params.change);
    let total = verifications.len() as u32;
    let verified = verifications
        .iter()
        .filter(|v| v.status != crate::verify::ScenarioStatus::Unverified)
        .count() as u32;
    let scenarios = verifications
        .into_iter()
        .map(|v| VerifyScenario {
            capability: v.capability,
            requirement: v.requirement,
            scenario: v.scenario,
            status: v.status.as_str().to_string(),
            note: v.note,
        })
        .collect();
    let result = SddVerifyResult {
        scenarios,
        verified,
        total,
        complete: verified == total,
    };
    Ok(serde_json::to_value(result).expect("SddVerifyResult serializes"))
}

/// `sdd/verify-mark`: record a manual verification of a scenario with a note.
async fn handle_sdd_verify_mark(params: Value) -> Result<Value, RpcError> {
    use meltemi_proto::{SddVerifyMarkParams, SddVerifyMarkResult};

    let params: SddVerifyMarkParams = serde_json::from_value(params)
        .map_err(|e| RpcError::invalid_params(format!("sdd/verify-mark: {e}")))?;
    let root = require_project_dir(&params.project_root)?;
    crate::verify::mark_manual(&root, &params.change, &params.scenario, &params.note).map_err(
        |e| {
            RpcError::application(
                error_codes::PROJECT_ROOT_INVALID,
                "could not record the manual verification",
                "project_root_invalid",
                e,
                Some("Check the change exists under `.meltemi/changes/`.".into()),
            )
        },
    )?;
    Ok(serde_json::to_value(SddVerifyMarkResult { marked: true })
        .expect("SddVerifyMarkResult serializes"))
}

/// `sdd/archive`: fold a change's deltas into the living truth atomically,
/// gated by complete verification (or recorded exceptions), warning on a dirty
/// specs tree, then preserve the change in the dated history (verify-archive).
async fn handle_sdd_archive(params: Value) -> Result<Value, RpcError> {
    use meltemi_proto::{SddArchiveParams, SddArchiveResult};

    let params: SddArchiveParams = serde_json::from_value(params)
        .map_err(|e| RpcError::invalid_params(format!("sdd/archive: {e}")))?;
    let root = require_project_dir(&params.project_root)?;

    // 1. Verification gate: every scenario verified, or explicitly excepted.
    let excepted: std::collections::HashSet<&str> = params
        .exceptions
        .iter()
        .map(|e| e.scenario.as_str())
        .collect();
    let verifications = crate::verify::verify_change(&root, &params.change);
    let blocking: Vec<String> = verifications
        .iter()
        .filter(|v| {
            v.status == crate::verify::ScenarioStatus::Unverified
                && !excepted.contains(v.scenario.as_str())
        })
        .map(|v| format!("{}/{}", v.requirement, v.scenario))
        .collect();
    if !blocking.is_empty() {
        return Err(RpcError::application(
            error_codes::VERIFY_INCOMPLETE,
            "archiving blocked: verification incomplete",
            "verify_incomplete",
            format!(
                "{} unverified requirement(s): {}",
                blocking.len(),
                blocking.join("; ")
            ),
            Some("Verify or except each requirement before archiving.".into()),
        ));
    }

    // 2. Merge validation (dry run): any conflict blocks the fold entirely.
    let diagnostics = crate::archive::dry_run_diagnostics(&root, &params.change);
    if !diagnostics.is_empty() {
        return Err(RpcError::application(
            error_codes::SPEC_MERGE_CONFLICT,
            "archiving blocked: spec merge conflict",
            "spec_merge_conflict",
            diagnostics.join("; "),
            Some("Resolve the delta against the living truth, then archive.".into()),
        ));
    }

    // 3. A dirty living-specs tree needs explicit confirmation before folding.
    if !params.confirm && crate::archive::living_specs_dirty(&root) {
        return Err(RpcError::application(
            error_codes::WORKTREE_REFUSED,
            "the living specs tree has uncommitted changes",
            "worktree_refused",
            "archiving would fold into specs with local changes; confirm to proceed".to_string(),
            Some("Commit or stash the specs changes, or set confirm to proceed.".into()),
        ));
    }

    // 4. Fold atomically, preserve in history, regenerate projection.
    let date = crate::clock::now_rfc3339();
    let date = date.get(..10).unwrap_or(&date);
    let report = crate::archive::archive_change(&root, &params.change, date).map_err(|e| {
        RpcError::application(
            error_codes::SPEC_MERGE_CONFLICT,
            "archiving failed",
            "spec_merge_conflict",
            e,
            Some("No specs were changed; inspect the change and retry.".into()),
        )
    })?;

    let result = SddArchiveResult {
        capabilities: report.capabilities,
        archived_to: report.archived_to,
        projection_regenerated: report.projection_regenerated,
        excepted: params.exceptions.into_iter().map(|e| e.scenario).collect(),
    };
    Ok(serde_json::to_value(result).expect("SddArchiveResult serializes"))
}

/// Appends an event to a session log guarded by a mutex (implement progress).
async fn append(
    log: &std::sync::Arc<tokio::sync::Mutex<crate::session_log::SessionLog>>,
    kind: meltemi_proto::SessionEventKind,
) {
    let _ = log.lock().await.append(kind);
}

/// `sdd/implement`: deploy an agent over a change's `tasks.md`, task by task,
/// composing checkpoint (#17) → turn in the worktree (#16) → per-task commit
/// (#18) → tick. Progress is the ticked `tasks.md` (a restart resumes at the
/// first undone task). Plan mode returns the sequence without acting; autonomy
/// needs permission rules or it degrades to supervised with a notice (D3).
async fn handle_sdd_implement(
    params: Value,
    state: &Arc<DaemonState>,
    peer: &Peer,
) -> Result<Value, RpcError> {
    use meltemi_proto::{ImplementTask, SddImplementParams, SddImplementResult, SessionEventKind};

    let params: SddImplementParams = serde_json::from_value(params)
        .map_err(|e| RpcError::invalid_params(format!("sdd/implement: {e}")))?;
    let root = require_git_root(&params.project_root)?;

    // Load the change's task list.
    let tasks_path = root
        .join(".meltemi")
        .join("changes")
        .join(&params.change)
        .join("tasks.md");
    let tasks_md = std::fs::read_to_string(&tasks_path).map_err(|_| {
        RpcError::application(
            error_codes::PROJECT_ROOT_INVALID,
            "no tasks.md for the change",
            "project_root_invalid",
            format!("`{}` does not exist", tasks_path.display()),
            Some("Plan the change first so its tasks.md exists.".into()),
        )
    })?;
    let tasks = crate::implement::parse_tasks(&tasks_md);

    // Autonomy needs applicable permission rules; without them it degrades to
    // supervised with a visible notice — never autonomy by accident (D3).
    let rules = crate::permissions::load_rules(&state.config_dir, Some(&root));
    let (autonomous, degraded) = if params.autonomous && rules.rules.is_empty() {
        (
            false,
            Some("no permission rules apply to this project; running supervised".to_string()),
        )
    } else {
        (params.autonomous, None)
    };

    // Plan mode: report the eligible sequence, touching nothing (D2 gate).
    if params.plan_only {
        let planned = tasks
            .into_iter()
            .map(|t| ImplementTask {
                id: t.id,
                description: t.description,
                status: if t.done { "already-done" } else { "planned" }.to_string(),
                sha: None,
            })
            .collect();
        let result = SddImplementResult {
            mode: "plan".to_string(),
            autonomous,
            degraded,
            tasks: planned,
            committed: Vec::new(),
        };
        return Ok(serde_json::to_value(result).expect("SddImplementResult serializes"));
    }

    // Act mode. One deployment session log carries the per-task progress.
    let config = crate::config::Config::load(&state.config_dir, Some(&root));
    let path_var = std::env::var_os("PATH").unwrap_or_default();
    // Resolve the deployed agent from the fleet (profile > catalog id >
    // configured); a free label like `claude` falls through to the configured
    // agent (flota-multiproveedor). Surface any profile hygiene diagnostics.
    for d in &config.fleet_diagnostics {
        tracing::warn!(diagnostic = %d, "fleet profile hygiene");
    }
    let bundled = crate::fleet::bundled_dir();
    let resolved =
        crate::levels::resolve_fleet_agent(&config, &params.agent, &path_var, bundled.as_deref())?;
    let (agent_command, level) = match &resolved.launch {
        crate::levels::Launch::Acp { argv, level } => (argv.clone(), *level),
        crate::levels::Launch::Headless { level, .. }
        | crate::levels::Launch::Artifacts { level } => {
            return Err(RpcError::application(
                error_codes::AGENT_COMMAND_NOT_CONFIGURED,
                "level not pilotable by implement",
                "level_not_pilotable",
                format!("the resolved agent is level {level}; implement needs an ACP agent"),
                Some("Select a level 1/2 agent to deploy tasks.".into()),
            ));
        }
    };
    // The profile's levers, routed BEFORE any worktree exists, the way the free
    // session routes its own: by flag into the environment its adapter reads,
    // by the agent's announcement before the first prompt, or refused (2006)
    // here (modelo-por-opcion-anunciada D4, D5). This verb takes no levers of
    // its own: a profile that declares none imposes none.
    let mut resolved = resolved.with_session_levers(None, None);
    let announced_levers = crate::levels::route_levers(&mut resolved, &agent_command)?;

    let session_id = uuid::Uuid::new_v4().to_string();
    let reg = state
        .sessions
        .register(
            &session_id,
            agent_command.clone(),
            root.display().to_string(),
        )
        .await;
    let project_key = crate::paths::project_key(&root);
    // The project registry is fed by real use only (multiproyecto D3).
    crate::projects::touch(&state.data_dir, &root);
    let mut log =
        crate::session_log::SessionLog::create(&state.data_dir, &project_key, &session_id)
            .map_err(RpcError::internal)?
            .streaming(state.events.clone(), peer.connection_id(), &session_id);
    let _ = log.append(SessionEventKind::SessionStarted {
        resumed_from: None,
        mode: None,
        session_id: session_id.clone(),
        agent_command: agent_command.clone(),
        project_root: root.display().to_string(),
        // `sdd/implement` deploys over a change's tasks; no sentence opened it,
        // and the change and task are what name its work (design D2).
        title: None,
        // The first stretch of a conversation of its own (conversacion-que-continua D2).
        stretch: meltemi_proto::Stretch::first(&session_id),
    });
    // Record which binary/source ran — never the env values (§2) — and only
    // the levers that travelled by flag (modelo-por-opcion-anunciada D6).
    let _ = log.append(SessionEventKind::AgentResolved {
        model: resolved.model.clone(),
        effort: resolved.effort.clone(),
        binary: agent_command.first().cloned().unwrap_or_default(),
        source: resolved.source,
        profile: resolved.profile.clone(),
        agent_id: resolved.agent_id.clone(),
        level,
    });
    let log = std::sync::Arc::new(tokio::sync::Mutex::new(log));
    let rules = std::sync::Arc::new(rules);

    let base = crate::git::head_rev(&root).ok_or_else(|| {
        RpcError::application(
            error_codes::WORKTREE_UNAVAILABLE,
            "the repository has no commit to deploy from",
            "worktree_unavailable",
            "make an initial commit before deploying tasks",
            Some("Commit something first.".into()),
        )
    })?;

    let mut current_md = tasks_md.clone();
    let mut result_tasks: Vec<ImplementTask> = Vec::new();
    let mut committed: Vec<String> = Vec::new();
    let mut interrupted = false;

    for task in &tasks {
        if task.done {
            result_tasks.push(ImplementTask {
                id: task.id.clone(),
                description: task.description.clone(),
                status: "already-done".to_string(),
                sha: None,
            });
            continue;
        }
        // Interruption leaves a consistent state: completed tasks are already
        // committed and ticked; once a turn is cancelled (its commit produces
        // nothing) no further task starts (D4).
        if interrupted {
            result_tasks.push(ImplementTask {
                id: task.id.clone(),
                description: task.description.clone(),
                status: "pending".to_string(),
                sha: None,
            });
            continue;
        }

        // checkpoint → turn → commit → tick.
        let wt = crate::worktrees::create(&root, &params.change, &task.id, &params.agent, &base)
            .map_err(|e| {
                RpcError::application(
                    error_codes::WORKTREE_UNAVAILABLE,
                    "could not create the task worktree",
                    "worktree_unavailable",
                    e,
                    Some("Check the git version and the base revision.".into()),
                )
            })?;
        let worktree = PathBuf::from(&wt.path);
        let restorable =
            crate::checkpoints::create(&root, &worktree, &params.change, &task.id, &params.agent)
                .is_ok();

        append(
            &log,
            SessionEventKind::TaskStarted {
                change: params.change.clone(),
                task: task.id.clone(),
                agent: params.agent.clone(),
            },
        )
        .await;

        // The turn: the agent works in the worktree. The prompt points it at a
        // per-task artifact so the mock (and a real agent) leave committable work.
        let artifact = worktree.join(format!("task-{}.md", task.id.replace('.', "-")));
        let prompt = format!(
            "Implement task {} of change {}: {}\nPROPOSAL_PATH: {}",
            task.id,
            params.change,
            task.description,
            artifact.display()
        );
        let task_edit_scope = state.edits.enter(&worktree, &session_id, log.clone());
        let run = crate::acp::run_session(crate::acp::SessionParams {
            agent_command: agent_command.clone(),
            project_root: worktree.clone(),
            prompt,
            meltemi_session_id: session_id.clone(),
            peer: peer.clone(),
            log: log.clone(),
            cancel: reg.cancel.clone(),
            cancelled: reg.cancelled.clone(),
            in_flight: reg.in_flight.clone(),
            idle_timeout: std::time::Duration::ZERO,
            max_idle_sessions: 0,
            wait: config.autonomous_wait(),
            no_client_grace: config.no_client_grace(),
            clients: state.clients.clone(),
            sessions: state.sessions.clone(),
            // Declared per session at start; this flow declares no mode.
            governance: crate::governance::Governance::new(
                crate::tree::SessionTree::new(&worktree, Some(&state.config_dir))
                    .keeping(&state.data_dir),
                &root,
                rules.as_ref().clone(),
                crate::governance::Posture {
                    restorable,
                    reads_ask: config.project_reads_ask,
                    internals: crate::governance::Internals {
                        own_adapter: resolved.own_adapter,
                        ask: config.internal_tools_ask,
                    },
                    ..Default::default()
                },
            ),
            pending: state.pending.clone(),
            forge: None,
            load_session_id: None,
            mcp_servers: config.mcp_servers.clone(),
            env: resolved.env.clone(),
            // `implement` drives its own per-task loop; each turn is not directable.
            instruction_queue: None,
            edit_scope: Some(task_edit_scope.handle()),
            // Each task opens its agent anew, so each sets the levers anew.
            announced_levers: announced_levers.clone(),
            lever_wait: config.lever_wait(),
        })
        .await;
        // No turn ran, so there is nothing to commit, and the deployment stops:
        // the next task would open the same agent with the same lever. The
        // caller gets the refusal itself, never an agent that "refused to go
        // on" (modelo-por-opcion-anunciada D4).
        if let Ok(crate::acp::SessionRun::LeverRefused(refusal)) = run {
            append(
                &log,
                SessionEventKind::SessionEnded {
                    reason: "lever_refused".to_string(),
                },
            )
            .await;
            state
                .sessions
                .set_state(&session_id, meltemi_proto::SessionState::Ended)
                .await;
            return Err(crate::lever_options::refused_error(refusal));
        }

        // Commit the task with traceability. If nothing was produced (e.g. the
        // turn was denied), the commit fails and the task is left pending.
        let message =
            crate::commit::build_message(&params.change, &task.id, &task.description, None, &[]);
        let cp_ref = crate::checkpoints::ref_for(&params.change, &task.id, &params.agent);
        match crate::commit::commit(&worktree, &message, &cp_ref) {
            Ok(done) => {
                current_md = crate::implement::tick_task(&current_md, &task.id);
                let _ = std::fs::write(&tasks_path, &current_md);
                append(
                    &log,
                    SessionEventKind::TaskCommitted {
                        change: params.change.clone(),
                        task: task.id.clone(),
                        agent: params.agent.clone(),
                        sha: done.sha.clone(),
                        requirements: Vec::new(),
                    },
                )
                .await;
                committed.push(task.id.clone());
                result_tasks.push(ImplementTask {
                    id: task.id.clone(),
                    description: task.description.clone(),
                    status: "committed".to_string(),
                    sha: Some(done.sha),
                });
            }
            Err(_) => {
                // The task produced nothing to commit; stop here, leaving it and
                // the rest pending — a visible, consistent state.
                interrupted = true;
                result_tasks.push(ImplementTask {
                    id: task.id.clone(),
                    description: task.description.clone(),
                    status: "pending".to_string(),
                    sha: None,
                });
            }
        }
    }

    append(
        &log,
        SessionEventKind::SessionEnded {
            reason: "implement finished".to_string(),
        },
    )
    .await;
    state
        .sessions
        .set_state(&session_id, meltemi_proto::SessionState::Ended)
        .await;

    let result = SddImplementResult {
        mode: "act".to_string(),
        autonomous,
        degraded,
        tasks: result_tasks,
        committed,
    };
    Ok(serde_json::to_value(result).expect("SddImplementResult serializes"))
}

/// `session/list`: active sessions (live state from the registry) plus the
/// historical ones from the per-project index, most recent first. A session
/// with no recorded end that is not active resolves to `interrupted` — a crash
/// leaves no ghost "active" sessions (sesiones-reanudables D1).
async fn handle_session_list(params: Value, state: &Arc<DaemonState>) -> Result<Value, RpcError> {
    use meltemi_proto::{SessionInfo, SessionListParams, SessionListResult, SessionState};

    let params: SessionListParams = if params.is_null() {
        SessionListParams::default()
    } else {
        serde_json::from_value(params)
            .map_err(|e| RpcError::invalid_params(format!("session/list: {e}")))?
    };

    // Live state of currently-active sessions, keyed by id.
    let live: std::collections::HashMap<String, SessionState> = state
        .sessions
        .summaries()
        .await
        .into_iter()
        .map(|s| (s.session_id, s.state))
        .collect();

    let keys = match &params.project_root {
        Some(root) => vec![crate::paths::project_key(std::path::Path::new(root))],
        None => crate::session_index::all_project_keys(&state.data_dir),
    };

    // The name each session's profile goes by TODAY (flota-en-arbol D10): a
    // record keeps the identifier, which never changes, and the name is read
    // from the configuration when listing, once per project — a project may
    // declare profiles of its own.
    let mut names: std::collections::HashMap<String, Vec<(String, String)>> =
        std::collections::HashMap::new();
    let mut profile_label = |project_root: &str, profile: Option<&String>| -> Option<String> {
        let profile = profile?;
        names
            .entry(project_root.to_string())
            .or_insert_with(|| {
                crate::config::Config::load(
                    &state.config_dir,
                    Some(std::path::Path::new(project_root)),
                )
                .fleet_profiles
                .iter()
                .map(|p| (p.name.clone(), p.display_name().to_string()))
                .collect()
            })
            .iter()
            .find(|(name, _)| name == profile)
            .map(|(_, label)| label.clone())
    };

    let mut infos: Vec<SessionInfo> = Vec::new();
    for key in keys {
        let records = crate::session_index::records_for_project(&state.data_dir, &key);
        // Still one entry per session; each says which conversation it is a
        // stretch of (conversacion-que-continua D2).
        let conversations = crate::conversation::ids(&records);
        for record in records {
            let session_state = match live.get(&record.session_id) {
                Some(&live_state) => live_state,
                None if record.ended_at.is_some() => SessionState::Ended,
                None => SessionState::Interrupted,
            };
            // A live session is in the mode its governance says. The index
            // never says `full`, by design: it holds what a continuation starts
            // under, and only a session that is running can be in that mode.
            let mode = match state.sessions.governed(&record.session_id).await {
                Some(governed) => governed.governance.mode(),
                None => record.mode,
            };
            infos.push(SessionInfo {
                session_id: record.session_id.clone(),
                agent_command: record.agent_command.clone(),
                project_root: record.project_root.clone(),
                state: session_state,
                level: record.level,
                final_status: record.final_status,
                started_at: record.started_at.clone(),
                ended_at: record.ended_at.clone(),
                resumable: record.resumable(),
                agent_id: record.agent_id.clone(),
                profile_label: profile_label(&record.project_root, record.profile.as_ref()),
                profile: record.profile.clone(),
                title: record.title.clone(),
                mode,
                model: record.model.clone(),
                effort: record.effort.clone(),
                conversation_id: conversations.get(&record.session_id).cloned(),
                continuity: record.stretch.continuity.or(record
                    .resumed_from
                    .as_ref()
                    .map(|_| meltemi_proto::Continuity::Resumed)),
            });
        }
    }

    if let Some(filter) = params.state {
        infos.retain(|i| i.state == filter);
    }
    infos.sort_by(|a, b| b.started_at.cmp(&a.started_at));
    if let Some(limit) = params.limit {
        infos.truncate(limit as usize);
    }

    Ok(serde_json::to_value(SessionListResult { sessions: infos })
        .expect("SessionListResult serializes"))
}

/// `session/set-config-option`: change one of the options the AGENT announced,
/// over the connection that is already open.
///
/// Everything here is checked against that announcement and nothing against a
/// catalog of our own. An unknown option, a value the option does not list, and
/// an agent that announced nothing are one refusal with three messages — and
/// they are refusals rather than best-effort attempts because sending a value
/// the agent never described would be Meltemi speaking in its name
/// (modelo-y-esfuerzo-por-sesion design D2).
async fn handle_session_set_config_option(
    params: Value,
    state: &Arc<DaemonState>,
) -> Result<Value, RpcError> {
    use agent_client_protocol::schema::v1::{
        SessionConfigId, SessionId, SessionModeId, SetSessionConfigOptionRequest,
        SetSessionModeRequest,
    };
    use meltemi_proto::{
        SessionEventKind, SessionSetConfigOptionParams, SessionSetConfigOptionResult, error_codes,
    };

    let params: SessionSetConfigOptionParams = serde_json::from_value(params)
        .map_err(|e| RpcError::invalid_params(format!("session/set-config-option: {e}")))?;
    if !is_safe_session_id(&params.session_id) {
        return Err(RpcError::invalid_params(
            "session/set-config-option: invalid session id",
        ));
    }

    // No live config means no open connection to carry the change — a session
    // still starting, or one already over. Saying "not found" is the truth from
    // this verb's point of view: there is nothing live to configure.
    let Some(config) = state.sessions.live_config(&params.session_id).await else {
        return Err(RpcError::application(
            error_codes::SESSION_NOT_FOUND,
            "no live session to configure",
            "session_not_found",
            format!(
                "`{}` is not a live session with an open agent connection",
                params.session_id
            ),
            Some("start or resume the session before changing its options".into()),
        ));
    };

    let option = config
        .options
        .iter()
        .find(|option| option.id == params.option_id)
        .ok_or_else(|| {
            let detail = if config.options.is_empty() {
                format!(
                    "this session's agent announced no configuration options at all, so `{}` \
                     cannot be set on it",
                    params.option_id
                )
            } else {
                let announced: Vec<&str> = config
                    .options
                    .iter()
                    .map(|option| option.id.as_str())
                    .collect();
                format!(
                    "the agent never announced `{}`; it announced {} instead",
                    params.option_id,
                    announced.join(", ")
                )
            };
            RpcError::application(
                error_codes::CONFIG_OPTION_NOT_ANNOUNCED,
                "the agent did not announce this option",
                "config_option_not_announced",
                detail,
                Some(
                    "change what the agent announced, or relaunch the session with the lever you \
                     want"
                        .into(),
                ),
            )
        })?;

    // Validated the same way either way: the announcement decides what may be
    // chosen, and one refusal serves both verbs.
    let value = crate::session_config::chosen_value(option, &params.value).map_err(|reason| {
        RpcError::application(
            error_codes::CONFIG_OPTION_NOT_ANNOUNCED,
            "the agent did not announce this value",
            "config_option_not_announced",
            reason,
            None,
        )
    })?;

    // A mode Meltemi synthesised from the protocol's older announcement is not
    // an option the agent has: sending it the configuration-option verb would
    // name something it never announced. It travels by the verb it came from
    // (apagado-entero-y-modos design D7).
    if config.mode_is_inherited && option.id == crate::session_config::MODE_OPTION_ID {
        config
            .connection
            .send_request(SetSessionModeRequest::new(
                SessionId::new(config.acp_session_id.clone()),
                SessionModeId::new(params.value.clone()),
            ))
            .block_task()
            .await
            .map_err(|e| {
                RpcError::internal(format!(
                    "session/set-config-option: the agent did not accept the mode: {e}"
                ))
            })?;

        // This verb answers with no list, so acceptance IS the answer: the
        // agent was asked for a mode and did not refuse. The rule that the
        // agent's report is the record still holds -- it spoke by accepting --
        // and a `current_mode_update` afterwards has the last word.
        let options = state
            .sessions
            .set_current_mode(&params.session_id, &params.value)
            .await
            .unwrap_or_else(|| {
                // The session went away between reading it and answering. What
                // is reported is still the truth of what was asked and
                // accepted, rather than the value it had before.
                let mut options = config.options.clone();
                crate::session_config::set_current_mode(&mut options, &params.value);
                options
            });
        {
            let mut log = config.log.lock().await;
            let _ = log.append(SessionEventKind::ConfigOptionsAnnounced {
                options: options.clone(),
            });
        }
        return Ok(
            serde_json::to_value(SessionSetConfigOptionResult { options })
                .expect("SessionSetConfigOptionResult serializes"),
        );
    }

    // ACP's own verb, over the live connection: nothing is relaunched, and the
    // agent is the one that decides what the option ends up being.
    let response = config
        .connection
        .send_request(SetSessionConfigOptionRequest::new(
            SessionId::new(config.acp_session_id.clone()),
            SessionConfigId::new(params.option_id.clone()),
            value,
        ))
        .block_task()
        .await
        .map_err(|e| {
            RpcError::internal(format!(
                "session/set-config-option: the agent did not accept the change: {e}"
            ))
        })?;

    // What the agent reports back is the record — not what we asked for. An
    // agent that clamps or reorders is believed over the request.
    let refreshed = crate::session_config::from_acp(&response.config_options);
    state
        .sessions
        .update_config_options(&params.session_id, refreshed.clone())
        .await;
    {
        let mut log = config.log.lock().await;
        let _ = log.append(SessionEventKind::ConfigOptionsAnnounced {
            options: refreshed.clone(),
        });
    }
    Ok(
        serde_json::to_value(SessionSetConfigOptionResult { options: refreshed })
            .expect("SessionSetConfigOptionResult serializes"),
    )
}

/// `session/direct`: steer an existing session (control-remoto-asistido, the
/// third remote verb). An active session queues the instruction as its next
/// turn; a terminated-but-resumable one is resumed with it; anything else is a
/// `SESSION_NOT_FOUND` error with a remedy. Every instruction is audited in the
/// session log (queued, then sent).
async fn handle_session_direct(
    params: Value,
    state: &Arc<DaemonState>,
    peer: &Peer,
) -> Result<Value, RpcError> {
    use meltemi_proto::{DirectDisposition, SessionDirectParams, SessionDirectResult};

    let params: SessionDirectParams = serde_json::from_value(params)
        .map_err(|e| RpcError::invalid_params(format!("session/direct: {e}")))?;
    if !is_safe_session_id(&params.session_id) {
        return Err(RpcError::invalid_params(
            "session/direct: invalid session id",
        ));
    }
    if params.instruction.trim().is_empty() {
        return Err(RpcError::invalid_params(
            "session/direct: the instruction is empty",
        ));
    }
    // Any stretch of a conversation names the conversation: the instruction
    // goes to the one that is alive, when one is (conversacion-que-continua
    // D2, D4).
    let mut params = params;
    if let Some(live) = crate::conversation::live_stretch(state, &params).await {
        params.session_id = live;
    }

    // Active branch: enqueue as the next turn of the live session. The enqueue
    // records the instruction before it becomes visible to the draining loop
    // (log-before-enqueue), so the audit trail is always queued-then-sent.
    match state.sessions.direct_target(&params.session_id).await {
        Some((queue, log)) => {
            // Naming a mode is for a conversation that is paused. One that is
            // alive keeps the mode it has: another one refuses, before
            // anything is queued (conversacion-que-continua D8).
            crate::conversation::refuse_another_mode(state, &params).await?;
            // Asking to interrupt enqueues the relay and signals in one lock,
            // in that order: the boundary must never see the queue empty
            // between the halves (redirigir-turno design D1). Then the cancel
            // is signalled, which is what makes the turn drain.
            // Nothing in flight means nothing to interrupt, and saying
            // "relayed" would report an interruption that did not happen. It
            // queues, and it says so.
            let interrupting =
                params.interrupt && state.sessions.turn_in_flight(&params.session_id).await;
            let queued = if interrupting {
                // Whoever asks a turn to stop asks the mode to stop granting,
                // from this moment and not from the one in which the agent gets
                // round to ending it (modo-sin-preguntas D4).
                if let Some(governed) = state.sessions.governed(&params.session_id).await
                    && crate::full_mode::turn_stopped(
                        &governed.governance,
                        &governed.log,
                        &params.session_id,
                    )
                    .await
                {
                    state.sessions.affirm(&params.session_id).await;
                }
                let position = queue.interrupt_with(params.instruction.clone(), &log).await;
                if position.is_some() {
                    state.sessions.interrupt(&params.session_id).await;
                }
                position
            } else {
                queue.enqueue(params.instruction.clone(), &log).await
            };
            if let Some(position) = queued {
                let result = SessionDirectResult {
                    disposition: if interrupting {
                        DirectDisposition::Relayed
                    } else {
                        DirectDisposition::Queued
                    },
                    session_id: params.session_id.clone(),
                    resumed_from: None,
                    queue_position: Some(position as u32),
                    status: None,
                    denied_permissions: 0,
                    empty_turn: false,
                    conversation_id: state.sessions.conversation_of(&params.session_id).await,
                };
                return Ok(serde_json::to_value(result).expect("SessionDirectResult serializes"));
            }
            // Directable but no longer accepting (the session is ending): fall
            // through to the resume path below.
        }
        None => {
            // Not directable. If it is nonetheless still LIVE, it is an active
            // session that does not accept direction (implement / dispatch drive
            // their own turn loop) — refuse honestly, with a distinct message, so
            // a running session is never misreported as ended-and-not-resumable.
            // A dispatch that finished stays registered as ended: that one is
            // over, and resumes like any other (registro-de-la-sesion-de-calle D4).
            if state.sessions.is_running(&params.session_id).await {
                return Err(RpcError::application(
                    error_codes::SESSION_NOT_FOUND,
                    "session does not accept direction",
                    "session_not_directable",
                    format!(
                        "session `{}` is active but does not accept direction; only \
                         interactive sessions can be steered",
                        params.session_id
                    ),
                    Some("Wait for this session to finish, or steer an interactive one.".into()),
                ));
            }
        }
    }
    // Paused (or a stretch that just stopped accepting turns): the
    // conversation opens its next stretch, by the continuation the daemon
    // declares for it, or refuses honestly (conversacion-que-continua D4, D5).
    crate::conversation::continue_with(state, peer, &params).await
}

/// Finds a session's metadata record by id, within one project when a root is
/// given, or across every project otherwise (session ids are UUIDs).
fn find_session_record(
    data_dir: &std::path::Path,
    project_root: Option<&str>,
    session_id: &str,
) -> Option<crate::session_index::SessionRecord> {
    let keys = match project_root {
        Some(root) => vec![crate::worktrees::log_key(std::path::Path::new(root))],
        None => crate::session_index::all_project_keys(data_dir),
    };
    for key in keys {
        if let Some(record) = crate::session_index::records_for_project(data_dir, &key)
            .into_iter()
            .find(|r| r.session_id == session_id)
        {
            return Some(record);
        }
    }
    None
}

/// A `SESSION_NOT_FOUND` refusal with the standing remedy (list the sessions).
pub(crate) fn not_directable(_session_id: &str, detail: String) -> RpcError {
    RpcError::application(
        error_codes::SESSION_NOT_FOUND,
        "session not directable",
        "session_not_found",
        detail,
        Some("List sessions with `meltemi sessions` and direct an active or resumable one.".into()),
    )
}

/// What the next stretch of a paused conversation is opened with
/// (conversacion-que-continua design D4, D5). The conversation decided all of
/// it; this is what opens the stretch.
pub(crate) struct NextStretch<'a> {
    /// The conversation it is a stretch of.
    pub conversation_id: &'a str,
    /// Who opened the conversation: a stretch does not change it.
    pub opened_by: Option<meltemi_proto::OpenedBy>,
    /// Whether a stretch of the conversation ran under a posture of its own.
    /// No stretch is opened of one that did.
    pub own_posture: bool,
    /// The stretch it continues: the last of the conversation.
    pub previous: &'a crate::session_index::SessionRecord,
    /// How it continues it.
    pub continuity: meltemi_proto::Continuity,
    /// The session of the agent to load. `None` opens a new one.
    pub load_session_id: Option<String>,
    /// The instruction that opens it, as the person wrote it.
    pub instruction: &'a str,
    /// The model and the effort it starts with: the last the agent confirmed
    /// in the conversation, or what the start that failed had asked for.
    pub levers: crate::conversation::Levers,
    /// The handoff report that travels at the head of its first prompt, when
    /// it continues the conversation with the record and one travels.
    pub report: Option<String>,
    /// The autonomy a person named for it; `None` keeps the conversation's.
    pub mode: Option<Option<meltemi_proto::AutonomyMode>>,
    /// Whether the caller is staying: answer when the stretch exists.
    pub detach: bool,
    /// Held until the stretch exists and takes instructions, so that a
    /// conversation is opened one stretch at a time.
    pub opening: tokio::sync::OwnedMutexGuard<()>,
}

/// Opens the next stretch of a paused conversation with `instruction` as its
/// prompt: a new session linked to the one it continues (`resumed_from`), in
/// the same conversation. Mirrors `propose`'s session setup and shares the
/// finalizer, so the new stretch is itself directable and continuable.
pub(crate) async fn open_stretch(
    state: &Arc<DaemonState>,
    peer: &Peer,
    next: NextStretch<'_>,
) -> Result<Value, RpcError> {
    use meltemi_proto::{DirectDisposition, SessionDirectResult, SessionState};
    let NextStretch {
        conversation_id,
        opened_by,
        own_posture,
        previous: record,
        continuity,
        load_session_id,
        instruction,
        levers,
        report,
        mode: named,
        detach,
        opening,
    } = next;

    // The stretch opened here is governed by the project's rules and a
    // person's mode. A session that ran under rules of its own (a flow that
    // deliberates and writes nothing, or writes only the method's artifacts)
    // would lose them by being continued this way, and whatever the project
    // allows would be allowed to it. Only its flow gives a session that
    // posture, so it is refused here, before anything exists, however it was
    // reached: resumed, retried or handed off, and whoever a record says
    // opened it (conversacion-que-continua D5).
    if own_posture || record.stretch.own_posture {
        return Err(crate::conversation::own_posture(&record.session_id));
    }

    let project_root = std::path::PathBuf::from(&record.project_root);
    let agent_command = record.agent_command.clone();
    // A resumed lane still runs in its lane, and is still listed with it as its
    // root; it is logged beside the session it resumes, under its project, and
    // the project it uses is that one, never the lane
    // (registro-de-la-sesion-de-calle D2).
    let project_key = crate::worktrees::log_key(&project_root);
    let owner = crate::worktrees::owning_project(&project_root);
    crate::projects::touch(&state.data_dir, owner.as_deref().unwrap_or(&project_root));

    // A lane is configured by its project, as it was when it was dispatched and
    // as its rules are read below: what the project asks to be asked about is
    // in the project's file, which the lane's folder may not hold at all — it
    // was never committed, or it was written after the lane was cut.
    let config = crate::config::Config::load(
        &state.config_dir,
        Some(owner.as_deref().unwrap_or(&project_root)),
    );
    let previous = crate::forge::marker(&state.data_dir, &project_key, &record.session_id);
    let forge = if previous.try_exists().map_err(RpcError::internal)? {
        crate::forge::Launch::new(
            &project_root,
            &agent_command,
            None,
            None,
            Some(&record.session_id),
            None,
        )
        .await
        .map_err(RpcError::internal)?
    } else {
        None
    };
    // Resume under the original subscription even without a Forge binding.
    // Never attach its environment to a different executable or argument list.
    let mut env = Vec::new();
    let mut launch_model = None;
    let mut launch_effort = None;
    // What the agent is asked to confirm on its own announcement once its
    // session is open, before the first prompt. A literal command declares no
    // place for a lever, so both go that way, as when a session is started.
    let mut announced_levers = crate::lever_options::AnnouncedLevers {
        model: levers.model.clone(),
        effort: levers.effort.clone(),
    };
    // Whose adapter pilots it is read from the catalog again, and only for the
    // command that is about to run: a record says what a session was started
    // with, and it is a file.
    let mut own_adapter = false;
    let path_var = std::env::var_os("PATH").unwrap_or_default();
    let bundled_dir = crate::fleet::bundled_dir();
    if let Some(name) = record.profile.as_ref().or(record.agent_id.as_ref()) {
        let mut resolved = crate::levels::resolve_session_agent(
            &config,
            Some(name),
            &path_var,
            bundled_dir.as_deref(),
        )?;
        if resolved.profile != record.profile
            || resolved.agent_id != record.agent_id
            || !matches!(&resolved.launch, crate::levels::Launch::Acp { argv, .. } if argv == &agent_command)
        {
            // Refused before any environment reaches an agent, naming what
            // is missing: it is not continued under another configuration.
            return Err(RpcError::invalid_params(format!(
                "the original launch account or agent command is unavailable: the \
                 configuration `{name}` this conversation ran under is no longer in the fleet, \
                 or no longer launches the same agent command, and it is not continued under \
                 another one"
            )));
        }
        // And it is asked the way the session first came to its agent. One
        // that ran what the project configures carries that id in its record
        // also when a command was pinned beside it, and looking the id up by
        // name would find the entry and not the command.
        own_adapter = match record.source {
            Some(
                meltemi_proto::FleetResolutionSource::Profile
                | meltemi_proto::FleetResolutionSource::Catalog,
            ) => resolved.own_adapter,
            _ => crate::levels::resolve_session_agent(
                &config,
                None,
                &path_var,
                bundled_dir.as_deref(),
            )
            .is_ok_and(|configured| {
                configured.own_adapter
                    && matches!(&configured.launch, crate::levels::Launch::Acp { argv, .. } if argv == &agent_command)
            }),
        };
        // Do not inherit a newly edited profile default on an existing thread:
        // the stretch starts with the model and the effort the conversation
        // had. They are passed to the agent again, by its launch flag or on
        // its announcement, and never left to what `session/load` restores: a
        // session whose process died in the middle of a turn loads with the
        // agent's own default (conversacion-que-continua D8).
        resolved.model = levers.model.clone();
        resolved.effort = levers.effort.clone();
        let mut launch = resolved.with_session_levers(None, None);
        announced_levers = crate::levels::route_levers(&mut launch, &agent_command)?;
        launch_model = launch.model;
        launch_effort = launch.effort;
        env = launch.env;
    } else {
        // It ran under no name: the command its project's configuration
        // pinned. That configuration, read now, is what says what runs. The
        // record only says what ran, and a record is a file: when the two
        // differ, or nothing is configured any more, nothing is launched
        // (conversacion-que-continua D5). A lane is configured by its project.
        let configured = crate::config::Config::load(
            &state.config_dir,
            Some(owner.as_deref().unwrap_or(&project_root)),
        );
        let launches_it = crate::levels::resolve_session_agent(
            &configured,
            None,
            &std::env::var_os("PATH").unwrap_or_default(),
            crate::fleet::bundled_dir().as_deref(),
        )
        .is_ok_and(|resolved| {
            resolved.profile.is_none()
                && resolved.agent_id.is_none()
                && matches!(&resolved.launch, crate::levels::Launch::Acp { argv, .. } if argv == &agent_command)
        });
        if !launches_it {
            return Err(RpcError::invalid_params(
                "the original launch account or agent command is unavailable: the configuration \
                 this conversation ran under (the project's `agent.command`) is no longer there, \
                 or no longer launches the same agent command, and it is not continued with a \
                 command that only its record names",
            ));
        }
    }
    // The conversation continues under the posture it had: a session told to
    // ask about everything does not stop asking by being continued
    // (permisos-sin-ruido D7). With one exception: `full` belongs to the stretch
    // a person declared it for, and a continuation starts in the mode that was
    // in force before it (modo-sin-preguntas D5).
    let had = meltemi_proto::AutonomyMode::kept(record.mode);
    // Unless a person named another as they continued it: that one governs
    // from the first request of the stretch (conversacion-que-continua D8).
    // `full` is not named this way; one that got here is read as none.
    let mode = named.map_or(had, meltemi_proto::AutonomyMode::kept);
    let session_id = uuid::Uuid::new_v4().to_string();
    let reg = state
        .sessions
        .register(
            &session_id,
            agent_command.clone(),
            project_root.display().to_string(),
        )
        .await;
    // The mode it opens in is said with its slot. Its agent is launched after
    // it takes instructions, and until then this is what answers an
    // instruction that names a mode: one that lost the turn to open the
    // stretch and names another is refused, never queued under this one.
    state.sessions.opens_in(&session_id, mode).await;
    let mut log =
        crate::session_log::SessionLog::create(&state.data_dir, &project_key, &session_id)
            .map_err(RpcError::internal)?
            .streaming(state.events.clone(), peer.connection_id(), &session_id)
            .in_conversation(conversation_id);
    let _ = log.append(meltemi_proto::SessionEventKind::SessionStarted {
        resumed_from: Some(record.session_id.clone()),
        mode,
        session_id: session_id.clone(),
        agent_command: agent_command.clone(),
        project_root: record.project_root.clone(),
        // The same conversation continues, so it keeps its name (design D5).
        title: record.title.clone(),
        stretch: meltemi_proto::Stretch::continuing(conversation_id, continuity, opened_by)
            .starting_with(levers.model.clone(), levers.effort.clone()),
    });
    if crate::session_index::ended_in_full(&state.data_dir, &project_key, &record.session_id) {
        // Said in the log, so that every surface can say it: this conversation
        // ran in `full`, and this session does not.
        let _ = log.append(meltemi_proto::SessionEventKind::AutonomyChanged {
            from: Some(meltemi_proto::AutonomyMode::Full),
            to: had,
            until: None,
            declared_by: None,
            cause: Some(meltemi_proto::AutonomyExit::Resumed),
            granted: None,
        });
    }
    if named.is_some() && mode != had {
        // On the record: the mode the conversation had, the one it continues
        // in, and the client that asked.
        let _ = log.append(meltemi_proto::SessionEventKind::AutonomyChanged {
            from: had,
            to: mode,
            until: None,
            declared_by: Some(state.clients.name_of(peer.connection_id())),
            cause: None,
            granted: None,
        });
    }
    let log = Arc::new(tokio::sync::Mutex::new(log));
    let instruction_queue = state
        .sessions
        .enable_direction(&session_id, log.clone())
        .await;
    // Accepted is on the record before the agent is launched
    // (conversacion-que-continua D6), with the report that travels with it.
    state
        .sessions
        .opened_with_report(&session_id, instruction, report.clone())
        .await;
    // It joins its conversation once it can take an instruction and says its
    // mode, and not before: an instruction that names the conversation finds
    // either nothing alive, and waits its turn to open it, or a stretch it
    // can be queued in or refused by.
    state
        .sessions
        .set_conversation(&session_id, conversation_id)
        .await;
    // The stretch exists and takes instructions: whoever was waiting to
    // continue this conversation now finds it alive, and queues in it.
    drop(opening);
    state
        .sessions
        .set_state(&session_id, SessionState::Active)
        .await;

    // A start record so a crash mid-resume leaves the session interrupted, and
    // the resume linkage is visible even before the turn completes.
    let started_at = crate::clock::now_rfc3339();
    let _ = crate::session_index::append(
        &state.data_dir,
        &project_key,
        &crate::session_index::SessionRecord {
            session_id: session_id.clone(),
            agent_command: agent_command.clone(),
            project_root: record.project_root.clone(),
            level: record.level,
            started_at: started_at.clone(),
            ended_at: None,
            final_status: None,
            agent_session_id: None,
            supports_load: false,
            resumed_from: Some(record.session_id.clone()),
            // A resume runs the same agent and subscription it resumed.
            agent_id: record.agent_id.clone(),
            profile: record.profile.clone(),
            mode,
            model: launch_model.clone(),
            effort: launch_effort.clone(),
            source: record.source,
            // And continues the same conversation, so it keeps its name rather
            // than deriving a second one from the continuation (design D5).
            title: record.title.clone(),
            stretch: crate::session_index::StretchFacts {
                conversation_id: Some(conversation_id.to_string()),
                continuity: Some(continuity),
                opened_by,
                ..crate::session_index::StretchFacts::default()
            },
        },
    );

    // A restore point, taken as when the conversation was opened: without one
    // a mode has nothing to undo a deletion with, and asks about it again. A
    // session a flow opened is continued as it always was
    // (conversacion-que-continua D8).
    let restore_point = if opened_by == Some(meltemi_proto::OpenedBy::Person) {
        crate::conversation::restore_point(&project_root, &session_id, record, &log).await
    } else {
        None
    };

    let governance = crate::governance::Governance::new(
        crate::tree::SessionTree::new(&project_root, Some(&state.config_dir))
            .keeping(&state.data_dir),
        owner.as_deref().unwrap_or(&project_root),
        crate::permissions::load_rules(
            &state.config_dir,
            // A lane is governed by its project, as it was when it was opened.
            Some(owner.as_deref().unwrap_or(&project_root)),
        ),
        crate::governance::Posture {
            mode,
            // What a mode may delete depends on the restore point just taken.
            restorable: restore_point.is_some(),
            reads_ask: config.project_reads_ask,
            internals: crate::governance::Internals {
                own_adapter,
                ask: config.internal_tools_ask,
            },
        },
    );
    // The rules a person made for this conversation still govern, while this
    // daemon is the one that ran the stretch being continued. They come from
    // its memory: no log and no file gives one back (conversacion-que-continua
    // D8). And they are handed over only when this stretch runs as that one
    // ran: where it is about to run and what it is about to launch are said
    // here, from what is launched, and compared with what the daemon kept
    // when it closed the other. The record that led here decides neither.
    let runs_as = crate::session::RanAs::new(
        governance.project(),
        &project_root,
        record.profile.clone(),
        record.agent_id.clone(),
        agent_command.clone(),
    );
    for rule in state
        .sessions
        .take_session_rules(conversation_id, &record.session_id, &runs_as)
    {
        governance.add(&rule);
    }

    let edit_scope = state.edits.enter(&project_root, &session_id, log.clone());
    // How the answer names what happened: the agent remembers only when its
    // own session was loaded.
    let disposition = match continuity {
        meltemi_proto::Continuity::Resumed => DirectDisposition::Resumed,
        meltemi_proto::Continuity::Retried => DirectDisposition::Retried,
        meltemi_proto::Continuity::HandedOff => DirectDisposition::HandedOff,
    };
    let previous_id = record.session_id.clone();

    // Everything the run needs, OWNED, so the same block can be awaited here or
    // handed to a task: the stretch already exists — registered, logged, its
    // `session_started` published — which is what makes answering early
    // truthful (conversacion-que-continua D4).
    let run = {
        let state = Arc::clone(state);
        let peer = peer.clone();
        let record = record.clone();
        let session_id = session_id.clone();
        let conversation_id = conversation_id.to_string();
        // The report travels at the head of the first prompt: what a new
        // session of the agent is told before it is asked anything.
        let prompt = match &report {
            Some(report) => format!("{report}\n\n{instruction}"),
            None => instruction.to_string(),
        };
        async move {
            let outcome = crate::acp::run_session(crate::acp::SessionParams {
                agent_command: agent_command.clone(),
                project_root: project_root.clone(),
                prompt,
                meltemi_session_id: session_id.clone(),
                peer: peer.clone(),
                log: log.clone(),
                cancel: reg.cancel,
                cancelled: reg.cancelled,
                in_flight: reg.in_flight,
                // A continued conversation waits for its next instruction only
                // for a caller who is staying. One that awaits the result asked
                // for a turn, and parking on its behalf would hang the very
                // call that asked (sesion-que-espera design D2).
                idle_timeout: if detach {
                    config.idle_timeout()
                } else {
                    std::time::Duration::ZERO
                },
                max_idle_sessions: config.max_idle_sessions(),
                wait: config.interactive_wait(),
                no_client_grace: config.no_client_grace(),
                clients: state.clients.clone(),
                sessions: state.sessions.clone(),
                governance,
                pending: state.pending.clone(),
                // The heart of resume: load the agent's prior session instead of
                // a new one (only honored if the agent re-announces load
                // support). A retry has none to load, and opens a new one.
                forge,
                load_session_id,
                // The servers the project declares, as when a session is
                // opened; a managed load adds its locked Diagrams destination
                // in the ACP projection.
                mcp_servers: config.mcp_servers.clone(),
                env,
                // The new stretch is itself directable.
                instruction_queue,
                edit_scope: Some(edit_scope.handle()),
                // What already governed, asked of the agent again and
                // confirmed by its answer before the first prompt.
                announced_levers,
                lever_wait: config.lever_wait(),
            })
            .await;

            let ctx = crate::session_finalize::SessionContext {
                mode,
                data_dir: &state.data_dir,
                sessions: &state.sessions,
                log: &log,
                project_key: &project_key,
                session_id: &session_id,
                agent_command: &agent_command,
                project_root: &record.project_root,
                level: record.level,
                started_at: &started_at,
                resumed_from: Some(record.session_id.clone()),
                agent_id: record.agent_id.clone(),
                profile: record.profile.clone(),
                source: record.source,
                model: launch_model,
                effort: launch_effort,
            };
            match outcome {
                Ok(crate::acp::SessionRun::Ran(session_outcome)) => {
                    let fin = crate::session_finalize::finalize_ok(&ctx, session_outcome).await;
                    let result = SessionDirectResult {
                        disposition,
                        session_id: session_id.clone(),
                        resumed_from: Some(record.session_id.clone()),
                        queue_position: None,
                        status: Some(fin.status),
                        denied_permissions: fin.denied_permissions,
                        empty_turn: fin.empty_turn,
                        conversation_id: Some(conversation_id),
                    };
                    Ok(serde_json::to_value(result).expect("SessionDirectResult serializes"))
                }
                Ok(crate::acp::SessionRun::LeverRefused(refusal)) => {
                    crate::session_finalize::finalize_refused(&ctx).await;
                    Err(crate::lever_options::refused_error(refusal))
                }
                Err(e) => {
                    crate::session_finalize::finalize_err(
                        &ctx,
                        "agent_session_failed",
                        e.to_string(),
                    )
                    .await;
                    Err(RpcError::application(
                        error_codes::AGENT_SPAWN_FAILED,
                        "resume failed",
                        "agent_session_failed",
                        e.to_string(),
                        Some("Check that the agent still runs and supports session load.".into()),
                    ))
                }
            }
        }
    };

    if !detach {
        // Attached: the caller asked for the outcome of the turn, and waits.
        return run.await;
    }

    // Detached: the stretch runs on its own task and reports through the event
    // stream. The answer carries no `status`, because the turn has not
    // happened: what became of the stretch is in its log.
    tokio::spawn(async move {
        match run.await {
            Ok(_) => {}
            Err(error) if error.code == error_codes::CONFIG_OPTION_NOT_ANNOUNCED => {
                tracing::info!(%error, "a continued conversation refused a lever when it opened");
            }
            Err(error) => tracing::warn!(?error, "a continued conversation ended with an error"),
        }
    });
    let result = SessionDirectResult {
        disposition,
        session_id,
        resumed_from: Some(previous_id),
        queue_position: None,
        status: None,
        denied_permissions: 0,
        empty_turn: false,
        conversation_id: Some(conversation_id.to_string()),
    };
    Ok(serde_json::to_value(result).expect("SessionDirectResult serializes"))
}

/// The reasons a subscription is refused for, as the contract names them.
use meltemi_proto::SubscriptionRefusalReason as Refusal;

/// A `SUBSCRIPTION_REFUSED` (2005) with its remedy: not-linkable is a
/// different fact from not-detected, and the remedy differs with the cause.
///
/// The reason travels as data beside the prose, with the field it is about, so
/// a surface can say it in its own language where the person is looking
/// (flota-en-arbol design D5). The prose stays for whoever does not know the
/// reason: an older client, a log, a script.
fn subscription_refused(reason: Refusal, detail: String, remedy: &str) -> RpcError {
    let data = meltemi_proto::ErrorData {
        kind: "subscription_refused".into(),
        detail,
        remedy: Some(remedy.to_string()),
        candidates: None,
        lever_refused: None,
        subscription_refused: Some(reason.into()),
    };
    RpcError {
        code: error_codes::SUBSCRIPTION_REFUSED,
        message: "subscription refused".into(),
        data: Some(serde_json::to_value(data).expect("ErrorData serializes")),
    }
}

/// Whether two configurations would read the same on screen: their visible
/// names, compared without regard to case.
fn same_visible_name(a: &str, b: &str) -> bool {
    a.to_lowercase() == b.to_lowercase()
}

/// `subscription/link`: link a named subscription of a catalog agent
/// (vincular-suscripciones D1/D3/D4/D5). Writes a launch profile whose env
/// pins the entry's declared auth-context variable to a fresh directory, and
/// answers with the composed login gesture Meltemi never runs. The context
/// directory is created empty and never read afterwards (fair play); relinking
/// a name whose directory survived an unlink reuses it untouched.
///
/// The configuration is named by a free `label`, from which the identifier is
/// derived here and nowhere else, or by the identifier itself in `name`, as
/// every client did before free names. With `dryRun` every rule and every
/// refusal applies and nothing is created (flota-en-arbol design D4).
async fn handle_subscription_link(
    params: Value,
    state: &Arc<DaemonState>,
) -> Result<Value, RpcError> {
    use crate::subscriptions::LabelError;
    use meltemi_proto::{LoginGesture, SubscriptionLinkParams, SubscriptionLinkResult};

    let params: SubscriptionLinkParams = serde_json::from_value(params)
        .map_err(|e| RpcError::invalid_params(format!("subscription/link: {e}")))?;

    // The free name first: it is what the person wrote, and what is wrong with
    // it has nothing to do with the catalog.
    let label = match params
        .label
        .as_deref()
        .map(crate::subscriptions::clean_label)
    {
        Some(Ok(label)) => Some(label),
        Some(Err(LabelError::Empty)) => {
            return Err(subscription_refused(
                Refusal::LabelEmpty,
                "the configuration has no name".into(),
                "Give it a name: 1 to 60 characters on a single line.",
            ));
        }
        Some(Err(LabelError::TooLong)) => {
            return Err(subscription_refused(
                Refusal::LabelTooLong,
                format!(
                    "the name is longer than {} characters",
                    crate::subscriptions::LABEL_MAX_CHARS
                ),
                "Use a shorter name.",
            ));
        }
        Some(Err(LabelError::Invalid)) => {
            return Err(subscription_refused(
                Refusal::LabelInvalid,
                "the name holds a line break or another control character".into(),
                "Write the name on a single line.",
            ));
        }
        None => None,
    };
    if label.is_none() && params.name.is_none() {
        return Err(subscription_refused(
            Refusal::LabelEmpty,
            "the configuration has no name".into(),
            "Send `label`, a free name, or `name`, the identifier to use.",
        ));
    }

    // An identifier the client fixes becomes a directory: refuse before
    // anything exists.
    if let Some(name) = &params.name
        && !crate::subscriptions::is_valid_id(name)
    {
        return Err(subscription_refused(
            Refusal::NameInvalid,
            format!("`{name}` is not a valid link name"),
            "Use kebab-case: lowercase letters, digits and single hyphens (e.g. `work`, `personal-2`), and not a device name Windows reserves.",
        ));
    }

    // The entry must exist and declare its auth-context variable — that
    // knowledge is registry data, never code (D3).
    let _store = state.subscription_store.lock().await;
    let config = crate::config::Config::load(&state.config_dir, None);
    let catalog = crate::fleet::build_catalog(&config);
    let Some(entry) = catalog.entries.iter().find(|e| e.id == params.agent) else {
        return Err(subscription_refused(
            Refusal::AgentUnknown,
            format!("`{}` is not in the fleet catalog", params.agent),
            "List the catalog with `meltemi fleet` and link one of its ids.",
        ));
    };
    let var = match (&entry.auth_context_var, params.context_var) {
        (Some(var), _) => var.clone(),
        (None, Some(var)) if crate::subscriptions::is_context_var(&var) => var,
        (None, Some(var)) => {
            return Err(subscription_refused(
                Refusal::ContextVarInvalid,
                format!("`{var}` is not a provider context variable"),
                "Use the variable the provider documents: capital letters, digits and underscores, not one of Meltemi's own.",
            ));
        }
        (None, None) => {
            return Err(subscription_refused(
                Refusal::ContextVarRequired,
                format!("{} needs a valid provider context variable", params.agent),
                "Enter the provider's documented directory override, or define the profile in config.toml ([[fleet.profile]]).",
            ));
        }
    };

    // The identifier: the client's own, which must be free, or the one derived
    // from the free name, which is made free.
    let is_agent = |id: &str| catalog.entries.iter().any(|agent| agent.id == id);
    let is_profile = |id: &str| config.fleet_profiles.iter().any(|p| p.name == id);
    let id = match &params.name {
        Some(name) if is_agent(name) => {
            return Err(subscription_refused(
                Refusal::NameTaken,
                format!("{name} already names a fleet agent"),
                "Choose a different profile name.",
            ));
        }
        Some(name) if is_profile(name) => {
            return Err(subscription_refused(
                Refusal::NameTaken,
                format!("{name} already names a launch profile"),
                "Unlink it first, if managed by Meltemi, or pick another name.",
            ));
        }
        Some(name) => name.clone(),
        None => crate::subscriptions::derive_id(label.as_deref().unwrap_or_default(), |id| {
            is_agent(id) || is_profile(id)
        }),
    };

    // Two configurations of one agent that read the same cannot be told apart
    // in a list; between agents the agent's own name tells them apart.
    let visible = label.clone().unwrap_or_else(|| id.clone());
    if config
        .fleet_profiles
        .iter()
        .any(|p| p.agent == params.agent && same_visible_name(p.display_name(), &visible))
    {
        return Err(subscription_refused(
            Refusal::LabelTaken,
            format!(
                "{} already has a configuration called `{visible}`",
                entry.name
            ),
            "Choose a different name, or rename the other one.",
        ));
    }

    // The context directory: created empty, owned by the provider's binary
    // from here on. A directory that already exists (a relinked name) is
    // reused untouched — whatever the provider stored there is not ours. The
    // daemon asks only whether it is there; it never lists or opens it.
    let context_dir = state.data_dir.join("subscriptions").join(&id);
    let reuses_context_dir = context_dir.is_dir();
    let value = context_dir.display().to_string();

    if !params.dry_run {
        std::fs::create_dir_all(&context_dir).map_err(RpcError::internal)?;

        // Persist the profile. A taken name refuses; the store never
        // overwrites. A name equal to the identifier is not written twice.
        let profile = crate::config::FleetProfile {
            name: id.clone(),
            label: label.clone().filter(|label| *label != id),
            agent: params.agent.clone(),
            env: vec![(var.clone(), value.clone())],
            ..Default::default()
        };
        match crate::subscriptions::add(&state.config_dir, profile) {
            Ok(()) => {}
            Err(crate::subscriptions::AddError::AlreadyLinked) => {
                return Err(subscription_refused(
                    Refusal::NameTaken,
                    format!("`{id}` is already linked"),
                    "Unlink it first (`meltemi unlink <name>`) or pick another name.",
                ));
            }
            Err(crate::subscriptions::AddError::Storage(error)) => {
                return Err(RpcError::internal(error));
            }
            Err(crate::subscriptions::AddError::InvalidName) => {
                return Err(subscription_refused(
                    Refusal::NameInvalid,
                    format!("`{id}` is not a valid link name"),
                    "Use kebab-case: lowercase letters, digits and single hyphens.",
                ));
            }
            Err(crate::subscriptions::AddError::InvalidLabel(_)) => {
                return Err(subscription_refused(
                    Refusal::LabelInvalid,
                    "the name of the configuration cannot be stored".into(),
                    "Use 1 to 60 characters on a single line.",
                ));
            }
        }
    }

    // The composed login gesture: data for the human to run. The daemon never
    // runs it and never checks whether it was run (fair play).
    let posix_value = value.replace('\'', "'\\''");
    let powershell_value = value.replace('\'', "''");
    let (hint, posix, powershell) = match &entry.login_hint {
        Some(command) => (
            command.clone(),
            format!("{var}='{posix_value}' {command}"),
            format!("$env:{var} = '{powershell_value}'; {command}"),
        ),
        None => (
            "Run the provider's official login after setting its context directory.".into(),
            format!("export {var}='{posix_value}'"),
            format!("$env:{var} = '{powershell_value}'"),
        ),
    };
    let gesture = LoginGesture {
        var,
        value,
        hint,
        posix,
        powershell,
    };
    let result = SubscriptionLinkResult {
        profile: id,
        agent: params.agent,
        gesture,
        label: Some(visible),
        reuses_context_dir,
        dry_run: params.dry_run,
    };
    Ok(serde_json::to_value(result).expect("SubscriptionLinkResult serializes"))
}

/// `subscription/unlink`: undo a linked subscription (vincular-suscripciones
/// D2/D4). Removes the profile from the daemon-owned store only — a
/// hand-written profile refuses with its remedy — and NEVER deletes the
/// context directory: whatever the provider stored there is not Meltemi's to
/// destroy. The response names the path left behind.
async fn handle_subscription_unlink(
    params: Value,
    state: &Arc<DaemonState>,
) -> Result<Value, RpcError> {
    use meltemi_proto::{SubscriptionUnlinkParams, SubscriptionUnlinkResult};

    let params: SubscriptionUnlinkParams = serde_json::from_value(params)
        .map_err(|e| RpcError::invalid_params(format!("subscription/unlink: {e}")))?;

    let _store = state.subscription_store.lock().await;
    match crate::subscriptions::remove(&state.config_dir, &params.name)
        .map_err(RpcError::internal)?
    {
        Some(removed) => {
            let context_dir = removed
                .env
                .first()
                .map(|(_, v)| v.clone())
                .unwrap_or_default();
            let result = SubscriptionUnlinkResult {
                profile: removed.name,
                context_dir,
            };
            Ok(serde_json::to_value(result).expect("SubscriptionUnlinkResult serializes"))
        }
        None => {
            // Not in the store. A hand-written homonym is the user's, not ours.
            let config = crate::config::Config::load(&state.config_dir, None);
            if config.fleet_profiles.iter().any(|p| p.name == params.name) {
                Err(subscription_refused(
                    Refusal::HandWritten,
                    format!(
                        "`{}` lives in hand-written configuration, not in the linked store",
                        params.name
                    ),
                    "Edit it in your config.toml ([[fleet.profile]]); unlink only removes links.",
                ))
            } else {
                Err(subscription_refused(
                    Refusal::NotFound,
                    format!("no link named `{}`", params.name),
                    "List the fleet with `meltemi fleet` to see the linked profiles.",
                ))
            }
        }
    }
}

/// `subscription/rename`: give a linked subscription another free name
/// (flota-en-arbol design D4). The name changes and nothing else does: session
/// records cite the identifier, and the provider's CLI signed in to the
/// directory that identifier names, so neither moves. Only the daemon-owned
/// store is written; a profile declared by hand refuses with the file it is
/// changed in.
async fn handle_subscription_rename(
    params: Value,
    state: &Arc<DaemonState>,
) -> Result<Value, RpcError> {
    use crate::config::ProfileOrigin;
    use crate::subscriptions::{LabelError, RenameError};
    use meltemi_proto::{SubscriptionRenameParams, SubscriptionRenameResult};

    let params: SubscriptionRenameParams = serde_json::from_value(params)
        .map_err(|e| RpcError::invalid_params(format!("subscription/rename: {e}")))?;

    let _store = state.subscription_store.lock().await;
    let config = crate::config::Config::load(&state.config_dir, None);
    // The profile every other part of the daemon resolves under that name: a
    // hand-written homonym of a link is the user's, and so is its name.
    let Some(current) = config.fleet_profiles.iter().find(|p| p.name == params.name) else {
        return Err(subscription_refused(
            Refusal::NotFound,
            format!("no configuration named `{}`", params.name),
            "List the fleet with `meltemi fleet` to see the configurations and their identifiers.",
        ));
    };
    if current.origin != ProfileOrigin::Managed {
        return Err(subscription_refused(
            Refusal::HandWritten,
            format!(
                "`{}` lives in hand-written configuration, not in the linked store",
                params.name
            ),
            &format!(
                "Change its `label` in {} ([[fleet.profile]]); rename only changes configurations created from Meltemi.",
                state.config_dir.join("config.toml").display()
            ),
        ));
    }

    let refuse_label = |error: LabelError| match error {
        LabelError::Empty => subscription_refused(
            Refusal::LabelEmpty,
            "the configuration has no name".into(),
            "Give it a name: 1 to 60 characters on a single line.",
        ),
        LabelError::TooLong => subscription_refused(
            Refusal::LabelTooLong,
            format!(
                "the name is longer than {} characters",
                crate::subscriptions::LABEL_MAX_CHARS
            ),
            "Use a shorter name.",
        ),
        LabelError::Invalid => subscription_refused(
            Refusal::LabelInvalid,
            "the name holds a line break or another control character".into(),
            "Write the name on a single line.",
        ),
    };
    let label = crate::subscriptions::clean_label(&params.label).map_err(refuse_label)?;
    if config.fleet_profiles.iter().any(|p| {
        p.name != current.name
            && p.agent == current.agent
            && same_visible_name(p.display_name(), &label)
    }) {
        return Err(subscription_refused(
            Refusal::LabelTaken,
            format!(
                "`{}` already has a configuration called `{label}`",
                current.agent
            ),
            "Choose a different name, or rename the other one.",
        ));
    }

    match crate::subscriptions::rename(&state.config_dir, &params.name, &label) {
        Ok(renamed) => {
            let result = SubscriptionRenameResult {
                label: renamed.display_name().to_string(),
                profile: renamed.name,
                agent: renamed.agent,
            };
            Ok(serde_json::to_value(result).expect("SubscriptionRenameResult serializes"))
        }
        Err(RenameError::InvalidLabel(error)) => Err(refuse_label(error)),
        Err(RenameError::NotLinked) => Err(subscription_refused(
            Refusal::NotFound,
            format!("no configuration named `{}`", params.name),
            "List the fleet with `meltemi fleet` to see the configurations and their identifiers.",
        )),
        Err(RenameError::Storage(error)) => Err(RpcError::internal(error)),
    }
}

/// `session/log`: a paginated slice of a session's JSONL log, so a thin client
/// never reads the daemon's disk. The session id must be a safe filename.
async fn handle_session_log(params: Value, state: &Arc<DaemonState>) -> Result<Value, RpcError> {
    use meltemi_proto::{SessionLogParams, SessionLogResult};

    let params: SessionLogParams = serde_json::from_value(params)
        .map_err(|e| RpcError::invalid_params(format!("session/log: {e}")))?;

    if !is_safe_session_id(&params.session_id) {
        return Err(RpcError::invalid_params("session/log: invalid session id"));
    }
    // A lane's session is listed with the lane as its root and logged under its
    // project's key; this reads it either way (registro-de-la-sesion-de-calle).
    let key = crate::worktrees::log_key(std::path::Path::new(&params.project_root));
    let path = crate::session_index::sessions_dir(&state.data_dir, &key)
        .join(format!("{}.jsonl", params.session_id));

    let contents = std::fs::read_to_string(&path).unwrap_or_default();
    let all: Vec<&str> = contents.lines().collect();
    let total = all.len();
    let offset = params.offset.unwrap_or(0) as usize;
    let limit = params.limit.map(|l| l as usize).unwrap_or(SESSION_LOG_PAGE);
    let (start, end) = page_bounds(total, offset, limit);
    let lines: Vec<String> = all[start..end].iter().map(|s| (*s).to_string()).collect();

    let result = SessionLogResult {
        session_id: params.session_id,
        total: total as u32,
        offset: start as u32,
        lines,
    };
    Ok(serde_json::to_value(result).expect("SessionLogResult serializes"))
}

/// The clamped `[start, end)` line range for a `session/log` page: `offset` is
/// clamped into the log, and the window never runs past the end.
fn page_bounds(total: usize, offset: usize, limit: usize) -> (usize, usize) {
    let start = offset.min(total);
    let end = start.saturating_add(limit).min(total);
    (start, end)
}

/// Whether a session id is a safe filename component (no traversal): the id
/// the daemon mints is a UUID, so restrict to that alphabet.
fn is_safe_session_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 128
        && id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

/// `context/project`: compile the project's artifacts and write every declared
/// target inside its managed block, reporting each destination and fingerprint.
async fn handle_context_project(
    params: Value,
    state: &Arc<DaemonState>,
) -> Result<Value, RpcError> {
    let params: meltemi_proto::ContextProjectParams = serde_json::from_value(params)
        .map_err(|e| RpcError::invalid_params(format!("context/project: {e}")))?;
    let project_root = PathBuf::from(&params.project_root);
    if !project_root.is_dir() {
        return Err(RpcError::application(
            error_codes::PROJECT_ROOT_INVALID,
            "invalid project root",
            "project_root_invalid",
            format!("`{}` is not an existing directory", project_root.display()),
            Some("Pass the absolute path to an existing repository root.".into()),
        ));
    }
    // Resolving a project's context by contract is real use of that project, and
    // the requirement names it as a registration moment alongside a session
    // start (multiproyecto-suscripciones D3). Still no disk walk: only what the
    // caller pointed at.
    crate::projects::touch(&state.data_dir, &project_root);
    // A configured level-4 agent contributes its instruction file as a target
    // (projection is its only integration channel).
    let config = crate::config::Config::load(&state.config_dir, Some(&project_root));
    let l4 = crate::levels::l4_target_for(&config);
    let known = crate::harness::known_agent_ids(&config);
    let written = crate::context::project_and_write_with(&project_root, l4.as_deref(), &known)
        .map_err(RpcError::internal)?;
    // Consent given in this call is recorded BEFORE the user-scope projection
    // runs, so what the caller just agreed to is what gets written — and so a
    // failure halfway leaves consent granted rather than a file half written
    // under a consent nobody stored.
    if !params.consent_user_scope.is_empty() {
        let asked: std::collections::BTreeSet<String> =
            params.consent_user_scope.iter().cloned().collect();
        crate::user_scope::record_consent(&state.config_dir, &asked).map_err(RpcError::internal)?;
    }
    let user_targets = crate::user_scope::project_user_scope(&state.config_dir, &known)
        .map_err(RpcError::internal)?
        .into_iter()
        .map(|written| {
            use crate::user_scope::UserState;
            use meltemi_proto::{UserScopeState, UserScopeTarget};
            let (state, overridden_by) = match written.state {
                UserState::Written => (UserScopeState::Written, None),
                UserState::Unchanged => (UserScopeState::Unchanged, None),
                UserState::AwaitingConsent => (UserScopeState::AwaitingConsent, None),
                UserState::IgnoredByAgent { overridden_by } => {
                    (UserScopeState::IgnoredByAgent, Some(overridden_by))
                }
            };
            UserScopeTarget {
                agent: written.agent,
                path: written.path.display().to_string(),
                state,
                overridden_by,
            }
        })
        .collect();

    let result = meltemi_proto::ContextProjectResult {
        targets: written.into_iter().map(Into::into).collect(),
        user_targets,
    };
    Ok(serde_json::to_value(result).expect("ContextProjectResult serializes"))
}

/// `permission/pending`: the current queue snapshot (survives reconnection).
async fn handle_permission_pending(state: &Arc<DaemonState>) -> Result<Value, RpcError> {
    let result = PermissionPendingResult {
        pending: state
            .delegation
            .permission_snapshot(state.pending.snapshot().await)
            .await,
    };
    Ok(serde_json::to_value(result).expect("PermissionPendingResult serializes"))
}

/// `permission/decide`: resolve a pending request by id (first-wins), and make
/// the rule that came with the decision.
///
/// The rule is one the request offered, or nothing is decided: what a person
/// confirmed is what their surface showed them, and the surfaces show the
/// daemon's offers (permisos-sin-ruido D5).
async fn handle_permission_decide(
    params: Value,
    state: &Arc<DaemonState>,
) -> Result<Value, RpcError> {
    let params: PermissionDecideParams = serde_json::from_value(params)
        .map_err(|e| RpcError::invalid_params(format!("permission/decide: {e}")))?;
    let session_id = state.pending.session_of(&params.request_id).await;

    let mut making = None;
    if let Some(rule) = params.persist_rule {
        match state
            .pending
            .can_make(&params.request_id, params.option_id.as_deref(), &rule)
            .await
        {
            Some(true) => making = Making::begin(state, session_id.as_deref(), rule).await,
            Some(false) => {
                return Err(RpcError::invalid_params(
                    "permission/decide: this request does not offer that rule with that option, \
                     so nothing was decided",
                ));
            }
            // Resolved by somebody else: `decide` says so below.
            None => {}
        }
    }

    // A losing race is not an error: the caller learns it via `status`.
    let status = state
        .pending
        .decide(&params.request_id, params.option_id)
        .await;
    let mut result = PermissionDecideResult {
        status,
        rule_saved: None,
        rule_file: None,
        rule_accepted: None,
    };
    match making {
        Some(making) if status == meltemi_proto::PermissionDecideStatus::Applied => {
            let kept = making.keep(state, &params.request_id).await;
            result.rule_saved = Some(kept.saved);
            result.rule_file = kept.file;
            result.rule_accepted = kept.accepted;
        }
        // Somebody else decided first, and their decision made no rule.
        Some(making) => making.undo(),
        None => {}
    }
    Ok(serde_json::to_value(result).expect("PermissionDecideResult serializes"))
}

/// A rule being made while a request is decided.
///
/// It is put in force **before** the request is resolved, because the agent's
/// next call can arrive before anything after it runs; and written to its file
/// after, because a rule must not outlive a decision that was never taken.
struct Making {
    rule: meltemi_proto::PermissionRule,
    /// The session it was decided in.
    session: crate::session::Governed,
    /// The sessions it was put in force in, with their ids.
    reached: Vec<(String, crate::session::Governed)>,
}

impl Making {
    /// Puts the rule in force in every live session it reaches.
    async fn begin(
        state: &Arc<DaemonState>,
        session_id: Option<&str>,
        rule: meltemi_proto::PermissionRule,
    ) -> Option<Self> {
        let session_id = session_id?;
        let session = state.sessions.governed(session_id).await?;
        let mut reached = if rule.scope == meltemi_proto::PermissionRuleScope::Session {
            vec![(session_id.to_string(), session.clone())]
        } else {
            let project = crate::paths::project_key(session.governance.project());
            let mut all = state.sessions.all_governed().await;
            all.retain(|(_, other)| {
                crate::paths::project_key(other.governance.project()) == project
            });
            all
        };
        reached.retain(|(_, other)| other.governance.add(&rule));
        Some(Self {
            rule,
            session,
            reached,
        })
    }

    /// Takes the rule back out of force where this put it.
    fn undo(self) {
        for (_, session) in self.reached {
            session.governance.forget(&self.rule);
        }
    }

    /// Writes the rule where its scope says, records it, and resolves what was
    /// waiting for it. Answers whether it was kept, its file, and of a rule of
    /// the project whether it was accepted on this machine.
    ///
    /// A rule of the project is the person's from the moment they make it, so
    /// it is accepted in the same step (reglas-de-un-repositorio-ajeno D4). One
    /// the file already has, waiting or not, is not written a second time.
    async fn keep(self, state: &Arc<DaemonState>, request_id: &str) -> Kept {
        let project = self.session.governance.project().to_path_buf();
        let file = crate::permissions::file_of(self.rule.scope, &state.config_dir, &project);
        let there = self.rule.scope == meltemi_proto::PermissionRuleScope::Project
            && crate::permissions::project_rules(&project)
                .rules
                .iter()
                .any(|known| crate::accepted_rules::same(known, &self.rule));
        let saved = there
            || file.as_ref().is_none_or(|file| {
                crate::permissions::write_rule(file, &self.rule)
                    .inspect_err(|error| {
                        tracing::warn!(%error, file = %file.display(), "a permission rule was not written");
                    })
                    .is_ok()
            });
        // Accepted only once it is in the file: an acceptance of a rule the
        // file does not have would accept it the day somebody wrote it there.
        let accepted = (self.rule.scope == meltemi_proto::PermissionRuleScope::Project && saved)
            .then(|| {
                crate::accepted_rules::accept_created(&state.config_dir, &project, &self.rule)
                    .inspect_err(|error| {
                        tracing::warn!(%error, "a rule made from a decision was not accepted");
                    })
                    .is_ok()
            });
        let file = file.map(|file| file.display().to_string());
        append(
            &self.session.log,
            meltemi_proto::SessionEventKind::PermissionRuleAdded {
                rule: self.rule,
                request_id: request_id.to_string(),
                file: file.clone(),
                saved,
            },
        )
        .await;
        for (session_id, session) in self.reached {
            state.pending.settle(&session_id, &session.governance).await;
        }
        Kept {
            saved,
            file,
            accepted,
        }
    }
}

/// What became of a rule made with a decision.
struct Kept {
    saved: bool,
    file: Option<String>,
    /// Of a rule of the project that was written: whether it was accepted on
    /// this machine. `false` says the next session will ask for it.
    accepted: Option<bool>,
}

/// What governs a live session, or the refusal that it is not one.
async fn live_governance(
    state: &Arc<DaemonState>,
    method: &str,
    session_id: &str,
) -> Result<crate::session::Governed, RpcError> {
    if !is_safe_session_id(session_id) {
        return Err(RpcError::invalid_params(format!(
            "{method}: invalid session id"
        )));
    }
    state.sessions.governed(session_id).await.ok_or_else(|| {
        RpcError::application(
            error_codes::SESSION_NOT_FOUND,
            "no live session to govern",
            "session_not_found",
            format!("`{session_id}` is not a live session"),
            Some("start or resume the session first".into()),
        )
    })
}

/// `permission/rules`: the mode and the rules that reach a live session.
async fn handle_permission_rules(
    params: Value,
    state: &Arc<DaemonState>,
) -> Result<Value, RpcError> {
    use meltemi_proto::{PermissionRulesParams, PermissionRulesResult, ReachingRule};
    let params: PermissionRulesParams = serde_json::from_value(params)
        .map_err(|e| RpcError::invalid_params(format!("permission/rules: {e}")))?;
    let session = live_governance(state, methods::PERMISSION_RULES, &params.session_id).await?;
    let governance = &session.governance;
    let rules = if governance.is_fixed() {
        Vec::new()
    } else {
        governance.rules()
    };
    let full = governance.full();
    let result = PermissionRulesResult {
        mode: governance.mode(),
        until: full.map(|(until, _)| until),
        returns_to: full.and_then(|(_, mode)| mode),
        rules: rules
            .into_iter()
            .map(|rule| ReachingRule {
                file: crate::permissions::file_of(
                    rule.scope,
                    &state.config_dir,
                    governance.project(),
                )
                .map(|file| file.display().to_string()),
                rule,
            })
            .collect(),
        // Said of every session, a flow with rules of its own included: that
        // one lists no rule, and this is what it does with these tools.
        internal_tools: Some(governance.internal_tools()),
        // Apart from what governs, and never among it
        // (reglas-de-un-repositorio-ajeno D6).
        waiting: governance
            .waiting()
            .into_iter()
            .map(|rule| ReachingRule {
                file: crate::permissions::file_of(
                    rule.scope,
                    &state.config_dir,
                    governance.project(),
                )
                .map(|file| file.display().to_string()),
                rule,
            })
            .collect(),
    };
    Ok(serde_json::to_value(result).expect("PermissionRulesResult serializes"))
}

/// The root of a project whose rules are asked about: absolute, and there.
fn rules_root(method: &str, root: &str) -> Result<PathBuf, RpcError> {
    let root = PathBuf::from(root);
    if !root.is_absolute() || !root.is_dir() {
        return Err(RpcError::application(
            error_codes::PROJECT_ROOT_INVALID,
            "invalid project root",
            "project_root_invalid",
            format!(
                "{method}: `{}` is not an existing absolute directory",
                root.display()
            ),
            Some("Pass the absolute path to the project's root.".into()),
        ));
    }
    Ok(root)
}

/// A listing of a project's rules as the contract says it.
fn listing_result(
    listing: crate::accepted_rules::Listing,
) -> meltemi_proto::PermissionProjectRulesResult {
    use crate::accepted_rules::Standing;
    use meltemi_proto::{GoneRule, ProjectRule, ProjectRuleState};
    let (waiting, new) = (listing.waiting(), listing.unseen());
    meltemi_proto::PermissionProjectRulesResult {
        project_root: crate::projects::shown(&listing.root),
        file: listing.file.display().to_string(),
        exists: listing.exists,
        rules: listing
            .rows
            .into_iter()
            .enumerate()
            .map(|(at, row)| ProjectRule {
                number: u32::try_from(at + 1).unwrap_or(u32::MAX),
                broad: crate::accepted_rules::is_broad(&row.rule),
                state: match row.standing {
                    Standing::Waiting => ProjectRuleState::Waiting,
                    Standing::Accepted => ProjectRuleState::Accepted,
                    Standing::Restriction => ProjectRuleState::Restriction,
                },
                new: row.new,
                accepted_at: row.accepted_at,
                rule: row.rule,
            })
            .collect(),
        gone: listing
            .gone
            .into_iter()
            .map(|gone| GoneRule {
                rule: gone.rule,
                accepted_at: gone.accepted_at,
            })
            .collect(),
        fingerprint: listing.fingerprint,
        waiting,
        new,
        diagnostics: listing.diagnostics,
    }
}

/// `permission/project-rules`: what a project's own rules file brings and
/// where each rule stands on this machine (reglas-de-un-repositorio-ajeno D5).
fn handle_project_rules(params: Value, state: &Arc<DaemonState>) -> Result<Value, RpcError> {
    let method = methods::PERMISSION_PROJECT_RULES;
    let params: meltemi_proto::PermissionProjectRulesParams = serde_json::from_value(params)
        .map_err(|e| RpcError::invalid_params(format!("{method}: {e}")))?;
    let root = rules_root(method, &params.project_root)?;
    let listing = crate::accepted_rules::listing(&state.config_dir, &root);
    Ok(serde_json::to_value(listing_result(listing)).expect("the listing serializes"))
}

/// `permission/accept-rules`: accept, leave or withdraw rules of a project on
/// this machine, if the file still says what was shown.
async fn handle_accept_rules(params: Value, state: &Arc<DaemonState>) -> Result<Value, RpcError> {
    use crate::accepted_rules::{Action, Refusal};
    use meltemi_proto::ProjectRulesAction;
    let method = methods::PERMISSION_ACCEPT_RULES;
    let params: meltemi_proto::PermissionAcceptRulesParams = serde_json::from_value(params)
        .map_err(|e| RpcError::invalid_params(format!("{method}: {e}")))?;
    let root = rules_root(method, &params.project_root)?;
    let action = match params.action {
        ProjectRulesAction::Accept => Action::Accept,
        ProjectRulesAction::Leave => Action::Leave,
        ProjectRulesAction::Withdraw => Action::Withdraw,
    };
    let applied = crate::accepted_rules::apply(
        &state.config_dir,
        &root,
        &params.fingerprint,
        action,
        &params.rules,
    )
    .map_err(|refusal| match refusal {
        Refusal::Changed => RpcError::application(
            error_codes::PROJECT_RULES_CHANGED,
            "the project's rules changed",
            "project_rules_changed",
            format!(
                "{method}: the rules file of `{}` says something else than the listing with \
                 that fingerprint; nothing was accepted, left or withdrawn",
                root.display()
            ),
            Some(
                "Read the rules again with permission/project-rules and decide on what it shows."
                    .into(),
            ),
        ),
        Refusal::NotThere(why) => {
            RpcError::invalid_params(format!("{method}: {why}; nothing was changed"))
        }
        Refusal::NoProject => RpcError::application(
            error_codes::PROJECT_ROOT_INVALID,
            "invalid project root",
            "project_root_invalid",
            format!("{method}: `{}` does not resolve", root.display()),
            None,
        ),
        Refusal::Unwritable(why) => RpcError::internal(format!(
            "{method}: the acceptance could not be kept: {why}; nothing was changed"
        )),
    })?;
    let (sessions, resolved) = reach_live_sessions(state, &root, &applied).await;
    Ok(
        serde_json::to_value(meltemi_proto::PermissionAcceptRulesResult {
            listing: listing_result(applied.listing),
            accepted: applied.accepted,
            left: applied.left,
            withdrawn: applied.withdrawn,
            sessions,
            resolved,
        })
        .expect("the result serializes"),
    )
}

/// Puts what a person accepted in force in the live sessions of the project,
/// and takes out what they withdrew. Answers how many sessions it reached and
/// how many waiting requests it resolved (reglas-de-un-repositorio-ajeno D5).
///
/// What enters is the rule accepted, not the file: an edit of the file in the
/// middle of a session still grants nothing. A session of one of the
/// project's task worktrees is the project's. A flow with rules of its own is
/// not reached.
async fn reach_live_sessions(
    state: &Arc<DaemonState>,
    root: &std::path::Path,
    applied: &crate::accepted_rules::Applied,
) -> (u32, u32) {
    if applied.accepted.is_empty() && applied.withdrawn.is_empty() {
        return (0, 0);
    }
    let project = crate::paths::project_key(root);
    let file = applied.listing.file.display().to_string();
    let mut reached = 0;
    let mut resolved = 0;
    for (session_id, session) in state.sessions.all_governed().await {
        if crate::paths::project_key(session.governance.project()) != project {
            continue;
        }
        reached += 1;
        for rule in &applied.withdrawn {
            session.governance.withdraw(rule);
        }
        for rule in &applied.accepted {
            session.governance.add(rule);
        }
        if !applied.withdrawn.is_empty() {
            append(
                &session.log,
                meltemi_proto::SessionEventKind::PermissionRulesWithdrawn {
                    rules: applied.withdrawn.clone(),
                    file: file.clone(),
                },
            )
            .await;
        }
        if !applied.accepted.is_empty() {
            append(
                &session.log,
                meltemi_proto::SessionEventKind::PermissionRulesAccepted {
                    rules: applied.accepted.clone(),
                    file: file.clone(),
                },
            )
            .await;
            // What was waiting and an accepted rule now grants goes through,
            // with the rule as what decided it.
            resolved += state.pending.settle(&session_id, &session.governance).await;
        }
    }
    (u32::try_from(reached).unwrap_or(u32::MAX), resolved)
}

/// `permission/forget`: take back a rule of a live session.
async fn handle_permission_forget(
    params: Value,
    state: &Arc<DaemonState>,
) -> Result<Value, RpcError> {
    use meltemi_proto::{PermissionForgetParams, PermissionForgetResult};
    let params: PermissionForgetParams = serde_json::from_value(params)
        .map_err(|e| RpcError::invalid_params(format!("permission/forget: {e}")))?;
    if params.rule.scope != meltemi_proto::PermissionRuleScope::Session {
        return Err(RpcError::invalid_params(
            "permission/forget: only a rule of the session can be taken back here; \
             one written in a file is edited in its file",
        ));
    }
    let session = live_governance(state, methods::PERMISSION_FORGET, &params.session_id).await?;
    let forgotten = session.governance.forget(&params.rule);
    if forgotten {
        append(
            &session.log,
            meltemi_proto::SessionEventKind::PermissionRuleRemoved { rule: params.rule },
        )
        .await;
    }
    Ok(serde_json::to_value(PermissionForgetResult { forgotten })
        .expect("PermissionForgetResult serializes"))
}

/// `session/set-autonomy`: change how much a live session decides on its own.
///
/// What it grants from here on includes what is already waiting: the person has
/// just said so. What it takes back is only what comes next.
///
/// `full` comes in by this door and by the start of a session, and by no
/// other: with the reach it is asked for and the client's declaration that a
/// person saw what it does. Without them it is refused before anything is
/// touched (modo-sin-preguntas D3).
async fn handle_session_set_autonomy(
    params: Value,
    state: &Arc<DaemonState>,
    peer: &Peer,
) -> Result<Value, RpcError> {
    use meltemi_proto::{SessionSetAutonomyParams, SessionSetAutonomyResult};
    let method = methods::SESSION_SET_AUTONOMY;
    let params: SessionSetAutonomyParams = serde_json::from_value(params)
        .map_err(|e| RpcError::invalid_params(format!("{method}: {e}")))?;
    let session = live_governance(state, method, &params.session_id).await?;
    if session.governance.is_fixed() {
        return Err(crate::full_mode::fixed_posture(method));
    }
    let until =
        crate::full_mode::declared_reach(method, params.mode, params.until, params.acknowledged)?;
    let changed = match until {
        Some(until) => {
            let declared_by = state.clients.name_of(peer.connection_id());
            crate::full_mode::enter(&session, &params.session_id, until, &declared_by).await?
        }
        None => crate::full_mode::set(&session, &params.session_id, params.mode).await,
    };
    let resolved = if changed {
        // Every client is told, not only the one that asked and those that
        // watch the session: the mode is part of where a session stands.
        state.sessions.affirm(&params.session_id).await;
        state
            .pending
            .settle(&params.session_id, &session.governance)
            .await
    } else {
        0
    };
    Ok(serde_json::to_value(SessionSetAutonomyResult {
        mode: session.governance.mode(),
        until: session.governance.full().map(|(until, _)| until),
        resolved,
    })
    .expect("SessionSetAutonomyResult serializes"))
}

async fn handle_status(state: &Arc<DaemonState>) -> Result<Value, RpcError> {
    let result = StatusResult {
        daemon_version: state.version.to_string(),
        uptime_seconds: state.started.elapsed().as_secs(),
        sessions: state.sessions.summaries().await,
    };
    Ok(serde_json::to_value(result).expect("StatusResult serializes"))
}

async fn handle_shutdown(state: &Arc<DaemonState>) -> Result<Value, RpcError> {
    tracing::info!("shutdown: terminating agent sessions");
    // Ask every session to cancel and terminate its agent subprocess.
    state.sessions.cancel_all().await;

    // Wait (bounded) for the ACP tasks to tear down and deregister, so no
    // orphan processes remain and each session log is closed and complete.
    let deadline = Instant::now() + SHUTDOWN_GRACE;
    while !state.sessions.is_empty().await {
        if Instant::now() >= deadline {
            tracing::warn!("shutdown grace elapsed with sessions still active");
            break;
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }

    // Break the accept loop; the process returns from `run` and exits after
    // this response is flushed.
    let _ = state.shutdown.send(()).await;
    Ok(serde_json::json!({}))
}

async fn dispatch_notification(method: &str, params: Value, state: &Arc<DaemonState>) {
    match method {
        methods::SESSION_CANCEL => match serde_json::from_value::<SessionCancelParams>(params) {
            Ok(mut cancel) => {
                // Any stretch of a conversation names the conversation: the
                // stop reaches the one that is alive, as an instruction does.
                // Otherwise a client that was shown the conversation while it
                // was paused would press stop and stop nothing, and never be
                // told (conversacion-que-continua D2).
                if is_safe_session_id(&cancel.session_id)
                    && let Some(live) =
                        crate::conversation::stretch_to_stop(state, &cancel.session_id).await
                {
                    cancel.session_id = live;
                }
                // The session was told to stop: `full` stops granting before
                // the agent hears of it, not when its process is finally gone.
                if is_safe_session_id(&cancel.session_id)
                    && let Some(governed) = state.sessions.governed(&cancel.session_id).await
                    && crate::full_mode::end_of_session(&governed.governance, &governed.log).await
                {
                    state.sessions.affirm(&cancel.session_id).await;
                }
                let existed = state.sessions.cancel(&cancel.session_id).await;
                if !existed {
                    tracing::warn!(session_id = %cancel.session_id, "cancel for unknown session");
                }
            }
            Err(e) => tracing::warn!(error = %e, "malformed session/cancel params"),
        },
        other => tracing::warn!(method = other, "unknown notification; ignored"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn session_log_paging_clamps_within_bounds() {
        // A page inside the log.
        assert_eq!(page_bounds(10, 2, 3), (2, 5));
        // The last page returns only the tail.
        assert_eq!(page_bounds(10, 9, 100), (9, 10));
        // An offset past the end yields an empty range, never a panic.
        assert_eq!(page_bounds(10, 50, 5), (10, 10));
        // A zero-length log pages to nothing.
        assert_eq!(page_bounds(0, 0, 200), (0, 0));
    }

    // Scenario: Una sesión de un flujo del método no se reintenta
    #[tokio::test]
    async fn no_stretch_is_opened_of_a_session_that_ran_under_a_posture_of_its_own() {
        use crate::session_index::{SessionRecord, StretchFacts};

        let dir = std::env::temp_dir().join(format!("meltemi-own-posture-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let repo = dir.join("repo");
        std::fs::create_dir_all(&repo).expect("a project");
        let (shutdown, _rx) = mpsc::channel(1);
        let state = DaemonState::new(dir.join("data"), dir.join("config"), shutdown);

        // A client that is connected and answers nothing.
        #[cfg(windows)]
        let endpoint = format!(r"\\.\pipe\meltemid-own-posture-{}", std::process::id());
        #[cfg(unix)]
        let endpoint = dir.join("daemon.sock").display().to_string();
        let mut listener = Listener::bind(&endpoint).await.expect("bind");
        tokio::spawn(async move {
            let _held = listener.accept().await;
            std::future::pending::<()>().await;
        });
        let (peer, mut incoming) =
            Peer::start(crate::transport::connect(&endpoint).await.expect("connect"));
        tokio::spawn(async move { while incoming.recv().await.is_some() {} });

        // A session whose agent loads, and that would resume in every other
        // respect.
        let session = |facts: StretchFacts| SessionRecord {
            session_id: "deliberated".into(),
            // A command that cannot be launched: nothing here gets that far.
            agent_command: vec!["no-such-agent-of-meltemi".into()],
            project_root: repo.display().to_string(),
            level: 1,
            started_at: "2026-12-24T10:00:00Z".into(),
            ended_at: Some("2026-12-24T10:05:00Z".into()),
            final_status: None,
            agent_session_id: Some("agent-1".into()),
            supports_load: true,
            resumed_from: None,
            agent_id: None,
            profile: None,
            mode: None,
            model: None,
            effort: None,
            source: None,
            title: None,
            stretch: facts,
        };
        let marked = session(StretchFacts::first("deliberated").under_its_own_posture());
        let unmarked = session(StretchFacts::first("deliberated"));

        // Said by the stretch it would continue, or by any other stretch of
        // its conversation; resumed, retried or handed off, attached or not.
        let ways = [
            (
                meltemi_proto::Continuity::Resumed,
                Some("agent-1".to_string()),
            ),
            (meltemi_proto::Continuity::Retried, None),
            (meltemi_proto::Continuity::HandedOff, None),
        ];
        for (previous, own_posture) in [(&marked, false), (&unmarked, true), (&marked, true)] {
            for (continuity, load_session_id) in &ways {
                for detach in [false, true] {
                    let refused = open_stretch(
                        &state,
                        &peer,
                        NextStretch {
                            conversation_id: "deliberated",
                            opened_by: Some(meltemi_proto::OpenedBy::Person),
                            own_posture,
                            previous,
                            continuity: *continuity,
                            load_session_id: load_session_id.clone(),
                            instruction: "now write it down",
                            levers: crate::conversation::Levers::default(),
                            report: None,
                            mode: None,
                            detach,
                            opening: state.sessions.opening("deliberated").await,
                        },
                    )
                    .await
                    .expect_err("it is continued from its flow");
                    assert_eq!(refused.code, error_codes::SESSION_NOT_FOUND, "{refused:?}");
                    assert!(
                        format!("{refused:?}").contains("continued from its flow"),
                        "{refused:?}"
                    );
                }
            }
        }
        // Refused before anything existed: no session, no log, no record.
        assert!(state.sessions.is_empty().await);
        assert!(!dir.join("data").exists(), "nothing was written");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn session_ids_reject_path_traversal() {
        assert!(is_safe_session_id("a1b2-c3d4-uuid"));
        assert!(is_safe_session_id("mock_session"));
        assert!(!is_safe_session_id(""));
        assert!(!is_safe_session_id("../secret"));
        assert!(!is_safe_session_id("a/b"));
        assert!(!is_safe_session_id("a\\b"));
        assert!(!is_safe_session_id("a.jsonl"));
    }
}
