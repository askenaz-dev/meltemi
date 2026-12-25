// SPDX-License-Identifier: Apache-2.0

//! End-to-end tests of what a person decides while a session runs
//! (permisos-sin-ruido D5, D6, D7), over the real transport and the scripted
//! agent:
//!
//! - a rule made while deciding a request governs the session from then on,
//!   leaves a trace, and can be taken back;
//! - a rule of the project is written to its file and reaches the other live
//!   session that was waiting for the same thing;
//! - only a rule the request offered is made, and one that cannot be written is
//!   said not to have been;
//! - the autonomy of a live session changes, resolves what was waiting, and is
//!   what a continued session keeps.

use std::path::{Path, PathBuf};
use std::time::Duration;

use serde_json::{Value, json};
use tokio::sync::mpsc;

use meltemi_proto::{InitializeParams, PROTOCOL_VERSION, PeerInfo, methods};
use meltemid::rpc::Peer;
use meltemid::server::{DaemonState, serve_until_shutdown};
use meltemid::transport::{Listener, connect};

/// A project, a daemon and one client that answers no push: everything here is
/// decided by id, as the desktop and the companion do.
struct Bench {
    root: PathBuf,
    /// The user's configuration of the daemon of this test.
    config: PathBuf,
    peer: Peer,
    daemon: tokio::task::JoinHandle<()>,
}

impl Bench {
    async fn new(tag: &str) -> Self {
        // SAFETY: every test of this binary removes it and none sets it.
        unsafe {
            std::env::remove_var("MELTEMI_AGENT_COMMAND");
        }
        let mut bin = std::env::current_exe().expect("current exe");
        bin.pop();
        if bin.ends_with("deps") {
            bin.pop();
        }
        let bin = bin.join(format!("mock-agent{}", std::env::consts::EXE_SUFFIX));
        assert!(bin.exists(), "run `cargo test` at the workspace root");
        let root =
            std::env::temp_dir().join(format!("meltemi-e2e-live-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join(".meltemi")).expect("a project");
        std::fs::create_dir_all(root.join("notes")).expect("a folder to write in");
        std::fs::write(
            root.join(".meltemi/config.toml"),
            format!(
                "[agent]\ncommand = ['{}', '--titled-permission', '--load-session']\n",
                bin.display()
            ),
        )
        .expect("its configuration");

        #[cfg(windows)]
        let endpoint = format!(r"\\.\pipe\meltemid-e2e-live-{}-{tag}", std::process::id());
        #[cfg(unix)]
        let endpoint = std::env::temp_dir()
            .join(format!(
                "meltemid-e2e-live-{}-{tag}.sock",
                std::process::id()
            ))
            .display()
            .to_string();
        let listener = Listener::bind(&endpoint).await.expect("bind");
        let (shutdown_tx, shutdown_rx) = mpsc::channel(1);
        let state_tag = format!("live-{tag}");
        let config = meltemid::test_state::base(&state_tag).join("config");
        let state = DaemonState::for_test(&state_tag, shutdown_tx);
        let daemon = tokio::spawn(serve_until_shutdown(listener, state, shutdown_rx));

        let (peer, mut incoming) = Peer::start(connect(&endpoint).await.expect("connect"));
        tokio::spawn(async move { while incoming.recv().await.is_some() {} });
        let bench = Self {
            root,
            config,
            peer,
            daemon,
        };
        bench
            .ask(
                methods::INITIALIZE,
                serde_json::to_value(InitializeParams {
                    protocol_version: PROTOCOL_VERSION,
                    client: PeerInfo {
                        name: "e2e-live".into(),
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

    fn at(&self, path: &str) -> PathBuf {
        self.root.join(path)
    }

    /// The instruction that makes the scripted agent ask to write `path`.
    fn write(path: &Path) -> String {
        format!("write it\nPROPOSAL_PATH: {}", path.display())
    }

    async fn start(&self, path: &str) -> String {
        let started = self
            .ask(
                methods::SESSION_START,
                json!({
                    "projectRoot": self.root,
                    "instruction": Self::write(&self.at(path)),
                    "detach": true
                }),
            )
            .await;
        started["sessionId"].as_str().expect("an id").to_string()
    }

    async fn direct(&self, session: &str, path: &str) -> Value {
        self.ask(
            methods::SESSION_DIRECT,
            json!({
                "projectRoot": self.root,
                "sessionId": session,
                "instruction": Self::write(&self.at(path)),
                "detach": true
            }),
        )
        .await
    }

    /// Waits until `count` requests are waiting, and hands them over.
    async fn waiting(&self, count: usize) -> Vec<Value> {
        for _ in 0..400 {
            let queue = self.ask(methods::PERMISSION_PENDING, json!({})).await;
            let waiting = queue["pending"].as_array().expect("a queue").clone();
            if waiting.len() == count {
                return waiting;
            }
            tokio::time::sleep(Duration::from_millis(25)).await;
        }
        panic!("{count} requests never waited at once")
    }

    async fn decide(&self, request: &Value, rule: Option<&Value>) -> Value {
        let mut params = json!({ "requestId": request["requestId"], "optionId": "allow" });
        if let Some(rule) = rule {
            params["persistRule"] = rule.clone();
        }
        self.ask(methods::PERMISSION_DECIDE, params).await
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

    /// Waits until the session's log holds `count` events of a type.
    async fn recorded(&self, session: &str, kind: &str, count: usize) -> Vec<Value> {
        for _ in 0..400 {
            let found: Vec<Value> = self
                .events(session)
                .await
                .into_iter()
                .filter(|event| event["type"] == kind)
                .map(|event| event["payload"].clone())
                .collect();
            if found.len() >= count {
                return found;
            }
            tokio::time::sleep(Duration::from_millis(25)).await;
        }
        panic!(
            "`{kind}` was not recorded {count} times: {:#?}",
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

    fn end(self) {
        self.peer.close();
        self.daemon.abort();
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

/// The first offer of a scope.
fn offer<'a>(request: &'a Value, scope: &str) -> &'a Value {
    request["offers"]
        .as_array()
        .and_then(|offers| offers.iter().find(|rule| rule["scope"] == scope))
        .unwrap_or_else(|| panic!("no {scope} rule is offered: {request:#}"))
}

#[tokio::test]
async fn a_rule_of_the_session_governs_from_the_next_call_and_can_be_taken_back() {
    // Scenario: La segunda llamada ya no pregunta
    // Scenario: La regla creada deja rastro
    // Scenario: Retirar una regla devuelve la pregunta
    let bench = Bench::new("session").await;
    let session = bench.start("notes/one.md").await;
    let request = bench.waiting(1).await.remove(0);
    assert_eq!(request["path"], "notes/one.md", "{request:#}");
    let rule = offer(&request, "session").clone();
    assert_eq!(rule["pathPrefix"], "notes/", "its folder: {rule:#}");
    assert_eq!(request["suggestedRule"], rule);

    let decided = bench.decide(&request, Some(&rule)).await;
    assert_eq!(decided["status"], "applied");
    assert_eq!(decided["ruleSaved"], true);
    assert!(decided["ruleFile"].is_null(), "written nowhere: {decided}");
    let added = bench.recorded(&session, "permission_rule_added", 1).await;
    assert_eq!(added[0]["rule"], rule);
    assert_eq!(added[0]["requestId"], request["requestId"]);
    assert!(!bench.at(".meltemi/permissions.toml").exists());

    // Another file of the same folder, and nobody is asked.
    bench.parked(&session).await;
    bench.direct(&session, "notes/two.md").await;
    let decisions = bench.recorded(&session, "permission_decided", 2).await;
    assert_eq!(decisions[1]["decidedBy"], "rule", "{decisions:#?}");
    assert_eq!(decisions[1]["rule"], rule, "by the rule just made");
    bench.parked(&session).await;

    let governing = bench
        .ask(methods::PERMISSION_RULES, json!({ "sessionId": session }))
        .await;
    assert_eq!(governing["rules"], json!([{ "rule": rule }]));
    let forget = json!({ "sessionId": session, "rule": rule });
    let forgotten = bench.ask(methods::PERMISSION_FORGET, forget.clone()).await;
    assert_eq!(forgotten["forgotten"], true);
    let again = bench.ask(methods::PERMISSION_FORGET, forget).await;
    assert_eq!(again["forgotten"], false);
    bench.recorded(&session, "permission_rule_removed", 1).await;

    bench.direct(&session, "notes/three.md").await;
    bench.waiting(1).await;

    // Scenario: La regla de sesión termina con ella
    let other = bench.start("notes/four.md").await;
    assert_ne!(other, session);
    bench.waiting(2).await;
    bench.end();
}

#[tokio::test]
async fn a_rule_of_the_project_is_written_and_reaches_who_was_waiting() {
    // Scenario: Lo que esperaba y casa se resuelve
    // Scenario: La regla del terminal gobierna la siguiente sesión
    // Scenario: Un archivo de reglas editado a mitad de sesión no concede
    // Scenario: La regla creada al decidir rige en la sesión siguiente
    let bench = Bench::new("project").await;
    let first = bench.start("notes/one.md").await;
    let second = bench.start("notes/one.md").await;
    let waiting = bench.waiting(2).await;

    // A file nobody decided does not reach a session that is already open.
    let file = bench.at(".meltemi/permissions.toml");
    std::fs::write(&file, "[[rule]]\neffect = \"allow\"\n").expect("an edit by hand");
    tokio::time::sleep(Duration::from_millis(100)).await;
    bench.waiting(2).await;
    std::fs::remove_file(&file).expect("and back");

    let mine = waiting
        .iter()
        .find(|request| request["sessionId"] == first.as_str())
        .expect("the first session's");
    let rule = offer(mine, "project").clone();
    assert_eq!(rule["pathPrefix"], "notes/one.md", "that file: {rule:#}");
    let decided = bench.decide(mine, Some(&rule)).await;
    assert_eq!(decided["ruleSaved"], true, "{decided:#}");
    assert_eq!(
        decided["ruleAccepted"], true,
        "a rule the person made is accepted on this machine: {decided:#}"
    );
    assert!(
        decided["ruleFile"]
            .as_str()
            .is_some_and(|file| file.ends_with("permissions.toml"))
    );

    // The other session was waiting for the same file.
    let decisions = bench.recorded(&second, "permission_decided", 1).await;
    assert_eq!(decisions[0]["decidedBy"], "rule", "{decisions:#?}");
    assert_eq!(decisions[0]["rule"], rule);

    let written = std::fs::read_to_string(&file).expect("the rules file");
    assert!(
        written.contains("path-prefix = \"notes/one.md\""),
        "relative, so that it is everybody's: {written}"
    );
    // And the next session reads it from there.
    let third = bench.start("notes/one.md").await;
    let decisions = bench.recorded(&third, "permission_decided", 1).await;
    assert_eq!(decisions[0]["decidedBy"], "rule", "{decisions:#?}");
    bench.end();
}

#[tokio::test]
async fn only_an_offered_rule_is_made_and_one_that_is_not_kept_is_said_so() {
    // Scenario: Una regla que nadie propuso no se crea
    // Scenario: Una regla que no se pudo guardar se dice
    let bench = Bench::new("honest").await;
    let session = bench.start("notes/one.md").await;
    let request = bench.waiting(1).await.remove(0);

    let everything = json!({ "effect": "allow", "scope": "project" });
    let refusal = bench
        .peer
        .request(
            methods::PERMISSION_DECIDE,
            &json!({
                "requestId": request["requestId"],
                "optionId": "allow",
                "persistRule": everything
            }),
        )
        .await
        .expect_err("a rule nobody offered");
    assert!(
        format!("{refusal:?}").contains("nothing was decided"),
        "{refusal:?}"
    );
    let rejecting = bench
        .peer
        .request(
            methods::PERMISSION_DECIDE,
            &json!({
                "requestId": request["requestId"],
                "optionId": "reject",
                "persistRule": offer(&request, "session")
            }),
        )
        .await;
    assert!(rejecting.is_err(), "an allow rule does not come with a no");
    bench.waiting(1).await;

    // The rules file is something else, and it is left as it is.
    let file = bench.at(".meltemi/permissions.toml");
    std::fs::write(&file, "not a rules file = = =").expect("a broken file");
    let rule = offer(&request, "project").clone();
    let decided = bench.decide(&request, Some(&rule)).await;
    assert_eq!(decided["status"], "applied", "the decision stands");
    assert_eq!(decided["ruleSaved"], false, "{decided:#}");
    let added = bench.recorded(&session, "permission_rule_added", 1).await;
    assert_eq!(added[0]["saved"], false);
    assert_eq!(
        std::fs::read_to_string(&file).expect("still there"),
        "not a rules file = = ="
    );
    bench.end();
}

#[tokio::test]
async fn the_autonomy_of_a_live_session_changes_and_is_what_it_keeps() {
    // Scenario: Subir la autonomía resuelve lo que esperaba
    // Scenario: Bajar la autonomía rige desde la siguiente
    // Scenario: El cambio queda en el registro
    // Scenario: Continuar una conversación conserva su autonomía
    let bench = Bench::new("autonomy").await;
    let session = bench.start("notes/one.md").await;
    bench.waiting(1).await;
    let set = async |mode: Value| {
        let mut params = json!({ "sessionId": session });
        if !mode.is_null() {
            params["mode"] = mode;
        }
        bench.ask(methods::SESSION_SET_AUTONOMY, params).await
    };

    let raised = set(json!("semi")).await;
    assert_eq!(raised, json!({ "mode": "semi", "resolved": 1 }));
    let decisions = bench.recorded(&session, "permission_decided", 1).await;
    assert_eq!(decisions[0]["rule"]["tool"], "mode:semi", "{decisions:#?}");
    assert_eq!(decisions[0]["mode"], "semi");
    bench.parked(&session).await;

    let lowered = set(json!("manual")).await;
    assert_eq!(lowered["resolved"], 0);
    assert_eq!(
        set(json!("manual")).await["mode"],
        "manual",
        "saying it twice changes nothing"
    );
    let changes = bench.recorded(&session, "autonomy_changed", 2).await;
    assert_eq!(
        changes,
        [
            json!({ "to": "semi" }),
            json!({ "from": "semi", "to": "manual" })
        ]
    );

    bench.direct(&session, "notes/two.md").await;
    let request = bench.waiting(1).await.remove(0);
    assert_eq!(
        request["noRule"], "manual",
        "where everything asks, no rule is offered: {request:#}"
    );
    assert!(request["offers"].is_null());
    bench.decide(&request, None).await;
    bench.parked(&session).await;

    // It ends, and it is continued as it was last told.
    bench
        .peer
        .notify(methods::SESSION_CANCEL, &json!({ "sessionId": session }));
    bench.recorded(&session, "session_ended", 1).await;
    let listed = bench
        .ask(methods::SESSION_LIST, json!({ "projectRoot": bench.root }))
        .await;
    assert_eq!(listed["sessions"][0]["mode"], "manual", "{listed:#}");
    let gone = bench
        .peer
        .request(
            methods::SESSION_SET_AUTONOMY,
            &json!({ "sessionId": session, "mode": "semi" }),
        )
        .await;
    assert!(gone.is_err(), "a session that is over has no autonomy");
    bench.end();
}

#[tokio::test]
async fn a_rule_made_like_one_that_waits_accepts_it_and_is_not_written_twice() {
    // Scenario: Crear una regla igual a una que espera la acepta
    let bench = Bench::new("same").await;
    let session = bench.start("notes/one.md").await;
    let request = bench.waiting(1).await.remove(0);
    let rule = offer(&request, "project").clone();
    // The repository brings that very rule, and nobody accepted it.
    let file = bench.at(".meltemi/permissions.toml");
    let mut written = String::from("[[rule]]\neffect = \"allow\"\n");
    if let Some(tool) = rule["tool"].as_str() {
        written.push_str(&format!("tool = \"{tool}\"\n"));
    }
    written.push_str(&format!(
        "path-prefix = \"{}\"\n",
        rule["pathPrefix"].as_str().expect("a path")
    ));
    std::fs::write(&file, &written).expect("the repository's rule");
    let listing = meltemid::accepted_rules::listing(&bench.config, &bench.root);
    assert_eq!(listing.waiting(), 1, "{listing:?}");

    let decided = bench.decide(&request, Some(&rule)).await;
    assert_eq!(decided["ruleSaved"], true, "{decided:#}");
    assert_eq!(decided["ruleAccepted"], true, "{decided:#}");
    assert_eq!(
        std::fs::read_to_string(&file).expect("the file"),
        written,
        "the file did not gain an entry"
    );
    let listing = meltemid::accepted_rules::listing(&bench.config, &bench.root);
    assert_eq!(listing.waiting(), 0, "{listing:?}");
    bench.recorded(&session, "permission_rule_added", 1).await;
    bench.end();
}

#[tokio::test]
async fn a_rule_whose_acceptance_cannot_be_kept_governs_now_and_says_so() {
    // permission-rules, "Lo que la persona crea queda aceptado": IF the
    // acceptance cannot be kept, the request is decided, the rule governs the
    // live sessions and the answer says it was not accepted.
    let bench = Bench::new("unaccepted").await;
    let first = bench.start("notes/one.md").await;
    let second = bench.start("notes/one.md").await;
    let waiting = bench.waiting(2).await;
    // Where the acceptance of this project would go there is a folder.
    let store = bench
        .config
        .join(meltemid::accepted_rules::DIR)
        .join(format!(
            "{}.toml",
            meltemid::paths::project_key(&bench.root)
        ));
    std::fs::create_dir_all(&store).expect("a folder in its place");
    let mine = waiting
        .iter()
        .find(|request| request["sessionId"] == first.as_str())
        .expect("the first session's");
    let rule = offer(mine, "project").clone();
    let decided = bench.decide(mine, Some(&rule)).await;
    assert_eq!(decided["status"], "applied", "the decision stands");
    assert_eq!(decided["ruleSaved"], true, "{decided:#}");
    assert_eq!(
        decided["ruleAccepted"], false,
        "and it says so: {decided:#}"
    );
    // It governs the live sessions all the same.
    let decisions = bench.recorded(&second, "permission_decided", 1).await;
    assert_eq!(decisions[0]["decidedBy"], "rule", "{decisions:#?}");
    // And the next session asks for it.
    bench.start("notes/one.md").await;
    bench.waiting(1).await;
    bench.end();
}
