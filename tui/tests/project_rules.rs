// SPDX-License-Identifier: Apache-2.0

//! The rules a repository brings, from the terminal
//! (reglas-de-un-repositorio-ajeno): `projects rules` lists them with where each
//! stands and the fingerprint of what it listed, `projects accept` accepts what
//! was read and refuses with exit 12 when the file changed since, and
//! `projects withdraw` takes an acceptance back. An in-process daemon, the
//! scripted `mock-agent`, and a temporary fixture: never this repository,
//! never a real agent, never the network.
//!
//! One test in phases: it clears a process-global environment variable.

mod common;

use std::path::{Path, PathBuf};
use std::time::Duration;

use serde_json::{Value, json};

use meltemi_client::rpc::Peer;
use meltemi_proto::{InitializeParams, PROTOCOL_VERSION, PeerInfo, methods};

use common::{mock_agent_bin, spawn_daemon};

/// Three rules that allow without asking and one that denies, as a cloned
/// repository brings them.
const RULES: &str = "[[rule]]\neffect = \"allow\"\ntool = \"execute\"\ncommand-prefix = \"npm test\"\nexact = true\n\n\
                     [[rule]]\neffect = \"allow\"\ntool = \"edit\"\npath-prefix = \"src/\"\n\n\
                     [[rule]]\neffect = \"allow\"\ntool = \"execute\"\n\n\
                     [[rule]]\neffect = \"deny\"\ntool = \"execute\"\ncommand-prefix = \"git push\"\n";

fn fixture() -> PathBuf {
    let mock = mock_agent_bin();
    assert!(mock.exists(), "run `cargo build --workspace` first");
    let root = std::env::temp_dir().join(format!("meltemi-cli-rules-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join(".meltemi")).unwrap();
    std::fs::write(
        root.join(".meltemi/config.toml"),
        format!(
            "[agent]\ncommand = ['{}']\n",
            mock.display().to_string().replace('\\', "/")
        ),
    )
    .unwrap();
    std::fs::write(root.join(".meltemi/permissions.toml"), RULES).unwrap();
    root
}

/// Runs one command line through the shipped grammar and dispatch.
async fn run(endpoint: &str, line: &[&str]) -> (i32, String, String) {
    let args: Vec<String> = line.iter().map(|arg| (*arg).to_string()).collect();
    let plan = meltemi::cli::plan(&args, false);
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let code = tokio::time::timeout(
        Duration::from_secs(60),
        meltemi::dispatch(plan, endpoint, false, &mut out, &mut err),
    )
    .await
    .expect("the command answered");
    (
        code,
        String::from_utf8(out).unwrap(),
        String::from_utf8(err).unwrap(),
    )
}

async fn client(endpoint: &str) -> Peer {
    let stream = meltemi_client::transport::connect(endpoint)
        .await
        .expect("the test daemon accepts");
    let (peer, mut incoming) = Peer::start(stream);
    tokio::spawn(async move { while incoming.recv().await.is_some() {} });
    peer.request(
        methods::INITIALIZE,
        &InitializeParams {
            protocol_version: PROTOCOL_VERSION,
            client: PeerInfo {
                name: "rules-e2e".into(),
                version: "0".into(),
            },
        },
    )
    .await
    .expect("initialize");
    peer
}

/// Starts a session that asks to run `command` in autonomous mode and waits
/// until its request is decided or waits, answering with its id.
async fn ask_to_run(peer: &Peer, root: &Path, command: &str) -> String {
    let started = peer
        .request(
            methods::SESSION_START,
            &json!({
                "projectRoot": root,
                "instruction": format!("do it\nCOMMAND: {command}"),
                "mode": "autonomous",
                "detach": true
            }),
        )
        .await
        .expect("session/start");
    started["sessionId"].as_str().expect("an id").to_string()
}

/// The decisions a session's log holds, once there are `count` of them.
async fn decisions(peer: &Peer, root: &Path, session: &str, count: usize) -> Vec<Value> {
    for _ in 0..400 {
        let log = peer
            .request(
                methods::SESSION_LOG,
                &json!({ "projectRoot": root, "sessionId": session, "limit": 1000 }),
            )
            .await
            .expect("the log");
        let found: Vec<Value> = log["lines"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|line| serde_json::from_str::<Value>(line.as_str()?).ok())
            .filter(|event| event["type"] == "permission_decided")
            .map(|event| event["payload"].clone())
            .collect();
        if found.len() >= count {
            return found;
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    panic!("{count} decisions were never recorded")
}

/// The requests waiting for a person, once there are `count`.
async fn waiting(peer: &Peer, count: usize) -> Vec<Value> {
    for _ in 0..400 {
        let queue = peer
            .request(methods::PERMISSION_PENDING, &json!({}))
            .await
            .expect("the queue");
        let pending = queue["pending"].as_array().cloned().unwrap_or_default();
        if pending.len() == count {
            return pending;
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    panic!("{count} requests never waited")
}

/// The fingerprint `projects rules` ends with.
fn fingerprint_of(listed: &str) -> String {
    listed
        .lines()
        .find_map(|line| line.strip_prefix("accept what you have read: meltemi projects accept "))
        .and_then(|rest| rest.split_whitespace().nth(1))
        .unwrap_or_else(|| panic!("a fingerprint: {listed}"))
        .to_string()
}

#[tokio::test]
async fn the_terminal_lists_accepts_and_withdraws_the_rules_a_project_brings() {
    // SAFETY: the only test of this binary.
    unsafe {
        std::env::remove_var("MELTEMI_AGENT_COMMAND");
    }
    let root = fixture();
    let root_text = root.display().to_string();
    let (endpoint, daemon) = spawn_daemon("cli-rules").await;
    let peer = client(&endpoint).await;

    // Scenario: projects rules dice el estado de cada regla
    let (code, listed, err) = run(&endpoint, &["projects", "rules", &root_text]).await;
    assert_eq!(code, 0, "{err}");
    assert!(
        listed.starts_with(".meltemi/permissions.toml · 3 waiting · 0 accepted · 1 restriction"),
        "{listed}"
    );
    assert!(
        listed.contains(
            "   1  waiting     allow tool execute, the command `npm test` and no other (new)"
        ),
        "{listed}"
    );
    assert!(
        listed.contains(
            "   3  waiting  !  allow tool execute — names no command and no path: every command"
        ),
        "{listed}"
    );
    assert!(
        listed.contains("   4  always      deny tool execute, commands starting with `git push`"),
        "{listed}"
    );
    let fingerprint = fingerprint_of(&listed);
    assert_eq!(fingerprint.len(), 16, "{listed}");
    let (code, json, _) = run(&endpoint, &["projects", "rules", &root_text, "--json"]).await;
    assert_eq!(code, 0);
    let json: Value = serde_json::from_str(&json).expect("one object");
    assert_eq!(json["fingerprint"], fingerprint.as_str());
    assert_eq!(json["rules"][2]["broad"], true);

    // Nothing waiting governs: the command asks.
    let session = ask_to_run(&peer, &root, "npm test").await;
    let request = waiting(&peer, 1).await.remove(0);
    assert_eq!(request["sessionId"], session.as_str());
    peer.request(
        methods::PERMISSION_DECIDE,
        &json!({ "requestId": request["requestId"], "optionId": "reject" }),
    )
    .await
    .expect("decided");

    // Scenario: accept con una huella vieja no acepta
    std::fs::write(
        root.join(".meltemi/permissions.toml"),
        format!("{RULES}\n[[rule]]\neffect = \"allow\"\ntool = \"fetch\"\n"),
    )
    .unwrap();
    let (code, out, err) = run(
        &endpoint,
        &["projects", "accept", &root_text, &fingerprint, "1"],
    )
    .await;
    assert_eq!(code, 12, "{out}{err}");
    assert!(err.contains("list them again"), "{err}");
    let (_, relisted, _) = run(&endpoint, &["projects", "rules", &root_text]).await;
    assert!(
        relisted.contains("4 waiting · 0 accepted"),
        "nothing was accepted: {relisted}"
    );
    std::fs::write(root.join(".meltemi/permissions.toml"), RULES).unwrap();

    // Scenario: accept hace regir la regla
    let (_, listed, _) = run(&endpoint, &["projects", "rules", &root_text]).await;
    let fingerprint = fingerprint_of(&listed);
    let (code, out, err) = run(
        &endpoint,
        &["projects", "accept", &root_text, &fingerprint, "1"],
    )
    .await;
    assert_eq!(code, 0, "{out}{err}");
    assert!(out.starts_with("accepted 1 rule on this machine"), "{out}");
    assert!(out.contains("2 still wait"), "{out}");
    let session = ask_to_run(&peer, &root, "npm test").await;
    let decided = decisions(&peer, &root, &session, 1).await;
    assert_eq!(decided[0]["decidedBy"], "rule", "{decided:#?}");
    assert_eq!(decided[0]["rule"]["commandPrefix"], "npm test");
    // The others keep waiting.
    let session = ask_to_run(&peer, &root, "rm -rf build").await;
    let request = waiting(&peer, 1).await.remove(0);
    assert_eq!(request["sessionId"], session.as_str());
    peer.request(
        methods::PERMISSION_DECIDE,
        &json!({ "requestId": request["requestId"], "optionId": "reject" }),
    )
    .await
    .expect("decided");

    // A number that is not waiting is not accepted; one that is not there
    // neither.
    let (_, listed, _) = run(&endpoint, &["projects", "rules", &root_text]).await;
    assert!(
        listed.contains("   1  accepted    allow tool execute, the command `npm test`"),
        "{listed}"
    );
    let fingerprint = fingerprint_of(&listed);
    for numbers in [["4"], ["9"]] {
        let mut line = vec![
            "projects",
            "accept",
            root_text.as_str(),
            fingerprint.as_str(),
        ];
        line.extend(numbers);
        let (code, _, err) = run(&endpoint, &line).await;
        assert_eq!(code, 2, "{err}");
    }

    // `rules <session>` says what waits.
    let session = ask_to_run(&peer, &root, "make").await;
    let request = waiting(&peer, 1).await.remove(0);
    let (code, said, _) = run(&endpoint, &["rules", &session]).await;
    assert_eq!(code, 0);
    assert!(
        said.contains("2 rules of the project wait for your acceptance and govern nothing here"),
        "{said}"
    );
    peer.request(
        methods::PERMISSION_DECIDE,
        &json!({ "requestId": request["requestId"], "optionId": "reject" }),
    )
    .await
    .expect("decided");

    // Withdrawn, the command asks again.
    let (code, out, err) = run(&endpoint, &["projects", "withdraw", &root_text, "1"]).await;
    assert_eq!(code, 0, "{out}{err}");
    assert!(out.starts_with("withdrawn 1 rule"), "{out}");
    let session = ask_to_run(&peer, &root, "npm test").await;
    let request = waiting(&peer, 1).await.remove(0);
    assert_eq!(request["sessionId"], session.as_str());
    peer.request(
        methods::PERMISSION_DECIDE,
        &json!({ "requestId": request["requestId"], "optionId": "reject" }),
    )
    .await
    .expect("decided");

    // The listing of projects says what waits.
    let (_, projects, _) = run(&endpoint, &["projects"]).await;
    // The withdrawn one was seen; the other two nobody accepted or left.
    assert!(projects.contains("3 rules waiting (2 new)"), "{projects}");

    peer.close();
    daemon.abort();
    let _ = std::fs::remove_dir_all(&root);
}
