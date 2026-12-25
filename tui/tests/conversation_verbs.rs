// SPDX-License-Identifier: Apache-2.0

//! Listing, reading and continuing a conversation from any shell
//! (conversacion-que-continua 4.5, 5.3): `conversations`, `continue` with and
//! without an instruction, `--report`, `--report-file` and `--no-report`, and
//! `log --thread`. An in-process daemon, the scripted `mock-agent`, temporary
//! fixtures: never this repository, never a real agent, never the network.
//!
//! One test run in phases, because it clears a process-global environment
//! variable: being the only thread keeps that mutation free of readers.

mod common;

use std::path::PathBuf;
use std::time::Duration;

use serde_json::Value;

use common::{mock_agent_bin, spawn_daemon};

fn fixture(tag: &str, mock_args: &[&str]) -> PathBuf {
    let mock = mock_agent_bin();
    assert!(
        mock.exists(),
        "mock-agent binary not found at {}; run `cargo build --workspace` first",
        mock.display()
    );
    let mut command = format!("'{}'", mock.display().to_string().replace('\\', "/"));
    for arg in mock_args {
        command.push_str(&format!(", '{arg}'"));
    }
    let root = std::env::temp_dir().join(format!(
        "meltemi-cli-conversation-{}-{tag}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join(".meltemi")).unwrap();
    std::fs::write(
        root.join(".meltemi/config.toml"),
        format!("[agent]\ncommand = [{command}]\n"),
    )
    .unwrap();
    root
}

async fn run(endpoint: &str, line: &[&str]) -> (i32, String, String) {
    let args: Vec<String> = line.iter().map(|arg| (*arg).to_string()).collect();
    let plan = meltemi::cli::plan(&args, false);
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let code = tokio::time::timeout(
        Duration::from_secs(90),
        meltemi::dispatch(plan, endpoint, false, &mut out, &mut err),
    )
    .await
    .expect("the command answered");
    (
        code,
        String::from_utf8(out).unwrap(),
        String::from_utf8(err).unwrap(),
    )
}

async fn json(endpoint: &str, line: &[&str]) -> Value {
    let mut args = vec!["--json"];
    args.extend_from_slice(line);
    let (code, stdout, stderr) = run(endpoint, &args).await;
    assert_eq!(code, 0, "{line:?}: {stderr}");
    serde_json::from_str(stdout.trim()).unwrap_or_else(|e| panic!("{line:?} ({e}): {stdout}"))
}

/// A conversation opened by a person with one turn: it ends with the turn and
/// is paused.
async fn opened(endpoint: &str, root: &str, instruction: &str) -> String {
    let started = json(endpoint, &["session", instruction, root]).await;
    started["sessionId"]
        .as_str()
        .unwrap_or_else(|| panic!("a session id: {started}"))
        .to_string()
}

async fn the_only_conversation(endpoint: &str, root: &str) -> Value {
    let listed = json(endpoint, &["conversations", root]).await;
    let conversations = listed["conversations"].as_array().expect("a list");
    assert_eq!(conversations.len(), 1, "{listed}");
    conversations[0].clone()
}

async fn thread(endpoint: &str, id: &str) -> Vec<Value> {
    let (code, stdout, stderr) = run(endpoint, &["--json", "log", id, "--thread"]).await;
    assert_eq!(code, 0, "{stderr}");
    stdout
        .lines()
        .map(|line| serde_json::from_str(line).unwrap_or_else(|e| panic!("({e}) {line}")))
        .collect()
}

fn count(records: &[Value], kind: &str) -> usize {
    records
        .iter()
        .filter(|record| record["type"] == kind)
        .count()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn conversations_are_listed_read_and_continued_from_any_shell() {
    // SAFETY: this test binary runs this single test, and its phases run one
    // after another: nothing reads the environment concurrently.
    unsafe {
        std::env::remove_var("MELTEMI_AGENT_COMMAND");
    }
    let (endpoint, daemon) = spawn_daemon("conversation").await;
    let resumes = fixture("resume", &["--load-session"]);
    let starts_anew = fixture("handoff", &[]);

    let id = continue_without_and_with_an_instruction(&endpoint, &resumes).await;
    the_thread_and_the_list_say_one_conversation(&endpoint, &resumes, &id).await;
    the_report_is_printed_and_sent_as_asked(&endpoint, &starts_anew).await;
    an_unknown_conversation_is_a_contract_error(&endpoint).await;

    for root in [&resumes, &starts_anew] {
        let _ = std::fs::remove_dir_all(root);
    }
    daemon.abort();
}

// Scenario: continue sin instrucción no cambia nada
// Scenario: continue retoma y dice que retomó
async fn continue_without_and_with_an_instruction(endpoint: &str, root: &PathBuf) -> String {
    let root = root.to_str().unwrap();
    let id = opened(endpoint, root, "Escribe un saludo").await;
    let before = the_only_conversation(endpoint, root).await;
    assert_eq!(before["state"], "paused", "{before}");
    assert_eq!(before["pause"]["continuation"], "resume", "{before}");

    let (code, stdout, stderr) = run(endpoint, &["continue", &id]).await;
    assert_eq!(code, 0, "{stderr}");
    assert!(
        stdout.contains("the turn that was asked for ended")
            && stdout.contains("an instruction resumes the conversation where it was left"),
        "it says what an instruction would do and why it is paused: {stdout}"
    );
    let after = the_only_conversation(endpoint, root).await;
    assert_eq!(after["stretches"], 1, "no stretch was opened: {after}");

    let (code, stdout, stderr) = run(endpoint, &["continue", &id, "Y ahora una despedida"]).await;
    assert_eq!(code, 0, "{stderr}");
    assert!(
        stdout.lines().next().unwrap_or("").starts_with("resumed"),
        "the first line says it resumed: {stdout}"
    );
    let resumed = the_only_conversation(endpoint, root).await;
    assert_eq!(resumed["stretches"], 2, "{resumed}");

    // `--json` is one object that carries what happened.
    let said = json(endpoint, &["continue", &id, "Una vez más"]).await;
    assert_eq!(said["disposition"], "resumed", "{said}");
    id
}

// Scenario: conversations lista una fila por conversación
// Scenario: log con thread imprime el hilo entero
async fn the_thread_and_the_list_say_one_conversation(endpoint: &str, root: &PathBuf, id: &str) {
    let root = root.to_str().unwrap();
    // Three stretches, one entry.
    let only = the_only_conversation(endpoint, root).await;
    assert_eq!(only["stretches"], 3, "{only}");
    assert_eq!(only["conversationId"], id, "{only}");

    // The whole thread, in order and as each log holds it, named by any of
    // its stretches.
    let current = only["sessionId"].as_str().unwrap().to_string();
    let records = thread(endpoint, &current).await;
    assert_eq!(count(&records, "session_started"), 3, "{records:?}");
    assert_eq!(count(&records, "session_ended"), 3, "{records:?}");
    assert_eq!(
        records.first().map(|r| r["type"].clone()),
        Some("session_started".into())
    );
    let by_first = thread(endpoint, id).await;
    assert_eq!(records, by_first, "any stretch names the same thread");

    // `sessions` still lists one entry per session, with its conversation.
    let sessions = json(endpoint, &["sessions", root]).await;
    let listed = sessions["sessions"].as_array().expect("sessions");
    assert_eq!(listed.len(), 3, "{sessions}");
    assert!(
        listed.iter().all(|session| session["conversationId"] == id),
        "{sessions}"
    );
}

// Scenario: continue con informe dice que no es una reanudación
// Scenario: El informe se imprime sin enviar
async fn the_report_is_printed_and_sent_as_asked(endpoint: &str, root: &PathBuf) {
    let root_text = root.to_str().unwrap();
    let id = opened(endpoint, root_text, "Diseña el compositor").await;
    let before = the_only_conversation(endpoint, root_text).await;
    assert_eq!(before["pause"]["continuation"], "handoff", "{before}");

    // `--report` prints it and opens nothing.
    let (code, stdout, stderr) = run(endpoint, &["continue", &id, "--report"]).await;
    assert_eq!(code, 0, "{stderr}");
    assert!(
        stdout.contains("Diseña el compositor"),
        "the report tells the record: {stdout}"
    );
    assert_eq!(
        the_only_conversation(endpoint, root_text).await["stretches"],
        1
    );

    // With the daemon's own report: never a resumption.
    let (code, stdout, stderr) = run(endpoint, &["continue", &id, "Sigue"]).await;
    assert_eq!(code, 0, "{stderr}");
    assert!(
        stdout
            .lines()
            .next()
            .unwrap_or("")
            .starts_with("continued with a report")
            && stdout.contains("the agent started anew"),
        "the first line says the agent started anew: {stdout}"
    );

    // `--report-file` sends that text as the report.
    let file = root.join("report.txt");
    std::fs::write(&file, "Informe escrito a mano").unwrap();
    let (code, _, stderr) = run(
        endpoint,
        &[
            "continue",
            &id,
            "Otra vez",
            "--report-file",
            file.to_str().unwrap(),
        ],
    )
    .await;
    assert_eq!(code, 0, "{stderr}");
    // `--no-report` continues with none.
    let (code, _, stderr) = run(endpoint, &["continue", &id, "Sin informe", "--no-report"]).await;
    assert_eq!(code, 0, "{stderr}");

    let records = thread(endpoint, &id).await;
    let opening = |text: &str| {
        records
            .iter()
            .find(|record| {
                record["type"] == "instruction_queued" && record["payload"]["instruction"] == text
            })
            .unwrap_or_else(|| panic!("the instruction «{text}» opened a stretch: {records:?}"))
            .clone()
    };
    assert!(
        opening("Sigue")["payload"]["handoff"]
            .as_str()
            .is_some_and(|report| report.contains("Diseña el compositor")),
        "the daemon's report travelled"
    );
    assert_eq!(
        opening("Otra vez")["payload"]["handoff"],
        "Informe escrito a mano"
    );
    assert!(
        opening("Sin informe")["payload"].get("handoff").is_none(),
        "no report travelled"
    );
}

// Scenario: Una conversación desconocida es error de contrato
async fn an_unknown_conversation_is_a_contract_error(endpoint: &str) {
    let (code, _, stderr) = run(endpoint, &["continue", "no-such-conversation", "hola"]).await;
    assert_eq!(code, 11, "{stderr}");
    let (code, _, stderr) = run(endpoint, &["continue", "no-such-conversation"]).await;
    assert_eq!(code, 11, "{stderr}");
    let (code, _, stderr) = run(endpoint, &["log", "no-such-conversation", "--thread"]).await;
    assert_eq!(code, 11, "{stderr}");
}

#[test]
fn the_grammar_reads_every_way_of_continuing() {
    use meltemi::cli::{Action, Command, ReportChoice, plan};
    let parse = |line: &[&str]| {
        let args: Vec<String> = line.iter().map(|arg| (*arg).to_string()).collect();
        plan(&args, false).action
    };
    assert_eq!(
        parse(&["continue", "c1"]),
        Action::Run(Command::Continue {
            conversation: Some("c1".into()),
            instruction: None,
            mode: None,
            report: ReportChoice::Daemon,
        })
    );
    assert_eq!(
        parse(&[
            "continue",
            "--last",
            "sigue",
            "--mode",
            "manual",
            "--no-report"
        ]),
        Action::Run(Command::Continue {
            conversation: None,
            instruction: Some("sigue".into()),
            mode: Some(meltemi_proto::AutonomyMode::Manual),
            report: ReportChoice::Without,
        })
    );
    assert_eq!(
        parse(&["continue", "c1", "sigue", "--report-file", "r.txt"]),
        Action::Run(Command::Continue {
            conversation: Some("c1".into()),
            instruction: Some("sigue".into()),
            mode: None,
            report: ReportChoice::File("r.txt".into()),
        })
    );
    assert!(matches!(
        parse(&["continue", "c1", "--report", "--no-report"]),
        Action::Usage(_)
    ));
    assert!(matches!(
        parse(&["continue", "c1", "sigue", "--report"]),
        Action::Usage(_)
    ));
    assert_eq!(
        parse(&["watch", "s1", "--thread"]),
        Action::Run(Command::Watch {
            session: "s1".into(),
            thread: true
        })
    );
    assert_eq!(
        parse(&["conversations"]),
        Action::Run(Command::Conversations { project_root: None })
    );
}
