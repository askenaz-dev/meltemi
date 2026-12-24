// SPDX-License-Identifier: Apache-2.0

//! The mode that stops asking, from the terminal end to end (modo-sin-preguntas
//! 3.1, 3.2): the shipped grammar and dispatch, the shell's own connection
//! actor and renderer, an in-process daemon, the scripted `mock-agent`, and a
//! scripted human at the keys — never this repository, never a real agent,
//! never the network, never a real terminal.
//!
//! Written as a single test run in phases, because it clears a process-global
//! environment variable: being the only reader keeps that mutation free of
//! concurrent threads.

mod common;

use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use ratatui::Terminal;
use ratatui::backend::TestBackend;
use serde_json::{Value, json};
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel};

use meltemi::approver::keys::{Arming, RawCounts, Scripted, ScriptedKeys};
use meltemi::approver::{Approver, Key};
use meltemi::full::RestorePoint;
use meltemi::shell::conn::{Command, connection_actor};
use meltemi::shell::keymap::Action;
use meltemi::shell::live::{LiveData, Update};
use meltemi::shell::messages::Lang;
use meltemi::shell::present::{Presentation, PresentationEnv};
use meltemi::shell::render::{ShellCtx, render};
use meltemi::shell::state::ShellState;
use meltemi_client::rpc::Peer;
use meltemi_proto::{
    AutonomyMode, AutonomyUntil, InitializeParams, PROTOCOL_VERSION, PeerInfo, SessionState,
    methods,
};

use common::{mock_agent_bin, spawn_daemon, test_endpoint};

/// What the approver wrote: the stand-in for stderr.
#[derive(Clone, Default)]
struct Said(Arc<Mutex<Vec<u8>>>);

impl Write for Said {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

impl Said {
    fn text(&self) -> String {
        String::from_utf8(self.0.lock().unwrap().clone()).unwrap()
    }
}

/// A scripted human at a terminal: the approver, what it wrote, and how often
/// the keys entered and left raw mode.
struct Human {
    approver: Approver,
    said: Said,
    counts: RawCounts,
}

fn human(script: impl IntoIterator<Item = Scripted>) -> Human {
    let keys = ScriptedKeys::new(script);
    let counts = keys.counts();
    let said = Said::default();
    let approver = Approver::asking(Box::new(keys), Box::new(said.clone()), Arming::SCRIPTED);
    Human {
        approver,
        said,
        counts,
    }
}

fn git_is_here() -> bool {
    std::process::Command::new("git")
        .arg("--version")
        .output()
        .is_ok()
}

/// A fixture project whose agent is the mock, with ONE written deny and no
/// other rule: every other request waits for a person. With `history` it is a
/// git repository with a commit, so a session in it gets a restore point.
fn fixture(tag: &str, history: bool) -> PathBuf {
    let mock = mock_agent_bin();
    assert!(
        mock.exists(),
        "mock-agent binary not found at {}; run `cargo build --workspace` first",
        mock.display()
    );
    let root = std::env::temp_dir().join(format!("meltemi-cli-full-{}-{tag}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join(".meltemi")).unwrap();
    // A folder that governs an agent, for the account to name.
    std::fs::create_dir_all(root.join(".claude/agents")).unwrap();
    std::fs::write(
        root.join(".meltemi/config.toml"),
        format!(
            "[agent]\ncommand = ['{}', '--titled-permission']\n",
            mock.display().to_string().replace('\\', "/")
        ),
    )
    .unwrap();
    std::fs::write(
        root.join(".meltemi/permissions.toml"),
        "[[rule]]\neffect = \"deny\"\ncommand-prefix = \"git push\"\n",
    )
    .unwrap();
    if history {
        for args in [
            vec!["init", "-q"],
            vec!["config", "user.email", "t@t.co"],
            vec!["config", "user.name", "t"],
            vec!["config", "commit.gpgsign", "false"],
            vec!["config", "core.autocrlf", "false"],
            vec!["add", "-A"],
            vec!["commit", "-qm", "init"],
        ] {
            let out = std::process::Command::new("git")
                .args(&args)
                .current_dir(&root)
                .output()
                .expect("git");
            assert!(out.status.success(), "git {args:?}");
        }
    }
    root
}

fn root_str(root: &Path) -> String {
    root.display().to_string()
}

/// An instruction that makes the scripted agent ask to run `commands`, in
/// order, and then to write `path` when there is one. Nothing is run.
fn work(root: &Path, commands: &[&str], path: Option<&str>) -> String {
    let mut instruction = String::from("do it");
    for command in commands {
        instruction.push_str(&format!("\nCOMMAND: {command}"));
    }
    if let Some(path) = path {
        instruction.push_str(&format!("\nPROPOSAL_PATH: {}", root.join(path).display()));
    }
    instruction
}

/// A client of the daemon, like another surface. It reads what arrives and
/// answers none of it.
async fn client(endpoint: &str) -> Peer {
    let stream = meltemi_client::transport::connect(endpoint)
        .await
        .expect("the test daemon accepts");
    let (peer, mut incoming) = Peer::start(stream);
    tokio::spawn(async move { while incoming.recv().await.is_some() {} });
    peer.request(
        methods::INITIALIZE,
        &InitializeParams {
            protocol_version: PROTOCOL_VERSION,
            client: PeerInfo {
                name: "another-surface".into(),
                version: "0".into(),
            },
        },
    )
    .await
    .expect("initialize");
    peer
}

/// One request to the daemon from a client of its own.
async fn ask(endpoint: &str, method: &str, params: Value) -> Value {
    let peer = client(endpoint).await;
    let answer = peer
        .request(method, &params)
        .await
        .unwrap_or_else(|error| panic!("{method} {params}: {error:?}"));
    peer.close();
    answer
}

/// Another surface with a session that stays after its turn: it started the
/// session, keeps its connection and answers no push.
struct Staying {
    peer: Peer,
    root: PathBuf,
    id: String,
}

/// Starts a session that stays, with `instruction` as its first turn.
async fn staying(endpoint: &str, root: &Path, instruction: &str) -> Staying {
    let peer = client(endpoint).await;
    let started = peer
        .request(
            methods::SESSION_START,
            &json!({ "projectRoot": root_str(root), "instruction": instruction, "detach": true }),
        )
        .await
        .expect("session/start");
    Staying {
        peer,
        root: root.to_path_buf(),
        id: started["sessionId"].as_str().expect("an id").to_string(),
    }
}

impl Staying {
    /// The requests of this session that wait for a decision.
    async fn waiting(&self) -> Vec<Value> {
        let pending = self
            .peer
            .request(methods::PERMISSION_PENDING, &json!({}))
            .await
            .expect("the queue");
        pending["pending"]
            .as_array()
            .cloned()
            .unwrap_or_default()
            .into_iter()
            .filter(|entry| entry["sessionId"] == self.id.as_str() && entry["expired"] == false)
            .collect()
    }

    /// Waits until exactly `count` of its requests wait, and hands them over.
    async fn waits_for(&self, count: usize) -> Vec<Value> {
        for _ in 0..600 {
            let waiting = self.waiting().await;
            if waiting.len() == count {
                return waiting;
            }
            tokio::time::sleep(Duration::from_millis(25)).await;
        }
        panic!("{count} requests of {} never waited at once", self.id)
    }

    /// Where the session stands, as the list says it.
    async fn listed(&self) -> Value {
        let list = self
            .peer
            .request(
                methods::SESSION_LIST,
                &json!({ "projectRoot": root_str(&self.root) }),
            )
            .await
            .expect("the list");
        list["sessions"]
            .as_array()
            .expect("sessions")
            .iter()
            .find(|one| one["sessionId"] == self.id.as_str())
            .cloned()
            .unwrap_or_else(|| panic!("{} is not listed: {list:#}", self.id))
    }

    /// Waits until the session ended its turn and waits to be told more.
    async fn parked(&self) {
        for _ in 0..600 {
            if self.listed().await["state"] == "waiting_instruction" {
                return;
            }
            tokio::time::sleep(Duration::from_millis(25)).await;
        }
        panic!("{} never parked: {:#?}", self.id, self.events().await)
    }

    /// Lets the first turn through by hand and waits for the session to park:
    /// alive, with no turn in flight and no mode.
    async fn parks_after_its_first_turn(&self) {
        let request = self.waits_for(1).await.remove(0);
        self.peer
            .request(
                methods::PERMISSION_DECIDE,
                &json!({ "requestId": request["requestId"], "optionId": "allow" }),
            )
            .await
            .expect("the decision");
        self.parked().await;
    }

    /// A new instruction for the session, from the surface that owns it.
    async fn directed(&self, instruction: &str) {
        self.peer
            .request(
                methods::SESSION_DIRECT,
                &json!({
                    "projectRoot": root_str(&self.root),
                    "sessionId": self.id,
                    "instruction": instruction,
                    "detach": true
                }),
            )
            .await
            .expect("session/direct");
    }

    /// What governs the session now (`permission/rules`).
    async fn governing(&self) -> Value {
        self.peer
            .request(methods::PERMISSION_RULES, &json!({ "sessionId": self.id }))
            .await
            .expect("permission/rules")
    }

    /// The records of the session's log.
    async fn events(&self) -> Vec<Value> {
        events_of(&self.peer, &self.root, &self.id).await
    }

    /// The changes of autonomy its log holds now.
    async fn changes(&self) -> Vec<Value> {
        payloads(self.events().await, "autonomy_changed")
    }

    /// Waits until its log holds `count` changes of autonomy.
    async fn changed(&self, count: usize) -> Vec<Value> {
        for _ in 0..600 {
            let changes = self.changes().await;
            if changes.len() >= count {
                return changes;
            }
            tokio::time::sleep(Duration::from_millis(25)).await;
        }
        panic!(
            "the autonomy of {} did not change {count} times: {:#?}",
            self.id,
            self.events().await
        )
    }

    /// Ends the session and lets go of its connection.
    async fn end(self) {
        self.peer.notify(
            methods::SESSION_CANCEL,
            &json!({ "sessionId": self.id.as_str() }),
        );
        for _ in 0..600 {
            if self
                .events()
                .await
                .iter()
                .any(|e| e["type"] == "session_ended")
            {
                break;
            }
            tokio::time::sleep(Duration::from_millis(25)).await;
        }
        self.peer.close();
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

async fn events_of(peer: &Peer, root: &Path, session: &str) -> Vec<Value> {
    let log = peer
        .request(
            methods::SESSION_LOG,
            &json!({ "projectRoot": root_str(root), "sessionId": session, "limit": 1000 }),
        )
        .await
        .expect("the session's log");
    log["lines"]
        .as_array()
        .expect("log lines")
        .iter()
        .filter_map(|line| serde_json::from_str::<Value>(line.as_str()?).ok())
        .collect()
}

fn payloads(events: Vec<Value>, kind: &str) -> Vec<Value> {
    events
        .into_iter()
        .filter(|event| event["type"] == kind)
        .map(|event| event["payload"].clone())
        .collect()
}

/// Runs one command line through the shipped grammar and dispatch with this
/// approver, returning the exit code, stdout and stderr.
async fn run_as(endpoint: &str, line: &[&str], approver: Approver) -> (i32, String, String) {
    let args: Vec<String> = line.iter().map(|arg| (*arg).to_string()).collect();
    let plan = meltemi::cli::plan(&args, false);
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let code = tokio::time::timeout(
        Duration::from_secs(60),
        meltemi::dispatch_with(plan, endpoint, false, &mut out, &mut err, approver),
    )
    .await
    .expect("the command answered");
    (
        code,
        String::from_utf8(out).unwrap(),
        String::from_utf8(err).unwrap(),
    )
}

/// The same with no terminal anywhere: the library's own default.
async fn run(endpoint: &str, line: &[&str]) -> (i32, String, String) {
    run_as(endpoint, line, Approver::deny()).await
}

/// The one JSON object a machine format printed.
fn answer_of(stdout: &str) -> Value {
    serde_json::from_str(stdout.trim())
        .unwrap_or_else(|e| panic!("stdout is exactly one JSON value ({e}): {stdout}"))
}

/// The shipped binary as `ssh <pc> meltemi …` runs it: stdin closed, stdout
/// and stderr pipes — no terminal anywhere.
async fn binary(endpoint: &str, args: &[&str]) -> std::process::Output {
    let child = tokio::process::Command::new(env!("CARGO_BIN_EXE_meltemi"))
        .args(args)
        .env("MELTEMI_ENDPOINT", endpoint)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        // A failing assertion must not leave the binary running: an orphan
        // holds the built executable open and the next build fails on a lock.
        .kill_on_drop(true)
        .spawn()
        .expect("spawn meltemi");
    tokio::time::timeout(Duration::from_secs(60), child.wait_with_output())
        .await
        .expect("the command answered without a terminal")
        .expect("its output")
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn no_questions_from_the_terminal_end_to_end() {
    // SAFETY: this test binary runs this single test; no other thread reads the
    // variable concurrently.
    unsafe {
        std::env::remove_var("MELTEMI_AGENT_COMMAND");
    }
    let (endpoint, daemon) = spawn_daemon("full").await;

    refused_where_nobody_can_answer(&endpoint).await;
    asked_at_a_terminal_where_enter_keeps_the_mode(&endpoint).await;
    the_output_says_the_reach(&endpoint).await;
    a_session_is_started_with_no_questions(&endpoint).await;
    the_shell_says_it_while_it_lasts_and_what_it_granted_when_it_ends(&endpoint).await;
    a_session_another_client_puts_in_no_questions_is_marked_at_once_and_unmarked_when_it_ends(
        &endpoint,
    )
    .await;

    daemon.abort();
}

// Scenario: full sin terminal exige --yes
async fn refused_where_nobody_can_answer(endpoint: &str) {
    let root = fixture("refused", false);
    let session = staying(endpoint, &root, &work(&root, &["npm test"], None)).await;
    session.waits_for(1).await;

    // Refused naming the flag, with a code of its own, and nothing on stdout.
    for line in [
        vec!["autonomy", session.id.as_str(), "full"],
        vec![
            "autonomy",
            session.id.as_str(),
            "full",
            "--until",
            "session",
        ],
    ] {
        let (code, stdout, stderr) = run(endpoint, &line).await;
        assert_eq!(code, 17, "{line:?}: {stderr}");
        assert!(stdout.is_empty(), "{stdout}");
        assert!(stderr.contains("`--yes`"), "it names the flag: {stderr}");
        assert!(stderr.contains("keeps its mode"), "{stderr}");
    }
    // Under --json the refusal is one object carrying the code.
    let (code, stdout, stderr) = run(endpoint, &["--json", "autonomy", &session.id, "full"]).await;
    assert_eq!(code, 17);
    let said = answer_of(&stdout);
    assert_eq!(said["error"]["code"], 17, "{said}");
    assert_eq!(said["error"]["kind"], "confirmation_required", "{said}");
    assert!(
        said["error"]["message"]
            .as_str()
            .is_some_and(|message| message.contains("`--yes`")),
        "{said}"
    );
    assert!(stderr.is_empty(), "{stderr}");

    // The shipped binary, with no terminal, exits the same way.
    let refused = binary(endpoint, &["autonomy", &session.id, "full"]).await;
    assert_eq!(
        refused.status.code(),
        Some(17),
        "{}",
        String::from_utf8_lossy(&refused.stderr)
    );
    assert!(String::from_utf8_lossy(&refused.stderr).contains("`--yes`"));

    // The session kept its mode: nothing governs it but the rules, its log
    // holds no change of autonomy, and what was waiting still waits.
    let governing = session.governing().await;
    assert!(governing["mode"].is_null(), "{governing:#}");
    assert!(session.changes().await.is_empty(), "nothing was changed");
    assert_eq!(session.waiting().await.len(), 1);

    // And nothing was asked of any daemon. An endpoint that listens and that
    // nobody dialed proves it: a command that had connected would have waited
    // there for an answer that never comes.
    let silent = test_endpoint("full-silent");
    let mut listener = meltemi_client::transport::Listener::bind(&silent)
        .await
        .expect("bind");
    let (code, _, stderr) = run(&silent, &["autonomy", "s-1", "full"]).await;
    assert_eq!(code, 17, "{stderr}");
    // The verb that starts a session applies the same rule: no session, and
    // not a single request.
    let (code, stdout, stderr) = run(
        &silent,
        &["session", "do it", &root_str(&root), "--mode", "full"],
    )
    .await;
    assert_eq!(code, 17, "{stderr}");
    assert!(stdout.is_empty(), "{stdout}");
    assert!(
        stderr.contains("`--yes`") && stderr.contains("no session was started"),
        "{stderr}"
    );
    assert!(
        tokio::time::timeout(Duration::from_millis(400), listener.accept())
            .await
            .is_err(),
        "a refused `full` dialed the daemon"
    );
    drop(listener);

    session.end().await;
}

// Scenario: full con terminal pregunta y no es el valor por defecto
async fn asked_at_a_terminal_where_enter_keeps_the_mode(endpoint: &str) {
    let root = fixture("asked", false);
    let session = staying(endpoint, &root, &work(&root, &["npm test"], None)).await;
    session.waits_for(1).await;

    // The warning is printed, and Enter answers no.
    let person = human([Scripted::Key(Key::Enter)]);
    let (code, stdout, stderr) = run_as(
        endpoint,
        &["autonomy", &session.id, "full"],
        person.approver.clone(),
    )
    .await;
    assert_eq!(code, 13, "{stdout} / {stderr}");
    assert!(
        stdout.contains("not confirmed") && stdout.contains("keeps its mode"),
        "{stdout}"
    );
    let said = person.said.text();
    for line in [
        "Work with no questions",
        "The agent will run commands, use the network and change files inside and outside this \
         project without asking you.",
        "What stays the same:",
        // Read from the daemon for this session: its one written deny, and a
        // folder with no history to come back to.
        "  - What you denied in writing stays denied (1 rule).",
        "  - Meltemi's rules and configuration still ask you.",
        "  - Every call stays in the session's log.",
        "  - This session has no restore point. What the agent deletes cannot be undone from \
         Meltemi.",
        "  - If the agent asks you something, it will still wait for you.",
        "  - It keeps granting if you close the window.",
        "Until when: until this turn ends",
        "y turns it on",
    ] {
        assert!(said.contains(line), "`{line}` in what was asked:\n{said}");
    }
    assert_eq!(
        (person.counts.entered(), person.counts.left()),
        (1, 1),
        "the terminal is left as it was found"
    );
    let governing = session.governing().await;
    assert!(governing["mode"].is_null(), "{governing:#}");
    assert!(session.changes().await.is_empty(), "nothing was changed");
    assert_eq!(session.waiting().await.len(), 1);

    // Any other key that is not `y` is a no too, and a machine format says so
    // in one object.
    let person = human([Scripted::Key(Key::Char('n'))]);
    let (code, stdout, _) = run_as(
        endpoint,
        &["--json", "autonomy", &session.id, "full"],
        person.approver.clone(),
    )
    .await;
    assert_eq!(code, 13);
    assert_eq!(
        answer_of(&stdout),
        json!({ "held": true, "sessionId": session.id })
    );
    assert!(session.changes().await.is_empty(), "nothing was changed");

    // Only `y` turns it on — and only then does the request carry the
    // declaration: the log names this client and the reach.
    let person = human([Scripted::Key(Key::Char('y'))]);
    let (code, stdout, stderr) = run_as(
        endpoint,
        &["autonomy", &session.id, "full"],
        person.approver.clone(),
    )
    .await;
    assert_eq!(code, 0, "{stderr}");
    assert!(
        stdout.contains("is now full until this turn ends")
            && stdout.contains("1 waiting resolved by it"),
        "{stdout}"
    );
    let changes = session.changed(2).await;
    assert_eq!(
        changes[0],
        json!({ "to": "full", "until": "turn", "declaredBy": "meltemi" })
    );
    // The turn it was declared for ends, and the mode with it.
    assert_eq!(changes[1]["cause"], "turn_ended", "{changes:#?}");
    assert_eq!(changes[1]["granted"]["commands"], 1, "{changes:#?}");

    session.end().await;
}

// Scenario: full dice su alcance
async fn the_output_says_the_reach(endpoint: &str) {
    let root = fixture("reach", false);
    let session = staying(endpoint, &root, &work(&root, &["npm test"], None)).await;
    session.waits_for(1).await;

    // `--yes` is the answer, so nothing is asked — at a terminal either.
    let person = human([]);
    let (code, stdout, stderr) = run_as(
        endpoint,
        &[
            "autonomy",
            &session.id,
            "full",
            "--until",
            "session",
            "--yes",
        ],
        person.approver.clone(),
    )
    .await;
    assert_eq!(code, 0, "{stderr}");
    assert!(
        stdout.contains("is now full for the whole session"),
        "{stdout}"
    );
    assert!(person.said.text().is_empty(), "{}", person.said.text());
    assert_eq!(person.counts.entered(), 0, "no key was read");
    // It outlives the turn: `rules` says until when, and what it goes back to.
    session.parked().await;
    let (code, stdout, stderr) = run(endpoint, &["rules", &session.id]).await;
    assert_eq!(code, 0, "{stderr}");
    assert!(
        stdout.starts_with("autonomy: full for the whole session, then back to rules · 1 rule"),
        "{stdout}"
    );
    // A machine format carries the reach as the daemon answered it.
    let (code, stdout, _) = run(
        endpoint,
        &[
            "--json",
            "autonomy",
            &session.id,
            "full",
            "--until",
            "session",
            "--yes",
        ],
    )
    .await;
    assert_eq!(code, 0);
    let said = answer_of(&stdout);
    assert_eq!(said["mode"], "full", "{said}");
    assert_eq!(said["until"], "session", "{said}");

    // Leaving is immediate and never asks, with no terminal either.
    let (code, stdout, stderr) = run(endpoint, &["autonomy", &session.id, "semi"]).await;
    assert_eq!(code, 0, "{stderr}");
    assert!(stdout.contains("is now semi"), "{stdout}");
    let left = session.changes().await.pop().expect("the exit is recorded");
    assert_eq!(left["cause"], "person", "{left:#}");
    assert_eq!(left["granted"]["commands"], 1, "{left:#}");

    // The other reach says its own, and what it goes back to is the mode the
    // session had.
    let (code, stdout, stderr) = run(endpoint, &["autonomy", &session.id, "full", "--yes"]).await;
    assert_eq!(code, 0, "{stderr}");
    assert!(
        stdout.contains("is now full until this turn ends"),
        "{stdout}"
    );
    let (_, stdout, _) = run(endpoint, &["rules", &session.id]).await;
    assert!(
        stdout.starts_with("autonomy: full until this turn ends, then back to semi"),
        "{stdout}"
    );

    // A reach beside a mode that takes none is a usage error, and changes
    // nothing.
    let (code, _, stderr) = run(
        endpoint,
        &["autonomy", &session.id, "manual", "--until", "turn"],
    )
    .await;
    assert_eq!(code, 2, "{stderr}");
    assert_eq!(session.governing().await["mode"], "full");

    session.end().await;
}

// Scenario: full sin terminal exige --yes
// Scenario: full con terminal pregunta y no es el valor por defecto
// Scenario: full dice su alcance
// (the verb that starts a session applies the same rule to that mode)
async fn a_session_is_started_with_no_questions(endpoint: &str) {
    let root = fixture("start", false);
    let instruction = work(&root, &["npm test"], None);
    let sessions = async || {
        ask(
            endpoint,
            methods::SESSION_LIST,
            json!({ "projectRoot": root_str(&root) }),
        )
        .await["sessions"]
            .as_array()
            .cloned()
            .unwrap_or_default()
    };

    // A person who presses Enter at the warning starts nothing.
    let person = human([Scripted::Key(Key::Enter)]);
    let (code, stdout, stderr) = run_as(
        endpoint,
        &["session", &instruction, &root_str(&root), "--mode", "full"],
        person.approver.clone(),
    )
    .await;
    assert_eq!(code, 13, "{stdout} / {stderr}");
    assert!(
        stdout.contains("not confirmed: no session was started"),
        "{stdout}"
    );
    let said = person.said.text();
    assert!(said.contains("Work with no questions"), "{said}");
    // There is no session yet to count rules for or to look a restore point
    // up for: what nobody could read is left unsaid.
    assert!(
        said.contains("  - What you denied in writing stays denied.\n"),
        "{said}"
    );
    assert!(!said.contains("restore point"), "{said}");
    assert!(sessions().await.is_empty(), "no session was started");

    // With `--yes` it starts with no terminal: the command the agent asks for
    // is granted by the mode, and the answer says the reach.
    let (code, stdout, stderr) = run(
        endpoint,
        &[
            "--json",
            "session",
            &instruction,
            &root_str(&root),
            "--mode",
            "full",
            "--yes",
        ],
    )
    .await;
    assert_eq!(code, 0, "{stderr}");
    let started = answer_of(&stdout);
    assert_eq!(started["deniedPermissions"], 0, "{started}");
    assert_eq!(started["mode"], "full", "{started}");
    assert_eq!(started["until"], "turn", "{started}");
    let id = started["sessionId"].as_str().expect("an id");
    let peer = client(endpoint).await;
    let events = events_of(&peer, &root, id).await;
    peer.close();
    let changes = payloads(events.clone(), "autonomy_changed");
    assert_eq!(
        changes.first(),
        Some(&json!({ "to": "full", "until": "turn", "declaredBy": "meltemi" })),
        "{changes:#?}"
    );
    let decided = payloads(events, "permission_decided");
    assert_eq!(decided[0]["mode"], "full", "{decided:#?}");

    // In words, and with the other reach.
    let (code, stdout, stderr) = run(
        endpoint,
        &[
            "session",
            &instruction,
            &root_str(&root),
            "--mode",
            "full",
            "--until",
            "session",
            "--yes",
        ],
    )
    .await;
    assert_eq!(code, 0, "{stderr}");
    assert!(
        stdout.contains("autonomy: full for the whole session"),
        "{stdout}"
    );

    // And `y` at the warning starts it like the flag does.
    let person = human([Scripted::Key(Key::Char('y'))]);
    let (code, stdout, stderr) = run_as(
        endpoint,
        &["session", &instruction, &root_str(&root), "--mode", "full"],
        person.approver.clone(),
    )
    .await;
    assert_eq!(code, 0, "{stderr}");
    assert!(
        stdout.contains("autonomy: full until this turn ends"),
        "{stdout}"
    );
    assert_eq!(sessions().await.len(), 3);
    let _ = std::fs::remove_dir_all(&root);
}

/// The shell without its terminal: the navigation state and the live data its
/// loop keeps, fed by its own connection actor through the loop's own
/// function, which also sends the actor what the shell asks on its own.
struct Shell {
    state: ShellState,
    live: LiveData,
    updates: UnboundedReceiver<Update>,
    commands: UnboundedSender<Command>,
    /// Every update the actor pushed, in order.
    seen: Vec<Update>,
    actor: tokio::task::JoinHandle<()>,
}

impl Shell {
    /// Starts the connection actor against the daemon, as the shell does.
    fn open(endpoint: &str) -> Self {
        let (commands, command_rx) = unbounded_channel::<Command>();
        let (update_tx, updates) = unbounded_channel::<Update>();
        let actor = tokio::spawn(connection_actor(
            endpoint.to_string(),
            Lang::Es,
            command_rx,
            update_tx,
        ));
        Self {
            state: ShellState::new(),
            live: LiveData::new(),
            updates,
            commands,
            seen: Vec::new(),
            actor,
        }
    }

    /// What a key or a gesture of the person sends the actor.
    fn sends(&self, command: Command) {
        self.commands.send(command).expect("the actor is listening");
    }

    /// Applies what the actor pushes, the way the loop does, until `done`
    /// holds.
    async fn until(&mut self, what: &str, done: impl Fn(&LiveData) -> bool) {
        let pumped = tokio::time::timeout(Duration::from_secs(30), async {
            while !done(&self.live) {
                let update = self.updates.recv().await.expect("the actor is alive");
                self.seen.push(update.clone());
                meltemi::shell::apply_update(
                    &mut self.state,
                    &mut self.live,
                    update,
                    &self.commands,
                );
            }
        })
        .await;
        assert!(
            pumped.is_ok(),
            "{what} — sessions {:#?}, notices {:#?}, transcript {:#?}, governing {:#?}",
            self.live.sessions,
            self.live.notices,
            self.live.transcript,
            self.live.governing
        );
    }

    /// The row of a session, as the shell holds it.
    fn row(&self, session: &str) -> &meltemi::shell::live::SessionRow {
        self.live
            .sessions
            .iter()
            .find(|row| row.id == session)
            .unwrap_or_else(|| panic!("a row for {session}"))
    }

    /// Draws the shell with this session selected — its detail when `drilled`,
    /// the list otherwise — and returns the line that names it.
    fn line_of(&mut self, session: &str, drilled: bool, present: Presentation) -> String {
        self.live.selected = self
            .live
            .sessions
            .iter()
            .position(|row| row.id == session)
            .expect("a row to select");
        let mut state = ShellState::new();
        if drilled {
            state.reduce(Action::DrillIn);
        }
        let ctx = ShellCtx {
            present,
            lang: Lang::Es,
            project: false,
            via: None,
        };
        let (width, height) = (160, 40);
        let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
        terminal
            .draw(|frame| render(frame, &state, &self.live, &ctx))
            .unwrap();
        let rows: Vec<String> = terminal
            .backend()
            .buffer()
            .content()
            .chunks(usize::from(width))
            .map(|row| row.iter().map(|cell| cell.symbol()).collect())
            .collect();
        rows.iter()
            .find(|row| row.contains(session))
            .unwrap_or_else(|| panic!("a line for {session}: {rows:#?}"))
            .clone()
    }

    /// Closes the shell: its actor ends with its command channel.
    async fn close(self) {
        drop(self.commands);
        let _ = tokio::time::timeout(Duration::from_secs(5), self.actor).await;
    }
}

fn unicode() -> Presentation {
    Presentation::resolve(&PresentationEnv {
        lang: Some("es.UTF-8".into()),
        ..Default::default()
    })
}

/// Neither colour nor Unicode: what `NO_COLOR` and an ASCII terminal leave.
fn plain() -> Presentation {
    Presentation::resolve(&PresentationEnv {
        ascii_flag: true,
        no_color: Some("1".into()),
        ..Default::default()
    })
}

// Scenario: La cabecera lo dice sin color
// Scenario: El recuento llega al terminar el turno
async fn the_shell_says_it_while_it_lasts_and_what_it_granted_when_it_ends(endpoint: &str) {
    // With git here the session has a restore point for the warning to name.
    let history = git_is_here();
    let root = fixture("shell", history);
    let session = staying(endpoint, &root, &work(&root, &["npm test"], None)).await;
    session.parks_after_its_first_turn().await;
    let mut shell = Shell::open(endpoint);

    // What opening the session's detail does: watch it, and read what governs
    // it. The warning's two facts come with that reading.
    shell.sends(Command::WatchLead(Some((
        session.id.clone(),
        root_str(&root),
    ))));
    shell.sends(Command::Governing {
        session_id: session.id.clone(),
        project_root: root_str(&root),
    });
    shell
        .until("the shell read what governs the session", |live| {
            live.governing_of(&session.id).is_some()
        })
        .await;
    let read = shell.live.governing_of(&session.id).unwrap().clone();
    assert_eq!(read.until, None, "it asks: {read:#?}");
    assert_eq!(read.facts.denies, Some(1), "its one written deny");
    if history {
        assert!(
            matches!(read.facts.restore, RestorePoint::At(_)),
            "the restore point the daemon took before the first turn: {read:#?}"
        );
    } else {
        assert_eq!(read.facts.restore, RestorePoint::None);
    }

    // The yes to the warning: the one command that declares the mode.
    shell.sends(Command::EnterFull {
        session_id: session.id.clone(),
        project_root: root_str(&root),
        until: AutonomyUntil::Turn,
    });
    shell
        .until("the session runs with no questions", |live| {
            live.sessions
                .iter()
                .any(|row| row.id == session.id && live.full_reach(row).is_some())
                && live
                    .transcript
                    .iter()
                    .any(|line| line.contains("Sin preguntas hasta"))
        })
        .await;
    assert_eq!(shell.row(&session.id).mode, Some(AutonomyMode::Full));
    assert!(
        shell
            .live
            .notices
            .iter()
            .any(|notice| notice == "Sin preguntas hasta que termine este turno."),
        "{:#?}",
        shell.live.notices
    );
    assert_eq!(
        session.changes().await.last(),
        Some(&json!({ "to": "full", "until": "turn", "declaredBy": "meltemi" })),
        "the request carried the declaration, and the log names the shell"
    );

    // While it lasts the header says it with symbol, word and reach, and the
    // list marks the session — with or without colour, with or without
    // Unicode.
    let header = shell.line_of(&session.id, true, unicode());
    assert!(
        header.contains("· △ sin preguntas · este turno"),
        "{header}"
    );
    let header = shell.line_of(&session.id, true, plain());
    assert!(
        header.contains(r"· /!\ sin preguntas · este turno"),
        "{header}"
    );
    let listed = shell.line_of(&session.id, false, unicode());
    assert!(listed.contains("△ sin preguntas"), "{listed}");
    let listed = shell.line_of(&session.id, false, plain());
    assert!(listed.contains(r"/!\ sin preguntas"), "{listed}");

    // The turn it was declared for: two commands and a file that governs the
    // agent, all granted by the mode. It ends, and the mode with it.
    session
        .directed(&work(
            &root,
            &["cargo build", "git status"],
            Some(".claude/agents/reviewer.md"),
        ))
        .await;
    let ended = "Sin preguntas terminó con el turno.";
    shell
        .until("the shell showed what the mode granted", |live| {
            // Said where it is seen from any view, and in the conversation;
            // and the row is back in the mode the session had.
            live.notices.iter().any(|notice| notice.contains(ended))
                && live.transcript.iter().any(|line| line.contains(ended))
                && live
                    .sessions
                    .iter()
                    .any(|row| row.id == session.id && row.mode.is_none())
        })
        .await;
    let account = shell
        .live
        .notices
        .iter()
        .find(|notice| notice.contains(ended))
        .unwrap()
        .clone();
    assert!(
        account.starts_with(&format!(
            "[{}] Sin preguntas terminó con el turno. Concedió 3 llamadas: 2 comandos y 1 \
             archivo que cambia lo que el agente puede hacer (",
            session.id
        )),
        "how many, and of what kind: {account}"
    );
    assert!(
        account.contains("reviewer.md"),
        "the file that governs is named: {account}"
    );
    // The same line is in the session's conversation.
    assert!(
        shell.live.transcript.contains(&account),
        "{:#?}",
        shell.live.transcript
    );
    // And no reach is left to show.
    assert_eq!(shell.live.full_reach(shell.row(&session.id)), None);
    let header = shell.line_of(&session.id, true, unicode());
    assert!(!header.contains("sin preguntas"), "{header}");
    assert!(session.governing().await["mode"].is_null());

    shell.close().await;
    session.end().await;
}

// Scenario: La cabecera lo dice sin color
async fn a_session_another_client_puts_in_no_questions_is_marked_at_once_and_unmarked_when_it_ends(
    endpoint: &str,
) {
    // The session is another surface's. The shell lists it and nothing more:
    // it never opens it, so it does not watch it and none of its events come.
    let root = fixture("shell-aside", false);
    let session = staying(endpoint, &root, &work(&root, &["npm test"], None)).await;
    session.parks_after_its_first_turn().await;
    let mut shell = Shell::open(endpoint);
    shell
        .until("the shell lists the session", |live| {
            live.sessions.iter().any(|row| row.id == session.id)
        })
        .await;
    assert_eq!(shell.row(&session.id).mode, None);
    let listed = shell.line_of(&session.id, false, unicode());
    assert!(!listed.contains("sin preguntas"), "{listed}");
    let before = shell.seen.len();

    // The other surface declares the mode. What the daemon affirms of the
    // session reaches every connection, this one included: the row is marked,
    // and the shell asks for the reach the affirmation does not carry.
    session
        .peer
        .request(
            methods::SESSION_SET_AUTONOMY,
            &json!({
                "sessionId": session.id, "mode": "full", "until": "turn", "acknowledged": true
            }),
        )
        .await
        .expect("the other surface's declaration");
    shell
        .until("the row is marked and its reach is read", |live| {
            live.sessions
                .iter()
                .any(|row| row.id == session.id && live.full_reach(row).is_some())
        })
        .await;
    assert_eq!(shell.row(&session.id).mode, Some(AutonomyMode::Full));
    assert_eq!(
        shell.live.full_reach(shell.row(&session.id)),
        Some(AutonomyUntil::Turn)
    );
    let listed = shell.line_of(&session.id, false, unicode());
    assert!(listed.contains("△ sin preguntas"), "{listed}");
    let listed = shell.line_of(&session.id, false, plain());
    assert!(listed.contains(r"/!\ sin preguntas"), "{listed}");
    // Opened now, its header would say until when, with no round trip left.
    let header = shell.line_of(&session.id, true, plain());
    assert!(
        header.contains(r"· /!\ sin preguntas · este turno"),
        "{header}"
    );

    // The turn the mode was declared for runs and ends, on the other surface.
    // The next affirmation says the mode the session went back to, and the
    // mark and the reach leave with it.
    session.directed(&work(&root, &["npm test"], None)).await;
    session.changed(2).await;
    shell
        .until("the mark left the list with the turn", |live| {
            live.sessions.iter().any(|row| {
                row.id == session.id
                    && row.mode.is_none()
                    && row.state == SessionState::WaitingInstruction
            })
        })
        .await;
    assert_eq!(shell.live.full_reach(shell.row(&session.id)), None);
    let listed = shell.line_of(&session.id, false, unicode());
    assert!(!listed.contains("sin preguntas"), "{listed}");

    // All of it came from what the daemon affirmed and from the one reading
    // the shell asked for: the list was not read again, no event of a session
    // nobody watches arrived, and no account was made up for it.
    let since = &shell.seen[before..];
    assert!(
        since
            .iter()
            .any(|update| matches!(update, Update::SessionState(affirmed)
                if affirmed.session_id == session.id
                    && affirmed.mode == Some(AutonomyMode::Full))),
        "the mode arrived in an affirmation"
    );
    for update in since {
        assert!(
            !matches!(
                update,
                Update::Sessions(_)
                    | Update::AutonomyChanged { .. }
                    | Update::TranscriptLine { .. }
            ),
            "the row followed the affirmation alone, not {update:?}"
        );
    }
    assert!(
        !shell
            .live
            .notices
            .iter()
            .any(|notice| notice.contains("Sin preguntas")),
        "{:#?}",
        shell.live.notices
    );
    // The account exists all the same, where it belongs: in the session's log.
    let left = session.changes().await.pop().expect("the exit is recorded");
    assert_eq!(left["cause"], "turn_ended", "{left:#}");
    assert_eq!(left["granted"]["commands"], 1, "{left:#}");

    shell.close().await;
    session.end().await;
}
