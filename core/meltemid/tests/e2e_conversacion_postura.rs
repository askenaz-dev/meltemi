// SPDX-License-Identifier: Apache-2.0

//! End-to-end tests of the posture a new stretch keeps (conversacion-que-
//! continua design D8): the servers the project declares, a restore point, and
//! the model and the effort the agent last confirmed — asked of the agent
//! again when its session is loaded, never left to what it remembers.
//!
//! The scripted agent starts every process on its own default model, like a
//! CLI that loads a session and forgets the model it ran with. An ephemeral
//! daemon, temporary fixtures, no real agent and no network.

mod conversacion_support;

use std::path::Path;

use serde_json::{Value, json};

use conversacion_support::{
    Client, Daemon, configure, fixture, git, of_type, position, with_history,
};
use meltemi_proto::methods;

/// Directs a conversation by one of its stretches, waits for the turn and
/// answers the log of the new stretch.
async fn continued(client: &Client, root: &Path, session_id: &str) -> (Value, Vec<Value>) {
    let answer = client
        .ok(
            methods::SESSION_DIRECT,
            json!({ "sessionId": session_id, "instruction": "carry on", "projectRoot": root }),
        )
        .await;
    let stretch = answer["sessionId"]
        .as_str()
        .expect("the new stretch")
        .to_string();
    let events = client.log(root, &stretch).await;
    (answer, events)
}

/// The model the agent announced when its session opened or loaded: where its
/// process started, before anything was asked of it.
fn announced_at_open(events: &[Value]) -> String {
    let first = of_type(events, "config_options_announced")
        .into_iter()
        .next()
        .expect("the agent announced its options");
    first["payload"]["options"]
        .as_array()
        .expect("options")
        .iter()
        .find(|option| option["category"] == "model")
        .expect("a model option")["currentValue"]
        .as_str()
        .expect("its value")
        .to_string()
}

/// Asserts that the stretch asked its agent for `model` and `effort` after
/// its session was open and before its first prompt, and says so when it
/// starts.
fn assert_levers_sent_on_load(events: &[Value], model: Value, effort: Value) {
    let opening = &of_type(events, "session_started")[0]["payload"];
    assert_eq!(
        opening["model"], model,
        "it says what it starts with: {opening:#}"
    );
    assert_eq!(opening["effort"], effort, "{opening:#}");
    let opened = position(events, |e| e["type"] == "agent_session_opened").expect("it opened");
    let applied = position(events, |e| e["type"] == "levers_applied")
        .unwrap_or_else(|| panic!("the levers were sent and confirmed: {events:#?}"));
    let prompt = position(events, |e| e["type"] == "prompt_sent").expect("a prompt went out");
    assert!(opened < applied && applied < prompt, "{events:#?}");
    assert_eq!(events[applied]["payload"]["model"], model, "{events:#?}");
    assert_eq!(events[applied]["payload"]["effort"], effort, "{events:#?}");
}

// Scenario: El modelo cambiado en vivo rige al retomar
#[tokio::test]
async fn a_model_changed_with_the_session_open_governs_the_next_stretch() {
    let root = fixture("posture-live", &["--config-options", "--load-session"]);
    let daemon = Daemon::spawn("posture-live").await;
    let client = Client::connect(&daemon.endpoint, "e2e-conv").await;

    // A conversation that chose nothing when it was opened.
    let started = client
        .ok(
            methods::SESSION_START,
            json!({ "projectRoot": root, "instruction": "look around", "detach": true }),
        )
        .await;
    let first = started["sessionId"].as_str().expect("an id").to_string();
    client
        .until_state(&root, &first, "waiting_instruction")
        .await;
    // The person changes the model with the session open, and the agent
    // confirms it.
    let changed = client
        .ok(
            methods::SESSION_SET_CONFIG_OPTION,
            json!({ "sessionId": first, "optionId": "model", "value": "slow" }),
        )
        .await;
    assert!(changed["options"].is_array(), "{changed:#}");
    client
        .peer
        .notify(methods::SESSION_CANCEL, &json!({ "sessionId": first }));
    client.until_paused(&root, &first).await;

    let (answer, events) = continued(&client, &root, &first).await;
    assert_eq!(answer["disposition"], "resumed", "{answer:#}");
    // The agent's new process starts on its own default: it did not remember.
    assert_eq!(announced_at_open(&events), "fast");
    // So the stretch asks for the model the conversation had, and says it. The
    // effort nobody ever chose is not asked for.
    assert_levers_sent_on_load(&events, json!("slow"), Value::Null);
    let stretch = answer["sessionId"].as_str().expect("the stretch");
    assert_eq!(client.session(&root, stretch).await["model"], "slow");
    assert_eq!(client.conversation(&root, &first).await["model"], "slow");

    client.close();
    daemon.stop();
    let _ = std::fs::remove_dir_all(&root);
}

#[tokio::test]
async fn the_model_and_the_effort_are_sent_on_the_load_after_a_turn_that_failed() {
    let root = fixture("posture-failed", &["--config-options", "--load-session"]);
    let daemon = Daemon::spawn("posture-failed").await;
    let client = Client::connect(&daemon.endpoint, "e2e-conv").await;

    // Opened with a model and an effort; its first turn ends in an error.
    client
        .call(
            methods::SESSION_START,
            json!({
                "projectRoot": root, "instruction": "FAIL_TURN: the provider gave up",
                "model": "slow", "effort": "true"
            }),
        )
        .await
        .expect_err("the turn fails");
    let sessions = client.sessions(&root).await;
    let first = sessions[0]["sessionId"]
        .as_str()
        .expect("an id")
        .to_string();
    let opening = client.log(&root, &first).await;
    assert_eq!(
        of_type(&opening, "levers_applied")[0]["payload"],
        json!({ "model": "slow", "effort": "true" }),
        "the agent had confirmed both: {opening:#?}"
    );

    let (answer, events) = continued(&client, &root, &first).await;
    assert_eq!(answer["disposition"], "resumed", "{answer:#}");
    assert_eq!(answer["status"], "completed", "{answer:#}");
    // The session is loaded by a process that starts on its default model...
    assert_eq!(announced_at_open(&events), "fast");
    // ...and both are sent again, explicitly, before any prompt.
    assert_levers_sent_on_load(&events, json!("slow"), json!("true"));

    client.close();
    daemon.stop();
    let _ = std::fs::remove_dir_all(&root);
}

#[tokio::test]
async fn a_conversation_that_never_chose_a_model_is_not_pinned_to_one() {
    let root = fixture("posture-none", &["--config-options", "--load-session"]);
    let daemon = Daemon::spawn("posture-none").await;
    let client = Client::connect(&daemon.endpoint, "e2e-conv").await;
    let started = client
        .ok(
            methods::SESSION_START,
            json!({ "projectRoot": root, "instruction": "look around" }),
        )
        .await;
    let first = started["sessionId"].as_str().expect("an id").to_string();

    let (_, events) = continued(&client, &root, &first).await;
    let opening = &of_type(&events, "session_started")[0]["payload"];
    assert!(
        opening["model"].is_null() && opening["effort"].is_null(),
        "{opening:#}"
    );
    assert!(
        of_type(&events, "levers_applied").is_empty(),
        "the agent's own default is the agent's to keep: {events:#?}"
    );

    client.close();
    daemon.stop();
    let _ = std::fs::remove_dir_all(&root);
}

#[tokio::test]
async fn a_start_that_failed_is_tried_again_with_what_it_had_asked_for() {
    let refuse =
        std::env::temp_dir().join(format!("meltemi-e2e-conv-posture-{}", std::process::id()));
    std::fs::write(&refuse, "refuse").expect("the marker");
    let root = fixture(
        "posture-retry",
        &[
            "--config-options",
            "--load-session",
            "--refuse-open-if",
            &refuse.display().to_string(),
        ],
    );
    let daemon = Daemon::spawn("posture-retry").await;
    let client = Client::connect(&daemon.endpoint, "e2e-conv").await;
    client
        .call(
            methods::SESSION_START,
            json!({ "projectRoot": root, "instruction": "look around", "model": "slow" }),
        )
        .await
        .expect_err("the agent refuses to open a session");
    let sessions = client.sessions(&root).await;
    let first = sessions[0]["sessionId"]
        .as_str()
        .expect("an id")
        .to_string();
    let failed = client.log(&root, &first).await;
    // The agent never got to confirm the model, and the record still says
    // what the session was started with.
    assert!(of_type(&failed, "levers_applied").is_empty(), "{failed:#?}");
    assert_eq!(
        of_type(&failed, "session_started")[0]["payload"]["model"],
        "slow"
    );

    std::fs::remove_file(&refuse).expect("the marker goes");
    let (answer, events) = continued(&client, &root, &first).await;
    assert_eq!(answer["disposition"], "retried", "{answer:#}");
    assert_levers_sent_on_load(&events, json!("slow"), Value::Null);

    client.close();
    daemon.stop();
    let _ = std::fs::remove_dir_all(&root);
}

// Scenario: El tramo retomado recibe los servidores MCP declarados
#[tokio::test]
async fn the_resumed_stretch_is_given_the_servers_the_project_declares() {
    let root = fixture("posture-mcp", &["--mcp", "--load-session"]);
    configure(
        &root,
        "[[mcp.servers]]\nname = \"web\"\nurl = \"https://example.invalid/mcp\"",
    );
    let daemon = Daemon::spawn("posture-mcp").await;
    let client = Client::connect(&daemon.endpoint, "e2e-conv").await;
    let started = client
        .ok(
            methods::SESSION_START,
            json!({ "projectRoot": root, "instruction": "look around" }),
        )
        .await;
    let first = started["sessionId"].as_str().expect("an id").to_string();
    let opening = client.log(&root, &first).await;
    assert_eq!(
        of_type(&opening, "mcp_injected")[0]["payload"]["servers"],
        json!(["web"]),
        "the first stretch got it: {opening:#?}"
    );

    let (answer, events) = continued(&client, &root, &first).await;
    assert_eq!(answer["disposition"], "resumed", "{answer:#}");
    let injected = of_type(&events, "mcp_injected");
    assert_eq!(injected.len(), 1, "{events:#?}");
    assert_eq!(injected[0]["payload"]["servers"], json!(["web"]));
    // Delivered when the session is loaded, before any prompt.
    let at = position(&events, |e| e["type"] == "mcp_injected").unwrap();
    let prompt = position(&events, |e| e["type"] == "prompt_sent").expect("a prompt");
    assert!(at < prompt, "{events:#?}");

    client.close();
    daemon.stop();
    let _ = std::fs::remove_dir_all(&root);
}

// Scenario: Retomar toma un punto de restauración
#[tokio::test]
async fn resuming_in_a_repository_with_history_takes_a_restore_point() {
    let root = fixture("posture-checkpoint", &["--load-session"]);
    with_history(&root);
    let daemon = Daemon::spawn("posture-checkpoint").await;
    let client = Client::connect(&daemon.endpoint, "e2e-conv").await;
    let started = client
        .ok(
            methods::SESSION_START,
            json!({ "projectRoot": root, "instruction": "look around" }),
        )
        .await;
    let first = started["sessionId"].as_str().expect("an id").to_string();
    let first_ref = started["checkpointRef"]
        .as_str()
        .expect("its restore point")
        .to_string();
    let head = git(&root, &["rev-parse", "HEAD"]);

    let (answer, events) = continued(&client, &root, &first).await;
    let stretch = answer["sessionId"].as_str().expect("the new stretch");
    let taken = of_type(&events, "checkpoint_created");
    assert_eq!(taken.len(), 1, "the new stretch has its own: {events:#?}");
    let git_ref = taken[0]["payload"]["gitRef"].as_str().expect("a ref");
    assert_eq!(
        git_ref,
        format!("refs/meltemi/checkpoints/free/{stretch}-mock-agent"),
        "{events:#?}"
    );
    assert_ne!(
        git_ref, first_ref,
        "not the one the conversation was opened with"
    );
    // It is a real commit, taken before the stretch's first prompt, and it
    // moved nothing of the person's.
    assert!(!git(&root, &["rev-parse", git_ref]).is_empty());
    let at = position(&events, |e| e["type"] == "checkpoint_created").unwrap();
    let prompt = position(&events, |e| e["type"] == "prompt_sent").expect("a prompt");
    assert!(at < prompt, "{events:#?}");
    assert_eq!(git(&root, &["rev-parse", "HEAD"]), head);

    client.close();
    daemon.stop();
    let _ = std::fs::remove_dir_all(&root);
}
