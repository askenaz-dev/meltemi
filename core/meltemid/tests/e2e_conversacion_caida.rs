// SPDX-License-Identifier: Apache-2.0

//! End-to-end tests of a daemon that ends without closing anything
//! (conversacion-que-continua): the real `meltemid`, as a process of its own,
//! is killed with a session open and started again over the same state.
//!
//! The daemon listens at an endpoint of this test alone and keeps its state in
//! a folder no earlier run used. The agent is the scripted one.

mod conversacion_support;

use serde_json::json;

use conversacion_support::{Client, DaemonProcess, fixture, said};
use meltemi_proto::methods;

const MELTEMID: &str = env!("CARGO_BIN_EXE_meltemid");

// Scenario: Una caída del daemon deja la conversación retomable
#[tokio::test]
async fn a_daemon_killed_with_a_session_open_leaves_it_resumable() {
    let root = fixture("crash", &["--load-session", "--echo-load"]);
    let mut first = DaemonProcess::spawn(MELTEMID, "crash-1", "crash").await;
    let client = Client::connect(&first.endpoint, "e2e-conv").await;

    // A session whose person is staying: it runs its turn and waits.
    let started = client
        .ok(
            methods::SESSION_START,
            json!({ "projectRoot": root, "instruction": "look around", "detach": true }),
        )
        .await;
    let session_id = started["sessionId"].as_str().expect("an id").to_string();
    client
        .until_state(&root, &session_id, "waiting_instruction")
        .await;

    // The daemon ends at once. Nothing is closed: no end in the log, no
    // closing record in the index.
    first.kill();
    client.close();

    let second = DaemonProcess::spawn(MELTEMID, "crash-2", "crash").await;
    let client = Client::connect(&second.endpoint, "e2e-conv").await;
    let session = client.session(&root, &session_id).await;
    assert_eq!(session["state"], "interrupted", "{session:#}");
    assert_eq!(
        session["resumable"], true,
        "what a load needs was on record before the daemon died: {session:#}"
    );
    let events = client.log(&root, &session_id).await;
    assert!(
        events.iter().all(|event| event["type"] != "session_ended"),
        "the daemon closed nothing: {events:#?}"
    );

    // The conversation is listed paused, not ended, and an instruction will
    // resume it. No turn was in flight when the daemon died: nothing was lost,
    // so it is not a failure.
    let entry = client.conversation(&root, &session_id).await;
    assert_eq!(entry["state"], "paused", "{entry:#}");
    assert_eq!(entry["pause"]["reason"], "daemon_crashed", "{entry:#}");
    assert_eq!(entry["pause"]["failed"], false, "{entry:#}");
    assert_eq!(entry["pause"]["continuation"], "resume", "{entry:#}");
    assert_eq!(
        entry["pause"]["since"],
        events.last().expect("an event")["ts"],
        "it paused when it was last heard of: {entry:#}"
    );

    let resumed = client
        .ok(
            methods::SESSION_DIRECT,
            json!({ "sessionId": session_id, "instruction": "carry on", "projectRoot": root }),
        )
        .await;
    assert_eq!(resumed["disposition"], "resumed", "{resumed:#}");
    assert_eq!(resumed["status"], "completed", "{resumed:#}");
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
    drop(second);
    let _ = std::fs::remove_dir_all(&root);
}

#[tokio::test]
async fn a_daemon_killed_in_the_middle_of_a_turn_leaves_a_pause_that_is_a_failure() {
    // The turn stays open long enough to be the one the daemon dies in.
    let root = fixture(
        "crash-turn",
        &["--load-session", "--turn-delay-ms", "30000"],
    );
    let mut first = DaemonProcess::spawn(MELTEMID, "crash-turn-1", "crash-turn").await;
    let client = Client::connect(&first.endpoint, "e2e-conv").await;
    let started = client
        .ok(
            methods::SESSION_START,
            json!({ "projectRoot": root, "instruction": "a long turn", "detach": true }),
        )
        .await;
    let session_id = started["sessionId"].as_str().expect("an id").to_string();
    client
        .until_logged(&root, &session_id, "its prompt", |e| {
            e["type"] == "prompt_sent"
        })
        .await;
    // A second instruction waits behind the turn: accepted, not sent.
    client
        .ok(
            methods::SESSION_DIRECT,
            json!({ "sessionId": session_id, "instruction": "and then this", "projectRoot": root }),
        )
        .await;
    first.kill();
    client.close();

    let second = DaemonProcess::spawn(MELTEMID, "crash-turn-2", "crash-turn").await;
    let client = Client::connect(&second.endpoint, "e2e-conv").await;
    let entry = client.conversation(&root, &session_id).await;
    assert_eq!(entry["state"], "paused", "{entry:#}");
    assert_eq!(entry["pause"]["reason"], "daemon_crashed", "{entry:#}");
    assert_eq!(
        entry["pause"]["failed"], true,
        "the turn in flight was lost, and that is said: {entry:#}"
    );
    assert_eq!(entry["pause"]["continuation"], "resume", "{entry:#}");
    assert_eq!(
        entry["pause"]["unsent"], 1,
        "what was accepted and never sent is counted: {entry:#}"
    );

    client.close();
    drop(second);
    let _ = std::fs::remove_dir_all(&root);
}

#[tokio::test]
async fn the_model_and_the_effort_are_sent_on_the_load_after_the_daemon_was_killed() {
    // Measured with a real CLI: a session whose process was killed in the
    // middle of a turn loads again and remembers the instruction, and comes
    // back on the CLI's own default model. The scripted agent does the same:
    // every process of it starts on `fast`, with thinking off.
    let root = fixture("crash-levers", &["--load-session", "--config-options"]);
    let mut first = DaemonProcess::spawn(MELTEMID, "crash-levers-1", "crash-levers").await;
    let client = Client::connect(&first.endpoint, "e2e-conv").await;
    let started = client
        .ok(
            methods::SESSION_START,
            json!({
                "projectRoot": root, "instruction": "HOLD_TURN_MS: 30000", "detach": true,
                "model": "slow", "effort": "true"
            }),
        )
        .await;
    let session_id = started["sessionId"].as_str().expect("an id").to_string();
    let opening = client
        .until_logged(&root, &session_id, "its prompt", |e| {
            e["type"] == "prompt_sent"
        })
        .await;
    assert!(
        opening.iter().any(|e| e["type"] == "levers_applied"
            && e["payload"] == json!({ "model": "slow", "effort": "true" })),
        "the agent had confirmed both: {opening:#?}"
    );
    // Killed in the middle of the turn: nothing closes the stretch.
    first.kill();
    client.close();

    let second = DaemonProcess::spawn(MELTEMID, "crash-levers-2", "crash-levers").await;
    let client = Client::connect(&second.endpoint, "e2e-conv").await;
    let entry = client.conversation(&root, &session_id).await;
    assert_eq!(entry["pause"]["reason"], "daemon_crashed", "{entry:#}");
    assert_eq!(entry["pause"]["failed"], true, "{entry:#}");
    let resumed = client
        .ok(
            methods::SESSION_DIRECT,
            json!({ "sessionId": session_id, "instruction": "carry on", "projectRoot": root }),
        )
        .await;
    assert_eq!(resumed["disposition"], "resumed", "{resumed:#}");
    assert_eq!(resumed["status"], "completed", "{resumed:#}");
    let events = client
        .log(
            &root,
            resumed["sessionId"].as_str().expect("the new stretch"),
        )
        .await;
    let at = |kind: &str| {
        events
            .iter()
            .position(|e| e["type"] == kind)
            .unwrap_or_else(|| panic!("no `{kind}` in {events:#?}"))
    };
    // The process that loads the session starts on the agent's default...
    let announced = &events[at("config_options_announced")]["payload"]["options"];
    let model = announced
        .as_array()
        .expect("options")
        .iter()
        .find(|option| option["category"] == "model")
        .expect("a model option");
    assert_eq!(
        model["currentValue"], "fast",
        "it did not remember: {announced:#}"
    );
    // ...so the stretch says what it starts with, and sends both again after
    // the load and before its first prompt.
    let starts = &events[at("session_started")]["payload"];
    assert_eq!(starts["model"], "slow", "{starts:#}");
    assert_eq!(starts["effort"], "true", "{starts:#}");
    assert_eq!(
        events[at("levers_applied")]["payload"],
        json!({ "model": "slow", "effort": "true" }),
        "{events:#?}"
    );
    assert!(
        at("agent_session_opened") < at("levers_applied")
            && at("levers_applied") < at("prompt_sent"),
        "{events:#?}"
    );

    client.close();
    drop(second);
    let _ = std::fs::remove_dir_all(&root);
}
