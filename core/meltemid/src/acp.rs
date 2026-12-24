// SPDX-License-Identifier: Apache-2.0

//! ACP layer (tasks 4.1-4.5): drive an external agent over the Agent Client
//! Protocol and bridge it to the connected Meltemi client.
//!
//! `meltemid` acts as an ACP *client*: it launches the configured agent
//! binary as a subprocess (the official crate spawns it and kills it on drop,
//! so no orphan survives the turn), runs `initialize` → `session/new` →
//! `session/prompt`, and:
//!
//! - forwards every agent `session/update` to the Meltemi client as a
//!   `session/event` notification, appending it to the session log (4.3);
//! - passes every agent `session/request_permission` through to the Meltemi
//!   client and returns its decision, denying by default when the client is
//!   gone or does not answer in time (4.4);
//! - cancels the ACP prompt when the Meltemi client cancels the session,
//!   returning the agent's `Cancelled` stop reason (4.5).
//!
//! The official binary runs with the agent's own authentication; Meltemi
//! never reads or forwards credentials (constitution §2, juego limpio).

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use tokio::sync::{Mutex, Notify};

use agent_client_protocol::schema::ProtocolVersion;
use agent_client_protocol::schema::v1::{
    CancelNotification, ContentBlock, InitializeRequest, LoadSessionRequest, NewSessionRequest,
    PermissionOption as AcpPermissionOption, PermissionOptionKind as AcpPermissionOptionKind,
    PromptRequest, RequestPermissionOutcome, RequestPermissionRequest, RequestPermissionResponse,
    SelectedPermissionOutcome, SessionConfigId, SessionId, SessionNotification, SessionUpdate,
    SetSessionConfigOptionRequest, StopReason, TextContent,
};
use agent_client_protocol::{AcpAgent, Agent, ByteStreams, Client, ConnectionTo};
use meltemi_process::Scope;

use meltemi_proto::{
    FailureCause, FailurePhase, LeverRefusal, LeverRefusalReason, PermissionDecidedBy,
    PermissionOption, PermissionOptionKind, PermissionOutcome, PermissionRequestParams,
    PermissionRequestResult, PermissionTimeoutParams, SessionEventKind, SessionState, TurnStatus,
    methods,
};

use crate::config::WaitPolicy;
use crate::governance::Governance;
use crate::lever_options::{self, AnnouncedLevers, Asked};
use crate::offers::can_be_refused;
use crate::pending::{NewRequest, PendingQueue, Resolution, allow_outcome};
use crate::permissions::{RequestFacts, RuleDecision};
use crate::rpc::Peer;
use crate::session::Governed;
use crate::session_log::SessionLog;

/// Everything one ACP-driven turn needs.
pub struct SessionParams {
    /// The official agent binary and arguments (program first).
    pub agent_command: Vec<String>,
    /// Absolute repository root the agent session works in.
    pub project_root: PathBuf,
    /// The prompt to send to the agent.
    pub prompt: String,
    /// The Meltemi session id (used in events forwarded to the client).
    pub meltemi_session_id: String,
    /// Connection to the Meltemi client, for forwarding events and permissions.
    pub peer: Peer,
    /// The session's append-only log.
    pub log: Arc<Mutex<SessionLog>>,
    /// Fired by the daemon when the client cancels this session.
    pub cancel: Arc<Notify>,
    /// Set when cancellation is requested. Checked at each turn boundary so the
    /// multi-turn loop stops dispatching queued instructions even if the agent
    /// reports a non-cancelled stop reason (control-remoto-asistido).
    pub cancelled: Arc<AtomicBool>,
    /// Raised while a prompt is in flight, so `session/direct` can tell a turn
    /// that can be interrupted from one that has not started (redirigir-turno).
    pub in_flight: Arc<AtomicBool>,
    /// How long an escalated request waits for a human decision
    /// (espera-humana D2).
    pub wait: WaitPolicy,
    /// How long a pending request survives with no client connected before
    /// the constitutional deny (espera-humana D3).
    pub no_client_grace: Duration,
    /// Registry of initialized clients, observed by the wait (D3).
    pub clients: crate::clients::ClientRegistry,
    /// The session registry, so an escalated request declares the session
    /// blocked on a human decision (sesion-esperando).
    pub sessions: crate::session::SessionRegistry,
    /// What is decided before a person is asked: the rules, the autonomy mode
    /// and the tree they are read against (permisos-sin-ruido D3).
    pub governance: Arc<Governance>,
    /// The daemon's shared pending-permission queue (D2).
    pub pending: PendingQueue,
    /// When resuming, the agent session id to load instead of opening a new
    /// one (requires the agent to support session load; sesiones-reanudables).
    pub load_session_id: Option<String>,
    /// The profile and Diagrams connection pinned for a managed session.
    pub forge: Option<crate::forge::Launch>,
    /// Declared MCP servers to inject when the agent announces support
    /// (mcp-passthrough D2).
    pub mcp_servers: Vec<crate::config::McpServerConfig>,
    /// Environment overlay applied to the agent's subprocess — the profile's
    /// auth context (flota-multiproveedor). Passed as leading `NAME=value`
    /// tokens to the ACP launch; the values are NEVER logged (§2).
    pub env: Vec<(String, String)>,
    /// When the session accepts remote direction, the FIFO the loop drains after
    /// each turn — each queued instruction becomes the next prompt of the same
    /// agent session (control-remoto-asistido). `None` for single-turn runs.
    pub instruction_queue: Option<crate::session::InstructionQueue>,
    /// How long the session waits for its next instruction before ending, and
    /// how many sessions may wait at once (sesion-que-espera design D4). Zero
    /// timeout restores the pre-change behaviour: a turn ends its session.
    pub idle_timeout: Duration,
    /// How many sessions may wait at once; reaching it closes the oldest wait.
    pub max_idle_sessions: usize,
    /// Registration of this session over its tree (edit-surface soft lock):
    /// marks turns in flight and drains the human-edit notes into the next
    /// turn's prompt (gui-tauri-paridad design D4).
    pub edit_scope: Option<crate::edits::EditScopeHandle>,
    /// The levers asked of the agent's own announcement: the model and the
    /// effort its registry entry does not take as a flag. They are set on the
    /// options the agent announces and confirmed by its answer before the first
    /// prompt, or the session ends without one (modelo-por-opcion-anunciada
    /// design D3). Empty sets nothing, exactly as before.
    pub announced_levers: AnnouncedLevers,
    /// How long the agent may take to answer each of those levers.
    pub lever_wait: Duration,
}

/// The result of one ACP turn: the mapped stop reason, how many permission
/// requests were denied (for `propose`'s honesty), and the session-resume
/// metadata (whether the agent supports load, and its session id).
#[derive(Debug, Clone)]
pub struct SessionOutcome {
    /// The mapped ACP stop reason.
    pub status: TurnStatus,
    /// Permission requests denied during the turn (rule, human, or timeout).
    pub denied_permissions: u32,
    /// Whether the agent announced session-load support in its handshake.
    pub supports_load: bool,
    /// The agent's own session id (needed to resume this session later).
    pub agent_session_id: Option<String>,
    /// Why the session ended, when it was not simply the work running out.
    /// `None` means the ordinary completion the finalizer already reports;
    /// `Some` carries a stable English identifier the surfaces translate, never
    /// a sentence (sesion-que-espera design D5): how its wait ended
    /// (`idle_timeout`, `no_client`, `idle_disabled`), or who stopped it
    /// (`user`, `idle_cap`, `daemon_stopped`; conversacion-que-continua D3).
    pub ended_reason: Option<String>,
    /// Whether the turn whose status this reports was declared empty
    /// (turno-vacio-es-error design D2, D3).
    pub last_turn_empty: bool,
    /// How many turns of the session were declared empty.
    pub empty_turns: u32,
    /// What the agent confirmed through the options it announced, before the
    /// first prompt: what governed, for the levers that went that way — the
    /// same values `levers_applied` records (modelo-por-opcion-anunciada design
    /// D6). Empty when none did.
    pub levers_applied: AnnouncedLevers,
}

/// How a session run ended (modelo-por-opcion-anunciada design D4): it ran, or
/// a lever was refused when it opened. The second is not a failure of the
/// agent and not a turn — no prompt went out — so it cannot be read as either:
/// every caller has to say what it does with it.
#[derive(Debug, Clone)]
pub enum SessionRun {
    /// The session opened, the agent confirmed what it was asked, and it ran —
    /// or it was cancelled before its first prompt.
    Ran(SessionOutcome),
    /// A lever was refused when the session opened, before any prompt. The
    /// refusal is already in the session log.
    LeverRefused(LeverRefusal),
}

/// Why an agent's session failed, and where (conversacion-que-continua design
/// D7). Kept by the session registry from the moment it happens, and written
/// into the `error` event by whoever closes the session.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Failure {
    /// Where in the session's life it happened.
    pub phase: FailurePhase,
    /// The cause as the agent gave it.
    pub cause: FailureCause,
}

/// How far a session has got, so that a failure can say where it happened.
/// Shared between the task that drives the protocol and the one that watches
/// the process.
#[derive(Clone)]
struct Progress(Arc<std::sync::atomic::AtomicU8>);

impl Progress {
    fn new() -> Self {
        Self(Arc::new(std::sync::atomic::AtomicU8::new(0)))
    }

    fn reach(&self, phase: FailurePhase) {
        let step = FailurePhase::ALL
            .iter()
            .position(|known| *known == phase)
            .unwrap_or_default();
        self.0.store(step as u8, Ordering::SeqCst);
    }

    fn phase(&self) -> FailurePhase {
        FailurePhase::ALL
            .get(usize::from(self.0.load(Ordering::SeqCst)))
            .copied()
            .unwrap_or(FailurePhase::Launch)
    }
}

/// The most of an agent's text one field of a cause keeps. An agent can say
/// anything, and a line of the log has to stay a line somebody can read.
const MOST_OF_A_CAUSE: usize = 4096;

/// The cause of a failure as the agent's error gave it.
///
/// One of Meltemi's adapters puts a kind, the layer, a detail and a remedy in
/// the data of its refusal; they travel as they came. Any other agent leaves
/// its message as the detail, with whatever its data says in words. Nothing
/// is reworded, and no value of the agent's environment travels: one that
/// turns up in the agent's text is blanked.
fn cause_of(error: &agent_client_protocol::Error, secrets: &[String]) -> FailureCause {
    let said = |key: &str| {
        error
            .data
            .as_ref()
            .and_then(|data| data.get(key))
            .and_then(Value::as_str)
            .filter(|text| !text.is_empty())
            .map(|text| kept(text, secrets))
    };
    if let (Some(kind), Some(detail)) = (said("kind"), said("detail")) {
        return FailureCause {
            kind: Some(kind),
            layer: said("layer"),
            detail,
            remedy: said("remedy"),
        };
    }
    let more = match &error.data {
        Some(Value::String(text)) => Some(text.clone()),
        Some(Value::Null) | None => None,
        Some(data) => said("detail")
            .or_else(|| said("message"))
            .or_else(|| Some(data.to_string())),
    };
    let detail = match more {
        Some(more) if !more.is_empty() => format!("{}: {more}", error.message),
        _ => error.message.clone(),
    };
    FailureCause {
        detail: kept(&detail, secrets),
        ..FailureCause::default()
    }
}

/// A failure the protocol did not word: the daemon's own account of it.
fn plain_cause(detail: &str, secrets: &[String]) -> FailureCause {
    FailureCause {
        detail: kept(detail, secrets),
        ..FailureCause::default()
    }
}

/// A text of the agent as the log keeps it: bounded, and without any value of
/// the environment the agent was launched with.
fn kept(text: &str, secrets: &[String]) -> String {
    let mut text = blanked(text, secrets);
    if text.len() > MOST_OF_A_CAUSE {
        let mut end = MOST_OF_A_CAUSE;
        while !text.is_char_boundary(end) {
            end -= 1;
        }
        text.truncate(end);
        text.push('…');
    }
    text
}

/// `text` with every value of the launch environment blanked. A value too
/// short to be anything but a coincidence is left alone: blanking every `1`
/// would say nothing and hide the rest.
fn blanked(text: &str, secrets: &[String]) -> String {
    let mut text = text.to_string();
    for secret in secrets.iter().filter(|secret| secret.len() >= 6) {
        if text.contains(secret.as_str()) {
            text = text.replace(secret.as_str(), "[redacted]");
        }
    }
    text
}

/// Runs one ACP turn end to end and returns the mapped stop reason and the
/// count of denied permissions — or the lever refused before any turn.
pub async fn run_session(params: SessionParams) -> anyhow::Result<SessionRun> {
    let governance = Arc::clone(&params.governance);
    let log = params.log.clone();
    let sessions = params.sessions.clone();
    let session_id = params.meltemi_session_id.clone();
    let secrets: Vec<String> = params.env.iter().map(|(_, value)| value.clone()).collect();
    let progress = Progress::new();
    let run = drive(params, progress.clone()).await;
    // However the agent's process ended — a clean exit, a failure to launch, a
    // protocol error — a stretch of `full` does not outlive it, and the log says
    // what it granted (modo-sin-preguntas D8).
    crate::full_mode::end_of_session(&governance, &log).await;
    // The rules a person made for this session are kept for the next stretch
    // of its conversation, in memory and nowhere else: a pause does not bring
    // the questions back (conversacion-que-continua D8). The mode is not kept
    // here, and `full` ended just above. A flow with rules of its own has
    // none of a person's to keep.
    if !governance.is_fixed() {
        let of_the_session = governance
            .rules()
            .into_iter()
            .filter(|rule| rule.scope == meltemi_proto::PermissionRuleScope::Session)
            .collect();
        sessions
            .keep_session_rules(&session_id, of_the_session)
            .await;
    }
    match run {
        Ok(run) => Ok(run),
        Err(error) => {
            // No value of the agent's environment leaves in the account of a
            // failure, whoever worded it (design D7).
            let said = error.to_string();
            let safe = blanked(&said, &secrets);
            // A failure the protocol did not word — the process that would
            // not start, a profile that could not be bound — still says where
            // it happened. One the agent worded was noted when it arrived.
            sessions
                .note_failure(
                    &session_id,
                    Failure {
                        phase: progress.phase(),
                        cause: plain_cause(&safe, &[]),
                    },
                )
                .await;
            Err(if safe == said {
                error
            } else {
                anyhow::anyhow!(safe)
            })
        }
    }
}

async fn drive(params: SessionParams, progress: Progress) -> anyhow::Result<SessionRun> {
    let SessionParams {
        agent_command,
        project_root,
        prompt,
        meltemi_session_id,
        peer,
        log,
        cancel,
        cancelled,
        in_flight,
        wait,
        no_client_grace,
        clients,
        sessions,
        governance,
        pending,
        load_session_id,
        forge,
        mut mcp_servers,
        env,
        instruction_queue,
        idle_timeout,
        max_idle_sessions,
        edit_scope,
        announced_levers,
        lever_wait,
    } = params;

    sessions
        .govern(
            &meltemi_session_id,
            Governed {
                governance: Arc::clone(&governance),
                log: log.clone(),
            },
        )
        .await;
    let forge = forge.map(Arc::new);
    if let Some(launch) = &forge {
        launch.add_server(&mut mcp_servers)?;
    }
    let session_end = (forge.clone(), meltemi_session_id.clone());
    // Who a failure is reported to, and what must not travel with it.
    let failures = (sessions.clone(), meltemi_session_id.clone());
    // What a note of the index names the session by.
    let waits = (agent_command.clone(), project_root.clone());
    let secrets: Vec<String> = env.iter().map(|(_, value)| value.clone()).collect();
    let reached = progress.clone();
    let did_bind = Arc::new(AtomicBool::new(false));
    let bound = Arc::clone(&did_bind);
    let launch_ack = forge.clone();
    let (bind_error_tx, mut bind_error_rx) = tokio::sync::mpsc::unbounded_channel::<String>();

    // The env overlay rides as leading `NAME=value` tokens: the ACP crate parses
    // them into the subprocess environment (verified in acp_agent.rs). The
    // un-prefixed `agent_command` stays the identity used for logging — env
    // values are never logged (§2).
    let launch_argv: Vec<String> = if env.is_empty() {
        agent_command.clone()
    } else {
        let mut argv: Vec<String> = env.iter().map(|(k, v)| format!("{k}={v}")).collect();
        argv.extend(agent_command.iter().cloned());
        argv
    };
    let agent = AcpAgent::from_args(&launch_argv)
        .map_err(|e| anyhow::anyhow!("invalid agent command: {e:?}"))?;

    // The launch happens **here**, not inside the protocol crate, and the only
    // reason is the scope (apagado-entero-y-modos design D3). What the platform
    // runs for an agent installed by a package manager is frequently not the
    // agent: on Windows it is a `.cmd` shim, and the process doing the work is
    // underneath it. Ending the shim leaves that process holding the worktree,
    // and the crate's own wiring — which ends the child it launched and nothing
    // else — cannot reach it. So the crate still parses the command and still
    // spawns it (`spawn_process` is public, and is what its `connect_to` calls),
    // and the wiring is replicated below so the child can be adopted into a
    // scope before a byte travels.
    let (agent_stdin, agent_stdout, agent_stderr, mut child) = agent
        .spawn_process()
        .map_err(|e| anyhow::anyhow!("failed to launch the agent: {e:?}"))?;
    let scope = Scope::new().map_err(|e| anyhow::anyhow!("no process scope for the agent: {e}"))?;
    let agent_pid = child.id();
    scope
        .adopt_pid(agent_pid)
        .map_err(|e| anyhow::anyhow!("the agent could not be scoped: {e}"))?;
    {
        // Which process this session's agent actually is. `AgentResolved` says
        // which binary will run and is written before anything is launched, so
        // it cannot carry an identifier that does not exist yet; this is the
        // line a session log needs when somebody is looking at a process that
        // outlived something it should not have.
        let mut log = log.lock().await;
        let _ = log.append(SessionEventKind::AgentProcess {
            pid: agent_pid,
            binary: launch_argv
                .last()
                .cloned()
                .unwrap_or_else(|| "?".to_string()),
        });
    }

    // The agent's diagnostics have to be drained: a pipe nobody reads fills,
    // and an agent blocked writing to it is an agent that has stopped speaking
    // the protocol. The crate collected them into a string it used only for a
    // non-zero exit; each line reaches the daemon's own log here as it arrives,
    // which is the same draining and strictly more than it used to say.
    let stderr_session = meltemi_session_id.clone();
    let stderr_drain = tokio::spawn(async move {
        use futures::{AsyncBufReadExt, StreamExt};
        let mut lines = futures::io::BufReader::new(agent_stderr).lines();
        while let Some(line) = lines.next().await {
            match line {
                Ok(line) if !line.trim().is_empty() => {
                    tracing::debug!(session = %stderr_session, "agent stderr: {line}");
                }
                Ok(_) => {}
                Err(_) => break,
            }
        }
    });

    let denials = Arc::new(AtomicU32::new(0));
    // What the turn in flight carried: reset at every prompt, read when the
    // answer arrives (turno-vacio-es-error design D1).
    let carried = Arc::new(AtomicU32::new(0));

    // Handler state (the connect_with closure keeps the originals).
    let notif = HandlerState {
        peer: peer.clone(),
        log: log.clone(),
        session_id: meltemi_session_id.clone(),
        governance: Arc::clone(&governance),
        pending: pending.clone(),
        denials: denials.clone(),
        carried: carried.clone(),
        wait,
        no_client_grace,
        clients: clients.clone(),
        sessions: sessions.clone(),
        cancel: Arc::clone(&cancel),
    };
    let perm = HandlerState {
        peer: peer.clone(),
        log: log.clone(),
        session_id: meltemi_session_id.clone(),
        governance: Arc::clone(&governance),
        pending: pending.clone(),
        denials: denials.clone(),
        carried: carried.clone(),
        wait,
        no_client_grace,
        clients: clients.clone(),
        sessions: sessions.clone(),
        cancel: Arc::clone(&cancel),
    };

    let turn_governance = Arc::clone(&governance);
    let connecting = Client
        .builder()
        .on_receive_notification(
            async move |notification: SessionNotification, _cx| {
                if let (Some(launch), SessionUpdate::SessionInfoUpdate(info)) = (&launch_ack, &notification.update)
                    && info.meta.as_ref().and_then(|m| m.get(crate::forge::EXTENSION)).is_some_and(|f| f["activated"] == true)
                    && !bound.load(Ordering::SeqCst)
                {
                    let marker = notif.log.lock().await.path().with_extension("forge");
                    let activation = async {
                        std::fs::write(marker, b"1\n")?;
                        launch.bind(&notif.session_id, &notification.session_id.0).await
                    }.await;
                    if let Err(error) = activation {
                        let _ = bind_error_tx.send(error.to_string());
                        return Ok(());
                    }
                    bound.store(true, Ordering::SeqCst);
                }
                forward_update(&notif, notification).await;
                Ok(())
            },
            agent_client_protocol::on_receive_notification!(),
        )
        .on_receive_request(
            async move |request: RequestPermissionRequest, responder, _cx| {
                let outcome = passthrough_permission(&perm, &request).await;
                responder.respond(RequestPermissionResponse::new(outcome))
            },
            agent_client_protocol::on_receive_request!(),
        )
        .connect_with(
            ByteStreams::new(agent_stdin, agent_stdout),
            async move |connection: ConnectionTo<Agent>| {
                // Handshake: capture whether the agent supports session load, so
                // resume is only offered honestly (sesiones-reanudables D3).
                reached.reach(FailurePhase::Handshake);
                let init = connection
                    .send_request(InitializeRequest::new(ProtocolVersion::V1))
                    .block_task()
                    .await?;
                let supports_load = init.agent_capabilities.load_session;

                // Open the session: resume by loading the prior agent session when
                // asked (and possible), otherwise create a new one.
                // What the agent announces about itself when the session opens. A
                // loaded session announces its own set; a new one announces with
                // the response to `session/new`. Either way the list is the
                // AGENT's, and an agent that announces nothing leaves this empty —
                // which is the answer that stops any surface from offering a live
                // change (modelo-y-esfuerzo design D2).
                //
                // Both of the protocol's ways of announcing a mode are read
                // here, because an agent born before configuration options
                // announces its modes by the older field and would otherwise
                // look like an agent with nothing to offer
                // (apagado-entero-y-modos design D6).
                reached.reach(FailurePhase::Open);
                let fail = |detail: &str| agent_client_protocol::Error::internal_error().data(json!(detail));
                let meta = forge.as_ref().map(|launch| launch.meta());
                if forge.is_some() && (!init.agent_capabilities.meta.as_ref().is_some_and(|m|
                    m.get(crate::forge::EXTENSION).and_then(Value::as_u64) == Some(1)
                ) || (load_session_id.is_some() && !supports_load)) {
                    return Err(fail("The installed adapter cannot activate the locked Forge profile. Update meltemi-claude-acp."));
                }
                let mut servers = Vec::new();
                if !mcp_servers.is_empty() {
                    let mut log = log.lock().await;
                    let (supported, skipped): (Vec<_>, Vec<_>) = mcp_servers.iter().partition(|server|
                        crate::mcp::deliverable(server, &init.agent_capabilities.mcp_capabilities)
                    );
                    if forge.is_some() && skipped.iter().any(|server| server.name == "meltemi-diagrams") {
                        return Err(fail("The installed adapter cannot deliver the required Diagrams connection."));
                    }
                    if !skipped.is_empty() {
                        let names: Vec<_> = skipped.iter().map(|server| server.name.as_str()).collect();
                        let _ = log.append(SessionEventKind::McpNotDelivered { reason: format!(
                            "the agent does not announce HTTP MCP support for {}", names.join(", ")
                        ) });
                    }
                    if !supported.is_empty() {
                        servers = supported.iter().map(|server| crate::mcp::to_acp(server)).collect();
                        let names = supported.iter().map(|server| server.name.clone()).collect();
                        let _ = log.append(SessionEventKind::McpInjected { servers: names });
                    }
                }
                let (acp_session_id, announced_options) = match &load_session_id {
                    Some(prev) if supports_load => {
                        let loaded = connection
                            .send_request(LoadSessionRequest::new(prev.clone(), project_root.clone()).meta(meta).mcp_servers(servers))
                            .block_task().await?;
                        let announced = crate::session_config::announced(
                            loaded.config_options.as_deref().unwrap_or_default(),
                            loaded.modes.as_ref(),
                        );
                        (SessionId::new(prev.clone()), announced)
                    }
                    _ => {
                        let request = NewSessionRequest::new(project_root.clone()).meta(meta).mcp_servers(servers);
                        let opened = connection.send_request(request).block_task().await?;
                        let announced = crate::session_config::announced(
                            opened.config_options.as_deref().unwrap_or_default(),
                            opened.modes.as_ref(),
                        );
                        (opened.session_id, announced)
                    }
                };
                let agent_session_id = session_id_string(&acp_session_id);
                // On the record now, not when the session ends: a turn that
                // fails, a daemon that dies and a process that is killed all
                // leave the id a later load asks for
                // (conversacion-que-continua design D1).
                if let Some(id) = &agent_session_id {
                    let mut log = log.lock().await;
                    let _ = log.append(SessionEventKind::AgentSessionOpened {
                        agent_session_id: id.clone(),
                        supports_load,
                    });
                    if let Err(error) = crate::session_index::note_agent_session(log.path()) {
                        tracing::warn!(%error, "the agent's session was not noted in the index");
                    }
                }

                // The connection is kept so a configuration change can travel over
                // it without relaunching the agent, and the announcement is
                // recorded even when empty: "connected and announced nothing" and
                // "not connected yet" are different refusals and must not read the
                // same.
                sessions
                    .set_live_config(
                        &meltemi_session_id,
                        acp_session_id.0.to_string(),
                        connection.clone(),
                        announced_options.clone(),
                        log.clone(),
                    )
                    .await;
                if !announced_options.options.is_empty() {
                    let mut log = log.lock().await;
                    let _ = log.append(SessionEventKind::ConfigOptionsAnnounced {
                        options: announced_options.options.clone(),
                    });
                }

                // The levers asked of the announcement are set now, before the
                // first prompt, and the agent's answer confirms them — or the
                // session ends here without one: a prompt carries the
                // repository, and it goes only to the model that was chosen
                // (modelo-por-opcion-anunciada design D3, D4).
                let mut levers_applied = AnnouncedLevers::default();
                if !announced_levers.is_empty() {
                    let setting = LeverSetting {
                        connection: &connection,
                        acp_session_id: &acp_session_id,
                        sessions: &sessions,
                        meltemi_session_id: &meltemi_session_id,
                        log: &log,
                        wait: lever_wait,
                        cancel: &cancel,
                        cancelled: &cancelled,
                    };
                    match setting.apply(&announced_options, &announced_levers).await? {
                        LeverPhase::Applied(applied) => levers_applied = applied,
                        LeverPhase::Refused(refusal) => {
                            if let Some(queue) = &instruction_queue {
                                queue.close().await;
                            }
                            return Ok(Closing::LeverRefused(refusal));
                        }
                        // Read from the flag just below, like any cancellation
                        // that lands before the first prompt.
                        LeverPhase::Cancelled => {}
                    }
                }

                // Nothing wakes a prompt that has not been sent, so a
                // cancellation that landed before the first one — while a lever
                // was being set, or in the instant after — is read from the
                // flag here, and ends the session without a prompt, as
                // cancelled (modelo-por-opcion-anunciada design D3).
                if cancelled.load(Ordering::SeqCst) {
                    if let Some(queue) = &instruction_queue {
                        queue.close().await;
                    }
                    return Ok(Closing::Ran(Turns {
                        status: TurnStatus::Cancelled,
                        supports_load,
                        agent_session_id,
                        idle_reason: None,
                        last_turn_empty: false,
                        empty_turns: 0,
                        levers_applied,
                    }));
                }

                // Turns while the queue has work. The first turn runs the initial
                // prompt; each subsequent turn runs the next directed instruction on
                // the SAME live agent session (control-remoto-asistido). A session
                // that does not accept direction (no queue) runs exactly one turn —
                // identical to the prior single-turn behavior.
                reached.reach(FailurePhase::Turn);
                let mut current_prompt = prompt;
                // The instruction of a person this prompt carries, by the id
                // its record goes by. The first prompt carries the one that
                // opened the session, when a person's did
                // (conversacion-que-continua design D6).
                let mut current_instruction = match &instruction_queue {
                    Some(queue) => queue.opening_sent().await,
                    None => None,
                };
                let mut idle_reason: Option<&'static str> = None;
                let mut empty_turns: u32 = 0;
                let mut last_turn_empty: bool;
                let final_status = loop {
                    // Human edits since the agent's last turn ride in the prompt
                    // itself (never a push outside ACP — design D4); the drain is
                    // announce-exactly-once.
                    if let Some(scope) = &edit_scope
                        && let Some(note) = scope.note_prefix()
                    {
                        current_prompt = format!("{note}\n\n{current_prompt}");
                    }
                    {
                        let mut log = log.lock().await;
                        let _ = log.append(SessionEventKind::PromptSent {
                            text: current_prompt.clone(),
                            instruction_id: current_instruction.take(),
                        });
                    }
                    // A new turn has carried nothing yet. Reset after the prompt
                    // is on the record and before it is sent, so nothing the
                    // agent says in answer can land before the reset.
                    carried.store(0, Ordering::SeqCst);
                    // Whether anyone asked this turn to stop: a turn a human
                    // stopped is never the provider's failure (design D2).
                    let mut stop_requested = false;

                    // Send the prompt, racing the client's cancellation. On cancel we
                    // forward an ACP session/cancel and let the agent drain the turn
                    // to its Cancelled stop reason.
                    let prompt_request = PromptRequest::new(
                        acp_session_id.clone(),
                        vec![ContentBlock::Text(TextContent::new(current_prompt.clone()))],
                    );
                    let prompt_future = connection.send_request(prompt_request).block_task();
                    tokio::pin!(prompt_future);
                    in_flight.store(true, Ordering::SeqCst);
                    if let Some(scope) = &edit_scope {
                        scope.begin_turn();
                    }
                    let response = tokio::select! {
                        r = &mut prompt_future => r,
                        _ = cancel.notified() => {
                            stop_requested = true;
                            // Asked to stop: `full` stops granting now, and what
                            // the agent still asks for on its way out is not
                            // the mode's to grant (modo-sin-preguntas D4).
                            let changed = if cancelled.load(Ordering::SeqCst) {
                                crate::full_mode::end_of_session(&turn_governance, &log).await
                            } else {
                                crate::full_mode::turn_stopped(
                                    &turn_governance,
                                    &log,
                                    &meltemi_session_id,
                                )
                                .await
                            };
                            if changed {
                                sessions.affirm(&meltemi_session_id).await;
                            }
                            let _ = connection
                                .send_notification(CancelNotification::new(acp_session_id.clone()));
                            (&mut prompt_future).await
                        }
                    };
                    if let Some(scope) = &edit_scope {
                        scope.end_turn();
                    }
                    in_flight.store(false, Ordering::SeqCst);
                    // The turn is over, whatever its answer was: `full` declared
                    // for it ends here, before the answer is read and before
                    // anything queued behind it is taken (modo-sin-preguntas D4).
                    if crate::full_mode::end_of_turn(&turn_governance, &log, &meltemi_session_id)
                        .await
                    {
                        sessions.affirm(&meltemi_session_id).await;
                    }
                    let response = response?;
                    let status = map_stop_reason(response.stop_reason);

                    // Turn boundary. A cancellation request stops further dispatch
                    // even if the agent reported a non-cancelled stop reason, and so
                    // does a cancelled turn: a directed instruction that arrives late
                    // must take the resume path, never queue into a turn that will
                    // not run. Otherwise dispatch the next queued instruction.
                    // A stopped turn means two different things, and the queue is
                    // what knows which (redirigir-turno design D2): the user
                    // cancelled the SESSION, or interrupted the TURN and left a
                    // relay behind. A `Cancelled` the agent reported on its own —
                    // with no interruption asked for — still ends the session, and
                    // that prudence is untouched: an agent that cancels itself is
                    // not an invitation to keep sending it work.
                    // Consumed unconditionally: a flag raised against a turn that
                    // ended on its own before the signal landed must not survive to
                    // govern a later one.
                    let relayed = match &instruction_queue {
                        Some(queue) => queue.take_interrupted().await,
                        None => false,
                    };
                    // The verdict of this turn, written before anything decides
                    // what comes next, so every turn gets one: the last, the
                    // intermediate ones, a dispatch, an implement task
                    // (turno-vacio-es-error design D2). The dispatch loop of the
                    // connection ran every update handler before this answer
                    // resolved, so the count is complete.
                    let stopped = stop_requested || relayed || cancelled.load(Ordering::SeqCst);
                    last_turn_empty =
                        turn_was_empty(status, carried.load(Ordering::SeqCst), stopped);
                    if last_turn_empty {
                        empty_turns += 1;
                        let mut log = log.lock().await;
                        let _ = log.append(SessionEventKind::TurnEmpty {
                            stop_reason: status,
                        });
                    }
                    if cancelled.load(Ordering::SeqCst) || matches!(status, TurnStatus::Cancelled) {
                        if !relayed {
                            if let Some(queue) = &instruction_queue {
                                queue.close().await;
                            }
                            break status;
                        }
                        // Interrupted with a relay: the session continues. The flag
                        // was consumed above, so it governs this turn and not the
                        // next one.
                        //
                        // The history says so in its own event. `TurnCompleted
                        // { cancelled }` reads identically whether the agent stopped
                        // itself or a human stopped it, and a record that cannot tell
                        // those apart misreports who decided (design D4). The
                        // instruction that relayed it travels with it, because
                        // "interrupted" without "in favour of what" is half a fact.
                        if let Some(queue) = &instruction_queue {
                            let next = queue.peek().await;
                            let mut log = log.lock().await;
                            let _ = log.append(SessionEventKind::TurnInterrupted {
                                instruction: next.unwrap_or_default(),
                            });
                        }
                    }
                    // The boundary. An empty queue no longer ends the session: it
                    // parks here, inside `connect_with`, which is the only place the
                    // agent subprocess can survive — returning from this closure IS
                    // killing it (design D1).
                    //
                    // A session with no queue is single-turn by construction and
                    // must NOT gain a wait nobody asked for: the authoring flows
                    // pass `None` and expect exactly one turn.
                    let Some(queue) = &instruction_queue else {
                        break status;
                    };
                    match queue.try_take().await {
                        Some(next) => {
                            current_prompt = next.text;
                            current_instruction = Some(next.id);
                        }
                        None => {
                            // Declared AFTER any human wait has ended, never before:
                            // `end_waiting` restores `Active` unconditionally and
                            // would overwrite this (design D7).
                            if let Some(evicted) = sessions
                                .begin_idle(&meltemi_session_id, max_idle_sessions)
                                .await
                            {
                                tracing::info!(
                                    evicted,
                                    max = max_idle_sessions,
                                    "idle cap reached: closing the oldest waiting session"
                                );
                            }
                            // On the record that no turn is in flight: the
                            // log has no event for a turn that ends while the
                            // session goes on, and a daemon that dies here must
                            // not be read as one that lost a turn
                            // (conversacion-que-continua design D3).
                            note_waiting(&log, &meltemi_session_id, &waits, true).await;
                            match wait_for_instruction(
                                queue,
                                &cancel,
                                &clients,
                                no_client_grace,
                                idle_timeout,
                            )
                            .await
                            {
                                Waking::Instruction(next) => {
                                    note_waiting(&log, &meltemi_session_id, &waits, false).await;
                                    sessions.end_idle(&meltemi_session_id).await;
                                    sessions
                                        .set_state(&meltemi_session_id, SessionState::Active)
                                        .await;
                                    current_prompt = next.text;
                                    current_instruction = Some(next.id);
                                }
                                Waking::Ended(reason) => {
                                    sessions.end_idle(&meltemi_session_id).await;
                                    queue.close().await;
                                    idle_reason = Some(reason);
                                    break status;
                                }
                            }
                        }
                    }
                };

                Ok(Closing::Ran(Turns {
                    status: final_status,
                    supports_load,
                    agent_session_id,
                    idle_reason,
                    last_turn_empty,
                    empty_turns,
                    levers_applied,
                }))
            },
        );

    // The protocol, raced against the process that speaks it. The streams
    // closing would end the connection on its own, so this is not what makes an
    // early exit visible — it is what makes it legible: an agent that died at
    // launch says so, instead of arriving as a protocol error with no cause.
    // `biased` prefers the protocol, so the ordinary ending — the agent exiting
    // once the conversation is over — is never reported as an early exit.
    tokio::pin!(connecting);
    let (result, mut exited) = tokio::select! {
        biased;
        Some(error) = bind_error_rx.recv() => (Err(agent_client_protocol::Error::internal_error().data(json!(error))), None),
        outcome = &mut connecting => (outcome, None),
        status = child.status() => {
            let status = match &status {
                Ok(status) => status.to_string(),
                Err(error) => error.to_string(),
            };
            (Err(agent_client_protocol::Error::internal_error().data(
                serde_json::json!({
                    "reason": "the agent process ended before the session did",
                    "status": status,
                }),
            )), Some(status))
        }
    };

    // Why it failed and where, as the agent gave it, noted while both are
    // still in the hand (conversacion-que-continua design D7). A cause the
    // agent worded is an answer, so it happened where the session had got to.
    // Without one, a process that is already gone is what failed: the
    // protocol only found out.
    if let Err(error) = &result {
        let cause = cause_of(error, &secrets);
        if exited.is_none()
            && cause.kind.is_none()
            && let Ok(Some(status)) = child.try_status()
        {
            exited = Some(status.to_string());
        }
        let failure = match exited {
            Some(status) if cause.kind.is_none() => Failure {
                phase: FailurePhase::Exit,
                cause: plain_cause(
                    &format!("the agent process ended before the session did ({status})"),
                    &secrets,
                ),
            },
            _ => Failure {
                phase: progress.phase(),
                cause,
            },
        };
        failures.0.note_failure(&failures.1, failure).await;
    }

    // Whatever happened, the agent goes — and with it everything it launched.
    // Ending the scope is the half that reaches an intermediary's children;
    // dropping it afterwards is the half that would have run even if this line
    // never did.
    if let Err(error) = scope.end() {
        tracing::warn!(pid = agent_pid, "could not end the agent's scope: {error}");
    }
    let _ = child.try_status();
    stderr_drain.abort();

    let session_end_required = session_end.0.is_some();
    if let (Some(launch), ide) = session_end
        && did_bind.load(Ordering::SeqCst)
    {
        let status = match &result {
            Ok(Closing::Ran(t))
                if t.status == TurnStatus::Cancelled || t.idle_reason == Some("cancelled") =>
            {
                "cancelled"
            }
            Ok(Closing::Ran(t)) if t.status == TurnStatus::Completed && !t.last_turn_empty => {
                "completed"
            }
            _ => "failed",
        };
        launch.finish(&ide, status).await?;
    }
    if session_end_required
        && matches!(&result, Ok(Closing::Ran(t)) if t.status != TurnStatus::Cancelled)
        && !did_bind.load(Ordering::SeqCst)
    {
        anyhow::bail!("the native harness did not confirm Forge profile activation");
    }
    let turns = match result.map_err(|e| anyhow::anyhow!("acp session failed: {e:?}"))? {
        Closing::Ran(turns) => turns,
        Closing::LeverRefused(refusal) => return Ok(SessionRun::LeverRefused(refusal)),
    };
    // Why it ended, when it was not simply the work running out. A wait that
    // ended on its own says so. Otherwise, a session somebody stopped ends for
    // whoever stopped it: a person, the cap of waiting sessions and the
    // daemon's shutdown all cancel it the same way, and the record must not
    // call all three `completed` (conversacion-que-continua design D3).
    let ended_reason = match turns.idle_reason {
        Some(reason) if reason != "cancelled" => Some(reason.to_string()),
        _ => failures.0.stopped_by(&failures.1).await.map(str::to_string),
    };
    Ok(SessionRun::Ran(SessionOutcome {
        status: turns.status,
        denied_permissions: denials.load(Ordering::Relaxed),
        supports_load: turns.supports_load,
        agent_session_id: turns.agent_session_id,
        ended_reason,
        last_turn_empty: turns.last_turn_empty,
        empty_turns: turns.empty_turns,
        levers_applied: turns.levers_applied,
    }))
}

/// What the connection hands back when it closes.
enum Closing {
    /// Its turns ran, or it was cancelled before the first.
    Ran(Turns),
    /// A lever was refused before any prompt.
    LeverRefused(LeverRefusal),
}

/// The facts of a session whose turns ran.
struct Turns {
    status: TurnStatus,
    supports_load: bool,
    agent_session_id: Option<String>,
    idle_reason: Option<&'static str>,
    last_turn_empty: bool,
    empty_turns: u32,
    levers_applied: AnnouncedLevers,
}

/// What setting the announced levers needs from its session
/// (modelo-por-opcion-anunciada design D3).
struct LeverSetting<'a> {
    connection: &'a ConnectionTo<Agent>,
    acp_session_id: &'a SessionId,
    sessions: &'a crate::session::SessionRegistry,
    meltemi_session_id: &'a str,
    log: &'a Arc<Mutex<SessionLog>>,
    /// How long each lever may wait for its answer.
    wait: Duration,
    cancel: &'a Notify,
    cancelled: &'a AtomicBool,
}

/// How setting the announced levers ended.
enum LeverPhase {
    /// Every lever confirmed as asked: what governs from the first prompt on.
    Applied(AnnouncedLevers),
    /// One was refused, and no prompt goes out.
    Refused(LeverRefusal),
    /// The session was cancelled while a lever was being set.
    Cancelled,
}

impl LeverSetting<'_> {
    /// Sets the levers on the options the agent announced — the model first,
    /// then the effort against what the model left on offer — and takes the
    /// agent's last answer as the verdict: every lever as asked and the mode
    /// where it was, or a refusal (design D3). Each answer is recorded as the
    /// announcement it is, and the verdict as `levers_applied` or
    /// `lever_refused`.
    async fn apply(
        &self,
        announced: &crate::session_config::Announced,
        asked: &AnnouncedLevers,
    ) -> Result<LeverPhase, agent_client_protocol::Error> {
        let mode_before = lever_options::mode_of(&announced.options);
        let mut current = announced.options.clone();
        let mut answered = false;
        let mut set: Vec<Asked> = Vec::new();
        let phase = 'levers: {
            for (lever, requested) in asked.in_order() {
                // The option and the value are read against the LAST answer:
                // fixing the model can change what the effort offers.
                let chosen =
                    lever_options::option_for(&current, lever, requested).and_then(|option| {
                        lever_options::value_for(option, lever, requested)
                            .map(|value| (option.id.clone(), value))
                    });
                let (option_id, value) = match chosen {
                    Ok(chosen) => chosen,
                    Err(refusal) => break 'levers LeverPhase::Refused(refusal),
                };
                let request = self
                    .connection
                    .send_request(SetSessionConfigOptionRequest::new(
                        self.acp_session_id.clone(),
                        SessionConfigId::new(option_id.clone()),
                        value,
                    ))
                    .block_task();
                let answer =
                    match answer_or_stop(request, self.wait, self.cancel, self.cancelled).await {
                        Waited::Answer(answer) => answer?,
                        Waited::Cancelled => break 'levers LeverPhase::Cancelled,
                        Waited::Expired => {
                            break 'levers LeverPhase::Refused(lever_options::refusal(
                                lever,
                                requested,
                                LeverRefusalReason::NoAnswer,
                                None,
                            ));
                        }
                    };
                // What the agent reports back is the record — the whole
                // announcement as it now stands, not what was asked.
                current = crate::session_config::from_acp(&answer.config_options);
                answered = true;
                self.record(SessionEventKind::ConfigOptionsAnnounced {
                    options: current.clone(),
                })
                .await;
                let mode_after = match lever_options::mode_of(&current) {
                    Some(mode) => Some(mode),
                    // A mode announced by the protocol's older field never
                    // travels in this answer. The agent reports it moving by
                    // notification, and the registry has already applied every
                    // notification sent before the answer.
                    None if announced.mode_is_inherited => self
                        .sessions
                        .live_config(self.meltemi_session_id)
                        .await
                        .and_then(|config| lever_options::mode_of(&config.options)),
                    None => None,
                };
                if lever_options::mode_moved(mode_before.as_deref(), mode_after.as_deref()) {
                    break 'levers LeverPhase::Refused(lever_options::refusal(
                        lever,
                        requested,
                        LeverRefusalReason::ModeChanged,
                        mode_after,
                    ));
                }
                set.push(Asked {
                    lever,
                    option_id,
                    requested: requested.to_string(),
                });
                if let Err(refusal) = lever_options::confirmed(&current, &set) {
                    break 'levers LeverPhase::Refused(refusal);
                }
            }
            LeverPhase::Applied(asked.clone())
        };
        if answered {
            // Folded once, at the end, so a mode announced by the older field
            // stays observable while the levers are set. From here on the
            // agent's last answer is what a live change is validated against.
            self.sessions
                .update_config_options(self.meltemi_session_id, current)
                .await;
        }
        match &phase {
            LeverPhase::Applied(applied) => {
                self.record(SessionEventKind::LeversApplied {
                    model: applied.model.clone(),
                    effort: applied.effort.clone(),
                })
                .await;
            }
            LeverPhase::Refused(refusal) => {
                self.record(SessionEventKind::LeverRefused(refusal.clone()))
                    .await;
            }
            LeverPhase::Cancelled => {}
        }
        Ok(phase)
    }

    async fn record(&self, kind: SessionEventKind) {
        let mut log = self.log.lock().await;
        let _ = log.append(kind);
    }
}

/// How waiting for the agent's answer to a lever ended.
#[derive(Debug, PartialEq, Eq)]
enum Waited<T> {
    Answer(T),
    Cancelled,
    Expired,
}

/// Waits for an answer within `wait`, giving way to a cancellation of the
/// session (modelo-por-opcion-anunciada design D3).
///
/// The notifier only wakes whoever is already waiting, so the wait is armed
/// before the flag is read — the other order is the race. A wake with the flag
/// down is an interruption of a turn, and there is no turn yet: the wait goes
/// on.
async fn answer_or_stop<T>(
    answer: impl std::future::Future<Output = T>,
    wait: Duration,
    cancel: &Notify,
    cancelled: &AtomicBool,
) -> Waited<T> {
    tokio::pin!(answer);
    let expiry = tokio::time::sleep(wait);
    tokio::pin!(expiry);
    loop {
        let stop = cancel.notified();
        tokio::pin!(stop);
        stop.as_mut().enable();
        if cancelled.load(Ordering::SeqCst) {
            return Waited::Cancelled;
        }
        tokio::select! {
            biased;
            () = &mut stop => {}
            answer = &mut answer => return Waited::Answer(answer),
            () = &mut expiry => return Waited::Expired,
        }
    }
}

/// Notes in the index whether the session waits for its next instruction.
async fn note_waiting(
    log: &Arc<Mutex<SessionLog>>,
    session_id: &str,
    (agent_command, project_root): &(Vec<String>, PathBuf),
    waiting: bool,
) {
    let path = log.lock().await.path().to_path_buf();
    if let Err(error) =
        crate::session_index::note_waiting(&path, session_id, agent_command, project_root, waiting)
    {
        tracing::warn!(%error, "the session's wait was not noted in the index");
    }
}

/// Whether an update is the agent's work, as opposed to a description of the
/// session (turno-vacio-es-error design D1).
///
/// A message or a thought counts when it has content: text that is not only
/// whitespace, or anything that is not text at all. A tool call, its update
/// and a plan always count. The echo of the prompt, the announcements and the
/// usage report do not. Anything a later protocol adds counts as work, because
/// the verdict must never blame the provider for a shape Meltemi cannot read.
pub(crate) fn carries_work(update: &SessionUpdate) -> bool {
    match update {
        SessionUpdate::AgentMessageChunk(chunk) | SessionUpdate::AgentThoughtChunk(chunk) => {
            match &chunk.content {
                ContentBlock::Text(text) => !text.text.trim().is_empty(),
                _ => true,
            }
        }
        SessionUpdate::UserMessageChunk(_)
        | SessionUpdate::AvailableCommandsUpdate(_)
        | SessionUpdate::CurrentModeUpdate(_)
        | SessionUpdate::ConfigOptionUpdate(_)
        | SessionUpdate::SessionInfoUpdate(_)
        | SessionUpdate::UsageUpdate(_) => false,
        _ => true,
    }
}

/// Whether a turn is declared empty (turno-vacio-es-error design D2): it ended
/// `completed`, carried nothing, and nobody asked it to stop.
pub(crate) fn turn_was_empty(status: TurnStatus, carried: u32, stopped: bool) -> bool {
    status == TurnStatus::Completed && carried == 0 && !stopped
}

/// Renders an ACP session id as a plain string (it serializes as a string).
fn session_id_string(id: &SessionId) -> Option<String> {
    serde_json::to_value(id)
        .ok()
        .and_then(|v| v.as_str().map(str::to_string))
}

/// Shared, cheaply-cloneable state the ACP callbacks need.
struct HandlerState {
    peer: Peer,
    log: Arc<Mutex<SessionLog>>,
    session_id: String,
    /// What is decided before a request is escalated.
    governance: Arc<Governance>,
    /// The daemon's pending-permission queue.
    pending: PendingQueue,
    /// Count of denied permissions this turn.
    denials: Arc<AtomicU32>,
    /// What the turn in flight carried: every update that is the agent's work,
    /// and every permission request (turno-vacio-es-error design D1).
    carried: Arc<AtomicU32>,
    /// The wait policy of this flow (espera-humana D2).
    wait: WaitPolicy,
    /// Reconnect grace before the constitutional no-client deny (D3).
    no_client_grace: Duration,
    /// Registry of initialized clients the wait observes (D3).
    clients: crate::clients::ClientRegistry,
    /// The session registry, to declare the session blocked while it waits.
    sessions: crate::session::SessionRegistry,
    /// The same signal the prompt races. A permission waiting on a human is the
    /// one place where a turn can be stopped and nobody would notice: the agent
    /// is blocked on our answer, so it cannot honour a cancel it never gets to
    /// read (redirigir-turno design D3).
    cancel: Arc<Notify>,
}

/// What ended a session's wait for its next instruction.
enum Waking {
    /// An instruction arrived; it becomes the next turn.
    Instruction(crate::session::Accepted),
    /// The wait is over for a stated reason, and the session ends with it.
    Ended(&'static str),
}

/// Parks the session between turns until something happens, and says what.
///
/// Four ways out, and every one of them is a fact rather than a timeout in
/// disguise:
///
/// - an instruction arrived (the point of waiting at all);
/// - the session was cancelled — `session/cancel`, or the daemon's ordered
///   shutdown, which cancels every session and then waits for them to go;
/// - nobody has been connected for the grace: a session waiting for an
///   instruction with no client to send one is waiting for nobody. This reuses
///   the future the constitutional deny already runs on, rather than inventing
///   a second idea of "nobody is there" (design D4);
/// - the idle timeout elapsed.
///
/// Correctness of the first rests on the queue's ordering contract: mutate,
/// signal, and only then release the lock — so an instruction landing between
/// the check and the await leaves a permit rather than being missed.
async fn wait_for_instruction(
    queue: &crate::session::InstructionQueue,
    cancel: &Arc<Notify>,
    clients: &crate::clients::ClientRegistry,
    no_client_grace: Duration,
    idle_timeout: Duration,
) -> Waking {
    // Zero means "do not wait", which is exactly the behaviour before this
    // change existed. Kept reachable so the whole feature has an off switch
    // that is one config line, not a rebuild.
    if idle_timeout.is_zero() {
        return Waking::Ended("idle_disabled");
    }
    let deadline = tokio::time::sleep(idle_timeout);
    tokio::pin!(deadline);
    let no_clients = no_clients_sustained(clients.watch(), no_client_grace);
    tokio::pin!(no_clients);

    loop {
        // Check first, await second. The other order is the race.
        if let Some(instruction) = queue.try_take().await {
            return Waking::Instruction(instruction);
        }
        if !queue.accepting().await {
            return Waking::Ended("cancelled");
        }
        tokio::select! {
            () = queue.wait_for_work() => continue,
            () = cancel.notified() => return Waking::Ended("cancelled"),
            () = &mut no_clients => return Waking::Ended("no_client"),
            () = &mut deadline => return Waking::Ended("idle_timeout"),
        }
    }
}

/// The resolution of a permission whose turn was interrupted.
///
/// `Cancelled` is what goes back to the agent, and `Interrupted` is who is
/// recorded as having decided it. `denied: true` is not bookkeeping pedantry: an
/// unanswered request that stops counting as a denial would let a propose report
/// "no denials" for a turn a human cut short (design D3).
fn cancelled_resolution() -> Resolution {
    Resolution {
        outcome: PermissionOutcome::Cancelled,
        decided_by: PermissionDecidedBy::Interrupted,
        rule: None,
        denied: true,
    }
}

/// Logs an agent update, which is what forwards it to every interested
/// connection (4.3). The publication used to live here, and that is exactly why
/// a live client saw the agent's prose but never the prompt that opened the turn
/// nor the completion that closed it: those are written elsewhere. It now
/// belongs to the log itself (lanzador-conversacional D3), so this appends and
/// nothing more — publishing here as well would deliver every update twice.
async fn forward_update(state: &HandlerState, notification: SessionNotification) {
    if carries_work(&notification.update) {
        state.carried.fetch_add(1, Ordering::SeqCst);
    }
    // Three of these updates are not only history. They say the session's
    // announcement has changed, and a surface reading the old one offers a
    // lever the agent no longer has — or hides one it just gained. So the
    // state moves first, and the log records both facts in the order they
    // happened (apagado-entero-y-modos design D7).
    let reannounced = match &notification.update {
        // The agent changed its own mode. Which of the two forms the option
        // came from does not matter here: either way it is the session's mode
        // option, and this is its new value.
        SessionUpdate::CurrentModeUpdate(update) => {
            state
                .sessions
                .set_current_mode(&state.session_id, &update.current_mode_id.0)
                .await
        }
        // A new list replaces the old one WHOLE. It is what the agent says it
        // has now, and merging would invent an announcement that is neither
        // what it said before nor what it says now.
        SessionUpdate::ConfigOptionUpdate(update) => {
            let options = crate::session_config::from_acp(&update.config_options);
            state
                .sessions
                .update_config_options(&state.session_id, options.clone())
                .await;
            Some(options)
        }
        // Seen, and deliberately not taken: commands are not options. They
        // have no value to set and no announcement to validate a choice
        // against, so folding them into this list would put something in front
        // of the human that nothing here can honour. Giving them a place of
        // their own is another change.
        SessionUpdate::AvailableCommandsUpdate(_) => None,
        _ => None,
    };

    let update = serde_json::to_value(&notification.update).unwrap_or(Value::Null);
    let mut log = state.log.lock().await;
    let _ = log.append(SessionEventKind::AgentUpdate { update });
    if let Some(options) = reannounced {
        let _ = log.append(SessionEventKind::ConfigOptionsAnnounced { options });
    }
}

/// Decides a permission request: consult the rules first (allow/deny without
/// bothering the human), and only escalate to the pending queue when no rule
/// applies. Every outcome is logged with its provenance (rule/human/timeout)
/// and counted toward the turn's denials (proxy-permisos D1/D2/D5).
async fn passthrough_permission(
    state: &HandlerState,
    request: &RequestPermissionRequest,
) -> RequestPermissionOutcome {
    // A question is the agent at work, whatever the answer turns out to be.
    state.carried.fetch_add(1, Ordering::SeqCst);
    {
        let mut log = state.log.lock().await;
        let _ = log.append(SessionEventKind::PermissionRequested {
            request: serde_json::to_value(request).unwrap_or(Value::Null),
        });
    }

    let tool_call = serde_json::to_value(&request.tool_call).unwrap_or(Value::Null);
    let facts = RequestFacts::from_tool_call(&tool_call);
    let options: Vec<PermissionOption> = request.options.iter().map(to_meltemi_option).collect();

    // A request that offers no way to REFUSE is not a permission request: it is
    // a question, and the options are its answers. A rule has no opinion about
    // which answer is right — it would pick the first one that happens to carry
    // an "allow" kind and call that a decision. So rules do not decide these,
    // and they escalate.
    //
    // The criterion is read off the wire rather than guessed: `deny_outcome`
    // already cannot deny such a request (it has nothing to select), which is
    // the same fact seen from the other side. Deny-by-default is meaningless
    // where there is no deny, so the answer has to come from a person
    // (preguntas-del-agente).
    let resolution = loop {
        let decision = if can_be_refused(&options) {
            state.governance.decide(&facts)
        } else {
            RuleDecision::Ask
        };
        let resolution = match decision {
            RuleDecision::Allow(rule) => Resolution {
                outcome: allow_outcome(&options),
                decided_by: PermissionDecidedBy::Rule,
                rule: Some(rule),
                denied: false,
            },
            RuleDecision::Deny(rule) => Resolution {
                outcome: deny_outcome(&options),
                decided_by: PermissionDecidedBy::Rule,
                rule: Some(rule),
                denied: true,
            },
            RuleDecision::Ask => escalate(state, &facts, &tool_call, &options).await,
        };

        let mut log = state.log.lock().await;
        // A grant of `full` is good only while its stretch runs. It is counted
        // and written under the lock the stretch ends under, so the account of
        // a stretch is exactly what the log names as granted before its end —
        // and one that gets here after the end was never the mode's: whatever
        // governs now decides it again.
        let granted = matches!(resolution.outcome, PermissionOutcome::Selected { .. });
        if granted
            && !resolution.denied
            && crate::governance::granted_by_full(resolution.rule.as_ref())
            && !state.governance.count(&facts)
        {
            continue;
        }
        let _ = log.append(SessionEventKind::PermissionDecided {
            // Recorded whether or not the mode intervened: a history that names
            // it only where it changed something cannot be read backwards.
            mode: state.governance.mode(),
            outcome: serde_json::to_value(&resolution.outcome).unwrap_or(Value::Null),
            decided_by: resolution.decided_by,
            denied: Some(resolution.denied),
            rule: resolution.rule.clone(),
        });
        break resolution;
    };
    if resolution.denied {
        state.denials.fetch_add(1, Ordering::Relaxed);
    }
    to_acp_outcome(resolution.outcome)
}

/// Escalates a request with no matching rule to the human via the pending
/// queue: it registers the request, fires the live `permission/request` push
/// to the initiating client (fast path), and awaits the queue — the push
/// answer or a `permission/decide` from any client, first one wins. The wait
/// is governed by the flow's policy (espera-humana): a bounded policy expires
/// audited as `timeout`; while clients are connected, `while-connected` waits
/// for the human; when the last client disconnects and the reconnect grace
/// passes, the constitutional deny fires explicit and audited (§3).
async fn escalate(
    state: &HandlerState,
    facts: &RequestFacts,
    tool_call: &Value,
    options: &[PermissionOption],
) -> Resolution {
    let tool = facts
        .tool
        .clone()
        .unwrap_or_else(|| "permission".to_string());
    let summary = tool_call
        .get("title")
        .and_then(Value::as_str)
        .map(str::to_string)
        .unwrap_or_else(|| tool.clone());

    let deadline = match state.wait {
        WaitPolicy::Bounded(seconds) => Some(Instant::now() + Duration::from_secs(seconds)),
        WaitPolicy::WhileConnected => None,
    };
    let (request_id, mut rx) = state
        .pending
        .register(NewRequest {
            session_id: state.session_id.clone(),
            tool,
            summary,
            options: options.to_vec(),
            facts: facts.clone(),
            described: state.governance.describe(facts, tool_call, options),
            deadline,
        })
        .await;
    // A rule or a mode decided while this was on its way to the queue found
    // nothing here to resolve.
    state
        .pending
        .settle(&state.session_id, &state.governance)
        .await;

    // From here the session is blocked on a human: say so, so `session/list`
    // distinguishes a session waiting on YOU from one hard at work
    // (sesion-esperando). Counted, so concurrent requests nest correctly.
    state.sessions.begin_waiting(&state.session_id).await;

    // Fire the live push in the background; its answer feeds the queue like a
    // decide (first-wins). Its FAILURE feeds nothing: the queue is the only
    // source of resolution (espera-humana D1).
    spawn_live_push(state, &request_id, tool_call, options);

    // The tool call the request referred to, when the agent named one: the
    // notification promises it, so it must not travel empty when it is known.
    let tool_call_id = tool_call
        .get("toolCallId")
        .and_then(Value::as_str)
        .map(str::to_string);

    let bounded = async {
        match deadline {
            Some(at) => tokio::time::sleep_until(tokio::time::Instant::from_std(at)).await,
            None => std::future::pending().await,
        }
    };
    tokio::pin!(bounded);
    let no_clients = no_clients_sustained(state.clients.watch(), state.no_client_grace);
    tokio::pin!(no_clients);

    // Already signalled before this request even arrived: there is no waiter to
    // wake, so asking is the only way to find out. Without this the turn would
    // sit here until the deadline, which is precisely the wait the interruption
    // was meant to end.
    if state.sessions.is_interrupting(&state.session_id).await {
        state.pending.drop_request(&request_id).await;
        state.sessions.end_waiting(&state.session_id).await;
        return cancelled_resolution();
    }

    let resolution = tokio::select! {
        r = &mut rx => r.ok(),
        _ = state.cancel.notified() => {
            // The request leaves the tray outright — no grace, because there is
            // no longer a turn for an answer to belong to. `Cancelled` already
            // counts as a denial in the ledger, so interrupting does not open a
            // hole in the audit (design D3).
            state.pending.drop_request(&request_id).await;
            state.sessions.end_waiting(&state.session_id).await;
            return cancelled_resolution();
        }
        _ = &mut bounded => {
            state.pending.expire(&request_id).await;
            state.peer.notify(
                methods::PERMISSION_TIMEOUT,
                &PermissionTimeoutParams {
                    session_id: state.session_id.clone(),
                    tool_call_id: tool_call_id.clone(),
                },
            );
            None
        }
        _ = &mut no_clients => {
            // The constitutional deny (§3), explicit and audited. It goes
            // through the queue so a decide racing it is reconciled
            // first-wins; either way the resolution arrives on `rx`.
            default_deny_queue(&state.pending, &request_id).await;
            rx.await.ok()
        }
    };
    // However it resolved, the session is no longer blocked on this request.
    state.sessions.end_waiting(&state.session_id).await;

    resolution.unwrap_or_else(|| Resolution {
        outcome: deny_outcome(options),
        decided_by: PermissionDecidedBy::Timeout,
        rule: None,
        denied: true,
    })
}

/// Completes when the client count stays at zero for the whole grace window.
/// A client connecting during the grace restarts the vigil; a registry that
/// disappears (daemon teardown) never fires.
async fn no_clients_sustained(mut clients: tokio::sync::watch::Receiver<usize>, grace: Duration) {
    loop {
        // Wait until the count reaches zero.
        while *clients.borrow_and_update() > 0 {
            if clients.changed().await.is_err() {
                return std::future::pending().await;
            }
        }
        // Zero now: it must stay zero for the whole grace.
        let reconnected = tokio::time::timeout(grace, async {
            loop {
                if clients.changed().await.is_err() {
                    // Registry gone: never fire the deny from here.
                    return false;
                }
                if *clients.borrow_and_update() > 0 {
                    return true;
                }
            }
        })
        .await;
        match reconnected {
            // A client returned within the grace: keep waiting for the human.
            Ok(true) => continue,
            Ok(false) => return std::future::pending().await,
            // Grace elapsed with zero clients: fire.
            Err(_) => return,
        }
    }
}

/// Sends `permission/request` to the initiating client and feeds the queue
/// with its ANSWER only. A transport failure — connection gone, push never
/// answered — resolves nothing: the request stays pending for whoever
/// connects (espera-humana D1).
fn spawn_live_push(
    state: &HandlerState,
    request_id: &str,
    tool_call: &Value,
    options: &[PermissionOption],
) {
    let peer = state.peer.clone();
    let pending = state.pending.clone();
    let request_id = request_id.to_string();
    let bound = match state.wait {
        WaitPolicy::Bounded(seconds) => Some(Duration::from_secs(seconds)),
        WaitPolicy::WhileConnected => None,
    };
    let params = PermissionRequestParams {
        session_id: state.session_id.clone(),
        tool_call: tool_call.clone(),
        options: options.to_vec(),
        // The queue's own id travels with the push (aprobador-en-el-cli D4).
        request_id: Some(request_id.clone()),
    };
    tokio::spawn(async move {
        let push = peer.request(methods::PERMISSION_REQUEST, &params);
        let answer = match bound {
            // Bounded policy: don't leak the task past the deadline. An
            // unbounded push ends when the client answers or its connection
            // closes (the request future fails on disconnect).
            Some(bound) => match tokio::time::timeout(bound, push).await {
                Ok(answer) => answer,
                Err(_) => return,
            },
            None => push.await,
        };
        match answer {
            Ok(value) => match serde_json::from_value::<PermissionRequestResult>(value) {
                Ok(result) => {
                    let option_id = match result.outcome {
                        PermissionOutcome::Selected { option_id } => Some(option_id),
                        PermissionOutcome::Cancelled => None,
                    };
                    pending.decide(&request_id, option_id).await;
                }
                // A malformed answer is still an explicit answer: deny.
                Err(_) => default_deny_queue(&pending, &request_id).await,
            },
            // Transport failure: the request stays pending for the queue.
            Err(_) => {
                tracing::debug!(%request_id, "permission push failed; request stays pending");
            }
        }
    });
}

/// Resolves a pending request as a default-deny (no client answered).
async fn default_deny_queue(pending: &PendingQueue, request_id: &str) {
    pending
        .resolve(
            request_id,
            Resolution {
                outcome: PermissionOutcome::Cancelled,
                decided_by: PermissionDecidedBy::DefaultDeny,
                rule: None,
                denied: true,
            },
        )
        .await;
}

/// The deny outcome: select a reject option, or cancel the turn if the agent
/// offered none.
fn deny_outcome(options: &[PermissionOption]) -> PermissionOutcome {
    match options.iter().find(|o| {
        matches!(
            o.kind,
            PermissionOptionKind::RejectOnce | PermissionOptionKind::RejectAlways
        )
    }) {
        Some(option) => PermissionOutcome::Selected {
            option_id: option.option_id.clone(),
        },
        None => PermissionOutcome::Cancelled,
    }
}

/// Maps the client's decision back to an ACP outcome.
fn to_acp_outcome(outcome: PermissionOutcome) -> RequestPermissionOutcome {
    match outcome {
        PermissionOutcome::Cancelled => RequestPermissionOutcome::Cancelled,
        PermissionOutcome::Selected { option_id } => {
            RequestPermissionOutcome::Selected(SelectedPermissionOutcome::new(option_id))
        }
    }
}

/// Maps an ACP permission option into the Meltemi contract shape.
fn to_meltemi_option(option: &AcpPermissionOption) -> PermissionOption {
    PermissionOption {
        option_id: option.option_id.to_string(),
        name: option.name.clone(),
        kind: to_meltemi_kind(option.kind),
    }
}

fn to_meltemi_kind(kind: AcpPermissionOptionKind) -> PermissionOptionKind {
    match kind {
        AcpPermissionOptionKind::AllowOnce => PermissionOptionKind::AllowOnce,
        AcpPermissionOptionKind::AllowAlways => PermissionOptionKind::AllowAlways,
        AcpPermissionOptionKind::RejectOnce => PermissionOptionKind::RejectOnce,
        // Unknown future kinds are treated as a one-time rejection.
        _ => PermissionOptionKind::RejectAlways,
    }
}

fn map_stop_reason(reason: StopReason) -> TurnStatus {
    match reason {
        StopReason::EndTurn => TurnStatus::Completed,
        StopReason::Cancelled => TurnStatus::Cancelled,
        StopReason::Refusal => TurnStatus::Refused,
        StopReason::MaxTokens => TurnStatus::MaxTokens,
        StopReason::MaxTurnRequests => TurnStatus::MaxTurnRequests,
        _ => TurnStatus::Completed,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Scenario: La causa del adaptador llega entera
    #[test]
    fn a_cause_an_adapter_worded_travels_as_it_came() {
        let refusal = agent_client_protocol::Error::new(
            -32010,
            "the official `claude` CLI: the binary could not be launched".to_string(),
        )
        .data(json!({
            "kind": "provider_cli_not_launchable",
            "layer": "the official `claude` CLI",
            "detail": "the binary could not be launched",
            "remedy": "Install the provider CLI and sign in.",
        }));
        assert_eq!(
            cause_of(&refusal, &[]),
            FailureCause {
                kind: Some("provider_cli_not_launchable".into()),
                layer: Some("the official `claude` CLI".into()),
                detail: "the binary could not be launched".into(),
                remedy: Some("Install the provider CLI and sign in.".into()),
            }
        );
    }

    // Scenario: Un agente sin causa estructurada conserva su mensaje
    #[test]
    fn an_error_with_only_a_message_keeps_the_message_as_the_detail() {
        let bare = agent_client_protocol::Error::new(-32000, "Authentication required".to_string());
        assert_eq!(
            cause_of(&bare, &[]),
            FailureCause {
                detail: "Authentication required".into(),
                ..FailureCause::default()
            }
        );
        // What its data says in words is part of what it said.
        let worded = agent_client_protocol::Error::internal_error().data(json!("boom"));
        assert_eq!(cause_of(&worded, &[]).detail, "Internal error: boom");
        // Data that is neither a refusal nor words is kept as it is written,
        // and never read as a class.
        let odd = agent_client_protocol::Error::internal_error().data(json!({ "code": 7 }));
        let cause = cause_of(&odd, &[]);
        assert_eq!(cause.kind, None);
        assert_eq!(cause.detail, r#"Internal error: {"code":7}"#);
        // A kind with no detail is not a cause an adapter words.
        let half = agent_client_protocol::Error::internal_error().data(json!({ "kind": "x" }));
        assert_eq!(cause_of(&half, &[]).kind, None);
    }

    #[test]
    fn no_value_of_the_launch_environment_is_kept_and_the_text_is_bounded() {
        let secrets = vec!["sk-live-0123456789".to_string(), "1".to_string()];
        let leaked = agent_client_protocol::Error::internal_error().data(json!({
            "kind": "provider_refused_session",
            "layer": "launched with sk-live-0123456789",
            "detail": "key sk-live-0123456789 was refused 1 time",
            "remedy": "check sk-live-0123456789",
        }));
        let cause = cause_of(&leaked, &secrets);
        let written = serde_json::to_string(&cause).expect("a cause");
        assert!(!written.contains("sk-live-0123456789"), "{written}");
        // A value too short to mean anything is left: blanking every `1`
        // would hide the rest.
        assert_eq!(cause.detail, "key [redacted] was refused 1 time");

        let long = agent_client_protocol::Error::new(-32000, "é".repeat(MOST_OF_A_CAUSE));
        let kept = cause_of(&long, &[]).detail;
        assert!(
            kept.len() <= MOST_OF_A_CAUSE + '…'.len_utf8(),
            "{}",
            kept.len()
        );
        assert!(kept.ends_with('…'));
    }

    #[test]
    fn a_session_says_how_far_it_got() {
        let progress = Progress::new();
        assert_eq!(
            progress.phase(),
            FailurePhase::Launch,
            "nothing was launched yet"
        );
        for phase in FailurePhase::ALL {
            progress.reach(phase);
            assert_eq!(progress.clone().phase(), phase);
        }
    }

    mod empty_turn {
        use super::*;
        use agent_client_protocol::schema::v1::{
            AvailableCommandsUpdate, ConfigOptionUpdate, ContentChunk, CurrentModeUpdate,
            ImageContent, Plan, SessionInfoUpdate, ToolCall, ToolCallUpdate, ToolCallUpdateFields,
            UsageUpdate,
        };

        fn said(text: &str) -> SessionUpdate {
            SessionUpdate::AgentMessageChunk(ContentChunk::new(ContentBlock::Text(
                TextContent::new(text),
            )))
        }

        #[test]
        fn any_word_or_action_is_work() {
            // Scenario: Un turno con cualquier palabra o acción no es vacío
            assert!(carries_work(&said("done")));
            assert!(carries_work(&SessionUpdate::ToolCall(ToolCall::new(
                "t-1",
                "Read file"
            ))));
        }

        #[test]
        fn thinking_a_tool_update_a_plan_or_an_image_is_work() {
            // Scenario: Un turno que solo piensa, actualiza una herramienta o su plan no es vacío
            assert!(carries_work(&SessionUpdate::AgentThoughtChunk(
                ContentChunk::new(ContentBlock::Text(TextContent::new("considering")))
            )));
            assert!(carries_work(&SessionUpdate::ToolCallUpdate(
                ToolCallUpdate::new("t-1", ToolCallUpdateFields::new())
            )));
            assert!(carries_work(&SessionUpdate::Plan(Plan::new(Vec::new()))));
            assert!(carries_work(&SessionUpdate::AgentMessageChunk(
                ContentChunk::new(ContentBlock::Image(ImageContent::new("AAAA", "image/png")))
            )));
        }

        #[test]
        fn a_chunk_of_only_whitespace_is_not_work() {
            // Scenario: Un fragmento de solo espacios no cuenta como trabajo
            assert!(!carries_work(&said("")));
            assert!(!carries_work(&said("  \n\t ")));
            assert!(!carries_work(&SessionUpdate::AgentThoughtChunk(
                ContentChunk::new(ContentBlock::Text(TextContent::new(" ")))
            )));
        }

        #[test]
        fn what_describes_the_session_is_not_work() {
            // Scenario: Lo que describe la sesión no cuenta como trabajo
            for update in [
                SessionUpdate::UserMessageChunk(ContentChunk::new(ContentBlock::Text(
                    TextContent::new("the prompt, echoed"),
                ))),
                SessionUpdate::AvailableCommandsUpdate(AvailableCommandsUpdate::new(Vec::new())),
                SessionUpdate::CurrentModeUpdate(CurrentModeUpdate::new("default")),
                SessionUpdate::ConfigOptionUpdate(ConfigOptionUpdate::new(Vec::new())),
                SessionUpdate::SessionInfoUpdate(SessionInfoUpdate::new()),
                SessionUpdate::UsageUpdate(UsageUpdate::new(0, 200_000)),
            ] {
                assert!(!carries_work(&update), "{update:?}");
            }
        }

        #[test]
        fn only_a_completed_turn_that_carried_nothing_and_was_not_stopped_is_empty() {
            assert!(turn_was_empty(TurnStatus::Completed, 0, false));
            assert!(
                !turn_was_empty(TurnStatus::Completed, 1, false),
                "it carried something"
            );
            assert!(
                !turn_was_empty(TurnStatus::Completed, 0, true),
                "a human stopped it, whatever the agent answered"
            );
            for status in [
                TurnStatus::Cancelled,
                TurnStatus::Refused,
                TurnStatus::MaxTokens,
                TurnStatus::MaxTurnRequests,
            ] {
                assert!(
                    !turn_was_empty(status, 0, false),
                    "{status:?} did not finish"
                );
            }
        }
    }

    /// A queue with a log, for the waiting tests.
    async fn wait_fixture(tag: &str) -> (crate::session::InstructionQueue, std::path::PathBuf) {
        let dir =
            std::env::temp_dir().join(format!("meltemi-acp-wait-{}-{tag}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let registry = crate::session::SessionRegistry::default();
        registry
            .register("s-1", vec!["mock".into()], "/repo".into())
            .await;
        let log = Arc::new(Mutex::new(
            SessionLog::create(&dir, "proj", "s-1").expect("a log to write to"),
        ));
        let queue = registry
            .enable_direction("s-1", log.clone())
            .await
            .expect("the session takes direction");
        (queue, dir)
    }

    // Scenario: Sin clientes sostenidamente, la espera termina
    #[tokio::test]
    async fn a_wait_with_nobody_connected_ends_rather_than_holding_an_agent() {
        // A session waiting for an instruction with no client to send one is
        // waiting for nobody, and what it is holding is a live agent
        // subprocess. This reuses the very future the constitutional deny runs
        // on, rather than inventing a second idea of "nobody is there".
        let (queue, dir) = wait_fixture("no-clients").await;
        let clients = crate::clients::ClientRegistry::default();
        let cancel = Arc::new(Notify::new());

        let waking = tokio::time::timeout(
            Duration::from_secs(5),
            wait_for_instruction(
                &queue,
                &cancel,
                &clients,
                Duration::from_millis(20),
                Duration::from_secs(600),
            ),
        )
        .await
        .expect("the wait ended long before the idle timeout");
        assert!(
            matches!(waking, Waking::Ended("no_client")),
            "and it says which of the four ways out it took"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn a_client_that_stays_keeps_the_wait_open_until_the_instruction_arrives() {
        // The other side of the same rule: with someone connected, the wait is
        // for them, and it ends when they say something.
        let (queue, dir) = wait_fixture("with-client").await;
        let clients = crate::clients::ClientRegistry::default();
        let _attending = clients.register();
        let cancel = Arc::new(Notify::new());

        let log = Arc::new(Mutex::new(
            SessionLog::create(&dir, "proj", "s-1").expect("a log"),
        ));
        let sender = queue.clone();
        tokio::spawn(async move {
            tokio::time::sleep(Duration::from_millis(30)).await;
            sender.enqueue("here you go".into(), &log).await;
        });

        let waking = tokio::time::timeout(
            Duration::from_secs(5),
            wait_for_instruction(
                &queue,
                &cancel,
                &clients,
                Duration::from_millis(20),
                Duration::from_secs(600),
            ),
        )
        .await
        .expect("the wait ended");
        match waking {
            Waking::Instruction(next) => assert_eq!(next.text, "here you go"),
            Waking::Ended(reason) => panic!("a connected client is somebody: got `{reason}`"),
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    fn option(id: &str, kind: PermissionOptionKind) -> PermissionOption {
        PermissionOption {
            option_id: id.into(),
            name: id.into(),
            kind,
        }
    }

    mod lever_wait {
        use super::*;

        #[tokio::test]
        async fn an_answer_in_time_is_the_answer() {
            let cancel = Notify::new();
            let cancelled = AtomicBool::new(false);
            let waited =
                answer_or_stop(async { 7 }, Duration::from_secs(5), &cancel, &cancelled).await;
            assert_eq!(waited, Waited::Answer(7));
        }

        #[tokio::test]
        async fn no_answer_within_the_wait_expires() {
            let cancel = Notify::new();
            let cancelled = AtomicBool::new(false);
            let waited = answer_or_stop(
                std::future::pending::<()>(),
                Duration::from_millis(30),
                &cancel,
                &cancelled,
            )
            .await;
            assert_eq!(waited, Waited::Expired);
        }

        #[tokio::test]
        async fn a_cancellation_already_raised_stops_before_waiting() {
            let cancel = Notify::new();
            let cancelled = AtomicBool::new(true);
            let waited = answer_or_stop(
                std::future::pending::<()>(),
                Duration::from_secs(30),
                &cancel,
                &cancelled,
            )
            .await;
            assert_eq!(waited, Waited::Cancelled);
        }

        #[tokio::test]
        async fn a_cancellation_during_the_wait_stops_it_at_once() {
            let cancel = Arc::new(Notify::new());
            let cancelled = Arc::new(AtomicBool::new(false));
            let (raise, lower) = (Arc::clone(&cancel), Arc::clone(&cancelled));
            // The order `SessionRegistry::cancel` uses: the flag, then the wake.
            tokio::spawn(async move {
                tokio::time::sleep(Duration::from_millis(20)).await;
                lower.store(true, Ordering::SeqCst);
                raise.notify_waiters();
            });
            let started = Instant::now();
            let waited = answer_or_stop(
                std::future::pending::<()>(),
                Duration::from_secs(30),
                &cancel,
                &cancelled,
            )
            .await;
            assert_eq!(waited, Waited::Cancelled);
            assert!(started.elapsed() < Duration::from_secs(10));
        }

        #[tokio::test]
        async fn a_wake_without_a_cancellation_keeps_waiting_for_the_answer() {
            // An interruption wakes the same notifier without raising the
            // flag; before the first prompt there is no turn to interrupt.
            let cancel = Arc::new(Notify::new());
            let cancelled = AtomicBool::new(false);
            let (tx, rx) = tokio::sync::oneshot::channel::<u8>();
            let wake = Arc::clone(&cancel);
            tokio::spawn(async move {
                tokio::time::sleep(Duration::from_millis(20)).await;
                wake.notify_waiters();
                tokio::time::sleep(Duration::from_millis(20)).await;
                let _ = tx.send(3);
            });
            let waited = answer_or_stop(
                async { rx.await.expect("answered") },
                Duration::from_secs(30),
                &cancel,
                &cancelled,
            )
            .await;
            assert_eq!(waited, Waited::Answer(3));
        }
    }

    #[test]
    fn a_rule_only_selects_options_the_agent_offered() {
        // Invariant: a rule never widens the choice — allow/deny select from
        // the offered options, and cancel when the matching kind is absent.
        let both = [
            option("y", PermissionOptionKind::AllowOnce),
            option("n", PermissionOptionKind::RejectOnce),
        ];
        assert_eq!(
            allow_outcome(&both),
            PermissionOutcome::Selected {
                option_id: "y".into()
            }
        );
        assert_eq!(
            deny_outcome(&both),
            PermissionOutcome::Selected {
                option_id: "n".into()
            }
        );

        // No allow option offered: an allow rule cannot invent one → cancel.
        let deny_only = [option("n", PermissionOptionKind::RejectOnce)];
        assert_eq!(allow_outcome(&deny_only), PermissionOutcome::Cancelled);

        // No reject option offered: a deny rule cancels the turn instead.
        let allow_only = [option("y", PermissionOptionKind::AllowOnce)];
        assert_eq!(deny_outcome(&allow_only), PermissionOutcome::Cancelled);
    }
}

/// The test of the independent review of modo-sin-preguntas (task 1.8) at the
/// bridge that writes each decision down. It asserts a promise of the spec
/// delta, failed against the bridge as it was first written, and holds now.
#[cfg(test)]
mod review {
    use super::*;
    use agent_client_protocol::schema::v1::{ToolCallUpdate, ToolCallUpdateFields, ToolKind};
    use meltemi_proto::{AutonomyMode, AutonomyUntil, SessionEvent};

    const SESSION: &str = "s-review";

    /// The bridge of one session, with everything real but the agent.
    struct Rig {
        state: Arc<HandlerState>,
        dir: PathBuf,
        _attending: crate::clients::ClientGuard,
    }

    impl Rig {
        async fn new(tag: &str) -> Self {
            let dir = std::env::temp_dir()
                .join(format!("meltemi-acp-review-{}-{tag}", std::process::id()));
            let _ = std::fs::remove_dir_all(&dir);
            let repo = dir.join("repo");
            std::fs::create_dir_all(repo.join("src")).expect("a project");

            // A client that is connected and answers no push.
            #[cfg(windows)]
            let endpoint = format!(r"\\.\pipe\meltemid-acp-review-{}-{tag}", std::process::id());
            #[cfg(unix)]
            let endpoint = dir.join("daemon.sock").display().to_string();
            let mut listener = crate::transport::Listener::bind(&endpoint)
                .await
                .expect("bind");
            tokio::spawn(async move {
                let _held = listener.accept().await;
                std::future::pending::<()>().await;
            });
            let (peer, mut incoming) =
                Peer::start(crate::transport::connect(&endpoint).await.expect("connect"));
            tokio::spawn(async move { while incoming.recv().await.is_some() {} });

            let clients = crate::clients::ClientRegistry::default();
            let attending = clients.register();
            let sessions = crate::session::SessionRegistry::default();
            sessions
                .register(SESSION, vec!["mock".into()], repo.display().to_string())
                .await;
            let log = Arc::new(Mutex::new(
                SessionLog::create(&dir.join("data"), "proj", SESSION).expect("a log"),
            ));
            let governance = Governance::new(
                crate::tree::SessionTree::new(&repo, None),
                &repo,
                crate::permissions::RuleSet::default(),
                crate::governance::Posture::default(),
            );
            let state = Arc::new(HandlerState {
                peer,
                log,
                session_id: SESSION.into(),
                governance,
                pending: PendingQueue::default(),
                denials: Arc::new(AtomicU32::new(0)),
                carried: Arc::new(AtomicU32::new(0)),
                wait: WaitPolicy::Bounded(120),
                no_client_grace: Duration::from_secs(120),
                clients,
                sessions,
                cancel: Arc::new(Notify::new()),
            });
            Self {
                state,
                dir,
                _attending: attending,
            }
        }

        fn governed(&self) -> Governed {
            Governed {
                governance: Arc::clone(&self.state.governance),
                log: self.state.log.clone(),
            }
        }

        /// What the session's log holds, in the order it was written.
        async fn written(&self) -> Vec<SessionEventKind> {
            let path = self.state.log.lock().await.path().to_path_buf();
            std::fs::read_to_string(path)
                .expect("the log")
                .lines()
                .filter_map(|line| serde_json::from_str::<SessionEvent>(line).ok())
                .map(|event| event.kind)
                .collect()
        }
    }

    impl Drop for Rig {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.dir);
        }
    }

    fn to_run(command: &str) -> RequestPermissionRequest {
        RequestPermissionRequest::new(
            SessionId::new("agent-session"),
            ToolCallUpdate::new(
                "run-command",
                ToolCallUpdateFields::new()
                    .kind(ToolKind::Execute)
                    .title(command.to_string())
                    .raw_input(json!({ "command": command })),
            ),
            vec![
                AcpPermissionOption::new("allow", "Allow", AcpPermissionOptionKind::AllowOnce),
                AcpPermissionOption::new("reject", "Reject", AcpPermissionOptionKind::RejectOnce),
            ],
        )
    }

    /// permission-rules, "Sin preguntas termina solo y rinde cuentas":
    ///
    /// > Al salir del modo, el registro SHALL contener cuántas peticiones
    /// > concedió y de qué clase
    ///
    /// and acp-session: "Cada decisión tomada dentro del tramo SHALL nombrar el
    /// modo". The mode is read when the request is decided, and the grant is
    /// counted and written when the bridge next holds the log. The stretch can
    /// end in between — here a person declares `full` for the turn, which
    /// resolves the command that was waiting, and the turn is stopped before
    /// the bridge has written that down. Both are one request each, handled on
    /// their own tasks; the order below is one the scheduler is free to pick,
    /// and it is forced here by running the three on one thread.
    ///
    /// What the log then says: the stretch ended having granted nothing, and
    /// after its end a command was granted by `mode:full`. The agent ran it.
    #[tokio::test]
    async fn the_account_holds_every_grant_the_log_attributes_to_the_mode() {
        let rig = Rig::new("account-race").await;
        let state = Arc::clone(&rig.state);
        let bridge = tokio::spawn(async move {
            let request = to_run("rm -rf build");
            passthrough_permission(&state, &request).await
        });
        // No mode: the command waits for a person.
        for _ in 0..400 {
            if rig.state.pending.snapshot().await.len() == 1 {
                break;
            }
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
        assert_eq!(rig.state.pending.snapshot().await.len(), 1, "it waits");

        // `session/set-autonomy` with `full` for the turn: the door, and then
        // what was waiting is resolved, as its handler does.
        let entered =
            crate::full_mode::enter(&rig.governed(), SESSION, AutonomyUntil::Turn, "review").await;
        assert_eq!(entered.ok(), Some(true));
        assert_eq!(
            rig.state
                .pending
                .settle(SESSION, &rig.state.governance)
                .await,
            1,
            "the mode grants what waited"
        );
        // `session/direct` with `interrupt`: the stretch for the turn ends now,
        // as its handler does before anything else.
        crate::full_mode::end_of_turn(&rig.state.governance, &rig.state.log, SESSION).await;

        // (Added with the fix.) A grant that reaches the log after its stretch
        // ended was never the mode's, so the request is decided again by what
        // governs now — nothing — and waits for a person. An interruption drops
        // what waits; this rig has none, so the test does it.
        for _ in 0..400 {
            if let Some(waiting) = rig.state.pending.snapshot().await.first() {
                rig.state.pending.decide(&waiting.request_id, None).await;
                break;
            }
            tokio::time::sleep(Duration::from_millis(5)).await;
        }

        let outcome = tokio::time::timeout(Duration::from_secs(10), bridge)
            .await
            .expect("the bridge answers")
            .expect("and does not panic");
        let ran = matches!(outcome, RequestPermissionOutcome::Selected(_));

        let written = rig.written().await;
        let left = written
            .iter()
            .position(|kind| {
                matches!(
                    kind,
                    SessionEventKind::AutonomyChanged {
                        from: Some(AutonomyMode::Full),
                        cause: Some(_),
                        ..
                    }
                )
            })
            .expect("the stretch ended, and the log says so");
        let SessionEventKind::AutonomyChanged {
            granted: Some(account),
            ..
        } = &written[left]
        else {
            panic!(
                "the end of a stretch carries its account: {:?}",
                written[left]
            )
        };
        let by_the_mode = |kinds: &[SessionEventKind]| {
            kinds
                .iter()
                .filter(|kind| {
                    matches!(
                        kind,
                        SessionEventKind::PermissionDecided { rule, denied, .. }
                            if crate::governance::granted_by_full(rule.as_ref())
                                && *denied != Some(true)
                    )
                })
                .count()
        };
        let inside = by_the_mode(&written[..left]);
        let after = by_the_mode(&written[left..]);
        assert_eq!(
            (account.total() as usize, after),
            (inside + after, 0),
            "the account of the stretch says {} granted; the log attributes {} to \
             `mode:full` before its end and {} after it (the agent was told it may run \
             the command: {ran}):\n{written:#?}",
            account.total(),
            inside,
            after
        );
    }
}
