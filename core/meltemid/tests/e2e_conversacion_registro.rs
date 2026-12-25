// SPDX-License-Identifier: Apache-2.0

//! End-to-end tests of what a session no longer loses
//! (conversacion-que-continua, group 1): the agent's own session id, on record
//! from the moment the agent opens it; the instruction a stretch was opened
//! with; what was accepted and never sent; and the cause of a failure as the
//! agent gave it.
//!
//! An ephemeral daemon and the scripted agent, against temporary fixtures.

mod conversacion_support;

use serde_json::json;

use conversacion_support::{Client, Daemon, fixture, of_type, position, said};
use meltemi_proto::methods;

// Scenario: Un turno que falla deja la conversación retomable
#[tokio::test]
async fn a_turn_that_fails_leaves_the_agents_session_on_record_and_resumable() {
    let root = fixture("failed-turn", &["--load-session", "--echo-load"]);
    let daemon = Daemon::spawn("failed-turn").await;
    let client = Client::connect(&daemon.endpoint, "e2e-conv").await;

    // The agent opens its session, and its first turn ends in an error.
    let failed = client
        .call(
            methods::SESSION_START,
            json!({ "projectRoot": root, "instruction": "FAIL_TURN: the provider gave up" }),
        )
        .await
        .expect_err("a turn that fails is not a result");
    assert_eq!(
        failed.data.as_ref().and_then(|data| data["kind"].as_str()),
        Some("agent_session_failed")
    );

    let sessions = client.sessions(&root).await;
    assert_eq!(sessions.len(), 1, "{sessions:#?}");
    let session_id = sessions[0]["sessionId"]
        .as_str()
        .expect("an id")
        .to_string();
    assert_eq!(sessions[0]["state"], "ended");
    assert_eq!(
        sessions[0]["resumable"], true,
        "the agent's session was opened and its id kept: {sessions:#?}"
    );

    // On the record when it opened, before anything failed.
    let events = client.log(&root, &session_id).await;
    let opened = position(&events, |e| e["type"] == "agent_session_opened")
        .unwrap_or_else(|| panic!("the opening is in the log: {events:#?}"));
    assert_eq!(events[opened]["payload"]["agentSessionId"], "mock-session");
    assert_eq!(events[opened]["payload"]["supportsLoad"], true);
    let error = position(&events, |e| e["type"] == "error").expect("the failure is in the log");
    let prompt = position(&events, |e| e["type"] == "prompt_sent").expect("a prompt went out");
    assert!(opened < prompt && prompt < error, "{events:#?}");

    // A later instruction resumes THAT session of the agent: it is loaded, not
    // opened anew.
    let resumed = client
        .ok(
            methods::SESSION_DIRECT,
            json!({ "sessionId": session_id, "instruction": "carry on", "projectRoot": root }),
        )
        .await;
    assert_eq!(resumed["disposition"], "resumed", "{resumed:#}");
    assert_eq!(resumed["status"], "completed", "{resumed:#}");
    let stretch = resumed["sessionId"].as_str().expect("the new stretch");
    let continued = client.log(&root, stretch).await;
    assert!(
        said(&continued).contains("loaded session mock-session"),
        "the agent was asked to load its session: {continued:#?}"
    );
    assert_eq!(
        of_type(&continued, "agent_session_opened")[0]["payload"]["agentSessionId"],
        "mock-session"
    );

    client.close();
    daemon.stop();
    let _ = std::fs::remove_dir_all(&root);
}

// Scenario: El índice reconstruido conserva el id del agente
#[tokio::test]
async fn a_session_whose_index_was_deleted_still_resumes_the_agents_session() {
    let root = fixture("no-index", &["--load-session", "--echo-load"]);
    let daemon = Daemon::spawn("no-index").await;
    let client = Client::connect(&daemon.endpoint, "e2e-conv").await;

    let started = client
        .ok(
            methods::SESSION_START,
            json!({ "projectRoot": root, "instruction": "look around" }),
        )
        .await;
    assert_eq!(started["status"], "completed", "{started:#}");
    let session_id = started["sessionId"].as_str().expect("an id");

    // The index goes; the log stays.
    let index = daemon.sessions_dir(&root).join("index.jsonl");
    assert!(index.exists(), "there was an index to lose");
    std::fs::remove_file(&index).expect("the index is deleted");

    let session = client.session(&root, session_id).await;
    assert_eq!(
        session["resumable"], true,
        "the record rebuilt from the log carries the id and the capability: {session:#}"
    );

    let resumed = client
        .ok(
            methods::SESSION_DIRECT,
            json!({ "sessionId": session_id, "instruction": "and now this", "projectRoot": root }),
        )
        .await;
    assert_eq!(resumed["disposition"], "resumed", "{resumed:#}");
    let continued = client
        .log(
            &root,
            resumed["sessionId"].as_str().expect("the new stretch"),
        )
        .await;
    assert!(
        said(&continued).contains("loaded session mock-session"),
        "{continued:#?}"
    );

    client.close();
    daemon.stop();
    let _ = std::fs::remove_dir_all(&root);
}

/// The ids of the instructions a log says were accepted, with their text.
fn accepted(events: &[serde_json::Value]) -> Vec<(String, String)> {
    of_type(events, "instruction_queued")
        .into_iter()
        .map(|event| {
            (
                event["payload"]["id"].as_str().expect("an id").to_string(),
                event["payload"]["instruction"]
                    .as_str()
                    .expect("its text")
                    .to_string(),
            )
        })
        .collect()
}

// Scenario: El arranque falla y el mensaje consta
#[tokio::test]
async fn a_launch_that_fails_leaves_the_instruction_on_record_as_unsent() {
    let marker =
        std::env::temp_dir().join(format!("meltemi-e2e-conv-refuse-{}", std::process::id()));
    std::fs::write(&marker, "refuse").expect("the marker");
    let marker_arg = marker.display().to_string();
    let root = fixture("unsent-launch", &["--refuse-open-if", &marker_arg]);
    let daemon = Daemon::spawn("unsent-launch").await;
    let client = Client::connect(&daemon.endpoint, "e2e-conv").await;

    let instruction = "find out why the build is slow\nand say which step it is";
    client
        .call(
            methods::SESSION_START,
            json!({ "projectRoot": root, "instruction": instruction }),
        )
        .await
        .expect_err("the agent refused to open a session");

    let sessions = client.sessions(&root).await;
    let session_id = sessions[0]["sessionId"].as_str().expect("an id");
    let events = client.log(&root, session_id).await;

    // Accepted before the agent was launched, as it was written.
    let accepted = accepted(&events);
    assert_eq!(accepted.len(), 1, "{events:#?}");
    assert_eq!(accepted[0].1, instruction);
    let queued = position(&events, |e| e["type"] == "instruction_queued").unwrap();
    let launched = position(&events, |e| e["type"] == "agent_process").expect("it was launched");
    assert!(queued < launched, "{events:#?}");

    // Never sent, and the log says so with the whole text.
    assert!(of_type(&events, "prompt_sent").is_empty(), "{events:#?}");
    let unsent = of_type(&events, "instruction_unsent");
    assert_eq!(unsent.len(), 1, "{events:#?}");
    assert_eq!(unsent[0]["payload"]["instruction"], instruction);
    assert_eq!(unsent[0]["payload"]["id"], accepted[0].0.as_str());
    assert_eq!(unsent[0]["payload"]["reason"], "error");
    let ended = position(&events, |e| e["type"] == "session_ended").expect("it ended");
    let unsent_at = position(&events, |e| e["type"] == "instruction_unsent").unwrap();
    assert!(
        unsent_at < ended,
        "what did not leave is said before the end"
    );

    client.close();
    daemon.stop();
    let _ = std::fs::remove_file(&marker);
    let _ = std::fs::remove_dir_all(&root);
}

// Scenario: Lo encolado al detener consta como no enviado
// Scenario: Lo que no salió no se envía solo
#[tokio::test]
async fn stopping_with_two_queued_records_both_as_unsent_and_sends_neither_later() {
    let root = fixture(
        "unsent-stop",
        &["--load-session", "--turn-delay-ms", "1200"],
    );
    let daemon = Daemon::spawn("unsent-stop").await;
    let client = Client::connect(&daemon.endpoint, "e2e-conv").await;

    let started = client
        .ok(
            methods::SESSION_START,
            json!({ "projectRoot": root, "instruction": "first", "detach": true }),
        )
        .await;
    let session_id = started["sessionId"].as_str().expect("an id").to_string();
    client
        .until_logged(&root, &session_id, "its first prompt", |e| {
            e["type"] == "prompt_sent"
        })
        .await;

    // Two instructions queue behind the turn in flight.
    for (text, place) in [("second", 1), ("third", 2)] {
        let queued = client
            .ok(
                methods::SESSION_DIRECT,
                json!({ "sessionId": session_id, "instruction": text, "projectRoot": root }),
            )
            .await;
        assert_eq!(queued["disposition"], "queued", "{queued:#}");
        assert_eq!(queued["queuePosition"], place);
    }

    // The person stops the session.
    client
        .peer
        .notify(methods::SESSION_CANCEL, &json!({ "sessionId": session_id }));
    let events = client
        .until_logged(&root, &session_id, "its end", |e| {
            e["type"] == "session_ended"
        })
        .await;

    let accepted = accepted(&events);
    let texts: Vec<&str> = accepted.iter().map(|(_, text)| text.as_str()).collect();
    assert_eq!(texts, ["first", "second", "third"], "{events:#?}");
    let unsent: Vec<(&str, &str)> = of_type(&events, "instruction_unsent")
        .into_iter()
        .map(|e| {
            (
                e["payload"]["id"].as_str().expect("an id"),
                e["payload"]["instruction"].as_str().expect("its text"),
            )
        })
        .collect();
    assert_eq!(
        unsent,
        [
            (accepted[1].0.as_str(), "second"),
            (accepted[2].0.as_str(), "third")
        ],
        "the two that never left, in the order they were accepted: {events:#?}"
    );
    // The first one did leave, and its prompt says it was that one.
    let sent = of_type(&events, "prompt_sent");
    assert_eq!(sent.len(), 1, "{events:#?}");
    assert_eq!(sent[0]["payload"]["instructionId"], accepted[0].0.as_str());

    // Continuing with another instruction sends that one and no other.
    let resumed = client
        .ok(
            methods::SESSION_DIRECT,
            json!({ "sessionId": session_id, "instruction": "fourth", "projectRoot": root }),
        )
        .await;
    assert_eq!(resumed["disposition"], "resumed", "{resumed:#}");
    let continued = client
        .log(
            &root,
            resumed["sessionId"].as_str().expect("the new stretch"),
        )
        .await;
    let prompts: Vec<&str> = of_type(&continued, "prompt_sent")
        .into_iter()
        .map(|e| e["payload"]["text"].as_str().expect("a text"))
        .collect();
    assert_eq!(
        prompts,
        ["fourth"],
        "nothing is sent on its own: {continued:#?}"
    );

    client.close();
    daemon.stop();
    let _ = std::fs::remove_dir_all(&root);
}

// Scenario: El prompt nombra su instrucción aunque el texto cambie
#[tokio::test]
async fn a_prompt_names_its_instruction_when_the_daemon_expanded_it() {
    let root = fixture("named-prompt", &["--turn-delay-ms", "300"]);
    std::fs::write(root.join("notes.md"), "remember the milk\n").expect("a file to refer to");
    let daemon = Daemon::spawn("named-prompt").await;
    let client = Client::connect(&daemon.endpoint, "e2e-conv").await;

    let instruction = "summarize @notes.md for me";
    let started = client
        .ok(
            methods::SESSION_START,
            json!({ "projectRoot": root, "instruction": instruction, "detach": true }),
        )
        .await;
    let session_id = started["sessionId"].as_str().expect("an id").to_string();
    // A second one, queued while the first turn runs.
    client
        .ok(
            methods::SESSION_DIRECT,
            json!({ "sessionId": session_id, "instruction": "and then stop", "projectRoot": root }),
        )
        .await;
    let events = client
        .until_logged(&root, &session_id, "two prompts", |e| {
            e["type"] == "prompt_sent" && e["payload"]["text"] == "and then stop"
        })
        .await;

    let accepted = accepted(&events);
    assert_eq!(accepted.len(), 2, "{events:#?}");
    let sent = of_type(&events, "prompt_sent");
    assert_eq!(sent.len(), 2, "{events:#?}");
    // The first prompt is not what the person wrote: the reference was
    // expanded into it. It is paired by id.
    let first = sent[0]["payload"]["text"].as_str().expect("a text");
    assert_ne!(first, instruction);
    assert!(first.contains("remember the milk"), "{first}");
    assert_eq!(
        accepted[0].1, instruction,
        "the record keeps what was written"
    );
    assert_eq!(sent[0]["payload"]["instructionId"], accepted[0].0.as_str());
    assert_eq!(sent[1]["payload"]["instructionId"], accepted[1].0.as_str());
    assert_ne!(accepted[0].0, accepted[1].0);

    client
        .peer
        .notify(methods::SESSION_CANCEL, &json!({ "sessionId": session_id }));
    client
        .until_logged(&root, &session_id, "its end", |e| {
            e["type"] == "session_ended"
        })
        .await;
    client.close();
    daemon.stop();
    let _ = std::fs::remove_dir_all(&root);
}
