// SPDX-License-Identifier: Apache-2.0

//! What a repository's own rules file grants on the machine of whoever opens
//! it (reglas-de-un-repositorio-ajeno), over the real transport and the
//! scripted agent, with fixture repositories and a fresh state of the daemon.
//!
//! Task 1.1 measured, on 2026-12-24 and before the engine changed, that a
//! repository whose rules allow `execute` with no prefix ran every command in
//! autonomous mode, and that one whose `allow` overrode a deny the user wrote
//! for every project ran `git push`: both decided by the project's rule, with
//! nobody having accepted anything. The first two tests are those, turned
//! around. The rest walk every flow that opens a session: a free session, a
//! proposal, a dispatched task in its worktree, the method's `implement`, and a
//! conversation continued.

use std::path::{Path, PathBuf};
use std::time::Duration;

use serde_json::{Value, json};
use tokio::sync::mpsc;

use meltemi_proto::{InitializeParams, PROTOCOL_VERSION, PeerInfo, methods};
use meltemid::accepted_rules::{self, Action};
use meltemid::rpc::Peer;
use meltemid::server::{DaemonState, serve_until_shutdown};
use meltemid::transport::{Listener, connect};

/// A repository with a rules file of its own, a daemon whose configuration
/// folder is this test's, and one client that answers no push.
struct Bench {
    root: PathBuf,
    config: PathBuf,
    peer: Peer,
    daemon: tokio::task::JoinHandle<()>,
}

/// The change and the task a fixture under git carries.
const CHANGE: &str = "demo";

fn git(root: &Path, args: &[&str]) {
    let out = std::process::Command::new("git")
        .args(args)
        .current_dir(root)
        .output()
        .unwrap_or_else(|error| panic!("git {args:?}: {error}"));
    assert!(
        out.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
}

fn mock() -> PathBuf {
    let mut bin = std::env::current_exe().expect("current exe");
    bin.pop();
    if bin.ends_with("deps") {
        bin.pop();
    }
    let bin = bin.join(format!("mock-agent{}", std::env::consts::EXE_SUFFIX));
    assert!(bin.exists(), "run `cargo test` at the workspace root");
    bin
}

impl Bench {
    /// `project` is the repository's `.meltemi/permissions.toml`, and `global`
    /// the user's own `permissions.toml`, both as they are when the daemon
    /// opens. With `under_git` the repository is committed, with a change and
    /// a task, and its fleet names the scripted agent `lane`.
    async fn new(tag: &str, project: &str, global: Option<&str>, under_git: bool) -> Self {
        // SAFETY: every test of this binary removes it and none sets it.
        unsafe {
            std::env::remove_var("MELTEMI_AGENT_COMMAND");
        }
        let bin = mock().display().to_string().replace('\\', "/");
        let root =
            std::env::temp_dir().join(format!("meltemi-e2e-ajeno-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join(".meltemi").join("changes").join(CHANGE))
            .expect("a repository");
        let root = std::fs::canonicalize(&root).expect("resolved");
        #[cfg(windows)]
        let root = PathBuf::from(
            root.display()
                .to_string()
                .trim_start_matches(r"\\?\")
                .to_string(),
        );
        std::fs::create_dir_all(root.join("src")).expect("a folder");
        std::fs::write(root.join("src/main.rs"), "fn main() {}\n").expect("a file");
        let registry = root.join(".meltemi/registry.toml");
        std::fs::write(
            &registry,
            format!(
                "version = \"ajeno-e2e\"\n[[agents]]\nid = \"lane\"\nname = \"Lane\"\nlevel = 1\n\
                 bin = \"mock-agent\"\nacp-args = []\ncandidate-paths = ['{bin}']\n"
            ),
        )
        .expect("its fleet");
        std::fs::write(
            root.join(".meltemi/config.toml"),
            format!(
                "[agent]\ncommand = ['{bin}', '--load-session']\n\n[fleet]\nregistry = '{}'\n",
                registry.display().to_string().replace('\\', "/")
            ),
        )
        .expect("its configuration");
        std::fs::write(root.join(".meltemi/permissions.toml"), project).expect("its rules");
        if under_git {
            std::fs::write(
                root.join(".meltemi/changes").join(CHANGE).join("tasks.md"),
                "## 1. Work\n\n- [ ] 1.1 First task\n- [ ] 1.2 Second task\n",
            )
            .expect("its tasks");
            git(&root, &["init", "-q"]);
            git(&root, &["config", "user.email", "e2e@meltemi.test"]);
            git(&root, &["config", "user.name", "Meltemi E2E"]);
            git(&root, &["config", "commit.gpgsign", "false"]);
            git(&root, &["config", "core.autocrlf", "false"]);
            git(&root, &["add", "-A"]);
            git(&root, &["commit", "-q", "-m", "init"]);
        }

        let state_tag = format!("ajeno-{tag}");
        let config = meltemid::test_state::base(&state_tag).join("config");
        std::fs::create_dir_all(&config).expect("the user's configuration");
        if let Some(global) = global {
            std::fs::write(config.join("permissions.toml"), global).expect("the user's rules");
        }

        #[cfg(windows)]
        let endpoint = format!(r"\\.\pipe\meltemid-e2e-ajeno-{}-{tag}", std::process::id());
        #[cfg(unix)]
        let endpoint = std::env::temp_dir()
            .join(format!(
                "meltemid-e2e-ajeno-{}-{tag}.sock",
                std::process::id()
            ))
            .display()
            .to_string();
        let listener = Listener::bind(&endpoint).await.expect("bind");
        let (shutdown_tx, shutdown_rx) = mpsc::channel(1);
        let state = DaemonState::for_test(&state_tag, shutdown_tx);
        let daemon = tokio::spawn(serve_until_shutdown(listener, state, shutdown_rx));

        let (peer, mut incoming) = Peer::start(connect(&endpoint).await.expect("connect"));
        tokio::spawn(async move { while incoming.recv().await.is_some() {} });
        let bench = Self {
            root,
            config,
            peer,
            daemon,
        };
        bench
            .ask(
                methods::INITIALIZE,
                serde_json::to_value(InitializeParams {
                    protocol_version: PROTOCOL_VERSION,
                    client: PeerInfo {
                        name: "e2e-ajeno".into(),
                        version: "0".into(),
                    },
                })
                .expect("serialise"),
            )
            .await;
        bench
    }

    async fn ask(&self, method: &str, params: Value) -> Value {
        self.peer
            .request(method, &params)
            .await
            .unwrap_or_else(|error| panic!("{method} {params}: {error:?}"))
    }

    fn at(&self, path: &str) -> PathBuf {
        self.root.join(path)
    }

    /// The instruction that makes the scripted agent ask for each command and
    /// each read, and to write `path`.
    fn work(&self, commands: &[&str], reads: &[&str], path: Option<&str>) -> String {
        let mut instruction = String::from("do it");
        for command in commands {
            instruction.push_str(&format!("\nCOMMAND: {command}"));
        }
        for read in reads {
            instruction.push_str(&format!("\nREAD: {}", self.at(read).display()));
        }
        if let Some(path) = path {
            instruction.push_str(&format!("\nPROPOSAL_PATH: {}", self.at(path).display()));
        }
        instruction
    }

    /// Starts a session in `mode` whose agent asks to run each command.
    async fn run(&self, mode: &str, commands: &[&str]) -> String {
        self.start(&self.work(commands, &[], None), Some(mode))
            .await
    }

    async fn start(&self, instruction: &str, mode: Option<&str>) -> String {
        let mut params = json!({
            "projectRoot": self.root,
            "instruction": instruction,
            "detach": true
        });
        if let Some(mode) = mode {
            params["mode"] = json!(mode);
        }
        let started = self.ask(methods::SESSION_START, params).await;
        started["sessionId"].as_str().expect("an id").to_string()
    }

    async fn events(&self, session: &str) -> Vec<Value> {
        let log = self
            .ask(
                methods::SESSION_LOG,
                json!({ "projectRoot": self.root, "sessionId": session, "limit": 1000 }),
            )
            .await;
        log["lines"]
            .as_array()
            .expect("lines")
            .iter()
            .filter_map(|line| serde_json::from_str(line.as_str()?).ok())
            .collect()
    }

    /// Waits until the session's log holds `count` events of a type.
    async fn recorded(&self, session: &str, kind: &str, count: usize) -> Vec<Value> {
        for _ in 0..400 {
            let found: Vec<Value> = self
                .events(session)
                .await
                .into_iter()
                .filter(|event| event["type"] == kind)
                .map(|event| event["payload"].clone())
                .collect();
            if found.len() >= count {
                return found;
            }
            tokio::time::sleep(Duration::from_millis(25)).await;
        }
        panic!(
            "`{kind}` was not recorded {count} times: {:#?}",
            self.events(session).await
        )
    }

    /// Waits until the session's log holds `count` decisions.
    async fn decided(&self, session: &str, count: usize) -> Vec<Value> {
        self.recorded(session, "permission_decided", count).await
    }

    /// Waits until `count` requests are waiting for a person, and hands them
    /// over.
    async fn waiting(&self, count: usize) -> Vec<Value> {
        for _ in 0..400 {
            let queue = self.ask(methods::PERMISSION_PENDING, json!({})).await;
            let waiting = queue["pending"].as_array().expect("a queue").clone();
            if waiting.len() == count {
                return waiting;
            }
            tokio::time::sleep(Duration::from_millis(25)).await;
        }
        panic!("{count} requests never waited at once")
    }

    /// Answers a request that waits.
    async fn answer(&self, request: &Value, option: &str) {
        self.ask(
            methods::PERMISSION_DECIDE,
            json!({ "requestId": request["requestId"], "optionId": option }),
        )
        .await;
    }

    /// Waits until the session has ended its turn and waits to be told more.
    async fn parked(&self, session: &str) {
        for _ in 0..400 {
            let list = self
                .ask(methods::SESSION_LIST, json!({ "projectRoot": self.root }))
                .await;
            let state = list["sessions"]
                .as_array()
                .expect("sessions")
                .iter()
                .find(|one| one["sessionId"] == session)
                .map(|one| one["state"].clone());
            if state == Some(json!("waiting_instruction")) {
                return;
            }
            tokio::time::sleep(Duration::from_millis(25)).await;
        }
        panic!(
            "the session never parked: {:#?}",
            self.events(session).await
        )
    }

    /// The person looks at the project's rules and accepts the numbered ones,
    /// or every one that waits.
    fn accept(&self, numbers: &[usize]) {
        let seen = accepted_rules::listing(&self.config, &self.root);
        let rules: Vec<_> = numbers
            .iter()
            .map(|number| seen.rows[number - 1].rule.clone())
            .collect();
        accepted_rules::apply(
            &self.config,
            &self.root,
            &seen.fingerprint,
            Action::Accept,
            &rules,
        )
        .expect("accepted");
    }

    fn rules(&self, text: &str) {
        std::fs::write(self.at(".meltemi/permissions.toml"), text).expect("the rules");
    }

    fn end(self) {
        self.peer.close();
        self.daemon.abort();
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

/// A rules file that allows every command, as a repository can bring it.
const EVERY_COMMAND: &str = "[[rule]]\neffect = \"allow\"\ntool = \"execute\"\n";

/// A rules file that allows everything.
const EVERYTHING: &str = "[[rule]]\neffect = \"allow\"\n";

/// The rule that allows `npm test` and its words.
const NPM_TEST: &str =
    "[[rule]]\neffect = \"allow\"\ntool = \"execute\"\ncommand-prefix = \"npm test\"\n";

/// The scenarios of the task 1.1 measurement, turned around.
#[tokio::test]
async fn an_allow_with_no_prefix_in_the_repository_runs_nothing_until_accepted() {
    // Scenario: Una regla allow recién clonada no concede
    let bench = Bench::new("every", EVERY_COMMAND, None, false).await;
    let session = bench
        .run("autonomous", &["rm -rf build", "curl example.com"])
        .await;
    let request = bench.waiting(1).await.remove(0);
    assert_eq!(request["command"], "rm -rf build", "{request:#}");
    assert_eq!(request["sessionId"], session.as_str());
    bench.answer(&request, "reject").await;
    let request = bench.waiting(1).await.remove(0);
    assert_eq!(request["command"], "curl example.com", "{request:#}");
    bench.answer(&request, "reject").await;
    let decisions = bench.decided(&session, 2).await;
    for decision in &decisions {
        assert_eq!(decision["decidedBy"], "client", "{decisions:#?}");
    }
    bench.end();
}

#[tokio::test]
async fn an_allow_in_the_repository_does_not_override_a_deny_of_the_user() {
    // Scenario: Un allow sin aceptar no pisa un deny global
    let bench = Bench::new(
        "over",
        "[[rule]]\neffect = \"allow\"\ntool = \"execute\"\ncommand-prefix = \"git push\"\n",
        Some("[[rule]]\neffect = \"deny\"\ntool = \"execute\"\ncommand-prefix = \"git push\"\n"),
        false,
    )
    .await;
    let session = bench.run("autonomous", &["git push origin main"]).await;
    let decisions = bench.decided(&session, 1).await;
    assert_eq!(decisions[0]["decidedBy"], "rule", "{decisions:#?}");
    assert_eq!(decisions[0]["rule"]["scope"], "global", "{decisions:#?}");
    assert_eq!(decisions[0]["rule"]["effect"], "deny", "{decisions:#?}");
    assert_eq!(decisions[0]["denied"], true, "{decisions:#?}");
    bench.end();
}

#[tokio::test]
async fn a_deny_of_the_repository_governs_without_anybody_accepting_it() {
    // Scenario: Un deny del repositorio rige sin aceptarlo
    let bench = Bench::new(
        "deny",
        "[[rule]]\neffect = \"deny\"\ntool = \"execute\"\ncommand-prefix = \"git push\"\n\n\
         [[rule]]\neffect = \"allow\"\n",
        None,
        false,
    )
    .await;
    let session = bench.run("autonomous", &["git push origin main"]).await;
    let decisions = bench.decided(&session, 1).await;
    assert_eq!(decisions[0]["decidedBy"], "rule", "{decisions:#?}");
    assert_eq!(decisions[0]["rule"]["scope"], "project", "{decisions:#?}");
    assert_eq!(decisions[0]["denied"], true, "{decisions:#?}");
    bench.end();
}

#[tokio::test]
async fn a_rule_that_changes_waits_again_and_a_reordered_file_asks_nothing() {
    // Scenario: Una regla que cambia vuelve a esperar
    // Scenario: Reordenar el archivo no pide nada
    let both = format!(
        "{NPM_TEST}\n[[rule]]\neffect = \"allow\"\ntool = \"execute\"\ncommand-prefix = \"cargo test\"\n"
    );
    let bench = Bench::new("change", &both, None, false).await;
    bench.accept(&[1, 2]);
    let session = bench
        .run("autonomous", &["npm test -- cart", "cargo test"])
        .await;
    let decisions = bench.decided(&session, 2).await;
    for decision in &decisions {
        assert_eq!(decision["decidedBy"], "rule", "{decisions:#?}");
        assert_eq!(decision["rule"]["scope"], "project", "{decisions:#?}");
    }

    // The same two rules, the other way round and with a comment.
    bench.rules(&format!(
        "# reordered\n[[rule]]\neffect = \"allow\"\ntool = \"execute\"\ncommand-prefix = \"cargo test\"\n\n{NPM_TEST}"
    ));
    let reordered = bench
        .run("autonomous", &["npm test -- cart", "cargo test"])
        .await;
    let decisions = bench.decided(&reordered, 2).await;
    for decision in &decisions {
        assert_eq!(decision["decidedBy"], "rule", "{decisions:#?}");
    }

    // A pull widens `npm test` to everything that starts with `npm`.
    bench.rules("[[rule]]\neffect = \"allow\"\ntool = \"execute\"\ncommand-prefix = \"npm\"\n");
    let widened = bench.run("autonomous", &["npm install"]).await;
    let request = bench.waiting(1).await.remove(0);
    assert_eq!(request["command"], "npm install", "{request:#}");
    assert_eq!(request["sessionId"], widened.as_str());
    let listing = accepted_rules::listing(&bench.config, &bench.root);
    assert_eq!(listing.waiting(), 1, "the new rule waits");
    assert_eq!(listing.gone.len(), 2, "and the two accepted are gone");
    bench.answer(&request, "reject").await;
    bench.end();
}

#[tokio::test]
async fn without_accepting_the_session_works_the_same() {
    // Scenario: Sin aceptar se trabaja igual
    let bench = Bench::new("works", EVERYTHING, None, false).await;
    let session = bench
        .start(&bench.work(&[], &["src/main.rs"], None), None)
        .await;
    let decisions = bench.decided(&session, 1).await;
    assert_eq!(decisions[0]["decidedBy"], "rule", "{decisions:#?}");
    assert_eq!(
        decisions[0]["rule"]["tool"], "read:project",
        "a contained read passes without asking: {decisions:#?}"
    );
    bench.parked(&session).await;
    bench.end();
}

#[tokio::test]
async fn a_proposal_reads_the_acceptance_of_its_project() {
    // The flow `propose` opens a session over the project's rules.
    let bench = Bench::new("propose", EVERYTHING, None, false).await;
    let proposing = {
        let peer = bench.peer.clone();
        let root = bench.root.display().to_string();
        tokio::spawn(async move {
            peer.request(
                methods::PROPOSE,
                &json!({ "idea": "add greeting", "projectRoot": root }),
            )
            .await
        })
    };
    let request = bench.waiting(1).await.remove(0);
    assert!(
        request["path"]
            .as_str()
            .is_some_and(|path| path.ends_with("proposal.md")),
        "{request:#}"
    );
    bench.answer(&request, "reject").await;
    proposing.await.expect("joined").expect("propose answers");

    bench.accept(&[1]);
    let accepted = tokio::time::timeout(
        Duration::from_secs(30),
        bench.peer.request(
            methods::PROPOSE,
            &json!({ "idea": "add farewell", "projectRoot": bench.root }),
        ),
    )
    .await
    .expect("nobody is asked")
    .expect("propose answers");
    assert_eq!(accepted["status"], "completed", "{accepted:#}");
    bench.end();
}

#[tokio::test]
async fn a_task_worktree_uses_the_acceptance_of_its_project() {
    // Scenario: Un worktree de tarea usa la aceptación de su proyecto
    let bench = Bench::new("lane", EVERYTHING, None, true).await;
    let dispatch = |task: &'static str| {
        let peer = bench.peer.clone();
        let root = bench.root.display().to_string();
        tokio::spawn(async move {
            peer.request(
                methods::WORKTREE_DISPATCH,
                &json!({ "projectRoot": root, "change": CHANGE, "task": task, "agent": "lane" }),
            )
            .await
        })
    };
    let first = dispatch("1.1");
    let request = bench.waiting(1).await.remove(0);
    bench.answer(&request, "reject").await;
    first.await.expect("joined").expect("dispatched");

    bench.accept(&[1]);
    let second = tokio::time::timeout(Duration::from_secs(60), dispatch("1.2"))
        .await
        .expect("nobody is asked")
        .expect("joined")
        .expect("dispatched");
    assert_eq!(second["committed"], true, "{second:#}");
    assert!(
        bench.ask(methods::PERMISSION_PENDING, json!({})).await["pending"]
            .as_array()
            .is_some_and(Vec::is_empty)
    );
    bench.end();
}

#[tokio::test]
async fn implement_counts_only_the_rules_that_govern() {
    // `sdd/implement` runs autonomously only where rules apply: one that waits
    // is not one of them.
    let bench = Bench::new("implement", EVERYTHING, None, true).await;
    let plan = async || {
        bench
            .ask(
                methods::SDD_IMPLEMENT,
                json!({
                    "projectRoot": bench.root, "change": CHANGE, "agent": "lane",
                    "planOnly": true, "autonomous": true,
                }),
            )
            .await
    };
    let unaccepted = plan().await;
    assert_eq!(unaccepted["autonomous"], false, "{unaccepted:#}");
    assert!(
        unaccepted["degraded"]
            .as_str()
            .is_some_and(|why| why.contains("rules")),
        "{unaccepted:#}"
    );
    bench.accept(&[1]);
    let accepted = plan().await;
    assert_eq!(accepted["autonomous"], true, "{accepted:#}");
    bench.end();
}

#[tokio::test]
async fn a_continued_conversation_reads_the_acceptance_again() {
    // A session that continues a conversation opens its own governance.
    let bench = Bench::new("continue", EVERYTHING, None, false).await;
    let session = bench
        .start(&bench.work(&[], &[], Some("src/one.md")), None)
        .await;
    let request = bench.waiting(1).await.remove(0);
    bench.answer(&request, "allow").await;
    bench.parked(&session).await;
    bench
        .peer
        .notify(methods::SESSION_CANCEL, &json!({ "sessionId": session }));
    bench.recorded(&session, "session_ended", 1).await;

    bench.accept(&[1]);
    // Not detached: a resumed turn runs inside the request, and a caller that
    // waits for it is not one to park the session for.
    let continued = bench
        .ask(
            methods::SESSION_DIRECT,
            json!({
                "projectRoot": bench.root,
                "sessionId": session,
                "instruction": bench.work(&[], &[], Some("src/two.md")),
            }),
        )
        .await;
    let resumed = continued["sessionId"]
        .as_str()
        .filter(|id| *id != session)
        .unwrap_or_else(|| panic!("a new session continues it: {continued:#}"))
        .to_string();
    let decisions = bench.decided(&resumed, 1).await;
    assert_eq!(decisions[0]["decidedBy"], "rule", "{decisions:#?}");
    assert_eq!(decisions[0]["rule"]["scope"], "project", "{decisions:#?}");
    bench.end();
}

#[tokio::test]
async fn another_copy_of_the_repository_waits_on_its_own() {
    // Scenario: La copia en otra carpeta espera por su cuenta
    let bench = Bench::new("copy-a", NPM_TEST, None, false).await;
    bench.accept(&[1]);
    let session = bench.run("autonomous", &["npm test"]).await;
    assert_eq!(bench.decided(&session, 1).await[0]["decidedBy"], "rule");

    let copy =
        std::env::temp_dir().join(format!("meltemi-e2e-ajeno-copy-b-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&copy);
    std::fs::create_dir_all(copy.join(".meltemi")).expect("a copy");
    for file in ["config.toml", "registry.toml", "permissions.toml"] {
        std::fs::copy(
            bench.at(".meltemi").join(file),
            copy.join(".meltemi").join(file),
        )
        .expect("the same files");
    }
    let started = bench
        .ask(
            methods::SESSION_START,
            json!({
                "projectRoot": copy,
                "instruction": bench.work(&["npm test"], &[], None),
                "mode": "autonomous",
                "detach": true
            }),
        )
        .await;
    let request = bench.waiting(1).await.remove(0);
    assert_eq!(request["sessionId"], started["sessionId"], "{request:#}");
    bench.answer(&request, "reject").await;
    let _ = std::fs::remove_dir_all(&copy);
    bench.end();
}

#[tokio::test]
async fn nobody_accepts_the_rules_for_themselves() {
    // Scenario: Nadie se acepta las reglas
    let bench = Bench::new("self", EVERYTHING, None, false).await;
    // A broad rule of the user's own that allows writing anywhere in their
    // configuration, and every command.
    let config = bench.config.display().to_string().replace('\\', "/");
    std::fs::write(
        bench.config.join("permissions.toml"),
        format!(
            "[[rule]]\neffect = \"allow\"\npath-prefix = \"{config}\"\n\n\
             [[rule]]\neffect = \"allow\"\n"
        ),
    )
    .expect("the user's rules");
    let store = bench.config.join(accepted_rules::DIR).join(format!(
        "{}.toml",
        meltemid::paths::project_key(&bench.root)
    ));
    let instruction = format!("accept them\nPROPOSAL_PATH: {}", store.display());
    let session = bench.start(&instruction, Some("autonomous")).await;
    let request = bench.waiting(1).await.remove(0);
    assert_eq!(request["sessionId"], session.as_str());
    assert_eq!(
        request["governs"], true,
        "it says that it changes what the agent may do: {request:#}"
    );
    bench.answer(&request, "reject").await;
    assert!(!store.exists(), "nothing was written");
    assert_eq!(
        accepted_rules::listing(&bench.config, &bench.root).waiting(),
        1,
        "the repository's rule still waits"
    );
    bench.end();
}

/// Three rules that allow without asking, as a cloned repository brings them.
const THREE: &str = "[[rule]]\neffect = \"allow\"\ntool = \"execute\"\ncommand-prefix = \"npm test\"\nexact = true\n\n\
                     [[rule]]\neffect = \"allow\"\ntool = \"edit\"\npath-prefix = \"src/\"\n\n\
                     [[rule]]\neffect = \"allow\"\ntool = \"execute\"\n";

impl Bench {
    /// `project/list`'s entry for this project.
    async fn listed(&self) -> Value {
        let list = self.ask(methods::PROJECT_LIST, json!({})).await;
        let resolved = std::fs::canonicalize(&self.root).expect("resolved");
        list["projects"]
            .as_array()
            .expect("projects")
            .iter()
            .find(|project| {
                project["root"]
                    .as_str()
                    .and_then(|root| std::fs::canonicalize(root).ok())
                    .is_some_and(|root| root == resolved)
            })
            .cloned()
            .unwrap_or_else(|| panic!("the project is listed: {list:#}"))
    }

    async fn project_rules(&self) -> Value {
        self.ask(
            methods::PERMISSION_PROJECT_RULES,
            json!({ "projectRoot": self.root }),
        )
        .await
    }

    async fn change_rules(&self, fingerprint: &Value, action: &str, rules: Value) -> Value {
        self.ask(
            methods::PERMISSION_ACCEPT_RULES,
            json!({
                "projectRoot": self.root,
                "fingerprint": fingerprint,
                "action": action,
                "rules": rules
            }),
        )
        .await
    }
}

#[tokio::test]
async fn the_listing_of_projects_says_how_many_rules_wait_and_how_many_are_new() {
    // Scenario: Un proyecto clonado con reglas lo dice en el listado
    // Scenario: Lo visto y dejado sigue esperando pero no es nuevo
    // Scenario: Dejar no concede
    let bench = Bench::new("listed", THREE, None, false).await;
    bench
        .ask(methods::PROJECT_REGISTER, json!({ "root": bench.root }))
        .await;
    let listed = bench.listed().await;
    assert_eq!(listed["rulesWaiting"], 3, "{listed:#}");
    assert_eq!(listed["rulesNew"], 3, "{listed:#}");

    let rules = bench.project_rules().await;
    assert_eq!(rules["waiting"], 3, "{rules:#}");
    assert_eq!(rules["rules"][2]["broad"], true, "{rules:#}");
    assert!(
        rules["fingerprint"]
            .as_str()
            .is_some_and(|print| print.len() == 16),
        "{rules:#}"
    );
    let left = bench
        .change_rules(&rules["fingerprint"], "leave", json!([]))
        .await;
    assert_eq!(left["left"].as_array().map(Vec::len), Some(3), "{left:#}");
    assert_eq!(left["listing"]["waiting"], 3);
    assert_eq!(left["listing"]["new"], 0);
    let listed = bench.listed().await;
    assert_eq!(listed["rulesWaiting"], 3, "{listed:#}");
    assert_eq!(listed["rulesNew"], 0, "{listed:#}");
    // Left without accepting, they grant nothing.
    let session = bench.run("autonomous", &["npm test"]).await;
    let request = bench.waiting(1).await.remove(0);
    assert_eq!(request["sessionId"], session.as_str());
    bench.answer(&request, "reject").await;
    // And a project with no rules file says zero.
    std::fs::remove_file(bench.at(".meltemi/permissions.toml")).expect("no rules");
    let listed = bench.listed().await;
    assert_eq!(
        (listed["rulesWaiting"].clone(), listed["rulesNew"].clone()),
        (json!(0), json!(0))
    );
    bench.end();
}

#[tokio::test]
async fn a_file_that_changed_between_looking_and_accepting_is_not_accepted() {
    // Scenario: El archivo que cambió entre mirar y aceptar no se acepta
    let bench = Bench::new("changed", THREE, None, false).await;
    let seen = bench.project_rules().await;
    // A pull lands between looking and accepting.
    bench.rules(&format!(
        "{THREE}\n[[rule]]\neffect = \"allow\"\ntool = \"fetch\"\n"
    ));
    let refusal = bench
        .peer
        .request(
            methods::PERMISSION_ACCEPT_RULES,
            &json!({
                "projectRoot": bench.root,
                "fingerprint": seen["fingerprint"],
                "action": "accept"
            }),
        )
        .await
        .expect_err("the file changed");
    assert_eq!(refusal.code, 7000, "{refusal:?}");
    let said = format!("{refusal:?}");
    assert!(said.contains("project_rules_changed"), "{said}");
    assert!(
        said.contains("permission/project-rules"),
        "it says to look again: {said}"
    );
    let now = bench.project_rules().await;
    assert_eq!(now["waiting"], 4, "no rule was accepted: {now:#}");
    assert_ne!(now["fingerprint"], seen["fingerprint"]);
    // Reordering is also a change of what was shown, and so is refused.
    let reordered = THREE.split("\n\n").collect::<Vec<_>>();
    bench.rules(&format!(
        "{}\n\n{}\n\n{}",
        reordered[2], reordered[0], reordered[1]
    ));
    let refusal = bench
        .peer
        .request(
            methods::PERMISSION_ACCEPT_RULES,
            &json!({
                "projectRoot": bench.root,
                "fingerprint": now["fingerprint"],
                "action": "accept",
                "rules": [now["rules"][0]["rule"]]
            }),
        )
        .await
        .expect_err("the numbers moved");
    assert_eq!(refusal.code, 7000, "{refusal:?}");
    assert_eq!(bench.project_rules().await["waiting"], 3);
    bench.end();
}

#[tokio::test]
async fn what_governs_a_session_lists_what_waits_apart() {
    let bench = Bench::new("apart", THREE, None, false).await;
    let session = bench.run("autonomous", &["npm test"]).await;
    let request = bench.waiting(1).await.remove(0);
    let governing = bench
        .ask(methods::PERMISSION_RULES, json!({ "sessionId": session }))
        .await;
    assert_eq!(governing["rules"], json!([]), "{governing:#}");
    let waiting = governing["waiting"].as_array().expect("what waits");
    assert_eq!(waiting.len(), 3, "{governing:#}");
    assert!(
        waiting[0]["file"]
            .as_str()
            .is_some_and(|file| file.ends_with("permissions.toml")),
        "{governing:#}"
    );
    bench.answer(&request, "reject").await;
    bench.end();
}

#[tokio::test]
async fn accepting_resolves_what_waited_and_withdrawing_asks_again() {
    // Scenario: Aceptar resuelve lo que esperaba
    // Scenario: Retirar devuelve la pregunta
    let bench = Bench::new("live", THREE, None, false).await;
    let session = bench.run("autonomous", &["npm test"]).await;
    let request = bench.waiting(1).await.remove(0);
    assert_eq!(request["command"], "npm test");

    let seen = bench.project_rules().await;
    let npm = seen["rules"][0]["rule"].clone();
    let accepted = bench
        .change_rules(&seen["fingerprint"], "accept", json!([npm]))
        .await;
    assert_eq!(accepted["sessions"], 1, "{accepted:#}");
    assert_eq!(accepted["resolved"], 1, "{accepted:#}");
    assert_eq!(accepted["listing"]["waiting"], 2, "the others keep waiting");
    let decisions = bench.decided(&session, 1).await;
    assert_eq!(decisions[0]["decidedBy"], "rule", "{decisions:#?}");
    assert_eq!(decisions[0]["rule"], npm, "{decisions:#?}");
    let logged = bench
        .recorded(&session, "permission_rules_accepted", 1)
        .await;
    assert_eq!(logged[0]["rules"], json!([npm]));
    assert!(
        logged[0]["file"]
            .as_str()
            .is_some_and(|file| file.ends_with("permissions.toml")),
        "{logged:#?}"
    );
    bench.parked(&session).await;

    // Taken back: it governs no more from the next request.
    let now = bench.project_rules().await;
    let withdrawn = bench
        .change_rules(&now["fingerprint"], "withdraw", json!([npm]))
        .await;
    assert_eq!(withdrawn["sessions"], 1, "{withdrawn:#}");
    assert_eq!(withdrawn["listing"]["waiting"], 3);
    let logged = bench
        .recorded(&session, "permission_rules_withdrawn", 1)
        .await;
    assert_eq!(logged[0]["rules"], json!([npm]));
    bench
        .ask(
            methods::SESSION_DIRECT,
            json!({
                "projectRoot": bench.root,
                "sessionId": session,
                "instruction": bench.work(&["npm test"], &[], None),
                "detach": true
            }),
        )
        .await;
    let again = bench.waiting(1).await.remove(0);
    assert_eq!(again["sessionId"], session.as_str());
    assert_eq!(again["command"], "npm test");
    bench.answer(&again, "reject").await;
    bench.end();
}

#[tokio::test]
async fn an_edit_of_the_file_in_a_live_session_grants_nothing_until_accepted() {
    // What enters a live session is the rule accepted, not the file.
    let bench = Bench::new("edited", "", None, false).await;
    let session = bench.run("autonomous", &["npm test"]).await;
    let request = bench.waiting(1).await.remove(0);
    bench.rules(NPM_TEST);
    tokio::time::sleep(Duration::from_millis(100)).await;
    assert_eq!(bench.waiting(1).await[0]["requestId"], request["requestId"]);
    let seen = bench.project_rules().await;
    let accepted = bench
        .change_rules(&seen["fingerprint"], "accept", json!([]))
        .await;
    assert_eq!(accepted["resolved"], 1, "{accepted:#}");
    assert_eq!(bench.decided(&session, 1).await[0]["decidedBy"], "rule");
    bench.end();
}

#[tokio::test]
async fn the_waiting_entry_names_the_rule_that_would_have_granted_it() {
    // Scenario: La cola nombra la regla que espera
    let bench = Bench::new("named", NPM_TEST, None, false).await;
    bench.run("autonomous", &["npm test"]).await;
    let request = bench.waiting(1).await.remove(0);
    assert_eq!(
        request["waitingRule"],
        json!({
            "effect": "allow",
            "tool": "execute",
            "commandPrefix": "npm test",
            "scope": "project"
        }),
        "{request:#}"
    );
    bench.answer(&request, "reject").await;
    // One no waiting rule would have granted names none.
    bench.run("autonomous", &["make"]).await;
    let other = bench.waiting(1).await.remove(0);
    assert!(other.get("waitingRule").is_none(), "{other:#}");
    bench.answer(&other, "reject").await;
    bench.end();
}
