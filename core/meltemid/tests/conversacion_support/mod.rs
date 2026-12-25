// SPDX-License-Identifier: Apache-2.0

//! What the end-to-end tests of `conversacion-que-continua` share: a fixture
//! project that points at the scripted agent, a daemon that keeps its state in
//! a folder no earlier run used, and a client that keeps what it is notified.
//!
//! Every test runs against temporary fixtures and the scripted agent: never
//! this repository's root, never a real agent, never the network.

#![allow(dead_code)]

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde_json::{Value, json};
use tokio::sync::mpsc;

use meltemi_proto::{InitializeParams, PROTOCOL_VERSION, PeerInfo, methods};
use meltemid::rpc::{Incoming, Peer, RpcError};
use meltemid::server::{DaemonState, serve_until_shutdown};
use meltemid::transport::{Listener, connect};

/// How long a step of a test may take before it is a failure.
pub const STEP: Duration = Duration::from_secs(30);

/// A workspace binary, next to this test's own executable.
pub fn workspace_bin(name: &str) -> PathBuf {
    let mut dir = std::env::current_exe().expect("current exe");
    dir.pop();
    if dir.ends_with("deps") {
        dir.pop();
    }
    let path = dir.join(if cfg!(windows) {
        format!("{name}.exe")
    } else {
        name.to_string()
    });
    assert!(
        path.exists(),
        "{name} was not built at {}; run `cargo build --workspace` first",
        path.display()
    );
    path
}

/// An endpoint of this test process alone, never the user's own.
pub fn endpoint(tag: &str) -> String {
    #[cfg(windows)]
    {
        format!(r"\\.\pipe\meltemid-e2e-conv-{}-{tag}", std::process::id())
    }
    #[cfg(unix)]
    {
        std::env::temp_dir()
            .join(format!(
                "meltemid-e2e-conv-{}-{tag}.sock",
                std::process::id()
            ))
            .to_string_lossy()
            .into_owned()
    }
}

/// The agent command of a fixture: the scripted agent with `mock_args`, as a
/// TOML array body.
pub fn mock_command(mock_args: &[&str]) -> String {
    let mock = workspace_bin("mock-agent");
    let mut command = format!("'{}'", mock.display().to_string().replace('\\', "/"));
    for arg in mock_args {
        command.push_str(&format!(", '{}'", arg.replace('\\', "/")));
    }
    command
}

/// A folder of this test's own, spelled the way the daemon will spell it.
pub fn fresh_root(tag: &str) -> PathBuf {
    let root = std::env::temp_dir().join(format!("meltemi-e2e-conv-{}-{tag}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join(".meltemi")).expect("the fixture's folder");
    let resolved = root.canonicalize().unwrap_or_else(|_| root.clone());
    #[cfg(windows)]
    {
        let shown = resolved.to_string_lossy();
        if let Some(plain) = shown.strip_prefix(r"\\?\")
            && !plain.starts_with("UNC\\")
        {
            return PathBuf::from(plain);
        }
    }
    resolved
}

/// A fixture project whose agent is the scripted one with `mock_args`, and
/// whose rules allow everything, so that a turn runs without anybody deciding.
pub fn fixture(tag: &str, mock_args: &[&str]) -> PathBuf {
    let root = fresh_root(tag);
    write_config(
        &root,
        &format!("[agent]\ncommand = [{}]\n", mock_command(mock_args)),
    );
    std::fs::write(
        root.join(".meltemi").join("permissions.toml"),
        "[[rule]]\neffect = \"allow\"\n",
    )
    .expect("the fixture's rules");
    root
}

/// A fixture whose fleet has one agent of its own, `scripted` — the scripted
/// agent with `mock_args` — and one launch profile over it, `work`, with an
/// environment of its own. The project's default agent is the scripted one
/// with no arguments.
pub fn fixture_with_profile(tag: &str, mock_args: &[&str], env: &[(&str, &str)]) -> PathBuf {
    let root = fixture(tag, &[]);
    write_profile(&root, mock_args, env);
    root
}

/// Writes the registry and the configuration of [`fixture_with_profile`].
pub fn write_profile(root: &Path, mock_args: &[&str], env: &[(&str, &str)]) {
    let mock = workspace_bin("mock-agent")
        .display()
        .to_string()
        .replace('\\', "/");
    let args: Vec<String> = mock_args
        .iter()
        .map(|arg| format!("'{}'", arg.replace('\\', "/")))
        .collect();
    let registry = root.join(".meltemi").join("registry.toml");
    std::fs::write(
        &registry,
        format!(
            "version = \"conv-e2e\"\n[[agents]]\nid = \"scripted\"\nname = \"Scripted\"\nlevel = 1\n\
             bin = \"mock-agent\"\nacp-args = [{}]\ncandidate-paths = ['{mock}']\n",
            args.join(", ")
        ),
    )
    .expect("the fixture's registry");
    let env: Vec<String> = env
        .iter()
        .map(|(name, value)| format!("{name} = \"{value}\""))
        .collect();
    write_config(
        root,
        &format!(
            "[agent]\ncommand = [{}]\n\n[fleet]\nregistry = '{}'\n\n\
             [[fleet.profile]]\nname = \"work\"\nagent = \"scripted\"\nenv = {{ {} }}\n",
            mock_command(&[]),
            registry.display().to_string().replace('\\', "/"),
            env.join(", ")
        ),
    );
}

/// Appends a section to the project's configuration.
pub fn configure(root: &Path, section: &str) {
    let config = root.join(".meltemi").join("config.toml");
    let existing = std::fs::read_to_string(&config).expect("the fixture's configuration");
    std::fs::write(&config, format!("{existing}\n{section}\n")).expect("configuration written");
}

/// Replaces the project's configuration.
pub fn write_config(root: &Path, config: &str) {
    std::fs::write(root.join(".meltemi").join("config.toml"), config)
        .expect("the fixture's configuration");
}

/// Runs `git <args>` in `cwd`.
pub fn git(cwd: &Path, args: &[&str]) -> String {
    let out = std::process::Command::new("git")
        .args(args)
        .current_dir(cwd)
        .output()
        .expect("git runs");
    assert!(
        out.status.success(),
        "git {args:?} failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

/// Turns a fixture into a repository with one commit.
pub fn with_history(root: &Path) {
    git(root, &["init"]);
    git(root, &["config", "user.email", "e2e@meltemi.test"]);
    git(root, &["config", "user.name", "Meltemi E2E"]);
    git(root, &["add", "-A"]);
    git(root, &["commit", "-m", "fixture"]);
}

/// A daemon serving inside this test process.
pub struct Daemon {
    pub endpoint: String,
    /// Its data directory, for the tests that read or damage what it keeps.
    pub data_dir: PathBuf,
    pub config_dir: PathBuf,
    handle: tokio::task::JoinHandle<()>,
}

impl Daemon {
    /// Starts a daemon whose state lives under `tag`. Two daemons of one test
    /// under the same tag share that state, which is how a restart is tested.
    pub async fn spawn(tag: &str) -> Self {
        Self::spawn_at(tag, tag).await
    }

    /// Starts a daemon at the endpoint of `endpoint_tag` over the state of
    /// `state_tag`.
    pub async fn spawn_at(endpoint_tag: &str, state_tag: &str) -> Self {
        let endpoint = endpoint(endpoint_tag);
        let listener = Listener::bind(&endpoint).await.expect("bind");
        let (shutdown_tx, shutdown_rx) = mpsc::channel(1);
        let base = meltemid::test_state::base(&format!("conv-{state_tag}"));
        let data_dir = base.join("data");
        let config_dir = base.join("config");
        let state = DaemonState::new(data_dir.clone(), config_dir.clone(), shutdown_tx);
        let handle = tokio::spawn(serve_until_shutdown(listener, state, shutdown_rx));
        Self {
            endpoint,
            data_dir,
            config_dir,
            handle,
        }
    }

    /// The person accepted on this machine the rules the fixture's project
    /// brings: until then a rule a repository brings grants nothing
    /// (reglas-de-un-repositorio-ajeno).
    pub fn accept_rules(&self, root: &Path) {
        meltemid::accepted_rules::accept_all_listed(&self.config_dir, root)
            .expect("the project's rules accepted");
    }

    /// Where a daemon spawned under `state_tag` will keep its data, for the
    /// tests that write what an earlier daemon left before starting one.
    pub fn data_dir_of(state_tag: &str) -> PathBuf {
        meltemid::test_state::base(&format!("conv-{state_tag}")).join("data")
    }

    /// Where the daemon keeps the logs and the index of a project.
    pub fn sessions_dir(&self, root: &Path) -> PathBuf {
        meltemid::session_index::sessions_dir(&self.data_dir, &meltemid::paths::project_key(root))
    }

    /// Rewrites every line of a project's index that is a record of
    /// `session`: what somebody with the file in their hands could write.
    pub fn rewrite_index(&self, root: &Path, session: &str, change: impl Fn(&mut Value)) {
        let index = self.sessions_dir(root).join("index.jsonl");
        let lines: Vec<String> = std::fs::read_to_string(&index)
            .expect("the index")
            .lines()
            .map(|line| {
                let mut record: Value = serde_json::from_str(line).expect("a line of JSON");
                if record["sessionId"] == session && record.get("agentCommand").is_some() {
                    change(&mut record);
                }
                record.to_string()
            })
            .collect();
        std::fs::write(&index, lines.join("\n") + "\n").expect("the index rewritten");
    }

    pub fn stop(&self) {
        self.handle.abort();
    }
}

impl Drop for Daemon {
    fn drop(&mut self) {
        self.handle.abort();
    }
}

/// A connected, initialized client that keeps every notification it gets.
#[derive(Clone)]
pub struct Client {
    pub peer: Peer,
    notified: Arc<Mutex<Vec<(String, Value)>>>,
    /// The permission requests the daemon pushed to this connection.
    asked: Arc<Mutex<Vec<Value>>>,
}

impl Client {
    /// Connects as `name` and initializes. Permission requests are answered
    /// with the first option that allows.
    pub async fn connect(endpoint: &str, name: &str) -> Self {
        Self::connect_as(endpoint, name, true).await
    }

    /// Connects as `name` and leaves every permission request unanswered: a
    /// person decides them with [`Self::decide`], as from a tray.
    pub async fn connect_undeciding(endpoint: &str, name: &str) -> Self {
        Self::connect_as(endpoint, name, false).await
    }

    async fn connect_as(endpoint: &str, name: &str, answers: bool) -> Self {
        let stream = connect(endpoint).await.expect("connect");
        let (peer, mut incoming) = Peer::start(stream);
        let notified = Arc::new(Mutex::new(Vec::new()));
        let asked = Arc::new(Mutex::new(Vec::new()));
        tokio::spawn({
            let peer = peer.clone();
            let notified = Arc::clone(&notified);
            let asked = Arc::clone(&asked);
            async move {
                while let Some(message) = incoming.recv().await {
                    match message {
                        Incoming::Notification { method, params } => {
                            notified.lock().expect("notified").push((method, params));
                        }
                        Incoming::Request { id, method, params } => {
                            if method == methods::PERMISSION_REQUEST {
                                asked.lock().expect("asked").push(params.clone());
                            }
                            if method == methods::PERMISSION_REQUEST && answers {
                                let allow = params["options"]
                                    .as_array()
                                    .and_then(|options| {
                                        options.iter().find(|option| {
                                            option["kind"]
                                                .as_str()
                                                .is_some_and(|kind| kind.starts_with("allow"))
                                        })
                                    })
                                    .map(|option| option["optionId"].clone());
                                let outcome = match allow {
                                    Some(id) => json!({ "outcome": "selected", "optionId": id }),
                                    None => json!({ "outcome": "cancelled" }),
                                };
                                peer.respond(id, Ok(json!({ "outcome": outcome })));
                            }
                        }
                    }
                }
            }
        });
        peer.request(
            methods::INITIALIZE,
            &InitializeParams {
                protocol_version: PROTOCOL_VERSION,
                client: PeerInfo {
                    name: name.into(),
                    version: "0.0.0".into(),
                },
            },
        )
        .await
        .expect("initialize");
        Self {
            peer,
            notified,
            asked,
        }
    }

    /// The permission requests the daemon pushed to this connection, in order:
    /// what a person was asked.
    pub fn asked(&self) -> Vec<Value> {
        self.asked.lock().expect("asked").clone()
    }

    /// Waits until exactly `count` requests wait for a person, and hands them
    /// over.
    pub async fn pending(&self, count: usize) -> Vec<Value> {
        let deadline = tokio::time::Instant::now() + STEP;
        loop {
            let queue = self.ok(methods::PERMISSION_PENDING, json!({})).await;
            let waiting = queue["pending"].as_array().expect("a queue").clone();
            if waiting.len() == count {
                return waiting;
            }
            assert!(
                tokio::time::Instant::now() < deadline,
                "{count} requests never waited at once: {waiting:#?}"
            );
            tokio::time::sleep(Duration::from_millis(25)).await;
        }
    }

    /// Allows a waiting request, making `rule` with the decision when given.
    pub async fn decide(&self, request: &Value, rule: Option<&Value>) -> Value {
        let mut params = json!({ "requestId": request["requestId"], "optionId": "allow" });
        if let Some(rule) = rule {
            params["persistRule"] = rule.clone();
        }
        self.ok(methods::PERMISSION_DECIDE, params).await
    }

    /// A request that must answer within [`STEP`].
    pub async fn call(&self, method: &str, params: Value) -> Result<Value, RpcError> {
        tokio::time::timeout(STEP, self.peer.request(method, &params))
            .await
            .unwrap_or_else(|_| panic!("`{method}` did not answer in {STEP:?}"))
    }

    /// A request that must succeed.
    pub async fn ok(&self, method: &str, params: Value) -> Value {
        self.call(method, params.clone())
            .await
            .unwrap_or_else(|error| panic!("`{method}` {params} failed: {error:?}"))
    }

    /// The events this connection was sent for a session, in order.
    pub fn events_of(&self, session_id: &str) -> Vec<Value> {
        self.notified
            .lock()
            .expect("notified")
            .iter()
            .filter(|(method, params)| {
                method == methods::SESSION_EVENT && params["sessionId"] == session_id
            })
            .map(|(_, params)| params["event"].clone())
            .collect()
    }

    /// Every `session/event` this connection was sent, with its session.
    pub fn events(&self) -> Vec<Value> {
        self.notified
            .lock()
            .expect("notified")
            .iter()
            .filter(|(method, _)| method == methods::SESSION_EVENT)
            .map(|(_, params)| params.clone())
            .collect()
    }

    /// The log of a session, decoded.
    pub async fn log(&self, root: &Path, session_id: &str) -> Vec<Value> {
        let log = self
            .ok(
                methods::SESSION_LOG,
                json!({ "projectRoot": root, "sessionId": session_id, "limit": 5000 }),
            )
            .await;
        log["lines"]
            .as_array()
            .expect("lines")
            .iter()
            .map(|line| serde_json::from_str(line.as_str().expect("a line")).expect("JSON"))
            .collect()
    }

    /// One entry of `session/list` for the project.
    pub async fn session(&self, root: &Path, session_id: &str) -> Value {
        let list = self
            .ok(methods::SESSION_LIST, json!({ "projectRoot": root }))
            .await;
        list["sessions"]
            .as_array()
            .expect("sessions")
            .iter()
            .find(|session| session["sessionId"] == session_id)
            .cloned()
            .unwrap_or_else(|| panic!("no session `{session_id}` in {list:#}"))
    }

    /// Every entry of `session/list` for the project, most recent first.
    pub async fn sessions(&self, root: &Path) -> Vec<Value> {
        self.ok(methods::SESSION_LIST, json!({ "projectRoot": root }))
            .await["sessions"]
            .as_array()
            .expect("sessions")
            .clone()
    }

    /// The entry of `conversation/list` for the conversation `id` names, by
    /// its own id or by the id of any of its stretches.
    pub async fn conversation(&self, root: &Path, id: &str) -> Value {
        let list = self
            .ok(methods::CONVERSATION_LIST, json!({ "projectRoot": root }))
            .await;
        let found = list["conversations"]
            .as_array()
            .expect("conversations")
            .iter()
            .find(|entry| entry["conversationId"] == id || entry["sessionId"] == id)
            .cloned();
        found.unwrap_or_else(|| panic!("no conversation `{id}` in {list:#}"))
    }

    /// Waits until the conversation is paused, and answers its entry.
    pub async fn until_paused(&self, root: &Path, id: &str) -> Value {
        let deadline = tokio::time::Instant::now() + STEP;
        loop {
            let entry = self.conversation(root, id).await;
            if entry["state"] == "paused" {
                return entry;
            }
            assert!(
                tokio::time::Instant::now() < deadline,
                "`{id}` never paused: {entry:#}"
            );
            tokio::time::sleep(Duration::from_millis(25)).await;
        }
    }

    /// Waits until the session's log holds an event `found` accepts, and
    /// answers the log as it then stands.
    pub async fn until_logged(
        &self,
        root: &Path,
        session_id: &str,
        what: &str,
        found: impl Fn(&Value) -> bool,
    ) -> Vec<Value> {
        let deadline = tokio::time::Instant::now() + STEP;
        loop {
            let events = self.log(root, session_id).await;
            if events.iter().any(&found) {
                return events;
            }
            assert!(
                tokio::time::Instant::now() < deadline,
                "`{session_id}` never logged {what}: {events:#?}"
            );
            tokio::time::sleep(Duration::from_millis(25)).await;
        }
    }

    /// Waits until `session/list` shows the session in `state`.
    pub async fn until_state(&self, root: &Path, session_id: &str, state: &str) -> Value {
        let deadline = tokio::time::Instant::now() + STEP;
        loop {
            let session = self.session(root, session_id).await;
            if session["state"] == state {
                return session;
            }
            assert!(
                tokio::time::Instant::now() < deadline,
                "`{session_id}` never reached `{state}`: {session:#}"
            );
            tokio::time::sleep(Duration::from_millis(25)).await;
        }
    }

    pub fn close(&self) {
        self.peer.close();
    }
}

/// A session's log as it stands on disk, decoded: for a daemon that is gone.
pub fn read_log(path: &Path) -> Vec<Value> {
    std::fs::read_to_string(path)
        .unwrap_or_else(|error| panic!("no log at {}: {error}", path.display()))
        .lines()
        .map(|line| serde_json::from_str(line).expect("JSON"))
        .collect()
}

/// The events of a type, in order.
pub fn of_type<'a>(events: &'a [Value], kind: &str) -> Vec<&'a Value> {
    events
        .iter()
        .filter(|event| event["type"] == kind)
        .collect()
}

/// The position of the first event `found` accepts.
pub fn position(events: &[Value], found: impl Fn(&Value) -> bool) -> Option<usize> {
    events.iter().position(found)
}

/// Everything the agent said in a log, joined.
pub fn said(events: &[Value]) -> String {
    events
        .iter()
        .filter(|event| event["type"] == "agent_update")
        .map(|event| &event["payload"]["update"])
        .filter(|update| update["sessionUpdate"] == "agent_message_chunk")
        .filter_map(|update| update["content"]["text"].as_str())
        .collect::<Vec<_>>()
        .join("\n")
}

/// The real daemon, as a process of its own: the one way to end a daemon
/// without giving it the chance to close anything.
pub struct DaemonProcess {
    pub endpoint: String,
    pub data_dir: PathBuf,
    child: std::process::Child,
}

impl DaemonProcess {
    /// Starts `meltemid` at an endpoint and over folders of this test alone,
    /// and waits until it answers. `bin` is `env!("CARGO_BIN_EXE_meltemid")`.
    pub async fn spawn(bin: &str, endpoint_tag: &str, state_tag: &str) -> Self {
        let endpoint = endpoint(endpoint_tag);
        let base = meltemid::test_state::base(&format!("conv-{state_tag}"));
        let data_dir = base.join("data");
        let child = std::process::Command::new(bin)
            .env(meltemid::paths::ENV_ENDPOINT, &endpoint)
            .env(meltemid::paths::ENV_DATA_DIR, &data_dir)
            .env(meltemid::paths::ENV_CONFIG_DIR, base.join("config"))
            .env_remove("MELTEMI_AGENT_COMMAND")
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn()
            .expect("meltemid starts");
        let deadline = tokio::time::Instant::now() + STEP;
        while connect(&endpoint).await.is_err() {
            assert!(
                tokio::time::Instant::now() < deadline,
                "the daemon never listened at {endpoint}"
            );
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        Self {
            endpoint,
            data_dir,
            child,
        }
    }

    /// Ends the process at once: nothing it had open is closed by it.
    pub fn kill(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

impl Drop for DaemonProcess {
    fn drop(&mut self) {
        self.kill();
    }
}
