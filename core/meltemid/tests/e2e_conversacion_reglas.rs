// SPDX-License-Identifier: Apache-2.0

//! End-to-end tests of the rules of a session across a pause
//! (conversacion-que-continua design D8; permission-rules, "Una regla decidida
//! rige desde ya"): a rule a person made for a conversation still governs its
//! next stretch while the daemon lives, governs no other conversation, and is
//! gone with the daemon — whatever its log says.
//!
//! The project has no rules of its own, so every command asks a person until
//! one makes a rule. The scripted agent, an ephemeral daemon, temporary
//! fixtures.

mod conversacion_support;

use std::path::{Path, PathBuf};

use serde_json::{Value, json};

use conversacion_support::{Client, Daemon, fresh_root, mock_command, of_type, write_config};
use meltemi_proto::methods;

/// A project whose agent loads its sessions and whose rules are nobody's yet.
fn project(tag: &str) -> PathBuf {
    let root = fresh_root(tag);
    write_config(
        &root,
        &format!(
            "[agent]\ncommand = [{}]\n",
            mock_command(&["--load-session"])
        ),
    );
    root
}

/// The instruction that makes the scripted agent ask to run `npm test`.
const RUN_THE_TESTS: &str = "COMMAND: npm test";

/// The first rule of a scope a request offers.
fn offer<'a>(request: &'a Value, scope: &str) -> &'a Value {
    request["offers"]
        .as_array()
        .and_then(|offers| offers.iter().find(|rule| rule["scope"] == scope))
        .unwrap_or_else(|| panic!("no {scope} rule is offered: {request:#}"))
}

/// Pauses the conversation by a person's gesture and waits until it is.
async fn pause(client: &Client, root: &Path, conversation: &str, stretch: &str) {
    client
        .until_state(root, stretch, "waiting_instruction")
        .await;
    client
        .peer
        .notify(methods::SESSION_CANCEL, &json!({ "sessionId": stretch }));
    client.until_paused(root, conversation).await;
}

/// Continues the conversation asking for the tests again, with a caller that
/// is staying, and answers the new stretch.
async fn ask_again(client: &Client, root: &Path, conversation: &str) -> String {
    let answer = client
        .ok(
            methods::SESSION_DIRECT,
            json!({
                "sessionId": conversation, "instruction": RUN_THE_TESTS, "projectRoot": root,
                "detach": true
            }),
        )
        .await;
    assert_eq!(answer["disposition"], "resumed", "{answer:#}");
    answer["sessionId"]
        .as_str()
        .expect("the new stretch")
        .to_string()
}

// Scenario: La regla de sesión sobrevive a la pausa
// Scenario: La regla de sesión termina con ella
// Scenario: La regla de sesión no sobrevive al daemon
#[tokio::test]
async fn a_rule_of_the_session_outlives_the_pause_and_not_the_daemon() {
    let root = project("rules-pause");
    let daemon = Daemon::spawn_at("rules-pause-1", "rules-pause").await;
    let client = Client::connect_undeciding(&daemon.endpoint, "e2e-conv").await;

    // The agent asks to run the tests; the person allows it for the session.
    let started = client
        .ok(
            methods::SESSION_START,
            json!({ "projectRoot": root, "instruction": RUN_THE_TESTS, "detach": true }),
        )
        .await;
    let first = started["sessionId"].as_str().expect("an id").to_string();
    let request = client.pending(1).await.remove(0);
    let rule = offer(&request, "session").clone();
    assert_eq!(rule["commandPrefix"], "npm test", "{rule:#}");
    let decided = client.decide(&request, Some(&rule)).await;
    assert_eq!(decided["status"], "applied", "{decided:#}");
    assert!(
        decided["ruleFile"].is_null(),
        "written nowhere: {decided:#}"
    );
    pause(&client, &root, &first, &first).await;

    // The conversation is resumed, the daemon never having stopped: the agent
    // runs the tests again and nobody is asked.
    let second = ask_again(&client, &root, &first).await;
    let events = client
        .until_logged(&root, &second, "a decision", |e| {
            e["type"] == "permission_decided"
        })
        .await;
    let decision = &of_type(&events, "permission_decided")[0]["payload"];
    assert_eq!(decision["decidedBy"], "rule", "{decision:#}");
    assert_eq!(decision["rule"], rule, "by the rule of the conversation");
    assert_eq!(decision["denied"], false);
    assert!(client.pending(0).await.is_empty());
    // It is one of the rules that reach the new stretch, and it can be taken
    // back there like any rule of a session.
    let governing = client
        .ok(methods::PERMISSION_RULES, json!({ "sessionId": second }))
        .await;
    assert_eq!(
        governing["rules"],
        json!([{ "rule": rule }]),
        "{governing:#}"
    );
    // The log of the new stretch was given no rule to say: the rule came from
    // the daemon's memory.
    assert!(
        of_type(&events, "permission_rule_added").is_empty(),
        "{events:#?}"
    );
    pause(&client, &root, &first, &second).await;

    // Another conversation of the same project is not reached by it.
    let other = client
        .ok(
            methods::SESSION_START,
            json!({ "projectRoot": root, "instruction": RUN_THE_TESTS, "detach": true }),
        )
        .await;
    let other = other["sessionId"].as_str().expect("an id").to_string();
    let asked = client.pending(1).await.remove(0);
    assert_eq!(asked["sessionId"], other.as_str(), "{asked:#}");
    client.decide(&asked, None).await;
    pause(&client, &root, &other, &other).await;

    // And it survives a second pause: it was kept again when the stretch ended.
    let third = ask_again(&client, &root, &first).await;
    let events = client
        .until_logged(&root, &third, "a decision", |e| {
            e["type"] == "permission_decided"
        })
        .await;
    assert_eq!(
        of_type(&events, "permission_decided")[0]["payload"]["decidedBy"],
        "rule"
    );
    pause(&client, &root, &first, &third).await;
    client.close();
    daemon.stop();

    // The daemon restarts. The logs still name the rule; the rule is gone.
    let daemon = Daemon::spawn_at("rules-pause-2", "rules-pause").await;
    let client = Client::connect_undeciding(&daemon.endpoint, "e2e-conv").await;
    let named = client.log(&root, &first).await;
    assert_eq!(
        of_type(&named, "permission_rule_added")[0]["payload"]["rule"],
        rule,
        "a line of the log names it"
    );
    let fourth = ask_again(&client, &root, &first).await;
    let asked = client.pending(1).await.remove(0);
    assert_eq!(
        asked["sessionId"],
        fourth.as_str(),
        "and it grants nothing: a person is asked again"
    );
    let governing = client
        .ok(methods::PERMISSION_RULES, json!({ "sessionId": fourth }))
        .await;
    assert_eq!(governing["rules"], json!([]), "{governing:#}");
    client.decide(&asked, None).await;
    pause(&client, &root, &first, &fourth).await;

    client.close();
    daemon.stop();
    let _ = std::fs::remove_dir_all(&root);
}

#[tokio::test]
async fn a_rule_taken_back_before_the_pause_does_not_come_back() {
    let root = project("rules-forgotten");
    let daemon = Daemon::spawn("rules-forgotten").await;
    let client = Client::connect_undeciding(&daemon.endpoint, "e2e-conv").await;
    let started = client
        .ok(
            methods::SESSION_START,
            json!({ "projectRoot": root, "instruction": RUN_THE_TESTS, "detach": true }),
        )
        .await;
    let first = started["sessionId"].as_str().expect("an id").to_string();
    let request = client.pending(1).await.remove(0);
    let rule = offer(&request, "session").clone();
    client.decide(&request, Some(&rule)).await;
    client
        .until_state(&root, &first, "waiting_instruction")
        .await;
    let forgotten = client
        .ok(
            methods::PERMISSION_FORGET,
            json!({ "sessionId": first, "rule": rule }),
        )
        .await;
    assert_eq!(forgotten["forgotten"], true);
    pause(&client, &root, &first, &first).await;

    let second = ask_again(&client, &root, &first).await;
    let asked = client.pending(1).await.remove(0);
    assert_eq!(
        asked["sessionId"],
        second.as_str(),
        "it asks again: {asked:#}"
    );
    client.decide(&asked, None).await;
    pause(&client, &root, &first, &second).await;

    client.close();
    daemon.stop();
    let _ = std::fs::remove_dir_all(&root);
}
