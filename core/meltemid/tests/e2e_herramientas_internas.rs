// SPDX-License-Identifier: Apache-2.0

//! End-to-end tests of an agent that calls its own tools internal
//! (herramientas-internas-del-agente), over the real transport and the
//! scripted agent, which writes the mark on its own requests.
//!
//! Its word is never taken, however it comes to pilot the session: as a
//! command somebody pinned, with a catalog id configured beside the command,
//! or as an entry of a registry the project's own configuration names and
//! which calls it bundled. The marked request reaches a person in every mode
//! and when the conversation is continued, the entry that waits does not
//! repeat the mark, and the session says that no adapter of Meltemi's pilots
//! the agent.
//!
//! The path on which the mark IS taken has one shape: the adapter the daemon
//! ships, run from the daemon's own folder. It is walked end to end in
//! `e2e_herramientas_internas_adaptador`, with the real adapter and a
//! scripted provider.

use std::path::PathBuf;
use std::time::Duration;

use serde_json::{Value, json};
use tokio::sync::mpsc;

use meltemi_proto::{InitializeParams, PROTOCOL_VERSION, PeerInfo, methods};
use meltemid::rpc::Peer;
use meltemid::server::{DaemonState, serve_until_shutdown};
use meltemid::transport::{Listener, connect};

/// How the scripted agent comes to pilot the session.
#[derive(Clone, Copy)]
enum Pilot {
    /// A command the project pins: an agent that speaks the protocol on its own.
    Pinned,
    /// An entry of a registry the project's configuration names, which calls
    /// it bundled. That registry is not the one compiled into the daemon.
    CalledBundledByARegistry,
    /// The same command pinned, with the bundled entry's id configured beside
    /// it. The command wins the launch.
    PinnedBesideTheId,
}

/// A project, a daemon and one client that answers no push.
struct Bench {
    root: PathBuf,
    peer: Peer,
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

        // A catalog of the project's own, in which the scripted agent is an
        // entry that says of itself that it travels with Meltemi.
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
            Pilot::CalledBundledByARegistry => "id = \"own-agent\"\n".to_string(),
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
        tokio::spawn(async move { while incoming.recv().await.is_some() {} });
        let bench = Self { root, peer, daemon };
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
    // Scenario: Un catálogo nombrado por un archivo no hace propio a nadie
    for (tag, pilot) in [
        ("pinned", Pilot::Pinned),
        ("beside", Pilot::PinnedBesideTheId),
        ("called-bundled", Pilot::CalledBundledByARegistry),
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
            assert_eq!(request["tool"], "other", "{tag} {mode:?}: {request:#}");
            assert_eq!(request["summary"], "FindTools");
            // The mark it wrote on itself is not repeated to anybody.
            assert!(
                request.get("internal").is_none(),
                "{tag} {mode:?}: {request:#}"
            );
            assert_eq!(
                bench.internal_tools(&session).await,
                "ask_agent",
                "{tag} {mode:?}"
            );
            bench.answer(&request, "allow").await;
            let decision = bench.decided(&session, turn + 1).await;
            assert_eq!(
                decision["decidedBy"], "client",
                "{tag} {mode:?}: {decision:#}"
            );
            assert!(decision["rule"].is_null(), "{tag} {mode:?}: {decision:#}");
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
        assert_ne!(request["sessionId"], session.as_str(), "{tag}: {request:#}");
        assert!(request.get("internal").is_none(), "{tag}: {request:#}");
        bench.answer(&request, "reject").await;
        let continued = continuing
            .await
            .expect("the call returns")
            .expect("and it was not refused");
        assert_eq!(continued["disposition"], "resumed", "{tag}: {continued:#}");
        bench.end();
    }
}

#[tokio::test]
async fn a_marked_path_and_a_marked_question_reach_a_person_like_any_other() {
    // Scenario: Una interna que trae un comando es un comando
    let bench = Bench::new("more", Pilot::CalledBundledByARegistry).await;
    let session = bench
        .start("look it up\nINTERNAL: src/main.rs", Some("autonomous"))
        .await;
    let request = bench.waiting().await;
    assert_eq!(request["summary"], "FindTools", "{request:#}");
    assert!(request.get("internal").is_none(), "{request:#}");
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
    assert!(question.get("internal").is_none(), "{question:#}");
    bench.answer(&question, "option-1").await;
    let decision = bench.decided(&session, 2).await;
    assert_eq!(decision["decidedBy"], "client", "{decision:#}");
    bench.parked(&session).await;
    assert!(bench.said(&session, "answering with option-1").await);
    bench.end();
}

#[tokio::test]
async fn a_file_that_asks_is_the_reason_a_session_gives_whoever_pilots_it() {
    // Scenario: Pedir que las internas pregunten devuelve la pregunta
    //
    // Where a file asks for the question back, that is what the session says
    // of itself, also of an agent whose word nobody takes: taking the switch
    // away is what a person can do about it from where they stand.
    for (tag, user, project) in [("project-asks", "", ASK), ("user-asks", ASK, "")] {
        let bench = Bench::configured(tag, Pilot::Pinned, user, project).await;
        let session = bench.start(INTERNAL, Some("autonomous")).await;
        let request = bench.waiting().await;
        assert!(request.get("internal").is_none(), "{tag}: {request:#}");
        assert_eq!(bench.internal_tools(&session).await, "ask_config", "{tag}");
        bench.answer(&request, "reject").await;
        bench.end();
    }
}
