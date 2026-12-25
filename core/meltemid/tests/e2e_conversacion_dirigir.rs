// SPDX-License-Identifier: Apache-2.0

//! End-to-end tests of `session/direct` on a conversation
//! (conversacion-que-continua design D4, D5): any stretch names it, it is
//! opened one stretch at a time, the answer arrives when the stretch exists if
//! the caller is staying, a start that never opened the agent's session is
//! retried, and a failed attempt does not degrade what the next one does.
//!
//! An ephemeral daemon and the scripted agent, against temporary fixtures.

mod conversacion_support;

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use conversacion_support::{
    Client, Daemon, fixture, fixture_with_profile, mock_command, of_type, said, write_config,
};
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

/// Directs a conversation by one of its stretches and waits for the turn.
async fn direct(client: &Client, root: &Path, session_id: &str, instruction: &str) -> Value {
    client
        .ok(
            methods::SESSION_DIRECT,
            json!({ "sessionId": session_id, "instruction": instruction, "projectRoot": root }),
        )
        .await
}

/// The texts of the prompts a stretch sent, in order.
async fn prompts(client: &Client, root: &Path, session_id: &str) -> Vec<String> {
    of_type(&client.log(root, session_id).await, "prompt_sent")
        .into_iter()
        .map(|event| {
            event["payload"]["text"]
                .as_str()
                .expect("a text")
                .to_string()
        })
        .collect()
}

/// A file a `--refuse-…-if` switch of the scripted agent looks for.
fn marker(tag: &str) -> PathBuf {
    std::env::temp_dir().join(format!(
        "meltemi-e2e-conv-direct-{}-{tag}",
        std::process::id()
    ))
}

// Scenario: El id de un tramo antiguo alcanza al último
// Scenario: Instrucción a una sesión reanudable la reanuda
#[tokio::test]
async fn the_id_of_an_old_stretch_continues_from_the_last() {
    let root = fixture("direct-old", &["--load-session", "--echo-load"]);
    let daemon = Daemon::spawn("direct-old").await;
    let client = Client::connect(&daemon.endpoint, "e2e-conv").await;

    let first = first_stretch(&client, &root, "look around").await;
    let second = direct(&client, &root, &first, "second").await;
    assert_eq!(second["disposition"], "resumed", "{second:#}");
    assert_eq!(second["conversationId"], first.as_str(), "{second:#}");
    let second = second["sessionId"].as_str().expect("an id").to_string();
    let third = direct(&client, &root, &second, "third").await;
    let third = third["sessionId"].as_str().expect("an id").to_string();

    // Named by its FIRST stretch, the conversation continues after the third.
    let fourth = direct(&client, &root, &first, "fourth").await;
    assert_eq!(fourth["disposition"], "resumed", "{fourth:#}");
    assert_eq!(fourth["conversationId"], first.as_str());
    assert_eq!(
        fourth["resumedFrom"],
        third.as_str(),
        "no branch grows from the first: {fourth:#}"
    );
    let fourth = fourth["sessionId"].as_str().expect("an id").to_string();
    let entry = client.conversation(&root, &first).await;
    assert_eq!(entry["stretches"], 4, "{entry:#}");
    assert_eq!(entry["sessionId"], fourth.as_str());
    // The agent was asked to load its session: it remembers.
    assert!(
        said(&client.log(&root, &fourth).await).contains("loaded session mock-session"),
        "the stretch loaded the agent's session"
    );
    assert_eq!(prompts(&client, &root, &fourth).await, ["fourth"]);

    client.close();
    daemon.stop();
    let _ = std::fs::remove_dir_all(&root);
}

// Scenario: Continuar desacoplado responde con el tramo
// Scenario: Sin pedirlo, continuar espera al turno
#[tokio::test]
async fn a_caller_that_is_staying_is_answered_when_the_stretch_exists() {
    let root = fixture(
        "direct-detach",
        &["--load-session", "--turn-delay-ms", "1500"],
    );
    let daemon = Daemon::spawn("direct-detach").await;
    let client = Client::connect(&daemon.endpoint, "e2e-conv").await;
    let first = first_stretch(&client, &root, "look around").await;

    // Staying: the answer comes before the agent answers the turn.
    let asked = Instant::now();
    let answer = client
        .ok(
            methods::SESSION_DIRECT,
            json!({
                "sessionId": first, "instruction": "carry on", "projectRoot": root,
                "detach": true
            }),
        )
        .await;
    assert!(
        asked.elapsed() < Duration::from_millis(1200),
        "it did not wait for a turn of a second and a half: {:?}",
        asked.elapsed()
    );
    assert_eq!(answer["disposition"], "resumed", "{answer:#}");
    assert_eq!(answer["conversationId"], first.as_str());
    assert!(
        answer["status"].is_null(),
        "the turn has not happened: {answer:#}"
    );
    let stretch = answer["sessionId"]
        .as_str()
        .expect("the new stretch")
        .to_string();
    assert_ne!(stretch, first);
    // The stretch exists: it is listed, alive, and its turn is still open.
    let entry = client.conversation(&root, &first).await;
    assert_eq!(entry["sessionId"], stretch.as_str(), "{entry:#}");
    assert_ne!(entry["state"], "paused", "{entry:#}");
    // And it stays alive after its turn, waiting for the next instruction.
    client
        .until_state(&root, &stretch, "waiting_instruction")
        .await;
    client
        .peer
        .notify(methods::SESSION_CANCEL, &json!({ "sessionId": stretch }));
    client.until_paused(&root, &first).await;

    // Not staying: the answer is the outcome of the turn.
    let asked = Instant::now();
    let answer = direct(&client, &root, &first, "once more").await;
    assert!(
        asked.elapsed() >= Duration::from_millis(1400),
        "{:?}",
        asked.elapsed()
    );
    assert_eq!(answer["status"], "completed", "{answer:#}");
    assert_eq!(answer["conversationId"], first.as_str());

    client.close();
    daemon.stop();
    let _ = std::fs::remove_dir_all(&root);
}

// Scenario: Dos instrucciones a la vez abren un solo tramo
#[tokio::test]
async fn two_clients_directing_a_paused_conversation_at_once_open_one_stretch() {
    let root = fixture("direct-two", &["--load-session", "--turn-delay-ms", "400"]);
    let daemon = Daemon::spawn("direct-two").await;
    let one = Client::connect(&daemon.endpoint, "e2e-conv-one").await;
    let other = Client::connect(&daemon.endpoint, "e2e-conv-other").await;
    let first = first_stretch(&one, &root, "look around").await;
    let before = one.sessions(&root).await.len();

    let send = |client: Client, text: &'static str| {
        let root = root.clone();
        let first = first.clone();
        async move {
            client
                .ok(
                    methods::SESSION_DIRECT,
                    json!({
                        "sessionId": first, "instruction": text, "projectRoot": root,
                        "detach": true
                    }),
                )
                .await
        }
    };
    let (a, b) = tokio::join!(
        send(one.clone(), "from one"),
        send(other.clone(), "from other")
    );

    // One opened the stretch; the other found it alive and queued in it.
    let mut dispositions = [
        a["disposition"].as_str().expect("a disposition"),
        b["disposition"].as_str().expect("a disposition"),
    ];
    dispositions.sort_unstable();
    assert_eq!(dispositions, ["queued", "resumed"], "{a:#} {b:#}");
    assert_eq!(a["sessionId"], b["sessionId"], "one stretch: {a:#} {b:#}");
    assert_eq!(a["conversationId"], first.as_str());
    assert_eq!(b["conversationId"], first.as_str());
    let stretch = a["sessionId"].as_str().expect("the stretch").to_string();
    assert_eq!(
        one.sessions(&root).await.len(),
        before + 1,
        "exactly one stretch was opened"
    );

    // Both instructions are turns of that stretch: the one that opened it
    // first, the one that queued after.
    let opener = if a["disposition"] == "resumed" {
        "from one"
    } else {
        "from other"
    };
    let queued = if opener == "from one" {
        "from other"
    } else {
        "from one"
    };
    let events = one
        .until_logged(&root, &stretch, "both prompts", |e| {
            e["type"] == "prompt_sent" && e["payload"]["text"] == queued
        })
        .await;
    let sent: Vec<&str> = of_type(&events, "prompt_sent")
        .into_iter()
        .map(|e| e["payload"]["text"].as_str().expect("a text"))
        .collect();
    assert_eq!(sent, [opener, queued], "{events:#?}");
    // One process loaded the agent's session, once.
    assert_eq!(of_type(&events, "agent_session_opened").len(), 1);
    assert_eq!(of_type(&events, "agent_process").len(), 1);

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
async fn an_instruction_named_by_an_old_stretch_reaches_the_one_that_is_alive() {
    let root = fixture("direct-live", &["--load-session"]);
    let daemon = Daemon::spawn("direct-live").await;
    let client = Client::connect(&daemon.endpoint, "e2e-conv").await;
    let first = first_stretch(&client, &root, "look around").await;
    let alive = client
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
    client
        .until_state(&root, &stretch, "waiting_instruction")
        .await;

    // Named by the stretch that ended, the instruction is the next turn of the
    // one that is alive: nothing new is opened.
    let queued = direct(&client, &root, &first, "and this").await;
    assert_eq!(queued["disposition"], "queued", "{queued:#}");
    assert_eq!(queued["sessionId"], stretch.as_str());
    assert_eq!(queued["conversationId"], first.as_str());
    client
        .until_logged(&root, &stretch, "the second prompt", |e| {
            e["type"] == "prompt_sent" && e["payload"]["text"] == "and this"
        })
        .await;
    assert_eq!(client.sessions(&root).await.len(), 2);

    client
        .peer
        .notify(methods::SESSION_CANCEL, &json!({ "sessionId": stretch }));
    client.until_paused(&root, &first).await;
    client.close();
    daemon.stop();
    let _ = std::fs::remove_dir_all(&root);
}

/// Continues a conversation for a caller who is staying, waits for the
/// stretch to wait for its next instruction and answers its id.
async fn continued_and_waiting(client: &Client, root: &Path, named: &str) -> String {
    let answer = client
        .ok(
            methods::SESSION_DIRECT,
            json!({
                "sessionId": named, "instruction": "carry on", "projectRoot": root,
                "detach": true
            }),
        )
        .await;
    let stretch = answer["sessionId"].as_str().expect("a stretch").to_string();
    client
        .until_state(root, &stretch, "waiting_instruction")
        .await;
    stretch
}

// Scenario: Detener por cualquier tramo alcanza al tramo vivo
// Scenario: Pausar a mano no es un fallo
#[tokio::test]
async fn a_stop_named_by_any_stretch_of_a_conversation_stops_the_one_that_is_alive() {
    let root = fixture("stop-follows", &["--load-session"]);
    let daemon = Daemon::spawn("stop-follows").await;
    let client = Client::connect(&daemon.endpoint, "e2e-conv").await;
    let stop = |session_id: &str| {
        client
            .peer
            .notify(methods::SESSION_CANCEL, &json!({ "sessionId": session_id }));
    };

    // A conversation of three stretches, the third alive; and another one,
    // alive too, that no stop of the first may reach.
    let first = first_stretch(&client, &root, "look around").await;
    let second = continued_and_waiting(&client, &root, &first).await;
    stop(&second);
    client.until_paused(&root, &first).await;
    let third = continued_and_waiting(&client, &root, &first).await;
    let other = first_stretch(&client, &root, "something else").await;
    let other_alive = continued_and_waiting(&client, &root, &other).await;

    // Named by the stretch in the middle, which is neither the conversation's
    // id nor alive: the stop reaches the third.
    stop(&second);
    let paused = client.until_paused(&root, &first).await;
    assert_eq!(paused["pause"]["reason"], "user", "{paused:#}");
    assert_eq!(paused["pause"]["failed"], false, "{paused:#}");
    let events = client.log(&root, &third).await;
    assert_eq!(
        of_type(&events, "session_ended")[0]["payload"]["reason"],
        "user",
        "{events:#?}"
    );
    // And only its own conversation: the other one goes on.
    assert_eq!(
        client.session(&root, &other_alive).await["state"],
        "waiting_instruction"
    );

    // Named by its conversation, with nothing of it alive, a stop stops
    // nothing: the paused conversation stays as it was, and so does the other.
    stop(&first);
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert_eq!(
        client.session(&root, &other_alive).await["state"],
        "waiting_instruction"
    );
    assert_eq!(
        client.conversation(&root, &first).await["pause"]["reason"],
        "user"
    );
    assert_eq!(client.sessions(&root).await.len(), 5);

    // The other conversation is stopped by its own id, its first stretch's.
    stop(&other);
    let paused = client.until_paused(&root, &other).await;
    assert_eq!(paused["pause"]["reason"], "user", "{paused:#}");
    client.close();
    daemon.stop();
    let _ = std::fs::remove_dir_all(&root);
}

// Scenario: Instrucción tras un arranque fallido lo reintenta
#[tokio::test]
async fn an_instruction_after_a_start_that_failed_starts_again() {
    let refuse = marker("retry");
    std::fs::write(&refuse, "refuse").expect("the marker");
    let root = fixture(
        "direct-retry",
        &[
            "--load-session",
            "--refuse-open-if",
            &refuse.display().to_string(),
        ],
    );
    let daemon = Daemon::spawn("direct-retry").await;
    let client = Client::connect(&daemon.endpoint, "e2e-conv").await;
    client
        .call(
            methods::SESSION_START,
            json!({ "projectRoot": root, "instruction": "the one that never left" }),
        )
        .await
        .expect_err("the agent refuses to open a session");
    let sessions = client.sessions(&root).await;
    let first = sessions[0]["sessionId"]
        .as_str()
        .expect("an id")
        .to_string();
    assert_eq!(
        client.conversation(&root, &first).await["pause"]["continuation"],
        "retry"
    );

    // Whatever was wrong is put right, and the person writes again.
    std::fs::remove_file(&refuse).expect("the marker goes");
    let retried = direct(&client, &root, &first, "try with this").await;
    assert_eq!(retried["disposition"], "retried", "{retried:#}");
    assert_eq!(retried["status"], "completed", "{retried:#}");
    assert_eq!(retried["conversationId"], first.as_str());
    assert_eq!(retried["resumedFrom"], first.as_str());
    let stretch = retried["sessionId"]
        .as_str()
        .expect("the new stretch")
        .to_string();

    // A new stretch of the same conversation, with the same agent.
    let events = client.log(&root, &stretch).await;
    let opening = &of_type(&events, "session_started")[0]["payload"];
    assert_eq!(opening["continuity"], "retried", "{opening:#}");
    assert_eq!(opening["conversationId"], first.as_str());
    assert_eq!(opening["openedBy"], "person");
    assert_eq!(
        client.session(&root, &stretch).await["agentCommand"],
        sessions[0]["agentCommand"],
        "the same agent, launched the same way"
    );
    // It sent the new instruction, and nothing of what had not left before.
    assert_eq!(prompts(&client, &root, &stretch).await, ["try with this"]);
    // The agent opened a session this time, so from now on it is resumed.
    assert_eq!(
        client.conversation(&root, &first).await["pause"]["continuation"],
        "resume"
    );

    client.close();
    daemon.stop();
    let _ = std::fs::remove_dir_all(&root);
}

// Scenario: Un arranque fallido no degrada la continuación
#[tokio::test]
async fn an_attempt_to_resume_that_fails_does_not_degrade_the_next_one() {
    let refuse = marker("degrade");
    let root = fixture(
        "direct-degrade",
        &[
            "--load-session",
            "--echo-load",
            "--refuse-load-if",
            &refuse.display().to_string(),
        ],
    );
    let daemon = Daemon::spawn("direct-degrade").await;
    let client = Client::connect(&daemon.endpoint, "e2e-conv").await;
    let first = first_stretch(&client, &root, "look around").await;

    // The agent refuses to load its session, this once.
    std::fs::write(&refuse, "refuse").expect("the marker");
    let failed = client
        .call(
            methods::SESSION_DIRECT,
            json!({ "sessionId": first, "instruction": "carry on", "projectRoot": root }),
        )
        .await
        .expect_err("the load is refused");
    assert_eq!(failed.code, 2002, "{failed:?}");
    let entry = client.conversation(&root, &first).await;
    assert_eq!(entry["stretches"], 2, "the attempt is a stretch: {entry:#}");
    assert_eq!(entry["pause"]["reason"], "start_failed", "{entry:#}");
    assert_eq!(entry["pause"]["phase"], "open");
    assert_eq!(entry["pause"]["cause"]["kind"], "session_not_found");
    // What an instruction does is still to resume: the failed attempt opened
    // nothing, and the stretch before it did.
    assert_eq!(entry["pause"]["continuation"], "resume", "{entry:#}");
    let attempt = entry["sessionId"]
        .as_str()
        .expect("the attempt")
        .to_string();
    assert_eq!(
        entry["pause"]["unsent"], 1,
        "what it was opened with did not leave"
    );

    std::fs::remove_file(&refuse).expect("the marker goes");
    let resumed = direct(&client, &root, &first, "carry on, then").await;
    assert_eq!(resumed["disposition"], "resumed", "{resumed:#}");
    assert_eq!(
        resumed["resumedFrom"],
        attempt.as_str(),
        "it continues the last stretch"
    );
    let stretch = resumed["sessionId"].as_str().expect("the new stretch");
    assert!(
        said(&client.log(&root, stretch).await).contains("loaded session mock-session"),
        "and loads the session the first stretch opened"
    );
    assert_eq!(prompts(&client, &root, stretch).await, ["carry on, then"]);

    client.close();
    daemon.stop();
    let _ = std::fs::remove_dir_all(&root);
}

// Scenario: Sesión no dirigible rehúsa con remedio
// Scenario: Una sesión de un flujo del método no se reintenta
#[tokio::test]
async fn what_cannot_be_continued_is_refused_with_where_to_go() {
    let root = fixture("direct-refused", &[]);
    let daemon = Daemon::spawn("direct-refused").await;
    let client = Client::connect(&daemon.endpoint, "e2e-conv").await;

    // A session nobody knows.
    let unknown = client
        .call(
            methods::SESSION_DIRECT,
            json!({ "sessionId": "no-such-session", "instruction": "hello", "projectRoot": root }),
        )
        .await
        .expect_err("nobody knows it");
    assert_eq!(unknown.code, meltemi_proto::error_codes::SESSION_NOT_FOUND);
    let data = unknown.data.expect("a diagnosis");
    assert!(
        data["remedy"]
            .as_str()
            .is_some_and(|r| r.contains("sessions")),
        "the remedy points at the listing: {data:#}"
    );

    // A session a flow of the method opened, whose agent does not load: it is
    // continued from its flow, and is neither retried nor handed off.
    let proposed = client
        .ok(
            methods::PROPOSE,
            json!({ "idea": "a flow opens this one", "projectRoot": root }),
        )
        .await;
    assert_eq!(proposed["status"], "completed", "{proposed:#}");
    let sessions = client.sessions(&root).await;
    let flow = sessions[0]["sessionId"].as_str().expect("an id");
    let refused = client
        .call(
            methods::SESSION_DIRECT,
            json!({ "sessionId": flow, "instruction": "carry on", "projectRoot": root }),
        )
        .await
        .expect_err("a flow's session is not continued by an instruction");
    let data = refused.data.expect("a diagnosis");
    assert!(
        data["detail"]
            .as_str()
            .is_some_and(|d| d.contains("continued from its flow")),
        "{data:#}"
    );
    assert_eq!(client.sessions(&root).await.len(), 1, "nothing was opened");

    client.close();
    daemon.stop();
    let _ = std::fs::remove_dir_all(&root);
}

// Scenario: Un registro no decide qué comando se lanza
// Scenario: Una configuración que ya no existe detiene la continuación
#[tokio::test]
async fn a_command_that_only_the_record_names_is_not_launched() {
    // A project that pins its agent's command, and names no configuration.
    let configured = |args: &[&str]| format!("[agent]\ncommand = [{}]\n", mock_command(args));
    let root = fixture("direct-literal", &["--load-session"]);
    let daemon = Daemon::spawn("direct-literal").await;
    let client = Client::connect(&daemon.endpoint, "e2e-conv").await;
    let first = first_stretch(&client, &root, "look around").await;
    let listed = client.session(&root, &first).await;
    assert!(
        listed["profile"].is_null() && listed["agentId"].is_null(),
        "{listed:#}"
    );

    let refused_as_gone = |refused: meltemid::rpc::RpcError, why: &str| {
        let said = format!("{refused:?}");
        assert!(
            said.contains("the original launch account or agent command is unavailable")
                && said.contains("agent.command"),
            "{why}: {said}"
        );
    };
    let direct_now = || {
        client.call(
            methods::SESSION_DIRECT,
            json!({ "sessionId": first, "instruction": "carry on", "projectRoot": root }),
        )
    };

    // The index says the conversation ran another command than the one the
    // configuration launches: the same agent with one more argument.
    daemon.rewrite_index(&root, &first, |record| {
        record["agentCommand"]
            .as_array_mut()
            .expect("a command")
            .push(json!("--titled-permission"));
    });
    assert!(
        client.session(&root, &first).await["agentCommand"]
            .as_array()
            .is_some_and(|command| command.contains(&json!("--titled-permission"))),
        "the record is read as it was rewritten"
    );
    refused_as_gone(
        direct_now().await.expect_err("only the record names it"),
        "the record names another command",
    );
    // Refused before anything exists: no session was opened, so no agent was
    // launched, and the conversation is the one stretch it was.
    assert_eq!(client.sessions(&root).await.len(), 1);
    assert_eq!(client.conversation(&root, &first).await["stretches"], 1);

    // The record says what ran, and the configuration now launches something
    // else: the same refusal, from the other side.
    daemon.rewrite_index(&root, &first, |record| {
        record["agentCommand"]
            .as_array_mut()
            .expect("a command")
            .truncate(2);
    });
    write_config(&root, &configured(&["--load-session", "--echo-load"]));
    refused_as_gone(
        direct_now()
            .await
            .expect_err("the configuration launches another"),
        "the configuration names another command",
    );
    // And no agent is configured at all any more.
    write_config(&root, "");
    refused_as_gone(
        direct_now().await.expect_err("nothing is configured"),
        "nothing is configured",
    );
    assert_eq!(client.sessions(&root).await.len(), 1);

    // The configuration launches again what the record says ran: it resumes.
    write_config(&root, &configured(&["--load-session"]));
    let resumed = direct_now().await.expect("the same command, from both");
    assert_eq!(resumed["disposition"], "resumed", "{resumed:#}");
    assert_eq!(client.sessions(&root).await.len(), 2);

    client.close();
    daemon.stop();
    let _ = std::fs::remove_dir_all(&root);
}

// Scenario: Una sesión con postura propia no se continúa con una instrucción
// Scenario: Una sesión de un flujo del método no se reintenta
#[tokio::test]
async fn a_session_of_a_flow_with_rules_of_its_own_is_continued_only_from_its_flow() {
    // The agent loads its sessions and the project allows everything by rule:
    // a stretch opened by an instruction would be granted whatever it asked.
    let root = fixture("direct-posture", &["--load-session"]);
    let daemon = Daemon::spawn("direct-posture").await;
    let client = Client::connect(&daemon.endpoint, "e2e-conv").await;

    // `explore` deliberates under rules of its own: nothing is written,
    // whatever the project allows. The scripted agent asks to edit a file in
    // every turn, and here it was denied.
    let explored = client
        .ok(
            methods::SDD_EXPLORE,
            json!({ "projectRoot": root, "topic": "how should this be shaped?" }),
        )
        .await;
    assert_eq!(explored["phase"], "explored", "{explored:#}");
    let sessions = client.sessions(&root).await;
    assert_eq!(sessions.len(), 1, "{sessions:#?}");
    let flow = sessions[0]["sessionId"]
        .as_str()
        .expect("an id")
        .to_string();
    let events = client.log(&root, &flow).await;
    let decided = of_type(&events, "permission_decided");
    assert!(
        !decided.is_empty() && decided.iter().all(|e| e["payload"]["denied"] == true),
        "the flow's own rules denied what the agent asked: {events:#?}"
    );
    assert!(
        of_type(&events, "agent_session_opened")
            .iter()
            .any(|e| e["payload"]["supportsLoad"] == true),
        "its agent announced that it loads its session: {events:#?}"
    );

    // What an instruction would do is said before anybody writes one: nothing.
    // Its agent loads, and still it is not offered as something to resume.
    let entry = client.conversation(&root, &flow).await;
    assert_eq!(entry["pause"]["continuation"], "none", "{entry:#}");
    assert_eq!(sessions[0]["resumable"], false, "{:#}", sessions[0]);

    // An instruction opens no stretch of it, by any of the ways one is
    // opened: plain, naming a mode, or with a report.
    for extra in [
        json!({}),
        json!({ "mode": "autonomous" }),
        json!({ "handoff": "" }),
    ] {
        let mut params = json!({
            "sessionId": flow, "instruction": "now write it down", "projectRoot": root
        });
        for (key, value) in extra.as_object().expect("an object") {
            params[key] = value.clone();
        }
        let refused = client
            .call(methods::SESSION_DIRECT, params)
            .await
            .expect_err("it runs under rules only its flow gives it");
        assert!(
            format!("{refused:?}").contains("flow"),
            "{extra}: the refusal says where it is continued from: {refused:?}"
        );
    }
    assert_eq!(client.sessions(&root).await.len(), 1, "nothing was opened");

    client.close();
    daemon.stop();
    let _ = std::fs::remove_dir_all(&root);
}

// Scenario: Una configuración que ya no existe detiene la continuación
#[tokio::test]
async fn a_configuration_that_is_gone_stops_the_continuation_and_is_named() {
    let root = fixture_with_profile("direct-config", &["--load-session"], &[]);
    let daemon = Daemon::spawn("direct-config").await;
    let client = Client::connect(&daemon.endpoint, "e2e-conv").await;
    let started = client
        .ok(
            methods::SESSION_START,
            json!({ "projectRoot": root, "instruction": "look around", "agent": "work" }),
        )
        .await;
    let first = started["sessionId"].as_str().expect("an id").to_string();
    assert_eq!(client.session(&root, &first).await["profile"], "work");

    // The configuration leaves the fleet.
    write_config(
        &root,
        &format!(
            "[agent]\ncommand = [{}]\n",
            mock_command(&["--load-session"])
        ),
    );
    let refused = client
        .call(
            methods::SESSION_DIRECT,
            json!({ "sessionId": first, "instruction": "carry on", "projectRoot": root }),
        )
        .await
        .expect_err("its configuration is gone");
    assert!(
        format!("{refused:?}").contains("`work`"),
        "the refusal names the configuration that is missing: {refused:?}"
    );
    // Nothing was launched, and it was not continued under another one.
    assert_eq!(client.sessions(&root).await.len(), 1);
    assert_eq!(client.conversation(&root, &first).await["stretches"], 1);

    client.close();
    daemon.stop();
    let _ = std::fs::remove_dir_all(&root);
}
