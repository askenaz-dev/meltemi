// SPDX-License-Identifier: Apache-2.0

//! End-to-end tests of the autonomy a conversation is continued in
//! (conversacion-que-continua design D8; permission-rules, "La autonomía se
//! puede elegir al continuar"): a mode named with the instruction governs the
//! new stretch from its first request and is on its record; a conversation
//! that is alive keeps the mode it has.
//!
//! The scripted agent, an ephemeral daemon, temporary fixtures. The project
//! allows everything by rule, so only `manual` asks a person.

mod conversacion_support;

use std::path::Path;

use serde_json::{Value, json};

use conversacion_support::{Client, Daemon, fixture, of_type, position};
use meltemi_proto::methods;

/// Opens a conversation in `mode`, waits for its one turn and answers its id.
async fn opened_in(client: &Client, root: &Path, mode: Option<&str>) -> String {
    let mut params = json!({ "projectRoot": root, "instruction": "look around" });
    if let Some(mode) = mode {
        params["mode"] = json!(mode);
    }
    let started = client.ok(methods::SESSION_START, params).await;
    assert_eq!(started["status"], "completed", "{started:#}");
    started["sessionId"].as_str().expect("an id").to_string()
}

/// Continues a conversation naming `mode` (`null` names none), waits for the
/// turn and answers the log of the new stretch.
async fn continued_in(client: &Client, root: &Path, id: &str, mode: Value) -> Vec<Value> {
    let answer = client
        .ok(
            methods::SESSION_DIRECT,
            json!({ "sessionId": id, "instruction": "carry on", "projectRoot": root, "mode": mode }),
        )
        .await;
    assert_eq!(answer["status"], "completed", "{answer:#}");
    client
        .log(root, answer["sessionId"].as_str().expect("the stretch"))
        .await
}

// Scenario: Bajar la autonomía al retomar rige desde la primera petición
#[tokio::test]
async fn lowering_the_autonomy_as_it_is_resumed_governs_from_the_first_request() {
    let root = fixture("mode-lower", &["--load-session"]);
    let daemon = Daemon::spawn("mode-lower").await;
    let client = Client::connect(&daemon.endpoint, "e2e-conv").await;

    // Paused in autonomous: the agent's edit was granted and nobody was asked.
    let first = opened_in(&client, &root, Some("autonomous")).await;
    assert!(client.asked().is_empty(), "{:#?}", client.asked());
    assert_eq!(
        client.conversation(&root, &first).await["mode"],
        "autonomous"
    );

    // Resumed naming manual: the very first thing the agent asks for goes to
    // a person.
    let events = continued_in(&client, &root, &first, json!("manual")).await;
    let asked = client.asked();
    assert_eq!(asked.len(), 1, "the first request escalated: {asked:#?}");
    let decision = &of_type(&events, "permission_decided")[0]["payload"];
    assert_eq!(decision["decidedBy"], "client", "{decision:#}");
    assert_eq!(decision["mode"], "manual", "{decision:#}");
    // The stretch says so from its first event, before the agent is launched.
    assert_eq!(
        of_type(&events, "session_started")[0]["payload"]["mode"],
        "manual"
    );
    let changed = position(&events, |e| e["type"] == "autonomy_changed").expect("on the record");
    let launched = position(&events, |e| e["type"] == "agent_process").expect("it launched");
    assert!(changed < launched, "{events:#?}");
    // And the next stretch starts under it unless somebody names another.
    assert_eq!(client.conversation(&root, &first).await["mode"], "manual");

    client.close();
    daemon.stop();
    let _ = std::fs::remove_dir_all(&root);
}

// Scenario: El cambio al continuar queda en el registro
#[tokio::test]
async fn the_change_of_mode_made_as_it_is_continued_is_on_the_record() {
    let root = fixture("mode-record", &["--load-session"]);
    let daemon = Daemon::spawn("mode-record").await;
    let client = Client::connect(&daemon.endpoint, "e2e-conv-desk").await;
    let first = opened_in(&client, &root, Some("semi")).await;

    let events = continued_in(&client, &root, &first, json!("autonomous")).await;
    let changes = of_type(&events, "autonomy_changed");
    assert_eq!(changes.len(), 1, "{events:#?}");
    assert_eq!(
        changes[0]["payload"],
        json!({ "from": "semi", "to": "autonomous", "declaredBy": "e2e-conv-desk" }),
        "the mode it had, the new one and the client that asked"
    );

    // Naming the mode it already has changes nothing, and says nothing.
    let events = continued_in(&client, &root, &first, json!("autonomous")).await;
    assert!(
        of_type(&events, "autonomy_changed").is_empty(),
        "{events:#?}"
    );
    assert_eq!(
        of_type(&events, "session_started")[0]["payload"]["mode"],
        "autonomous"
    );

    // Naming none is also a choice: the rules decide alone.
    let events = continued_in(&client, &root, &first, Value::Null).await;
    assert!(of_type(&events, "session_started")[0]["payload"]["mode"].is_null());
    assert_eq!(
        of_type(&events, "autonomy_changed")[0]["payload"],
        json!({ "from": "autonomous", "declaredBy": "e2e-conv-desk" })
    );
    assert!(client.conversation(&root, &first).await["mode"].is_null());

    // And not naming one keeps the one it had.
    let kept = client
        .ok(
            methods::SESSION_DIRECT,
            json!({ "sessionId": first, "instruction": "carry on", "projectRoot": root, "mode": "semi" }),
        )
        .await;
    let again = client
        .ok(
            methods::SESSION_DIRECT,
            json!({ "sessionId": first, "instruction": "carry on", "projectRoot": root }),
        )
        .await;
    assert_ne!(kept["sessionId"], again["sessionId"]);
    let events = client
        .log(&root, again["sessionId"].as_str().expect("the stretch"))
        .await;
    assert_eq!(
        of_type(&events, "session_started")[0]["payload"]["mode"],
        "semi"
    );
    assert!(
        of_type(&events, "autonomy_changed").is_empty(),
        "{events:#?}"
    );

    client.close();
    daemon.stop();
    let _ = std::fs::remove_dir_all(&root);
}

// Scenario: Nombrar otro modo sobre una sesión viva no encola nada
#[tokio::test]
async fn naming_another_mode_on_a_conversation_that_is_alive_queues_nothing() {
    let root = fixture("mode-live", &["--load-session"]);
    let daemon = Daemon::spawn("mode-live").await;
    let one = Client::connect(&daemon.endpoint, "e2e-conv-one").await;
    let other = Client::connect(&daemon.endpoint, "e2e-conv-other").await;
    let first = opened_in(&one, &root, Some("autonomous")).await;

    // One client resumes it, and stays.
    let alive = one
        .ok(
            methods::SESSION_DIRECT,
            json!({
                "sessionId": first, "instruction": "carry on", "projectRoot": root,
                "detach": true
            }),
        )
        .await;
    let stretch = alive["sessionId"]
        .as_str()
        .expect("the live stretch")
        .to_string();
    one.until_state(&root, &stretch, "waiting_instruction")
        .await;

    // The other directs it naming manual, as if it were still paused.
    let refused = other
        .call(
            methods::SESSION_DIRECT,
            json!({
                "sessionId": first, "instruction": "do it my way", "projectRoot": root,
                "mode": "manual"
            }),
        )
        .await
        .expect_err("it is alive in another mode");
    assert!(
        format!("{refused:?}").contains("`autonomous`"),
        "the refusal says the mode in force: {refused:?}"
    );
    // Nothing was queued, and the mode in force is the one it had.
    let events = one.log(&root, &stretch).await;
    assert!(
        of_type(&events, "instruction_queued")
            .iter()
            .all(|e| e["payload"]["instruction"] != "do it my way"),
        "{events:#?}"
    );
    assert!(
        of_type(&events, "autonomy_changed").is_empty(),
        "{events:#?}"
    );
    assert_eq!(one.session(&root, &stretch).await["mode"], "autonomous");

    // Naming the mode it has is just an instruction.
    let queued = other
        .ok(
            methods::SESSION_DIRECT,
            json!({
                "sessionId": first, "instruction": "and this", "projectRoot": root,
                "mode": "autonomous"
            }),
        )
        .await;
    assert_eq!(queued["disposition"], "queued", "{queued:#}");
    assert_eq!(queued["sessionId"], stretch.as_str());

    one.until_logged(&root, &stretch, "the second prompt", |e| {
        e["type"] == "prompt_sent" && e["payload"]["text"] == "and this"
    })
    .await;
    one.until_state(&root, &stretch, "waiting_instruction")
        .await;
    one.peer
        .notify(methods::SESSION_CANCEL, &json!({ "sessionId": stretch }));
    one.until_paused(&root, &first).await;
    one.close();
    other.close();
    daemon.stop();
    let _ = std::fs::remove_dir_all(&root);
}

#[tokio::test]
async fn no_conversation_is_continued_in_full_and_a_flows_session_takes_no_mode() {
    let root = fixture("mode-refused", &["--load-session"]);
    let daemon = Daemon::spawn("mode-refused").await;
    let client = Client::connect(&daemon.endpoint, "e2e-conv").await;
    let first = opened_in(&client, &root, Some("semi")).await;

    let refused = client
        .call(
            methods::SESSION_DIRECT,
            json!({ "sessionId": first, "instruction": "carry on", "projectRoot": root, "mode": "full" }),
        )
        .await
        .expect_err("`full` is not a mode a conversation is continued in");
    assert!(format!("{refused:?}").contains("full"), "{refused:?}");
    assert_eq!(client.sessions(&root).await.len(), 1, "nothing was opened");

    // A session a flow of the method opened, whose agent loads: it is resumed
    // as it always was, and takes no mode from whoever resumes it.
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
        .find(|session| session["sessionId"] != first.as_str())
        .expect("the flow's session");
    let flow = flow["sessionId"].as_str().expect("an id");
    client
        .call(
            methods::SESSION_DIRECT,
            json!({ "sessionId": flow, "instruction": "carry on", "projectRoot": root, "mode": "autonomous" }),
        )
        .await
        .expect_err("a flow's session takes no mode");
    assert_eq!(client.sessions(&root).await.len(), 2, "nothing was opened");
    let resumed = client
        .ok(
            methods::SESSION_DIRECT,
            json!({ "sessionId": flow, "instruction": "carry on", "projectRoot": root }),
        )
        .await;
    assert_eq!(resumed["disposition"], "resumed", "{resumed:#}");

    client.close();
    daemon.stop();
    let _ = std::fs::remove_dir_all(&root);
}
