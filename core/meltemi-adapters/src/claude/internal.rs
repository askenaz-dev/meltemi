// SPDX-License-Identifier: Apache-2.0

//! The CLI's tools that only organise its own work
//! (herramientas-internas-del-agente D2, D6).
//!
//! A closed list of exact names, and for each the shape of arguments it was
//! measured with. A call of one of them, in that shape, travels to the
//! permission proxy with one fact added: that it is internal. Nothing else
//! changes. The adapter still relays the call and still answers nothing on its
//! own: whether the fact is believed, and what follows from it, is the
//! proxy's.
//!
//! This is the only place that knows a tool of this provider by name, and the
//! only one that knows what its arguments mean. The daemon knows neither: it
//! refuses a marked call that could not be such a tool, and that is all it can
//! tell.
//!
//! What is not here asks, and that is the list's whole content: a tool of an
//! MCP server (the CLI gives it as `mcp__<server>__<tool>`, so no server can
//! take one of these names), the tool that launches a subagent, the one that
//! loads a skill, the one that leaves plan mode with a plan to be approved, a
//! question to the person, and every tool nobody measured.

use serde_json::Value;

/// The note of the measure: which tools reached the proxy without naming a
/// command or a path, and what each did while it ran.
pub const MEASURED_IN: &str = "docs/qa/2026-12-24-herramientas-internas-medida.md";

/// The version of the CLI the list was measured with. A later one may change
/// what a tool of the same name does: the list holds for what was measured.
pub const MEASURED_WITH: &str = "Claude Code 2.1.336";

/// The tools, by the name the CLI's hook gives. Equality, and nothing else: no
/// prefix, no pattern, no case.
pub const INTERNAL_TOOLS: &[&str] = &[SEARCH, ENTER_PLAN];

/// Searches among the CLI's own tools and loads the description of one. It
/// runs nothing: a tool it describes still asks, call by call, when it is used.
const SEARCH: &str = "ToolSearch";

/// Puts the CLI in the mode in which it does not edit. It narrows what the
/// agent does; the plan it then writes, and leaving the mode, ask on their own.
const ENTER_PLAN: &str = "EnterPlanMode";

/// Whether a call is one of the CLI's internal tools: its name is on the list,
/// and its arguments are the ones measured for it and no other.
///
/// The name is the tool's own as the hook gives it, never the title a call is
/// shown with. A listed tool with an argument nobody measured, or with a
/// measured one in another form, is not marked: it travels like any tool
/// nobody knows, and asks.
#[must_use]
pub fn is_internal(tool: &str, input: &Value) -> bool {
    if !INTERNAL_TOOLS.contains(&tool) {
        return false;
    }
    match tool {
        SEARCH => is_a_search(input),
        ENTER_PLAN => has_no_arguments(input),
        // A name that reached the list with no shape measured for it marks
        // nothing.
        _ => false,
    }
}

/// The arguments of the search tool as measured: `query`, a text, and
/// `max_results`, a count, which may be missing. No other argument.
fn is_a_search(input: &Value) -> bool {
    let Some(arguments) = input.as_object() else {
        return false;
    };
    let named_only = arguments
        .keys()
        .all(|name| matches!(name.as_str(), "query" | "max_results"));
    let query = arguments
        .get("query")
        .and_then(Value::as_str)
        .is_some_and(is_a_query);
    let count = arguments
        .get("max_results")
        .is_none_or(|count| count.as_u64().is_some());
    named_only && query && count
}

/// A query as the tool takes it: names of tools or words to look for, with at
/// most one `select:` and only at its start (`select:Read,Edit`, `+slack
/// send`, `notebook jupyter`).
///
/// The letters and digits of ASCII, `_`, `-`, `,`, `+` and the blank, and
/// nothing else: no colon but that one, so no `shell:startup`, `env:HOME` or
/// `file:notes`; no slash, dot or quote, so no path and no address. A query in
/// other letters is not what was measured, and asks.
fn is_a_query(query: &str) -> bool {
    let words = query.strip_prefix("select:").unwrap_or(query);
    words
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | ',' | '+' | ' '))
}

/// No arguments at all: none given, or an empty set of them.
fn has_no_arguments(input: &Value) -> bool {
    match input {
        Value::Null => true,
        Value::Object(arguments) => arguments.is_empty(),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn repo_root() -> std::path::PathBuf {
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .ancestors()
            .nth(2)
            .expect("the repository")
            .to_path_buf()
    }

    #[test]
    fn the_list_is_closed_and_every_name_on_it_was_measured() {
        // Scenario: Una herramienta de la lista viaja declarada
        //
        // The list is these two and no other. A name is added here only with
        // its measure: what the tool asked the proxy for, and what the process
        // touched while it ran. This fails when the list grows, so that whoever
        // grows it reads the note first and writes the new measure into it.
        assert_eq!(INTERNAL_TOOLS, ["ToolSearch", "EnterPlanMode"]);
        let note = std::fs::read_to_string(repo_root().join(MEASURED_IN))
            .expect("the note of the measure is in the repository");
        assert!(note.contains(MEASURED_WITH), "the note names the version");
        let list = note
            .split("## Lo que entra en la lista")
            .nth(1)
            .and_then(|rest| rest.split("\n## ").next())
            .expect("the note says what enters the list");
        for tool in INTERNAL_TOOLS {
            assert!(
                list.contains(&format!("| Claude | `{tool}` | {MEASURED_WITH}")),
                "{tool} is on the list without its measure: {list}"
            );
        }
        assert_eq!(
            list.matches("| Claude |").count(),
            INTERNAL_TOOLS.len(),
            "the note and the list name the same tools: {list}"
        );
        // Each has a shape measured for it: none is marked for its name alone.
        for tool in INTERNAL_TOOLS {
            assert!(
                !is_internal(tool, &json!({ "anything": "else" })),
                "{tool} was marked with arguments nobody measured"
            );
        }
    }

    #[test]
    fn a_tool_the_adapter_does_not_know_is_not_marked() {
        // Scenario: Una herramienta que el adaptador no conoce no se declara
        let harmless = json!({ "query": "select:Read", "max_results": 5 });
        for tool in [
            // What looks internal and is not: each asks for its own reason.
            "Agent",
            "Task",
            "Skill",
            "ExitPlanMode",
            "AskUserQuestion",
            "TodoWrite",
            "TaskCreate",
            "NotebookEdit",
            // The tools the adapter classifies, which are what they are.
            "Read",
            "Write",
            "Bash",
            "Grep",
            "WebFetch",
            // And one the CLI grew last week.
            "SomethingNew",
            "",
        ] {
            assert!(!is_internal(tool, &harmless), "{tool}");
            assert!(!is_internal(tool, &json!({})), "{tool}");
            assert!(!is_internal(tool, &Value::Null), "{tool}");
        }
    }

    #[test]
    fn a_name_that_only_looks_like_one_of_the_list_is_not_marked() {
        // Scenario: Un nombre parecido no basta
        let harmless = json!({ "query": "select:Read", "max_results": 5 });
        for tool in [
            // A server's tool of the same name: the CLI gives it with the
            // server's, which is what the measure saw.
            "mcp__probe__ToolSearch",
            "mcp__ToolSearch__ToolSearch",
            "mcp__probe__EnterPlanMode",
            // A beginning, an end, another case, a blank, a look-alike.
            "ToolSearch2",
            "ToolSearchAll",
            "MyToolSearch",
            "toolsearch",
            "TOOLSEARCH",
            "Toolsearch",
            "ToolSearch ",
            " ToolSearch",
            "Tool Search",
            "ToolSearch\n",
            "ToolSearch:run",
            "ToolSеarch",
            "EnterPlanMode2",
            "enterplanmode",
            "ExitPlanMode",
            "EnterPlan",
        ] {
            assert!(!is_internal(tool, &harmless), "{tool:?}");
            assert!(!is_internal(tool, &json!({})), "{tool:?}");
        }
    }

    #[test]
    fn the_search_is_marked_only_with_the_arguments_it_was_measured_with() {
        // Scenario: Una herramienta de la lista con otros argumentos no se declara
        // Scenario: Una herramienta de la lista viaja declarada
        for input in [
            json!({ "query": "select:NotebookEdit", "max_results": 5 }),
            json!({ "query": "select:Read,Edit,Grep" }),
            json!({ "query": "select:mcp__claude-in-chrome__tabs_context_mcp,mcp__x__navigate" }),
            json!({ "query": "notebook jupyter", "max_results": 0 }),
            json!({ "query": "+slack send" }),
            json!({ "query": "" }),
        ] {
            assert!(is_internal("ToolSearch", &input), "{input}");
        }
        for input in [
            // No query, or one that is not a text.
            json!({}),
            Value::Null,
            json!({ "max_results": 5 }),
            json!({ "query": 5 }),
            json!({ "query": ["select:Read"] }),
            json!({ "query": { "select": "Read" } }),
            json!({ "query": null }),
            // A count that is not one.
            json!({ "query": "select:Read", "max_results": -1 }),
            json!({ "query": "select:Read", "max_results": 2.5 }),
            json!({ "query": "select:Read", "max_results": "5" }),
            json!({ "query": "select:Read", "max_results": null }),
            json!({ "query": "select:Read", "max_results": [5] }),
            // An argument nobody measured, whatever it holds.
            json!({ "query": "select:Read", "path": "src" }),
            json!({ "query": "select:Read", "command": "ls" }),
            json!({ "query": "select:Read", "action": "delete" }),
            json!({ "query": "select:Read", "Query": "select:Edit" }),
            json!({ "query": "select:Read", "maxResults": 5 }),
            json!({ "query": "select:Read", "extra": true }),
            // Letters that are not the ones measured, and look-alikes of them.
            json!({ "query": "búsqueda de herramientas" }),
            json!({ "query": "select:Rеad" }),
            json!({ "query": "ＣＯＮ" }),
            json!({ "query": "COM¹" }),
            // A word qualified by another that is not the tool's own `select:`.
            json!({ "query": "shell:startup" }),
            json!({ "query": "ms-settings:windowsupdate" }),
            json!({ "query": "HKLM:SOFTWARE" }),
            json!({ "query": "env:USERPROFILE" }),
            json!({ "query": "file:notes" }),
            json!({ "query": "about:blank" }),
            json!({ "query": "localhost:ssh" }),
            json!({ "query": "notes:hidden" }),
            json!({ "query": "Select:Read" }),
            json!({ "query": " select:Read" }),
            // More than one, or one that is not at its start.
            json!({ "query": "select:select:Read" }),
            json!({ "query": "select:Read,select:Edit" }),
            json!({ "query": "Read select:Edit" }),
            json!({ "query": "select:Read:Edit" }),
            // A path, an address, a piece of a command line.
            json!({ "query": "src/main.rs" }),
            json!({ "query": "select:src/main.rs" }),
            json!({ "query": r"C:\Windows" }),
            json!({ "query": "Cargo.toml" }),
            json!({ "query": "~" }),
            json!({ "query": "https://example.com" }),
            json!({ "query": "example.com" }),
            json!({ "query": "$HOME" }),
            json!({ "query": "a; b" }),
            json!({ "query": "a | b" }),
            json!({ "query": "a\nb" }),
            json!({ "query": "a\tb" }),
            json!({ "query": "\"quoted\"" }),
            // Arguments that are not a set of named ones.
            json!("select:Read"),
            json!(["select:Read"]),
            json!(7),
        ] {
            assert!(!is_internal("ToolSearch", &input), "{input}");
        }
    }

    #[test]
    fn entering_plan_mode_is_marked_only_with_no_arguments_at_all() {
        // Scenario: Una herramienta de la lista con otros argumentos no se declara
        assert!(is_internal("EnterPlanMode", &json!({})));
        assert!(is_internal("EnterPlanMode", &Value::Null));
        for input in [
            json!({ "plan": "delete everything" }),
            json!({ "planFilePath": "plan.md" }),
            json!({ "query": "select:Read" }),
            json!({ "reason": "" }),
            json!({ "x": null }),
            json!([]),
            json!(""),
            json!(false),
        ] {
            assert!(!is_internal("EnterPlanMode", &input), "{input}");
        }
    }
}
