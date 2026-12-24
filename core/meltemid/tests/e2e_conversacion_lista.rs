// SPDX-License-Identifier: Apache-2.0

//! End-to-end tests of `conversation/list` (conversacion-que-continua design
//! D2, D3, D5): one entry per conversation, paused — never ended — with the
//! reason of the pause, whether it is a failure, and what an instruction will
//! do to it.
//!
//! One test per reason a conversation can be paused for, with the scripted
//! agent, an ephemeral daemon and temporary fixtures. The daemon that ends
//! without closing anything is in `e2e_conversacion_caida.rs`.

mod conversacion_support;

use std::path::Path;

use serde_json::{Value, json};

use conversacion_support::{Client, Daemon, configure, fixture};
use meltemi_proto::methods;

/// Starts a conversation whose person is staying, and waits until its first
/// turn ended and it waits for the next instruction.
async fn waiting(client: &Client, root: &Path, instruction: &str) -> String {
    let started = client
        .ok(
            methods::SESSION_START,
            json!({ "projectRoot": root, "instruction": instruction, "detach": true }),
        )
        .await;
    let id = started["sessionId"].as_str().expect("an id").to_string();
    client.until_state(root, &id, "waiting_instruction").await;
    id
}

/// Starts a conversation with a caller that waits for its one turn, whatever
/// becomes of it, and answers the id of its only stretch.
async fn one_turn(client: &Client, root: &Path, instruction: &str) -> String {
    let _ = client
        .call(
            methods::SESSION_START,
            json!({ "projectRoot": root, "instruction": instruction }),
        )
        .await;
    let sessions = client.sessions(root).await;
    assert_eq!(sessions.len(), 1, "{sessions:#?}");
    sessions[0]["sessionId"]
        .as_str()
        .expect("an id")
        .to_string()
}

fn pause(entry: &Value) -> &Value {
    assert_eq!(entry["state"], "paused", "{entry:#}");
    assert!(entry["pause"].is_object(), "a pause says why: {entry:#}");
    &entry["pause"]
}

// Scenario: Una conversación de tres tramos es una entrada
// Scenario: El listado por sesión no cambia
#[tokio::test]
async fn a_conversation_of_three_stretches_is_one_entry() {
    let root = fixture("list-three", &["--load-session"]);
    let daemon = Daemon::spawn("list-three").await;
    let client = Client::connect(&daemon.endpoint, "e2e-conv").await;

    let first = one_turn(&client, &root, "look around").await;
    let mut last = first.clone();
    for instruction in ["and then this", "and this"] {
        let continued = client
            .ok(
                methods::SESSION_DIRECT,
                json!({ "sessionId": last, "instruction": instruction, "projectRoot": root }),
            )
            .await;
        last = continued["sessionId"]
            .as_str()
            .expect("a stretch")
            .to_string();
    }
    // Another conversation of the same project, so "one entry" is not "the
    // only entry".
    let other = one_turn_more(&client, &root, "something else").await;

    let list = client
        .ok(methods::CONVERSATION_LIST, json!({ "projectRoot": root }))
        .await;
    let conversations = list["conversations"].as_array().expect("conversations");
    assert_eq!(conversations.len(), 2, "{list:#}");
    let entry = client.conversation(&root, &first).await;
    assert_eq!(entry["conversationId"], first.as_str());
    assert_eq!(entry["stretches"], 3, "{entry:#}");
    assert_eq!(entry["sessionId"], last.as_str(), "its last stretch");
    assert_eq!(entry["title"], "look around", "the name it started with");
    // Its last activity is that of the third stretch.
    let third = client.session(&root, &last).await;
    assert_eq!(entry["lastActivityAt"], third["endedAt"], "{entry:#}");
    assert_eq!(
        entry["startedAt"],
        client.session(&root, &first).await["startedAt"]
    );
    // Any of its stretches names it.
    assert_eq!(client.conversation(&root, &last).await, entry);
    assert_eq!(client.conversation(&root, &other).await["stretches"], 1);

    // The listing by session is unchanged: one entry per stretch.
    assert_eq!(client.sessions(&root).await.len(), 4);

    // The filters of the listing by session, over conversations.
    let paused = client
        .ok(
            methods::CONVERSATION_LIST,
            json!({ "projectRoot": root, "state": "paused", "limit": 1 }),
        )
        .await;
    assert_eq!(paused["conversations"].as_array().unwrap().len(), 1);
    let active = client
        .ok(
            methods::CONVERSATION_LIST,
            json!({ "projectRoot": root, "state": "active" }),
        )
        .await;
    assert!(active["conversations"].as_array().unwrap().is_empty());

    client.close();
    daemon.stop();
    let _ = std::fs::remove_dir_all(&root);
}

/// A second conversation in a project that already has sessions.
async fn one_turn_more(client: &Client, root: &Path, instruction: &str) -> String {
    let started = client
        .ok(
            methods::SESSION_START,
            json!({ "projectRoot": root, "instruction": instruction }),
        )
        .await;
    started["sessionId"].as_str().expect("an id").to_string()
}

// Scenario: Leer una conversación en pausa no lanza nada
#[tokio::test]
async fn a_live_conversation_says_its_state_and_a_paused_one_is_not_launched_by_reading_it() {
    let root = fixture("list-live", &["--load-session"]);
    let daemon = Daemon::spawn("list-live").await;
    let client = Client::connect(&daemon.endpoint, "e2e-conv").await;

    let id = waiting(&client, &root, "look around").await;
    let live = client.conversation(&root, &id).await;
    assert_eq!(live["state"], "waiting_instruction", "{live:#}");
    assert!(live["pause"].is_null(), "a live conversation has no pause");
    assert_eq!(live["pendingPermissions"], 0);

    client
        .peer
        .notify(methods::SESSION_CANCEL, &json!({ "sessionId": id }));
    let paused = client.until_paused(&root, &id).await;
    assert_eq!(pause(&paused)["continuation"], "resume", "{paused:#}");

    // Listing it again and again opens no stretch and launches no process.
    for _ in 0..3 {
        let again = client.conversation(&root, &id).await;
        assert_eq!(again["state"], "paused");
        assert_eq!(again["stretches"], 1);
    }
    let status = client.ok(methods::STATUS, json!({})).await;
    assert!(
        status["sessions"].as_array().unwrap().is_empty(),
        "no session is running: {status:#}"
    );
    assert_eq!(client.sessions(&root).await.len(), 1);

    client.close();
    daemon.stop();
    let _ = std::fs::remove_dir_all(&root);
}

// Scenario: La espera vencida pausa la conversación
#[tokio::test]
async fn a_wait_that_runs_out_pauses_the_conversation() {
    let root = fixture("list-idle", &["--load-session"]);
    configure(&root, "[sessions]\nidle-timeout = 1");
    let daemon = Daemon::spawn("list-idle").await;
    let client = Client::connect(&daemon.endpoint, "e2e-conv").await;

    let id = waiting(&client, &root, "look around").await;
    let entry = client.until_paused(&root, &id).await;
    let pause = pause(&entry);
    assert_eq!(pause["reason"], "idle_timeout", "{entry:#}");
    assert_eq!(pause["failed"], false);
    assert_eq!(pause["continuation"], "resume");
    // Its stretch closed with that reason, and its process is gone.
    let events = client.log(&root, &id).await;
    let ended = events
        .iter()
        .find(|e| e["type"] == "session_ended")
        .expect("its end");
    assert_eq!(ended["payload"]["reason"], "idle_timeout");
    assert_eq!(pause["since"], ended["ts"], "{entry:#}");
    let status = client.ok(methods::STATUS, json!({})).await;
    assert!(
        status["sessions"].as_array().unwrap().is_empty(),
        "{status:#}"
    );

    client.close();
    daemon.stop();
    let _ = std::fs::remove_dir_all(&root);
}

#[tokio::test]
async fn a_conversation_nobody_is_connected_to_pauses_for_that() {
    let root = fixture("list-noclient", &["--load-session"]);
    configure(&root, "[permissions]\nno-client-grace = 1");
    let daemon = Daemon::spawn("list-noclient").await;
    let client = Client::connect(&daemon.endpoint, "e2e-conv").await;
    let id = waiting(&client, &root, "look around").await;
    // Every window goes away, for longer than the grace.
    client.close();
    tokio::time::sleep(std::time::Duration::from_millis(1600)).await;

    let client = Client::connect(&daemon.endpoint, "e2e-conv").await;
    let entry = client.until_paused(&root, &id).await;
    assert_eq!(pause(&entry)["reason"], "no_client", "{entry:#}");
    assert_eq!(pause(&entry)["failed"], false);

    client.close();
    daemon.stop();
    let _ = std::fs::remove_dir_all(&root);
}

// Scenario: El tope de esperas tiene su propio motivo
// Scenario: Pausar a mano no es un fallo
#[tokio::test]
async fn the_cap_and_a_persons_pause_are_two_reasons_and_neither_is_a_failure() {
    let root = fixture("list-cap", &["--load-session"]);
    configure(&root, "[sessions]\nmax-idle = 1");
    let daemon = Daemon::spawn("list-cap").await;
    let client = Client::connect(&daemon.endpoint, "e2e-conv").await;

    let oldest = waiting(&client, &root, "first conversation").await;
    let newest = waiting(&client, &root, "second conversation").await;
    let by_cap = client.until_paused(&root, &oldest).await;
    assert_eq!(pause(&by_cap)["reason"], "idle_cap", "{by_cap:#}");
    assert_eq!(pause(&by_cap)["failed"], false);

    client
        .peer
        .notify(methods::SESSION_CANCEL, &json!({ "sessionId": newest }));
    let by_person = client.until_paused(&root, &newest).await;
    assert_eq!(pause(&by_person)["reason"], "user", "{by_person:#}");
    assert_eq!(pause(&by_person)["failed"], false);
    assert_ne!(pause(&by_cap)["reason"], pause(&by_person)["reason"]);

    client.close();
    daemon.stop();
    let _ = std::fs::remove_dir_all(&root);
}

#[tokio::test]
async fn a_daemon_that_was_shut_down_leaves_its_conversations_paused_for_that() {
    let root = fixture("list-shutdown", &["--load-session"]);
    let daemon = Daemon::spawn_at("list-shutdown-1", "list-shutdown").await;
    let client = Client::connect(&daemon.endpoint, "e2e-conv").await;
    let id = waiting(&client, &root, "look around").await;
    client.ok(methods::SHUTDOWN, json!({})).await;
    client.close();

    // The next daemon, over the same state.
    let daemon = Daemon::spawn_at("list-shutdown-2", "list-shutdown").await;
    let client = Client::connect(&daemon.endpoint, "e2e-conv").await;
    let entry = client.conversation(&root, &id).await;
    let pause = pause(&entry);
    assert_eq!(pause["reason"], "daemon_stopped", "{entry:#}");
    assert_eq!(pause["failed"], false);
    assert_eq!(pause["continuation"], "resume");

    client.close();
    daemon.stop();
    let _ = std::fs::remove_dir_all(&root);
}

#[tokio::test]
async fn the_one_turn_that_was_asked_for_leaves_the_conversation_paused_not_ended() {
    let root = fixture("list-turn", &["--load-session"]);
    let daemon = Daemon::spawn("list-turn").await;
    let client = Client::connect(&daemon.endpoint, "e2e-conv").await;
    let id = one_turn(&client, &root, "look around").await;
    let entry = client.conversation(&root, &id).await;
    let pause = pause(&entry);
    assert_eq!(pause["reason"], "turn_done", "{entry:#}");
    assert_eq!(pause["failed"], false);
    assert_eq!(pause["unsent"], 0);
    assert!(pause["cause"].is_null() && pause["phase"].is_null());
    client.close();
    daemon.stop();
    let _ = std::fs::remove_dir_all(&root);
}

// Scenario: Un arranque fallido es una pausa con fallo
#[tokio::test]
async fn a_start_that_failed_is_a_pause_with_a_failure_its_cause_and_a_retry() {
    let marker = std::env::temp_dir().join(format!("meltemi-e2e-conv-list-{}", std::process::id()));
    std::fs::write(&marker, "refuse").expect("the marker");
    let root = fixture(
        "list-start",
        &[
            "--load-session",
            "--refuse-open-if",
            &marker.display().to_string(),
        ],
    );
    let daemon = Daemon::spawn("list-start").await;
    let client = Client::connect(&daemon.endpoint, "e2e-conv").await;
    let id = one_turn(&client, &root, "look around").await;

    let entry = client.conversation(&root, &id).await;
    let pause = pause(&entry);
    assert_eq!(pause["reason"], "start_failed", "{entry:#}");
    assert_eq!(pause["failed"], true);
    assert_eq!(pause["phase"], "open");
    assert_eq!(pause["cause"]["kind"], "session_refused", "{entry:#}");
    assert_eq!(
        pause["cause"]["detail"],
        "the session was not opened, on request"
    );
    // No stretch opened a session of the agent: an instruction starts again.
    assert_eq!(pause["continuation"], "retry");
    // And the instruction that never left is counted.
    assert_eq!(pause["unsent"], 1);

    client.close();
    daemon.stop();
    let _ = std::fs::remove_file(&marker);
    let _ = std::fs::remove_dir_all(&root);
}

#[tokio::test]
async fn a_turn_that_failed_and_a_process_that_exited_are_failures_that_resume() {
    let root = fixture("list-turn-failed", &["--load-session"]);
    let daemon = Daemon::spawn("list-turn-failed").await;
    let client = Client::connect(&daemon.endpoint, "e2e-conv").await;
    let id = one_turn(&client, &root, "REFUSE_TURN: provider_turn_failed").await;
    let entry = client.conversation(&root, &id).await;
    let failed = pause(&entry);
    assert_eq!(failed["reason"], "turn_failed", "{entry:#}");
    assert_eq!(failed["failed"], true);
    assert_eq!(failed["phase"], "turn");
    assert_eq!(failed["cause"]["kind"], "provider_turn_failed");
    // The agent had opened its session: the conversation is resumed.
    assert_eq!(failed["continuation"], "resume");
    client.close();
    daemon.stop();
    let _ = std::fs::remove_dir_all(&root);

    let root = fixture("list-exited", &["--load-session"]);
    let daemon = Daemon::spawn("list-exited").await;
    let client = Client::connect(&daemon.endpoint, "e2e-conv").await;
    let id = one_turn(&client, &root, "EXIT_MID_TURN").await;
    let entry = client.conversation(&root, &id).await;
    let exited = pause(&entry);
    assert_eq!(exited["reason"], "process_exited", "{entry:#}");
    assert_eq!(exited["failed"], true);
    assert_eq!(exited["phase"], "exit");
    assert_eq!(exited["continuation"], "resume");
    client.close();
    daemon.stop();
    let _ = std::fs::remove_dir_all(&root);
}

#[tokio::test]
async fn a_lever_the_agent_refused_is_a_start_that_failed_and_is_tried_again() {
    let root = fixture("list-lever", &["--load-session", "--config-options"]);
    let daemon = Daemon::spawn("list-lever").await;
    let client = Client::connect(&daemon.endpoint, "e2e-conv").await;
    client
        .call(
            methods::SESSION_START,
            json!({ "projectRoot": root, "instruction": "look around", "model": "no-such-model" }),
        )
        .await
        .expect_err("the agent announces no such model");
    let sessions = client.sessions(&root).await;
    let id = sessions[0]["sessionId"].as_str().expect("an id");
    assert_eq!(
        sessions[0]["resumable"], false,
        "a session that never took a prompt is not one to go back to: {sessions:#?}"
    );
    let entry = client.conversation(&root, id).await;
    let pause = pause(&entry);
    assert_eq!(pause["reason"], "start_failed", "{entry:#}");
    assert_eq!(pause["failed"], true);
    assert_eq!(pause["cause"]["kind"], "lever_refused", "{entry:#}");
    assert_eq!(pause["continuation"], "retry");
    assert_eq!(pause["unsent"], 1);
    client.close();
    daemon.stop();
    let _ = std::fs::remove_dir_all(&root);
}

// Scenario: La entrada en pausa dice qué hará escribir
#[tokio::test]
async fn what_writing_will_do_depends_on_who_opened_it_and_on_whether_the_agent_loads() {
    // A person's conversation whose agent does not load its session.
    let root = fixture("list-noload", &[]);
    let daemon = Daemon::spawn("list-noload").await;
    let client = Client::connect(&daemon.endpoint, "e2e-conv").await;
    let id = one_turn(&client, &root, "look around").await;
    let entry = client.conversation(&root, &id).await;
    assert_eq!(
        pause(&entry)["continuation"],
        "handoff",
        "an agent that does not load is continued with the record, never said to resume: \
         {entry:#}"
    );

    // A session a flow of the method opened, with the same agent: it is
    // continued from its flow.
    let proposed = client
        .ok(
            methods::PROPOSE,
            json!({ "idea": "a flow opens this one", "projectRoot": root }),
        )
        .await;
    assert_eq!(proposed["status"], "completed", "{proposed:#}");
    let flow = client
        .sessions(&root)
        .await
        .into_iter()
        .find(|session| session["sessionId"] != id.as_str())
        .expect("the flow's session");
    let entry = client
        .conversation(&root, flow["sessionId"].as_str().expect("an id"))
        .await;
    assert_eq!(pause(&entry)["continuation"], "none", "{entry:#}");
    client.close();
    daemon.stop();
    let _ = std::fs::remove_dir_all(&root);

    // The same flow with an agent that loads: resumed, as it always was.
    let root = fixture("list-flow-load", &["--load-session"]);
    let daemon = Daemon::spawn("list-flow-load").await;
    let client = Client::connect(&daemon.endpoint, "e2e-conv").await;
    client
        .ok(
            methods::PROPOSE,
            json!({ "idea": "a flow opens this one", "projectRoot": root }),
        )
        .await;
    let sessions = client.sessions(&root).await;
    let entry = client
        .conversation(&root, sessions[0]["sessionId"].as_str().expect("an id"))
        .await;
    assert_eq!(pause(&entry)["continuation"], "resume", "{entry:#}");
    client.close();
    daemon.stop();
    let _ = std::fs::remove_dir_all(&root);
}
