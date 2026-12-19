// SPDX-License-Identifier: Apache-2.0

//! `mock-claude-wire`: the scripted headless-session wire
//! (adaptadores-propios-acp task 1.3).
//!
//! It stands in for the provider CLI running in its documented headless mode:
//! it emits newline-delimited JSON events — the initial event, token-level
//! deltas, a tool call and its result, and the final result — and it accepts
//! the same dialect on its input. It is not a model, it holds no state and it
//! touches no network: it plays a script and checks that what the adapter sends
//! back is the dialect it claims to speak.
//!
//! Like the binary it stands in for, it **says nothing until it is given
//! something to do**: the initial event sits behind the first input in every
//! script here (task 5.3). It did not, once, and that politeness let an adapter
//! that waited for the announcement first pass every test in this repository
//! and fail every session against the real CLI.
//!
//! Scripts, in order of precedence: `--script <path>`, the
//! `MELTEMI_MOCK_CLAUDE_SCRIPT` environment variable, else the embedded
//! default (`--api-key-mode` selects the embedded variant that announces the
//! surface demanding an API key, so the adapter's refusal can be exercised).
//!
//! It also answers `--version` the way the real CLI does — one line, its own
//! version — because that is where an adapter asks: the version a session logs
//! is known before the session opens, which is well before this wire says
//! anything.
//!
//! Input is held to the dialect: a line that is not JSON, or a message of a
//! type this wire never receives, exits non-zero with a diagnostic. A fixture
//! that quietly tolerated a malformed turn would let a broken adapter pass.

use std::io::Write;

use mock_provider::{claude_permissions, script};
use serde_json::Value;

/// The signed-in session wire.
const SIGNED_IN: &str = include_str!("../../scripts/claude-signed-in.ndjson");
/// The wire that announces the API-key surface instead.
const API_KEY: &str = include_str!("../../scripts/claude-api-key.ndjson");

/// What this wire answers when asked what it is. Deliberately marked as a mock:
/// a session log that recorded it must read as a fixture, never as a real CLI.
const VERSION: &str = "2.0.0-mock (mock-claude-wire)";

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.iter().any(|a| a == "--version") {
        println!("{VERSION}");
        return;
    }
    if std::env::var_os("MELTEMI_MOCK_FORGE").is_some_and(|v| v == "1") {
        if let Err(error) = forge_fixture(&args) {
            fail(&error);
        }
        return;
    }
    let embedded = if args.iter().any(|a| a == "--api-key-mode") {
        API_KEY
    } else {
        SIGNED_IN
    };

    let steps = match script::load(&args, "MELTEMI_MOCK_CLAUDE_SCRIPT", embedded) {
        Ok(steps) => steps,
        Err(error) => fail(&error),
    };

    let stdin = std::io::stdin();
    let mut input = stdin.lock();
    let stdout = std::io::stdout();
    let mut output = stdout.lock();

    let handed = claude_permissions::Handed::from_args(&args);
    if let Err(error) = script::play(&steps, &mut input, &mut output, check_input, |directive| {
        ask(&handed, directive)
    }) {
        fail(&error);
    }
}

/// Runs one permission directive the way the CLI would run that channel, and
/// answers with the events the CLI would emit for the decision.
///
/// One directive per channel, so a test picks the half it means to exercise,
/// and `call` for the provider's whole order: the hook first, and the prompt
/// tool as well for a path the provider protects.
fn ask(handed: &claude_permissions::Handed, directive: &Value) -> Result<Vec<String>, String> {
    let which = directive
        .get("mock")
        .and_then(Value::as_str)
        .unwrap_or_default();
    let tool = directive
        .get("tool")
        .and_then(Value::as_str)
        .unwrap_or("Write");
    let tool_use_id = directive
        .get("toolUseId")
        .and_then(Value::as_str)
        .unwrap_or("toolu_mock_1");
    let input = directive
        .get("input")
        .cloned()
        .unwrap_or(serde_json::json!({}));

    let decision = match which {
        "ask-hook" => handed.ask_hook(tool, tool_use_id, &input),
        "ask-prompt-tool" => handed.ask_prompt_tool(tool, tool_use_id, &input),
        // The whole order, for a call the provider may ask about twice.
        "call" => handed.decide(tool, tool_use_id, &input),
        // A wire that will not end its turn and will not take the hint: the
        // shape a cancellation has to survive. It ignores the end of its input
        // too, which is the only stop this dialect documents.
        "never-stop" => loop {
            std::thread::sleep(std::time::Duration::from_secs(1));
        },
        other => return Err(format!("unknown directive `{other}`: {directive}")),
    };
    Ok(claude_permissions::tool_events(
        tool,
        tool_use_id,
        &input,
        &decision,
    ))
}

/// Holds the adapter to the input dialect: every line must be JSON, and every
/// message that names its type must be one this wire receives.
fn check_input(line: &str) -> Result<(), String> {
    let value: serde_json::Value = serde_json::from_str(line)
        .map_err(|error| format!("input is not JSON ({error}): {line}"))?;
    match value.get("type").and_then(serde_json::Value::as_str) {
        // The user message is the only input shape of this dialect.
        Some("user") | None => Ok(()),
        Some(other) => Err(format!(
            "input message of type `{other}` is not sent on this wire: {line}"
        )),
    }
}

/// Ends with a diagnostic on stderr: a fixture failure must be loud.
fn fail(error: &str) -> ! {
    let _ = writeln!(std::io::stderr(), "mock-claude-wire: {error}");
    std::process::exit(2)
}

/// Opt-in synthetic Guides fixture. Read the adapter's arguments, list tools
/// and preview the fixture through its real Diagrams relay after permission.
fn forge_fixture(args: &[String]) -> Result<(), String> {
    use serde_json::json;
    use std::io::BufRead;
    let option = |flag: &str| {
        args.windows(2)
            .find(|pair| pair[0] == flag)
            .map(|pair| pair[1].as_str())
    };
    let plugin = option("--plugin-dir").ok_or("missing native plugin path")?;
    let manifest: Value = serde_json::from_slice(
        &std::fs::read(std::path::Path::new(plugin).join(".claude-plugin/plugin.json"))
            .map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;
    let native = option("--resume")
        .or_else(|| option("--session-id"))
        .ok_or("missing native session id")?;
    let handed = claude_permissions::Handed::from_args(args);
    let config = handed
        .mcp_config
        .as_ref()
        .ok_or("missing native MCP configuration")?;
    let mut lines = std::io::stdin().lock().lines();
    let Some(first) = lines.next() else {
        return Err("missing first turn".into());
    };
    check_input(&first.map_err(|e| e.to_string())?)?;
    let listing =
        claude_permissions::call_server(config, "meltemi-diagrams", "tools/list", json!({}))?;
    if !listing["result"]["tools"]
        .as_array()
        .is_some_and(|tools| tools.iter().any(|t| t["name"] == "preview"))
    {
        return Err("the scoped MCP server did not announce preview".into());
    }
    println!(
        "{}",
        json!({"type":"system","subtype":"init","session_id":native,"model":"fixture",
        "apiKeySource":"none","permissionMode":"default","plugins":[{"path":plugin,"name":manifest["name"]}],
        "mcp_servers":[{"name":"meltemi-diagrams","status":"connected"}]})
    );
    let arguments =
        json!({"path":"diagrams/onboarding.meltemi","diagram":"onboarding","format":"svg"});
    let name = "mcp__meltemi-diagrams__preview";
    let decision = handed.ask_hook(name, "forge-preview", &arguments);
    if !decision.allowed {
        return Err(format!("preview refused by IDE: {}", decision.reason));
    }
    let reply = claude_permissions::call_server(
        config,
        "meltemi-diagrams",
        "tools/call",
        json!({"name":"preview","arguments":arguments}),
    )?;
    let report = reply["result"]["content"]
        .as_array()
        .and_then(|parts| {
            parts
                .iter()
                .filter_map(|p| p.get("text")?.as_str())
                .filter_map(|text| serde_json::from_str::<Value>(text).ok())
                .find(|doc| doc["revision"].is_u64())
        })
        .or_else(|| reply["result"].get("structuredContent").cloned())
        .filter(|value| value["revision"].is_u64())
        .ok_or("missing real preview revision")?;
    println!(
        "{}",
        json!({"type":"assistant","message":{"content":[{"type":"tool_use","id":"forge-preview","name":name,"input":arguments}]}})
    );
    println!(
        "{}",
        json!({"type":"user","message":{"content":[{"type":"tool_result","tool_use_id":"forge-preview","content":[{"type":"text","text":report.to_string()}]}]}})
    );
    println!(
        "{}",
        json!({"type":"stream_event","event":{"type":"content_block_delta","delta":{"type":"text_delta","text":"Fixture preview verified."}}})
    );
    println!(
        "{}",
        json!({"type":"result","subtype":"success","result":"Fixture preview verified."})
    );
    Ok(())
}
