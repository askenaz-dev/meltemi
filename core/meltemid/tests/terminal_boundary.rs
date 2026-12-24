// SPDX-License-Identifier: Apache-2.0

//! The person's terminal is not the agent's (terminal-en-el-panel design D1).
//!
//! The terminal of the side panel runs in the desktop host, and the boundary
//! is that nothing between the clients and the daemon reaches it: no method
//! writes to it or reads it, no event carries it, and the daemon gains no way
//! to it. These tests walk what would have to change for that to stop being
//! true — the contract in `proto/`, the daemon's registry of methods, the
//! desktop module and the manifests — and fail if any of it names the
//! terminal.
//!
//! The word is kept for the panel alone, so the boundary stays checkable. A
//! method, event or field that is about something else — the finished state of
//! a turn, say — takes another word.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use serde_json::{Value, json};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::sync::mpsc;

use meltemid::server::{DaemonState, serve_until_shutdown};
use meltemid::transport::{Listener, connect};

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .expect("core/meltemid lives two levels under the repo root")
        .to_path_buf()
}

fn read(relative: &str) -> String {
    std::fs::read_to_string(repo_root().join(relative))
        .unwrap_or_else(|error| panic!("read {relative}: {error}"))
}

/// The words that name the panel's terminal or the machinery under it.
const VOCABULARY: &[&str] = &[
    "terminal",
    "terminals",
    "pty",
    "ptys",
    "pseudoterminal",
    "pseudoterminals",
    "pseudoconsole",
    "conpty",
    "xterm",
];

/// The words of a name: split on anything that is not a letter or a digit, and
/// on a lower-to-upper case change, so `terminal/open`, `terminal_id` and
/// `ptyOutput` all yield their parts.
fn words(name: &str) -> Vec<String> {
    let mut words = Vec::new();
    let mut current = String::new();
    let mut previous_lower = false;
    for c in name.chars() {
        if !c.is_ascii_alphanumeric() {
            if !current.is_empty() {
                words.push(std::mem::take(&mut current).to_ascii_lowercase());
            }
            previous_lower = false;
            continue;
        }
        if c.is_ascii_uppercase() && previous_lower && !current.is_empty() {
            words.push(std::mem::take(&mut current).to_ascii_lowercase());
        }
        previous_lower = c.is_ascii_lowercase() || c.is_ascii_digit();
        current.push(c);
    }
    if !current.is_empty() {
        words.push(current.to_ascii_lowercase());
    }
    words
}

fn names_the_terminal(name: &str) -> bool {
    words(name)
        .iter()
        .any(|word| VOCABULARY.contains(&word.as_str()))
}

#[test]
fn the_check_recognises_the_terminal_and_nothing_else() {
    // The check itself, so a pass below means something.
    for name in [
        "terminal/open",
        "terminal/write",
        "session/terminal-output",
        "terminalId",
        "ptyOutput",
        "pseudoterminal_resize",
        "xterm",
    ] {
        assert!(names_the_terminal(name), "`{name}` names the terminal");
    }
    for name in [
        "session/event",
        "permission/decide",
        "powershell",
        "posix",
        "terminate",
        "determinate",
        "turn_completed",
        "shutdown",
    ] {
        assert!(!names_the_terminal(name), "`{name}` does not");
    }
}

/// A name shaped like a contract method: `family/verb`, lowercase.
fn is_method_like(word: &str) -> bool {
    let mut parts = word.split('/');
    let well_formed = |part: &str| {
        !part.is_empty()
            && part
                .chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '*')
    };
    parts.clone().count() >= 2 && parts.all(well_formed)
}

/// What the contract's schemas name: methods (in titles, descriptions and
/// values), event kinds and other fixed values (`const`, `enum`), and fields
/// (`properties`).
#[derive(Default)]
struct Named {
    methods: BTreeMap<String, String>,
    values: BTreeMap<String, String>,
    fields: BTreeMap<String, String>,
}

fn walk(value: &Value, file: &str, named: &mut Named) {
    match value {
        Value::Object(map) => {
            for (key, inner) in map {
                match (key.as_str(), inner) {
                    ("const", Value::String(fixed)) => {
                        named.values.insert(fixed.clone(), file.to_owned());
                    }
                    ("enum", Value::Array(fixed)) => {
                        for item in fixed.iter().filter_map(Value::as_str) {
                            named.values.insert(item.to_owned(), file.to_owned());
                        }
                    }
                    ("properties", Value::Object(fields)) => {
                        for field in fields.keys() {
                            named.fields.insert(field.clone(), file.to_owned());
                        }
                    }
                    _ => {}
                }
                walk(inner, file, named);
            }
        }
        Value::Array(items) => {
            for item in items {
                walk(item, file, named);
            }
        }
        Value::String(text) => {
            for word in text.split(|c: char| {
                c.is_whitespace() || matches!(c, '`' | '"' | '\'' | '(' | ')' | ',' | ';' | ':')
            }) {
                let word = word.trim_end_matches(['.', '·']);
                if is_method_like(word) {
                    named.methods.insert(word.to_owned(), file.to_owned());
                }
            }
        }
        _ => {}
    }
}

fn contract() -> Named {
    let dir = repo_root().join("proto/schemas/v1");
    let mut named = Named::default();
    let mut files = 0;
    for entry in std::fs::read_dir(&dir).expect("proto/schemas/v1") {
        let path = entry.expect("an entry").path();
        if path.extension().is_none_or(|ext| ext != "json") {
            continue;
        }
        let file = path
            .file_name()
            .expect("a file name")
            .to_string_lossy()
            .into_owned();
        let schema: Value = serde_json::from_str(
            &std::fs::read_to_string(&path).unwrap_or_else(|error| panic!("{file}: {error}")),
        )
        .unwrap_or_else(|error| panic!("{file} is not JSON: {error}"));
        walk(&schema, &file, &mut named);
        files += 1;
    }
    assert!(files > 0, "no schema was read from {}", dir.display());
    named
}

/// Every string constant of `meltemi-proto`, by name: the methods clients and
/// daemon exchange, and the agent's own.
fn proto_constants() -> BTreeMap<String, String> {
    let source = read("proto/meltemi-proto/src/lib.rs");
    source
        .lines()
        .filter_map(|line| {
            let rest = line.trim().strip_prefix("pub const ")?;
            let (name, rest) = rest.split_once(": &str = \"")?;
            let (value, _) = rest.split_once('"')?;
            Some((name.to_owned(), value.to_owned()))
        })
        .collect()
}

/// The methods the daemon answers or emits: every `methods::NAME` its sources
/// use, resolved through `meltemi-proto`, and every method written as a string
/// at the head of a dispatch arm.
fn daemon_registry(constants: &BTreeMap<String, String>) -> BTreeSet<String> {
    let dir = repo_root().join("core/meltemid/src");
    let mut registry = BTreeSet::new();
    let mut stack = vec![dir];
    while let Some(dir) = stack.pop() {
        for entry in std::fs::read_dir(&dir).expect("a source directory") {
            let path = entry.expect("an entry").path();
            if path.is_dir() {
                stack.push(path);
                continue;
            }
            if path.extension().is_none_or(|ext| ext != "rs") {
                continue;
            }
            let source = std::fs::read_to_string(&path).expect("a source file");
            for (at, _) in source.match_indices("methods::") {
                let name: String = source[at + "methods::".len()..]
                    .chars()
                    .take_while(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || *c == '_')
                    .collect();
                if name.is_empty() {
                    continue;
                }
                let value = constants.get(&name).unwrap_or_else(|| {
                    panic!(
                        "{} uses methods::{name}, which meltemi-proto does not define",
                        path.display()
                    )
                });
                registry.insert(value.clone());
            }
            for line in source.lines() {
                let trimmed = line.trim_start();
                if !(trimmed.starts_with('"') && trimmed.contains("=>")) {
                    continue;
                }
                if let Some(literal) = trimmed[1..].split('"').next()
                    && is_method_like(literal)
                {
                    registry.insert(literal.to_owned());
                }
            }
        }
    }
    registry
}

// Scenario: El contrato no alcanza la terminal
#[test]
fn no_method_event_or_field_of_the_contract_names_the_terminal() {
    let named = contract();
    let constants = proto_constants();
    let registry = daemon_registry(&constants);

    // Anchors: if the walk had found nothing, every check below would pass.
    for method in [
        "initialize",
        "session/start",
        "session/watch",
        "session/cancel",
        "session/event",
        "permission/decide",
    ] {
        assert!(
            registry.contains(method),
            "the daemon's registry, as read here, lacks `{method}`: the walk is broken"
        );
    }
    assert!(
        named.methods.contains_key("session/start") && named.values.contains_key("session_started"),
        "the schemas, as read here, lack `session/start` or the `session_started` event"
    );
    assert!(
        named.fields.contains_key("sessionId"),
        "the schemas, as read here, have no `sessionId` field"
    );

    let mut offending = Vec::new();
    for (method, file) in &named.methods {
        if names_the_terminal(method) {
            offending.push(format!("method `{method}` in {file}"));
        }
    }
    for (value, file) in &named.values {
        if names_the_terminal(value) {
            offending.push(format!("event or value `{value}` in {file}"));
        }
    }
    for (field, file) in &named.fields {
        if names_the_terminal(field) {
            offending.push(format!("field `{field}` in {file}"));
        }
    }
    for (name, value) in &constants {
        if names_the_terminal(name) || names_the_terminal(value) {
            offending.push(format!("constant {name} = `{value}` in meltemi-proto"));
        }
    }
    for method in &registry {
        if names_the_terminal(method) {
            offending.push(format!("method `{method}` in the daemon's registry"));
        }
    }
    assert!(
        offending.is_empty(),
        "the contract reaches the person's terminal, which design D1 forbids:\n  {}",
        offending.join("\n  ")
    );
}

#[test]
fn the_desktops_terminal_does_not_talk_to_the_daemon() {
    // The other side of the same boundary: the module that runs the shell
    // holds no way to the daemon, so nothing typed or printed can travel there.
    let source = read("desktop/src/terminal.rs");
    // Its code, before its tests and without its comments, which say in words
    // what this checks in code.
    let module: String = source
        .split("#[cfg(test)]")
        .next()
        .expect("the module before its tests")
        .lines()
        .filter(|line| !line.trim_start().starts_with("//"))
        .collect::<Vec<_>>()
        .join("\n");
    for bridge in [
        "bridge",
        "Bridge",
        "daemon_request",
        "daemon_notify",
        "meltemi_client",
        "meltemi_proto",
        "methods::",
    ] {
        assert!(
            !module.contains(bridge),
            "desktop/src/terminal.rs mentions `{bridge}`: the terminal must not reach the daemon"
        );
    }

    // And the daemon gains nothing: neither it nor any crate it is built from
    // links the pseudoterminal.
    for manifest in [
        "core/meltemid/Cargo.toml",
        "core/meltemi-client/Cargo.toml",
        "core/meltemi-adapters/Cargo.toml",
        "core/meltemi-process/Cargo.toml",
        "core/meltemi-spec/Cargo.toml",
        "core/meltemi-remote/Cargo.toml",
        "proto/meltemi-proto/Cargo.toml",
        "tui/Cargo.toml",
        "mobile/Cargo.toml",
    ] {
        assert!(
            !read(manifest).contains("portable-pty"),
            "{manifest} depends on portable-pty: the terminal belongs to the desktop alone"
        );
    }
    assert!(
        read("desktop/Cargo.toml").contains("portable-pty"),
        "the desktop is where the pseudoterminal lives; if it moved, this test must follow"
    );
}

fn test_endpoint(tag: &str) -> String {
    #[cfg(windows)]
    {
        format!(
            r"\\.\pipe\meltemid-terminal-boundary-{}-{tag}",
            std::process::id()
        )
    }
    #[cfg(unix)]
    {
        std::env::temp_dir()
            .join(format!(
                "meltemid-terminal-boundary-{}-{tag}.sock",
                std::process::id()
            ))
            .to_string_lossy()
            .into_owned()
    }
}

#[tokio::test]
async fn the_daemon_answers_no_terminal_verb() {
    // At run time too: a daemon of its own, on a private endpoint, is asked the
    // verbs a terminal would need, and knows none of them.
    let endpoint = test_endpoint("verbs");
    let listener = Listener::bind(&endpoint).await.expect("bind");
    let (shutdown_tx, shutdown_rx) = mpsc::channel(1);
    let state = DaemonState::for_test("terminal-boundary", shutdown_tx);
    tokio::spawn(serve_until_shutdown(listener, state, shutdown_rx));

    let stream = connect(&endpoint).await.expect("connect");
    let (read_half, mut writer) = tokio::io::split(stream);
    let mut reader = BufReader::new(read_half);
    let mut request = async |value: Value| {
        writer
            .write_all(format!("{value}\n").as_bytes())
            .await
            .expect("write");
        writer.flush().await.expect("flush");
        let mut line = String::new();
        reader.read_line(&mut line).await.expect("read");
        serde_json::from_str::<Value>(&line).expect("a JSON response")
    };

    let initialized = request(json!({
        "jsonrpc": "2.0", "id": 1, "method": "initialize",
        "params": {"protocolVersion": 1, "client": {"name": "terminal-boundary", "version": "0.0.0"}},
    }))
    .await;
    assert_eq!(initialized["result"]["protocolVersion"], 1);

    for (id, method) in [
        "terminal/open",
        "terminal/write",
        "terminal/read",
        "terminal/output",
        "terminal/resize",
        "terminal/close",
        "terminal/list",
    ]
    .into_iter()
    .enumerate()
    {
        let id = id + 2;
        let answer =
            request(json!({"jsonrpc": "2.0", "id": id, "method": method, "params": {}})).await;
        assert_eq!(
            answer["error"]["code"], -32601,
            "the daemon answered `{method}` with something other than method-not-found: {answer}"
        );
    }
}
