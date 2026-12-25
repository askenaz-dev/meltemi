// SPDX-License-Identifier: Apache-2.0

//! End-to-end tests of the mode that stops asking (modo-sin-preguntas), over
//! the real transport and the scripted agent:
//!
//! - it is put in force only by a request that names it, says until when and
//!   declares that a person saw what it does, and the log names the client;
//! - it grants through the proxy what every other mode leaves to a person, and
//!   never a written deny, the files that say what is granted or a question;
//! - it ends with the turn it was declared for — finished or interrupted — and
//!   what was queued behind that turn runs without it;
//! - leaving it, by any cause, writes down what it granted and names the files
//!   that govern the agent;
//! - nothing inherits it: not a session that continues the conversation, not a
//!   lane, not a file;
//! - every connected client is told of it and of its end, also one that
//!   neither started the session nor watches it.

use std::path::PathBuf;
use std::time::Duration;

use serde_json::{Value, json};
use tokio::sync::mpsc;

use meltemi_proto::{InitializeParams, PROTOCOL_VERSION, PeerInfo, methods};
use meltemid::rpc::{Incoming, Peer};
use meltemid::server::{DaemonState, serve_until_shutdown};
use meltemid::transport::{Listener, connect};

/// The name this client gives, and the one the log has to carry.
const CLIENT: &str = "e2e-full";

/// A project, a daemon and one client that answers no push.
struct Bench {
    root: PathBuf,
    peer: Peer,
    /// Where the daemon listens, for a test that needs a second client.
    endpoint: String,
    daemon: tokio::task::JoinHandle<()>,
}

impl Bench {
    /// `flags` are the scripted agent's own; `rules` is the project's rules
    /// file as it is when the session opens.
    async fn new(tag: &str, flags: &[&str], rules: Option<&str>) -> Self {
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
            std::env::temp_dir().join(format!("meltemi-e2e-full-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join(".meltemi")).expect("a project");
        std::fs::create_dir_all(root.join(".claude")).expect("what governs an agent");
        std::fs::create_dir_all(root.join("notes")).expect("a folder to write in");
        let mut command = format!(
            "'{}', '--titled-permission', '--load-session'",
            bin.display()
        );
        for flag in flags {
            command.push_str(&format!(", '{flag}'"));
        }
        // A file that names the mode, in every place somebody might try: there
        // is no key for it, and the tests below would see it if one appeared.
        std::fs::write(
            root.join(".meltemi/config.toml"),
            format!(
                "[agent]\ncommand = [{command}]\n\n[session]\nmode = \"full\"\n\
                 autonomy = \"full\"\n\n[permissions]\nmode = \"full\"\n"
            ),
        )
        .expect("its configuration");
        if let Some(rules) = rules {
            std::fs::write(root.join(".meltemi/permissions.toml"), rules).expect("its rules");
            accept_rules(&format!("full-{tag}"), &root);
        }

        #[cfg(windows)]
        let endpoint = format!(r"\\.\pipe\meltemid-e2e-full-{}-{tag}", std::process::id());
        #[cfg(unix)]
        let endpoint = std::env::temp_dir()
            .join(format!(
                "meltemid-e2e-full-{}-{tag}.sock",
                std::process::id()
            ))
            .display()
            .to_string();
        let listener = Listener::bind(&endpoint).await.expect("bind");
        let (shutdown_tx, shutdown_rx) = mpsc::channel(1);
        let state = DaemonState::for_test(&format!("full-{tag}"), shutdown_tx);
        let daemon = tokio::spawn(serve_until_shutdown(listener, state, shutdown_rx));

        let (peer, mut incoming) = Peer::start(connect(&endpoint).await.expect("connect"));
        tokio::spawn(async move { while incoming.recv().await.is_some() {} });
        let bench = Self {
            root,
            peer,
            endpoint,
            daemon,
        };
        bench
            .ask(
                methods::INITIALIZE,
                serde_json::to_value(InitializeParams {
                    protocol_version: PROTOCOL_VERSION,
                    client: PeerInfo {
                        name: CLIENT.into(),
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

    /// The refusal of a request, as the text a client would show.
    async fn refused(&self, method: &str, params: Value) -> String {
        let error = self
            .peer
            .request(method, &params)
            .await
            .expect_err("it was to be refused");
        format!("{error:?}")
    }

    fn at(&self, path: &str) -> PathBuf {
        self.root.join(path)
    }

    /// An instruction that makes the scripted agent ask to run `commands`, in
    /// order, and then to write `path` when there is one.
    fn work(&self, commands: &[&str], path: Option<&str>) -> String {
        let mut instruction = String::from("do it");
        for command in commands {
            instruction.push_str(&format!("\nCOMMAND: {command}"));
        }
        if let Some(path) = path {
            instruction.push_str(&format!("\nPROPOSAL_PATH: {}", self.at(path).display()));
        }
        instruction
    }

    /// Starts a session that stays, with whatever else the start carries.
    async fn start(&self, instruction: &str, extra: Value) -> String {
        let mut params = json!({
            "projectRoot": self.root,
            "instruction": instruction,
            "detach": true
        });
        for (key, value) in extra.as_object().into_iter().flatten() {
            params[key] = value.clone();
        }
        let started = self.ask(methods::SESSION_START, params).await;
        started["sessionId"].as_str().expect("an id").to_string()
    }

    async fn direct(&self, session: &str, instruction: &str, interrupt: bool) -> Value {
        self.ask(
            methods::SESSION_DIRECT,
            json!({
                "projectRoot": self.root,
                "sessionId": session,
                "instruction": instruction,
                "interrupt": interrupt,
                "detach": true
            }),
        )
        .await
    }

    async fn set(&self, session: &str, mode: Value) -> Value {
        let mut params = json!({ "sessionId": session });
        for (key, value) in mode.as_object().into_iter().flatten() {
            params[key] = value.clone();
        }
        self.ask(methods::SESSION_SET_AUTONOMY, params).await
    }

    async fn full(&self, session: &str, until: &str) -> Value {
        self.set(
            session,
            json!({ "mode": "full", "until": until, "acknowledged": true }),
        )
        .await
    }

    async fn governing(&self, session: &str) -> Value {
        self.ask(methods::PERMISSION_RULES, json!({ "sessionId": session }))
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

    /// The payloads of a type the session's log holds now.
    async fn logged(&self, session: &str, kind: &str) -> Vec<Value> {
        self.events(session)
            .await
            .into_iter()
            .filter(|event| event["type"] == kind)
            .map(|event| event["payload"].clone())
            .collect()
    }

    /// Waits until the session's log holds `count` events of a type.
    async fn recorded(&self, session: &str, kind: &str, count: usize) -> Vec<Value> {
        for _ in 0..400 {
            let found = self.logged(session, kind).await;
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

    async fn listed(&self, session: &str) -> Value {
        let list = self
            .ask(methods::SESSION_LIST, json!({ "projectRoot": self.root }))
            .await;
        list["sessions"]
            .as_array()
            .expect("sessions")
            .iter()
            .find(|one| one["sessionId"] == session)
            .cloned()
            .unwrap_or_else(|| panic!("{session} is not listed: {list:#}"))
    }

    /// Waits until the session has ended its turn and waits to be told more.
    async fn parked(&self, session: &str) {
        for _ in 0..400 {
            if self.listed(session).await["state"] == "waiting_instruction" {
                return;
            }
            tokio::time::sleep(Duration::from_millis(25)).await;
        }
        panic!(
            "the session never parked: {:#?}",
            self.events(session).await
        )
    }

    /// Ends the session and waits for its log to say so.
    async fn ended(&self, session: &str) {
        self.peer
            .notify(methods::SESSION_CANCEL, &json!({ "sessionId": session }));
        self.recorded(session, "session_ended", 1).await;
    }

    fn end(self) {
        self.peer.close();
        self.daemon.abort();
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

/// The account of a stretch, with the kinds nobody used left out.
fn account(granted: &Value) -> Value {
    let mut used = serde_json::Map::new();
    for (kind, count) in granted.as_object().expect("an account") {
        if count.as_u64() != Some(0) {
            used.insert(kind.clone(), count.clone());
        }
    }
    Value::Object(used)
}

#[tokio::test]
async fn full_is_entered_only_with_its_declaration_and_ends_with_the_turn() {
    // Scenario: Sin la declaración no se activa
    // Scenario: Sin preguntas concede un comando sin regla
    // Scenario: La entrada dice quién y hasta cuándo
    // Scenario: La salida dice por qué y cuánto
    // Scenario: Ningún archivo lo activa
    let bench = Bench::new("declared", &[], None).await;
    let session = bench
        .start(&bench.work(&["npm test"], None), json!({}))
        .await;
    bench.waiting(1).await;
    assert!(
        bench.governing(&session).await["mode"].is_null(),
        "a file that names the mode does not put it in force"
    );

    for (asked, names) in [
        (json!({ "mode": "full" }), "acknowledged"),
        (json!({ "mode": "full", "until": "turn" }), "acknowledged"),
        (
            json!({ "mode": "full", "until": "turn", "acknowledged": false }),
            "acknowledged",
        ),
        (json!({ "mode": "full", "acknowledged": true }), "until"),
        (
            json!({ "mode": "semi", "until": "turn" }),
            "only for `full`",
        ),
        (json!({ "until": "session" }), "only for `full`"),
    ] {
        let mut params = asked.clone();
        params["sessionId"] = json!(session);
        let refusal = bench.refused(methods::SESSION_SET_AUTONOMY, params).await;
        assert!(refusal.contains(names), "{asked}: {refusal}");
    }
    assert!(bench.governing(&session).await["mode"].is_null());
    assert!(
        bench.logged(&session, "autonomy_changed").await.is_empty(),
        "a refusal changes nothing"
    );
    bench.waiting(1).await;

    let entered = bench.full(&session, "turn").await;
    assert_eq!(
        entered,
        json!({ "mode": "full", "until": "turn", "resolved": 1 })
    );
    let decisions = bench.recorded(&session, "permission_decided", 1).await;
    assert_eq!(decisions[0]["decidedBy"], "rule", "{decisions:#?}");
    assert_eq!(decisions[0]["rule"]["tool"], "mode:full");
    assert_eq!(decisions[0]["mode"], "full");
    assert_eq!(decisions[0]["denied"], false);

    // The turn ends, and the mode with it.
    bench.parked(&session).await;
    let changes = bench.recorded(&session, "autonomy_changed", 2).await;
    assert_eq!(
        changes[0],
        json!({ "to": "full", "until": "turn", "declaredBy": CLIENT })
    );
    assert_eq!(changes[1]["from"], "full");
    assert!(changes[1]["to"].is_null(), "back to the rules alone");
    assert_eq!(changes[1]["cause"], "turn_ended");
    assert_eq!(account(&changes[1]["granted"]), json!({ "commands": 1 }));
    let now = bench.governing(&session).await;
    assert!(now["mode"].is_null() && now["until"].is_null(), "{now:#}");

    // The next command is a person's again.
    bench
        .direct(&session, &bench.work(&["npm run build"], None), false)
        .await;
    let request = bench.waiting(1).await.remove(0);
    assert_eq!(request["command"], "npm run build");
    assert!(request["offeredMode"].is_null(), "{request:#}");
    bench.end();
}

#[tokio::test]
async fn what_is_queued_behind_the_turn_runs_in_the_mode_the_session_had() {
    // Scenario: El turno termina y el modo con él
    let bench = Bench::new("queued", &[], None).await;
    let session = bench
        .start(
            &bench.work(&["npm test"], Some("notes/one.md")),
            json!({ "mode": "semi" }),
        )
        .await;
    bench.waiting(1).await;
    // Queued behind the turn that is waiting.
    let queued = bench
        .direct(
            &session,
            &bench.work(&["git push"], Some("notes/two.md")),
            false,
        )
        .await;
    assert_eq!(queued["disposition"], "queued", "{queued:#}");

    let entered = bench.full(&session, "turn").await;
    assert_eq!(entered["resolved"], 1);
    // Entering it granted the command that waited, so the turn can end at
    // once and the mode with it: what was in force is read from the record,
    // which does not move on, and not from the session, which may have.

    // The second turn asks for its command: the mode ended with the first.
    let request = bench.waiting(1).await.remove(0);
    assert_eq!(request["command"], "git push", "{request:#}");
    let changes = bench.recorded(&session, "autonomy_changed", 2).await;
    assert_eq!(changes[0]["from"], "semi", "{changes:#?}");
    assert_eq!(changes[0]["to"], "full");
    assert_eq!(changes[0]["until"], "turn");
    assert_eq!(changes[1]["from"], "full");
    assert_eq!(changes[1]["to"], "semi");
    assert_eq!(changes[1]["cause"], "turn_ended");
    // The command by the mode, and the write of the tree by it too: semi would
    // have granted that one, and it was not semi that was in force.
    assert_eq!(
        account(&changes[1]["granted"]),
        json!({ "commands": 1, "other": 1 })
    );
    assert_eq!(bench.governing(&session).await["mode"], "semi");

    // And once it is answered, the write of the second turn is semi's.
    bench.answer(&request, "allow").await;
    bench.parked(&session).await;
    let decisions = bench.logged(&session, "permission_decided").await;
    let last = decisions.last().expect("the write of the second turn");
    assert_eq!(last["rule"]["tool"], "mode:semi", "{decisions:#?}");
    assert_eq!(last["mode"], "semi");
    bench.end();
}

#[tokio::test]
async fn interrupting_ends_it_and_a_question_was_never_its_to_answer() {
    // Scenario: Interrumpir también lo termina
    // Scenario: Una pregunta del agente espera también sin preguntas
    let bench = Bench::new("interrupted", &["--ask", "--honor-cancel"], None).await;
    let session = bench
        .start(&bench.work(&["npm test"], None), json!({}))
        .await;
    let question = bench.waiting(1).await.remove(0);
    assert_eq!(question["noRule"], "question", "{question:#}");

    let entered = bench.full(&session, "turn").await;
    assert_eq!(
        entered["resolved"], 0,
        "the mode does not answer for a person"
    );
    tokio::time::sleep(Duration::from_millis(150)).await;
    let still = bench.waiting(1).await.remove(0);
    assert_eq!(still["requestId"], question["requestId"]);

    // The person interrupts the turn in favour of another instruction.
    let relayed = bench
        .direct(&session, &bench.work(&["git status"], None), true)
        .await;
    assert_eq!(relayed["disposition"], "relayed", "{relayed:#}");
    let changes = bench.recorded(&session, "autonomy_changed", 2).await;
    assert_eq!(changes[1]["from"], "full");
    assert_eq!(changes[1]["cause"], "turn_ended");
    assert_eq!(account(&changes[1]["granted"]), json!({}));

    // The turn that relays it asks its question, and then for its command.
    // What the interrupted turn still asked for on its way out was nobody's to
    // grant: the mode had stopped when the person said stop.
    let question = bench.waiting(1).await.remove(0);
    let before: Vec<Value> = bench
        .logged(&session, "permission_decided")
        .await
        .into_iter()
        .map(|decision| decision["decidedBy"].clone())
        .collect();
    assert!(
        !before.is_empty() && before.iter().all(|by| by == "interrupted"),
        "{before:?}"
    );
    drop(question);

    let question = bench.waiting(1).await.remove(0);
    assert_eq!(question["noRule"], "question", "{question:#}");
    bench.answer(&question, "option-0").await;
    let request = bench.waiting(1).await.remove(0);
    assert_eq!(request["command"], "git status", "{request:#}");
    assert!(bench.governing(&session).await["mode"].is_null());
    bench.end();
}

#[tokio::test]
async fn a_written_deny_and_the_rules_file_stay_closed_and_the_account_names_what_governs() {
    // Scenario: El deny del usuario sobrevive a cualquier modo
    // Scenario: Sin preguntas no abre los archivos de reglas de Meltemi
    // Scenario: Sin preguntas concede fuera del árbol y lo que gobierna al agente
    // Scenario: El recuento nombra lo que gobierna
    // Scenario: La regla decide antes que el modo sin preguntas
    let rules = "[[rule]]\neffect = \"deny\"\ncommand-prefix = \"git push\"\n\n\
                 [[rule]]\neffect = \"allow\"\ncommand-prefix = \"cargo test\"\n";
    let bench = Bench::new("closed", &[], Some(rules)).await;
    let session = bench
        .start(
            &bench.work(
                &[
                    "npm test",
                    "git push origin main",
                    "cargo test --all",
                    "npm run build",
                ],
                Some(".claude/settings.json"),
            ),
            json!({ "mode": "full", "until": "session", "acknowledged": true }),
        )
        .await;
    bench.parked(&session).await;
    let decisions = bench.logged(&session, "permission_decided").await;
    let by: Vec<(Value, Value)> = decisions
        .iter()
        .map(|decision| {
            let rule = &decision["rule"];
            let what = if rule["tool"].is_null() {
                rule["commandPrefix"].clone()
            } else {
                rule["tool"].clone()
            };
            (what, decision["denied"].clone())
        })
        .collect();
    assert_eq!(
        by,
        [
            (json!("mode:full"), json!(false)),
            (json!("git push"), json!(true)),
            (json!("cargo test"), json!(false)),
            (json!("mode:full"), json!(false)),
            (json!("mode:full"), json!(false)),
        ],
        "{decisions:#?}"
    );
    assert!(
        bench.at(".claude/settings.json").exists(),
        "the file that governs the agent was written without asking"
    );

    // Outside the tree, too.
    let outside = bench.root.with_extension("outside.md");
    bench
        .direct(
            &session,
            &format!("write it\nPROPOSAL_PATH: {}", outside.display()),
            false,
        )
        .await;
    bench.recorded(&session, "permission_decided", 6).await;
    bench.parked(&session).await;
    assert!(outside.exists(), "nobody was asked");
    let _ = std::fs::remove_file(&outside);

    // The file that says what is granted still asks.
    bench
        .direct(
            &session,
            &bench.work(&[], Some(".meltemi/permissions.toml")),
            false,
        )
        .await;
    let request = bench.waiting(1).await.remove(0);
    assert_eq!(request["path"], ".meltemi/permissions.toml", "{request:#}");
    assert_eq!(
        std::fs::read_to_string(bench.at(".meltemi/permissions.toml")).expect("the rules"),
        rules,
        "and it is as the person left it"
    );
    assert_eq!(bench.governing(&session).await["mode"], "full");

    // Leaving by hand closes the account, and names what governs.
    let left = bench.set(&session, json!({ "mode": "semi" })).await;
    assert_eq!(left, json!({ "mode": "semi", "resolved": 0 }));
    let changes = bench.recorded(&session, "autonomy_changed", 2).await;
    assert_eq!(changes[1]["from"], "full");
    assert_eq!(changes[1]["to"], "semi");
    assert_eq!(changes[1]["cause"], "person");
    assert_eq!(
        changes[1]["granted"],
        json!({
            "governing": 1,
            "commands": 2,
            "network": 0,
            "outside": 1,
            "removals": 0,
            "other": 0,
            "governingFiles": [".claude/settings.json"]
        })
    );
    bench.waiting(1).await;
    bench.end();
}

#[tokio::test]
async fn a_session_starts_in_full_only_with_the_declaration_and_dies_with_its_account() {
    // Scenario: Arrancar sin preguntas exige la misma declaración
    // Scenario: Una sesión que muere sin preguntas también cierra el tramo
    let bench = Bench::new("started", &[], None).await;
    let work = bench.work(&["npm test"], None);
    for (extra, names) in [
        (json!({ "mode": "full" }), "acknowledged"),
        (
            json!({ "mode": "full", "until": "session" }),
            "acknowledged",
        ),
        (json!({ "mode": "full", "acknowledged": true }), "until"),
        (
            json!({ "mode": "semi", "until": "turn" }),
            "only for `full`",
        ),
    ] {
        let mut params = json!({ "projectRoot": bench.root, "instruction": work, "detach": true });
        for (key, value) in extra.as_object().expect("an object") {
            params[key] = value.clone();
        }
        let refusal = bench.refused(methods::SESSION_START, params).await;
        assert!(refusal.contains(names), "{extra}: {refusal}");
    }
    let none = bench
        .ask(methods::SESSION_LIST, json!({ "projectRoot": bench.root }))
        .await;
    assert_eq!(none["sessions"], json!([]), "a refusal starts nothing");

    let session = bench
        .start(
            &work,
            json!({ "mode": "full", "until": "session", "acknowledged": true }),
        )
        .await;
    bench.parked(&session).await;
    let started = bench.logged(&session, "session_started").await;
    assert!(
        started[0]["mode"].is_null(),
        "it starts with no mode, so that nothing finds one to inherit: {started:#?}"
    );
    assert_eq!(
        bench.logged(&session, "autonomy_changed").await,
        [json!({ "to": "full", "until": "session", "declaredBy": CLIENT })]
    );
    let decisions = bench.logged(&session, "permission_decided").await;
    assert_eq!(decisions[0]["rule"]["tool"], "mode:full", "{decisions:#?}");
    assert_eq!(bench.listed(&session).await["mode"], "full");

    // A session of the turn outlives nothing; one of the session, its turns.
    bench
        .direct(&session, &bench.work(&["npm run build"], None), false)
        .await;
    bench.recorded(&session, "permission_decided", 2).await;
    bench.parked(&session).await;

    bench.ended(&session).await;
    let changes = bench.logged(&session, "autonomy_changed").await;
    assert_eq!(changes.len(), 2, "{changes:#?}");
    assert_eq!(changes[1]["from"], "full");
    assert_eq!(changes[1]["cause"], "session_ended");
    assert_eq!(account(&changes[1]["granted"]), json!({ "commands": 2 }));
    assert!(
        bench.listed(&session).await["mode"].is_null(),
        "a session that is over is in no mode, and hands none on"
    );
    bench.end();
}

#[tokio::test]
async fn continuing_a_conversation_does_not_bring_full_back() {
    // Scenario: Continuar no devuelve el modo sin preguntas
    // Scenario: Una sesión nacida de otra no lo hereda
    let bench = Bench::new("continued", &[], None).await;
    let session = bench
        .start(&bench.work(&["npm test"], None), json!({ "mode": "semi" }))
        .await;
    bench.waiting(1).await;
    bench.full(&session, "session").await;
    bench.parked(&session).await;
    bench.ended(&session).await;

    // Continuing answers when the turn it starts is over, and that turn is
    // about to ask: it is asked for from the side.
    let continuing = {
        let peer = bench.peer.clone();
        let params = json!({
            "projectRoot": bench.root,
            "sessionId": session,
            "instruction": bench.work(&["git push"], None),
        });
        tokio::spawn(async move { peer.request(methods::SESSION_DIRECT, &params).await })
    };

    // It asks, as semi does about a command.
    let request = bench.waiting(1).await.remove(0);
    let resumed = request["sessionId"]
        .as_str()
        .expect("its session")
        .to_string();
    assert_ne!(resumed, session);
    assert_eq!(request["command"], "git push");
    let started = bench.logged(&resumed, "session_started").await;
    assert_eq!(started[0]["mode"], "semi", "{started:#?}");
    assert_eq!(started[0]["resumedFrom"], session.as_str());
    assert_eq!(
        bench.logged(&resumed, "autonomy_changed").await,
        [json!({ "from": "full", "to": "semi", "cause": "resumed" })],
        "and it says that the conversation ran that way and does not now"
    );
    let governing = bench.governing(&resumed).await;
    assert_eq!(governing["mode"], "semi");
    assert!(governing["until"].is_null());
    assert_eq!(bench.listed(&resumed).await["mode"], "semi");

    bench.answer(&request, "reject").await;
    let continued = continuing
        .await
        .expect("the call returns")
        .expect("and it was not refused");
    assert_eq!(continued["disposition"], "resumed", "{continued:#}");
    assert_eq!(continued["sessionId"], resumed.as_str());

    // Continued again, it says nothing of a mode that session never had.
    let again = bench
        .ask(
            methods::SESSION_DIRECT,
            json!({
                "projectRoot": bench.root,
                "sessionId": resumed,
                // A write of the tree, which semi grants: nobody is asked.
                "instruction": bench.work(&[], Some("notes/three.md")),
            }),
        )
        .await;
    let third = again["sessionId"].as_str().expect("a third session");
    assert!(
        bench.logged(third, "autonomy_changed").await.is_empty(),
        "it is said once, by the session that left it behind"
    );

    // Nor does a lane start in it, whoever asks.
    let refusal = bench
        .refused(
            methods::WORKTREE_DISPATCH,
            json!({
                "projectRoot": bench.root,
                "change": "a-change",
                "task": "1.1",
                "agent": "claude-code",
                "mode": "full"
            }),
        )
        .await;
    assert!(refusal.contains("does not start in it"), "{refusal}");
    bench.end();
}

#[tokio::test]
async fn every_client_is_told_of_the_mode_and_of_its_end() {
    // Scenario: Otro cliente ve al instante una sesión sin preguntas
    let bench = Bench::new("told", &[], None).await;
    // A second client: it starts nothing, watches nothing, and only listens to
    // where each session stands.
    let (other, mut incoming) = Peer::start(connect(&bench.endpoint).await.expect("connect"));
    let (said, mut stands) = mpsc::unbounded_channel::<Value>();
    tokio::spawn(async move {
        while let Some(message) = incoming.recv().await {
            if let Incoming::Notification { method, params } = message
                && method == methods::SESSION_STATE
            {
                let _ = said.send(params);
            }
        }
    });
    other
        .request(
            methods::INITIALIZE,
            &serde_json::to_value(InitializeParams {
                protocol_version: PROTOCOL_VERSION,
                client: PeerInfo {
                    name: "e2e-bystander".into(),
                    version: "0".into(),
                },
            })
            .expect("serialise"),
        )
        .await
        .expect("the second client initializes");
    // Waits until the second client is told that `session` is in `mode`.
    async fn told(stands: &mut mpsc::UnboundedReceiver<Value>, session: &str, mode: Value) {
        let wait = async {
            while let Some(stand) = stands.recv().await {
                if stand["sessionId"] == session && stand["mode"] == mode {
                    return;
                }
            }
        };
        tokio::time::timeout(Duration::from_secs(10), wait)
            .await
            .unwrap_or_else(|_| panic!("nobody said that {session} is in {mode}"));
    }

    let session = bench
        .start(&bench.work(&["npm test"], None), json!({ "mode": "semi" }))
        .await;
    bench.waiting(1).await;
    told(&mut stands, &session, json!("semi")).await;
    bench.full(&session, "turn").await;
    told(&mut stands, &session, json!("full")).await;
    // The turn ends, and with it the mode: said to everybody, too.
    bench.parked(&session).await;
    told(&mut stands, &session, json!("semi")).await;

    // One that starts in it says so from the start, and leaving by hand as well.
    let started = bench
        .start(
            &bench.work(&["npm run build"], None),
            json!({ "mode": "full", "until": "session", "acknowledged": true }),
        )
        .await;
    told(&mut stands, &started, json!("full")).await;
    bench.parked(&started).await;
    bench.set(&started, json!({})).await;
    told(&mut stands, &started, Value::Null).await;
    other.close();
    bench.end();
}

/// The person accepted the project's rules on this machine: a rule a
/// repository brings grants nothing until then (reglas-de-un-repositorio-ajeno).
fn accept_rules(state_tag: &str, root: &std::path::Path) {
    let config = meltemid::test_state::base(state_tag).join("config");
    meltemid::accepted_rules::accept_all_listed(&config, root)
        .expect("the project's rules accepted");
}
