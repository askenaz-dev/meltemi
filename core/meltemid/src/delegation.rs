// SPDX-License-Identifier: Apache-2.0

//! Explicit, local coordination. A Lead Agent can delegate inside one project.
//! Its MCP helper carries a session capability in its inherited environment.
//! There is no MCP path to the permission queue or to another Lead Agent.

use meltemi_proto::{AutonomyMode, SessionEvent, SessionEventKind, WorktreeDispatchParams};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    collections::HashMap,
    io::BufRead,
    path::{Path, PathBuf},
    sync::Arc,
};
use tokio::sync::{Mutex, Notify};

use crate::{
    config::LeadLimits as Limits,
    rpc::{Peer, RpcError},
    server::DaemonState,
    session_log::SessionLog,
};

pub(crate) const SERVER: &str = "meltemi-lead";
pub(crate) const TOKEN_ENV: &str = "MELTEMI_LEAD_SESSION_TOKEN";
const JOB_LIMIT: usize = 24;
const INSTRUCTION_LIMIT: usize = 16_000;
const SUMMARY_LIMIT: usize = 4_000;

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Worker {
    id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    parent_id: Option<String>,
    #[serde(default)]
    depth: usize,
    task: String,
    agent: String,
    status: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    specification: Option<SpecTask>,
    #[serde(skip_serializing_if = "Option::is_none")]
    session_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    worktree: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    sha: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    summary: Option<String>,
}

impl Worker {
    fn active(&self) -> bool {
        matches!(
            self.status.as_str(),
            "queued" | "preparing" | "running" | "stopping"
        )
    }
}

#[derive(Default)]
struct Jobs {
    workers: Vec<Worker>,
    questions: Vec<String>,
    stopping: bool,
    coordinator_ended: bool,
    closing: bool,
    tokens: HashMap<String, WorkerScope>,
}

impl Jobs {
    fn check_launch(
        &self,
        task: &str,
        parent: Option<&str>,
        depth: usize,
        limits: Limits,
    ) -> Result<(), RpcError> {
        if depth > limits.depth {
            return Err(RpcError::invalid_params(format!(
                "Limit: {} levels of delegation.",
                limits.depth
            )));
        }
        if let Some(parent) = parent
            && !self
                .workers
                .iter()
                .any(|worker| worker.id == parent && worker.status == "running")
        {
            return Err(RpcError::invalid_params(
                "This worker no longer has an active turn.",
            ));
        }
        let siblings = || {
            self.workers
                .iter()
                .filter(|worker| worker.parent_id.as_deref() == parent)
        };
        if self.stopping || self.closing || self.coordinator_ended {
            return Err(RpcError::invalid_params(
                "This Lead Agent is stopping or has ended.",
            ));
        }
        if self.workers.len() >= JOB_LIMIT {
            return Err(RpcError::invalid_params(
                "Limit: 24 workers per Lead Agent session.",
            ));
        }
        if siblings().filter(|worker| worker.active()).count() >= limits.parallel {
            return Err(RpcError::invalid_params(format!(
                "Limit: {} concurrent workers for this coordinator.",
                limits.parallel
            )));
        }
        if siblings().any(|old| old.task == task && old.active()) {
            return Err(RpcError::invalid_params(
                "That task already has an active worker.",
            ));
        }
        if siblings().filter(|old| old.task == task).count() >= limits.attempts {
            return Err(RpcError::invalid_params(format!(
                "Limit: {} attempts for this task.",
                limits.attempts
            )));
        }
        Ok(())
    }
}

pub(crate) struct Lead {
    session: String,
    token: String,
    root: PathBuf,
    base: String,
    limits: Limits,
    log: Arc<Mutex<SessionLog>>,
    jobs: Mutex<Jobs>,
    finished: Notify,
}

#[derive(Clone)]
struct WorkerScope {
    worker: String,
    session: String,
    depth: usize,
}

#[derive(Default)]
pub(crate) struct Delegation {
    leads: Mutex<HashMap<String, Arc<Lead>>>,
}

pub(crate) struct Assignment {
    lead: Arc<Lead>,
    id: String,
    pub(crate) instruction: String,
    pub(crate) base: String,
    pub(crate) specification: Option<SpecTask>,
    pub(crate) requirements: Vec<crate::commit::Requirement>,
    pub(crate) description: String,
    depth: usize,
}

impl Lead {
    async fn audit(&self, kind: SessionEventKind) -> Result<(), RpcError> {
        self.log
            .lock()
            .await
            .append(kind)
            .map_err(RpcError::internal)?;
        Ok(())
    }

    async fn worker_event(&self, worker: &Worker) -> Result<(), RpcError> {
        self.audit(SessionEventKind::LeadWorker {
            worker: json!(worker),
        })
        .await
    }
}

pub(crate) fn coordinator_command() -> Result<String, RpcError> {
    let daemon = std::env::current_exe().map_err(RpcError::internal)?;
    let cli = daemon.with_file_name(format!("meltemi{}", std::env::consts::EXE_SUFFIX));
    if !cli.is_file() {
        return Err(RpcError::invalid_params(
            "Lead Agent needs meltemi beside meltemid.",
        ));
    }
    Ok(cli.to_string_lossy().into_owned())
}

impl Delegation {
    pub(crate) async fn register(
        &self,
        session: &str,
        root: &Path,
        base: String,
        limits: Limits,
        log: Arc<Mutex<SessionLog>>,
    ) -> Result<String, RpcError> {
        let token = uuid::Uuid::new_v4().to_string();
        let lead = Arc::new(Lead {
            session: session.into(),
            token: token.clone(),
            root: root.to_owned(),
            base,
            limits,
            log,
            jobs: Mutex::default(),
            finished: Notify::new(),
        });
        lead.audit(SessionEventKind::LeadStarted {}).await?;
        self.leads.lock().await.insert(session.into(), lead);
        Ok(token)
    }

    pub(crate) async fn permission_snapshot(
        &self,
        mut pending: Vec<meltemi_proto::PendingPermission>,
    ) -> Vec<meltemi_proto::PendingPermission> {
        if pending.is_empty() {
            return pending;
        }
        let leads: Vec<_> = self.leads.lock().await.values().cloned().collect();
        for lead in leads {
            let jobs = lead.jobs.lock().await;
            for item in &mut pending {
                if jobs
                    .workers
                    .iter()
                    .any(|worker| worker.session_id.as_deref() == Some(&item.session_id))
                {
                    item.coordinator_session_id = Some(lead.session.clone());
                }
            }
        }
        pending
    }

    pub(crate) async fn coordinator_ended(&self, session: &str) {
        let lead = self.leads.lock().await.get(session).cloned();
        if let Some(lead) = lead {
            let mut jobs = lead.jobs.lock().await;
            jobs.coordinator_ended = true;
            if !jobs.workers.iter().any(Worker::active) {
                self.leads.lock().await.remove(session);
            }
        }
    }

    async fn by_token(&self, token: &str) -> Result<(Arc<Lead>, Option<WorkerScope>), RpcError> {
        let leads: Vec<_> = self.leads.lock().await.values().cloned().collect();
        for lead in leads {
            if lead.token == token {
                return Ok((lead, None));
            }
            let scope = lead.jobs.lock().await.tokens.get(token).cloned();
            if let Some(scope) = scope {
                return Ok((lead, Some(scope)));
            }
        }
        Err(RpcError::invalid_params(
            "Lead Agent authorization expired.",
        ))
    }
}

fn task_id(task: &str) -> bool {
    !task.is_empty()
        && task.len() <= 64
        && task
            .bytes()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, b'-' | b'.'))
}

fn checked_text(text: &str) -> bool {
    !text.trim().is_empty() && text.len() <= INSTRUCTION_LIMIT
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Scope {
    session_id: String,
    project_root: String,
    #[serde(default)]
    keep_workers: bool,
}

pub(crate) async fn list(state: &DaemonState) -> Value {
    let leads: Vec<_> = state
        .delegation
        .leads
        .lock()
        .await
        .values()
        .cloned()
        .collect();
    let mut active = Vec::new();
    for lead in leads {
        let running = state.sessions.is_running(&lead.session).await;
        let jobs = lead.jobs.lock().await;
        if running || jobs.workers.iter().any(Worker::active) {
            active.push(json!({"sessionId":lead.session,"projectRoot":lead.root}));
        }
    }
    json!({"sessions":active})
}

pub(crate) async fn status(params: Value, state: &DaemonState) -> Result<Value, RpcError> {
    let scope: Scope = serde_json::from_value(params).map_err(RpcError::internal)?;
    let lead = state
        .delegation
        .leads
        .lock()
        .await
        .get(&scope.session_id)
        .cloned();
    if let Some(lead) = lead {
        if crate::paths::project_key(&lead.root)
            != crate::paths::project_key(Path::new(&scope.project_root))
        {
            return Ok(json!({"enabled":false}));
        }
        let running = state.sessions.is_running(&scope.session_id).await;
        let jobs = lead.jobs.lock().await;
        return Ok(
            json!({"enabled":true, "workers":jobs.workers, "questions":jobs.questions,
            "running": running || jobs.workers.iter().any(Worker::active), "stopping":jobs.stopping,
            "limits":lead.limits}),
        );
    }
    if uuid::Uuid::parse_str(&scope.session_id).is_err() {
        return Err(RpcError::invalid_params("Expected a session UUID."));
    }
    let root = PathBuf::from(scope.project_root);
    let key = crate::paths::project_key(&root);
    let log = state
        .data_dir
        .join("projects")
        .join(key)
        .join("sessions")
        .join(format!("{}.jsonl", scope.session_id));
    let mut enabled = false;
    let mut workers: Vec<Worker> = Vec::new();
    let mut questions = Vec::new();
    if let Ok(file) = std::fs::File::open(log) {
        for event in std::io::BufReader::new(file)
            .lines()
            .map_while(Result::ok)
            .filter_map(|line| serde_json::from_str::<SessionEvent>(&line).ok())
        {
            match event.kind {
                SessionEventKind::LeadStarted {} => enabled = true,
                SessionEventKind::LeadQuestion { question } => questions.push(question),
                SessionEventKind::LeadWorker { worker } => {
                    if let Ok(worker) = serde_json::from_value::<Worker>(worker) {
                        if let Some(existing) = workers.iter_mut().find(|old| old.id == worker.id) {
                            *existing = worker;
                        } else {
                            workers.push(worker);
                        }
                    }
                }
                _ => {}
            }
        }
    }
    for worker in &mut workers {
        if worker.active() {
            worker.status = "interrupted".into();
        }
    }
    Ok(
        json!({"enabled":enabled, "workers":workers, "questions":questions, "running":false, "stopping":false}),
    )
}

pub(crate) async fn stop(params: Value, state: &DaemonState) -> Result<Value, RpcError> {
    let scope: Scope = serde_json::from_value(params).map_err(RpcError::internal)?;
    let lead = state
        .delegation
        .leads
        .lock()
        .await
        .get(&scope.session_id)
        .cloned()
        .ok_or_else(|| {
            RpcError::invalid_params("This Lead Agent is not running in this daemon.")
        })?;
    if crate::paths::project_key(&lead.root)
        != crate::paths::project_key(Path::new(&scope.project_root))
    {
        return Err(RpcError::invalid_params(
            "This Lead Agent belongs to a different project.",
        ));
    }
    let mut jobs = lead.jobs.lock().await;
    jobs.closing = true;
    jobs.stopping |= !scope.keep_workers;
    lead.finished.notify_waiters();
    for worker in jobs
        .workers
        .iter_mut()
        .filter(|worker| !scope.keep_workers && worker.active())
    {
        worker.status = "stopping".into();
        if let Some(session) = &worker.session_id {
            state.sessions.cancel(session).await;
        }
        if lead.worker_event(worker).await.is_err() {
            tracing::warn!("Could not record a delegated worker's cancellation request");
        }
    }
    let coordinator = state.sessions.is_running(&lead.session).await;
    if coordinator {
        state.sessions.cancel(&lead.session).await;
    }
    Ok(json!({"requested":true}))
}

#[derive(Deserialize)]
struct Tool {
    token: String,
    name: String,
    #[serde(default)]
    arguments: Value,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub(crate) struct SpecTask {
    pub(crate) change: String,
    pub(crate) task: String,
    #[serde(default)]
    pub(crate) requirements: Vec<String>,
}

impl SpecTask {
    fn resolve(
        &self,
        root: &Path,
        base: &str,
    ) -> Result<(String, Vec<crate::commit::Requirement>), RpcError> {
        if !crate::subscriptions::is_valid_name(&self.change)
            || !task_id(&self.task)
            || self.requirements.len() > 16
        {
            return Err(RpcError::invalid_params(
                "Use a change slug, task ID and at most 16 requirement references.",
            ));
        }
        let tasks = crate::git::run(
            root,
            &[
                "show",
                &format!("{base}:.meltemi/changes/{}/tasks.md", self.change),
            ],
        )
        .map_err(|_| {
            RpcError::invalid_params(
                "The change needs a committed tasks.md at the Lead Agent's base.",
            )
        })?;
        let task = crate::implement::parse_tasks(&tasks)
            .into_iter()
            .find(|task| task.id == self.task)
            .ok_or_else(|| {
                RpcError::invalid_params(
                    "The specified task is absent from tasks.md at the Lead Agent's base.",
                )
            })?;
        let mut requirements = Vec::new();
        for reference in &self.requirements {
            let (capability, slug) = reference
                .split_once('/')
                .filter(|(cap, slug)| {
                    crate::subscriptions::is_valid_name(cap)
                        && crate::subscriptions::is_valid_name(slug)
                })
                .ok_or_else(|| {
                    RpcError::invalid_params(
                        "Each requirement must be capability/requirement-slug.",
                    )
                })?;
            let paths = [
                format!(
                    "{base}:.meltemi/changes/{}/specs/{capability}/spec.md",
                    self.change
                ),
                format!("{base}:.meltemi/specs/{capability}/spec.md"),
            ];
            let heading = paths
                .iter()
                .filter_map(|path| crate::git::run(root, &["show", path]).ok())
                .find_map(|spec| {
                    spec.lines()
                        .filter_map(|line| line.strip_prefix("### Requirement: "))
                        .find(|heading| crate::commit::slug_requirement(heading) == slug)
                        .map(str::to_owned)
                })
                .ok_or_else(|| {
                    RpcError::invalid_params(format!(
                        "Requirement {reference} is absent at the Lead Agent's base."
                    ))
                })?;
            requirements.push(crate::commit::Requirement {
                capability: capability.into(),
                requirement: heading,
            });
        }
        Ok((task.description, requirements))
    }
}

#[derive(Deserialize)]
struct Delegate {
    task: String,
    agent: String,
    instruction: String,
    specification: Option<SpecTask>,
}

pub(crate) async fn tool(
    params: Value,
    state: &Arc<DaemonState>,
    peer: &Peer,
) -> Result<Value, RpcError> {
    let tool: Tool = serde_json::from_value(params)
        .map_err(|_| RpcError::invalid_params("Invalid Lead Agent tool request."))?;
    let (lead, caller) = state.delegation.by_token(&tool.token).await?;
    let caller_session = caller
        .as_ref()
        .map_or(lead.session.as_str(), |scope| scope.session.as_str());
    if !state.sessions.is_running(caller_session).await {
        return Err(RpcError::invalid_params(
            "This Lead Agent session has ended.",
        ));
    }
    match tool.name.as_str() {
        "delegate" => {
            let params: Delegate = serde_json::from_value(tool.arguments).map_err(|_| {
                RpcError::invalid_params("Delegate requires task, agent and instruction.")
            })?;
            delegate(lead, caller, params, state, peer).await
        }
        "report" => {
            let id = tool.arguments.get("workerId").and_then(Value::as_str);
            let wait = tool
                .arguments
                .get("waitSeconds")
                .and_then(Value::as_u64)
                .unwrap_or(0);
            report(
                &lead,
                caller.as_ref().map(|scope| scope.worker.as_str()),
                id,
                wait,
            )
            .await
        }
        "ask_human" => {
            let question = tool
                .arguments
                .get("question")
                .and_then(Value::as_str)
                .filter(|text| checked_text(text))
                .ok_or_else(|| RpcError::invalid_params("Ask requires a bounded question."))?;
            let mut jobs = lead.jobs.lock().await;
            if jobs.closing || jobs.coordinator_ended || jobs.questions.len() >= JOB_LIMIT {
                return Err(RpcError::invalid_params(
                    "This Lead Agent cannot record another question.",
                ));
            }
            lead.audit(SessionEventKind::LeadQuestion {
                question: question.into(),
            })
            .await?;
            jobs.questions.push(question.into());
            Ok(
                json!({"recorded":true,"instruction":"End your turn and wait for the person to reply."}),
            )
        }
        _ => Err(RpcError::invalid_params("Unknown Lead Agent tool.")),
    }
}

async fn report(
    lead: &Lead,
    parent: Option<&str>,
    id: Option<&str>,
    wait_seconds: u64,
) -> Result<Value, RpcError> {
    let deadline =
        tokio::time::Instant::now() + std::time::Duration::from_secs(wait_seconds.min(25));
    loop {
        let finished = lead.finished.notified();
        tokio::pin!(finished);
        finished.as_mut().enable();
        {
            let jobs = lead.jobs.lock().await;
            let workers: Vec<_> = jobs
                .workers
                .iter()
                .filter(|worker| {
                    parent.is_none_or(|parent| worker.parent_id.as_deref() == Some(parent))
                })
                .filter(|worker| id.is_none_or(|id| worker.id == id))
                .collect();
            if id.is_some() && workers.is_empty() {
                return Err(RpcError::invalid_params(
                    "Unknown worker in this Lead Agent.",
                ));
            }
            if jobs.closing
                || jobs.coordinator_ended
                || tokio::time::Instant::now() >= deadline
                || !workers.iter().any(|worker| worker.active())
            {
                return Ok(match id {
                    Some(_) => json!(workers[0]),
                    None => json!(workers),
                });
            }
        }
        let _ = tokio::time::timeout_at(deadline, finished).await;
    }
}

async fn delegate(
    lead: Arc<Lead>,
    caller: Option<WorkerScope>,
    params: Delegate,
    state: &Arc<DaemonState>,
    peer: &Peer,
) -> Result<Value, RpcError> {
    if !task_id(&params.task) || !checked_text(&params.instruction) {
        return Err(RpcError::invalid_params(
            "Use a stable task ID and a nonempty instruction of at most 16000 bytes.",
        ));
    }
    let config = crate::config::Config::load(&state.config_dir, Some(&lead.root));
    let bundled = crate::fleet::bundled_dir();
    let resolved = crate::levels::resolve_fleet_agent(
        &config,
        &params.agent,
        &std::env::var_os("PATH").unwrap_or_default(),
        bundled.as_deref(),
    )?;
    if !matches!(
        resolved.agent_id.as_deref(),
        Some("claude-code" | "codex-cli")
    ) || !matches!(resolved.launch, crate::levels::Launch::Acp { .. })
    {
        return Err(RpcError::invalid_params(
            "Choose Claude Code, Codex CLI, or one of their launch profiles.",
        ));
    }

    let depth = caller.as_ref().map_or(1, |scope| scope.depth + 1);
    let parent_id = caller.map(|scope| scope.worker);
    let (description, requirements) = params
        .specification
        .as_ref()
        .map(|spec| spec.resolve(&lead.root, &lead.base))
        .transpose()?
        .unwrap_or_else(|| {
            (
                format!("Implement delegated task {}", params.task),
                Vec::new(),
            )
        });
    let id = uuid::Uuid::new_v4().simple().to_string();
    let worker = Worker {
        id: id.clone(),
        parent_id,
        depth,
        task: params.task,
        agent: params.agent.clone(),
        status: "queued".into(),
        specification: params.specification.clone(),
        session_id: None,
        worktree: None,
        sha: None,
        summary: None,
    };
    {
        let mut jobs = lead.jobs.lock().await;
        jobs.check_launch(
            &worker.task,
            worker.parent_id.as_deref(),
            depth,
            lead.limits,
        )?;
        lead.worker_event(&worker).await?;
        jobs.workers.push(worker.clone());
    }
    let assignment = Assignment {
        lead: lead.clone(),
        id,
        base: lead.base.clone(),
        instruction: params.instruction,
        specification: params.specification,
        requirements,
        description,
        depth,
    };
    let dispatch = WorktreeDispatchParams {
        project_root: lead.root.to_string_lossy().into_owned(),
        change: format!("lead-{}", lead.session),
        task: worker.id.clone(),
        agent: params.agent,
        mode: Some(AutonomyMode::Manual),
        model: None,
        effort: None,
    };
    let state = state.clone();
    let peer = peer.clone();
    let reply = json!(worker);
    tokio::spawn(async move {
        let result =
            crate::server::dispatch_worktree(dispatch, &state, &peer, Some(&assignment)).await;
        assignment.finish(&state, result).await;
    });
    Ok(reply)
}

pub(crate) fn attach_tools(
    token: String,
    command: String,
    env: &mut Vec<(String, String)>,
    servers: &mut Vec<crate::config::McpServerConfig>,
) {
    env.retain(|(key, _)| key != TOKEN_ENV && key != "MELTEMI_LEAD_ENDPOINT");
    env.push((TOKEN_ENV.into(), token));
    env.push(("MELTEMI_LEAD_ENDPOINT".into(), crate::paths::endpoint()));
    servers.retain(|server| server.name != SERVER);
    servers.push(crate::config::McpServerConfig {
        name: SERVER.into(),
        transport: crate::config::McpTransport::Stdio {
            command,
            args: vec!["lead-mcp".into()],
            env: Vec::new(),
        },
    });
}

impl Assignment {
    pub(crate) async fn attach_worker_tools(
        &self,
        session: &str,
        env: &mut Vec<(String, String)>,
        servers: &mut Vec<crate::config::McpServerConfig>,
    ) -> Result<(), RpcError> {
        if self.depth < self.lead.limits.depth {
            let command = coordinator_command()?;
            let token = uuid::Uuid::new_v4().to_string();
            self.lead.jobs.lock().await.tokens.insert(
                token.clone(),
                WorkerScope {
                    worker: self.id.clone(),
                    session: session.into(),
                    depth: self.depth,
                },
            );
            attach_tools(token, command, env, servers);
        }
        Ok(())
    }

    pub(crate) async fn started(
        &self,
        state: &DaemonState,
        session_id: &str,
        worktree: &str,
        log: &Mutex<SessionLog>,
    ) -> Result<(), RpcError> {
        let mut jobs = self.lead.jobs.lock().await;
        let stopping = jobs.stopping;
        let worker = jobs
            .workers
            .iter_mut()
            .find(|worker| worker.id == self.id)
            .ok_or_else(|| RpcError::invalid_params("Unknown delegated worker."))?;
        worker.session_id = Some(session_id.into());
        worker.worktree = Some(worktree.into());
        worker.status = if stopping { "stopping" } else { "preparing" }.into();
        if stopping {
            state.sessions.cancel(session_id).await;
        }
        self.lead.worker_event(worker).await?;
        let mut record = json!(worker);
        record["coordinatorSessionId"] = json!(self.lead.session);
        log.lock()
            .await
            .append(SessionEventKind::LeadWorker { worker: record })
            .map_err(RpcError::internal)?;
        Ok(())
    }

    pub(crate) async fn ready(&self) {
        let mut jobs = self.lead.jobs.lock().await;
        if let Some(worker) = jobs.workers.iter_mut().find(|worker| worker.id == self.id)
            && worker.status == "preparing"
        {
            worker.status = "running".into();
            if self.lead.worker_event(worker).await.is_err() {
                tracing::warn!("Could not record the start of a delegated worker's turn");
            }
        }
    }

    async fn finish(&self, state: &DaemonState, result: Result<Value, RpcError>) {
        let mut jobs = self.lead.jobs.lock().await;
        jobs.tokens.retain(|_, scope| scope.worker != self.id);
        let Some(worker) = jobs.workers.iter_mut().find(|worker| worker.id == self.id) else {
            return;
        };
        match result {
            Ok(result) => {
                let empty = result
                    .get("emptyTurn")
                    .and_then(Value::as_bool)
                    .unwrap_or(false);
                worker.status = if empty {
                    "empty"
                } else {
                    result
                        .get("status")
                        .and_then(Value::as_str)
                        .unwrap_or("failed")
                }
                .into();
                worker.sha = result.get("sha").and_then(Value::as_str).map(str::to_owned);
                worker.summary = worker.session_id.as_deref().and_then(|id| {
                    let key = crate::paths::project_key(&self.lead.root);
                    let log = state
                        .data_dir
                        .join("projects")
                        .join(key)
                        .join("sessions")
                        .join(format!("{id}.jsonl"));
                    final_output(&log)
                });
            }
            Err(error) => {
                if let Some(session) = &worker.session_id {
                    state
                        .sessions
                        .set_state(session, meltemi_proto::SessionState::Ended)
                        .await;
                }
                worker.status = "failed".into();
                worker.summary = Some(error.message);
            }
        }
        if self.lead.worker_event(worker).await.is_err() {
            tracing::warn!("Could not record a delegated worker's final outcome");
        }
        self.lead.finished.notify_waiters();
        if jobs.coordinator_ended && !jobs.workers.iter().any(Worker::active) {
            state
                .delegation
                .leads
                .lock()
                .await
                .remove(&self.lead.session);
        }
    }
}

fn final_output(log: &Path) -> Option<String> {
    let input = std::io::BufReader::new(std::fs::File::open(log).ok()?);
    let mut output = String::new();
    for event in input
        .lines()
        .map_while(Result::ok)
        .filter_map(|line| serde_json::from_str::<SessionEvent>(&line).ok())
    {
        match event.kind {
            SessionEventKind::PromptSent { .. } => output.clear(),
            SessionEventKind::AgentUpdate { update }
                if update.get("sessionUpdate").and_then(Value::as_str)
                    == Some("agent_message_chunk") =>
            {
                if let Some(text) = update.pointer("/content/text").and_then(Value::as_str) {
                    output.push_str(text);
                    if output.len() > SUMMARY_LIMIT {
                        let boundary = output.ceil_char_boundary(output.len() - SUMMARY_LIMIT);
                        output.drain(..boundary);
                    }
                }
            }
            _ => {}
        }
    }
    (!output.trim().is_empty()).then_some(output)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn worker(id: &str, task: &str, status: &str) -> Worker {
        Worker {
            id: id.into(),
            parent_id: None,
            depth: 1,
            task: task.into(),
            agent: "codex-cli".into(),
            status: status.into(),
            specification: None,
            session_id: None,
            worktree: None,
            sha: None,
            summary: None,
        }
    }

    #[test]
    fn delegation_restricts_concurrent_workers_and_retries() {
        let mut jobs = Jobs {
            workers: vec![worker("1", "read", "running")],
            ..Jobs::default()
        };
        assert!(
            jobs.check_launch("review", None, 1, Limits::default())
                .is_ok()
        );
        assert!(
            jobs.check_launch("read", None, 1, Limits::default())
                .is_err()
        );
        jobs.workers.push(worker("2", "review", "queued"));
        assert!(
            jobs.check_launch("verify", None, 1, Limits::default())
                .is_err()
        );
        jobs.workers[0].status = "completed".into();
        jobs.workers[1].status = "completed".into();
        jobs.workers.push(worker("3", "read", "refused"));
        assert!(
            jobs.check_launch("read", None, 1, Limits::default())
                .is_ok()
        );
        jobs.workers.push(worker("4", "read", "failed"));
        assert!(
            jobs.check_launch("read", None, 1, Limits::default())
                .is_err()
        );
        jobs.stopping = true;
        assert!(
            jobs.check_launch("verify", None, 1, Limits::default())
                .is_err()
        );
    }

    #[test]
    fn depth_and_parallel_limits_are_per_coordinator() {
        let limits = Limits {
            depth: 2,
            parallel: 1,
            attempts: 2,
        };
        let mut jobs = Jobs {
            workers: vec![worker("parent", "read", "running")],
            ..Jobs::default()
        };
        assert!(jobs.check_launch("verify", None, 1, limits).is_err());
        assert!(
            jobs.check_launch("verify", Some("parent"), 2, limits)
                .is_ok()
        );
        assert!(
            jobs.check_launch("verify", Some("parent"), 3, limits)
                .is_err()
        );
        let mut child = worker("child", "verify", "running");
        child.parent_id = Some("parent".into());
        child.depth = 2;
        jobs.workers.push(child);
        assert!(
            jobs.check_launch("another", Some("parent"), 2, limits)
                .is_err()
        );
    }

    #[tokio::test]
    async fn lead_capability_is_scoped_and_report_can_wait_for_a_worker() {
        let root = std::env::temp_dir().join(format!("meltemi-lead-test-{}", uuid::Uuid::new_v4()));
        let id = uuid::Uuid::new_v4().to_string();
        let project_key = crate::paths::project_key(&root);
        let log = Arc::new(Mutex::new(
            SessionLog::create(&root, &project_key, &id).unwrap(),
        ));
        let delegation = Delegation::default();
        let token = delegation
            .register(&id, &root, "base".into(), Limits::default(), log.clone())
            .await
            .unwrap();
        assert!(delegation.by_token(&id).await.is_err());
        assert!(delegation.by_token("invalid").await.is_err());
        let (lead, _) = delegation.by_token(&token).await.unwrap();
        lead.jobs
            .lock()
            .await
            .workers
            .push(worker("worker", "review", "running"));
        assert_eq!(
            report(&lead, None, Some("worker"), 0).await.unwrap()["status"],
            "running"
        );
        assert!(report(&lead, None, Some("unknown"), 0).await.is_err());
        let receiver = tokio::spawn({
            let lead = lead.clone();
            async move { report(&lead, None, Some("worker"), 5).await.unwrap() }
        });
        tokio::task::yield_now().await;
        lead.jobs.lock().await.workers[0].status = "completed".into();
        lead.finished.notify_waiters();
        assert_eq!(receiver.await.unwrap()["status"], "completed");
        drop((lead, delegation, log));
        let _ = std::fs::remove_dir_all(root);
    }
}
