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
