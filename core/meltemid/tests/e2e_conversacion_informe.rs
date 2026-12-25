// SPDX-License-Identifier: Apache-2.0

//! End-to-end tests of the handoff report (conversacion-que-continua design
//! D9): a conversation whose agent cannot load its session is continued in a
//! new session of that agent, told what the record says. The report is read
//! before anything is sent, travels as the person left it or not at all, and
//! what travelled is on the record.
//!
//! The scripted agent announces no session load unless told to. An ephemeral
//! daemon, temporary fixtures, no real agent and no network.

mod conversacion_support;

use std::path::Path;

use serde_json::{Value, json};

use conversacion_support::{Client, Daemon, fixture, of_type};
use meltemi_proto::methods;

/// Opens a conversation, waits for its one turn and answers its id.
async fn opened(client: &Client, root: &Path, instruction: &str) -> String {
    let started = client
        .ok(
            methods::SESSION_START,
            json!({ "projectRoot": root, "instruction": instruction }),
        )
        .await;
    assert_eq!(started["status"], "completed", "{started:#}");
    started["sessionId"].as_str().expect("an id").to_string()
}

/// The daemon's report of a conversation.
async fn report_of(client: &Client, id: &str) -> Value {
    client
        .ok(
            methods::CONVERSATION_HANDOFF_REPORT,
            json!({ "conversationId": id }),
        )
        .await
}

/// Continues a conversation, waits for the turn, and answers the result with
/// the log of the new stretch.
async fn continued(client: &Client, root: &Path, id: &str, extra: Value) -> (Value, Vec<Value>) {
    let mut params = json!({ "sessionId": id, "instruction": "carry on", "projectRoot": root });
    for (key, value) in extra.as_object().expect("an object") {
        params[key] = value.clone();
    }
    let answer = client.ok(methods::SESSION_DIRECT, params).await;
    let events = client
        .log(root, answer["sessionId"].as_str().expect("the stretch"))
        .await;
    (answer, events)
}

/// The text of the one prompt a stretch sent.
fn prompt(events: &[Value]) -> String {
    let sent = of_type(events, "prompt_sent");
    assert_eq!(sent.len(), 1, "{events:#?}");
    sent[0]["payload"]["text"]
        .as_str()
        .expect("a text")
        .to_string()
}

// Scenario: El informe se lee antes de enviar
// Scenario: La entrada en pausa dice qué hará escribir
// Scenario: El informe solo cuenta lo que está en el registro
#[tokio::test]
async fn the_report_is_read_before_anything_is_sent() {
    let root = fixture("report-read", &[]);
    let daemon = Daemon::spawn("report-read").await;
    let client = Client::connect(&daemon.endpoint, "e2e-conv").await;
    let first = opened(&client, &root, "find out why the build is slow").await;

    // The entry says what writing will do, with why and since when it paused.
    let entry = client.conversation(&root, &first).await;
    assert_eq!(entry["pause"]["continuation"], "handoff", "{entry:#}");
    assert_eq!(entry["pause"]["reason"], "turn_done", "{entry:#}");
    assert!(entry["pause"]["since"].is_string(), "{entry:#}");

    let report = report_of(&client, &first).await;
    assert_eq!(report["conversationId"], first.as_str());
    let text = report["report"].as_str().expect("the report");
    assert_eq!(report["lines"], text.lines().count(), "{report:#}");
    assert_eq!(report["omitted"], 0);
    // What the record holds of the conversation, and nothing else: what was
    // asked, the last thing the agent said, and where the record is.
    assert!(text.contains("1. find out why the build is slow"), "{text}");
    assert!(text.contains("Filling in the proposal."), "{text}");
    assert!(
        text.contains(&format!("Conversation {first}: 1 stretch(es)")),
        "{text}"
    );
    assert!(text.contains(&format!("{first}.jsonl")), "{text}");
    assert!(text.contains("It is not your memory"), "{text}");
    // Asking again gives the same: it is composed from the record, not kept.
    assert_eq!(report_of(&client, &first).await, report);

    // Reading it opened no stretch and launched nothing.
    assert_eq!(client.sessions(&root).await.len(), 1);
    assert_eq!(client.conversation(&root, &first).await["state"], "paused");
    let status = client.ok(methods::STATUS, json!({})).await;
    assert!(
        status["sessions"].as_array().unwrap().is_empty(),
        "{status:#}"
    );

    client.close();
    daemon.stop();
    let _ = std::fs::remove_dir_all(&root);
}

// Scenario: Instrucción a un agente que no reanuda continúa con el registro
// Scenario: Continuar con el registro no se llama reanudar
// Scenario: Sin capacidad, honestidad
#[tokio::test]
async fn an_agent_that_does_not_load_is_continued_with_the_report_and_never_said_to_resume() {
    let root = fixture("report-default", &[]);
    let daemon = Daemon::spawn("report-default").await;
    let client = Client::connect(&daemon.endpoint, "e2e-conv").await;
    let first = opened(&client, &root, "find out why the build is slow").await;
    assert_eq!(
        client.session(&root, &first).await["resumable"],
        false,
        "the agent announces no load, and is not offered as one that resumes"
    );
    let expected = report_of(&client, &first).await["report"]
        .as_str()
        .expect("the report")
        .to_string();

    let (answer, events) = continued(&client, &root, &first, json!({})).await;
    assert_eq!(answer["disposition"], "handed_off", "{answer:#}");
    assert_ne!(answer["disposition"], "resumed");
    assert_eq!(answer["status"], "completed", "{answer:#}");
    assert_eq!(answer["conversationId"], first.as_str());
    let stretch = answer["sessionId"].as_str().expect("the new stretch");

    // A new session of the same agent, in the same conversation, and its
    // record says how it continues it.
    let opening = &of_type(&events, "session_started")[0]["payload"];
    assert_eq!(opening["continuity"], "handed_off", "{opening:#}");
    assert_eq!(opening["conversationId"], first.as_str());
    assert_eq!(
        client.session(&root, stretch).await["continuity"],
        "handed_off"
    );
    assert_eq!(
        client.session(&root, stretch).await["agentCommand"],
        client.session(&root, &first).await["agentCommand"]
    );
    // The daemon's report travelled at the head of the first prompt, with the
    // instruction after it, and what travelled is on the record.
    let sent = prompt(&events);
    assert_eq!(sent, format!("{expected}\n\ncarry on"));
    let accepted = &of_type(&events, "instruction_queued")[0]["payload"];
    assert_eq!(accepted["instruction"], "carry on", "what the person wrote");
    assert_eq!(accepted["handoff"], expected.as_str(), "{accepted:#}");

    // The next report tells of both stretches.
    let next = report_of(&client, &first).await;
    let text = next["report"].as_str().expect("the report");
    assert!(text.contains("1. find out why the build is slow"), "{text}");
    assert!(text.contains("2. carry on"), "{text}");
    assert!(text.contains("2 stretch(es)"), "{text}");

    client.close();
    daemon.stop();
    let _ = std::fs::remove_dir_all(&root);
}

// Scenario: El informe editado es el que viaja
// Scenario: Sin informe también se continúa
#[tokio::test]
async fn the_report_travels_as_the_person_left_it_or_not_at_all() {
    let root = fixture("report-edited", &[]);
    let daemon = Daemon::spawn("report-edited").await;
    let client = Client::connect(&daemon.endpoint, "e2e-conv").await;
    let first = opened(&client, &root, "find out why the build is slow").await;
    let composed = report_of(&client, &first).await["report"]
        .as_str()
        .expect("the report")
        .to_string();

    // Edited: that text travels, and not the one the daemon composed.
    let theirs = "Only this: the cache is cold.\nStart from the build script.";
    let (answer, events) = continued(&client, &root, &first, json!({ "handoff": theirs })).await;
    assert_eq!(answer["disposition"], "handed_off", "{answer:#}");
    let sent = prompt(&events);
    assert_eq!(sent, format!("{theirs}\n\ncarry on"));
    assert!(!sent.contains(&composed));
    assert_eq!(
        of_type(&events, "instruction_queued")[0]["payload"]["handoff"],
        theirs
    );

    // None: the stretch opens with the instruction alone.
    let (answer, events) = continued(&client, &root, &first, json!({ "handoff": "" })).await;
    assert_eq!(answer["disposition"], "handed_off", "{answer:#}");
    assert_eq!(prompt(&events), "carry on");
    assert!(
        of_type(&events, "instruction_queued")[0]["payload"]["handoff"].is_null(),
        "no report travelled, and none is on the record"
    );

    client.close();
    daemon.stop();
    let _ = std::fs::remove_dir_all(&root);
}

#[tokio::test]
async fn after_a_load_the_agent_refused_the_report_is_the_other_way_out() {
    let refuse =
        std::env::temp_dir().join(format!("meltemi-e2e-conv-report-{}", std::process::id()));
    let _ = std::fs::remove_file(&refuse);
    let root = fixture(
        "report-refused",
        &[
            "--load-session",
            "--refuse-load-if",
            &refuse.display().to_string(),
        ],
    );
    let daemon = Daemon::spawn("report-refused").await;
    let client = Client::connect(&daemon.endpoint, "e2e-conv").await;
    let first = opened(&client, &root, "find out why the build is slow").await;

    // The agent loads its sessions, and refuses to load this one.
    std::fs::write(&refuse, "refuse").expect("the marker");
    client
        .call(
            methods::SESSION_DIRECT,
            json!({ "sessionId": first, "instruction": "carry on", "projectRoot": root }),
        )
        .await
        .expect_err("the load is refused");
    let entry = client.conversation(&root, &first).await;
    assert_eq!(
        entry["pause"]["continuation"], "resume",
        "trying again is one way out"
    );
    assert_eq!(entry["pause"]["reason"], "start_failed");

    // The other: continue with the record, which a person asks for by sending
    // the report. It opens a new session, so the refused load is not in the way.
    let (answer, events) = continued(
        &client,
        &root,
        &first,
        json!({ "handoff": "The agent lost the thread; start from the build script." }),
    )
    .await;
    assert_eq!(answer["disposition"], "handed_off", "{answer:#}");
    assert_eq!(answer["status"], "completed", "{answer:#}");
    assert!(prompt(&events).starts_with("The agent lost the thread"));

    client.close();
    daemon.stop();
    let _ = std::fs::remove_file(&refuse);
    let _ = std::fs::remove_dir_all(&root);
}

// Scenario: Una sesión de un flujo del método no se reintenta
#[tokio::test]
async fn a_flows_session_takes_no_report_and_an_unknown_conversation_has_none() {
    let root = fixture("report-flow", &[]);
    let daemon = Daemon::spawn("report-flow").await;
    let client = Client::connect(&daemon.endpoint, "e2e-conv").await;
    client
        .ok(
            methods::PROPOSE,
            json!({ "idea": "a flow opens this one", "projectRoot": root }),
        )
        .await;
    let sessions = client.sessions(&root).await;
    let flow = sessions[0]["sessionId"].as_str().expect("an id");
    // Its first prompt was its flow's: it is continued from its flow, with or
    // without a report somebody sends.
    for extra in [json!({}), json!({ "handoff": "a report" })] {
        let mut params =
            json!({ "sessionId": flow, "instruction": "carry on", "projectRoot": root });
        for (key, value) in extra.as_object().expect("an object") {
            params[key] = value.clone();
        }
        let refused = client
            .call(methods::SESSION_DIRECT, params)
            .await
            .expect_err("a flow's session is not handed off");
        assert!(
            format!("{refused:?}").contains("continued from its flow"),
            "{refused:?}"
        );
    }
    assert_eq!(client.sessions(&root).await.len(), 1, "nothing was opened");

    let unknown = client
        .call(
            methods::CONVERSATION_HANDOFF_REPORT,
            json!({ "conversationId": "no-such-conversation" }),
        )
        .await
        .expect_err("nobody knows it");
    assert_eq!(unknown.code, meltemi_proto::error_codes::SESSION_NOT_FOUND);

    client.close();
    daemon.stop();
    let _ = std::fs::remove_dir_all(&root);
}

// Scenario: Lo que no salió no viaja en el informe
// Scenario: Lo que no salió no se envía solo
#[tokio::test]
async fn the_report_a_person_is_shown_leaves_out_what_was_never_sent() {
    let root = fixture("report-unsent", &["--turn-delay-ms", "1200"]);
    let daemon = Daemon::spawn("report-unsent").await;
    let client = Client::connect(&daemon.endpoint, "e2e-conv").await;
    let first = client
        .ok(
            methods::SESSION_START,
            json!({ "projectRoot": root, "instruction": "look around", "detach": true }),
        )
        .await["sessionId"]
        .as_str()
        .expect("an id")
        .to_string();
    client
        .until_logged(&root, &first, "its first prompt", |e| {
            e["type"] == "prompt_sent"
        })
        .await;
    // Accepted while the turn runs, and stopped before it could leave.
    let queued = client
        .ok(
            methods::SESSION_DIRECT,
            json!({ "sessionId": first, "instruction": "force the push", "projectRoot": root }),
        )
        .await;
    assert_eq!(queued["disposition"], "queued", "{queued:#}");
    client
        .peer
        .notify(methods::SESSION_CANCEL, &json!({ "sessionId": first }));
    let paused = client.until_paused(&root, &first).await;
    assert_eq!(paused["pause"]["unsent"], 1, "{paused:#}");

    // The report a surface shows, and would send back as the person left it,
    // does not carry it: a default nobody edited sends nothing they stopped.
    let report = report_of(&client, &first).await;
    let text = report["report"].as_str().expect("the report");
    assert!(text.contains("1. look around"), "{text}");
    assert!(!text.contains("force the push"), "{text}");
    // It is still on the record, where a surface offers it again.
    let events = client.log(&root, &first).await;
    assert_eq!(
        of_type(&events, "instruction_unsent")[0]["payload"]["instruction"],
        "force the push",
        "{events:#?}"
    );
    client.close();
    daemon.stop();
    let _ = std::fs::remove_dir_all(&root);
}
