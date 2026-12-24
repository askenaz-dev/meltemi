// SPDX-License-Identifier: Apache-2.0

//! End-to-end tests of the conversation in the contract
//! (conversacion-que-continua, group 2): every session is one stretch of a
//! conversation, the chains that already exist are conversations without
//! migrating anything, and the verbs that list, read, follow and direct take a
//! conversation by the id of any of its stretches.
//!
//! An ephemeral daemon and the scripted agent, against temporary fixtures.

mod conversacion_support;

use std::path::Path;

use serde_json::{Value, json};

use conversacion_support::{Client, Daemon, fixture, mock_command, of_type};
use meltemi_proto::methods;

/// Starts a session, waits for its one turn and answers its id.
async fn first_stretch(client: &Client, root: &Path, instruction: &str) -> String {
    let started = client
        .ok(
            methods::SESSION_START,
            json!({ "projectRoot": root, "instruction": instruction }),
        )
        .await;
    assert_eq!(started["status"], "completed", "{started:#}");
    started["sessionId"].as_str().expect("an id").to_string()
}

/// Directs a conversation by one of its stretches, waits for the turn and
/// answers the whole result.
async fn direct(client: &Client, root: &Path, session_id: &str, instruction: &str) -> Value {
    client
        .ok(
            methods::SESSION_DIRECT,
            json!({ "sessionId": session_id, "instruction": instruction, "projectRoot": root }),
        )
        .await
}

/// The payload of a stretch's `session_started`.
async fn started_as(client: &Client, root: &Path, session_id: &str) -> Value {
    let events = client.log(root, session_id).await;
    of_type(&events, "session_started")[0]["payload"].clone()
}

// Scenario: Tres tramos declaran una conversación
// Scenario: El listado por sesión no cambia
#[tokio::test]
async fn a_conversation_continued_twice_is_three_stretches_of_one_conversation() {
    let root = fixture("three-stretches", &["--load-session"]);
    let daemon = Daemon::spawn("three-stretches").await;
    let client = Client::connect(&daemon.endpoint, "e2e-conv").await;

    let first = first_stretch(&client, &root, "look around").await;
    let second = direct(&client, &root, &first, "and then this").await;
    let second = second["sessionId"]
        .as_str()
        .expect("the second stretch")
        .to_string();
    let third = direct(&client, &root, &second, "and this").await;
    let third = third["sessionId"]
        .as_str()
        .expect("the third stretch")
        .to_string();

    // Each says so when it starts: the same conversation, and it is the first.
    let opening = started_as(&client, &root, &first).await;
    assert_eq!(opening["conversationId"], first.as_str(), "{opening:#}");
    assert!(
        opening["continuity"].is_null(),
        "a first stretch continues none"
    );
    for (stretch, parent) in [(&second, &first), (&third, &second)] {
        let continued = started_as(&client, &root, stretch).await;
        assert_eq!(continued["conversationId"], first.as_str(), "{continued:#}");
        assert_eq!(continued["continuity"], "resumed", "{continued:#}");
        assert_eq!(continued["resumedFrom"], parent.as_str(), "{continued:#}");
    }

    // The listing by session is still one entry per stretch, each naming it.
    let sessions = client.sessions(&root).await;
    assert_eq!(sessions.len(), 3, "{sessions:#?}");
    for session in &sessions {
        assert_eq!(session["conversationId"], first.as_str(), "{session:#}");
    }
    let listed = |id: &str| {
        sessions
            .iter()
            .find(|session| session["sessionId"] == id)
            .expect("listed")
            .clone()
    };
    assert!(listed(&first)["continuity"].is_null());
    assert_eq!(listed(&second)["continuity"], "resumed");
    assert_eq!(listed(&third)["continuity"], "resumed");

    // And the index keeps it: a daemon that reads only the index says the same.
    let index =
        std::fs::read_to_string(daemon.sessions_dir(&root).join("index.jsonl")).expect("the index");
    let noted = index
        .lines()
        .filter(|line| line.contains(&format!("\"sessionId\":\"{third}\"")))
        .filter(|line| line.contains(&format!("\"conversationId\":\"{first}\"")))
        .count();
    assert!(noted >= 1, "{index}");

    client.close();
    daemon.stop();
    let _ = std::fs::remove_dir_all(&root);
}

// Scenario: Una cadena anterior al cambio es una conversación
#[tokio::test]
async fn a_chain_written_before_conversations_is_one_and_continues_as_one() {
    let root = fixture("old-chain", &["--load-session"]);
    // What a daemon built before conversations left: two sessions linked by
    // `resumedFrom`, naming no conversation, in the index and nowhere else.
    let sessions_dir = meltemid::session_index::sessions_dir(
        &Daemon::data_dir_of("old-chain"),
        &meltemid::paths::project_key(&root),
    );
    std::fs::create_dir_all(&sessions_dir).expect("the sessions folder");
    let command: Value = serde_json::from_str(&format!(
        "[{}]",
        mock_command(&["--load-session"]).replace('\'', "\"")
    ))
    .expect("the command");
    let record = |id: &str, started: &str, ended: &str, parent: Option<&str>| {
        let mut record = json!({
            "sessionId": id, "agentCommand": command, "projectRoot": root, "level": 1,
            "startedAt": started, "endedAt": ended, "finalStatus": "completed",
            "agentSessionId": "agent-of-august", "supportsLoad": true,
        });
        if let Some(parent) = parent {
            record["resumedFrom"] = json!(parent);
        }
        record.to_string()
    };
    std::fs::write(
        sessions_dir.join("index.jsonl"),
        format!(
            "{}\n{}\n",
            record(
                "old-first",
                "2026-08-16T08:36:00Z",
                "2026-08-16T08:40:00Z",
                None
            ),
            record(
                "old-second",
                "2026-08-16T09:00:00Z",
                "2026-08-16T09:05:00Z",
                Some("old-first")
            ),
        ),
    )
    .expect("the index of an earlier daemon");

    let daemon = Daemon::spawn("old-chain").await;
    let client = Client::connect(&daemon.endpoint, "e2e-conv").await;

    // Both belong to the conversation of the first, and nothing was rewritten.
    let before = std::fs::read_to_string(sessions_dir.join("index.jsonl")).expect("the index");
    for id in ["old-first", "old-second"] {
        let session = client.session(&root, id).await;
        assert_eq!(session["conversationId"], "old-first", "{session:#}");
    }
    assert_eq!(
        client.session(&root, "old-second").await["continuity"],
        "resumed"
    );
    assert_eq!(
        std::fs::read_to_string(sessions_dir.join("index.jsonl")).expect("the index"),
        before,
        "listing migrates nothing"
    );

    // Continuing it, by the id of its FIRST stretch, opens a third stretch of
    // that same conversation after the second.
    let continued = direct(&client, &root, "old-first", "carry on").await;
    assert_eq!(continued["disposition"], "resumed", "{continued:#}");
    let third = continued["sessionId"].as_str().expect("the new stretch");
    let opening = started_as(&client, &root, third).await;
    assert_eq!(opening["conversationId"], "old-first", "{opening:#}");

    client.close();
    daemon.stop();
    let _ = std::fs::remove_dir_all(&root);
}
