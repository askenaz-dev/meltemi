// SPDX-License-Identifier: Apache-2.0

//! End-to-end tests of subscription linking (vincular-suscripciones), driving
//! an ephemeral daemon over the real transport:
//!
//! - linking creates the profile, the catalog lists it, and a dispatched
//!   session resolves the underlying binary UNDER the linked context (proven
//!   by the mock echoing the exact variable the registry declared);
//! - the composed login gesture travels whole and the context directory is
//!   created empty;
//! - refusals: no declared variable, invalid name, taken name, and unlinking
//!   a hand-written profile;
//! - unlinking never touches the context directory.
//!
//! Runs against temporary fixtures and the CI `mock-agent`, never this repo,
//! never real agents, never the network.

use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::json;
use tokio::sync::mpsc;

use meltemi_proto::{InitializeParams, PROTOCOL_VERSION, PeerInfo, methods};
use meltemid::rpc::Peer;
use meltemid::server::{DaemonState, serve_until_shutdown};
use meltemid::transport::{Listener, connect};

fn mock_agent_dir() -> PathBuf {
    let mut dir = std::env::current_exe().expect("current exe");
    dir.pop();
    if dir.ends_with("deps") {
        dir.pop();
    }
    dir
}

/// A candidate path is a FILE: the binary itself, never the directory holding
/// it. A directory candidate resolves to nothing on every platform — Windows
/// only appears to work because cargo puts the target dir on the test
/// process's PATH there, which is why a green local run says nothing about
/// Linux and macOS (same trap as `e2e_flota.rs`).
fn mock_agent_candidate() -> String {
    mock_agent_dir()
        .join(if cfg!(windows) {
            "mock-agent.exe"
        } else {
            "mock-agent"
        })
        .display()
        .to_string()
        .replace('\\', "/")
}

fn git(dir: &Path, args: &[&str]) {
    let out = Command::new("git")
        .args(args)
        .current_dir(dir)
        .output()
        .unwrap_or_else(|e| panic!("git {args:?}: {e}"));
    assert!(
        out.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
}

/// A registry whose provider declares `MELTEMI_MOCK_MARKER` as its auth
/// context variable. The mock echoes that variable into its artifact, so the
/// dispatched turn PROVES the linked context reached the subprocess.
fn fixture(tag: &str) -> PathBuf {
    let root = std::env::temp_dir().join(format!("meltemi-e2e-subs-{}-{tag}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join(".meltemi/changes/dark-mode")).unwrap();
    let mock_candidate = mock_agent_candidate();
    std::fs::write(
        root.join(".meltemi/registry.toml"),
        format!(
            "version = \"subs-e2e\"\n\n\
             [[agents]]\nid = \"provider-a\"\nname = \"Provider A\"\nlevel = 1\nbin = \"mock-agent\"\nacp-args = []\ncandidate-paths = ['{mock_candidate}']\nauth-context-var = \"MELTEMI_MOCK_MARKER\"\nlogin-hint = \"provider-a login\"\n\n\
             [[agents]]\nid = \"provider-b\"\nname = \"Provider B\"\nlevel = 1\nbin = \"mock-agent\"\nacp-args = []\ncandidate-paths = ['{mock_candidate}']\n"
        ),
    )
    .unwrap();
    std::fs::write(
        root.join(".meltemi/permissions.toml"),
        "[[rule]]\neffect = \"allow\"\n",
    )
    .unwrap();
    std::fs::write(
        root.join(".meltemi/changes/dark-mode/tasks.md"),
        "## 1. Build\n\n- [ ] 1.1 Add the toggle\n",
    )
    .unwrap();
    git(&root, &["init", "-q"]);
    git(&root, &["config", "user.email", "e2e@meltemi.test"]);
    git(&root, &["config", "user.name", "Meltemi E2E"]);
    git(&root, &["config", "commit.gpgsign", "false"]);
    git(&root, &["config", "core.autocrlf", "false"]);
    git(&root, &["add", "-A"]);
    git(&root, &["commit", "-q", "-m", "init"]);
    root
}

fn test_endpoint(tag: &str) -> String {
    #[cfg(windows)]
    {
        format!(r"\\.\pipe\meltemid-e2e-subs-{}-{tag}", std::process::id())
    }
    #[cfg(unix)]
    {
        std::env::temp_dir()
            .join(format!(
                "meltemid-e2e-subs-{}-{tag}.sock",
                std::process::id()
            ))
            .to_string_lossy()
            .into_owned()
    }
}

/// The daemon with ITS OWN config dir carrying the fixture registry override,
/// so links resolve against the fixture's providers.
async fn spawn_daemon(
    tag: &str,
    registry: &Path,
) -> (String, PathBuf, tokio::task::JoinHandle<()>) {
    let base = std::env::temp_dir().join(format!("meltemi-e2e-subsd-{}-{tag}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    std::fs::create_dir_all(base.join("data")).unwrap();
    std::fs::create_dir_all(base.join("config")).unwrap();
    std::fs::write(
        base.join("config").join("config.toml"),
        format!(
            "[fleet]\nregistry = '{}'\n",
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

async fn init_client(endpoint: &str) -> Peer {
    let stream = connect(endpoint).await.expect("connect");
    let (peer, mut incoming) = Peer::start(stream);
    tokio::spawn(async move { while incoming.recv().await.is_some() {} });
    peer.request(
        methods::INITIALIZE,
        &InitializeParams {
            protocol_version: PROTOCOL_VERSION,
            client: PeerInfo {
                name: "e2e-subs-client".into(),
                version: "0.0.0".into(),
            },
        },
    )
    .await
    .expect("initialize");
    peer
}

#[tokio::test]
async fn linking_creates_the_profile_and_a_session_honors_it() {
    // Scenario: Vincular crea el perfil y la sesión lo honra
    // Scenario: El vínculo entrega el gesto de login
    if Command::new("git").arg("--version").output().is_err() {
        eprintln!("skipping: git not on PATH");
        return;
    }
    let root = fixture("honor");
    let (endpoint, base, daemon) =
        spawn_daemon("honor", &root.join(".meltemi/registry.toml")).await;
    accept_rules_in(&base.join("config"), &root);
    let peer = init_client(&endpoint).await;

    // Link a subscription on the declaring provider.
    let linked = peer
        .request(
            methods::SUBSCRIPTION_LINK,
            &json!({ "agent": "provider-a", "name": "work" }),
        )
        .await
        .expect("link ok");
    assert_eq!(linked["profile"], "work");
    assert_eq!(linked["agent"], "provider-a");
    // The gesture travels whole, and the context directory exists, empty.
    let gesture = &linked["gesture"];
    assert_eq!(gesture["var"], "MELTEMI_MOCK_MARKER");
    let ctx = PathBuf::from(gesture["value"].as_str().unwrap());
    assert!(ctx.is_dir(), "the context dir was created");
    assert_eq!(
        std::fs::read_dir(&ctx).unwrap().count(),
        0,
        "…and created EMPTY: nothing of Meltemi's lives in a credentials dir"
    );
    assert_eq!(gesture["hint"], "provider-a login");
    assert!(
        gesture["posix"]
            .as_str()
            .unwrap()
            .contains("MELTEMI_MOCK_MARKER='")
    );
    assert!(
        gesture["powershell"]
            .as_str()
            .unwrap()
            .contains("$env:MELTEMI_MOCK_MARKER")
    );

    // The catalog lists the link as a profile row naming its agent.
    let fleet = peer
        .request(methods::FLEET_LIST, &json!({}))
        .await
        .expect("fleet ok");
    let row = fleet["agents"]
        .as_array()
        .unwrap()
        .iter()
        .find(|a| a["id"] == "work")
        .expect("the link is a catalog row");
    assert_eq!(row["source"], "profile");
    assert_eq!(row["underlyingAgent"], "provider-a");

    // And a session naming the profile resolves the underlying binary UNDER
    // the linked context: the mock echoes the variable's value — the context
    // path — into its artifact.
    let dispatched = peer
        .request(
            methods::WORKTREE_DISPATCH,
            &json!({
                "projectRoot": root.display().to_string(),
                "change": "dark-mode",
                "task": "1.1",
                "agent": "work",
            }),
        )
        .await
        .expect("dispatch ok");
    assert_eq!(dispatched["resolution"]["source"], "profile");
    assert_eq!(dispatched["resolution"]["profile"], "work");
    let worktree = PathBuf::from(dispatched["worktree"].as_str().unwrap());
    let artifact = std::fs::read_to_string(worktree.join("task-1-1.md")).unwrap();
    let expected = format!("marker={}", ctx.display());
    assert!(
        artifact.contains(&expected),
        "the linked context reached the subprocess: wanted `{expected}` in `{artifact}`"
    );

    peer.close();
    daemon.abort();
    let _ = std::fs::remove_dir_all(&root);
    let _ = std::fs::remove_dir_all(&base);
}

#[tokio::test]
async fn refusals_name_their_cause_and_their_remedy() {
    // Scenario: Vincular sin variable declarada ni indicada rehúsa
    // Scenario: La variable que indica el cliente fija el contexto
    // Scenario: El identificador inválido como ruta rehúsa
    // Scenario: Nombre ya vinculado rehúsa
    if Command::new("git").arg("--version").output().is_err() {
        eprintln!("skipping: git not on PATH");
        return;
    }
    let root = fixture("refuse");
    let (endpoint, base, daemon) =
        spawn_daemon("refuse", &root.join(".meltemi/registry.toml")).await;
    accept_rules_in(&base.join("config"), &root);
    let peer = init_client(&endpoint).await;

    // provider-b declares no variable: refuse, remedy names the manual path.
    let no_var = peer
        .request(
            methods::SUBSCRIPTION_LINK,
            &json!({ "agent": "provider-b", "name": "spare" }),
        )
        .await
        .expect_err("no declared variable refuses");
    assert_eq!(no_var.code, 2005, "{no_var}");
    // The remedy names what is missing and the way to write it by hand.
    let remedy = no_var.data.as_ref().unwrap()["remedy"].as_str().unwrap();
    assert!(
        remedy.contains("directory override") && remedy.contains("[[fleet.profile]]"),
        "{remedy}"
    );
    assert!(
        !base.join("data/subscriptions/spare").exists(),
        "and nothing was created for it"
    );

    let alternate = peer
        .request(
            methods::SUBSCRIPTION_LINK,
            &json!({"agent":"provider-b","name":"spare","contextVar":"PROVIDER_B_HOME"}),
        )
        .await
        .expect("a documented directory override can be supplied explicitly");
    assert_eq!(alternate["gesture"]["var"], "PROVIDER_B_HOME");
    assert!(
        alternate["gesture"]["posix"]
            .as_str()
            .unwrap()
            .starts_with("export PROVIDER_B_HOME=")
    );
    // The profile pins THAT variable to the context directory of the link: it
    // is what the store keeps, and what the catalog says the profile sets.
    let spare_ctx = base.join("data").join("subscriptions").join("spare");
    assert_eq!(
        PathBuf::from(alternate["gesture"]["value"].as_str().unwrap()),
        spare_ctx
    );
    let stored: toml::Value =
        toml::from_str(&std::fs::read_to_string(base.join("config/subscriptions.toml")).unwrap())
            .expect("the store is TOML");
    let spare = stored["fleet"]["profile"]
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["name"].as_str() == Some("spare"))
        .expect("the link is stored");
    assert_eq!(
        spare["env"]["PROVIDER_B_HOME"].as_str().map(PathBuf::from),
        Some(spare_ctx)
    );
    let fleet = peer
        .request(methods::FLEET_LIST, &json!({}))
        .await
        .expect("fleet ok");
    let row = fleet["agents"]
        .as_array()
        .unwrap()
        .iter()
        .find(|a| a["id"] == "spare")
        .expect("the link is a row");
    assert_eq!(row["contextVars"], json!(["PROVIDER_B_HOME"]));
    let unsafe_var = peer
        .request(
            methods::SUBSCRIPTION_LINK,
            &json!({"agent":"provider-b","name":"bad","contextVar":"HOME; echo invalid"}),
        )
        .await
        .expect_err("shell syntax isn't a variable");
    assert_eq!(unsafe_var.code, 2005);
    assert!(!base.join("data/subscriptions/bad").exists());

    // An invalid name refuses before any directory exists.
    let bad = peer
        .request(
            methods::SUBSCRIPTION_LINK,
            &json!({ "agent": "provider-a", "name": "Not A Name" }),
        )
        .await
        .expect_err("invalid name refuses");
    assert_eq!(bad.code, 2005);
    assert!(
        !base.join("data/subscriptions/Not A Name").exists(),
        "a refusal creates nothing"
    );

    // A taken name refuses with the unlink remedy.
    peer.request(
        methods::SUBSCRIPTION_LINK,
        &json!({ "agent": "provider-a", "name": "work" }),
    )
    .await
    .expect("first link ok");
    let taken = peer
        .request(
            methods::SUBSCRIPTION_LINK,
            &json!({ "agent": "provider-a", "name": "work" }),
        )
        .await
        .expect_err("taken name refuses");
    assert_eq!(taken.code, 2005);

    peer.close();
    daemon.abort();
    let _ = std::fs::remove_dir_all(&root);
    let _ = std::fs::remove_dir_all(&base);
}

#[tokio::test]
async fn unlink_leaves_the_context_behind_and_manual_profiles_alone() {
    // Scenario: Desvincular deja el contexto intacto
    // Scenario: Lo escrito a mano gana y no se desvincula por superficie
    if Command::new("git").arg("--version").output().is_err() {
        eprintln!("skipping: git not on PATH");
        return;
    }
    let root = fixture("unlink");
    let (endpoint, base, daemon) =
        spawn_daemon("unlink", &root.join(".meltemi/registry.toml")).await;
    accept_rules_in(&base.join("config"), &root);

    // A hand-written profile in the daemon's own config.toml.
    let config_path = base.join("config").join("config.toml");
    let mut config = std::fs::read_to_string(&config_path).unwrap();
    config.push_str(
        "\n[[fleet.profile]]\nname = \"manual\"\nagent = \"provider-a\"\nenv = { MELTEMI_MOCK_MARKER = 'C:/ctx/manual' }\n",
    );
    std::fs::write(&config_path, config).unwrap();

    let peer = init_client(&endpoint).await;

    // Link, then let "the provider" store a credential in the context dir —
    // the TEST writes it; the daemon never does.
    let linked = peer
        .request(
            methods::SUBSCRIPTION_LINK,
            &json!({ "agent": "provider-a", "name": "work" }),
        )
        .await
        .expect("link ok");
    let ctx = PathBuf::from(linked["gesture"]["value"].as_str().unwrap());
    std::fs::write(ctx.join("auth.json"), "{\"the-provider\": \"wrote-this\"}").unwrap();

    // Unlink: the profile goes, the directory and its contents stay, named.
    let unlinked = peer
        .request(methods::SUBSCRIPTION_UNLINK, &json!({ "name": "work" }))
        .await
        .expect("unlink ok");
    assert_eq!(unlinked["profile"], "work");
    assert_eq!(
        unlinked["contextDir"].as_str().unwrap(),
        ctx.display().to_string()
    );
    assert!(
        ctx.join("auth.json").is_file(),
        "credentials are not ours to destroy"
    );
    let fleet = peer
        .request(methods::FLEET_LIST, &json!({}))
        .await
        .expect("fleet ok");
    assert!(
        !fleet["agents"]
            .as_array()
            .unwrap()
            .iter()
            .any(|a| a["id"] == "work"),
        "the profile row is gone"
    );

    // A hand-written profile is not the store's to remove.
    let manual = peer
        .request(methods::SUBSCRIPTION_UNLINK, &json!({ "name": "manual" }))
        .await
        .expect_err("hand-written refuses");
    assert_eq!(manual.code, 2005, "{manual}");

    // And an unknown name says so.
    let unknown = peer
        .request(methods::SUBSCRIPTION_UNLINK, &json!({ "name": "ghost" }))
        .await
        .expect_err("unknown refuses");
    assert_eq!(unknown.code, 2005);

    peer.close();
    daemon.abort();
    let _ = std::fs::remove_dir_all(&root);
    let _ = std::fs::remove_dir_all(&base);
}

/// What the managed store holds, as text. Absent is empty: the daemon writes
/// the file the first time it has something to keep.
fn store(base: &Path) -> String {
    std::fs::read_to_string(base.join("config").join("subscriptions.toml")).unwrap_or_default()
}

#[tokio::test]
async fn a_free_name_gets_its_identifier_from_the_daemon() {
    // Scenario: Un nombre con mayúsculas y espacios se acepta
    // Scenario: Las letras con signo lo pierden en el identificador
    // Scenario: Un nombre sin letras latinas recibe un identificador
    // Scenario: Un identificador ocupado recibe un sufijo
    // Scenario: Un nombre reservado por Windows no nombra una carpeta
    // Scenario: Dos configuraciones del mismo agente no comparten nombre
    // Scenario: Un cliente anterior sigue vinculando con el identificador
    if Command::new("git").arg("--version").output().is_err() {
        eprintln!("skipping: git not on PATH");
        return;
    }
    let root = fixture("free-name");
    let (endpoint, base, daemon) =
        spawn_daemon("free-name", &root.join(".meltemi/registry.toml")).await;
    let peer = init_client(&endpoint).await;
    let contexts = base.join("data").join("subscriptions");

    // Capitals and spaces are a name; the identifier is the daemon's to derive.
    for (label, id) in [
        ("Cuenta del trabajo", "cuenta-del-trabajo"),
        ("Ñandú 2", "nandu-2"),
        ("¡¿…?!", "config"),
        ("Trabajo", "trabajo"),
        // A folder called `con` cannot exist on Windows, so it is never asked
        // for on any platform.
        ("con", "con-2"),
    ] {
        let linked = peer
            .request(
                methods::SUBSCRIPTION_LINK,
                &json!({ "agent": "provider-a", "label": label }),
            )
            .await
            .unwrap_or_else(|e| panic!("link {label:?}: {e}"));
        assert_eq!(linked["profile"], id, "{label:?}");
        assert_eq!(linked["label"], label);
        assert!(linked.get("dryRun").is_none(), "a real link is not a query");
        assert_eq!(
            PathBuf::from(linked["gesture"]["value"].as_str().unwrap()),
            contexts.join(id),
            "the context directory is named by the identifier"
        );
        assert!(contexts.join(id).is_dir(), "{id} was created");
    }
    assert!(!contexts.join("con").exists(), "no folder is named `con`");

    // The same name on ANOTHER agent is fine: the identifier gains a suffix.
    let other = peer
        .request(
            methods::SUBSCRIPTION_LINK,
            &json!({ "agent": "provider-b", "label": "Trabajo", "contextVar": "PROVIDER_B_HOME" }),
        )
        .await
        .expect("two agents may each have a `Trabajo`");
    assert_eq!(other["profile"], "trabajo-2");
    assert_eq!(other["label"], "Trabajo");

    // On the SAME agent it is refused, whatever the case, and nothing is made.
    let before = store(&base);
    let twin = peer
        .request(
            methods::SUBSCRIPTION_LINK,
            &json!({ "agent": "provider-a", "label": "trabajo" }),
        )
        .await
        .expect_err("one agent cannot have two configurations that read the same");
    assert_eq!(twin.code, 2005, "{twin}");
    assert_eq!(store(&base), before, "a refusal writes no profile");
    assert!(
        !contexts.join("trabajo-3").exists(),
        "and creates no directory"
    );

    // A client that predates free names sends the identifier alone: it is
    // used as it is, and it is the name too.
    let older = peer
        .request(
            methods::SUBSCRIPTION_LINK,
            &json!({ "agent": "provider-a", "name": "work" }),
        )
        .await
        .expect("the identifier alone still links");
    assert_eq!(older["profile"], "work");
    assert_eq!(older["label"], "work");
    assert!(
        !store(&base).contains("label = \"work\""),
        "a name equal to the identifier is not stored twice"
    );
    // A device name is refused as an identifier too.
    let device = peer
        .request(
            methods::SUBSCRIPTION_LINK,
            &json!({ "agent": "provider-a", "name": "nul" }),
        )
        .await
        .expect_err("`nul` cannot name a directory");
    assert_eq!(device.code, 2005);
    assert!(!contexts.join("nul").exists());

    // And the identifier a client fixes travels with a free name of its own.
    let fixed = peer
        .request(
            methods::SUBSCRIPTION_LINK,
            &json!({ "agent": "provider-a", "name": "cliente-a", "label": "Cliente «A»" }),
        )
        .await
        .expect("an identifier and a name together");
    assert_eq!(fixed["profile"], "cliente-a");
    assert_eq!(fixed["label"], "Cliente «A»");

    peer.close();
    daemon.abort();
    let _ = std::fs::remove_dir_all(&root);
    let _ = std::fs::remove_dir_all(&base);
}

#[tokio::test]
async fn the_identifier_is_asked_without_creating_anything() {
    // Scenario: La consulta no deja rastro
    // Scenario: La consulta avisa de una carpeta que se reutiliza
    if Command::new("git").arg("--version").output().is_err() {
        eprintln!("skipping: git not on PATH");
        return;
    }
    let root = fixture("dry-run");
    let (endpoint, base, daemon) =
        spawn_daemon("dry-run", &root.join(".meltemi/registry.toml")).await;
    let peer = init_client(&endpoint).await;
    let contexts = base.join("data").join("subscriptions");
    let rows = |fleet: &serde_json::Value| fleet["agents"].as_array().unwrap().len();
    let before = peer
        .request(methods::FLEET_LIST, &json!({}))
        .await
        .expect("fleet ok");

    // The query answers with what the link would use…
    let query = json!({ "agent": "provider-a", "label": "Cuenta del trabajo", "dryRun": true });
    let asked = peer
        .request(methods::SUBSCRIPTION_LINK, &query)
        .await
        .expect("the query answers");
    assert_eq!(asked["profile"], "cuenta-del-trabajo");
    assert_eq!(asked["label"], "Cuenta del trabajo");
    assert_eq!(asked["dryRun"], true);
    assert!(
        asked.get("reusesContextDir").is_none(),
        "no directory was left by an earlier link"
    );
    assert_eq!(asked["gesture"]["var"], "MELTEMI_MOCK_MARKER");

    // …and leaves nothing behind: no directory, no store, no row.
    assert!(
        !contexts.exists(),
        "not even the parent of the context directories was made"
    );
    assert_eq!(store(&base), "", "the managed store was not written");
    let after = peer
        .request(methods::FLEET_LIST, &json!({}))
        .await
        .expect("fleet ok");
    assert_eq!(rows(&after), rows(&before), "the catalog has no new row");

    // The same rules and the same refusals as the real link.
    for refused in [
        json!({ "agent": "provider-a", "label": "   ", "dryRun": true }),
        json!({ "agent": "provider-a", "label": "dos\nlíneas", "dryRun": true }),
        json!({ "agent": "provider-a", "label": "x".repeat(61), "dryRun": true }),
        json!({ "agent": "provider-a", "dryRun": true }),
        json!({ "agent": "ghost", "label": "Trabajo", "dryRun": true }),
        json!({ "agent": "provider-b", "label": "Trabajo", "dryRun": true }),
        json!({ "agent": "provider-b", "label": "Trabajo", "contextVar": "MELTEMI_HOME", "dryRun": true }),
        json!({ "agent": "provider-a", "name": "Not A Name", "dryRun": true }),
    ] {
        let error = peer
            .request(methods::SUBSCRIPTION_LINK, &refused)
            .await
            .expect_err("the query refuses what the link would refuse");
        assert_eq!(error.code, 2005, "{refused}: {error}");
    }
    assert!(!contexts.exists(), "a refused query creates nothing either");

    // The link the query described uses exactly that identifier.
    let linked = peer
        .request(
            methods::SUBSCRIPTION_LINK,
            &json!({ "agent": "provider-a", "label": "Cuenta del trabajo" }),
        )
        .await
        .expect("link ok");
    assert_eq!(linked["profile"], asked["profile"]);
    assert_eq!(linked["gesture"], asked["gesture"]);
    let ctx = contexts.join("cuenta-del-trabajo");
    assert!(ctx.is_dir());

    // Asked again, the identifier is taken by that link, and the query says the
    // one the next link would get.
    let again = peer
        .request(
            methods::SUBSCRIPTION_LINK,
            &json!({ "agent": "provider-b", "label": "Cuenta del trabajo", "contextVar": "PROVIDER_B_HOME", "dryRun": true }),
        )
        .await
        .expect("the query answers");
    assert_eq!(again["profile"], "cuenta-del-trabajo-2");

    // Undo the link: its directory stays, and a query for a name that gives the
    // same identifier says it would be reused.
    peer.request(
        methods::SUBSCRIPTION_UNLINK,
        &json!({ "name": "cuenta-del-trabajo" }),
    )
    .await
    .expect("unlink ok");
    assert!(ctx.is_dir(), "unlinking leaves the directory");
    let reused = peer
        .request(methods::SUBSCRIPTION_LINK, &query)
        .await
        .expect("the query answers");
    assert_eq!(reused["profile"], "cuenta-del-trabajo");
    assert_eq!(reused["reusesContextDir"], true);
    assert_eq!(reused["dryRun"], true);
    assert!(
        !store(&base).contains("cuenta-del-trabajo"),
        "and the query still created no profile"
    );

    peer.close();
    daemon.abort();
    let _ = std::fs::remove_dir_all(&root);
    let _ = std::fs::remove_dir_all(&base);
}

#[tokio::test]
async fn renaming_changes_the_name_and_leaves_the_identifier_and_the_folder() {
    // Scenario: Renombrar conserva el identificador y la carpeta
    // Scenario: Una escrita a mano no se renombra desde una superficie
    if Command::new("git").arg("--version").output().is_err() {
        eprintln!("skipping: git not on PATH");
        return;
    }
    let root = fixture("rename");
    let (endpoint, base, daemon) =
        spawn_daemon("rename", &root.join(".meltemi/registry.toml")).await;
    accept_rules_in(&base.join("config"), &root);

    // A profile written by hand, with a name of its own.
    let config_path = base.join("config").join("config.toml");
    let mut config = std::fs::read_to_string(&config_path).unwrap();
    config.push_str(
        "\n[[fleet.profile]]\nname = \"manual\"\nlabel = \"Equipo B\"\nagent = \"provider-a\"\nenv = { MELTEMI_MOCK_MARKER = 'C:/ctx/manual' }\n",
    );
    std::fs::write(&config_path, &config).unwrap();

    let peer = init_client(&endpoint).await;
    let linked = peer
        .request(
            methods::SUBSCRIPTION_LINK,
            &json!({ "agent": "provider-a", "label": "Trabajo" }),
        )
        .await
        .expect("link ok");
    assert_eq!(linked["profile"], "trabajo");
    let ctx = PathBuf::from(linked["gesture"]["value"].as_str().unwrap());
    // "The provider" signs in: the TEST writes the file, the daemon never does.
    std::fs::write(ctx.join("auth.json"), "{\"the-provider\": \"wrote-this\"}").unwrap();
    let env_line = store(&base)
        .lines()
        .find(|line| line.contains("MELTEMI_MOCK_MARKER"))
        .expect("the store names the context")
        .to_string();

    let renamed = peer
        .request(
            methods::SUBSCRIPTION_RENAME,
            &json!({ "name": "trabajo", "label": "Cliente A" }),
        )
        .await
        .expect("rename ok");
    assert_eq!(
        renamed["profile"], "trabajo",
        "the identifier does not change"
    );
    assert_eq!(renamed["agent"], "provider-a");
    assert_eq!(renamed["label"], "Cliente A");

    // The directory is where it was, with what the provider kept in it, and
    // there is no directory by the new name.
    assert!(ctx.is_dir());
    assert_eq!(
        std::fs::read_to_string(ctx.join("auth.json")).unwrap(),
        "{\"the-provider\": \"wrote-this\"}"
    );
    assert!(!ctx.with_file_name("cliente-a").exists());
    let after = store(&base);
    assert!(after.contains("name = \"trabajo\"") && after.contains("label = \"Cliente A\""));
    assert!(
        after.contains(&env_line),
        "the context the profile points at is written back as it was"
    );

    // A session that names the identifier still resolves, under that context.
    let dispatched = peer
        .request(
            methods::WORKTREE_DISPATCH,
            &json!({
                "projectRoot": root.display().to_string(),
                "change": "dark-mode",
                "task": "1.1",
                "agent": "trabajo",
            }),
        )
        .await
        .expect("the renamed configuration still runs by its identifier");
    assert_eq!(dispatched["resolution"]["profile"], "trabajo");
    let worktree = PathBuf::from(dispatched["worktree"].as_str().unwrap());
    let artifact = std::fs::read_to_string(worktree.join("task-1-1.md")).unwrap();
    assert!(artifact.contains(&format!("marker={}", ctx.display())));

    // The new name follows the rules of any name.
    peer.request(
        methods::SUBSCRIPTION_LINK,
        &json!({ "agent": "provider-a", "label": "Personal" }),
    )
    .await
    .expect("a second configuration");
    for (label, why) in [
        (
            "personal",
            "another configuration of the agent is called that",
        ),
        ("equipo b", "so is the hand-written one"),
        ("  ", "a blank is not a name"),
        ("dos\nlíneas", "a line break is not part of a name"),
    ] {
        let refused = peer
            .request(
                methods::SUBSCRIPTION_RENAME,
                &json!({ "name": "trabajo", "label": label }),
            )
            .await
            .expect_err(why);
        assert_eq!(refused.code, 2005, "{label:?}: {refused}");
    }
    // Its own name in another case is the same configuration, not a clash.
    let recased = peer
        .request(
            methods::SUBSCRIPTION_RENAME,
            &json!({ "name": "trabajo", "label": "CLIENTE A" }),
        )
        .await
        .expect("a configuration may change the case of its own name");
    assert_eq!(recased["label"], "CLIENTE A");

    // A profile written by hand is renamed in its file, and the remedy says
    // which. Nothing of it is written anywhere.
    let manual = peer
        .request(
            methods::SUBSCRIPTION_RENAME,
            &json!({ "name": "manual", "label": "Otro" }),
        )
        .await
        .expect_err("hand-written refuses");
    assert_eq!(manual.code, 2005, "{manual}");
    let remedy = manual.data.as_ref().unwrap()["remedy"].as_str().unwrap();
    assert!(remedy.contains("config.toml"), "{remedy}");
    assert_eq!(std::fs::read_to_string(&config_path).unwrap(), config);
    assert!(!store(&base).contains("manual"));

    // And an identifier nobody has says so.
    let unknown = peer
        .request(
            methods::SUBSCRIPTION_RENAME,
            &json!({ "name": "ghost", "label": "Fantasma" }),
        )
        .await
        .expect_err("unknown refuses");
    assert_eq!(unknown.code, 2005);

    peer.close();
    daemon.abort();
    let _ = std::fs::remove_dir_all(&root);
    let _ = std::fs::remove_dir_all(&base);
}

/// The reason and the field a refusal carries as data, and its prose.
fn refusal(error: &meltemid::rpc::RpcError) -> (String, Option<String>) {
    assert_eq!(error.code, 2005, "{error}");
    let data = error.data.as_ref().expect("a refusal carries data");
    assert_eq!(data["kind"], "subscription_refused");
    assert!(
        data["detail"].as_str().is_some_and(|d| !d.is_empty())
            && data["remedy"].as_str().is_some_and(|r| !r.is_empty()),
        "the prose stays beside the reason: {data}"
    );
    let refused = &data["subscriptionRefused"];
    (
        refused["reason"].as_str().expect("a reason").to_string(),
        refused["field"].as_str().map(str::to_string),
    )
}

#[tokio::test]
async fn every_refusal_says_its_reason_and_its_field_as_data() {
    // Scenario: El nombre vacío nombra su campo
    // Scenario: La prosa se conserva para quien no conoce el motivo
    // Scenario: Vincular sin variable declarada ni indicada rehúsa
    // Scenario: El identificador inválido como ruta rehúsa
    // Scenario: Dos configuraciones del mismo agente no comparten nombre
    if Command::new("git").arg("--version").output().is_err() {
        eprintln!("skipping: git not on PATH");
        return;
    }
    let root = fixture("reasons");
    let (endpoint, base, daemon) =
        spawn_daemon("reasons", &root.join(".meltemi/registry.toml")).await;
    let config_path = base.join("config").join("config.toml");
    let mut config = std::fs::read_to_string(&config_path).unwrap();
    config.push_str(
        "\n[[fleet.profile]]\nname = \"manual\"\nagent = \"provider-a\"\nenv = { MELTEMI_MOCK_MARKER = 'C:/ctx/manual' }\n",
    );
    std::fs::write(&config_path, config).unwrap();
    let peer = init_client(&endpoint).await;
    peer.request(
        methods::SUBSCRIPTION_LINK,
        &json!({ "agent": "provider-a", "label": "Trabajo" }),
    )
    .await
    .expect("link ok");
    let before = store(&base);

    let label = Some("label".to_string());
    let name = Some("name".to_string());
    let var = Some("contextVar".to_string());
    let link = methods::SUBSCRIPTION_LINK;
    let rename = methods::SUBSCRIPTION_RENAME;
    let unlink = methods::SUBSCRIPTION_UNLINK;
    for (method, params, reason, field) in [
        // The name: blank, absent, too long, broken, taken.
        (
            link,
            json!({ "agent": "provider-a", "label": "  " }),
            "label_empty",
            &label,
        ),
        (
            link,
            json!({ "agent": "provider-a" }),
            "label_empty",
            &label,
        ),
        (
            link,
            json!({ "agent": "provider-a", "label": "x".repeat(61) }),
            "label_too_long",
            &label,
        ),
        (
            link,
            json!({ "agent": "provider-a", "label": "dos\nlíneas" }),
            "label_invalid",
            &label,
        ),
        (
            link,
            json!({ "agent": "provider-a", "label": "TRABAJO" }),
            "label_taken",
            &label,
        ),
        // The identifier a client fixes: not a path component, a device name,
        // an agent's, another profile's.
        (
            link,
            json!({ "agent": "provider-a", "name": "Not A Name" }),
            "name_invalid",
            &name,
        ),
        (
            link,
            json!({ "agent": "provider-a", "name": "com1", "label": "Puerto" }),
            "name_invalid",
            &name,
        ),
        (
            link,
            json!({ "agent": "provider-a", "name": "provider-b", "label": "Otro" }),
            "name_taken",
            &name,
        ),
        (
            link,
            json!({ "agent": "provider-a", "name": "trabajo", "label": "Otro" }),
            "name_taken",
            &name,
        ),
        // The variable of an agent that declares none.
        (
            link,
            json!({ "agent": "provider-b", "label": "Otro" }),
            "context_var_required",
            &var,
        ),
        (
            link,
            json!({ "agent": "provider-b", "label": "Otro", "contextVar": "HOME; echo x" }),
            "context_var_invalid",
            &var,
        ),
        (
            link,
            json!({ "agent": "provider-b", "label": "Otro", "contextVar": "MELTEMI_HOME" }),
            "context_var_invalid",
            &var,
        ),
        // What is about no field.
        (
            link,
            json!({ "agent": "ghost", "label": "Otro" }),
            "agent_unknown",
            &None,
        ),
        (
            rename,
            json!({ "name": "manual", "label": "Otro" }),
            "hand_written",
            &None,
        ),
        (unlink, json!({ "name": "manual" }), "hand_written", &None),
        (
            rename,
            json!({ "name": "ghost", "label": "Otro" }),
            "not_found",
            &None,
        ),
        (unlink, json!({ "name": "ghost" }), "not_found", &None),
        // Renaming follows the rules of a name.
        (
            rename,
            json!({ "name": "trabajo", "label": " " }),
            "label_empty",
            &label,
        ),
        (
            rename,
            json!({ "name": "trabajo", "label": "x".repeat(61) }),
            "label_too_long",
            &label,
        ),
        (
            rename,
            json!({ "name": "trabajo", "label": "a\tb" }),
            "label_invalid",
            &label,
        ),
        (
            rename,
            json!({ "name": "trabajo", "label": "Manual" }),
            "label_taken",
            &label,
        ),
    ] {
        let error = peer
            .request(method, &params)
            .await
            .expect_err("each of these is refused");
        assert_eq!(
            refusal(&error),
            (reason.to_string(), field.clone()),
            "{method} {params}"
        );
        // And the query that creates nothing is refused for the same reason.
        if method == link {
            let mut query = params.clone();
            query["dryRun"] = json!(true);
            let asked = peer
                .request(method, &query)
                .await
                .expect_err("the query refuses what the link refuses");
            assert_eq!(refusal(&asked).0, reason, "{query}");
        }
    }
    assert_eq!(store(&base), before, "no refusal wrote anything");

    peer.close();
    daemon.abort();
    let _ = std::fs::remove_dir_all(&root);
    let _ = std::fs::remove_dir_all(&base);
}

#[tokio::test]
async fn the_catalog_and_the_sessions_show_a_configuration_by_its_name() {
    // Scenario: Un nombre con comillas sobrevive al almacén
    // Scenario: Una creada desde Meltemi se declara gestionada
    // Scenario: La que declara un proyecto no se confunde con la del usuario
    // Scenario: La lista trae el nombre vigente
    // Scenario: Una configuración que ya no existe deja el identificador
    // Scenario: El contrato conserva sus nombres
    if Command::new("git").arg("--version").output().is_err() {
        eprintln!("skipping: git not on PATH");
        return;
    }
    let root = fixture("names");
    // A profile the PROJECT declares, committed with it.
    std::fs::write(
        root.join(".meltemi/config.toml"),
        "[[fleet.profile]]\nname = \"team\"\nlabel = \"Equipo B\"\nagent = \"provider-a\"\nenv = { MELTEMI_MOCK_MARKER = 'C:/ctx/team' }\n",
    )
    .unwrap();
    git(&root, &["add", "-A"]);
    git(&root, &["commit", "-q", "-m", "declare a profile"]);
    let (endpoint, base, daemon) =
        spawn_daemon("names", &root.join(".meltemi/registry.toml")).await;
    // And one the USER wrote by hand.
    let config_path = base.join("config").join("config.toml");
    let mut config = std::fs::read_to_string(&config_path).unwrap();
    config.push_str(
        "\n[[fleet.profile]]\nname = \"manual\"\nagent = \"provider-a\"\nenv = { MELTEMI_MOCK_MARKER = 'C:/ctx/manual' }\n",
    );
    std::fs::write(&config_path, config).unwrap();
    let peer = init_client(&endpoint).await;
    let root_str = root.display().to_string();

    // A name with quotes and a backslash, and a plain one.
    let quoted = r#"El "equipo" de C:\trabajo"#;
    let linked = peer
        .request(
            methods::SUBSCRIPTION_LINK,
            &json!({ "agent": "provider-a", "label": quoted }),
        )
        .await
        .expect("link ok");
    assert_eq!(linked["profile"], "el-equipo-de-c-trabajo");
    peer.request(
        methods::SUBSCRIPTION_LINK,
        &json!({ "agent": "provider-a", "label": "Trabajo" }),
    )
    .await
    .expect("link ok");

    // The catalog reloads the configuration on every query: the name comes
    // back character for character, under the identifier.
    let fleet = peer
        .request(methods::FLEET_LIST, &json!({}))
        .await
        .expect("fleet ok");
    let row = |fleet: &serde_json::Value, id: &str| {
        fleet["agents"]
            .as_array()
            .unwrap()
            .iter()
            .find(|a| a["id"] == id)
            .cloned()
    };
    let named = row(&fleet, "el-equipo-de-c-trabajo").expect("the link is a row");
    assert_eq!(named["displayName"], quoted);
    assert_eq!(named["origin"], "managed");
    assert_eq!(named["contextVars"], json!(["MELTEMI_MOCK_MARKER"]));
    // What a client that predates all this reads is still there.
    assert_eq!(named["source"], "profile");
    assert_eq!(named["underlyingAgent"], "provider-a");
    for key in ["integrationLevel", "detected", "configured"] {
        assert!(named.get(key).is_some(), "{key} is still in the row");
    }
    assert!(
        !named.to_string().contains("subscriptions"),
        "the row names the variable, never the directory it points at: {named}"
    );
    let manual = row(&fleet, "manual").expect("the hand-written one is a row");
    assert_eq!(manual["origin"], "user");
    assert_eq!(manual["displayName"], "manual");
    assert!(
        row(&fleet, "team").is_none(),
        "a project's profile is not listed when no project is asked about"
    );
    // A catalog entry is not declared in a profile file.
    assert!(row(&fleet, "provider-a").unwrap().get("origin").is_none());

    // Asked about the project, its own profile is listed as the project's.
    let scoped = peer
        .request(methods::FLEET_LIST, &json!({ "projectRoot": root_str }))
        .await
        .expect("fleet ok");
    let team = row(&scoped, "team").expect("the project's profile is a row");
    assert_eq!(team["origin"], "project");
    assert_eq!(team["displayName"], "Equipo B");
    assert_eq!(row(&scoped, "manual").unwrap()["origin"], "user");
    assert_eq!(row(&scoped, "trabajo").unwrap()["origin"], "managed");

    // Two sessions: one under a link, one under the project's profile.
    for agent in ["trabajo", "team"] {
        let dispatched = peer
            .request(
                methods::WORKTREE_DISPATCH,
                &json!({
                    "projectRoot": root_str,
                    "change": "dark-mode",
                    "task": "1.1",
                    "agent": agent,
                }),
            )
            .await
            .unwrap_or_else(|e| panic!("dispatch {agent}: {e}"));
        assert_eq!(dispatched["resolution"]["profile"], agent);
    }
    let label_of = |sessions: &serde_json::Value, profile: &str| {
        let session = sessions["sessions"]
            .as_array()
            .unwrap()
            .iter()
            .find(|s| s["profile"] == profile)
            .unwrap_or_else(|| panic!("a session ran under {profile}"))
            .clone();
        session.get("profileLabel").cloned()
    };
    let sessions = peer
        .request(methods::SESSION_LIST, &json!({}))
        .await
        .expect("session/list ok");
    assert_eq!(label_of(&sessions, "trabajo"), Some(json!("Trabajo")));
    assert_eq!(
        label_of(&sessions, "team"),
        Some(json!("Equipo B")),
        "a project's profile is named from that project's configuration"
    );

    // Renamed: the session that already ran shows the name of today.
    peer.request(
        methods::SUBSCRIPTION_RENAME,
        &json!({ "name": "trabajo", "label": "Cliente A" }),
    )
    .await
    .expect("rename ok");
    let sessions = peer
        .request(methods::SESSION_LIST, &json!({ "projectRoot": root_str }))
        .await
        .expect("session/list ok");
    assert_eq!(label_of(&sessions, "trabajo"), Some(json!("Cliente A")));
    assert_eq!(
        row(
            &peer
                .request(methods::FLEET_LIST, &json!({}))
                .await
                .expect("fleet ok"),
            "trabajo"
        )
        .unwrap()["displayName"],
        "Cliente A"
    );

    // Unlinked: the identifier stays in the record and no name is sent.
    peer.request(methods::SUBSCRIPTION_UNLINK, &json!({ "name": "trabajo" }))
        .await
        .expect("unlink ok");
    let sessions = peer
        .request(methods::SESSION_LIST, &json!({}))
        .await
        .expect("session/list ok");
    assert_eq!(
        label_of(&sessions, "trabajo"),
        None,
        "a configuration that no longer exists leaves its identifier alone"
    );
    assert_eq!(label_of(&sessions, "team"), Some(json!("Equipo B")));

    peer.close();
    daemon.abort();
    let _ = std::fs::remove_dir_all(&root);
    let _ = std::fs::remove_dir_all(&base);
}

/// The founding example, end to end: two subscriptions of one provider and
/// three of another, linked by gesture, racing with distinct contexts, each
/// session recording which subscription ran it.
// Scenario: Vincular crea el perfil y la sesión lo honra
#[tokio::test]
async fn two_and_three_subscriptions_across_two_providers_run_side_by_side() {
    if Command::new("git").arg("--version").output().is_err() {
        eprintln!("skipping: git not on PATH");
        return;
    }
    let root = fixture("founding");
    // provider-b needs a variable too for this one: rewrite the registry with
    // both providers declaring the mock's echo variable.
    let mock_candidate = mock_agent_candidate();
    std::fs::write(
        root.join(".meltemi/registry.toml"),
        format!(
            "version = \"founding\"\n\n\
             [[agents]]\nid = \"provider-a\"\nname = \"Provider A\"\nlevel = 1\nbin = \"mock-agent\"\nacp-args = []\ncandidate-paths = ['{mock_candidate}']\nauth-context-var = \"MELTEMI_MOCK_MARKER\"\nlogin-hint = \"provider-a login\"\n\n\
             [[agents]]\nid = \"provider-b\"\nname = \"Provider B\"\nlevel = 1\nbin = \"mock-agent\"\nacp-args = []\ncandidate-paths = ['{mock_candidate}']\nauth-context-var = \"MELTEMI_MOCK_MARKER\"\nlogin-hint = \"provider-b login\"\n"
        ),
    )
    .unwrap();
    let (endpoint, base, daemon) =
        spawn_daemon("founding", &root.join(".meltemi/registry.toml")).await;
    accept_rules_in(&base.join("config"), &root);
    let peer = init_client(&endpoint).await;

    // Two of provider-a, three of provider-b: the maintainer's own example.
    for (agent, name) in [
        ("provider-a", "a-work"),
        ("provider-a", "a-personal"),
        ("provider-b", "b-work"),
        ("provider-b", "b-personal"),
        ("provider-b", "b-thorough"),
    ] {
        peer.request(
            methods::SUBSCRIPTION_LINK,
            &json!({ "agent": agent, "name": name }),
        )
        .await
        .unwrap_or_else(|e| panic!("link {name}: {e}"));
    }

    // All five are catalog rows naming their provider.
    let fleet = peer
        .request(methods::FLEET_LIST, &json!({}))
        .await
        .expect("fleet ok");
    let rows = fleet["agents"].as_array().unwrap();
    for (name, agent) in [
        ("a-work", "provider-a"),
        ("a-personal", "provider-a"),
        ("b-work", "provider-b"),
        ("b-personal", "provider-b"),
        ("b-thorough", "provider-b"),
    ] {
        let row = rows
            .iter()
            .find(|r| r["id"] == name)
            .unwrap_or_else(|| panic!("{name} listed"));
        assert_eq!(row["underlyingAgent"], agent);
    }

    // One subscription of each provider races the same task, each under ITS
    // context: the artifacts carry different markers — different directories.
    let root_str = root.display().to_string();
    let mut markers = Vec::new();
    for name in ["a-work", "b-thorough"] {
        let dispatched = peer
            .request(
                methods::WORKTREE_DISPATCH,
                &json!({
                    "projectRoot": root_str,
                    "change": "dark-mode",
                    "task": "1.1",
                    "agent": name,
                }),
            )
            .await
            .unwrap_or_else(|e| panic!("dispatch {name}: {e}"));
        assert_eq!(dispatched["resolution"]["profile"], name);
        let worktree = PathBuf::from(dispatched["worktree"].as_str().unwrap());
        let artifact = std::fs::read_to_string(worktree.join("task-1-1.md")).unwrap();
        let marker = artifact
            .lines()
            .find(|l| l.starts_with("marker="))
            .expect("the mock echoes its context")
            .to_string();
        markers.push(marker);
    }
    assert_ne!(
        markers[0], markers[1],
        "two subscriptions, two contexts: the lanes must not share one"
    );

    // And the history says which subscription ran each session.
    let sessions = peer
        .request(methods::SESSION_LIST, &json!({}))
        .await
        .expect("session/list ok");
    let profiles: Vec<String> = sessions["sessions"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|s| s["profile"].as_str().map(str::to_string))
        .collect();
    assert!(
        profiles.contains(&"a-work".to_string()) && profiles.contains(&"b-thorough".to_string()),
        "each session records its subscription: {profiles:?}"
    );

    peer.close();
    daemon.abort();
    let _ = std::fs::remove_dir_all(&root);
    let _ = std::fs::remove_dir_all(&base);
}

/// The person accepted the project's rules on this machine: a rule a
/// repository brings grants nothing until then (reglas-de-un-repositorio-ajeno).
fn accept_rules_in(config: &std::path::Path, root: &std::path::Path) {
    meltemid::accepted_rules::accept_all_listed(config, root)
        .expect("the project's rules accepted");
}
