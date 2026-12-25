// SPDX-License-Identifier: Apache-2.0

//! End-to-end tests of what a session changed in its folder
//! (paneles-a-un-gesto D3), driving an ephemeral daemon and the scripted
//! `mock-agent` against temporary fixtures — never this repo, never a real
//! agent, never the network (constitution §5).
//!
//! `session/changes` and `session/diff` read the person's project. What these
//! tests hold them to is that they only read: the folder, the index, the
//! branches and the stash are compared byte for byte around every call.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde_json::{Value, json};
use tokio::sync::mpsc;

use meltemi_proto::{
    InitializeParams, PROTOCOL_VERSION, PeerInfo, SessionChangesResult, SessionDiffResult, methods,
};
use meltemid::rpc::Peer;
use meltemid::server::{DaemonState, serve_until_shutdown};
use meltemid::session_changes::{LONGEST_DIFF_LINE, MOST_DIFF_BYTES, MOST_FILES};
use meltemid::transport::{Listener, connect};

fn mock_path() -> String {
    let mut dir = std::env::current_exe().expect("current exe");
    dir.pop();
    if dir.ends_with("deps") {
        dir.pop();
    }
    let mock = dir.join(if cfg!(windows) {
        "mock-agent.exe"
    } else {
        "mock-agent"
    });
    assert!(
        mock.exists(),
        "run `cargo build --workspace` first ({} is missing)",
        mock.display()
    );
    mock.display().to_string().replace('\\', "/")
}

fn test_endpoint(tag: &str) -> String {
    #[cfg(windows)]
    {
        format!(
            r"\\.\pipe\meltemid-e2e-cambios-{}-{tag}",
            std::process::id()
        )
    }
    #[cfg(unix)]
    {
        std::env::temp_dir()
            .join(format!(
                "meltemid-e2e-cambios-{}-{tag}.sock",
                std::process::id()
            ))
            .to_string_lossy()
            .into_owned()
    }
}

/// The path spelled the way the registry spells it (see `e2e_sesion_libre`).
fn resolved(root: &Path) -> PathBuf {
    let resolved = root.canonicalize().unwrap_or_else(|_| root.to_path_buf());
    #[cfg(windows)]
    {
        let shown = resolved.to_string_lossy();
        if let Some(plain) = shown.strip_prefix(r"\\?\")
            && !plain.starts_with("UNC\\")
        {
            return PathBuf::from(plain);
        }
    }
    resolved
}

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

/// A folder whose agent is the mock, with rules that let it write, one change
/// of one task, and a few files of the person's. Not yet a repository.
fn folder(tag: &str) -> PathBuf {
    folder_with(tag, &[], "allow")
}

/// The same folder, with more switches for the mock and a rule that decides
/// every request it makes with `effect`.
fn folder_with(tag: &str, mock_args: &[&str], effect: &str) -> PathBuf {
    let root =
        std::env::temp_dir().join(format!("meltemi-e2e-cambios-{}-{tag}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join(".meltemi/changes/dark-mode")).unwrap();
    std::fs::create_dir_all(root.join("src")).unwrap();
    let root = resolved(&root);
    let mock = mock_path();
    std::fs::write(
        root.join(".meltemi/registry.toml"),
        format!(
            "version = \"cambios-e2e\"\n\
             [[agents]]\nid = \"lane\"\nname = \"Lane\"\nlevel = 1\n\
             bin = \"mock-agent\"\nacp-args = ['--load-session']\ncandidate-paths = ['{mock}']\n"
        ),
    )
    .unwrap();
    let registry = root
        .join(".meltemi/registry.toml")
        .display()
        .to_string()
        .replace('\\', "/");
    let more: String = mock_args.iter().map(|arg| format!(", '{arg}'")).collect();
    std::fs::write(
        root.join(".meltemi/config.toml"),
        format!(
            "[agent]\ncommand = ['{mock}', '--load-session'{more}]\n\n\
             [fleet]\nregistry = '{registry}'\n"
        ),
    )
    .unwrap();
    std::fs::write(
        root.join(".meltemi/permissions.toml"),
        format!("[[rule]]\neffect = \"{effect}\"\n"),
    )
    .unwrap();
    accept_rules(&format!("cambios-{tag}"), &root);
    std::fs::write(
        root.join(".meltemi/changes/dark-mode/tasks.md"),
        "## 1. Build\n\n- [ ] 1.1 Add the toggle\n",
    )
    .unwrap();
    std::fs::write(root.join("src/total.txt"), "one\ntwo\nthree\n").unwrap();
    std::fs::write(root.join("src/old.txt"), "to be deleted\nby the session\n").unwrap();
    std::fs::write(root.join("src/moved.txt"), "moves as it is\n").unwrap();
    std::fs::write(root.join(".gitignore"), "*.log\nbuild/\n").unwrap();
    root
}

/// The same folder as a repository with one commit, and with what a person
/// leaves around before a session: something untracked and something ignored.
fn repository(tag: &str) -> PathBuf {
    let root = folder(tag);
    git(&root, &["init", "-q"]);
    git(&root, &["config", "user.email", "e2e@meltemi.test"]);
    git(&root, &["config", "user.name", "Meltemi E2E"]);
    git(&root, &["config", "commit.gpgsign", "false"]);
    git(&root, &["config", "core.autocrlf", "false"]);
    git(&root, &["add", "-A"]);
    git(&root, &["commit", "-q", "-m", "init"]);
    std::fs::write(root.join("notes.md"), "a note nobody added\n").unwrap();
    std::fs::write(root.join("debug.log"), "ignored\n").unwrap();
    root
}

async fn spawn_daemon(tag: &str) -> (String, tokio::task::JoinHandle<()>) {
    let endpoint = test_endpoint(tag);
    let listener = Listener::bind(&endpoint).await.expect("bind");
    let (shutdown_tx, shutdown_rx) = mpsc::channel(1);
    let state = DaemonState::for_test(&format!("cambios-{tag}"), shutdown_tx);
    let handle = tokio::spawn(serve_until_shutdown(listener, state, shutdown_rx));
    (endpoint, handle)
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
                name: "e2e-cambios-client".into(),
                version: "0.0.0".into(),
            },
        },
    )
    .await
    .expect("initialize");
    peer
}

async fn request(peer: &Peer, method: &str, params: Value) -> Value {
    tokio::time::timeout(Duration::from_secs(60), peer.request(method, &params))
        .await
        .unwrap_or_else(|_| panic!("{method} answered"))
        .unwrap_or_else(|e| panic!("{method} ok: {e}"))
}

/// Starts a free session whose agent writes `writes` (a path inside the
/// folder) and waits for its turn. Answers the `session/start` result.
async fn free_session(peer: &Peer, root: &Path, writes: &str) -> Value {
    let target = root.join(writes);
    if let Some(parent) = target.parent() {
        std::fs::create_dir_all(parent).unwrap();
    }
    let started = request(
        peer,
        methods::SESSION_START,
        json!({
            "projectRoot": root.display().to_string(),
            "instruction": format!("write the plan\nPROPOSAL_PATH: {}", target.display()),
        }),
    )
    .await;
    assert_eq!(started["status"], "completed", "{started:#}");
    assert!(target.is_file(), "the agent wrote {}", target.display());
    started
}

async fn changes(peer: &Peer, session_id: &str) -> SessionChangesResult {
    let answer = request(
        peer,
        methods::SESSION_CHANGES,
        json!({ "sessionId": session_id }),
    )
    .await;
    serde_json::from_value(answer.clone())
        .unwrap_or_else(|e| panic!("session/changes answers its contract ({e}): {answer:#}"))
}

async fn diff(peer: &Peer, session_id: &str, path: &str) -> SessionDiffResult {
    let answer = request(
        peer,
        methods::SESSION_DIFF,
        json!({ "sessionId": session_id, "path": path }),
    )
    .await;
    serde_json::from_value(answer.clone())
        .unwrap_or_else(|e| panic!("session/diff answers its contract ({e}): {answer:#}"))
}

/// One line per file: its sign, its path and its counts, as a surface lists it.
fn listed(result: &SessionChangesResult) -> Vec<String> {
    result
        .files
        .iter()
        .map(|file| {
            let sign = serde_json::to_value(file.kind).expect("a kind");
            let count = |n: Option<u32>| n.map_or("?".to_string(), |n| n.to_string());
            format!(
                "{} {} +{} -{}",
                sign.as_str().expect("a word"),
                file.path,
                count(file.added),
                count(file.removed)
            )
        })
        .collect()
}

/// Everything a reading must leave as it was: every file of the folder and of
/// its `.git`, by content, and what git itself says of the index, the refs and
/// the stash.
fn everything_of(root: &Path) -> BTreeMap<String, Vec<u8>> {
    fn walk(dir: &Path, root: &Path, into: &mut BTreeMap<String, Vec<u8>>) {
        for entry in std::fs::read_dir(dir).expect("a folder").flatten() {
            let path = entry.path();
            let kind = entry.file_type().expect("a kind");
            if kind.is_dir() {
                walk(&path, root, into);
            } else {
                let name = path
                    .strip_prefix(root)
                    .expect("inside")
                    .to_string_lossy()
                    .replace('\\', "/");
                into.insert(name, std::fs::read(&path).unwrap_or_default());
            }
        }
    }
    let mut all = BTreeMap::new();
    walk(root, root, &mut all);
    for (name, args) in [
        ("git: refs", vec!["for-each-ref"]),
        ("git: head", vec!["symbolic-ref", "HEAD"]),
        (
            "git: staged",
            vec!["diff", "--cached", "--raw", "--no-abbrev"],
        ),
        ("git: stash", vec!["stash", "list"]),
        ("git: objects", vec!["count-objects", "-v"]),
    ] {
        let out = std::process::Command::new("git")
            .arg("--no-optional-locks")
            .args(&args)
            .current_dir(root)
            .output()
            .expect("git runs");
        all.insert(name.to_string(), out.stdout);
    }
    all
}

/// What differs between two readings of [`everything_of`], by name.
fn differences(
    before: &BTreeMap<String, Vec<u8>>,
    after: &BTreeMap<String, Vec<u8>>,
) -> Vec<String> {
    let mut names: Vec<String> = before
        .iter()
        .filter(|(name, content)| after.get(*name) != Some(content))
        .map(|(name, _)| format!("changed or gone: {name}"))
        .collect();
    names.extend(
        after
            .keys()
            .filter(|name| !before.contains_key(*name))
            .map(|name| format!("new: {name}")),
    );
    names
}

// Scenario: Un archivo nuevo y uno modificado
#[tokio::test]
async fn a_new_file_and_a_modified_one_are_listed_with_their_counts() {
    let root = repository("list");
    let (endpoint, daemon) = spawn_daemon("list").await;
    let peer = init_client(&endpoint).await;

    let started = free_session(&peer, &root, "docs/plan.md").await;
    let session_id = started["sessionId"].as_str().expect("a session id");
    // What the person does in the folder after the point counts too: nothing
    // tells it apart from what the agent did.
    std::fs::write(root.join("src/total.txt"), "one\n2\nthree\nfour\n").unwrap();

    let result = changes(&peer, session_id).await;
    let plan_lines = std::fs::read_to_string(root.join("docs/plan.md"))
        .unwrap()
        .lines()
        .count();
    assert_eq!(
        listed(&result),
        [
            format!("added docs/plan.md +{plan_lines} -0"),
            "modified src/total.txt +2 -1".to_string(),
        ],
        "the two files, and neither the untracked note that did not change, the ignored \
         log nor the daemon's own registry: {result:#?}"
    );
    assert_eq!(result.total, 2);
    assert_eq!(
        (result.added, result.removed),
        (plan_lines as u64 + 2, 1),
        "the sums of what was counted"
    );
    assert!(!result.truncated);
    assert_eq!(result.tree, root.display().to_string());

    // Against what, and since when.
    let point = result.point.expect("a session with history has a point");
    assert_eq!(point.kind, meltemi_proto::ChangesPointKind::Checkpoint);
    assert_eq!(
        point.git_ref.as_deref(),
        started["checkpointRef"].as_str(),
        "the point the session declared when it started"
    );
    assert_eq!(point.session_id.as_deref(), Some(session_id));
    assert_eq!(
        point.rev,
        git(
            &root,
            &["rev-parse", started["checkpointRef"].as_str().unwrap()]
        )
        .trim()
    );
    let taken = point.taken_at.expect("it says when the point was taken");
    assert!(
        taken.len() >= 20 && taken.ends_with('Z') && taken.contains('T'),
        "an RFC 3339 moment in UTC: {taken}"
    );
    assert!(result.no_point.is_none());

    // The same answer by either root, and by none.
    let by_root = request(
        &peer,
        methods::SESSION_CHANGES,
        json!({ "sessionId": session_id, "projectRoot": root.display().to_string() }),
    )
    .await;
    assert_eq!(by_root["files"].as_array().map(Vec::len), Some(2));

    peer.close();
    daemon.abort();
    let _ = std::fs::remove_dir_all(&root);
}

// Scenario: El diff de un archivo
#[tokio::test]
async fn the_diff_of_a_file_is_taken_from_the_point() {
    let root = repository("diff");
    let (endpoint, daemon) = spawn_daemon("diff").await;
    let peer = init_client(&endpoint).await;

    let started = free_session(&peer, &root, "docs/plan.md").await;
    let session_id = started["sessionId"].as_str().expect("a session id");
    std::fs::write(root.join("src/total.txt"), "one\n2\nthree\n").unwrap();
    std::fs::remove_file(root.join("src/old.txt")).unwrap();
    // The note was untracked when the point was taken, and the point holds it:
    // editing it is a modification, with a diff.
    std::fs::write(root.join("notes.md"), "a note nobody added\nand a line\n").unwrap();
    std::fs::rename(root.join("src/moved.txt"), root.join("src/renamed.txt")).unwrap();

    let result = changes(&peer, session_id).await;
    let plan_lines = std::fs::read_to_string(root.join("docs/plan.md"))
        .unwrap()
        .lines()
        .count();
    assert_eq!(
        listed(&result),
        [
            format!("added docs/plan.md +{plan_lines} -0"),
            "modified notes.md +1 -0".to_string(),
            "deleted src/old.txt +0 -2".to_string(),
            "renamed src/renamed.txt +0 -0".to_string(),
            "modified src/total.txt +1 -1".to_string(),
        ],
        "{result:#?}"
    );
    let renamed = &result.files[3];
    assert_eq!(renamed.old_path.as_deref(), Some("src/moved.txt"));

    let modified = diff(&peer, session_id, "src/total.txt").await;
    assert!(
        modified.diff.contains("-two\n") && modified.diff.contains("+2\n"),
        "the lines that changed since the point: {}",
        modified.diff
    );
    assert!(
        modified
            .diff
            .starts_with("diff --git a/src/total.txt b/src/total.txt\n")
            && modified.diff.contains("\n@@ -1,3 +1,3 @@\n"),
        "a unified diff: {}",
        modified.diff
    );
    assert!(!modified.truncated && !modified.binary && !modified.secret);

    let new = diff(&peer, session_id, "docs/plan.md").await;
    assert!(
        new.diff.contains("\n--- /dev/null\n+++ b/docs/plan.md\n")
            && new
                .diff
                .contains(&format!("\n@@ -0,0 +1,{plan_lines} @@\n")),
        "a file the point does not hold is all additions: {}",
        new.diff
    );
    assert_eq!(
        new.diff.lines().filter(|l| l.starts_with('+')).count(),
        plan_lines + 1,
        "every line of it, and the heading that names it"
    );

    let deleted = diff(&peer, session_id, "src/old.txt").await;
    assert!(
        deleted.diff.contains("deleted file mode") && deleted.diff.contains("-to be deleted\n"),
        "{}",
        deleted.diff
    );
    let note = diff(&peer, session_id, "notes.md").await;
    assert!(note.diff.contains("+and a line\n"), "{}", note.diff);

    // What did not change, what git ignores, a folder and a name nobody has
    // have no diff — and are not an error.
    for path in [".gitignore", "debug.log", "src", "nowhere.txt"] {
        let nothing = diff(&peer, session_id, path).await;
        assert_eq!(nothing.diff, "", "{path}");
        assert!(!nothing.truncated && nothing.no_point.is_none(), "{path}");
    }
    // A path that is not one of the folder's is refused before anything is read.
    for path in ["../outside.txt", "/etc/passwd", "src/../../x", "C:\\x"] {
        let refused = peer
            .request(
                methods::SESSION_DIFF,
                &json!({ "sessionId": session_id, "path": path }),
            )
            .await;
        assert!(refused.is_err(), "{path} is refused: {refused:?}");
    }

    peer.close();
    daemon.abort();
    let _ = std::fs::remove_dir_all(&root);
}

// Scenario: Un diff demasiado grande se trunca y lo dice
#[tokio::test]
async fn a_diff_past_the_bound_is_cut_and_says_so() {
    let root = repository("bound");
    let (endpoint, daemon) = spawn_daemon("bound").await;
    let peer = init_client(&endpoint).await;

    let started = free_session(&peer, &root, "docs/plan.md").await;
    let session_id = started["sessionId"].as_str().expect("a session id");
    // A tracked file rewritten whole and a new one, each several times the
    // bound; and a file of one line longer than any screen pans.
    let many: String = (0..20_000)
        .map(|n| format!("line {n} of a file nobody reads in a panel\n"))
        .collect();
    assert!(many.len() > MOST_DIFF_BYTES * 3);
    std::fs::write(root.join("src/total.txt"), &many).unwrap();
    std::fs::write(root.join("src/generated.txt"), &many).unwrap();
    std::fs::write(
        root.join("src/minified.js"),
        format!("{}\nend\n", "x".repeat(LONGEST_DIFF_LINE * 3)),
    )
    .unwrap();

    for path in ["src/total.txt", "src/generated.txt"] {
        let cut = diff(&peer, session_id, path).await;
        assert!(cut.truncated, "{path} is marked as cut");
        assert!(
            cut.diff.len() <= MOST_DIFF_BYTES,
            "{path}: {} bytes left the daemon",
            cut.diff.len()
        );
        assert!(
            cut.diff.len() > MOST_DIFF_BYTES / 2 && cut.diff.ends_with('\n'),
            "{path}: it is cut at the end of a line, not emptied"
        );
        assert!(cut.diff.contains("+line 0 of a file"), "{path}");
    }
    let long = diff(&peer, session_id, "src/minified.js").await;
    assert!(long.truncated, "a line that was cut is a cut");
    let longest = long.diff.lines().map(|l| l.chars().count()).max().unwrap();
    assert_eq!(longest, LONGEST_DIFF_LINE + 1, "the line and its mark");
    assert!(long.diff.contains("…\n+end\n"), "what follows is whole");

    // The list still counts them whole: the bound is on what is sent to read.
    let result = changes(&peer, session_id).await;
    let total = result
        .files
        .iter()
        .find(|f| f.path == "src/total.txt")
        .expect("listed");
    assert_eq!((total.added, total.removed), (Some(20_000), Some(3)));

    peer.close();
    daemon.abort();
    let _ = std::fs::remove_dir_all(&root);
}

// Scenario: Leer no cambia nada
#[tokio::test]
async fn reading_leaves_the_folder_the_index_the_branches_and_the_stash_as_they_were() {
    let root = repository("readonly");
    let (endpoint, daemon) = spawn_daemon("readonly").await;
    let peer = init_client(&endpoint).await;

    let started = free_session(&peer, &root, "docs/plan.md").await;
    let session_id = started["sessionId"].as_str().expect("a session id");
    // Every state a person can leave a repository in: staged and not
    // committed, staged and edited again, edited and not staged, deleted, new,
    // a second branch, and something in the stash.
    std::fs::write(root.join("src/stashed.txt"), "put away\n").unwrap();
    git(&root, &["add", "src/stashed.txt"]);
    git(&root, &["stash", "push", "-q", "-m", "the person's own"]);
    git(&root, &["branch", "theirs"]);
    std::fs::write(root.join("src/staged.txt"), "staged\n").unwrap();
    git(&root, &["add", "src/staged.txt"]);
    std::fs::write(root.join("src/staged.txt"), "staged\nand edited again\n").unwrap();
    std::fs::write(root.join("src/total.txt"), "one\n2\nthree\n").unwrap();
    std::fs::remove_file(root.join("src/old.txt")).unwrap();
    std::fs::rename(root.join("src/moved.txt"), root.join("src/renamed.txt")).unwrap();
    std::fs::write(root.join("picture.bin"), [0u8, 159, 146, 150, 0, 1]).unwrap();

    let before = everything_of(&root);
    assert!(
        before.contains_key(".git/index") && before.contains_key("git: stash"),
        "the reading sees the index and the stash"
    );
    assert!(!before["git: stash"].is_empty() && !before["git: staged"].is_empty());

    let result = changes(&peer, session_id).await;
    assert!(result.files.len() >= 6, "{result:#?}");
    for file in &result.files {
        let _ = diff(&peer, session_id, &file.path).await;
    }
    // And once more, as a surface that refreshes does.
    let again = changes(&peer, session_id).await;
    assert_eq!(listed(&result), listed(&again));

    let after = everything_of(&root);
    assert_eq!(
        differences(&before, &after),
        Vec::<String>::new(),
        "nothing in the folder or in its `.git` changed: not a file, not the index, not a \
         ref, not the stash, not one object"
    );
    // The index it compared through is the daemon's own, kept with its data,
    // and it is gone when the answer leaves.
    let scratch = meltemid::test_state::base("cambios-readonly").join("data/scratch/changes");
    let left: Vec<_> = std::fs::read_dir(&scratch)
        .expect("the daemon compared through its own folder")
        .flatten()
        .map(|entry| entry.file_name())
        .collect();
    assert!(left.is_empty(), "nothing is left behind: {left:?}");

    peer.close();
    daemon.abort();
    let _ = std::fs::remove_dir_all(&root);
}

#[tokio::test]
async fn a_binary_file_and_one_that_holds_secrets_are_listed_and_not_sent() {
    let root = folder("withheld");
    // A project that versions what it should not, as some do.
    std::fs::write(root.join(".env"), "TOKEN=before\n").unwrap();
    std::fs::write(root.join("logo.png"), [137u8, 80, 78, 71, 0, 0, 1]).unwrap();
    git(&root, &["init", "-q"]);
    git(&root, &["config", "user.email", "e2e@meltemi.test"]);
    git(&root, &["config", "user.name", "Meltemi E2E"]);
    git(&root, &["config", "commit.gpgsign", "false"]);
    git(&root, &["config", "core.autocrlf", "false"]);
    git(&root, &["add", "-A"]);
    git(&root, &["commit", "-q", "-m", "init"]);
    let (endpoint, daemon) = spawn_daemon("withheld").await;
    let peer = init_client(&endpoint).await;

    let started = free_session(&peer, &root, "docs/plan.md").await;
    let session_id = started["sessionId"].as_str().expect("a session id");
    std::fs::write(root.join(".env"), "TOKEN=after-the-session\n").unwrap();
    std::fs::write(
        root.join("deploy.key"),
        "-----BEGIN PRIVATE KEY-----\nabc\n",
    )
    .unwrap();
    std::fs::write(root.join("logo.png"), [137u8, 80, 78, 71, 0, 0, 2, 3]).unwrap();
    std::fs::write(root.join("new.bin"), [0u8, 1, 2, 3]).unwrap();

    let result = changes(&peer, session_id).await;
    let file = |path: &str| {
        result
            .files
            .iter()
            .find(|f| f.path == path)
            .unwrap_or_else(|| panic!("{path} is listed: {result:#?}"))
    };
    // A secret is listed, with its counts, and flagged.
    assert!(file(".env").secret && file("deploy.key").secret);
    assert_eq!(
        (file(".env").added, file(".env").removed),
        (Some(1), Some(1))
    );
    assert!(!file("docs/plan.md").secret && !file("logo.png").secret);
    // A binary file has no lines to count.
    for path in ["logo.png", "new.bin"] {
        assert!(file(path).binary, "{path}");
        assert_eq!(
            (file(path).added, file(path).removed),
            (None, None),
            "{path}"
        );
    }

    for path in [".env", "deploy.key"] {
        let withheld = diff(&peer, session_id, path).await;
        assert!(withheld.secret, "{path} says why there is nothing");
        assert_eq!(withheld.diff, "", "{path}");
    }
    let sent = serde_json::to_string(
        &request(
            &peer,
            methods::SESSION_DIFF,
            json!({ "sessionId": session_id, "path": ".env" }),
        )
        .await,
    )
    .unwrap();
    assert!(
        !sent.contains("TOKEN") && !sent.contains("after-the-session"),
        "not one byte of it leaves the daemon: {sent}"
    );
    for path in ["logo.png", "new.bin"] {
        let binary = diff(&peer, session_id, path).await;
        assert!(
            binary.binary && binary.diff.is_empty(),
            "{path}: {binary:#?}"
        );
    }

    peer.close();
    daemon.abort();
    let _ = std::fs::remove_dir_all(&root);
}

#[tokio::test]
async fn a_list_past_the_bound_is_cut_and_says_how_many_there_were() {
    let root = repository("many");
    let (endpoint, daemon) = spawn_daemon("many").await;
    let peer = init_client(&endpoint).await;

    let started = free_session(&peer, &root, "docs/plan.md").await;
    let session_id = started["sessionId"].as_str().expect("a session id");
    std::fs::create_dir_all(root.join("gen")).unwrap();
    for n in 0..MOST_FILES + 25 {
        std::fs::write(root.join(format!("gen/f{n:05}.txt")), "a\nb\n").unwrap();
    }

    let result = changes(&peer, session_id).await;
    assert!(result.truncated);
    assert_eq!(result.files.len(), MOST_FILES);
    assert_eq!(result.total as usize, MOST_FILES + 26, "with the plan");
    assert!(
        result.added >= 2 * (MOST_FILES as u64 + 25),
        "the sums cover what was not listed: {}",
        result.added
    );

    peer.close();
    daemon.abort();
    let _ = std::fs::remove_dir_all(&root);
}

#[tokio::test]
async fn a_folder_that_is_not_a_repository_says_it_has_no_point() {
    let root = folder("plain");
    let (endpoint, daemon) = spawn_daemon("plain").await;
    let peer = init_client(&endpoint).await;

    let started = free_session(&peer, &root, "docs/plan.md").await;
    assert_eq!(started["checkpointUnavailable"], "not_a_git_repo");
    let session_id = started["sessionId"].as_str().expect("a session id");

    let result = changes(&peer, session_id).await;
    assert!(result.point.is_none(), "{result:#?}");
    assert_eq!(
        result.no_point,
        Some(meltemi_proto::NoPointReason::NotAGitRepo)
    );
    assert_eq!((result.added, result.removed), (0, 0));
    assert!(
        result.files.is_empty(),
        "this agent reported no tool call, so its log names no file: {result:#?}"
    );
    // And nothing was created to find that out.
    assert!(!root.join(".git").exists() && !root.join(".meltemi/checkpoints").exists());

    let nothing = diff(&peer, session_id, "docs/plan.md").await;
    assert_eq!(nothing.diff, "");
    assert_eq!(
        nothing.no_point,
        Some(meltemi_proto::NoPointReason::NotAGitRepo),
        "no diff, and why"
    );

    peer.close();
    daemon.abort();
    let _ = std::fs::remove_dir_all(&root);
}

// Scenario: Sin punto de restauración se dice
#[tokio::test]
async fn without_a_point_it_says_so_and_lists_what_the_log_says_the_agent_touched() {
    // An agent that reports its tool calls, as real ones do, in a folder that
    // is not a repository.
    let root = folder_with("touched", &["--report-tools"], "allow");
    let (endpoint, daemon) = spawn_daemon("touched").await;
    let peer = init_client(&endpoint).await;

    let started = free_session(&peer, &root, "docs/plan.md").await;
    let session_id = started["sessionId"].as_str().expect("a session id");
    // Something the person changed meanwhile: with no point there is nothing
    // to tell it by, and the log is the agent's.
    std::fs::write(root.join("src/total.txt"), "edited by hand\n").unwrap();

    let result = changes(&peer, session_id).await;
    assert!(result.point.is_none(), "{result:#?}");
    assert_eq!(
        result.no_point,
        Some(meltemi_proto::NoPointReason::NotAGitRepo),
        "it says there is no point, and why"
    );
    assert_eq!(
        listed(&result),
        ["touched docs/plan.md +? -?"],
        "the file the agent wrote, named from the folder, with nothing counted"
    );
    assert_eq!(result.total, 1);
    assert_eq!((result.added, result.removed), (0, 0));
    assert!(!result.truncated);

    // There is no diff of it, and the answer says why rather than failing.
    let nothing = diff(&peer, session_id, "docs/plan.md").await;
    assert_eq!(nothing.diff, "");
    assert_eq!(
        nothing.no_point,
        Some(meltemi_proto::NoPointReason::NotAGitRepo)
    );
    assert!(!root.join(".git").exists(), "nothing was created to answer");

    peer.close();
    daemon.abort();
    let _ = std::fs::remove_dir_all(&root);
}

#[tokio::test]
async fn a_write_that_was_refused_is_not_a_file_the_agent_touched() {
    let root = folder_with("refused", &["--report-tools"], "deny");
    let (endpoint, daemon) = spawn_daemon("refused").await;
    let peer = init_client(&endpoint).await;

    let target = root.join("docs/plan.md");
    let started = request(
        &peer,
        methods::SESSION_START,
        json!({
            "projectRoot": root.display().to_string(),
            "instruction": format!("write the plan\nPROPOSAL_PATH: {}", target.display()),
        }),
    )
    .await;
    assert_eq!(started["deniedPermissions"], 1, "{started:#}");
    assert!(!target.exists(), "the rule refused the write");
    let session_id = started["sessionId"].as_str().expect("a session id");

    let result = changes(&peer, session_id).await;
    assert_eq!(
        result.no_point,
        Some(meltemi_proto::NoPointReason::NotAGitRepo)
    );
    assert!(
        result.files.is_empty(),
        "announced and then failed is not touched: {result:#?}"
    );

    peer.close();
    daemon.abort();
    let _ = std::fs::remove_dir_all(&root);
}

#[tokio::test]
async fn a_session_in_a_lane_is_compared_against_the_base_of_its_lane() {
    let root = repository("lane");
    let root_str = root.display().to_string();
    let (endpoint, daemon) = spawn_daemon("lane").await;
    let peer = init_client(&endpoint).await;

    let dispatched = request(
        &peer,
        methods::WORKTREE_DISPATCH,
        json!({ "projectRoot": root_str, "change": "dark-mode", "task": "1.1", "agent": "lane" }),
    )
    .await;
    assert_eq!(dispatched["status"], "completed", "{dispatched:#}");
    let session_id = dispatched["sessionId"].as_str().expect("a session id");

    // What the race board says of the lane is the reference.
    let board = request(
        &peer,
        methods::WORKTREE_DIFF,
        json!({ "projectRoot": root_str, "change": "dark-mode", "task": "1.1" }),
    )
    .await;
    let lane = &board["competitors"][0];
    let lane_path = lane["path"].as_str().expect("a lane");
    let board_files: Vec<&str> = lane["changedFiles"]
        .as_array()
        .expect("files")
        .iter()
        .filter_map(Value::as_str)
        .collect();
    assert_eq!(board_files, ["task-1-1.md"], "{board:#}");
    // Something left in the lane and never committed: the board does not see
    // an untracked file, and what changed in the session's folder includes it.
    std::fs::write(Path::new(lane_path).join("scratch.txt"), "left behind\n").unwrap();
    let main_before = everything_of(&root.join("src"));

    let result = changes(&peer, session_id).await;
    assert_eq!(result.tree, lane_path, "the lane is what is compared");
    let point = result.point.clone().expect("a lane has a base");
    assert_eq!(point.kind, meltemi_proto::ChangesPointKind::LaneBase);
    assert_eq!(Some(point.rev.as_str()), board["baseRev"].as_str());
    assert!(
        point.git_ref.is_none() && point.taken_at.is_none(),
        "a base is a revision, not a snapshot: {point:#?}"
    );
    let paths: Vec<&str> = result.files.iter().map(|f| f.path.as_str()).collect();
    assert_eq!(paths, ["scratch.txt", "task-1-1.md"], "{result:#?}");
    assert!(
        result
            .files
            .iter()
            .all(|f| f.kind == meltemi_proto::ChangeKind::Added)
    );

    let task = diff(&peer, session_id, "task-1-1.md").await;
    assert!(
        task.diff.contains("+++ b/task-1-1.md") && task.diff.contains("\n+# Proposal"),
        "{}",
        task.diff
    );

    // By the lane, by the project and by nothing: one session, one answer.
    for root in [json!(lane_path), json!(root_str)] {
        let by_root = request(
            &peer,
            methods::SESSION_CHANGES,
            json!({ "sessionId": session_id, "projectRoot": root }),
        )
        .await;
        assert_eq!(by_root["tree"], lane_path);
        assert_eq!(by_root["files"].as_array().map(Vec::len), Some(2));
    }
    assert_eq!(
        differences(&main_before, &everything_of(&root.join("src"))),
        Vec::<String>::new(),
        "the main tree is not touched by reading a lane"
    );

    peer.close();
    daemon.abort();
    let _ = git(&root, &["worktree", "prune"]);
    let _ = std::fs::remove_dir_all(&root);
}

#[tokio::test]
async fn a_continued_conversation_is_compared_from_the_point_of_the_stretch_that_took_it() {
    let root = repository("stretch");
    let root_str = root.display().to_string();
    let (endpoint, daemon) = spawn_daemon("stretch").await;
    let peer = init_client(&endpoint).await;

    let started = free_session(&peer, &root, "docs/plan.md").await;
    let first = started["sessionId"].as_str().expect("a session id");
    // The session ended; directing it opens the next stretch of the
    // conversation, which takes a restore point of its own, as opening does
    // (conversacion-que-continua D8).
    let resumed = request(
        &peer,
        methods::SESSION_DIRECT,
        json!({ "sessionId": first, "projectRoot": root_str, "instruction": "and now the rest" }),
    )
    .await;
    assert_eq!(resumed["disposition"], "resumed", "{resumed:#}");
    let second = resumed["sessionId"].as_str().expect("a session id");
    assert_ne!(first, second);
    std::fs::write(root.join("src/total.txt"), "one\ntwo\nthree\nfour\n").unwrap();

    // Each stretch is compared from the point it took: the first from the
    // first's, the second from its own.
    let from_first = changes(&peer, first).await;
    let result = changes(&peer, second).await;
    let first_point = from_first
        .point
        .clone()
        .expect("the first stretch has a point");
    let point = result
        .point
        .clone()
        .expect("the second stretch has a point");
    assert_eq!(first_point.session_id.as_deref(), Some(first));
    assert_eq!(
        first_point.git_ref.as_deref(),
        started["checkpointRef"].as_str()
    );
    assert_eq!(
        point.session_id.as_deref(),
        Some(second),
        "it says which stretch took the point"
    );
    assert_ne!(point.git_ref, first_point.git_ref, "a point of its own");
    // What changed after the second point is in both.
    assert!(result.files.iter().any(|f| f.path == "src/total.txt"));
    assert!(from_first.files.iter().any(|f| f.path == "src/total.txt"));

    // A point that no longer exists is said, not guessed around.
    git(
        &root,
        &["update-ref", "-d", point.git_ref.as_deref().unwrap()],
    );
    let gone = changes(&peer, second).await;
    assert!(gone.point.is_none() && gone.files.is_empty());
    assert_eq!(gone.no_point, Some(meltemi_proto::NoPointReason::Gone));

    peer.close();
    daemon.abort();
    let _ = std::fs::remove_dir_all(&root);
}

#[tokio::test]
async fn a_project_that_is_one_folder_of_a_repository_is_read_from_that_folder() {
    // The repository is the parent; the project a session works in is `app/`.
    let parent = std::env::temp_dir().join(format!(
        "meltemi-e2e-cambios-{}-monorepo",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&parent);
    std::fs::create_dir_all(parent.join("app/.meltemi")).unwrap();
    std::fs::create_dir_all(parent.join("app/src")).unwrap();
    std::fs::create_dir_all(parent.join("other")).unwrap();
    let parent = resolved(&parent);
    let root = parent.join("app");
    std::fs::write(
        root.join(".meltemi/config.toml"),
        format!("[agent]\ncommand = ['{}']\n", mock_path()),
    )
    .unwrap();
    std::fs::write(
        root.join(".meltemi/permissions.toml"),
        "[[rule]]\neffect = \"allow\"\n",
    )
    .unwrap();
    std::fs::write(root.join("src/total.txt"), "one\ntwo\n").unwrap();
    std::fs::write(parent.join("other/theirs.txt"), "another team's\n").unwrap();
    git(&parent, &["init", "-q"]);
    git(&parent, &["config", "user.email", "e2e@meltemi.test"]);
    git(&parent, &["config", "user.name", "Meltemi E2E"]);
    git(&parent, &["config", "commit.gpgsign", "false"]);
    git(&parent, &["config", "core.autocrlf", "false"]);
    git(&parent, &["add", "-A"]);
    git(&parent, &["commit", "-q", "-m", "init"]);
    accept_rules("cambios-monorepo", &root);
    let (endpoint, daemon) = spawn_daemon("monorepo").await;
    let peer = init_client(&endpoint).await;

    let started = free_session(&peer, &root, "docs/plan.md").await;
    assert!(started["checkpointRef"].is_string(), "{started:#}");
    let session_id = started["sessionId"].as_str().expect("a session id");
    std::fs::write(root.join("src/total.txt"), "one\n2\n").unwrap();
    std::fs::write(parent.join("other/theirs.txt"), "changed next door\n").unwrap();

    let result = changes(&peer, session_id).await;
    let paths: Vec<&str> = result.files.iter().map(|f| f.path.as_str()).collect();
    assert_eq!(
        paths,
        ["docs/plan.md", "src/total.txt"],
        "named from the session's folder, and nothing from outside it: {result:#?}"
    );
    let modified = diff(&peer, session_id, "src/total.txt").await;
    assert!(
        modified.diff.contains("-two\n") && modified.diff.contains("+2\n"),
        "{}",
        modified.diff
    );
    assert!(
        modified.diff.contains("+++ b/src/total.txt"),
        "the diff names it as the list does: {}",
        modified.diff
    );

    peer.close();
    daemon.abort();
    let _ = std::fs::remove_dir_all(&parent);
}

#[tokio::test]
async fn a_session_nobody_has_is_refused_by_name() {
    let (endpoint, daemon) = spawn_daemon("unknown").await;
    let peer = init_client(&endpoint).await;

    for method in [methods::SESSION_CHANGES, methods::SESSION_DIFF] {
        let unknown = peer
            .request(
                method,
                &json!({ "sessionId": "00000000-0000-4000-8000-000000000000", "path": "a.rs" }),
            )
            .await
            .expect_err("no such session");
        assert_eq!(
            unknown.code,
            meltemi_proto::error_codes::SESSION_NOT_FOUND,
            "{method}: {unknown:?}"
        );
        // An id is the name of a file of the daemon's: nothing else is one.
        let unsafe_id = peer
            .request(
                method,
                &json!({ "sessionId": "../../index", "path": "a.rs" }),
            )
            .await
            .expect_err("not an id");
        assert_ne!(
            unsafe_id.code,
            meltemi_proto::error_codes::SESSION_NOT_FOUND,
            "{method}: refused as malformed, before any lookup"
        );
    }

    peer.close();
    daemon.abort();
}

/// The person accepted the project's rules on this machine: a rule a
/// repository brings grants nothing until then (reglas-de-un-repositorio-ajeno).
fn accept_rules(state_tag: &str, root: &std::path::Path) {
    let config = meltemid::test_state::base(state_tag).join("config");
    meltemid::accepted_rules::accept_all_listed(&config, root)
        .expect("the project's rules accepted");
}
