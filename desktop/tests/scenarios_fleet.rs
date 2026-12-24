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

// ---- the view ----------------------------------------------------------------

/// The markup of the tree, i.e. the table of the Fleet view.
fn tree_markup(fleet: &str) -> &str {
    let start = fleet
        .find("<table class=\"dense tree\"")
        .expect("the fleet draws a tree");
    let end = fleet[start..].find("</table>").expect("the tree closes") + start;
    &fleet[start..end]
}

// Scenario: La relación no depende de la sangría
// Scenario: El nivel se anuncia
// Scenario: Tab no recorre todas las filas
#[test]
fn the_fleet_is_a_tree_grid_with_one_tab_stop() {
    let fleet = read("desktop/ui/src/lib/views/Fleet.svelte");
    // The view draws what the tested modules decide, and decides nothing of
    // its own about order, visibility or keys.
    for wiring in [
        "const tree = $derived(buildFleetTree($fleet));",
        "const rows = $derived(fleetRows(tree, $uiState.fleetFolds));",
        "const shown = $derived(visibleRows(rows));",
        "const activeKey = $derived(focusAfter(rows, focusKey));",
        "const move = moveFor(rows, row.key, event.key);",
        "{#each shown as row (row.key)}",
    ] {
        assert!(fleet.contains(wiring), "the view no longer has `{wiring}`");
    }
    assert!(
        !fleet.contains(".sort(")
            && !fleet.contains("$fleet.filter(")
            && !fleet.contains("rows.filter("),
        "the view does not sort or filter the fleet where no test can see it"
    );

    // A grid in a tree: rows with cells, each row saying its level, its place
    // among its sisters and, when it has children, whether it is open.
    let tree = tree_markup(&fleet);
    assert!(
        tree.contains("role=\"treegrid\"") && tree.contains("aria-label={$t(\"fleet.title\")}"),
        "the table is a named tree grid"
    );
    for told in [
        "aria-level={row.level}",
        "aria-posinset={row.position}",
        "aria-setsize={row.setSize}",
        "aria-expanded={row.expandable ? row.expanded : undefined}",
    ] {
        assert!(tree.contains(told), "a row no longer says `{told}`");
    }
    assert!(
        !tree.contains("<td>") && tree.contains("<td role=\"gridcell\">"),
        "every cell of the tree is a grid cell"
    );

    // One tab stop: the row the keyboard is on, and its own controls. Every
    // other row and every control of another row is out of the tab order, so
    // Tab goes through the row's controls and then leaves the tree.
    let roving = "tabindex={row.key === activeKey ? 0 : -1}";
    let buttons = tree.matches("<button").count();
    assert!(buttons > 0, "the rows of the tree have controls");
    assert_eq!(
        tree.matches(roving).count(),
        buttons + 1,
        "the row, and every control of a row, takes its place in the tab order from the focus"
    );
    assert_eq!(
        tree.matches("data-row-control").count(),
        buttons,
        "every control of a row is marked as one"
    );
    // That mark is what `scenarios_shell.rs` exempts from "no control leaves
    // the tab order". It exists in the tree of the fleet and nowhere else: a
    // control outside a tree that wore it would be hiding from that rule.
    let mut stack = vec![repo_root().join("desktop/ui/src")];
    while let Some(dir) = stack.pop() {
        for entry in std::fs::read_dir(&dir).expect("read src").flatten() {
            let path = entry.path();
            if path.is_dir() {
                stack.push(path);
            } else if path.extension().is_some_and(|e| e == "svelte") {
                let text = std::fs::read_to_string(&path).unwrap_or_default();
                let inside = if path.ends_with("views/Fleet.svelte") {
                    buttons
                } else {
                    0
                };
                assert_eq!(
                    text.matches("data-row-control").count(),
                    inside,
                    "{} marks a control as a row's outside the fleet's tree",
                    path.display()
                );
            }
        }
    }
    // Nothing else in the tree is a control: the mark that shows a row open or
    // folded is for the pointer, and the keyboard folds with the arrows.
    assert!(
        !tree.contains("tabindex=\"-1\""),
        "no control of the tree is out of the tab order for good"
    );
    // The keys are the row's own: on one of its buttons Enter is that button's.
    assert!(
        fleet.contains("if (event.target !== event.currentTarget) return;"),
        "a key pressed on a control of the row is not taken for the row"
    );

    // The relation is TEXT, in the row's accessible name: a screen reader must
    // carry it, so the indent may only accompany what the row already says.
    assert!(
        tree.contains("aria-label={node.kind === \"config\" ? configLabel(node) : undefined}"),
        "a configuration is named with its agent"
    );
    assert!(
        fleet.contains("$t(\"fleet.config.a11y\", { name, agent: node.ownerName, state })"),
        "and that name says whose it is"
    );
    let messages = read("desktop/ui/src/lib/messages.ts");
    for said in [
        "\"fleet.config.a11y\": \"{name}, configuración de {agent}, {state}\"",
        "\"fleet.config.a11y\": \"{name}, configuration of {agent}, {state}\"",
    ] {
        assert!(
            messages.contains(said),
            "the catalog no longer says: {said}"
        );
    }

    // And all of it on the real view, over a fake daemon.
    let browser = read("desktop/ui/tests/fleet-browser.mjs");
    for witness in [
        "An agent does not say its level, its place and that it is open",
        "A configuration does not say it is of level 2 and its place among its sisters",
        "A configuration does not name its agent",
        "The tree is not a single tab stop on its first row",
        "Tab would walk every row",
        "Tab does not go through the row's own controls and out",
        "ArrowLeft did not go up to the agent",
        "The second ArrowRight did not go to the first configuration",
        "End unfolded something",
        "Enter did not open the detail of the row",
        "Closing the detail did not give the keyboard back to its row",
    ] {
        assert!(
            browser.contains(witness),
            "missing browser assertion: {witness}"
        );
    }
    assert!(
        read("desktop/ui/package.json").contains("\"test:fleet-ui\""),
        "the browser scenario has its command"
    );
}

// Scenario: Lo plegado se recuerda
#[test]
fn what_the_person_folds_is_kept_with_the_other_preferences() {
    let fleet = read("desktop/ui/src/lib/views/Fleet.svelte");
    // Folding goes through one function, which remembers it under the key the
    // tested module gives the node.
    assert!(
        fleet.contains("setFleetFold(foldKey(tree, node), expanded);"),
        "a fold is remembered as the person's choice"
    );
    let state = read("desktop/ui/src/lib/ui-state.ts");
    assert!(
        state.contains("fleetFolds: Record<string, boolean>;")
            && state
                .contains("export function setFleetFold(node: string, expanded: boolean): void {"),
        "the surface keeps the folds in its persisted state"
    );
    // The host writes back only the fields it declares: without this one every
    // save would drop what was folded.
    let host = read("desktop/src/uistate.rs");
    assert!(
        host.contains("pub fleet_folds: HashMap<String, bool>,"),
        "the host persists the folds"
    );
    assert!(
        host.contains("fn what_was_folded_in_the_fleet_tree_round_trips()"),
        "and a test of the host reads them back"
    );
    assert_cases(
        "fleet-tree.test.ts",
        "../src/lib/fleet-tree.ts",
        &["what the person folded is what is shown, and nothing else changes"],
    );
    let browser = read("desktop/ui/tests/fleet-browser.mjs");
    for witness in [
        "What was folded was not remembered",
        "The agent the person folded came back open",
        "The host was not given what to remember",
    ] {
        assert!(
            browser.contains(witness),
            "missing browser assertion: {witness}"
        );
    }
}

// ---- a new configuration -----------------------------------------------------

// Scenario: Añadir desde el nodo del agente
// Scenario: El identificador se ve antes de crear
// Scenario: El rehúso aparece junto a su campo y en el idioma de la interfaz
// Scenario: Enviar sin nombre dice qué falta
// Scenario: El comando de inicio de sesión queda a un gesto de copiar
// Scenario: La entrada sin variable la pide en el formulario
#[test]
fn a_configuration_is_added_from_its_agent_with_a_free_name() {
    let fleet = read("desktop/ui/src/lib/views/Fleet.svelte");
    let dialog = read("desktop/ui/src/lib/components/FleetConfigDialog.svelte");
    let form = read("desktop/ui/src/lib/fleet-form.ts");

    // The node of an installed agent offers it, and the form is a dialog of
    // its own: the name is not a field squeezed into the detail panel.
    let tree = tree_markup(&fleet);
    assert!(
        tree.contains("{#if node.installed}") && tree.contains("startAdding(agent, row.key);"),
        "the row of an installed agent offers to add a configuration"
    );
    assert!(
        fleet.contains(
            "<FleetConfigDialog agent={adding.agent} onCreated={created} onCancel={cancelAdding} />"
        ),
        "adding opens the form"
    );
    assert!(
        dialog.contains("role=\"dialog\"") && dialog.contains("aria-modal=\"true\""),
        "the form is a modal dialog"
    );

    // One request, the contract's, by the free name: the identifier is never
    // sent and never computed here — the daemon is the one place that derives
    // it, and the form shows what the daemon answers to a query (design D4).
    assert!(
        dialog.contains("request<LinkAnswer>(\"subscription/link\", params(false))")
            && dialog.contains("request<LinkAnswer>(\"subscription/link\", asked)"),
        "creating and asking are the same contract method"
    );
    let params = dialog
        .split("function params(dryRun: boolean): Record<string, unknown> {")
        .nth(1)
        .and_then(|rest| rest.split("\n  }").next())
        .expect("the request is built in one place");
    assert!(
        params.contains("label,")
            && params.contains("...(dryRun ? { dryRun: true } : {})")
            && !params.contains("name"),
        "the form sends the name the person wrote, and never an identifier: {params}"
    );
    assert!(
        dialog.contains("answer.dryRun === true")
            && dialog.contains("{$t(\"fleet.new.id\")} <code>{preview.id}</code>")
            && dialog.contains("{#if preview?.reuses}"),
        "the identifier and the reuse of a folder are shown as the daemon answered them"
    );
    for source in [&dialog, &form] {
        for derivation in ["toLowerCase", "normalize(", ".replace("] {
            assert!(
                !source.contains(derivation),
                "the surface must not derive an identifier of its own: `{derivation}`"
            );
        }
    }

    // The variable is asked for exactly where the registry declares none.
    assert!(
        dialog.contains("const needsVar = $derived(!agent.authContextVar);")
            && dialog.contains("{#if needsVar}")
            && dialog.contains("{$t(\"fleet.new.var.help\")}"),
        "an entry without its variable is asked for the provider's, and told what it is for"
    );

    // The button is never born disabled, and a refusal goes beside its field,
    // tied to it for a screen reader, with what was written left in place.
    assert!(
        !dialog.contains("disabled=") && !dialog.contains("disabled}"),
        "no control of the form is ever disabled"
    );
    for wiring in [
        "aria-invalid={refusal?.field === \"label\" ? \"true\" : undefined}",
        "? \"fleet-new-name-error fleet-new-name-help\"",
        "<p class=\"error\" id=\"fleet-new-name-error\">",
        "aria-invalid={refusal?.field === \"contextVar\" ? \"true\" : undefined}",
        "<p class=\"error\" id=\"fleet-new-var-error\">",
        "const missing = missingField({ label, contextVar, needsVar });",
        "await show(readRefusal(raw));",
    ] {
        assert!(dialog.contains(wiring), "the form no longer has `{wiring}`");
    }
    assert_eq!(
        dialog.matches("label = ").count() + dialog.matches("contextVar = ").count(),
        2,
        "the two fields are declared and never assigned again: nothing empties what was written"
    );
    assert_cases(
        "fleet-form.test.ts",
        "../src/lib/fleet-form.ts",
        &[
            "a refusal about a field goes beside that field, with its reason",
            "a reason this build does not know is shown with the daemon's text, in its place",
            "a press on an empty form says what is missing, beside its field",
            "every reason with words here is a reason of the contract",
        ],
    );
    // Every reason the form has words for has them in both languages.
    let messages = read("desktop/ui/src/lib/messages.ts");
    let known = form
        .split("export const KNOWN_REASONS = [")
        .nth(1)
        .and_then(|rest| rest.split("] as const;").next())
        .expect("the reasons with words are listed");
    let reasons: Vec<&str> = known
        .split(',')
        .map(|word| word.trim().trim_matches('"'))
        .filter(|word| !word.is_empty())
        .collect();
    assert_eq!(reasons.len(), 9, "{reasons:?}");
    for reason in reasons {
        assert_eq!(
            messages
                .matches(&format!("\"fleet.refused.{reason}\":"))
                .count(),
            2,
            "`{reason}` is said in both languages"
        );
    }

    // Created: the catalog is read again, the keyboard goes to the new row and
    // its panel carries the command to sign in, with the copy action.
    let created = fleet
        .split("async function created(config: CreatedConfig) {")
        .nth(1)
        .and_then(|rest| rest.split("\n  }\n").next())
        .expect("what follows a creation is in one place");
    assert!(
        created.contains("await refreshFleet();")
            && created.contains("$t(\"fleet.new.created\", { name: config.name })")
            && created.contains("await focusRow(key);")
            && created.contains("panelTakesFocus = false;"),
        "a creation is announced, listed without reloading, and focused: {created}"
    );
    assert!(
        fleet.contains("{@const login = node.profile ? $logins[node.id] : undefined}")
            && fleet.contains("copyCommand(login.powershell)")
            && fleet.contains("copyCommand(login.posix)"),
        "the sign-in command is one gesture from copied, in both shells"
    );
    assert!(
        read("desktop/ui/src/lib/components/Drawer.svelte")
            .contains("if (takeFocus) panel?.focus();"),
        "the panel can open without taking the keyboard from the new row"
    );

    let browser = read("desktop/ui/tests/fleet-browser.mjs");
    for witness in [
        "An agent that declares its variable was asked for more than a name",
        "The button was born disabled",
        "Sending without a name did not say what is missing",
        "The message is not tied to its field for a screen reader",
        "The identifier was not shown before creating",
        "Something was created before the press",
        "The form did not say that a folder would be reused",
        "The refusal was not said beside its field in the language of the interface",
        "What was written was lost",
        "An unknown reason was not shown with the daemon's text beside its field",
        "The new configuration was not listed under its agent",
        "The focus did not go to the new row",
        "The sign-in command is not one gesture from copied, in both shells",
        "The provider's variable was not asked for",
        "The form does not say what the variable is for",
    ] {
        assert!(
            browser.contains(witness),
            "missing browser assertion: {witness}"
        );
    }
}

// ---- the panel of an agent ---------------------------------------------------

/// The body of a named snippet of the Fleet view.
fn snippet<'a>(fleet: &'a str, opening: &str) -> &'a str {
    let start = fleet
        .find(opening)
        .unwrap_or_else(|| panic!("the view no longer has `{opening}`"));
    let end = fleet[start..]
        .find("{/snippet}")
        .expect("the snippet closes")
        + start;
    &fleet[start..end]
}

// Scenario: Drawer de agente con acciones
// Scenario: Una ruta larga no se parte dentro de un nombre
// Scenario: El remedio no se pliega
// Scenario: La frase distingue el adaptador propio del ACP nativo
#[test]
fn the_panel_of_an_agent_says_how_it_is_handled_and_folds_the_technical_detail() {
    let fleet = read("desktop/ui/src/lib/views/Fleet.svelte");
    let panel = snippet(&fleet, "{#snippet agentPanel(agent: FleetAgent)}");

    // One sentence, chosen by a tested module, in both languages for each case.
    assert!(
        panel.contains(
            "{$t((\"fleet.how.\" + handlingOf(agent)) as never, { agent: agent.displayName })}"
        ),
        "the panel opens with how Meltemi handles the agent"
    );
    let messages = read("desktop/ui/src/lib/messages.ts");
    for handling in ["bundledAdapter", "adapter", "native", "custom"] {
        assert_eq!(
            messages
                .matches(&format!("\"fleet.how.{handling}\":"))
                .count(),
            2,
            "`{handling}` has its sentence in both languages"
        );
    }
    assert!(
        read("desktop/ui/src/lib/fleet-detail.ts").contains(
            "export type Handling = \"bundledAdapter\" | \"adapter\" | \"native\" | \"custom\";"
        ),
        "and those four are all the module can answer"
    );

    // The layers with a glyph and a word, and the level with its verification.
    assert!(
        panel.contains("<span class={told.tone} aria-hidden=\"true\">{told.glyph}</span>")
            && panel.contains("{layerName(layer)} · {told.word}"),
        "each layer is a glyph and a word"
    );
    assert!(
        panel.contains("state: levelState(agent, $t),"),
        "the level says whether it was verified, and with what"
    );

    // The technical detail is born folded and holds MCP, the origin, the
    // identifier and the paths; the remedy and the legal note are outside it.
    let (before, detail) = panel
        .split_once("<details class=\"tech\">")
        .expect("the technical detail is a section that folds");
    assert!(
        !panel.contains("<details class=\"tech\" open"),
        "the technical detail is born folded"
    );
    for inside in [
        "{$t(\"fleet.mcp\")}",
        "{$t(\"fleet.col.source\")}",
        "{$t(\"fleet.id\")}",
        "{@render pathLine(layerName(layer), layer.binaryPath!)}",
    ] {
        assert!(
            detail.contains(inside),
            "the technical detail lost `{inside}`"
        );
    }
    for outside in ["agent.remedy", "agent.remedyCommand", "agent.legalNote"] {
        assert!(
            before.contains(outside) && !detail.contains(outside),
            "`{outside}` must be in sight without unfolding anything"
        );
    }
    assert!(
        !before.contains("binaryPath"),
        "no path is shown before the technical detail"
    );

    // A path is laid out in pieces that end at a separator, each a unit; what
    // is shown is the path itself, and a button copies it.
    let line = snippet(&fleet, "{#snippet pathLine(name: string, path: string)}");
    assert!(
        line.contains(
            "{#each pathPieces(path) as piece}<span class=\"piece\">{piece}</span><wbr />{/each}"
        ),
        "a path is drawn piece by piece, with nothing inserted between them"
    );
    assert!(
        line.contains("onclick={() => void copyPath(path)}"),
        "a path can be copied whole"
    );
    let styles = fleet.split("<style>").nth(1).expect("styles");
    let piece = styles
        .split("\n  .piece {")
        .nth(1)
        .and_then(|rest| rest.split("\n  }").next())
        .expect("the piece of a path is styled");
    assert!(
        piece.contains("display: inline-block") && piece.contains("max-width: 100%"),
        "a piece is a unit the line breaks before, never inside: {piece}"
    );
    assert!(
        !styles.contains("word-break: break-all"),
        "nothing in the panel breaks a path letter by letter"
    );

    assert_cases(
        "fleet-detail.test.ts",
        "../src/lib/fleet-detail.ts",
        &[
            "a Windows path is cut only after its separators, and joins back to itself",
            "every kind of path is cut the same way",
            "how an agent is handled goes by its layers and by who declared it",
        ],
    );
    let browser = read("desktop/ui/tests/fleet-browser.mjs");
    for witness in [
        "The panel is not the 268 px the paths have to fit in",
        "The panel does not say how Meltemi handles an agent with its own adapter",
        "The layers are not a glyph and a word each",
        "The technical detail was not born folded",
        "A path does not read whole, character for character",
        "A path broke inside a name",
        "A line of a path did not end after a separator",
        "The panel scrolls sideways to show a path",
        "MCP, the origin and the identifier are not in the technical detail",
        "The remedy and its command are not in sight without unfolding anything",
        "The legal note was folded away",
        "An agent that speaks ACP on its own is not said so",
    ] {
        assert!(
            browser.contains(witness),
            "missing browser assertion: {witness}"
        );
    }
}

// ---- the panel of a configuration --------------------------------------------

// Scenario: La predeterminada va primero y no se quita
// Scenario: Quitar dice lo que no borra
// Scenario: Una escrita a mano señala su archivo
// Scenario: Una configuración recién creada dice qué hereda
#[test]
fn the_panel_of_a_configuration_says_what_it_has_and_what_it_inherits() {
    let fleet = read("desktop/ui/src/lib/views/Fleet.svelte");
    let panel = snippet(&fleet, "{#snippet configPanel(node: ConfigNode)}");

    // Access, harness and defaults, in that order, then the technical detail.
    let order: Vec<usize> = [
        "<h3>{$t(\"fleet.config.access\")}</h3>",
        "<h3>{$t(\"harness.title\")}</h3>",
        "<h3>{$t(\"fleet.config.defaults\")}</h3>",
        "<details class=\"tech\">",
    ]
    .iter()
    .map(|section| {
        panel
            .find(section)
            .unwrap_or_else(|| panic!("the panel lost `{section}`"))
    })
    .collect();
    assert!(
        order.windows(2).all(|pair| pair[0] < pair[1]),
        "the sections are in the order the design gives them"
    );
    // A section with nothing of its own says where it inherits from.
    assert!(
        panel.contains("{$t(\"fleet.config.harness.inherits\", { agent: node.ownerName })}")
            && panel.contains("{$t(\"fleet.config.defaults.none\")}"),
        "a configuration without its own harness or defaults says so"
    );
    let detail = panel
        .split("<details class=\"tech\">")
        .nth(1)
        .expect("the technical detail");
    for inside in [
        "<dd class=\"mono\">{node.id}</dd>",
        "{variables.join(\", \")}",
        "<dd>{origin}</dd>",
    ] {
        assert!(
            detail.contains(inside),
            "the technical detail lost `{inside}`"
        );
    }

    // Renaming and removing are offered by ONE condition, the tested one, and
    // what Meltemi did not create names its file instead.
    assert_eq!(
        panel.matches("{#if isManageable(node)}").count(),
        2,
        "renaming and removing are gated on what Meltemi created"
    );
    let (ours, not_ours) = panel
        .rsplit_once("{:else if node.profile}")
        .expect("a configuration Meltemi did not create has its own branch");
    assert!(
        ours.contains("{$t(\"fleet.config.rename\")}")
            && ours.contains("{$t(\"fleet.config.remove\")}"),
        "a configuration created in Meltemi can be renamed and removed"
    );
    assert!(
        not_ours.contains("fleet.config.notOurs.user")
            && not_ours.contains("fleet.config.notOurs.project")
            && !not_ours.contains("fleet.config.rename")
            && !not_ours.contains("fleet.config.remove"),
        "one that Meltemi did not create is not offered either, and is told where it lives"
    );
    let messages = read("desktop/ui/src/lib/messages.ts");
    for file in [
        "\"fleet.config.notOurs.user\": \"Está escrita a mano en tu config.toml.",
        "\"fleet.config.notOurs.user\": \"It is written by hand in your config.toml.",
        "\"fleet.config.notOurs.project\": \"La declara este proyecto en .meltemi/config.toml.",
        "\"fleet.config.notOurs.project\": \"This project declares it in .meltemi/config.toml.",
    ] {
        assert!(
            messages.contains(file),
            "the file is no longer named: {file}"
        );
    }

    // Removing asks first, says what it does NOT delete, and re-reads the
    // catalog; the notice names the folder left behind.
    assert!(
        fleet.contains("onclick={() => (removing = node)}")
            && fleet.contains("message={$t(\"fleet.config.remove.message\")}")
            && fleet.contains("onConfirm={() => void remove(node)}"),
        "removing goes through the confirmation"
    );
    let remove = fleet
        .split("async function remove(node: ConfigNode) {")
        .nth(1)
        .and_then(|rest| rest.split("\n  }\n").next())
        .expect("the removal is in one place");
    assert!(
        remove.contains("\"subscription/unlink\"")
            && remove.contains("{ name: node.id }")
            && remove.contains("dir: result.contextDir")
            && remove.contains("await refreshFleet();"),
        "the removal goes through the contract, by identifier, and refreshes: {remove}"
    );
    for said in [
        "La carpeta con la sesión del CLI no se borra.",
        "The folder with the CLI's session is not deleted.",
        "Su carpeta queda en {dir}",
        "Its folder stays at {dir}",
    ] {
        assert!(
            messages.contains(said),
            "the catalog no longer says: {said}"
        );
    }

    // Renaming names the configuration by its identifier and sends the name.
    let rename = fleet
        .split("async function rename(node: ConfigNode) {")
        .nth(1)
        .and_then(|rest| rest.split("\n  }\n").next())
        .expect("the rename is in one place");
    assert!(
        rename.contains("\"subscription/rename\"")
            && rename.contains("name: node.id,")
            && rename.contains("renameRefusal = readRefusal(raw);"),
        "the rename goes through the contract, and its refusal is read as data: {rename}"
    );

    assert_cases(
        "fleet-tree.test.ts",
        "../src/lib/fleet-tree.ts",
        &["only what Meltemi created is renamed and removed from a surface"],
    );
    let browser = read("desktop/ui/tests/fleet-browser.mjs");
    for witness in [
        "The panel is not access, harness and defaults, in that order",
        "A new configuration does not say whose harness it uses",
        "A new configuration does not say that it has no defaults of its own",
        "The technical detail is not the identifier, the variable and the origin",
        "Renaming changed the identifier",
        "A name the agent already has was not refused beside the field",
        "Removing did not ask first",
        "The question does not say that the folder of the CLI's session is kept",
        "A cancelled removal removed something",
        "The removed configuration stayed in the fleet",
        "The notice does not name the folder that was left",
        "A hand-written configuration offers to be renamed or removed",
        "A hand-written configuration does not name the file it is changed in",
        "The default configuration offers to be renamed or removed",
    ] {
        assert!(
            browser.contains(witness),
            "missing browser assertion: {witness}"
        );
    }
}

// ---- the same name in every view ---------------------------------------------

// Scenario: El compositor ofrece las configuraciones por su nombre
// Scenario: Renombrar se ve en las sesiones que ya corrieron
#[test]
fn a_configuration_is_named_the_same_in_every_view() {
    // The composer offers each configuration by the name the catalog gives it,
    // beside its agent.
    let home = read("desktop/ui/src/lib/views/Home.svelte");
    assert!(
        home.contains("profile: entry.source === \"profile\" ? entry.displayName : null,")
            && home.contains(
                "<span class=\"pill\" title={$t(\"sessions.subscription\")}>{entry.profile}</span>"
            ),
        "the composer names a configuration by its visible name"
    );

    // A session is named by what the daemon resolved when listing, through one
    // tested function: a rename reaches the sessions that already ran, and a
    // configuration that is gone leaves its identifier.
    let tree = read("desktop/ui/src/lib/tree.ts");
    assert!(
        tree.contains("return session.profileLabel ?? session.profile ?? null;"),
        "the name of a session's configuration is decided in one place"
    );
    assert!(
        read("desktop/ui/src/lib/stores.ts").contains("profileLabel?: string;"),
        "the surface reads the name the daemon sends"
    );
    for (view, shown) in [
        (
            "components/Sidebar.svelte",
            "<span class=\"pill sub\">{configurationOf(session)}</span>",
        ),
        (
            "views/Sessions.svelte",
            "<span class=\"pill\" title={$t(\"sessions.subscription\")}>{configurationOf(session)}</span>",
        ),
        (
            "views/SessionDetail.svelte",
            "{agentNameOf(session)}{session.profile ? \" · \" + configurationOf(session) : \"\"}",
        ),
    ] {
        assert!(
            read(&format!("desktop/ui/src/lib/{view}")).contains(shown),
            "{view} no longer names a session's configuration by its name"
        );
    }
    // No view prints the bare identifier of a session's configuration as text.
    for view in [
        "components/Sidebar.svelte",
        "views/Sessions.svelte",
        "views/SessionDetail.svelte",
    ] {
        let source = read(&format!("desktop/ui/src/lib/{view}"));
        for bare in [
            ">{session.profile}<",
            "+ session.profile :",
            "+ member.profile :",
        ] {
            assert!(
                !source.contains(bare),
                "{view} shows the identifier where the name goes: `{bare}`"
            );
        }
    }

    // The usage and the race are given an identifier and nothing else: they
    // name it from the catalog, and by the identifier when it is gone.
    assert!(
        read("desktop/ui/src/lib/fleet-tree.ts").contains(
            "return fleet.find((agent) => agent.source === \"profile\" && agent.id === id)?.displayName ?? id;"
        ),
        "a configuration is named from the catalog, or by its identifier"
    );
    let usage = read("desktop/ui/src/lib/views/Usage.svelte");
    assert!(
        usage.contains("{configNameOf(cell.profile, $fleet)}")
            && usage.contains("<option value={profile}>{configNameOf(profile, $fleet)}</option>"),
        "the usage names a configuration by its name, and filters by its identifier"
    );
    assert!(
        read("desktop/ui/src/lib/views/Review.svelte")
            .contains("lane.profile ? configNameOf(lane.profile, $fleet) : $t(\"race.unknown\")"),
        "the race names a lane's configuration by its name"
    );

    assert_cases(
        "tree.test.ts",
        "../src/lib/tree.ts",
        &["a session is named by the name its configuration has today, or by its identifier"],
    );
    assert_cases(
        "fleet-tree.test.ts",
        "../src/lib/fleet-tree.ts",
        &[
            "a configuration is named from the catalog by its identifier, and by its identifier when it is gone",
        ],
    );
}

// ---- the empty states --------------------------------------------------------

// Scenario: La invitación es una fila con su acción
// Scenario: Sin ninguno instalado el grupo se ve abierto
#[test]
fn every_empty_state_of_the_fleet_has_its_words_and_its_action() {
    let fleet = read("desktop/ui/src/lib/views/Fleet.svelte");
    let tree = tree_markup(&fleet);

    // An agent with nothing but its default ends with a row that says what
    // another is for and offers it as a control of the row — reachable like
    // any other, and opening the same form.
    let invitation = tree
        .rsplit_once("{:else}")
        .map(|(_, rest)| rest)
        .expect("the last kind of row is the invitation");
    assert!(
        invitation.contains("{$t(\"fleet.config.invite\")}")
            && invitation.contains("data-row-control")
            && invitation.contains("startAdding(node.owner, row.key);")
            && invitation.contains("{$t(\"fleet.config.add\")}"),
        "the invitation is a row with its own control: {invitation}"
    );
    assert!(
        fleet.contains(
            "if (row.node.kind === \"invite\") {\n      startAdding(row.node.owner, row.key);"
        ),
        "Enter on the invitation opens what it invites to"
    );
    assert_cases(
        "fleet-tree.test.ts",
        "../src/lib/fleet-tree.ts",
        &["an agent with nothing but its default ends with the invitation, which is not one more"],
    );

    // Nothing installed: the view says it in words, the control that runs the
    // detection again stays, and the group below is born open — which the
    // tested module decides, under a key of its own.
    assert!(
        fleet.contains("{#if tree.installed === 0}")
            && fleet.contains("<p class=\"none\" role=\"status\">{$t(\"fleet.none\")}</p>"),
        "with nothing installed the view says so"
    );
    let tools = fleet
        .split("<div class=\"fleetTools\">")
        .nth(1)
        .and_then(|rest| rest.split("</div>").next())
        .expect("the header of the fleet");
    assert!(
        tools.contains("onclick={() => void refresh()}")
            && tools.contains("{$t(\"fleet.refresh\")}"),
        "the detection can be run again from the header, whatever is installed"
    );
    assert!(
        read("desktop/ui/src/lib/fleet-tree.ts")
            .contains("if (node.group === \"notInstalled\") return tree.installed === 0;"),
        "the group of agents that are not installed is born open when it is all there is"
    );

    // An empty catalog is said as that, and only once the daemon has answered:
    // before, an empty list is a wait.
    assert!(
        fleet.contains("{#if $fleet.length === 0 && !answered}\n      <Skeleton")
            && fleet.contains("{:else if $fleet.length === 0}"),
        "an empty list is a wait until the catalog has answered"
    );
    let messages = read("desktop/ui/src/lib/messages.ts");
    for said in [
        "\"fleet.none\": \"Ningún agente instalado. Meltemi maneja los CLI oficiales que ya tienes.\"",
        "\"fleet.none\": \"No agent is installed. Meltemi drives the official CLIs you already have.\"",
        "\"fleet.config.invite\": \"Añade otra: la del trabajo, una personal.\"",
        "\"fleet.config.invite\": \"Add another: the one for work, a personal one.\"",
        "\"fleet.empty.title\": \"El catálogo no trae ningún agente.\"",
        "\"fleet.empty.title\": \"The catalog brings no agent.\"",
    ] {
        assert!(
            messages.contains(said),
            "the catalog no longer says: {said}"
        );
    }

    let browser = read("desktop/ui/tests/fleet-browser.mjs");
    for witness in [
        "An agent with only its default does not invite to add another",
        "The invitation is not the row that ends the agent, under its default",
        "The invitation was counted as a configuration",
        "The control of the invitation cannot be reached with Tab",
        "Enter on the invitation did not open the form",
        "With nothing installed the group was not shown open",
        "The group is not born open when it is all there is",
        "The view does not say that nothing is installed",
        "With nothing installed the detection cannot be run again",
        "An empty catalog is not said as one",
        "An empty catalog offers no way to look again",
    ] {
        assert!(
            browser.contains(witness),
            "missing browser assertion: {witness}"
        );
    }
}
