// SPDX-License-Identifier: Apache-2.0

//! End-to-end mapping of the verbs of a configuration (vincular-suscripciones
//! 3.1, flota-en-arbol 3.3): `link` creates one by a free name and prints how
//! to sign in to it, `--dry-run` says the identifier and creates nothing,
//! `rename` changes the name and keeps the identifier, `fleet` lists each one
//! under its agent, and `unlink` of a hand-written profile carries the daemon's
//! refusal — the CLI's command layer against an ephemeral in-process daemon
//! whose config dir this test owns.

mod common;

use tokio::sync::mpsc;

use meltemi::cli::Command;
use meltemi::run::execute;
use meltemid::server::{DaemonState, serve_until_shutdown};
use meltemid::transport::Listener;

fn test_endpoint(tag: &str) -> String {
    #[cfg(windows)]
    {
        format!(r"\\.\pipe\meltemi-submap-{}-{tag}", std::process::id())
    }
    #[cfg(unix)]
    {
        std::env::temp_dir()
            .join(format!("meltemi-submap-{}-{tag}.sock", std::process::id()))
            .to_string_lossy()
            .into_owned()
    }
}

/// An ephemeral daemon whose config dir carries a registry with one linkable
/// provider (the mock binary need not exist: linking is detection-free).
async fn spawn(tag: &str) -> (String, std::path::PathBuf, tokio::task::JoinHandle<()>) {
    let base = std::env::temp_dir().join(format!("meltemi-submap-{}-{tag}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    std::fs::create_dir_all(base.join("data")).unwrap();
    std::fs::create_dir_all(base.join("config")).unwrap();
    let registry = base.join("config").join("registry.toml");
    std::fs::write(
        &registry,
        "version = \"submap\"\n\n[[agents]]\nid = \"provider-a\"\nname = \"Provider A\"\nlevel = 1\nbin = \"provider-a\"\nauth-context-var = \"PROVIDER_CONTEXT_DIR\"\nlogin-hint = \"provider-a login\"\n",
    )
    .unwrap();
    std::fs::write(
        base.join("config").join("config.toml"),
        format!(
            "[fleet]\nregistry = '{}'\n\n[[fleet.profile]]\nname = \"manual\"\nagent = \"provider-a\"\nenv = {{ PROVIDER_CONTEXT_DIR = '/home/u/ctx/manual' }}\n",
            registry.display().to_string().replace('\\', "/")
        ),
    )
    .unwrap();
    let endpoint = test_endpoint(tag);
    let listener = Listener::bind(&endpoint).await.expect("bind");
    let (shutdown_tx, shutdown_rx) = mpsc::channel(1);
    let state = DaemonState::new(base.join("data"), base.join("config"), shutdown_tx);
    let handle = tokio::spawn(serve_until_shutdown(listener, state, shutdown_rx));
    (endpoint, base, handle)
}

/// `link` with nothing but an agent and a name.
fn link(name: &str) -> Command {
    Command::Link {
        agent: "provider-a".into(),
        name: name.into(),
        id: None,
        dry_run: false,
    }
}

#[tokio::test]
async fn link_creates_by_a_free_name_and_says_how_to_sign_in() {
    // Scenario: link crea con un nombre libre y dice cómo iniciar sesión
    // Scenario: Varias palabras forman un solo nombre
    let (endpoint, base, handle) = spawn("link").await;

    let outcome = execute(link("Trabajo"), &endpoint, false)
        .await
        .expect("link succeeds");
    // The configuration is confirmed by its name AND its identifier.
    assert!(
        outcome
            .human
            .starts_with("created \"Trabajo\" (trabajo) for provider-a"),
        "{}",
        outcome.human
    );
    // How to sign in is printed in both shells: the one thing the user must run.
    assert!(
        outcome.human.contains("$env:PROVIDER_CONTEXT_DIR")
            && outcome.human.contains("PROVIDER_CONTEXT_DIR='"),
        "the composed gesture is the output's point: {}",
        outcome.human
    );
    assert!(outcome.human.contains("provider-a login"));
    assert_eq!(outcome.json["gesture"]["var"], "PROVIDER_CONTEXT_DIR");

    // Several words are one name: it reaches the daemon exactly as written,
    // capitals and spaces, and the daemon derives the identifier.
    let outcome = execute(link("Cuenta del trabajo"), &endpoint, false)
        .await
        .expect("link succeeds");
    assert_eq!(outcome.json["label"], "Cuenta del trabajo");
    assert_eq!(outcome.json["profile"], "cuenta-del-trabajo");
    assert!(
        outcome
            .human
            .starts_with("created \"Cuenta del trabajo\" (cuenta-del-trabajo) for provider-a"),
        "{}",
        outcome.human
    );
    let stored = std::fs::read_to_string(base.join("config").join("subscriptions.toml")).unwrap();
    assert!(
        stored.contains("label = \"Cuenta del trabajo\""),
        "{stored}"
    );

    // `--id` fixes the identifier, and the name stays the person's.
    let outcome = execute(
        Command::Link {
            agent: "provider-a".into(),
            name: "Cliente «A»".into(),
            id: Some("cliente-a".into()),
            dry_run: false,
        },
        &endpoint,
        false,
    )
    .await
    .expect("link succeeds");
    assert_eq!(outcome.json["profile"], "cliente-a");
    assert_eq!(outcome.json["label"], "Cliente «A»");

    handle.abort();
    let _ = std::fs::remove_dir_all(&base);
}

#[tokio::test]
async fn link_dry_run_says_the_identifier_and_creates_nothing() {
    // Scenario: link --dry-run no crea nada
    let (endpoint, base, handle) = spawn("dry-run").await;
    let dry = |name: &str, id: Option<&str>| Command::Link {
        agent: "provider-a".into(),
        name: name.into(),
        id: id.map(str::to_string),
        dry_run: true,
    };

    let outcome = execute(dry("Cuenta del trabajo", None), &endpoint, false)
        .await
        .expect("the query answers");
    assert_eq!(
        outcome.human,
        "would create \"Cuenta del trabajo\" (cuenta-del-trabajo) for provider-a — nothing was created"
    );
    assert_eq!(outcome.json["dryRun"], true);
    // With `--id` too, against a daemon that knows the query.
    let outcome = execute(dry("Cuenta del trabajo", Some("otra")), &endpoint, false)
        .await
        .expect("the query answers");
    assert!(outcome.human.contains("(otra)"), "{}", outcome.human);

    // `fleet` lists no new configuration afterwards, and nothing is on disk.
    let fleet = execute(Command::Fleet, &endpoint, false)
        .await
        .expect("fleet succeeds");
    for id in ["cuenta-del-trabajo", "otra"] {
        assert!(
            !fleet.json["agents"]
                .as_array()
                .unwrap()
                .iter()
                .any(|agent| agent["id"] == id),
            "`{id}` was created by a dry run"
        );
        assert!(!fleet.human.contains(id), "{}", fleet.human);
    }
    assert!(!base.join("data").join("subscriptions").exists());
    assert!(!base.join("config").join("subscriptions.toml").exists());

    // A folder left by a configuration that was removed is said before it is
    // reused.
    execute(link("Cuenta del trabajo"), &endpoint, false)
        .await
        .expect("link succeeds");
    execute(
        Command::Unlink {
            name: "cuenta-del-trabajo".into(),
        },
        &endpoint,
        false,
    )
    .await
    .expect("unlink succeeds");
    let outcome = execute(dry("Cuenta del trabajo", None), &endpoint, false)
        .await
        .expect("the query answers");
    assert!(
        outcome
            .human
            .contains("it would reuse the folder left by an earlier configuration"),
        "{}",
        outcome.human
    );

    handle.abort();
    let _ = std::fs::remove_dir_all(&base);
}

#[tokio::test]
async fn a_dry_run_never_hands_an_identifier_to_a_daemon_that_would_create_it() {
    // Scenario: link --dry-run no crea nada
    // A daemon that predates the query ignores `dryRun`: given an identifier
    // it would create the configuration. So the identifier is only sent after
    // the daemon has answered the query without one — and this daemon refuses
    // that as malformed, the way one that requires `name` does.
    use meltemi_client::transport::Listener;
    let endpoint = common::test_endpoint("old-daemon");
    let mut listener = Listener::bind(&endpoint).await.expect("bind");
    let command = tokio::spawn({
        let endpoint = endpoint.clone();
        async move {
            execute(
                Command::Link {
                    agent: "provider-a".into(),
                    name: "Trabajo".into(),
                    id: Some("trabajo".into()),
                    dry_run: true,
                },
                &endpoint,
                false,
            )
            .await
        }
    });
    let mut daemon = common::FakeDaemon::accept(&mut listener).await;
    daemon.initialize().await;
    let asked = daemon
        .refuse(
            meltemi_proto::methods::SUBSCRIPTION_LINK,
            -32602,
            "invalid params: subscription/link: missing field `name`",
        )
        .await;
    assert!(
        asked.get("name").is_none() && asked["dryRun"] == true && asked["label"] == "Trabajo",
        "the first question carries no identifier: {asked}"
    );
    let error = command
        .await
        .expect("the command ends")
        .expect_err("an older daemon cannot answer a dry run");
    assert_eq!(error.exit, meltemi::exit::ExitCode::Contract);
    assert!(
        error.message.contains("predates `--dry-run`"),
        "{}",
        error.message
    );
    // And nothing with an identifier was sent after the refusal.
    if let Some(next) = daemon.next_request().await {
        assert_ne!(
            next["method"],
            meltemi_proto::methods::SUBSCRIPTION_LINK,
            "the identifier reached a daemon that would have created it: {next}"
        );
    }
}

#[tokio::test]
async fn rename_changes_the_name_and_fleet_lists_it_under_its_agent() {
    // Scenario: rename cambia el nombre y conserva el identificador
    // Scenario: Las configuraciones se listan bajo su agente
    // Scenario: La salida para máquinas no cambia de forma
    let (endpoint, base, handle) = spawn("rename").await;
    execute(link("Trabajo"), &endpoint, false)
        .await
        .expect("link succeeds");
    execute(link("Personal"), &endpoint, false)
        .await
        .expect("link succeeds");

    let outcome = execute(
        Command::Rename {
            id: "trabajo".into(),
            name: "Cliente A".into(),
        },
        &endpoint,
        false,
    )
    .await
    .expect("rename succeeds");
    assert_eq!(
        outcome.human,
        "renamed trabajo to \"Cliente A\" — its identifier and its folder do not change"
    );
    assert_eq!(outcome.json["profile"], "trabajo");

    // `fleet` lists «Cliente A» with the identifier `trabajo`, under its agent
    // and beside its other configurations, each with name and identifier.
    let fleet = execute(Command::Fleet, &endpoint, false)
        .await
        .expect("fleet succeeds");
    let lines: Vec<&str> = fleet.human.lines().collect();
    let agent = lines
        .iter()
        .position(|line| line.contains("Provider A"))
        .unwrap_or_else(|| panic!("the agent is listed:\n{}", fleet.human));
    let under: Vec<String> = lines[agent + 1..]
        .iter()
        .take_while(|line| line.starts_with("      "))
        .map(|line| line.split_whitespace().collect::<Vec<_>>().join(" "))
        .collect();
    assert!(
        under.contains(&"Cliente A (trabajo) account".to_string())
            && under.contains(&"Personal (personal) account".to_string())
            && under.contains(&"manual written by hand".to_string()),
        "the configurations are listed under their agent: {under:?}\n{}",
        fleet.human
    );
    assert!(
        !fleet.human.contains("cliente-a"),
        "renaming made no new identifier"
    );
    // The agents that are not installed come after, grouped.
    assert!(lines[0].contains("not installed"), "{}", lines[0]);

    // For machines the answer is `fleet/list` itself: one object, its agents a
    // flat array, nothing grouped.
    let agents = fleet.json["agents"].as_array().expect("a flat array");
    assert!(fleet.json["registryVersion"].is_string());
    let row = agents
        .iter()
        .find(|agent| agent["id"] == "trabajo")
        .expect("the configuration is a row of the answer");
    assert_eq!(row["displayName"], "Cliente A");
    assert_eq!(row["underlyingAgent"], "provider-a");
    assert_eq!(row["origin"], "managed");
    assert!(
        agents.iter().all(|agent| agent.get("configs").is_none()),
        "the machine answer is not the tree"
    );
    let mut out = Vec::new();
    meltemi::output::render_outcome(&fleet, meltemi::format::Format::Json, &mut out).unwrap();
    let printed = String::from_utf8(out).unwrap();
    assert_eq!(printed.trim().lines().count(), 1, "one line, one object");
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(printed.trim()).unwrap(),
        fleet.json
    );

    handle.abort();
    let _ = std::fs::remove_dir_all(&base);
}

#[tokio::test]
async fn unlink_of_a_hand_written_profile_refuses_with_the_remedy() {
    // Scenario: unlink de un vínculo manual rehúsa con remedio
    let (endpoint, base, handle) = spawn("manual").await;

    let error = execute(
        Command::Unlink {
            name: "manual".into(),
        },
        &endpoint,
        false,
    )
    .await
    .expect_err("a hand-written profile is not the store's to remove");
    assert_eq!(
        error.exit,
        meltemi::exit::ExitCode::Contract,
        "the refusal is a contract error"
    );
    assert!(
        error.message.contains("config.toml"),
        "the daemon's remedy travels with the refusal: {}",
        error.message
    );

    handle.abort();
    let _ = std::fs::remove_dir_all(&base);
}
