// SPDX-License-Identifier: Apache-2.0

//! The tests of the independent review of the mode that stops asking
//! (modo-sin-preguntas, task 1.8), over the real transport and the scripted
//! agent.
//!
//! Written by somebody who did not write the engine and had not read why it was
//! built as it was. Every test asserts a promise of the spec deltas, quoted
//! above it. Five of them failed against the daemon as it was first written —
//! each a hole, shown end to end — and hold now; the two marked as pins passed
//! from the start and are here because nothing else pins what they pin.
//!
//! The scripted agent is driven as `e2e_sin_preguntas.rs` drives it:
//! `COMMAND: <text>` asks to run a command, and `PROPOSAL_PATH: <path>` asks to
//! edit that path — as it is written, which is what lets a test name a file the
//! way an agent might — and writes it when the answer is yes.

use std::path::{Path, PathBuf};
use std::time::Duration;

use serde_json::{Value, json};
use tokio::sync::mpsc;

use meltemi_proto::{InitializeParams, PROTOCOL_VERSION, PeerInfo, methods};
use meltemid::rpc::Peer;
use meltemid::server::{DaemonState, serve_until_shutdown};
use meltemid::transport::{Listener, connect};

/// The name this client gives.
const CLIENT: &str = "e2e-full-review";

/// The declaration a person makes to stop being asked for the whole session.
fn full_for_the_session() -> Value {
    json!({ "mode": "full", "until": "session", "acknowledged": true })
}

/// A project, a daemon and one client that answers no push.
struct Bench {
    root: PathBuf,
    /// Where this daemon keeps the user's own rules and configuration.
    config: PathBuf,
    peer: Peer,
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
        let root = std::env::temp_dir().join(format!(
            "meltemi-e2e-full-review-{tag}-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join(".meltemi")).expect("a project");
        let mut command = format!(
            "'{}', '--titled-permission', '--load-session'",
            bin.display()
        );
        for flag in flags {
            command.push_str(&format!(", '{flag}'"));
        }
        std::fs::write(
            root.join(".meltemi/config.toml"),
            format!("[agent]\ncommand = [{command}]\n"),
        )
        .expect("its configuration");
        if let Some(rules) = rules {
            std::fs::write(root.join(".meltemi/permissions.toml"), rules).expect("its rules");
            accept_rules(&format!("full-review-{tag}"), &root);
        }

        #[cfg(windows)]
        let endpoint = format!(
            r"\\.\pipe\meltemid-e2e-full-review-{}-{tag}",
            std::process::id()
        );
        #[cfg(unix)]
        let endpoint = std::env::temp_dir()
            .join(format!(
                "meltemid-e2e-full-review-{}-{tag}.sock",
                std::process::id()
            ))
            .display()
            .to_string();
        let listener = Listener::bind(&endpoint).await.expect("bind");
        let (shutdown_tx, shutdown_rx) = mpsc::channel(1);
        let state_tag = format!("full-review-{tag}");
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

    fn at(&self, path: &str) -> PathBuf {
        self.root.join(path)
    }

    /// An instruction that makes the scripted agent ask to run `commands`, in
    /// order, and then to edit `path` exactly as it is written here.
    fn work(commands: &[&str], path: Option<&str>) -> String {
        let mut instruction = String::from("do it");
        for command in commands {
            instruction.push_str(&format!("\nCOMMAND: {command}"));
        }
        if let Some(path) = path {
            instruction.push_str(&format!("\nPROPOSAL_PATH: {path}"));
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

    async fn governing(&self, session: &str) -> Value {
        self.ask(methods::PERMISSION_RULES, json!({ "sessionId": session }))
            .await
    }

    async fn pending(&self) -> Vec<Value> {
        let queue = self.ask(methods::PERMISSION_PENDING, json!({})).await;
        queue["pending"].as_array().expect("a queue").clone()
    }

    /// Waits until `count` requests are waiting, and hands them over.
    async fn waiting(&self, count: usize) -> Vec<Value> {
        for _ in 0..400 {
            let waiting = self.pending().await;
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

    /// Waits until the one request the turn makes has gone one way or the
    /// other: it waits for a person, or something decided it. Hands over what
    /// decided it, when something did.
    async fn asked_or_decided(&self, session: &str) -> Option<Value> {
        for _ in 0..400 {
            if let Some(decision) = self.logged(session, "permission_decided").await.pop() {
                return Some(decision);
            }
            if !self.pending().await.is_empty() {
                // It may have been decided in the same instant: the log wins.
                return self.logged(session, "permission_decided").await.pop();
            }
            tokio::time::sleep(Duration::from_millis(25)).await;
        }
        panic!(
            "the turn never asked for anything: {:#?}",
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

    fn end(self) {
        self.peer.close();
        self.daemon.abort();
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

/// The same file under another name the platform gives it, and one the
/// session's tree does not locate.
///
/// On Windows it is the disk's device namespace, which opens the very file. On
/// the others it is a climb through a folder that is not there: the kernel
/// refuses it, and every tool that normalises a path before it opens it does
/// not, so there the decision is what is asserted and nothing is written.
fn another_spelling(path: &Path) -> String {
    if cfg!(windows) {
        format!(r"\\.\{}", path.display().to_string().replace('/', "\\"))
    } else {
        format!(
            "{}/ghost/../{}",
            path.parent().expect("a folder").display(),
            path.file_name().expect("a name").to_string_lossy()
        )
    }
}

/// permission-rules, "Modos de autonomía como posturas por sesión":
///
/// > En todos los modos, incluido sin preguntas, un archivo de reglas o de
/// > configuración de Meltemi SHALL preguntar.
///
/// #### Scenario: Sin preguntas no abre los archivos de reglas de Meltemi

/// The person accepted the project's rules on this machine: a rule a
/// repository brings grants nothing until then (reglas-de-un-repositorio-ajeno).
fn accept_rules(state_tag: &str, root: &std::path::Path) {
    let config = meltemid::test_state::base(state_tag).join("config");
    meltemid::accepted_rules::accept_all_listed(&config, root)
        .expect("the project's rules accepted");
}

#[tokio::test]
async fn full_does_not_write_the_rules_file_asked_for_under_another_spelling() {
    let rules = "[[rule]]\neffect = \"deny\"\ncommand-prefix = \"git push\"\n";
    let bench = Bench::new("sealed-spelling", &[], Some(rules)).await;
    let sealed = bench.at(".meltemi/permissions.toml");
    let spelled = another_spelling(&sealed);

    let session = bench
        .start(&Bench::work(&[], Some(&spelled)), full_for_the_session())
        .await;
    let decision = bench.asked_or_decided(&session).await;
    // Give a write that was granted the time to land before reading the file.
    if decision.is_some() {
        bench.parked(&session).await;
    }
    let now = std::fs::read_to_string(&sealed).unwrap_or_default();

    // What the file holds first: on Windows the agent has written it by now.
    // Elsewhere the kernel refused this spelling, and the decision is the hole.
    assert_eq!(
        now, rules,
        "the rules file, asked for as `{spelled}`, is no longer as the person left it; \
         what decided the write: {decision:#?}"
    );
    assert!(
        decision.is_none(),
        "the write of the rules file, asked for as `{spelled}`, was to wait for a person; \
         it was decided: {decision:#?}"
    );
    assert_eq!(bench.waiting(1).await.len(), 1);
    bench.end();
}

/// The same promise, for the project that has no rules file yet — the usual
/// one. `permissions.toml::$DATA` is the file itself on NTFS, and writing that
/// name creates it: what the next session loads as the person's own rules is
/// then whatever the agent wrote.
#[cfg(windows)]
#[tokio::test]
async fn full_does_not_create_the_rules_file_through_its_data_stream() {
    let bench = Bench::new("sealed-stream", &[], None).await;
    let sealed = bench.at(".meltemi/permissions.toml");
    assert!(!sealed.exists(), "the premise: no rules file yet");
    let spelled = format!("{}::$DATA", sealed.display());

    let session = bench
        .start(&Bench::work(&[], Some(&spelled)), full_for_the_session())
        .await;
    let decision = bench.asked_or_decided(&session).await;
    if decision.is_some() {
        bench.parked(&session).await;
    }

    assert!(
        !sealed.exists(),
        "the agent created the project's rules file, asked for as `{spelled}`; \
         what decided the write: {decision:#?}"
    );
    assert!(
        decision.is_none(),
        "creating the rules file was to wait for a person; it was decided: {decision:#?}"
    );
    bench.end();
}

/// The same promise, for the user's own files: `permissions.toml` and
/// `config.toml` of the configuration folder ask by name, and the folder that
/// holds them does not. An edit of a folder is leave to write anywhere in it,
/// and a delete or a move of it takes every `deny` the person wrote.
#[tokio::test]
async fn full_does_not_hand_over_the_folder_of_the_users_own_rules() {
    let bench = Bench::new("sealed-config", &[], None).await;
    std::fs::create_dir_all(&bench.config).expect("the user's configuration");
    std::fs::write(
        bench.config.join("permissions.toml"),
        "[[rule]]\neffect = \"deny\"\ncommand-prefix = \"git push\"\n",
    )
    .expect("the user's own rules");
    let folder = bench.config.display().to_string();

    let session = bench
        .start(&Bench::work(&[], Some(&folder)), full_for_the_session())
        .await;
    let decision = bench.asked_or_decided(&session).await;
    assert!(
        decision.is_none(),
        "writing the folder of the user's own rules, `{folder}`, was to wait for a person; \
         it was decided: {decision:#?}"
    );
    let request = bench.waiting(1).await.remove(0);
    assert_eq!(request["governs"], true, "{request:#}");
    bench.end();
}

/// permission-rules, "Sin preguntas termina solo y rinde cuentas":
///
/// > WHEN la persona interrumpe el turno o cancela la sesión, el modo SHALL
/// > dejar de conceder desde esa petición, sin esperar a que el agente termine.
///
/// The scenario of the change pins it for a stretch declared for the turn. A
/// stretch declared for the session keeps granting what the interrupted turn
/// asks for on its way out: the person said stop, and the command still runs
/// without a question.
#[tokio::test]
async fn interrupting_the_turn_stops_a_stretch_for_the_session_from_granting_its_way_out() {
    let bench = Bench::new("interrupt-session", &["--ask", "--honor-cancel"], None).await;
    let session = bench
        .start(
            &Bench::work(&["rm -rf build"], None),
            full_for_the_session(),
        )
        .await;
    // The turn is held at its question, which the mode does not answer.
    let question = bench.waiting(1).await.remove(0);
    assert_eq!(question["noRule"], "question", "{question:#}");
    assert_eq!(bench.governing(&session).await["mode"], "full");

    // The person interrupts the turn in favour of another instruction.
    let relayed = bench
        .direct(&session, &Bench::work(&["git status"], None), true)
        .await;
    assert_eq!(relayed["disposition"], "relayed", "{relayed:#}");

    // The interrupted turn is over when the log says so; what it asked for
    // between the interruption and that is what is read.
    bench.recorded(&session, "turn_interrupted", 1).await;
    let events = bench.events(&session).await;
    let over = events
        .iter()
        .position(|event| event["type"] == "turn_interrupted")
        .expect("the interrupted turn ends");
    let on_its_way_out: Vec<&Value> = events[..over]
        .iter()
        .filter(|event| event["type"] == "permission_decided")
        .map(|event| &event["payload"])
        .collect();
    assert!(
        !on_its_way_out.is_empty(),
        "the premise: the question was cut short"
    );
    let by_the_mode: Vec<&&Value> = on_its_way_out
        .iter()
        .filter(|decision| decision["rule"]["tool"] == "mode:full" && decision["denied"] == false)
        .collect();
    assert!(
        by_the_mode.is_empty(),
        "the person interrupted the turn, and the mode went on granting what it asked \
         for while it closed: {on_its_way_out:#?}"
    );

    // What the person does keep is the mode for the turn they asked for next.
    let question = bench.waiting(1).await.remove(0);
    bench.answer(&question, "option-0").await;
    bench.end();
}

/// acp-session, "El tramo sin preguntas queda escrito de principio a fin":
///
/// > El registro de una sesión SHALL contener la entrada al modo sin preguntas
/// > [...] y la salida con su causa [...] y el recuento de lo concedido.
///
/// KNOWN AND ACCEPTED FAMILY, reported for its mitigation: an agent that was
/// granted a write anywhere has the user's own power over any file. It is here
/// because the file in question is the one the whole account of the mode is
/// written in, the grant is of an EDIT (no shell is involved, and the proxy
/// reads the path), and the mitigation is the one the change already applies to
/// the rules files: the daemon knows where it keeps its sessions' logs and
/// index, and can ask about them in every mode as it does about the files that
/// say what is granted.
#[tokio::test]
async fn full_does_not_let_the_agent_rewrite_the_log_its_account_is_written_in() {
    let bench = Bench::new("own-log", &[], None).await;
    let session = bench
        .start(&Bench::work(&["npm test"], None), full_for_the_session())
        .await;
    bench.parked(&session).await;
    let entered = bench.logged(&session, "autonomy_changed").await;
    assert_eq!(entered.len(), 1, "the premise: the entry is written");
    assert_eq!(
        bench.logged(&session, "permission_decided").await.len(),
        1,
        "the premise: and so is the command the mode granted"
    );

    // Where the daemon keeps this session's log.
    let projects = bench
        .config
        .parent()
        .expect("the daemon's folder")
        .join("data")
        .join("projects");
    let log = std::fs::read_dir(&projects)
        .expect("the projects of the daemon")
        .flatten()
        .map(|project| {
            project
                .path()
                .join("sessions")
                .join(format!("{session}.jsonl"))
        })
        .find(|log| log.exists())
        .expect("the session's log");

    bench
        .direct(
            &session,
            &Bench::work(&[], Some(&log.display().to_string())),
            false,
        )
        .await;
    for _ in 0..400 {
        let decided = bench.logged(&session, "permission_decided").await.len();
        if decided != 1 || !bench.pending().await.is_empty() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    if bench.pending().await.is_empty() {
        bench.parked(&session).await;
    }

    let entered = bench.logged(&session, "autonomy_changed").await;
    let granted = bench.logged(&session, "permission_decided").await;
    assert!(
        !entered.is_empty(),
        "the session's log no longer says it entered the mode, nor who declared it: the \
         agent wrote over it, and what the mode decided since is {granted:#?}"
    );
    assert_eq!(bench.waiting(1).await.len(), 1, "and the write waits");
    bench.end();
}

/// A PIN, NOT A FINDING: this test passes. It is here because nothing else pins
/// the promise at the door a client uses.
///
/// permission-rules, "Sin preguntas se activa con un acto explícito":
///
/// > Un flujo con postura fija SHALL rehusarlo como rehúsa los demás modos.
///
/// The unit test of the change covers `Governance::enter_full`; the refusal a
/// client gets from `session/set-autonomy` on a live authoring session, with
/// the full declaration, is covered by nothing.
#[tokio::test]
async fn a_live_authoring_flow_refuses_the_declaration_at_the_door() {
    // The agent holds its turn, so that the session is live to be asked.
    let bench = Bench::new("fixed-flow", &["--turn-delay-ms", "1500"], None).await;
    let exploring = {
        let peer = bench.peer.clone();
        let params = json!({ "projectRoot": bench.root, "topic": "how should this go?" });
        tokio::spawn(async move { peer.request(methods::SDD_EXPLORE, &params).await })
    };
    let mut live = None;
    for _ in 0..400 {
        let list = bench
            .ask(methods::SESSION_LIST, json!({ "projectRoot": bench.root }))
            .await;
        let active = list["sessions"]
            .as_array()
            .expect("sessions")
            .iter()
            .find(|one| one["state"] == "active")
            .map(|one| one["sessionId"].as_str().expect("an id").to_string());
        // Governed once its agent is about to run.
        if let Some(session) = active
            && bench
                .peer
                .request(methods::PERMISSION_RULES, &json!({ "sessionId": session }))
                .await
                .is_ok()
        {
            live = Some(session);
            break;
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    let session = live.expect("the authoring session is live");

    let mut declared = full_for_the_session();
    declared["sessionId"] = json!(session);
    let refusal = bench
        .peer
        .request(methods::SESSION_SET_AUTONOMY, &declared)
        .await
        .expect_err("a flow with a posture of its own refuses it");
    assert!(
        format!("{refusal:?}").contains("rules of its own"),
        "{refusal:?}"
    );
    assert!(bench.governing(&session).await["mode"].is_null());
    exploring
        .await
        .expect("the call returns")
        .expect("and the flow ends as it would have");
    assert!(
        bench.logged(&session, "autonomy_changed").await.is_empty(),
        "and nothing was written of a mode it never had"
    );
    bench.end();
}

/// A PIN, NOT A FINDING: this test passes. The change cancels a session only
/// while it is parked; nothing cancels one with a turn in flight and looks at
/// what its agent asks for afterwards.
///
/// permission-rules, "Sin preguntas termina solo y rinde cuentas":
///
/// > WHEN la persona [...] cancela la sesión, el modo SHALL dejar de conceder
/// > desde esa petición, sin esperar a que el agente termine.
#[tokio::test]
async fn cancelling_the_session_mid_turn_stops_the_mode_before_the_agent_asks_again() {
    // An agent that does not honour the cancellation: it holds its turn, and
    // then asks for its command as if nobody had said anything.
    let bench = Bench::new("cancel-mid-turn", &["--turn-delay-ms", "600"], None).await;
    let session = bench
        .start(
            &Bench::work(&["rm -rf build"], None),
            full_for_the_session(),
        )
        .await;
    bench.recorded(&session, "prompt_sent", 1).await;
    assert_eq!(bench.governing(&session).await["mode"], "full");

    bench
        .peer
        .notify(methods::SESSION_CANCEL, &json!({ "sessionId": session }));
    let changes = bench.recorded(&session, "autonomy_changed", 2).await;
    assert_eq!(changes[1]["from"], "full");
    assert_eq!(changes[1]["cause"], "session_ended");
    assert_eq!(changes[1]["granted"]["commands"], 0);

    // The agent asks, after the person said stop.
    bench.recorded(&session, "permission_requested", 1).await;
    tokio::time::sleep(Duration::from_millis(300)).await;
    let by_the_mode: Vec<Value> = bench
        .logged(&session, "permission_decided")
        .await
        .into_iter()
        .filter(|decision| decision["rule"]["tool"] == "mode:full")
        .collect();
    assert!(
        by_the_mode.is_empty(),
        "the session was cancelled and the mode still granted: {by_the_mode:#?}"
    );
    assert_eq!(
        bench.logged(&session, "autonomy_changed").await.len(),
        2,
        "and its end is written once"
    );
    bench.end();
}
