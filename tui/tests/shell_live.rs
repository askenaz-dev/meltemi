// SPDX-License-Identifier: Apache-2.0

//! End-to-end test of the shell's live wiring (task 6.3): the connection actor
//! drives an ephemeral in-process daemon over the real transport and reports a
//! live connection snapshot and the session list. Runs against a temporary
//! endpoint, never the real user daemon.

mod common;

use std::time::Duration;

use tokio::sync::mpsc::unbounded_channel;

use meltemi::shell::conn::{Command, connection_actor};
use meltemi::shell::live::Update;
use meltemi::shell::messages::Lang;
use meltemi::shell::render::ConnState;

use common::spawn_daemon;

#[tokio::test]
async fn connection_actor_reports_connected_and_sessions() {
    let (endpoint, daemon) = spawn_daemon("shell-live").await;

    let (cmd_tx, cmd_rx) = unbounded_channel::<Command>();
    let (upd_tx, mut upd_rx) = unbounded_channel::<Update>();
    let actor = tokio::spawn(connection_actor(endpoint.clone(), Lang::Es, cmd_rx, upd_tx));

    let mut connected = false;
    let mut got_sessions = false;
    let collect = async {
        while let Some(update) = upd_rx.recv().await {
            match update {
                Update::Conn(ConnState::Connected { .. }) => connected = true,
                Update::Sessions(_) => got_sessions = true,
                _ => {}
            }
            if connected && got_sessions {
                break;
            }
        }
    };
    tokio::time::timeout(Duration::from_secs(10), collect)
        .await
        .expect("actor reported Connected + Sessions within 10s");
    assert!(connected, "the actor must report a live Connected snapshot");
    assert!(got_sessions, "the actor must report the session list");

    // Dropping the command sender ends the actor cleanly.
    drop(cmd_tx);
    let _ = tokio::time::timeout(Duration::from_secs(5), actor).await;
    daemon.abort();
}

// Scenario: Alta y baja de proyecto tecleando la ruta
// Scenario: Baja desde la TUI no toca el disco
// Scenario: Alta sin diálogo nativo en la superficie de terminal
#[tokio::test]
async fn a_typed_path_registers_and_forgets_without_restarting_the_shell() {
    let (endpoint, daemon) = spawn_daemon("shell-registry").await;

    let fixture = std::env::temp_dir().join(format!("meltemi-shell-reg-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&fixture);
    std::fs::create_dir_all(&fixture).unwrap();
    let path = fixture.display().to_string();

    let (cmd_tx, cmd_rx) = unbounded_channel::<Command>();
    let (upd_tx, mut upd_rx) = unbounded_channel::<Update>();
    let actor = tokio::spawn(connection_actor(endpoint.clone(), Lang::Es, cmd_rx, upd_tx));

    cmd_tx
        .send(Command::RegisterProject(path.clone()))
        .expect("the actor is listening");
    // The registry answer arrives on its own: the view updates without the
    // shell being restarted.
    let leaf = fixture
        .file_name()
        .and_then(|name| name.to_str())
        .expect("the fixture has a name")
        .to_string();
    let listed = wait_for_projects(&mut upd_rx, |roots| {
        roots.iter().any(|root| root.ends_with(&leaf))
    })
    .await;
    assert!(!listed.is_empty(), "the registered project is listed");
    assert!(
        !fixture.join(".meltemi").exists(),
        "nothing was created inside the root"
    );

    cmd_tx
        .send(Command::ForgetProject(path.clone()))
        .expect("the actor is listening");
    let after = wait_for_projects(&mut upd_rx, |roots| roots.is_empty()).await;
    assert!(after.is_empty(), "forgetting drops it from the listing");
    // …and the directory it named is exactly where it was.
    assert!(fixture.is_dir(), "forgetting touches no disk");

    drop(cmd_tx);
    let _ = tokio::time::timeout(Duration::from_secs(5), actor).await;
    daemon.abort();
    let _ = std::fs::remove_dir_all(&fixture);
}

/// Waits for a project listing that satisfies `wanted`, returning its roots.
async fn wait_for_projects(
    updates: &mut tokio::sync::mpsc::UnboundedReceiver<Update>,
    wanted: impl Fn(&[String]) -> bool,
) -> Vec<String> {
    let mut seen = Vec::new();
    let collect = async {
        while let Some(update) = updates.recv().await {
            if let Update::Projects(rows) = update {
                let roots: Vec<String> = rows.into_iter().map(|row| row.root).collect();
                if wanted(&roots) {
                    seen = roots;
                    return;
                }
            }
        }
    };
    tokio::time::timeout(Duration::from_secs(10), collect)
        .await
        .expect("the registry answered within 10s");
    seen
}

// Scenario: Sesión no dirigible lo dice con remedio
#[tokio::test]
async fn a_refused_direction_comes_back_with_the_daemons_diagnosis_and_remedy() {
    // The instruction reaches the daemon and the refusal reaches the user: no
    // session was found, and the answer says what to do about it instead of
    // dropping the text the user typed.
    let (endpoint, daemon) = spawn_daemon("shell-direct").await;

    let (cmd_tx, cmd_rx) = unbounded_channel::<Command>();
    let (upd_tx, mut upd_rx) = unbounded_channel::<Update>();
    let actor = tokio::spawn(connection_actor(endpoint.clone(), Lang::Es, cmd_rx, upd_tx));

    cmd_tx
        .send(Command::Direct {
            session_id: "11111111-2222-3333-4444-555555555555".into(),
            project_root: std::env::temp_dir().display().to_string(),
            instruction: "Arregla el build".into(),
            interrupt: false,
        })
        .expect("the actor is listening");

    let mut refusal = None;
    let collect = async {
        while let Some(update) = upd_rx.recv().await {
            if let Update::Notice(text) = update
                && text.contains("no admite")
            {
                refusal = Some(text);
                break;
            }
        }
    };
    tokio::time::timeout(Duration::from_secs(10), collect)
        .await
        .expect("the refusal reached the surface within 10s");
    let refusal = refusal.expect("a refusal notice");
    assert!(
        refusal.contains("meltemi sessions"),
        "the daemon's remedy travels with the diagnosis: {refusal}"
    );

    drop(cmd_tx);
    let _ = tokio::time::timeout(Duration::from_secs(5), actor).await;
    daemon.abort();
}

/// A git fixture with one change, one task, and the mock as the agent —
/// slowed down so a dispatch is observably long rather than instantaneous.
fn race_fixture(tag: &str, turn_delay_ms: u32) -> std::path::PathBuf {
    let root =
        std::env::temp_dir().join(format!("meltemi-shell-race-{}-{tag}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join(".meltemi/changes/dark-mode")).unwrap();
    let mock = common::mock_agent_bin()
        .display()
        .to_string()
        .replace('\\', "/");
    std::fs::write(
        root.join(".meltemi/config.toml"),
        format!("[agent]\ncommand = ['{mock}', '--turn-delay-ms', '{turn_delay_ms}']\n"),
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
    for args in [
        vec!["init", "-q"],
        vec!["config", "user.email", "t@t.co"],
        vec!["config", "user.name", "t"],
        vec!["config", "commit.gpgsign", "false"],
        vec!["config", "core.autocrlf", "false"],
        vec!["add", "-A"],
        vec!["commit", "-qm", "init"],
    ] {
        let out = std::process::Command::new("git")
            .args(&args)
            .current_dir(&root)
            .output()
            .expect("git");
        assert!(out.status.success(), "git {args:?}");
    }
    root
}

// Scenario: El despacho no congela el shell
#[tokio::test]
async fn a_dispatch_runs_a_whole_turn_without_stopping_the_shell() {
    if std::process::Command::new("git")
        .arg("--version")
        .output()
        .is_err()
    {
        eprintln!("skipping: git not on PATH");
        return;
    }
    let root = race_fixture("dispatch", 2500);
    let (endpoint, daemon) = spawn_daemon("shell-race").await;
    common::accept_rules("shell-race", &root);

    let (cmd_tx, cmd_rx) = unbounded_channel::<Command>();
    let (upd_tx, mut upd_rx) = unbounded_channel::<Update>();
    let actor = tokio::spawn(connection_actor(endpoint.clone(), Lang::Es, cmd_rx, upd_tx));

    cmd_tx
        .send(Command::SetScope(Some(root.display().to_string())))
        .unwrap();
    // The turn holds the daemon for ~2.5s. If the actor awaited it inline, this
    // is exactly the window in which the shell would go deaf.
    cmd_tx
        .send(Command::RaceDispatch {
            change: "dark-mode".into(),
            task: "1.1".into(),
            agent: "mock".into(),
        })
        .unwrap();

    let mut kept_breathing = false;
    let mut board_after: Option<usize> = None;
    let mut notice = String::new();
    let collect = async {
        while let Some(update) = upd_rx.recv().await {
            match update {
                // Status/sessions keep arriving WHILE the turn runs: the tick
                // is what proves the loop was never blocked.
                Update::Sessions(_) | Update::Conn(_) if board_after.is_none() => {
                    kept_breathing = true;
                }
                Update::Notice(text) => notice = text,
                // The dispatch finished and the board re-read itself.
                Update::Race(board) => {
                    board_after = Some(board.lanes.len());
                    break;
                }
                _ => {}
            }
        }
    };
    tokio::time::timeout(Duration::from_secs(60), collect)
        .await
        .expect("the dispatch answered and the board re-read within 60s");

    assert!(
        kept_breathing,
        "the shell kept receiving updates while the turn ran"
    );
    assert_eq!(
        board_after,
        Some(1),
        "the board reflects the lane the dispatch created"
    );
    assert!(
        notice.contains("turno") || notice.contains("mock"),
        "the finished turn reports back: {notice}"
    );

    drop(cmd_tx);
    let _ = tokio::time::timeout(Duration::from_secs(5), actor).await;
    daemon.abort();
    let _ = std::fs::remove_dir_all(&root);
}

// Scenario: El rehúso llega en el idioma del shell
#[tokio::test]
async fn a_refused_configuration_reaches_the_shell_in_its_language_with_what_was_typed() {
    // Adding a configuration to an agent the catalog does not know: the daemon
    // says why as data, and the shell says it in its own language, with the
    // name that was typed — a typed name is never dropped into silence.
    let (endpoint, daemon) = spawn_daemon("shell-link").await;

    let (cmd_tx, cmd_rx) = unbounded_channel::<Command>();
    let (upd_tx, mut upd_rx) = unbounded_channel::<Update>();
    let actor = tokio::spawn(connection_actor(endpoint.clone(), Lang::Es, cmd_rx, upd_tx));

    cmd_tx
        .send(Command::LinkSubscription {
            agent: "no-such-provider".into(),
            label: "Cuenta del trabajo".into(),
        })
        .expect("the actor is listening");

    let mut refusal = None;
    let collect = async {
        while let Some(update) = upd_rx.recv().await {
            if let Update::Notice(text) = update
                && text.contains("no se creó")
            {
                refusal = Some(text);
                break;
            }
        }
    };
    tokio::time::timeout(Duration::from_secs(10), collect)
        .await
        .expect("the refusal reached the surface within 10s");
    let refusal = refusal.expect("a refusal notice");
    assert_eq!(
        refusal,
        "«Cuenta del trabajo» no se creó: `no-such-provider` no está en el catálogo: mira los \
         agentes con `fleet`",
        "the reason is said in the language of the shell, with what was typed"
    );
    assert!(
        !refusal.contains("not in the fleet catalog"),
        "the daemon's English is not what the person reads: {refusal}"
    );

    drop(cmd_tx);
    let _ = tokio::time::timeout(Duration::from_secs(5), actor).await;
    daemon.abort();
}

/// Waits for the first update `pick` accepts.
async fn next_update<T>(
    updates: &mut tokio::sync::mpsc::UnboundedReceiver<Update>,
    mut pick: impl FnMut(Update) -> Option<T>,
) -> T {
    let found = async {
        loop {
            let update = updates.recv().await.expect("the actor is alive");
            if let Some(found) = pick(update) {
                return found;
            }
        }
    };
    tokio::time::timeout(Duration::from_secs(10), found)
        .await
        .expect("the update arrived within 10s")
}

// Scenario: El verbo de vínculo captura el nombre tal cual
// Scenario: El identificador se ve antes de confirmar
// Scenario: Renombrar desde la paleta conserva el identificador
#[tokio::test]
async fn a_free_name_is_asked_about_created_and_renamed_from_the_shell() {
    let (endpoint, daemon) = spawn_daemon("shell-free-name").await;
    let (cmd_tx, cmd_rx) = unbounded_channel::<Command>();
    let (upd_tx, mut upd_rx) = unbounded_channel::<Update>();
    let actor = tokio::spawn(connection_actor(endpoint.clone(), Lang::Es, cmd_rx, upd_tx));
    let config = |snapshot: &meltemi::shell::live::FleetSnapshot, id: &str| {
        snapshot
            .rows
            .iter()
            .find(|row| row.profile && row.id == id)
            .map(|row| (row.name.clone(), row.underlying_agent.clone()))
    };

    // While it is typed, the daemon is asked what identifier the name would
    // get — and answers without creating anything.
    let typed = "claude-code Cuenta del trabajo";
    cmd_tx
        .send(Command::PreviewLink {
            input: typed.into(),
            agent: "claude-code".into(),
            label: "Cuenta del trabajo".into(),
        })
        .expect("the actor is listening");
    let preview = next_update(&mut upd_rx, |update| match update {
        Update::LinkPreview(preview) => Some(preview),
        _ => None,
    })
    .await;
    assert_eq!(
        preview.input, typed,
        "the answer says what it was asked about"
    );
    assert_eq!(preview.id.as_deref(), Some("cuenta-del-trabajo"));
    assert!(!preview.reuses_folder);
    cmd_tx
        .send(Command::FleetList)
        .expect("the actor is listening");
    let fleet = next_update(&mut upd_rx, |update| match update {
        Update::Fleet(snapshot) => Some(snapshot),
        _ => None,
    })
    .await;
    assert_eq!(
        config(&fleet, "cuenta-del-trabajo"),
        None,
        "asking created no configuration"
    );

    // Enter: the name travels as it was typed, capitals and spaces included,
    // and the notice brings the identifier and how to sign in.
    cmd_tx
        .send(Command::LinkSubscription {
            agent: "claude-code".into(),
            label: "Cuenta del trabajo".into(),
        })
        .expect("the actor is listening");
    let notice = next_update(&mut upd_rx, |update| match update {
        Update::Notice(text) if text.contains("creada") => Some(text),
        _ => None,
    })
    .await;
    assert!(
        notice.starts_with("configuración «Cuenta del trabajo» (cuenta-del-trabajo) creada; inicia sesión en ella una vez: "),
        "{notice}"
    );
    assert!(
        notice.contains("CLAUDE_CONFIG_DIR") && notice.contains("cuenta-del-trabajo"),
        "the notice carries the command to sign in: {notice}"
    );
    let fleet = next_update(&mut upd_rx, |update| match update {
        Update::Fleet(snapshot) => Some(snapshot),
        _ => None,
    })
    .await;
    assert_eq!(
        config(&fleet, "cuenta-del-trabajo"),
        Some(("Cuenta del trabajo".into(), Some("claude-code".into()))),
        "the Fleet lists it under its agent, by the name that was typed"
    );

    // Renamed from the palette: the Fleet shows the new name with the same
    // identifier.
    cmd_tx
        .send(Command::RenameSubscription {
            id: "cuenta-del-trabajo".into(),
            label: "Cliente A".into(),
        })
        .expect("the actor is listening");
    let notice = next_update(&mut upd_rx, |update| match update {
        Update::Notice(text) if text.contains("ahora se llama") => Some(text),
        _ => None,
    })
    .await;
    assert_eq!(notice, "`cuenta-del-trabajo` ahora se llama «Cliente A»");
    let fleet = next_update(&mut upd_rx, |update| match update {
        Update::Fleet(snapshot) => Some(snapshot),
        _ => None,
    })
    .await;
    assert_eq!(
        config(&fleet, "cuenta-del-trabajo"),
        Some(("Cliente A".into(), Some("claude-code".into())))
    );
    assert_eq!(
        config(&fleet, "cliente-a"),
        None,
        "renaming made no new identifier"
    );

    // A name the agent already has is refused in the language of the shell.
    cmd_tx
        .send(Command::LinkSubscription {
            agent: "claude-code".into(),
            label: "cliente a".into(),
        })
        .expect("the actor is listening");
    let notice = next_update(&mut upd_rx, |update| match update {
        Update::Notice(text) if text.contains("no se creó") => Some(text),
        _ => None,
    })
    .await;
    assert_eq!(
        notice,
        "«cliente a» no se creó: `claude-code` ya tiene una configuración llamada «cliente a»"
    );

    drop(cmd_tx);
    let _ = tokio::time::timeout(Duration::from_secs(5), actor).await;
    daemon.abort();
}

// Scenario: El reloj sigue moviendo los relojes
#[tokio::test]
async fn the_clock_keeps_ticking_and_stops_asking_for_the_session_list() {
    // Before this change the periodic tick asked for the whole session list,
    // which is what made "0 working" possible with an agent working: the state
    // was only as fresh as the last poll. The tick stays — the clocks and the
    // daemon's vitals need it — and it stops asking.
    //
    // Observable either way: a tick that still polled would push a fresh
    // `Sessions` update every two seconds. Five seconds covers two ticks.
    let (endpoint, daemon) = spawn_daemon("shell-clock").await;

    let (cmd_tx, cmd_rx) = unbounded_channel::<Command>();
    let (upd_tx, mut upd_rx) = unbounded_channel::<Update>();
    let actor = tokio::spawn(connection_actor(endpoint.clone(), Lang::Es, cmd_rx, upd_tx));

    // The connect-time refresh is expected and is not a tick.
    let mut seeded = false;
    let settle = async {
        while let Some(update) = upd_rx.recv().await {
            if matches!(update, Update::Sessions(_)) {
                seeded = true;
                break;
            }
        }
    };
    tokio::time::timeout(Duration::from_secs(10), settle)
        .await
        .expect("the actor seeded the table on connect");
    assert!(seeded, "the list is still fetched on connect");

    // Now the quiet part: no session moves, and two ticks pass.
    let mut polled_again = false;
    let mut still_ticking = false;
    let watch = async {
        while let Some(update) = upd_rx.recv().await {
            match update {
                Update::Sessions(_) => {
                    polled_again = true;
                    break;
                }
                // The tick's other errand, which proves the clock is alive
                // rather than merely silent.
                Update::Conn(_) => still_ticking = true,
                _ => {}
            }
        }
    };
    let _ = tokio::time::timeout(Duration::from_secs(5), watch).await;

    assert!(
        !polled_again,
        "the tick asked for the session list again; the state is supposed to arrive as it changes"
    );
    assert!(
        still_ticking,
        "the tick is gone entirely, so nothing would move the clocks"
    );

    drop(cmd_tx);
    let _ = tokio::time::timeout(Duration::from_secs(5), actor).await;
    daemon.abort();
}
