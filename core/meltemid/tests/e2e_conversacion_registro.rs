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
