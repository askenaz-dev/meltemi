// SPDX-License-Identifier: Apache-2.0

//! End-to-end tests of the agent's internal tools
//! (herramientas-internas-del-agente), over the real transport and the
//! scripted agent, which marks its own requests as internal:
//!
//! - launched as a command somebody pinned, its word is not taken: the marked
//!   request reaches a person in every mode, also with a catalog id configured
//!   beside the command;
//! - launched as the pilot layer of a catalog entry that declares it bundled,
//!   the same request passes without reaching anybody, and the log says that it
//!   passed for being internal;
//! - in manual it reaches a person all the same, and so it does where the
//!   user's configuration or the project's asks for the question back;
//! - a marked request that names a path is decided as that path, and a marked
//!   question is answered by a person, whoever pilots the session.

use std::path::PathBuf;
use std::time::Duration;

use serde_json::{Value, json};
use tokio::sync::mpsc;

use meltemi_proto::{InitializeParams, PROTOCOL_VERSION, PeerInfo, methods};
use meltemid::rpc::{Incoming, Peer};
use meltemid::server::{DaemonState, serve_until_shutdown};
use meltemid::transport::{Listener, connect};

/// How the scripted agent comes to pilot the session.
#[derive(Clone, Copy)]
enum Pilot {
    /// A command the project pins: an agent that speaks the protocol on its own.
    Pinned,
    /// The pilot layer of a catalog entry that declares it bundled.
    Bundled,
    /// The same command pinned, with the bundled entry's id configured beside
    /// it. The command wins the launch.
    PinnedBesideTheId,
}

/// A project, a daemon and one client that answers no push.
struct Bench {
    root: PathBuf,
    peer: Peer,
    /// Every request the daemon pushed to this client and every queue it was
    /// told holds something: what a surface would have shown a person.
    shown: std::sync::Arc<std::sync::Mutex<Vec<Value>>>,
    daemon: tokio::task::JoinHandle<()>,
}

/// The switch that gives the question back, as either file writes it.
const ASK: &str = "[permissions]\ninternal-tools = \"ask\"\n";

impl Bench {
    async fn new(tag: &str, pilot: Pilot) -> Self {
        Self::configured(tag, pilot, "", "").await
    }

    /// The same, with what the user's configuration and the project's say
    /// besides which agent runs.
    async fn configured(tag: &str, pilot: Pilot, user: &str, project: &str) -> Self {
        // SAFETY: every test of this binary removes it and none sets it.
        unsafe {
            std::env::remove_var("MELTEMI_AGENT_COMMAND");
            std::env::remove_var("MELTEMI_FLEET_REGISTRY");
        }
        let mut bin = std::env::current_exe().expect("current exe");
        bin.pop();
        if bin.ends_with("deps") {
            bin.pop();
        }
        let bin = bin.join(format!("mock-agent{}", std::env::consts::EXE_SUFFIX));
        assert!(bin.exists(), "run `cargo test` at the workspace root");
        // The command as the catalog spells the launch of its own entry, so
        // that pinning it is pinning the very same words.
        let native = std::path::absolute(&bin)
            .expect("an absolute path")
            .display()
            .to_string();
        let bin = bin.display().to_string().replace('\\', "/");
        let root =
            std::env::temp_dir().join(format!("meltemi-e2e-internal-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join(".meltemi")).expect("a project");
        std::fs::create_dir_all(root.join("src")).expect("a folder");
        std::fs::write(root.join("src/main.rs"), "fn main() {}\n").expect("a file");

        // A catalog of this test's own, in which the scripted agent is an entry
        // whose pilot layer travels with Meltemi.
        let registry = root.join(".meltemi/registry.toml");
        std::fs::write(
            &registry,
            format!(
                "version = \"e2e\"\n\n[[agents]]\nid = \"own-agent\"\nname = \"Own agent\"\n\
                 level = 1\nbin = '{bin}'\nacp-args = ['--load-session']\nbundled = true\n"
            ),
        )
        .expect("its catalog");
        let registry = registry.display().to_string().replace('\\', "/");
        let pinned = format!("command = ['{native}', '--load-session']\n");
        let agent = match pilot {
            Pilot::Pinned => pinned,
            Pilot::Bundled => "id = \"own-agent\"\n".to_string(),
            Pilot::PinnedBesideTheId => format!("id = \"own-agent\"\n{pinned}"),
        };
        std::fs::write(
            root.join(".meltemi/config.toml"),
            format!("[agent]\n{agent}\n[fleet]\nregistry = '{registry}'\n\n{project}"),
        )
        .expect("its configuration");
        // The user's own file, where the daemon of this test will look for it.
        let home = meltemid::test_state::base(&format!("internal-{tag}")).join("config");
        std::fs::create_dir_all(&home).expect("the user's configuration folder");
        std::fs::write(home.join("config.toml"), user).expect("the user's configuration");

        #[cfg(windows)]
        let endpoint = format!(
            r"\\.\pipe\meltemid-e2e-internal-{}-{tag}",
            std::process::id()
        );
        #[cfg(unix)]
        let endpoint = std::env::temp_dir()
            .join(format!(
                "meltemid-e2e-internal-{}-{tag}.sock",
                std::process::id()
            ))
            .display()
            .to_string();
        let listener = Listener::bind(&endpoint).await.expect("bind");
        let (shutdown_tx, shutdown_rx) = mpsc::channel(1);
        let state = DaemonState::for_test(&format!("internal-{tag}"), shutdown_tx);
        let daemon = tokio::spawn(serve_until_shutdown(listener, state, shutdown_rx));

        let (peer, mut incoming) = Peer::start(connect(&endpoint).await.expect("connect"));
        let shown = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
        tokio::spawn({
            let shown = shown.clone();
            async move {
                while let Some(message) = incoming.recv().await {
                    let (method, params) = match message {
                        Incoming::Request { method, params, .. }
                        | Incoming::Notification { method, params } => (method, params),
                    };
                    let asks = method == methods::PERMISSION_REQUEST
                        || (method == methods::PERMISSION_CHANGED
                            && params["pending"].as_array().is_some_and(|q| !q.is_empty()));
                    if asks {
                        shown.lock().expect("shown").push(params);
                    }
                }
            }
        });
        let bench = Self {
            root,
            peer,
            shown,
            daemon,
        };
        bench
            .ask(
                methods::INITIALIZE,
                serde_json::to_value(InitializeParams {
                    protocol_version: PROTOCOL_VERSION,
                    client: PeerInfo {
                        name: "e2e-internal".into(),
                        version: "0".into(),
                    },
                })
                .expect("serialise"),
            )
            .await;
        bench
    }

    async fn ask(&self, method: &str, params: Value) -> Value {
        self.peer
            .request(method, &params)
            .await
            .unwrap_or_else(|error| panic!("{method} {params}: {error:?}"))
    }

    /// Starts a session that stays, in a mode or in none.
    async fn start(&self, instruction: &str, mode: Option<&str>) -> String {
        let mut params = json!({
            "projectRoot": self.root,
            "instruction": instruction,
            "detach": true
        });
        if let Some(mode) = mode {
            params["mode"] = json!(mode);
        }
        let started = self.ask(methods::SESSION_START, params).await;
        started["sessionId"].as_str().expect("an id").to_string()
    }

    async fn direct(&self, session: &str, instruction: &str) {
        self.ask(
            methods::SESSION_DIRECT,
            json!({
                "projectRoot": self.root,
                "sessionId": session,
                "instruction": instruction,
                "detach": true
            }),
        )
        .await;
    }

    /// Puts a mode in force, or none.
    async fn set(&self, session: &str, mode: Option<&str>) {
        let mut params = json!({ "sessionId": session });
        if let Some(mode) = mode {
            params["mode"] = json!(mode);
        }
        self.ask(methods::SESSION_SET_AUTONOMY, params).await;
    }

    /// What the session does with the agent's internal tools, as it says it.
    async fn internal_tools(&self, session: &str) -> Value {
        self.ask(methods::PERMISSION_RULES, json!({ "sessionId": session }))
            .await["internalTools"]
            .clone()
    }

    async fn queue(&self) -> Vec<Value> {
        let queue = self.ask(methods::PERMISSION_PENDING, json!({})).await;
        queue["pending"].as_array().expect("a queue").clone()
    }

    /// Waits until one request is waiting, and hands it over.
    async fn waiting(&self) -> Value {
        for _ in 0..400 {
            let mut waiting = self.queue().await;
            if waiting.len() == 1 {
                return waiting.remove(0);
            }
            tokio::time::sleep(Duration::from_millis(25)).await;
        }
        panic!("no request ever waited")
    }

    async fn answer(&self, request: &Value, option: &str) {
        self.ask(
            methods::PERMISSION_DECIDE,
            json!({ "requestId": request["requestId"], "optionId": option }),
        )
        .await;
    }

    async fn events(&self, session: &str) -> Vec<Value> {
        let log = self
            .ask(
                methods::SESSION_LOG,
                json!({ "projectRoot": self.root, "sessionId": session, "limit": 1000 }),
            )
            .await;
        log["lines"]
            .as_array()
            .expect("lines")
            .iter()
            .filter_map(|line| serde_json::from_str(line.as_str()?).ok())
            .collect()
    }

    /// Waits until the session's log holds `count` decisions, and hands over
    /// the last.
    async fn decided(&self, session: &str, count: usize) -> Value {
        for _ in 0..400 {
            let mut decisions: Vec<Value> = self
                .events(session)
                .await
                .into_iter()
                .filter(|event| event["type"] == "permission_decided")
                .map(|event| event["payload"].clone())
                .collect();
            if decisions.len() >= count {
                assert_eq!(decisions.len(), count, "{decisions:#?}");
                return decisions.pop().expect("one");
            }
            tokio::time::sleep(Duration::from_millis(25)).await;
        }
        panic!(
            "{count} decisions were never recorded: {:#?}",
            self.events(session).await
        )
    }

    /// Waits until the session has ended its turn and waits to be told more.
    async fn parked(&self, session: &str) {
        for _ in 0..400 {
            let list = self
                .ask(methods::SESSION_LIST, json!({ "projectRoot": self.root }))
                .await;
            let state = list["sessions"]
                .as_array()
                .expect("sessions")
                .iter()
                .find(|one| one["sessionId"] == session)
                .map(|one| one["state"].clone());
            if state == Some(json!("waiting_instruction")) {
                return;
            }
            tokio::time::sleep(Duration::from_millis(25)).await;
        }
        panic!(
            "the session never parked: {:#?}",
            self.events(session).await
        )
    }

    /// Whether the transcript holds a line the scripted agent said.
    async fn said(&self, session: &str, line: &str) -> bool {
        self.events(session)
            .await
            .iter()
            .any(|event| event.to_string().contains(line))
    }

    /// Ends the session and waits for its log to say so.
    async fn ended(&self, session: &str) {
        self.peer
            .notify(methods::SESSION_CANCEL, &json!({ "sessionId": session }));
        for _ in 0..400 {
            let events = self.events(session).await;
            if events.iter().any(|event| event["type"] == "session_ended") {
                return;
            }
            tokio::time::sleep(Duration::from_millis(25)).await;
        }
        panic!("the session never ended")
    }

    fn end(self) {
        self.peer.close();
        self.daemon.abort();
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

const INTERNAL: &str = "look it up\nINTERNAL: select:Read,Edit";

#[tokio::test]
async fn an_agent_that_marks_itself_is_asked_in_every_mode() {
    // Scenario: Un agente no se declara interno a sí mismo
    for (tag, pilot) in [
        ("pinned", Pilot::Pinned),
        ("beside", Pilot::PinnedBesideTheId),
    ] {
        let bench = Bench::new(tag, pilot).await;
        let session = bench.start(INTERNAL, None).await;
        for (turn, mode) in [None, Some("manual"), Some("semi"), Some("autonomous")]
            .into_iter()
            .enumerate()
        {
            if turn > 0 {
                bench.set(&session, mode).await;
                bench.direct(&session, INTERNAL).await;
            }
            let request = bench.waiting().await;
            assert_eq!(request["tool"], "other", "{mode:?}: {request:#}");
            assert_eq!(request["summary"], "FindTools");
            // The mark it wrote on itself is not repeated to anybody.
            assert!(request.get("internal").is_none(), "{mode:?}: {request:#}");
            assert_eq!(
                bench.internal_tools(&session).await,
                "ask_agent",
                "{mode:?}"
            );
            bench.answer(&request, "allow").await;
            let decision = bench.decided(&session, turn + 1).await;
            assert_eq!(decision["decidedBy"], "client", "{mode:?}: {decision:#}");
            assert!(decision["rule"].is_null(), "{mode:?}: {decision:#}");
            bench.parked(&session).await;
        }
        assert!(bench.said(&session, "used `select:Read,Edit`").await);

        // Nor is its word taken when the conversation is continued.
        bench.set(&session, None).await;
        bench.ended(&session).await;
        let continuing = {
            let peer = bench.peer.clone();
            let params = json!({
                "projectRoot": bench.root,
                "sessionId": session,
                "instruction": INTERNAL,
            });
            tokio::spawn(async move { peer.request(methods::SESSION_DIRECT, &params).await })
        };
        let request = bench.waiting().await;
        assert_ne!(request["sessionId"], session.as_str(), "{request:#}");
        bench.answer(&request, "reject").await;
        let continued = continuing
            .await
            .expect("the call returns")
            .expect("and it was not refused");
        assert_eq!(continued["disposition"], "resumed", "{continued:#}");
        bench.end();
    }
}

#[tokio::test]
async fn a_bundled_adapters_internal_tool_passes_and_the_log_says_why() {
    // Scenario: Una herramienta interna pasa sin preguntar y deja rastro
    // Scenario: Manual pregunta también por una herramienta interna
    // Scenario: Una interna concedida no llega al teléfono
    let bench = Bench::new("bundled", Pilot::Bundled).await;
    let session = bench.start(INTERNAL, None).await;

    // With no mode, in semi and in autonomous it reaches nobody.
    for (turn, mode) in [None, Some("semi"), Some("autonomous")]
        .into_iter()
        .enumerate()
    {
        if turn > 0 {
            bench.set(&session, mode).await;
            bench.direct(&session, INTERNAL).await;
        }
        let decision = bench.decided(&session, turn + 1).await;
        assert_eq!(decision["decidedBy"], "rule", "{mode:?}: {decision:#}");
        assert_eq!(decision["rule"]["tool"], "internal", "{mode:?}");
        assert_eq!(decision["rule"]["effect"], "allow");
        assert_eq!(decision["denied"], false);
        assert_eq!(decision["mode"], json!(mode), "{mode:?}: {decision:#}");
        bench.parked(&session).await;
        assert!(bench.queue().await.is_empty(), "{mode:?}: nobody was asked");
        assert_eq!(bench.internal_tools(&session).await, "pass", "{mode:?}");
    }
    // Nor was any surface: no request was pushed for it and no queue that
    // holds it was announced, to this client or to a phone beside it.
    let shown = bench.shown.lock().expect("shown").clone();
    assert!(shown.is_empty(), "a person was shown {shown:#?}");
    // The request is logged before the decision, with the name of the tool:
    // the pair says which tool it was and why it passed.
    let events = bench.events(&session).await;
    let requested: Vec<&Value> = events
        .iter()
        .filter(|event| event["type"] == "permission_requested")
        .collect();
    assert_eq!(requested.len(), 3);
    assert_eq!(
        requested[0]["payload"]["request"]["toolCall"]["title"],
        "FindTools"
    );

    // In manual it is a person's, like everything else.
    bench.set(&session, Some("manual")).await;
    bench.direct(&session, INTERNAL).await;
    let request = bench.waiting().await;
    assert_eq!(request["summary"], "FindTools", "{request:#}");
    assert_eq!(request["noRule"], "manual", "no rule is offered there");
    assert_eq!(request["internal"], true, "and the entry says what it is");
    assert!(request.get("offers").is_none(), "{request:#}");
    assert_eq!(bench.internal_tools(&session).await, "ask_manual");
    bench.answer(&request, "reject").await;
    let decision = bench.decided(&session, 4).await;
    assert_eq!(decision["decidedBy"], "client", "{decision:#}");
    assert_eq!(decision["denied"], true);
    bench.parked(&session).await;
    assert!(bench.said(&session, "did not use `select:Read,Edit`").await);

    // Continued, the conversation is piloted by the same adapter: the catalog
    // is read again, for the command that is about to run.
    bench.set(&session, None).await;
    bench.ended(&session).await;
    let continued = bench
        .ask(
            methods::SESSION_DIRECT,
            json!({
                "projectRoot": bench.root,
                "sessionId": session,
                "instruction": INTERNAL,
            }),
        )
        .await;
    assert_eq!(continued["disposition"], "resumed", "{continued:#}");
    let resumed = continued["sessionId"].as_str().expect("its session");
    assert_ne!(resumed, session);
    let decision = bench.decided(resumed, 1).await;
    assert_eq!(decision["rule"]["tool"], "internal", "{decision:#}");
    bench.end();
}

#[tokio::test]
async fn a_marked_request_that_is_more_than_it_says_reaches_a_person() {
    // Scenario: Una interna que trae un comando es un comando
    let bench = Bench::new("more", Pilot::Bundled).await;
    // A path where the tool's words go, in the mode that grants the most a
    // list can.
    let session = bench
        .start("look it up\nINTERNAL: src/main.rs", Some("autonomous"))
        .await;
    let request = bench.waiting().await;
    assert_eq!(request["summary"], "FindTools", "{request:#}");
    assert!(
        request.get("internal").is_none(),
        "it is not said of a request that names a path: {request:#}"
    );
    bench.answer(&request, "reject").await;
    let decision = bench.decided(&session, 1).await;
    assert_eq!(decision["decidedBy"], "client", "{decision:#}");
    bench.parked(&session).await;

    // And a question: the same call with no way to refuse it. A person
    // answers it, in every mode and whoever pilots the session.
    bench
        .direct(&session, "which\nINTERNAL-QUESTION: select:Read")
        .await;
    let question = bench.waiting().await;
    assert_eq!(question["noRule"], "question", "{question:#}");
    assert!(
        question.get("internal").is_none(),
        "nor of a question, whatever it carries: {question:#}"
    );
    bench.answer(&question, "option-1").await;
    let decision = bench.decided(&session, 2).await;
    assert_eq!(decision["decidedBy"], "client", "{decision:#}");
    bench.parked(&session).await;
    assert!(bench.said(&session, "answering with option-1").await);
    bench.end();
}

#[tokio::test]
async fn asking_for_the_question_back_gives_it_back_in_every_mode() {
    // Scenario: Pedir que las internas pregunten devuelve la pregunta
    for (tag, user, project) in [("project-asks", "", ASK), ("user-asks", ASK, "")] {
        let bench = Bench::configured(tag, Pilot::Bundled, user, project).await;
        let session = bench.start(INTERNAL, Some("autonomous")).await;
        for (turn, mode) in [Some("autonomous"), Some("semi"), None, Some("manual")]
            .into_iter()
            .enumerate()
        {
            if turn > 0 {
                bench.set(&session, mode).await;
                bench.direct(&session, INTERNAL).await;
            }
            let request = bench.waiting().await;
            assert_eq!(request["summary"], "FindTools", "{tag} {mode:?}");
            // Whoever asked to be asked is told what they are asked about.
            assert_eq!(request["internal"], true, "{tag} {mode:?}: {request:#}");
            assert_eq!(
                bench.internal_tools(&session).await,
                "ask_config",
                "{tag} {mode:?}: the file is the reason that holds in every mode"
            );
            bench.answer(&request, "allow").await;
            let decision = bench.decided(&session, turn + 1).await;
            assert_eq!(decision["decidedBy"], "client", "{tag} {mode:?}");
            bench.parked(&session).await;
        }
        bench.end();
    }
}

#[tokio::test]
async fn a_value_nobody_knows_does_not_change_what_passes() {
    // A switch with a word it does not have is said in the daemon's log and
    // read as no switch: what passed still passes, and nothing else does.
    let odd = "[permissions]\ninternal-tools = \"never\"\n";
    let bench = Bench::configured("odd", Pilot::Bundled, odd, odd).await;
    let session = bench.start(INTERNAL, None).await;
    let decision = bench.decided(&session, 1).await;
    assert_eq!(decision["rule"]["tool"], "internal", "{decision:#}");
    bench.parked(&session).await;
    bench.end();

    let bench = Bench::configured("odd-pinned", Pilot::Pinned, odd, odd).await;
    let session = bench.start(INTERNAL, Some("autonomous")).await;
    let request = bench.waiting().await;
    bench.answer(&request, "reject").await;
    let decision = bench.decided(&session, 1).await;
    assert_eq!(decision["decidedBy"], "client", "{decision:#}");
    bench.end();
}
