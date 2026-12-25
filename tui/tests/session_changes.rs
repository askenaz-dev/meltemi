// SPDX-License-Identifier: Apache-2.0

//! What a session changed, read from the terminal end to end
//! (paneles-a-un-gesto D3): `meltemi changes <session>` through the CLI's own
//! dispatcher, and the shell's view through its connection actor, against an
//! in-process daemon, the scripted `mock-agent` and temporary fixtures — never
//! this repository, never a real agent, never the network. Nothing here
//! mutates the process's environment, so the tests run side by side.

mod common;

use std::path::{Path, PathBuf};
use std::time::Duration;

use serde_json::{Value, json};

use meltemi_client::rpc::Peer;
use meltemi_proto::{InitializeParams, PROTOCOL_VERSION, PeerInfo, methods};

use common::{mock_agent_bin, spawn_daemon};

fn git(cwd: &Path, args: &[&str]) -> String {
    let out = std::process::Command::new("git")
        .args(args)
        .current_dir(cwd)
        .output()
        .expect("git runs");
    assert!(
        out.status.success(),
        "git {args:?} failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).into_owned()
}

/// A folder whose agent is the mock with `mock_args`, with a rule that lets it
/// write and three files of the person's; a repository with one commit when
/// `history` says so.
fn fixture(tag: &str, mock_args: &[&str], history: bool) -> PathBuf {
    let mock = mock_agent_bin();
    assert!(
        mock.exists(),
        "mock-agent binary not found at {}; run `cargo build --workspace` first",
        mock.display()
    );
    let mut command = format!("'{}'", mock.display().to_string().replace('\\', "/"));
    for arg in mock_args {
        command.push_str(&format!(", '{arg}'"));
    }
    let root =
        std::env::temp_dir().join(format!("meltemi-cli-changes-{}-{tag}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join(".meltemi")).unwrap();
    std::fs::create_dir_all(root.join("src")).unwrap();
    std::fs::write(
        root.join(".meltemi/config.toml"),
        format!("[agent]\ncommand = [{command}]\n"),
    )
    .unwrap();
    std::fs::write(
        root.join(".meltemi/permissions.toml"),
        "[[rule]]\neffect = \"allow\"\n",
    )
    .unwrap();
    std::fs::write(root.join("src/a.rs"), "fn a() {}\nfn old() {}\n").unwrap();
    std::fs::write(root.join("src/b.rs"), "fn b() {}\n").unwrap();
    std::fs::write(root.join("logo.bin"), [0u8, 1, 2, 0]).unwrap();
    if history {
        git(&root, &["init", "-q"]);
        git(&root, &["config", "user.email", "e2e@meltemi.test"]);
        git(&root, &["config", "user.name", "Meltemi E2E"]);
        git(&root, &["config", "commit.gpgsign", "false"]);
        git(&root, &["config", "core.autocrlf", "false"]);
        git(&root, &["add", "-A"]);
        git(&root, &["commit", "-q", "-m", "init"]);
    }
    root
}

/// Starts a free session on `root` as another surface would, waits for its
/// turn and answers its id. With `writes`, the agent writes that file.
async fn session(endpoint: &str, root: &Path, writes: Option<&str>) -> String {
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
                name: "changes-e2e".into(),
                version: "0".into(),
            },
        },
    )
    .await
    .expect("initialize");
    let mut instruction = "look around".to_string();
    if let Some(writes) = writes {
        let target = root.join(writes);
        std::fs::create_dir_all(target.parent().expect("a folder")).unwrap();
        instruction.push_str(&format!("\nPROPOSAL_PATH: {}", target.display()));
    }
    let started = tokio::time::timeout(
        Duration::from_secs(60),
        peer.request(
            methods::SESSION_START,
            &json!({ "projectRoot": root.display().to_string(), "instruction": instruction }),
        ),
    )
    .await
    .expect("session/start answered")
    .expect("session/start ok");
    assert_eq!(started["status"], "completed", "{started:#}");
    peer.close();
    started["sessionId"].as_str().expect("an id").to_string()
}

/// Runs `meltemi <args>` through the CLI's own dispatcher, with no terminal:
/// its exit code, its stdout and its stderr.
async fn meltemi(endpoint: &str, args: &[&str]) -> (i32, String, String) {
    let args: Vec<String> = args.iter().map(|arg| (*arg).to_string()).collect();
    let plan = meltemi::cli::plan(&args, false);
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let code = meltemi::dispatch(plan, endpoint, false, &mut out, &mut err).await;
    (
        code,
        String::from_utf8(out).expect("utf8 stdout"),
        String::from_utf8(err).expect("utf8 stderr"),
    )
}

/// Checks `value` against one `$defs` entry of a contract schema, for the
/// keywords that schema uses: `type`, `required`, `properties`, `items`,
/// `enum`, `$ref`, `minimum`, `minLength` and an anchored-prefix `pattern`.
/// The contract crate's conformance suite holds the Rust types to the same
/// file with a full validator; this holds what the CLI printed to it.
fn conforms(schema: &Value, def: &str, value: &Value, at: &str) {
    let rule = &schema["$defs"][def];
    assert!(rule.is_object(), "the schema defines `{def}`");
    check(schema, rule, value, at);
}

fn check(schema: &Value, rule: &Value, value: &Value, at: &str) {
    if let Some(reference) = rule["$ref"].as_str() {
        let def = reference
            .strip_prefix("#/$defs/")
            .unwrap_or_else(|| panic!("{at}: a local reference, got {reference}"));
        return conforms(schema, def, value, at);
    }
    if let Some(kind) = rule["type"].as_str() {
        let matches = match kind {
            "object" => value.is_object(),
            "array" => value.is_array(),
            "string" => value.is_string(),
            "boolean" => value.is_boolean(),
            "integer" => value.is_i64() || value.is_u64(),
            other => panic!("{at}: a type this check does not know: {other}"),
        };
        assert!(matches, "{at}: expected {kind}, got {value}");
    }
    if let Some(allowed) = rule["enum"].as_array() {
        assert!(
            allowed.contains(value),
            "{at}: {value} is not one of {allowed:?}"
        );
    }
    if let Some(minimum) = rule["minimum"].as_i64() {
        assert!(
            value.as_i64().is_some_and(|n| n >= minimum),
            "{at}: {value}"
        );
    }
    if let Some(shortest) = rule["minLength"].as_u64() {
        let length = value.as_str().map_or(0, |text| text.chars().count() as u64);
        assert!(length >= shortest, "{at}: {value} is too short");
    }
    if let Some(pattern) = rule["pattern"].as_str() {
        let prefix = pattern.strip_prefix('^').expect("an anchored prefix");
        assert!(
            value.as_str().is_some_and(|text| text.starts_with(prefix)),
            "{at}: {value} does not start with {prefix}"
        );
    }
    for required in rule["required"].as_array().into_iter().flatten() {
        let key = required.as_str().expect("a key");
        assert!(
            value.get(key).is_some(),
            "{at}: `{key}` is required: {value}"
        );
    }
    if let (Some(properties), Some(object)) = (rule["properties"].as_object(), value.as_object()) {
        for (key, inner) in object {
            if let Some(rule) = properties.get(key) {
                check(schema, rule, inner, &format!("{at}.{key}"));
            }
        }
    }
    if let (Some(items), Some(array)) = (rule.get("items"), value.as_array()) {
        for (nth, item) in array.iter().enumerate() {
            check(schema, items, item, &format!("{at}[{nth}]"));
        }
    }
}

fn contract() -> Value {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../proto/schemas/v1/session-changes.schema.json");
    serde_json::from_str(&std::fs::read_to_string(path).expect("the schema")).expect("JSON")
}

// Scenario: changes lista los archivos
#[tokio::test]
async fn changes_lists_one_line_per_file_with_its_kind_and_its_counts() {
    let root = fixture("list", &[], true);
    let (endpoint, daemon) = spawn_daemon("changes-list").await;
    common::accept_rules("changes-list", &root);
    let id = session(&endpoint, &root, None).await;
    // The session modified two files.
    std::fs::write(root.join("src/a.rs"), "fn a() {}\nfn new() {}\n").unwrap();
    std::fs::write(
        root.join("src/b.rs"),
        "fn b() {}\nfn more() {}\nfn and_more() {}\n",
    )
    .unwrap();

    let (code, out, err) = meltemi(&endpoint, &["changes", &id]).await;
    assert_eq!(code, 0, "{err}");
    assert_eq!(
        out.lines().collect::<Vec<_>>(),
        ["M src/a.rs  +1 -1", "M src/b.rs  +2 -0"],
        "two lines, each with its kind and its counts, and nothing else on stdout"
    );
    assert!(
        err.contains("compared with the restore point taken at")
            && err.contains("what you changed in the folder"),
        "what it was compared with is said beside it: {err}"
    );

    // An unknown session is the daemon's refusal, with the contract's code.
    let (code, out, err) = meltemi(
        &endpoint,
        &["changes", "00000000-0000-4000-8000-000000000000"],
    )
    .await;
    assert_eq!(code, 11, "{err}");
    assert!(out.is_empty() && err.contains("no session"), "{out}{err}");
    // Without a session the verb is what it always was: the method's changes.
    let (code, _, _) = meltemi(&endpoint, &["changes", &id, "extra"]).await;
    assert_eq!(code, 2, "a stray word is a usage error");

    daemon.abort();
    let _ = std::fs::remove_dir_all(&root);
}

// Scenario: changes --diff con ruta
#[tokio::test]
async fn changes_with_diff_prints_the_diff_of_that_file_or_of_all() {
    let root = fixture("diff", &[], true);
    let (endpoint, daemon) = spawn_daemon("changes-diff").await;
    common::accept_rules("changes-diff", &root);
    let id = session(&endpoint, &root, Some("docs/plan.md")).await;
    std::fs::write(root.join("src/a.rs"), "fn a() {}\nfn new() {}\n").unwrap();
    std::fs::write(root.join("logo.bin"), [0u8, 9, 9, 0, 1]).unwrap();
    std::fs::write(root.join(".env"), "TOKEN=never-printed\n").unwrap();

    let (code, out, err) = meltemi(&endpoint, &["changes", &id, "--diff", "src/a.rs"]).await;
    assert_eq!(code, 0, "{err}");
    assert!(
        out.starts_with("diff --git a/src/a.rs b/src/a.rs\n"),
        "the output is the diff of that file: {out}"
    );
    assert!(
        out.contains("\n-fn old() {}\n") && out.contains("\n+fn new() {}\n"),
        "{out}"
    );
    assert_eq!(
        out.matches("diff --git").count(),
        1,
        "of that file and of no other: {out}"
    );
    assert!(err.is_empty(), "a diff printed whole needs no note: {err}");

    // Every file: each diff on stdout, and on stderr what was not printed.
    let (code, out, err) = meltemi(&endpoint, &["changes", &id, "--diff"]).await;
    assert_eq!(code, 0, "{err}");
    assert!(
        out.contains("diff --git a/src/a.rs b/src/a.rs")
            && out.contains("diff --git a/docs/plan.md b/docs/plan.md")
            && out.contains("+# Proposal"),
        "{out}"
    );
    assert!(
        err.contains("logo.bin: binary") && err.contains(".env: not printed"),
        "{err}"
    );
    assert!(
        !out.contains("never-printed") && !err.contains("never-printed"),
        "the content of a file that holds secrets reaches neither stream"
    );
    assert!(err.contains("compared with the restore point"), "{err}");

    // Under a machine format the answers are the contract's, one per file.
    let (code, out, _) = meltemi(&endpoint, &["changes", &id, "--diff", "--json"]).await;
    assert_eq!(code, 0);
    let all: Value = serde_json::from_str(out.trim()).expect("one JSON document");
    let schema = contract();
    let answers = all.as_array().expect("one answer per file");
    assert_eq!(answers.len(), 4, "{all:#}");
    for answer in answers {
        conforms(&schema, "diffResult", answer, "diff");
    }
    let (_, one, _) = meltemi(&endpoint, &["changes", &id, "--diff", ".env", "--json"]).await;
    let one: Value = serde_json::from_str(one.trim()).expect("one JSON document");
    conforms(&schema, "diffResult", &one, "diff");
    assert_eq!(one["secret"], true);
    assert_eq!(one["diff"], "");

    daemon.abort();
    let _ = std::fs::remove_dir_all(&root);
}

// Scenario: changes --json es el contrato
#[tokio::test]
async fn changes_under_json_prints_the_answer_of_the_contract() {
    let root = fixture("json", &[], true);
    let (endpoint, daemon) = spawn_daemon("changes-json").await;
    common::accept_rules("changes-json", &root);
    let id = session(&endpoint, &root, Some("docs/plan.md")).await;
    std::fs::write(root.join("src/a.rs"), "fn a() {}\n").unwrap();
    std::fs::remove_file(root.join("src/b.rs")).unwrap();
    std::fs::write(root.join("logo.bin"), [0u8, 9, 9, 0, 1]).unwrap();

    let (code, out, err) = meltemi(&endpoint, &["changes", &id, "--json"]).await;
    assert_eq!(code, 0, "{err}");
    assert_eq!(out.trim().lines().count(), 1, "one line, one object: {out}");
    assert!(err.is_empty(), "a machine answer carries no prose: {err}");
    let answer: Value = serde_json::from_str(out.trim()).expect("valid JSON");
    conforms(&contract(), "changesResult", &answer, "changes");
    // And it is the answer itself, not a rendering of it: it reads back as the
    // contract's type and says what the human listing says.
    let typed: meltemi_proto::SessionChangesResult =
        serde_json::from_value(answer.clone()).expect("the contract's type");
    assert_eq!(typed.session_id, id);
    let kinds: Vec<(&str, &str)> = answer["files"]
        .as_array()
        .expect("files")
        .iter()
        .map(|file| {
            (
                file["path"].as_str().unwrap(),
                file["kind"].as_str().unwrap(),
            )
        })
        .collect();
    assert_eq!(
        kinds,
        [
            ("docs/plan.md", "added"),
            ("logo.bin", "modified"),
            ("src/a.rs", "modified"),
            ("src/b.rs", "deleted"),
        ]
    );
    assert_eq!(answer["point"]["kind"], "checkpoint");
    assert!(answer["point"]["takenAt"].is_string());

    // The same under YAML: a document, with the same fields.
    let (code, yaml, _) = meltemi(&endpoint, &["changes", &id, "--yaml"]).await;
    assert_eq!(code, 0);
    assert!(
        yaml.contains("\"sessionId\"") && yaml.contains("\"truncated\": false"),
        "{yaml}"
    );

    daemon.abort();
    let _ = std::fs::remove_dir_all(&root);
}

#[tokio::test]
async fn without_a_restore_point_it_says_so_on_stderr_and_lists_what_the_agent_touched() {
    let root = fixture("plain", &["--report-tools"], false);
    let (endpoint, daemon) = spawn_daemon("changes-plain").await;
    common::accept_rules("changes-plain", &root);
    let id = session(&endpoint, &root, Some("docs/plan.md")).await;

    let (code, out, err) = meltemi(&endpoint, &["changes", &id]).await;
    assert_eq!(
        code, 0,
        "having no point is an answer, not a failure: {err}"
    );
    assert_eq!(
        out, "? docs/plan.md\n",
        "what its log says the agent touched"
    );
    assert!(
        err.contains("no restore point: the folder is not a git repository")
            && err.contains("no diff of them"),
        "{err}"
    );

    // Asked for diffs, there are none to print: stdout stays empty, and the
    // reason and the files are said beside it.
    let (code, out, err) = meltemi(&endpoint, &["changes", &id, "--diff"]).await;
    assert_eq!(code, 0);
    assert!(out.is_empty(), "{out}");
    assert!(
        err.contains("no restore point") && err.contains("? docs/plan.md"),
        "{err}"
    );
    let (code, out, err) = meltemi(&endpoint, &["changes", &id, "--diff", "docs/plan.md"]).await;
    assert_eq!(code, 0);
    assert!(
        out.is_empty() && err.contains("no restore point"),
        "{out}{err}"
    );

    // The contract says the same to a script.
    let (_, json, _) = meltemi(&endpoint, &["changes", &id, "--json"]).await;
    let answer: Value = serde_json::from_str(json.trim()).expect("valid JSON");
    conforms(&contract(), "changesResult", &answer, "changes");
    assert_eq!(answer["noPoint"], "not_a_git_repo");
    assert_eq!(answer["files"][0]["kind"], "touched");

    daemon.abort();
    let _ = std::fs::remove_dir_all(&root);
}

/// The shell on the detail of `session`, with `c` pressed: its connection
/// actor asks the daemon by contract, and what comes back is applied and drawn
/// as the terminal would show it.
async fn shell_changes(endpoint: &str, session: &str, root: &Path) -> String {
    use meltemi::shell::conn::{Command, connection_actor};
    use meltemi::shell::keymap::Action;
    use meltemi::shell::live::{LiveData, SessionRow, Update};
    use meltemi::shell::messages::Lang;
    use meltemi::shell::present::{Presentation, PresentationEnv};
    use meltemi::shell::render::{ConnState, ShellCtx, render};
    use meltemi::shell::state::{Drill, Effect, ShellState};
    use tokio::sync::mpsc::unbounded_channel;

    let (cmd_tx, cmd_rx) = unbounded_channel::<Command>();
    let (upd_tx, mut upd_rx) = unbounded_channel::<Update>();
    let actor = tokio::spawn(connection_actor(
        endpoint.to_string(),
        Lang::Es,
        cmd_rx,
        upd_tx,
    ));

    let mut live = LiveData::new();
    live.apply(Update::Conn(ConnState::Connected {
        version: "0".into(),
        uptime_s: 0,
        sessions: 1,
    }));
    live.apply(Update::Sessions(vec![SessionRow {
        id: session.to_string(),
        agent: "mock-agent".into(),
        state: meltemi_proto::SessionState::Ended,
        project_root: root.display().to_string(),
        resumable: false,
        agent_id: None,
        profile: None,
        profile_label: None,
        title: None,
        mode: None,
        model: None,
        started_at: "2026-12-24T10:00:00Z".into(),
        ended_at: Some("2026-12-24T10:01:00Z".into()),
    }]));
    let mut state = ShellState::new();
    state.reduce(Action::DrillIn);
    // The key, in the detail of the session.
    assert_eq!(
        state.reduce(Action::Local('c')),
        Some(Effect::SessionChanges)
    );
    assert_eq!(state.drill(), Some(&Drill::Changes));
    meltemi::shell::changes::open(&mut live, &cmd_tx);

    // The list, and with it the diff of the file in focus when there is one.
    let reading = async {
        let mut listed = None;
        while let Some(update) = upd_rx.recv().await {
            let (is_list, is_diff) = (
                matches!(update, Update::Changes { .. }),
                matches!(update, Update::ChangesDiff { .. }),
            );
            if let Update::Changes {
                answer: Ok(answer), ..
            } = &update
            {
                listed = Some(answer.point.is_some() && !answer.files.is_empty());
            }
            if is_list || is_diff {
                live.apply(update);
            }
            if is_diff || listed == Some(false) {
                break;
            }
        }
    };
    tokio::time::timeout(Duration::from_secs(30), reading)
        .await
        .expect("the shell read the session's changes");

    let ctx = ShellCtx {
        present: Presentation::resolve(&PresentationEnv {
            lang: Some("es.UTF-8".into()),
            ..Default::default()
        }),
        lang: Lang::Es,
        project: false,
        via: None,
    };
    let mut terminal =
        ratatui::Terminal::new(ratatui::backend::TestBackend::new(120, 40)).expect("a terminal");
    terminal
        .draw(|frame| render(frame, &state, &live, &ctx))
        .expect("draw");
    let buffer = terminal.backend().buffer().clone();
    let mut screen = String::new();
    for y in 0..buffer.area.height {
        for x in 0..buffer.area.width {
            screen.push_str(buffer[(x, y)].symbol());
        }
        screen.push('\n');
    }
    drop(cmd_tx);
    let _ = tokio::time::timeout(Duration::from_secs(5), actor).await;
    screen
}

// Scenario: La tecla abre los cambios
#[tokio::test]
async fn the_shell_lists_what_a_real_session_changed_and_opens_the_diff_in_focus() {
    let root = fixture("shell", &[], true);
    let (endpoint, daemon) = spawn_daemon("changes-shell").await;
    common::accept_rules("changes-shell", &root);
    let id = session(&endpoint, &root, Some("docs/plan.md")).await;
    std::fs::write(root.join("src/a.rs"), "fn a() {}\nfn new() {}\n").unwrap();

    let screen = shell_changes(&endpoint, &id, &root).await;
    assert!(
        screen.contains("A docs/plan.md") && screen.contains("añadido"),
        "the new file, with its kind in a sign and a word: {screen}"
    );
    assert!(
        screen.contains("M src/a.rs  +1 -1  modificado"),
        "the modified one, with its counts: {screen}"
    );
    assert!(
        screen.contains("Cambios — 2 archivo(s)") && screen.contains("desde 20"),
        "how many, and since when it compares: {screen}"
    );
    // The file in focus has its diff open under it, read by contract.
    assert!(
        screen.contains("+++ b/docs/plan.md") && screen.contains("+# Proposal"),
        "{screen}"
    );

    daemon.abort();
    let _ = std::fs::remove_dir_all(&root);
}

// Scenario: Sin punto de restauración se dice en el shell
#[tokio::test]
async fn the_shell_says_there_is_no_restore_point_and_lists_what_the_agent_touched() {
    let root = fixture("shell-plain", &["--report-tools"], false);
    let (endpoint, daemon) = spawn_daemon("changes-shell-plain").await;
    common::accept_rules("changes-shell-plain", &root);
    let id = session(&endpoint, &root, Some("docs/plan.md")).await;

    let screen = shell_changes(&endpoint, &id, &root).await;
    assert!(
        screen.contains("no tiene punto de restauración: la carpeta no es un repositorio git"),
        "it says there is none, in words, and why: {screen}"
    );
    assert!(
        screen.contains("? docs/plan.md  tocado"),
        "and lists what the agent touched: {screen}"
    );
    assert!(screen.contains("según el registro"), "{screen}");

    daemon.abort();
    let _ = std::fs::remove_dir_all(&root);
}
