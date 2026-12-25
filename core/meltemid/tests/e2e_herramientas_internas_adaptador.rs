// SPDX-License-Identifier: Apache-2.0

//! End to end, on the one path where the mark of an internal tool is taken
//! (herramientas-internas-del-agente 5.2): the adapter Meltemi ships, run from
//! the folder of the daemon that pilots it.
//!
//! ```text
//! test client ─JSON-RPC→ meltemid ─ACP→ meltemi-claude-acp ─events→ mock-claude-wire
//!              (the binary)        (the binary beside it)        (the scripted provider)
//! ```
//!
//! The daemon is the real binary, started at an endpoint, a data folder and a
//! configuration folder of this test's own, because "beside the daemon" is a
//! fact about the running process and not something a test can hand it. The
//! project says only which agent: `agent.id = "claude-code"`. Nothing pins a
//! command and no file names a registry.
//!
//! The scripted provider asks, in one turn, for five tools: the two of the
//! adapter's list in the shape they were measured with, one nobody knows, the
//! search tool with a query out of shape, and a server's tool that is named
//! like the search. What is checked:
//!
//! - with no mode, the two listed tools reach nobody and the log says each
//!   passed for being internal; the other three reach a person, unmarked;
//! - in manual all five reach a person, and the entries of the two say that
//!   they are internal tools;
//! - where the project asks for the question back, the same.

use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde_json::{Value, json};

use meltemi_client::paths::{ENV_CONFIG_DIR, ENV_DATA_DIR, ENV_ENDPOINT};
use meltemi_client::rpc::{Incoming, Peer};
use meltemi_client::transport;
use meltemi_proto::{InitializeParams, PROTOCOL_VERSION, PeerInfo, methods};

/// One turn of the scripted provider. The session is announced after the
/// first input, where the real CLI announces it.
const FIVE_TOOLS: &str = r#"
{"mock":"await-input"}
{"mock":"once"}
{"type":"system","subtype":"init","cwd":"/mock/project","session_id":"mock-claude-session","tools":["Read","Write","Bash"],"mcp_servers":[],"model":"mock-sonnet","permissionMode":"default","slash_commands":[],"apiKeySource":"none","claude_code_version":"2.0.0-mock"}
{"mock":"ask-hook","tool":"ToolSearch","toolUseId":"toolu_listed","input":{"query":"select:Read,Edit","max_results":5}}
{"mock":"ask-hook","tool":"TodoWrite","toolUseId":"toolu_unknown","input":{"todos":"two"}}
{"mock":"ask-hook","tool":"EnterPlanMode","toolUseId":"toolu_plan","input":{}}
{"mock":"ask-hook","tool":"ToolSearch","toolUseId":"toolu_shape","input":{"query":"shell:startup"}}
{"mock":"ask-hook","tool":"mcp__probe__ToolSearch","toolUseId":"toolu_mcp","input":{"query":"select:Read"}}
{"type":"result","subtype":"success","is_error":false,"num_turns":1,"session_id":"mock-claude-session","result":"Done.","usage":{"input_tokens":12,"output_tokens":3}}
"#;

/// The calls of the turn, in order, and whether the adapter marks each.
const CALLS: [(&str, &str, bool); 5] = [
    ("toolu_listed", "ToolSearch", true),
    ("toolu_unknown", "TodoWrite", false),
    ("toolu_plan", "EnterPlanMode", true),
    ("toolu_shape", "ToolSearch", false),
    ("toolu_mcp", "mcp__probe__ToolSearch", false),
];

/// A program built with this workspace, beside the daemon's own.
fn beside_the_daemon(name: &str) -> PathBuf {
    let daemon = Path::new(env!("CARGO_BIN_EXE_meltemid"));
    let path = daemon
        .parent()
        .expect("the daemon's folder")
        .join(format!("{name}{}", std::env::consts::EXE_SUFFIX));
    assert!(
        path.exists(),
        "{name} was not built at {}; run `cargo build --workspace` first",
        path.display()
    );
    path
}

/// The daemon as it ships: its own binary, with the adapter in its folder.
struct Daemon {
    child: Child,
    peer: Peer,
    dir: PathBuf,
    /// Where it listens: a pipe's name, or the path of a socket.
    endpoint: String,
    /// The calls the daemon pushed to this client for a person to decide, and
    /// every waiting entry it announced: what a surface, a phone included,
    /// would have shown.
    shown: Arc<Mutex<Shown>>,
}

#[derive(Default)]
struct Shown {
    /// The id of the call of each request pushed.
    pushed: Vec<String>,
    /// Each entry of each queue announced.
    announced: Vec<Value>,
}

impl Daemon {
    async fn start(tag: &str) -> Self {
        beside_the_daemon("meltemi-claude-acp");
        let provider = beside_the_daemon("mock-claude-wire");
        let dir =
            std::env::temp_dir().join(format!("meltemi-e2e-own-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("config")).expect("its configuration");
        std::fs::create_dir_all(dir.join("data")).expect("its data");
        let script = dir.join("five-tools.ndjson");
        std::fs::write(&script, FIVE_TOOLS.trim_start()).expect("the provider's script");
        #[cfg(windows)]
        let endpoint = format!(r"\\.\pipe\meltemid-e2e-own-{}-{tag}", std::process::id());
        // Short, and outside the folder: a socket's path has a small limit.
        #[cfg(unix)]
        let endpoint = std::env::temp_dir()
            .join(format!("meltemid-own-{tag}-{}.sock", std::process::id()))
            .display()
            .to_string();

        // What the user installed outranks what Meltemi shipped, so a program
        // of the adapter's name on this machine's PATH would be the one that
        // runs — and nobody's own. The daemon is given a PATH without one.
        let holds_one = |dir: &PathBuf| {
            ["", ".exe", ".cmd", ".bat"]
                .iter()
                .any(|extension| dir.join(format!("meltemi-claude-acp{extension}")).exists())
        };
        // Nor is any folder left that holds the provider's own CLI: this test
        // runs the scripted one, and must not be able to run another.
        let holds_the_cli = |dir: &PathBuf| {
            ["", ".exe", ".cmd", ".bat", ".ps1"]
                .iter()
                .any(|extension| dir.join(format!("claude{extension}")).exists())
        };
        let path = std::env::join_paths(
            std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default()).filter(|dir| {
                !dir.as_os_str().is_empty() && !holds_one(dir) && !holds_the_cli(dir)
            }),
        )
        .expect("a PATH");

        let child = Command::new(env!("CARGO_BIN_EXE_meltemid"))
            .env(ENV_ENDPOINT, &endpoint)
            .env(ENV_DATA_DIR, dir.join("data"))
            .env(ENV_CONFIG_DIR, dir.join("config"))
            .env("MELTEMI_CLAUDE_BIN", &provider)
            .env("MELTEMI_MOCK_CLAUDE_SCRIPT", &script)
            .env("PATH", path)
            .env_remove("MELTEMI_AGENT_COMMAND")
            .env_remove("MELTEMI_FLEET_REGISTRY")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .expect("the daemon starts");

        let mut stream = None;
        for _ in 0..200 {
            if let Ok(connected) = transport::connect(&endpoint).await {
                stream = Some(connected);
                break;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        let (peer, mut incoming) = Peer::start(stream.expect("the daemon listens"));
        let shown = Arc::new(Mutex::new(Shown::default()));
        tokio::spawn({
            let shown = shown.clone();
            async move {
                while let Some(message) = incoming.recv().await {
                    let (method, params) = match message {
                        Incoming::Request { method, params, .. }
                        | Incoming::Notification { method, params } => (method, params),
                    };
                    let mut shown = shown.lock().expect("shown");
                    if method == methods::PERMISSION_REQUEST {
                        let call = params["toolCall"]["toolCallId"].as_str().unwrap_or("?");
                        shown.pushed.push(call.to_string());
                    } else if method == methods::PERMISSION_CHANGED {
                        let queue = params["pending"].as_array().cloned().unwrap_or_default();
                        shown.announced.extend(queue);
                    }
                }
            }
        });
        let daemon = Self {
            child,
            peer,
            dir,
            endpoint,
            shown,
        };
        daemon
            .ask(
                methods::INITIALIZE,
                serde_json::to_value(InitializeParams {
                    protocol_version: PROTOCOL_VERSION,
                    client: PeerInfo {
                        name: "e2e-own-adapter".into(),
                        version: "0".into(),
                    },
                })
                .expect("serialise"),
            )
            .await;
        daemon
    }

    /// A project that says which agent and nothing else of it. `extra` is the
    /// rest of its configuration.
    fn project(&self, name: &str, extra: &str) -> PathBuf {
        let root = self.dir.join(name);
        std::fs::create_dir_all(root.join(".meltemi")).expect("a project");
        std::fs::write(
            root.join(".meltemi/config.toml"),
            format!("[agent]\nid = \"claude-code\"\n\n{extra}"),
        )
        .expect("its configuration");
        root
    }

    async fn ask(&self, method: &str, params: Value) -> Value {
        tokio::time::timeout(Duration::from_secs(60), self.peer.request(method, &params))
            .await
            .unwrap_or_else(|_| panic!("{method} never answered"))
            .unwrap_or_else(|error| panic!("{method} {params}: {error:?}"))
    }

    async fn start_session(&self, root: &Path, mode: Option<&str>) -> String {
        let mut params = json!({ "projectRoot": root, "instruction": "go", "detach": true });
        if let Some(mode) = mode {
            params["mode"] = json!(mode);
        }
        let started = self.ask(methods::SESSION_START, params).await;
        started["sessionId"].as_str().expect("an id").to_string()
    }

    async fn events(&self, root: &Path, session: &str, kind: &str) -> Vec<Value> {
        let log = self
            .ask(
                methods::SESSION_LOG,
                json!({ "projectRoot": root, "sessionId": session, "limit": 1000 }),
            )
            .await;
        log["lines"]
            .as_array()
            .expect("lines")
            .iter()
            .filter_map(|line| serde_json::from_str::<Value>(line.as_str()?).ok())
            .filter(|event| event["type"] == kind)
            .map(|event| event["payload"].clone())
            .collect()
    }

    /// Plays the person until the turn's five calls are decided: allows once
    /// whatever waits, and hands over each entry as it was seen, with what the
    /// session said of itself at that moment.
    async fn decide_the_turn(&self, root: &Path, session: &str) -> Vec<(Value, Value)> {
        let mut seen: Vec<(Value, Value)> = Vec::new();
        for _ in 0..1200 {
            let queue = self.ask(methods::PERMISSION_PENDING, json!({})).await;
            let waiting = queue["pending"].as_array().and_then(|queue| queue.first());
            if let Some(entry) = waiting.filter(|entry| {
                seen.iter()
                    .all(|(known, _)| known["requestId"] != entry["requestId"])
            }) {
                let says = self
                    .ask(methods::PERMISSION_RULES, json!({ "sessionId": session }))
                    .await["internalTools"]
                    .clone();
                seen.push((entry.clone(), says));
                self.ask(
                    methods::PERMISSION_DECIDE,
                    json!({ "requestId": entry["requestId"], "optionId": "allow-once" }),
                )
                .await;
            }
            if self.events(root, session, "permission_decided").await.len() == CALLS.len() {
                return seen;
            }
            tokio::time::sleep(Duration::from_millis(25)).await;
        }
        panic!(
            "the turn never decided its five calls: {:#?}",
            self.events(root, session, "permission_decided").await
        )
    }
}

impl Daemon {
    /// Ends a session and waits for its log to say so.
    async fn end_session(&self, root: &Path, session: &str) {
        self.peer
            .notify(methods::SESSION_CANCEL, &json!({ "sessionId": session }));
        for _ in 0..600 {
            if !self.events(root, session, "session_ended").await.is_empty() {
                return;
            }
            tokio::time::sleep(Duration::from_millis(25)).await;
        }
        panic!("the session never ended")
    }

    /// Stops the daemon the way a client asks it to, so that the adapter and
    /// the provider it started end with it.
    async fn stop(mut self) {
        let _ = tokio::time::timeout(
            Duration::from_secs(10),
            self.peer.request(methods::SHUTDOWN, &json!({})),
        )
        .await;
        for _ in 0..100 {
            if matches!(self.child.try_wait(), Ok(Some(_))) {
                break;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
    }
}

impl Drop for Daemon {
    fn drop(&mut self) {
        // Whatever happened above, no daemon of a test is left running.
        self.peer.close();
        let _ = self.child.kill();
        let _ = self.child.wait();
        let _ = std::fs::remove_dir_all(&self.dir);
        // A socket is a file, and it is this test's to take away.
        if cfg!(unix) {
            let _ = std::fs::remove_file(&self.endpoint);
        }
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_shipped_adapters_internal_tools_pass_and_everything_else_asks() {
    // Scenario: Una herramienta interna pasa sin preguntar y deja rastro
    // Scenario: Una interna concedida no llega al teléfono
    // Scenario: Una herramienta de la lista viaja declarada
    // Scenario: Una herramienta que el adaptador no conoce no se declara
    // Scenario: Un nombre parecido no basta
    // Scenario: Una herramienta de la lista con otros argumentos no se declara
    // Scenario: El adaptador no contesta por el proxy
    // Scenario: Una herramienta desconocida pregunta también en autónomo
    let daemon = Daemon::start("pass").await;
    let root = daemon.project("project", "");

    for mode in [None, Some("semi"), Some("autonomous")] {
        *daemon.shown.lock().expect("shown") = Shown::default();
        let session = daemon.start_session(&root, mode).await;
        let seen = daemon.decide_the_turn(&root, &session).await;

        // Three requests reached a person, and none of them was one of the
        // two the adapter marked: zero for the listed tool, one for the tool
        // nobody knows, and one each for the query out of shape and for the
        // server's tool of the same name.
        let asked: Vec<&str> = seen
            .iter()
            .map(|(entry, _)| entry["summary"].as_str().unwrap_or("?"))
            .collect();
        assert_eq!(
            asked,
            ["TodoWrite", "ToolSearch", "mcp__probe__ToolSearch"],
            "{mode:?}: {seen:#?}"
        );
        for (entry, says) in &seen {
            assert_eq!(entry["tool"], "other", "{mode:?}: {entry:#}");
            assert!(entry.get("internal").is_none(), "{mode:?}: {entry:#}");
            assert_eq!(says, "pass", "{mode:?}: the session says they pass");
        }
        {
            // Nothing was pushed to a surface for a tool that passed, and no
            // queue that was announced held it: a phone beside this client
            // heard of three requests and of no other.
            let shown = daemon.shown.lock().expect("shown");
            assert_eq!(
                shown.pushed,
                ["toolu_unknown", "toolu_shape", "toolu_mcp"],
                "{mode:?}"
            );
            let mut announced: Vec<&str> = shown
                .announced
                .iter()
                .map(|entry| {
                    assert!(entry.get("internal").is_none(), "{mode:?}: {entry:#}");
                    assert_ne!(entry["summary"], "EnterPlanMode", "{mode:?}: {entry:#}");
                    entry["requestId"].as_str().unwrap_or("?")
                })
                .collect();
            announced.sort_unstable();
            announced.dedup();
            let mut decided: Vec<&str> = seen
                .iter()
                .map(|(entry, _)| entry["requestId"].as_str().unwrap_or("?"))
                .collect();
            decided.sort_unstable();
            assert_eq!(announced, decided, "{mode:?}: {:#?}", shown.announced);
        }

        // Every call was relayed to the proxy, the listed ones included: the
        // adapter answered none of them. And the log's pair says, of each,
        // which call it was and who decided.
        let requested = daemon.events(&root, &session, "permission_requested").await;
        let decided = daemon.events(&root, &session, "permission_decided").await;
        assert_eq!(requested.len(), CALLS.len(), "{mode:?}: {requested:#?}");
        for (((id, title, marked), request), decision) in CALLS.iter().zip(&requested).zip(&decided)
        {
            let call = &request["request"]["toolCall"];
            assert_eq!(call["toolCallId"], *id, "{mode:?}");
            assert_eq!(call["title"], *title, "{mode:?} {id}");
            // The kind does not change for the mark.
            assert_eq!(call["kind"], "other", "{mode:?} {id}");
            assert_eq!(
                call.pointer("/_meta/meltemi/internal") == Some(&json!(true)),
                *marked,
                "{mode:?} {id}: {call:#}"
            );
            if *marked {
                assert!(
                    call.get("content").is_none() && call.get("locations").is_none(),
                    "{mode:?} {id}: {call:#}"
                );
                assert_eq!(decision["decidedBy"], "rule", "{mode:?} {id}: {decision:#}");
                assert_eq!(decision["rule"]["tool"], "internal", "{mode:?} {id}");
                assert_eq!(decision["denied"], false, "{mode:?} {id}");
            } else {
                assert!(call.get("_meta").is_none(), "{mode:?} {id}: {call:#}");
                assert_eq!(
                    decision["decidedBy"], "client",
                    "{mode:?} {id}: {decision:#}"
                );
                assert!(decision["rule"].is_null(), "{mode:?} {id}");
            }
        }
        daemon
            .peer
            .notify(methods::SESSION_CANCEL, &json!({ "sessionId": session }));
    }
    daemon.stop().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn manual_and_the_switch_ask_about_them_and_say_what_they_are() {
    // Scenario: Manual pregunta también por una herramienta interna
    // Scenario: Pedir que las internas pregunten devuelve la pregunta
    let daemon = Daemon::start("ask").await;
    let plain = daemon.project("plain", "");
    let asking = daemon.project("asking", "[permissions]\ninternal-tools = \"ask\"\n");

    for (root, mode, says) in [
        (&plain, Some("manual"), "ask_manual"),
        (&asking, None, "ask_config"),
        (&asking, Some("autonomous"), "ask_config"),
        (&asking, Some("manual"), "ask_config"),
    ] {
        let session = daemon.start_session(root, mode).await;
        let seen = daemon.decide_the_turn(root, &session).await;
        // All five reach a person, in the order the agent asked.
        assert_eq!(seen.len(), CALLS.len(), "{mode:?} {says}: {seen:#?}");
        for ((id, title, marked), (entry, said)) in CALLS.iter().zip(&seen) {
            assert_eq!(entry["summary"], *title, "{mode:?} {id}");
            assert_eq!(said, says, "{mode:?} {id}");
            // The entry of a listed tool says what it is; no other does.
            assert_eq!(
                entry.get("internal") == Some(&json!(true)),
                *marked,
                "{mode:?} {says} {id}: {entry:#}"
            );
            assert!(entry.get("offers").is_none(), "{mode:?} {id}: {entry:#}");
        }
        let decided = daemon.events(root, &session, "permission_decided").await;
        assert!(
            decided
                .iter()
                .all(|decision| decision["decidedBy"] == "client"),
            "{mode:?} {says}: {decided:#?}"
        );
        daemon
            .peer
            .notify(methods::SESSION_CANCEL, &json!({ "sessionId": session }));
    }
    daemon.stop().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_conversation_that_is_continued_is_still_piloted_by_the_shipped_adapter() {
    // Scenario: Una herramienta interna pasa sin preguntar y deja rastro
    //
    // Who pilots a conversation is found out again when it is continued, for
    // the command that is about to run: the same adapter, from the same
    // folder, and its mark is taken as it was before.
    let daemon = Daemon::start("resume").await;
    let root = daemon.project("project", "");
    let session = daemon.start_session(&root, None).await;
    daemon.decide_the_turn(&root, &session).await;
    daemon.end_session(&root, &session).await;

    // Continuing answers when the turn it started is over, and this turn
    // waits for a person three times: it is asked from the side.
    let continuing = {
        let peer = daemon.peer.clone();
        let params = json!({ "projectRoot": root, "sessionId": session, "instruction": "again" });
        tokio::spawn(async move { peer.request(methods::SESSION_DIRECT, &params).await })
    };
    // The first request that waits says which session the conversation is now.
    let mut resumed = None;
    for _ in 0..1200 {
        let queue = daemon.ask(methods::PERMISSION_PENDING, json!({})).await;
        if let Some(entry) = queue["pending"].as_array().and_then(|queue| queue.first()) {
            resumed = entry["sessionId"].as_str().map(str::to_string);
            break;
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    let resumed = &resumed.expect("the continued turn asked about something");
    assert_ne!(resumed, &session);
    let seen = daemon.decide_the_turn(&root, resumed).await;
    let asked: Vec<&str> = seen
        .iter()
        .map(|(entry, _)| entry["summary"].as_str().unwrap_or("?"))
        .collect();
    assert_eq!(
        asked,
        ["TodoWrite", "ToolSearch", "mcp__probe__ToolSearch"],
        "{seen:#?}"
    );
    let decided = daemon.events(&root, resumed, "permission_decided").await;
    for ((id, _, marked), decision) in CALLS.iter().zip(&decided) {
        assert_eq!(
            decision["rule"]["tool"] == "internal",
            *marked,
            "{id}: {decision:#}"
        );
    }
    let continued = tokio::time::timeout(Duration::from_secs(60), continuing)
        .await
        .expect("the call returns when its turn is over")
        .expect("the call returns")
        .expect("and it was not refused");
    assert_eq!(continued["disposition"], "resumed", "{continued:#}");
    assert_eq!(continued["sessionId"], resumed.as_str());
    daemon.stop().await;
}
