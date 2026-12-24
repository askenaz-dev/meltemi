// SPDX-License-Identifier: Apache-2.0

//! The cause of a failure, through the real chain (conversacion-que-continua
//! design D7): the daemon pilots the **real** `meltemi-codex-acp` adapter, and
//! the provider's CLI the adapter is told to launch does not exist. The
//! refusal the adapter words — its class, its layer, its detail and its remedy
//! — has to reach the session's log as it was written.
//!
//! One test in this binary, because it points the adapter at its provider
//! through a variable of this process, which the daemon it runs inherits. No
//! provider is run and nothing touches the network.

mod conversacion_support;

use serde_json::json;

use conversacion_support::{Client, Daemon, fresh_root, of_type, workspace_bin, write_config};
use meltemi_proto::methods;

// Scenario: La causa del adaptador llega entera
#[tokio::test]
async fn the_adapters_own_refusal_reaches_the_log_as_it_was_written() {
    let adapter = workspace_bin("meltemi-codex-acp");
    let missing =
        std::env::temp_dir().join(format!("meltemi-no-such-provider-{}", std::process::id()));
    // SAFETY: the only test of this binary; set before any process is launched.
    unsafe {
        std::env::set_var("MELTEMI_CODEX_BIN", &missing);
        std::env::remove_var("MELTEMI_AGENT_COMMAND");
    }
    let root = fresh_root("fail-adapter");
    write_config(
        &root,
        &format!(
            "[agent]\ncommand = ['{}']\n",
            adapter.display().to_string().replace('\\', "/")
        ),
    );

    let daemon = Daemon::spawn("fail-adapter").await;
    let client = Client::connect(&daemon.endpoint, "e2e-conv").await;
    client
        .call(
            methods::SESSION_START,
            json!({ "projectRoot": root, "instruction": "look around" }),
        )
        .await
        .expect_err("the adapter has no provider to launch");

    let sessions = client.sessions(&root).await;
    let events = client
        .log(&root, sessions[0]["sessionId"].as_str().expect("an id"))
        .await;
    let error = &of_type(&events, "error")[0]["payload"];
    let cause = &error["cause"];
    assert_eq!(cause["kind"], "provider_cli_not_launchable", "{error:#}");
    for field in ["layer", "detail", "remedy"] {
        assert!(
            cause[field].as_str().is_some_and(|text| !text.is_empty()),
            "the adapter's `{field}` arrived: {error:#}"
        );
    }
    // It never got as far as a turn: no prompt went out.
    assert!(
        matches!(error["phase"].as_str(), Some("handshake" | "open")),
        "{error:#}"
    );
    assert!(of_type(&events, "prompt_sent").is_empty(), "{events:#?}");
    // The instruction is still on the record, as unsent.
    assert_eq!(
        of_type(&events, "instruction_unsent").len(),
        1,
        "{events:#?}"
    );

    client.close();
    daemon.stop();
    let _ = std::fs::remove_dir_all(&root);
}
