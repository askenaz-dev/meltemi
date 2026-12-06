// SPDX-License-Identifier: Apache-2.0

//! The updater against a real daemon (actualizar-desde-el-cliente 2.4, 5.2).
//!
//! The core replacement asks the local daemon which sessions are alive before
//! it stops it. The unit tests use a fake daemon; this one serves the real
//! protocol, which pushes every session's state the moment a client
//! initializes — the push that once made the updater's connection stop reading
//! and report no live sessions at all.

use std::time::Duration;

use meltemi_client::updates::apply::{Daemon, LocalDaemon};
use meltemi_proto::SessionState;
use meltemid::server::{DaemonState, serve_until_shutdown};
use meltemid::transport::Listener;
use tokio::sync::mpsc;

fn test_endpoint(tag: &str) -> String {
    #[cfg(windows)]
    {
        format!(r"\\.\pipe\meltemid-actualizar-{}-{tag}", std::process::id())
    }
    #[cfg(unix)]
    {
        std::env::temp_dir()
            .join(format!(
                "meltemid-actualizar-{}-{tag}.sock",
                std::process::id()
            ))
            .to_string_lossy()
            .into_owned()
    }
}

// Scenario: Una sesión viva detiene la actualización del núcleo
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_updater_names_the_live_sessions_and_then_stops_the_daemon() {
    let endpoint = test_endpoint("live");
    let listener = Listener::bind(&endpoint).await.expect("bind");
    let (shutdown_tx, shutdown_rx) = mpsc::channel(1);
    let state = DaemonState::for_test("actualizar-live", shutdown_tx);
    state
        .sessions
        .register("s-live-0001", vec!["mock".into()], "/repo-a".into())
        .await;
    state
        .sessions
        .set_state("s-live-0001", SessionState::Active)
        .await;
    state
        .sessions
        .register("s-wait-0002", vec!["mock".into()], "/repo-b".into())
        .await;
    state.sessions.begin_waiting("s-wait-0002").await;
    let daemon = tokio::spawn(serve_until_shutdown(listener, state.clone(), shutdown_rx));

    let at = endpoint.clone();
    let mut live = tokio::task::spawn_blocking(move || LocalDaemon::at(&at).live_sessions())
        .await
        .expect("the question ran")
        .expect("a daemon that answers says which sessions are alive");
    live.sort();
    assert_eq!(live, ["s-live-0", "s-wait-0"], "both sessions would end");

    let at = endpoint.clone();
    let stopped = tokio::task::spawn_blocking(move || LocalDaemon::at(&at).stop())
        .await
        .expect("the stop ran");
    assert_eq!(stopped, Ok(()));
    tokio::time::timeout(Duration::from_secs(10), daemon)
        .await
        .expect("the daemon stops when the updater asks")
        .expect("it ended cleanly");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn with_nobody_answering_nothing_is_alive_and_nothing_needs_stopping() {
    let at = test_endpoint("nobody");
    let (live, stopped) = tokio::task::spawn_blocking(move || {
        let mut daemon = LocalDaemon::at(&at);
        (daemon.live_sessions(), daemon.stop())
    })
    .await
    .expect("the questions ran");
    assert_eq!(live, Ok(Vec::new()));
    assert_eq!(stopped, Ok(()));
}
