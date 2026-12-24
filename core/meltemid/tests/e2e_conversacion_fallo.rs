// SPDX-License-Identifier: Apache-2.0

//! End-to-end tests of the cause of a failure (conversacion-que-continua
//! design D7): the `error` event of a session says in which phase its agent
//! failed and carries the cause as the agent gave it.
//!
//! One test per phase, with the scripted agent failing on request: the process
//! that cannot be launched, the handshake, the opening of the session, a turn
//! and the process ending in the middle of one. An ephemeral daemon, temporary
//! fixtures, no real agent and no network.

mod conversacion_support;

use serde_json::{Value, json};

use conversacion_support::{
    Client, Daemon, fixture, fixture_with_profile, fresh_root, of_type, write_config,
};
use meltemi_proto::methods;

/// Starts a session that is expected to fail, and answers the `error` event
/// of its log with the whole log.
async fn failed(tag: &str, root: &std::path::Path, instruction: &str) -> (Value, Vec<Value>) {
    let daemon = Daemon::spawn(tag).await;
    let client = Client::connect(&daemon.endpoint, "e2e-conv").await;
    let refused = client
        .call(
            methods::SESSION_START,
            json!({ "projectRoot": root, "instruction": instruction }),
        )
        .await
        .expect_err("the session fails");
    assert_eq!(
        refused.code, 2002,
        "the agent's session failed: {refused:?}"
    );
    let sessions = client.sessions(root).await;
    assert_eq!(sessions.len(), 1, "{sessions:#?}");
    let events = client
        .log(root, sessions[0]["sessionId"].as_str().expect("an id"))
        .await;
    let errors = of_type(&events, "error");
    assert_eq!(errors.len(), 1, "one failure, said once: {events:#?}");
    let error = errors[0]["payload"].clone();
    // What a reader built before the phase existed goes by is still there.
    assert_eq!(error["kind"], "agent_session_failed");
    assert!(error["detail"].as_str().is_some_and(|d| !d.is_empty()));
    client.close();
    daemon.stop();
    (error, events)
}

#[tokio::test]
async fn an_agent_that_cannot_be_launched_fails_at_launch() {
    let root = fresh_root("fail-launch");
    write_config(
        &root,
        "[agent]\ncommand = ['/no/such/folder/meltemi-missing-agent']\n",
    );
    let (error, events) = failed("fail-launch", &root, "look around").await;
    assert_eq!(error["phase"], "launch", "{error:#}");
    // Nobody answered, so nobody gave a kind: the daemon says what it saw.
    assert!(error["cause"]["kind"].is_null(), "{error:#}");
    assert!(
        error["cause"]["detail"]
            .as_str()
            .is_some_and(|detail| detail.contains("failed to launch the agent")),
        "{error:#}"
    );
    assert!(of_type(&events, "agent_process").is_empty(), "{events:#?}");
    let _ = std::fs::remove_dir_all(&root);
}

#[tokio::test]
async fn an_agent_that_refuses_the_handshake_fails_at_the_handshake() {
    let root = fixture("fail-handshake", &["--refuse-initialize"]);
    let (error, events) = failed("fail-handshake", &root, "look around").await;
    assert_eq!(error["phase"], "handshake", "{error:#}");
    assert_eq!(error["cause"]["kind"], "handshake_refused", "{error:#}");
    assert!(
        of_type(&events, "agent_session_opened").is_empty(),
        "no session of the agent was opened: {events:#?}"
    );
    let _ = std::fs::remove_dir_all(&root);
}

// Scenario: La causa del adaptador llega entera
#[tokio::test]
async fn a_refusal_to_open_the_session_arrives_whole() {
    let marker =
        std::env::temp_dir().join(format!("meltemi-e2e-conv-cause-{}", std::process::id()));
    std::fs::write(&marker, "refuse").expect("the marker");
    let root = fixture(
        "fail-open",
        &["--refuse-open-if", &marker.display().to_string()],
    );
    let (error, _) = failed("fail-open", &root, "look around").await;
    assert_eq!(error["phase"], "open", "{error:#}");
    // The class, the layer, the detail and the remedy, as they came: nothing
    // reworded, nothing folded into a sentence.
    assert_eq!(
        error["cause"],
        json!({
            "kind": "session_refused",
            "layer": "the scripted agent",
            "detail": "the session was not opened, on request",
            "remedy": "Remove the switch that asks the scripted agent to refuse.",
        }),
        "{error:#}"
    );
    let _ = std::fs::remove_file(&marker);
    let _ = std::fs::remove_dir_all(&root);
}

// Scenario: Un agente sin causa estructurada conserva su mensaje
#[tokio::test]
async fn an_agent_that_gives_only_a_message_keeps_it_as_the_detail() {
    // At the opening of the session, from an agent that words its refusals as
    // a message and nothing else.
    let marker =
        std::env::temp_dir().join(format!("meltemi-e2e-conv-plain-{}", std::process::id()));
    std::fs::write(&marker, "refuse").expect("the marker");
    let root = fixture(
        "fail-plain-open",
        &[
            "--plain-errors",
            "--refuse-open-if",
            &marker.display().to_string(),
        ],
    );
    let (error, _) = failed("fail-plain-open", &root, "look around").await;
    assert_eq!(error["phase"], "open", "{error:#}");
    assert_eq!(
        error["cause"],
        json!({ "detail": "the scripted agent: the session was not opened, on request" }),
        "its message, and no class invented for it: {error:#}"
    );
    let _ = std::fs::remove_file(&marker);
    let _ = std::fs::remove_dir_all(&root);

    // And in a turn.
    let root = fixture("fail-plain-turn", &[]);
    let (error, events) = failed("fail-plain-turn", &root, "FAIL_TURN: the provider gave up").await;
    assert_eq!(error["phase"], "turn", "{error:#}");
    assert!(error["cause"]["kind"].is_null(), "{error:#}");
    assert!(
        error["cause"]["detail"]
            .as_str()
            .is_some_and(|detail| detail.ends_with("the provider gave up")),
        "{error:#}"
    );
    assert_eq!(of_type(&events, "prompt_sent").len(), 1, "{events:#?}");
    let _ = std::fs::remove_dir_all(&root);
}

#[tokio::test]
async fn a_turn_the_agent_refuses_fails_at_the_turn_with_its_cause() {
    let root = fixture("fail-turn", &[]);
    let (error, _) = failed("fail-turn", &root, "REFUSE_TURN: provider_turn_failed").await;
    assert_eq!(error["phase"], "turn", "{error:#}");
    assert_eq!(error["cause"]["kind"], "provider_turn_failed", "{error:#}");
    assert_eq!(
        error["cause"]["detail"], "the turn was refused on request",
        "{error:#}"
    );
    let _ = std::fs::remove_dir_all(&root);
}

// Scenario: El error dice en qué fase ocurrió
#[tokio::test]
async fn a_process_that_ends_in_the_middle_of_a_turn_fails_at_its_exit() {
    let root = fixture("fail-exit", &[]);
    let (error, events) = failed("fail-exit", &root, "EXIT_MID_TURN").await;
    assert_eq!(error["phase"], "exit", "{error:#}");
    assert!(error["cause"]["kind"].is_null(), "{error:#}");
    assert!(
        error["cause"]["detail"]
            .as_str()
            .is_some_and(|detail| detail.contains("the agent process ended before the session did")),
        "{error:#}"
    );
    // The turn was in flight: its prompt went out and the agent had spoken.
    assert_eq!(of_type(&events, "prompt_sent").len(), 1, "{events:#?}");
    assert!(!of_type(&events, "agent_update").is_empty(), "{events:#?}");
    let _ = std::fs::remove_dir_all(&root);
}

#[tokio::test]
async fn no_failure_carries_a_value_of_the_agents_environment() {
    // A profile gives the agent an environment; the agent fails and quotes
    // it; nothing of that environment is in the account of the failure.
    let root = fixture_with_profile(
        "fail-env",
        &["--refuse-initialize", "--leak-marker"],
        &[("MELTEMI_MOCK_MARKER", "work-context-41")],
    );
    let daemon = Daemon::spawn("fail-env").await;
    let client = Client::connect(&daemon.endpoint, "e2e-conv").await;
    let refused = client
        .call(
            methods::SESSION_START,
            json!({ "projectRoot": root, "instruction": "look around", "agent": "work" }),
        )
        .await
        .expect_err("the session fails");
    let sessions = client.sessions(&root).await;
    let events = client
        .log(&root, sessions[0]["sessionId"].as_str().expect("an id"))
        .await;
    let written = serde_json::to_string(&events).expect("the log");
    assert!(
        !written.contains("work-context-41"),
        "no value of the environment is in the log: {written}"
    );
    let error = &of_type(&events, "error")[0]["payload"];
    assert_eq!(error["phase"], "handshake", "{error:#}");
    assert_eq!(
        error["cause"]["detail"], "the handshake was refused on request (launched with [redacted])",
        "the rest of what the agent said is kept: {error:#}"
    );
    // Nor in what the caller is answered.
    assert!(
        !format!("{refused:?}").contains("work-context-41"),
        "{refused:?}"
    );
    client.close();
    daemon.stop();
    let _ = std::fs::remove_dir_all(&root);
}
