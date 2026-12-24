// SPDX-License-Identifier: Apache-2.0

//! End-to-end tests of why a stretch ended (conversacion-que-continua design
//! D3): what `session_ended` records when the cap of waiting sessions closes
//! the oldest one, when a person stops a session, and when the daemon is shut
//! down.
//!
//! An ephemeral daemon and the scripted agent, against temporary fixtures.
//!
//! Each of the three has a reason of its own. Before, all three recorded
//! `completed`, the word a session that ran out of work leaves: design D3 read
//! that in the code, and the first version of these tests ran it and pinned it.

mod conversacion_support;

use std::path::Path;

use serde_json::{Value, json};

use conversacion_support::{Client, Daemon, fixture, of_type, read_log};
use meltemi_proto::methods;

/// What `session_ended` records when the cap closes the oldest wait.
const REASON_OF_THE_CAP: &str = "idle_cap";
/// What it records when a person stops a session.
const REASON_OF_A_PERSON: &str = "user";
/// What it records when the daemon is shut down.
const REASON_OF_A_SHUTDOWN: &str = "daemon_stopped";

/// Appends a section to the fixture's configuration.
fn configure(root: &Path, section: &str) {
    let config = root.join(".meltemi").join("config.toml");
    let existing = std::fs::read_to_string(&config).expect("the fixture's configuration");
    std::fs::write(&config, format!("{existing}\n{section}\n")).expect("configuration written");
}

/// Starts a session whose person is staying, and waits until it has run its
/// turn and waits for the next instruction.
async fn parked(client: &Client, root: &Path, instruction: &str) -> String {
    let started = client
        .ok(
            methods::SESSION_START,
            json!({ "projectRoot": root, "instruction": instruction, "detach": true }),
        )
        .await;
    let session_id = started["sessionId"].as_str().expect("an id").to_string();
    client
        .until_state(root, &session_id, "waiting_instruction")
        .await;
    session_id
}

/// The reason of the one `session_ended` of a log.
fn ended_with(events: &[Value]) -> String {
    let ended = of_type(events, "session_ended");
    assert_eq!(ended.len(), 1, "a session ends once: {events:#?}");
    ended[0]["payload"]["reason"]
        .as_str()
        .expect("a reason")
        .to_string()
}

// Scenario: El tope de esperas tiene su propio motivo
#[tokio::test]
async fn the_cap_of_waiting_sessions_closes_the_oldest_and_records_why() {
    let root = fixture("pause-cap", &[]);
    configure(&root, "[sessions]\nmax-idle = 1");
    let daemon = Daemon::spawn("pause-cap").await;
    let client = Client::connect(&daemon.endpoint, "e2e-conv").await;

    let oldest = parked(&client, &root, "first conversation").await;
    // A second session comes to wait: one more than the cap allows.
    let newest = parked(&client, &root, "second conversation").await;

    let events = client
        .until_logged(&root, &oldest, "its end", |e| e["type"] == "session_ended")
        .await;
    assert_eq!(ended_with(&events), REASON_OF_THE_CAP);
    assert_ne!(
        REASON_OF_THE_CAP, REASON_OF_A_PERSON,
        "the cap is not a person's gesture"
    );
    assert!(
        of_type(&events, "error").is_empty(),
        "giving way to the cap is not a failure: {events:#?}"
    );
    // The one that arrived last is the one that stays.
    assert_eq!(
        client.session(&root, &newest).await["state"],
        "waiting_instruction"
    );

    client
        .peer
        .notify(methods::SESSION_CANCEL, &json!({ "sessionId": newest }));
    client
        .until_logged(&root, &newest, "its end", |e| e["type"] == "session_ended")
        .await;
    client.close();
    daemon.stop();
    let _ = std::fs::remove_dir_all(&root);
}

// Scenario: Pausar a mano no es un fallo
#[tokio::test]
async fn a_person_stopping_a_waiting_session_records_why() {
    let root = fixture("pause-user", &[]);
    let daemon = Daemon::spawn("pause-user").await;
    let client = Client::connect(&daemon.endpoint, "e2e-conv").await;

    let session_id = parked(&client, &root, "look around").await;
    client
        .peer
        .notify(methods::SESSION_CANCEL, &json!({ "sessionId": session_id }));
    let events = client
        .until_logged(&root, &session_id, "its end", |e| {
            e["type"] == "session_ended"
        })
        .await;
    assert_eq!(ended_with(&events), REASON_OF_A_PERSON);
    assert!(of_type(&events, "error").is_empty(), "{events:#?}");
    // The turn it had run stays what it was: stopping the wait cancels no turn.
    assert_eq!(
        of_type(&events, "turn_completed")[0]["payload"]["stopReason"],
        "completed",
        "{events:#?}"
    );

    client.close();
    daemon.stop();
    let _ = std::fs::remove_dir_all(&root);
}

#[tokio::test]
async fn shutting_the_daemon_down_records_why_its_sessions_ended() {
    let root = fixture("pause-shutdown", &[]);
    let daemon = Daemon::spawn("pause-shutdown").await;
    let client = Client::connect(&daemon.endpoint, "e2e-conv").await;

    let session_id = parked(&client, &root, "look around").await;
    // The ordered shutdown: every session is told to go, and waited for.
    client.ok(methods::SHUTDOWN, json!({})).await;

    // The daemon is gone; its log is read where it left it.
    let events = read_log(
        &daemon
            .sessions_dir(&root)
            .join(format!("{session_id}.jsonl")),
    );
    assert_eq!(ended_with(&events), REASON_OF_A_SHUTDOWN);
    assert!(of_type(&events, "error").is_empty(), "{events:#?}");

    client.close();
    let _ = std::fs::remove_dir_all(&root);
}

#[tokio::test]
async fn a_person_stopping_a_turn_in_flight_records_who_and_how_the_turn_ended() {
    let root = fixture(
        "pause-user-turn",
        &["--turn-delay-ms", "800", "--honor-cancel"],
    );
    let daemon = Daemon::spawn("pause-user-turn").await;
    let client = Client::connect(&daemon.endpoint, "e2e-conv").await;

    let started = client
        .ok(
            methods::SESSION_START,
            json!({ "projectRoot": root, "instruction": "look around", "detach": true }),
        )
        .await;
    let session_id = started["sessionId"].as_str().expect("an id").to_string();
    client
        .until_logged(&root, &session_id, "its prompt", |e| {
            e["type"] == "prompt_sent"
        })
        .await;
    client
        .peer
        .notify(methods::SESSION_CANCEL, &json!({ "sessionId": session_id }));
    let events = client
        .until_logged(&root, &session_id, "its end", |e| {
            e["type"] == "session_ended"
        })
        .await;
    // Who stopped the session, and what became of the turn, are two facts.
    assert_eq!(ended_with(&events), REASON_OF_A_PERSON);
    assert_eq!(
        of_type(&events, "turn_completed")[0]["payload"]["stopReason"],
        "cancelled",
        "{events:#?}"
    );
    assert!(of_type(&events, "error").is_empty(), "{events:#?}");

    client.close();
    daemon.stop();
    let _ = std::fs::remove_dir_all(&root);
}

#[tokio::test]
async fn a_session_nobody_stopped_still_ends_as_it_did() {
    // The one turn that was asked for, by a caller that is not staying.
    let root = fixture("pause-none", &[]);
    let daemon = Daemon::spawn("pause-none").await;
    let client = Client::connect(&daemon.endpoint, "e2e-conv").await;
    let started = client
        .ok(
            methods::SESSION_START,
            json!({ "projectRoot": root, "instruction": "look around" }),
        )
        .await;
    let events = client
        .log(&root, started["sessionId"].as_str().expect("an id"))
        .await;
    assert_eq!(ended_with(&events), "idle_disabled");
    client.close();
    daemon.stop();
    let _ = std::fs::remove_dir_all(&root);
}
