// SPDX-License-Identifier: Apache-2.0

//! Verification of the fleet-tree scenarios of `flota-en-arbol` on the desktop
//! surface.
//!
//! Same convention as `scenarios_shell.rs`: a Svelte view cannot be driven
//! from a Rust test, so each check reads the source and asserts the wiring its
//! scenario claims, and — where the behaviour has an executed test, a module
//! test run by CI or a browser scenario over a fake daemon — that the case is
//! named there, so the link is to something that runs.

use std::path::PathBuf;

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("repo root")
        .to_path_buf()
}

fn read(relative: &str) -> String {
    let path = repo_root().join(relative);
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("cannot read {relative}: {e}"))
}

/// Asserts that an executed frontend test imports the module it claims to
/// test and still holds each named case.
fn assert_cases(test: &str, module: &str, cases: &[&str]) {
    let source = read(&format!("desktop/ui/tests/{test}"));
    assert!(
        source.contains(module),
        "{test} no longer exercises {module}"
    );
    for case in cases {
        assert!(source.contains(case), "{test} no longer holds «{case}»");
    }
}

// ---- the tree ----------------------------------------------------------------

// Scenario: Varias configuraciones del mismo agente se leen juntas
// Scenario: La predeterminada va primero y no se quita
// Scenario: La configuración sin agente conocido no desaparece
// Scenario: Ocho sin instalar ocupan una fila
// Scenario: Al que le falta el adaptador no se le esconde
// Scenario: Sin ninguno instalado el grupo se ve abierto
#[test]
fn the_tree_of_the_fleet_is_built_by_a_tested_module() {
    // The order, the default, the two groups and what stays in sight are
    // executed by `fleet-tree.test.ts`; this pins that the cases exist.
    assert_cases(
        "fleet-tree.test.ts",
        "../src/lib/fleet-tree.ts",
        &[
            "each installed agent is followed by its default and then its own, by name, counted",
            "agents keep the order the catalog gave them",
            "the agents that are not installed are gathered in one group at the end, counted",
            "an agent the person has and can fix stays in sight, and one missing its CLI does not",
            "with nothing installed the group is born open, and remembered apart",
            "a configuration whose agent is not in the catalog is listed in a group of its own",
            "an agent without its CLI that has configurations stays in sight with them",
            "only what Meltemi created is renamed and removed from a surface",
        ],
    );

    let tree = read("desktop/ui/src/lib/fleet-tree.ts");
    // The default is drawn from the agent's own row: a session names the
    // agent's identifier, and no record of the daemon stands behind it (D3).
    let default_of = tree
        .split("function defaultOf(agent: FleetAgent): ConfigNode {")
        .nth(1)
        .and_then(|rest| rest.split("\n}").next())
        .expect("the default configuration is built in one place");
    assert!(
        default_of.contains("id: agent.id") && default_of.contains("isDefault: true"),
        "the default configuration is the agent's identifier under another light: {default_of}"
    );
    assert!(
        tree.contains("if (node.isDefault || node.profile === null) return false;"),
        "and it is never offered to rename or to remove"
    );
    // Not installed is exactly the two states of an agent that is not there;
    // what the person has and can fix stays in sight (D6).
    assert!(
        tree.contains(
            "agent.installState !== \"not_detected\" && agent.installState !== \"cli_missing\""
        ),
        "an agent missing only its adapter is not hidden with the ones that are not installed"
    );
    // The module asks nothing of the daemon and stores nothing.
    for forbidden in ["request(", "invoke(", "localStorage"] {
        assert!(
            !tree.contains(forbidden),
            "the tree is a pure view of fleet/list: it must not call `{forbidden}`"
        );
    }
}

// ---- the keyboard ------------------------------------------------------------

// Scenario: La derecha despliega y luego baja
// Scenario: La izquierda sube a la madre
// Scenario: Inicio y Fin llevan a los extremos
#[test]
fn the_walk_of_the_tree_is_a_tested_module_with_a_case_per_key() {
    assert_cases(
        "treegrid.test.ts",
        "../src/lib/treegrid.ts",
        &[
            "ArrowDown goes to the next visible row and stops at the last",
            "ArrowUp goes to the previous visible row and stops at the first",
            "ArrowRight unfolds a folded row, and on an open one goes to its first child",
            "ArrowLeft folds an open row, and from a child goes to its parent",
            "Home and End go to the first and the last visible row, unfolding nothing",
            "Enter opens the detail of the row that has the focus",
            "Tab and every other key are left to the browser",
            "no key ever lands on a row under a folded one",
            "a focus left on a row that was folded away goes to the row that hides it",
        ],
    );
    // The walk knows nothing of the fleet, so another tree can use it, and it
    // changes nothing itself: it answers what the key asks for.
    let walk = read("desktop/ui/src/lib/treegrid.ts");
    assert!(
        !walk.contains("import "),
        "the walk depends on nothing: {}",
        walk.lines()
            .find(|line| line.starts_with("import "))
            .unwrap_or_default()
    );
    for answer in ["\"focus\"", "\"expand\"", "\"collapse\"", "\"open\""] {
        assert!(walk.contains(answer), "the walk can answer {answer}");
    }
}
