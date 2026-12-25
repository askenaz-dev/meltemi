// SPDX-License-Identifier: Apache-2.0

//! The side panel of a session (`paneles-a-un-gesto`), linked to what proves it.
//!
//! A Svelte view cannot be driven from a Rust test, and the engine that checks
//! that every scenario has a test reads `// Scenario:` markers in `.rs` files
//! only. So, as `scenarios_shell.rs` and `scenarios_mobile.rs` do, each check
//! here names its scenario and asserts three things: the wiring the scenario
//! claims is in the source, the executed unit test that holds its arithmetic
//! names the case (`desktop/ui/tests/*.test.ts`, run by CI), and the browser
//! scenario that drives the real shell carries the assertion that would fail
//! (`desktop/ui/tests/panels-browser.mjs`, run by `npm run test:panels-ui`).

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

fn detail() -> String {
    read("desktop/ui/src/lib/views/SessionDetail.svelte")
}

fn side_panel() -> String {
    read("desktop/ui/src/lib/components/SidePanel.svelte")
}

fn panel_menu() -> String {
    read("desktop/ui/src/lib/components/PanelMenu.svelte")
}

fn module() -> String {
    read("desktop/ui/src/lib/side-panel.ts")
}

/// The executed unit tests of the panel's arithmetic and memory.
fn unit() -> String {
    read("desktop/ui/tests/side-panel.test.ts")
}

/// The browser scenario that drives the real shell over a fake daemon.
fn browser() -> String {
    read("desktop/ui/tests/panels-browser.mjs")
}

/// Asserts the browser scenario carries each of these failure messages: an
/// assertion that exists is one that can fail.
#[track_caller]
fn driven(witnesses: &[&str]) {
    let browser = browser();
    for witness in witnesses {
        assert!(
            browser.contains(witness),
            "the browser scenario does not assert: {witness}"
        );
    }
}

/// Asserts the unit tests name each of these cases under its scenario.
#[track_caller]
fn executed(scenario: &str, case: &str) {
    executed_in("desktop/ui/tests/side-panel.test.ts", scenario, case);
}

/// The same, for a case that lives in another file of executed tests.
#[track_caller]
fn executed_in(file: &str, scenario: &str, case: &str) {
    assert!(
        read(file).contains(&format!("// Scenario: {scenario}\ntest(\"{case}\"")),
        "no executed case `{case}` for `{scenario}` in {file}"
    );
}

// ---- the panel ---------------------------------------------------------------

// Scenario: El panel nace cerrado
#[test]
fn the_panel_is_born_closed_and_opens_only_by_a_gesture() {
    executed(
        "El panel nace cerrado",
        "a conversation nobody opened a panel in has none",
    );
    let detail = detail();
    // What a conversation shows comes from what it remembers, and a
    // conversation that remembers nothing has no panel.
    assert!(
        detail.contains("const panel = $derived(panelOf($uiState.sidePanels, conversationId));")
            && detail.contains("{#if panel.open}"),
        "the panel is drawn only for a conversation that has one open"
    );
    assert!(
        module()
            .contains("export const CLOSED: PanelMemory = { tabs: [], front: null, open: false };"),
        "and what nobody opened is closed"
    );
    // Nothing opens it but the person: its menu, a chord, the search of the
    // log. No effect of the view opens a tab on its own.
    let opens = detail.matches("openPanelTab(panel,").count();
    assert_eq!(
        opens, 3,
        "a tab is opened from the function the gestures call, from the search and from a path \
         the person activates, and nowhere else"
    );
    driven(&[
        "A conversation opened for the first time already shows a panel",
        "The conversation does not take the whole width of the session",
        "A conversation opened for the first time shows another one's panel",
    ]);
}

// Scenario: Abrir el panel no toca el compositor
#[test]
fn the_composer_stays_under_the_conversation_with_its_question() {
    let detail = detail();
    // The composer is a child of the conversation's own column; the panel is
    // its sibling, outside it.
    let column = detail
        .split("<section aria-label={$t(\"sessions.detail.transcript\")}>")
        .nth(1)
        .expect("the conversation's column")
        .split("</section>")
        .next()
        .expect("the column closes");
    assert!(
        column.contains("class=\"composer\"") && column.contains("<PermissionAsk"),
        "the composer and the question it asks are in the conversation's column"
    );
    assert!(
        !column.contains("<SidePanel"),
        "and the panel is not: it cannot take the composer's room"
    );
    // Over the conversation it takes the conversation's room, measured, and
    // nothing of the composer's.
    assert!(
        detail.contains("const r = room.getBoundingClientRect();")
            && detail.contains("bottom: var(--over-bottom);"),
        "over the conversation the panel ends where the conversation does"
    );
    driven(&[
        "Opening the panel moved the question out of the composer",
        "The panel covers the composer and its question",
        "Over the conversation, the panel covers the composer",
        "The question left the composer when the panel went over the conversation",
        "The composer left the conversation's column",
    ]);
}

// Scenario: La conversación no baja de su mínimo
#[test]
fn the_panel_stops_growing_where_the_conversation_reaches_its_minimum() {
    executed(
        "La conversación no baja de su mínimo",
        "the panel stops growing where the conversation reaches its minimum",
    );
    let module = module();
    for bound in [
        "export const CONVERSATION_MIN_PX = 420;",
        "export const PANEL_MIN_PX = 320;",
        "export const PANEL_DEFAULT_PX = 420;",
        "export const PANEL_MAX_SHARE = 0.6;",
    ] {
        assert!(module.contains(bound), "the design's measure: {bound}");
    }
    // What is drawn is what the area admits, whatever was asked or remembered.
    let detail = detail();
    assert!(
        detail.contains("const shownWidth = $derived(clampPanelWidth(panelWidth, area));")
            && detail.contains("width={shownWidth}"),
        "the panel's width is always the clamped one"
    );
    assert!(
        side_panel().contains(
            "onWidth(clampPanelWidth(edgeFrom.width - (event.clientX - edgeFrom.x), area), false);"
        ),
        "and a drag is clamped as it moves"
    );
    // The three widths the design names are executed in the unit test.
    let unit = unit();
    for width in ["areaAt(900)", "areaAt(1280)", "areaAt(1600)"] {
        assert!(unit.contains(width), "the measures are taken at {width}");
    }
    driven(&[
        "Dragging the edge did not move it",
        "Dragging left the conversation",
        "At its widest the panel leaves the conversation",
        "The panel takes more than sixty per cent of the area",
    ]);
}

// Scenario: En una ventana estrecha se abre encima
#[test]
fn a_narrow_window_puts_the_panel_over_the_conversation_and_escape_closes_it() {
    executed(
        "En una ventana estrecha se abre encima",
        "where the two minimums do not fit, the panel sits over the conversation",
    );
    let detail = detail();
    assert!(
        detail.contains("const over = $derived(area > 0 && !fitsBeside(area));"),
        "whether the two fit is decided from the session's own area"
    );
    // A visible way back, and Escape. What it covers cannot take the focus.
    let panel = side_panel();
    assert!(
        panel.contains("{#if over}")
            && panel.contains("class=\"ghost back\" onclick={onHide}")
            && panel.contains("$t(\"panel.back\")"),
        "over the conversation the panel offers the way back to it"
    );
    let escape = detail
        .split("// Over the conversation, Escape closes the panel.")
        .nth(1)
        .expect("the Escape of the panel that covers")
        .split("/** Beside the conversation")
        .next()
        .expect("its block");
    assert!(
        escape.contains("if (!active || !panel.open || !over) return;")
            && escape.contains("event.key !== \"Escape\"")
            && escape.contains("hidePanel();"),
        "Escape closes the panel that covers the conversation"
    );
    assert!(
        escape.contains("[role=\"menu\"], dialog[open], [aria-modal=\"true\"]"),
        "and what is open on top of it closes first"
    );
    assert!(
        detail.contains("inert={panel.open && over}"),
        "the conversation under the panel takes no focus"
    );
    // The sidebar is never folded on the panel's behalf: nothing changes
    // without a gesture.
    assert!(
        !detail.contains("setNavCollapsed") && !panel.contains("setNavCollapsed"),
        "opening the panel does not fold the sidebar"
    );
    driven(&[
        "A narrow window did not put the panel over the conversation",
        "Over the conversation, the panel does not take exactly its room",
        "Over the conversation there is no visible way back to it",
        "Escape did not close the panel that covered the conversation",
        "What the panel covers can still take the focus",
        "Widening the window did not put the panel back beside the conversation",
    ]);
}

// Scenario: Cada conversación recuerda su panel
#[test]
fn each_conversation_remembers_its_panel_and_the_width_is_one_for_all() {
    executed(
        "Cada conversación recuerda su panel",
        "each conversation remembers its tabs and the one in front, the fifty most recent",
    );
    // Remembered through the surface's state, which the host keeps.
    let state = read("desktop/ui/src/lib/ui-state.ts");
    assert!(
        state.contains("sidePanelWidth: number | null;")
            && state.contains("sidePanels: StoredPanel[];"),
        "the width and the panels are part of the surface's state"
    );
    assert!(
        state.contains(
            "persist({ ...state, sidePanels: withPanel(state.sidePanels, sessionId, memory) });"
        ),
        "what a conversation has open is written when it changes"
    );
    let host = read("desktop/src/uistate.rs");
    assert!(
        host.contains("pub side_panel_width: Option<u32>,")
            && host.contains("pub side_panels: Vec<SidePanel>,")
            && host.contains("pub const REMEMBERED_PANELS: usize = 50;"),
        "and the host keeps both, bounded"
    );
    assert!(
        host.contains("// Scenario: Cada conversación recuerda su panel")
            && host
                .contains("fn the_panels_are_bounded_and_a_file_from_before_them_reads_as_none()"),
        "the host's own tests hold the round trip, the bound and the older file"
    );
    assert!(
        module().contains("export const REMEMBERED_PANELS = 50;"),
        "the surface cuts at the same fifty"
    );
    // The width is written on release, never mid-drag.
    assert!(
        detail().contains("if (settled) setSidePanelWidth(px);"),
        "the width is remembered when the gesture ends"
    );
    driven(&[
        "What the conversation has open was not remembered",
        "Coming back, the conversation did not show its panel as it was",
        "A conversation with no panel was remembered",
        "The width was not remembered",
    ]);
}

// Scenario: El borde se mueve con el teclado
#[test]
fn the_edge_of_the_panel_is_a_separator_that_answers_to_the_keyboard() {
    executed(
        "El borde se mueve con el teclado",
        "the arrows move the edge one step, and Home and End go to its ends",
    );
    let panel = side_panel();
    let edge = panel
        .split("class=\"edge\"")
        .nth(1)
        .expect("the panel has an edge")
        .split("></div>")
        .next()
        .expect("the edge's attributes");
    for attribute in [
        "role=\"separator\"",
        "tabindex=\"0\"",
        "aria-orientation=\"vertical\"",
        "aria-label={$t(\"panel.width.label\")}",
        "aria-valuenow={Math.round(width)}",
        "aria-valuemin={PANEL_MIN_PX}",
        "aria-valuemax={maxPanelWidth(area)}",
        "onpointerdown={startEdge}",
        "onkeydown={onEdgeKeys}",
    ] {
        assert!(edge.contains(attribute), "the edge declares {attribute}");
    }
    assert!(
        panel.contains("const next = stepPanelWidth(width, event.key, area);"),
        "its keys are the module's: a step, or one of its two ends"
    );
    driven(&[
        "The edge has no accessible name",
        "The edge does not declare its value",
        "The left arrow did not widen the panel one step",
        "Home did not take the panel to its minimum",
        "End did not take the panel to its maximum",
    ]);
}

#[test]
fn opening_closing_and_resizing_the_panel_animate_nothing() {
    for (name, source) in [
        ("SidePanel.svelte", side_panel()),
        ("PanelMenu.svelte", panel_menu()),
    ] {
        assert!(
            !source.contains("animation:") && !source.contains("@keyframes"),
            "{name} declares no animation"
        );
        assert!(
            source.contains("transition: none !important;"),
            "{name} says that its geometry never animates"
        );
    }
    driven(&["Opening or resizing the panel animates the layout"]);
}

// ---- the menu ----------------------------------------------------------------

// Scenario: El menú se recorre con el teclado
#[test]
fn the_menu_is_walked_with_the_arrows_and_an_entry_is_taken_with_enter() {
    let menu = panel_menu();
    assert!(
        menu.contains("aria-haspopup=\"menu\"")
            && menu.contains("aria-expanded={open}")
            && menu.contains("aria-label={$t(\"panel.open\")}"),
        "the control says what it opens and whether it is open"
    );
    assert!(
        menu.contains("role=\"menu\"") && menu.contains("role=\"menuitem\""),
        "what it opens is a menu of entries"
    );
    for key in ["\"ArrowDown\"", "\"ArrowUp\"", "\"Home\"", "\"End\""] {
        assert!(menu.contains(key), "the menu answers to {key}");
    }
    // Each entry: its name and, when it has one, its chord.
    assert!(
        menu.contains("{$t(entry.label)}")
            && menu.contains(
                "{#if entry.chordLabel}<kbd>{chordWords($t(entry.chordLabel), mac)}</kbd>{/if}"
            ),
        "an entry carries its name and its chord"
    );
    // The same control in the two places the requirement names.
    let detail = detail();
    assert!(
        detail.contains("{#if !panel.open}")
            && detail.contains("<PanelMenu entries={panelEntries}"),
        "the header offers it while the panel is closed"
    );
    assert!(
        side_panel().contains("<PanelMenu {entries} {mac} {onOpen} />"),
        "and the panel's strip offers it while the panel is open"
    );
    driven(&[
        "Opening the menu did not put the focus on its first entry",
        "Two presses of the down arrow are not on the third entry",
        "The up arrow does not wrap to the last entry",
        "Enter on the fourth entry did not open it in the panel",
        "With the panel open its strip carries the control, not the header",
    ]);
}

// Scenario: Esc devuelve el foco
#[test]
fn escape_closes_the_menu_and_gives_the_focus_back_to_its_control() {
    let menu = panel_menu();
    let escape = menu
        .split("event.key === \"Escape\"")
        .nth(1)
        .expect("the menu answers to Escape")
        .split("} else if")
        .next()
        .expect("its block");
    assert!(
        escape.contains("event.stopPropagation();") && escape.contains("close(true);"),
        "Escape ends at the menu and closes it"
    );
    assert!(
        menu.contains("if (restore) face?.focus();"),
        "closing it that way puts the focus on the control that opened it"
    );
    driven(&[
        "Escape did not close the menu",
        "Escape did not give the focus back to the control",
        "Escape on the menu left the session",
    ]);
}

// Scenario: El acorde abre y enfoca
#[test]
fn a_chord_opens_its_tab_and_gives_it_the_focus() {
    executed(
        "El acorde abre y enfoca",
        "a chord asks for its tab, with the control key or the command key",
    );
    // Read in the capture phase, so the composer — which keeps its own keys —
    // does not swallow it.
    let app = read("desktop/ui/src/App.svelte");
    assert!(
        app.contains("const panel = panelSession ? chordOf(event) : null;")
            && app.contains("askPanel(panel);"),
        "the shell reads the chord before the field that has the focus does"
    );
    assert!(
        app.contains("window.dispatchEvent(new CustomEvent(\"meltemi:panel\", { detail: what }));"),
        "and asks the session in front"
    );
    let detail = detail();
    assert!(
        detail.contains("window.addEventListener(\"meltemi:panel\", asked);")
            && detail.contains("if (!active) return;"),
        "only the conversation in front answers"
    );
    let opener = detail
        .split("async function showTab")
        .nth(1)
        .expect("a tab is opened by a function")
        .split("\n  function ")
        .next()
        .expect("its body");
    assert!(
        opener.contains("setPanel(openPanelTab(panel, tab));")
            && opener.contains(".focus({ preventScroll: true });"),
        "opening a tab puts the focus in it"
    );
    // The same list, with the same chords, in the "View" menu and the palette.
    let bar = read("desktop/ui/src/lib/components/DesktopMenu.svelte");
    assert!(
        bar.contains("...offeredEntries().map((entry): Item => [")
            && bar.contains("[\"panel:toggle\", \"panel.toggle\","),
        "the View menu lists what the panel can show, and showing or hiding it"
    );
    let palette = read("desktop/ui/src/lib/components/Palette.svelte");
    assert!(
        palette.contains("for (const entry of offeredEntries()) {")
            && palette.contains("kind: \"panel\""),
        "and so does the palette"
    );
    driven(&[
        "The chord of the changes did not open them with the focus",
        "The chord did not open the log with the focus in it",
        "Opening an entry did not give the focus to its tab",
        "The chord did not hide the panel",
        "The chord did not show the panel with its tabs",
    ]);
}

// Scenario: El mismo acorde vuelve a escribir
#[test]
fn the_same_chord_gives_the_focus_back_to_the_composer_and_closes_nothing() {
    let detail = detail();
    let opener = detail
        .split("async function showTab")
        .nth(1)
        .expect("a tab is opened by a function")
        .split("\n  function ")
        .next()
        .expect("its body");
    let back = opener
        .split("setPanel(openPanelTab(panel, tab));")
        .next()
        .expect("what comes before opening");
    assert!(
        back.contains(
            "panel.open && panel.front === tab && body?.contains(document.activeElement)"
        ) && back.contains("focusWriting();")
            && back.contains("return;"),
        "asked for with the focus already in it, the focus goes back to writing"
    );
    assert!(
        !back.contains("closePanelTab") && !back.contains("open: false"),
        "and the tab is not closed: closing is its own gesture"
    );
    // Closing is the X of the tab, or Delete on it.
    let panel = side_panel();
    assert!(
        panel.contains("if (event.key === \"Delete\") {")
            && panel.contains("onclick={() => onCloseTab(id)}"),
        "a tab is closed by its X or by Delete on it"
    );
    driven(&[
        "The chord of the changes did not give the focus back to the composer",
        "The chord of the changes closed its tab",
        "The same chord did not give the focus back to the composer",
        "The same chord closed the tab",
    ]);
}

// Scenario: Lo que no existe no se ofrece
#[test]
fn an_entry_whose_capability_is_absent_is_not_drawn() {
    executed(
        "Lo que no existe no se ofrece",
        "the menu draws only what this installation can show, in the design's order",
    );
    let module = module();
    // The terminal and the side chat have their place in the design's list.
    // The terminal arrived with its change (terminal-en-el-panel); the side
    // chat arrives with its own.
    assert!(
        module.contains("{ id: \"terminal\", icon: \"editor\", label: \"panel.tab.terminal\"")
            && module.contains("{ id: \"chat\", icon: \"sessions\", label: \"panel.tab.chat\""),
        "the two entries of other changes keep their place in the list"
    );
    let offered = module
        .split("export const PANEL_TABS: readonly PanelTab[] = [")
        .nth(1)
        .expect("what this installation can show")
        .split("];")
        .next()
        .expect("the list closes");
    assert!(
        offered.contains("...TERMINAL_TABS") && !offered.contains("chat"),
        "this installation has the terminal and not the side chat: {offered}"
    );
    assert!(
        module.contains("if (!capabilities.includes(entry.id)) continue;"),
        "the menu draws by capability"
    );
    driven(&["The menu offers what this installation does not have"]);
}

// Scenario: Un dígito no cambia de vista desde el panel
#[test]
fn a_single_key_of_the_shell_does_not_act_inside_the_panel() {
    let app = read("desktop/ui/src/App.svelte");
    let keys = app
        .split("function onKeydown(event: KeyboardEvent) {")
        .nth(1)
        .expect("the shell's keys")
        .split("\n  }\n")
        .next()
        .expect("their body");
    let guard = keys
        .find("event.target.closest(\"[data-side-panel]\")")
        .expect("the shell asks whether the key was pressed inside the panel");
    let digits = keys
        .find("if (event.key >= \"1\" && event.key <= \"5\") {")
        .expect("the digits that change the view");
    assert!(
        guard < digits,
        "the panel is asked about before any single key acts"
    );
    assert!(
        side_panel().contains("data-side-panel={host}"),
        "and the panel says that it is one"
    );
    driven(&["A single key inside the panel changed the view of the shell"]);
}

// ---- the log beside the conversation -----------------------------------------

// Scenario: El registro acompaña a la conversación
#[test]
fn the_log_is_read_beside_the_conversation_and_no_switch_replaces_one_with_the_other() {
    let detail = detail();
    // The transcript always reads the conversation; the log is a tab.
    let transcript = detail
        .split("class=\"transcript\"")
        .nth(1)
        .expect("the conversation")
        .split("<!-- The persistent composer")
        .next()
        .expect("up to the composer");
    assert!(
        transcript.contains("{#each conversation as item, at (item.id)}")
            && !transcript.contains("{#each lines as line"),
        "the conversation's column reads the conversation and nothing else"
    );
    let log = detail
        .split("{#snippet logTab()}")
        .nth(1)
        .expect("the log tab")
        .split("{/snippet}")
        .next()
        .expect("the snippet closes");
    assert!(
        log.contains("{#each lines as line (line.id)}") && log.contains("conv.events"),
        "the log tab reads the whole log, and counts it"
    );
    // The header carries no switch between the two.
    let header = detail
        .split("<header>")
        .nth(1)
        .expect("the header")
        .split("</header>")
        .next()
        .expect("the header closes");
    assert!(
        !header.contains("aria-pressed") && !header.contains("conv.reading"),
        "the header has no control that replaces a reading with the other"
    );
    driven(&[
        "The log tab does not show the session's events",
        "The log does not count what was received",
        "The conversation was replaced by the log instead of being read beside it",
        "The header still carries a switch that replaces one reading with the other",
    ]);
}

// ---- the files beside the conversation ---------------------------------------

fn panel_files() -> String {
    read("desktop/ui/src/lib/components/PanelFiles.svelte")
}

// Scenario: Un archivo se lee sin salir de la conversación
#[test]
fn a_file_is_read_in_the_panel_with_what_the_editor_already_uses() {
    let files = panel_files();
    // The Editor's own data layer, and nothing of its own.
    assert!(
        files.contains("} from \"../editor/files\";")
            && files.contains("await loadTree(root)")
            && files.contains("await readFile(root, path)")
            && files.contains("await searchProject(root, query)")
            && files.contains("await openWith(root, file.path, file.line ?? undefined)"),
        "the tree, the read, the search and the way out are the Editor's"
    );
    assert!(
        !files.contains("invoke(") && !files.contains("request("),
        "the tab reaches neither the host nor the daemon by itself"
    );
    // It only reads: nothing in it saves, and the lines are text.
    assert!(
        !files.contains("saveFile") && !files.contains("apply-edit"),
        "nothing in the tab writes a file"
    );
    let reader = files
        .split("<div class=\"reader\">")
        .nth(1)
        .expect("the reader")
        .split("{:else}")
        .next()
        .expect("up to the hint");
    assert!(
        !reader.contains("<textarea") && !reader.contains("contenteditable"),
        "the reader has nothing to write in"
    );
    assert!(
        reader.contains("$t(\"panel.files.openEditor\")")
            && reader.contains("$t(\"editor.openWith\")"),
        "and it leads to the Editor and to the person's own editor"
    );
    // Nothing is read before the tab is in front.
    assert!(
        files
            .contains("if (!shown || $conn.state !== \"connected\" || loadedFor === root) return;"),
        "the tree is asked for when the tab is looked at"
    );
    let detail = detail();
    assert!(
        detail.contains("{:else if id === \"files\" && projectRoot}")
            && detail.contains("<PanelFiles"),
        "the session draws it as a tab of its panel"
    );
    driven(&[
        "The files tab does not show the project's tree",
        "The tree is not the one the Editor draws",
        "Choosing a file did not show its content in the panel",
        "Reading a file took the conversation out of view",
        "The reader of the panel can be written in",
        "The file was not read through the host's contained read",
        "The search did not list its hit with file and line",
        "A hit did not open the file on its line",
        "The reader did not offer the person's own editor",
        "The reader did not lead to the Editor",
    ]);
}

// Scenario: Una ruta de la conversación se abre en el panel
#[test]
fn a_path_in_a_tool_row_opens_in_the_files_tab() {
    executed(
        "Una ruta de la conversación se abre en el panel",
        "a path an agent named is a file of the project only when it is inside it",
    );
    // The fold keeps where a call acts, as the agent said it.
    let fold = read("desktop/ui/src/lib/conversation.ts");
    assert!(
        fold.contains("const path = str(record(locations[0]).path);")
            && fold.contains("if (part.path) known.part.path = part.path;"),
        "a tool call keeps the file it names, through its updates"
    );
    assert!(
        read("desktop/ui/tests/conversation.test.ts")
            .contains("test(\"Una llamada a herramienta conserva el archivo sobre el que actúa\""),
        "and an executed case holds it"
    );
    let detail = detail();
    assert!(
        detail.contains("{@const file = part.path ? projectFile(part.path, projectRoot) : null}"),
        "the row offers the path only when it is a file of the project"
    );
    assert!(
        detail.contains("onclick={() => openInFiles(file)}"),
        "activating it opens the file in the panel"
    );
    let opener = detail
        .split("function openInFiles")
        .nth(1)
        .expect("the function that follows a path")
        .split("\n  }")
        .next()
        .expect("its body");
    assert!(
        opener.contains("fileAsked = {")
            && opener.contains("setPanel(openPanelTab(panel, \"files\"));"),
        "it brings the files tab to the front and tells it which file"
    );
    driven(&[
        "A tool's file is not a control in its row",
        "A file outside the project is offered as one to open",
        "Activating a path in a tool row did not open the file in the files tab",
        "The path was not read as a file of the project",
        "Following a path left the conversation",
    ]);
}

// ---- what the session changed --------------------------------------------------

const CHANGES_UNIT: &str = "desktop/ui/tests/session-changes.test.ts";

fn panel_changes() -> String {
    read("desktop/ui/src/lib/components/PanelChanges.svelte")
}

// Scenario: La lista dice qué cambió y cuánto
#[test]
fn the_changes_tab_lists_each_file_with_its_kind_and_its_lines() {
    executed_in(
        CHANGES_UNIT,
        "La lista dice qué cambió y cuánto",
        "each kind of change has a sign and a word, and uncounted lines are never zero",
    );
    let tab = panel_changes();
    // The list is the daemon's answer, asked by contract, and nothing the
    // surface works out by itself.
    assert!(
        tab.contains("await request<SessionChanges>(\"session/changes\", {")
            && !tab.contains("invoke("),
        "the list comes from session/changes"
    );
    // Each line: a sign, the path, the word of its kind, and its lines.
    let row = tab
        .split("class=\"file\"")
        .nth(1)
        .expect("a line of the list")
        .split("</button>")
        .next()
        .expect("the line closes");
    for part in [
        "<span class=\"sign\" aria-hidden=\"true\">{kindSign(entry.kind)}</span>",
        "<span class=\"path\"><bdi>{entry.path}</bdi></span>",
        "<span class=\"word\">{$t(kindWord(entry.kind))}</span>",
        "<span class=\"plus\">+{counts.added}</span>",
        "<span class=\"minus\">−{counts.removed}</span>",
        "{$t(\"panel.changes.binary\")}",
        "{$t(\"panel.changes.uncounted\")}",
    ] {
        assert!(row.contains(part), "a line of the list carries {part}");
    }
    // Since when it compares, and that it includes the person's own changes.
    assert!(
        tab.contains("sinceWords(changes.point, $t, $locale)")
            && read("desktop/ui/src/lib/session-changes.ts")
                .contains("say(\"panel.changes.sinceTime\", {")
            && tab.contains("<p class=\"note\">{$t(\"panel.changes.note\")}</p>"),
        "the tab says since when it compares and what that includes"
    );
    // It stages and commits nothing: there is no such control to find.
    assert!(
        !tab.contains("worktree/") && !tab.contains("checkpoint/"),
        "the tab only reads"
    );
    driven(&[
        "The changes tab does not list the files that changed",
        "The list is not the daemon's answer for this session",
        "A modified file does not say its kind in a sign and a word, and its lines",
        "An added file does not say its kind in a sign and a word, and its lines",
        "A binary file is shown with lines nobody counted",
        "The head does not say how many files, how many lines and since when",
        "The tab does not say that it includes what the person changed",
        "The changes were asked for before anybody looked at them",
    ]);
}

// Scenario: Elegir un archivo muestra su diff
#[test]
fn choosing_a_file_shows_its_diff_in_the_panel() {
    executed_in(
        CHANGES_UNIT,
        "Elegir un archivo muestra su diff",
        "the pane of a file shows its diff, or says why there is none",
    );
    let tab = panel_changes();
    assert!(
        tab.contains("await request<SessionDiff>(\"session/diff\", {")
            && tab.contains("onclick={() => void read(entry.path)}"),
        "choosing a line asks for that file's diff"
    );
    // The same grammar every other diff of the surface is read with.
    assert!(
        tab.contains("import { fileSections, hunksOf } from \"../diff\";"),
        "the diff is read with the shared grammar"
    );
    // A diff over the bound, a binary file and a withheld one say so in words.
    for sentence in [
        "panel.changes.diff.cut",
        "panel.changes.diff.binary",
        "panel.changes.diff.secret",
        "panel.changes.diff.none",
        "panel.changes.diff.same",
    ] {
        assert!(tab.contains(sentence), "the pane can say {sentence}");
    }
    // From a file: the person's editor, the composer, the clipboard.
    assert!(
        tab.contains("await openWith(changes.tree, entry.path)")
            && tab.contains("onclick={() => onMention(file.path)}")
            && tab.contains("await navigator.clipboard.writeText(entry.path)"),
        "a file can be opened outside, mentioned and copied"
    );
    driven(&[
        "Choosing a file did not show its diff",
        "The diff on screen is not the file's",
        "The diff does not tell its added lines from its removed ones",
        "The list does not say whose diff is on screen",
        "Reading a diff left the session",
        "A diff over the bound does not say so in words",
        "A binary file does not say why it has no diff",
        "A withheld file does not say why it has no diff",
        "Copying did not put the file's path on the clipboard",
        "The file was not handed to the person's editor",
        "A file that was deleted is offered to an editor",
    ]);
}

// Scenario: Una escritura nueva aparece sola
#[test]
fn a_file_the_agent_finished_writing_appears_without_a_refresh() {
    executed_in(
        CHANGES_UNIT,
        "Una escritura nueva aparece sola",
        "the list is out of date each time a tool that changes files ends",
    );
    // The session counts the tools that changed files and ended, and the tab
    // asks again whenever that count grows while it is in front.
    let detail = detail();
    assert!(
        detail.contains(
            "editsEnded(events.map((line) => ({ type: line.kind, payload: line.payload })))"
        ) && detail.contains("{edits}"),
        "the session tells the tab how many writes have ended"
    );
    let tab = panel_changes();
    let again = tab
        .split("let answered = \"\";")
        .nth(1)
        .expect("the effect that asks")
        .split("});")
        .next()
        .expect("its body");
    assert!(
        again.contains("if (!shown || $conn.state !== \"connected\") return;")
            && again.contains("const wanted = `${asked}:${edits}`;")
            && again.contains("void untrack(load);"),
        "a tab in front asks again when a write has ended, and a hidden one does not"
    );
    // It never watches the disk and never polls.
    assert!(
        !tab.contains("setInterval") && !tab.contains("setTimeout"),
        "the tab has no clock of its own"
    );
    // On demand too.
    assert!(
        tab.contains("aria-label={$t(\"common.refresh\")}")
            && tab.contains("onclick={() => void load()}"),
        "and the person can ask"
    );
    driven(&[
        "The list was asked for again before the tool had ended",
        "A file the agent finished writing did not appear without a refresh",
        "A tool that only read made the list be asked for again",
        "The refresh control did not ask again",
    ]);
}

// Scenario: Sin punto de restauración se dice
#[test]
fn with_no_restore_point_the_desktop_lists_what_the_log_names_and_says_why() {
    executed_in(
        CHANGES_UNIT,
        "Sin punto de restauración se dice",
        "each reason for having no restore point has its own words",
    );
    let tab = panel_changes();
    let said = tab
        .split("<!-- No restore point: there is no diff, and the tab says why. -->")
        .nth(1)
        .expect("what the tab says with no restore point")
        .split("</p>")
        .next()
        .expect("the sentence closes");
    assert!(
        said.contains("$t(\"panel.changes.noPoint\", { why: $t(whyNoPoint(changes.noPoint)) })")
            && said.contains("$t(\"panel.changes.noPoint.listed\")")
            && said.contains("$t(\"panel.changes.noPoint.none\")"),
        "it says that there is no point, why, and where its list comes from"
    );
    // The five reasons of the contract, each with a sentence in both languages.
    let catalog = read("desktop/ui/src/lib/messages.ts");
    for reason in [
        "not_a_git_repo",
        "no_history",
        "not_taken",
        "gone",
        "tree_gone",
    ] {
        assert_eq!(
            catalog
                .matches(&format!("\"panel.changes.why.{reason}\":"))
                .count(),
            2,
            "the reason {reason} is said in Spanish and in English"
        );
    }
    // It does not claim to compare: the note about the folder is the other branch.
    assert!(
        tab.contains("{#if changes.point}\n      <p class=\"note\">{$t(\"panel.changes.note\")}</p>\n    {:else}"),
        "with no point the tab does not say it compares the folder"
    );
    driven(&[
        "With no restore point the files the agent touched are not listed",
        "With no restore point the tab does not say that there is no diff and why",
        "The tab does not say where its list comes from",
        "With no restore point the tab claims to compare the folder",
        "A touched file claims lines nobody counted",
        "A touched file does not say why it has no diff",
        "A file with no restore point shows a diff",
    ]);
}

// Scenario: Mencionar lleva la ruta al compositor
#[test]
fn mentioning_a_file_leaves_its_path_in_the_composer_and_sends_nothing() {
    executed_in(
        CHANGES_UNIT,
        "Mencionar lleva la ruta al compositor",
        "a mention adds the path to what is being written, and nothing else",
    );
    let detail = detail();
    let mention = detail
        .split("async function mention(path: string) {")
        .nth(1)
        .expect("the session's mention")
        .split("\n  }")
        .next()
        .expect("its body");
    assert!(
        mention.contains("draft = mentioned(draft, path);") && mention.contains("field.focus();"),
        "the path is added to the draft and the focus goes to the composer"
    );
    assert!(
        !mention.contains("request(") && !mention.contains("send("),
        "and nothing is sent"
    );
    driven(&[
        "Mentioning a file did not leave its path in the composer",
        "Mentioning a file sent something",
    ]);
}

#[test]
fn a_conversation_with_several_stretches_is_compared_from_any_of_them() {
    // No scenario names it: design D3, "Varios tramos".
    let unit = read(CHANGES_UNIT);
    assert!(
        unit.contains(
            "test(\"the stretches of a conversation are the sessions that took a restore point\""
        ),
        "an executed case walks the conversation back"
    );
    let tab = panel_changes();
    assert!(
        tab.contains("{#if stretches.length > 1}") && tab.contains("$t(\"panel.changes.from\")"),
        "the selector is drawn only when there is something to choose"
    );
    assert!(
        tab.contains("const asked = $derived(from ?? sessionId);")
            && tab.matches("sessionId: asked,").count() == 2,
        "the list and the diff are asked from the stretch chosen"
    );
    // Nothing is read for a conversation that continues none, nor before the
    // tab is looked at.
    assert!(
        tab.contains("if (!shown || !continues || !root || walked === sessionId) return;"),
        "a conversation with one stretch is not walked"
    );
    assert!(
        detail().contains("{continues}"),
        "the session says what it continues"
    );
    driven(&[
        "A conversation with one stretch offers to choose among several",
        "A conversation with two stretches does not offer to compare from either",
        "The comparison does not start from the latest stretch",
        "Choosing the earlier stretch did not compare from its restore point",
        "The diff was not asked from the stretch chosen",
    ]);
}

// ---- what runs besides the turn -------------------------------------------------

const TASKS_UNIT: &str = "desktop/ui/tests/session-tasks.test.ts";

fn panel_tasks() -> String {
    read("desktop/ui/src/lib/components/PanelTasks.svelte")
}

fn lead_panel() -> String {
    read("desktop/ui/src/lib/components/LeadPanel.svelte")
}

// Scenario: Los trabajadores se ven en Tareas
#[test]
fn the_workers_of_a_coordinator_are_listed_in_the_tasks_tab() {
    executed_in(
        TASKS_UNIT,
        "Los trabajadores se ven en Tareas",
        "a worker says its state in a glyph and a word, and its branch is its worktree's",
    );
    // The team is the coordinator's own account, followed by the session and
    // handed to the tab; the tab asks only for the worktrees, to name a branch.
    assert!(
        read("desktop/ui/src/lib/lead-status.ts")
            .contains("await request<LeadStatus>(\"lead/status\", scope)"),
        "the team is asked for by contract"
    );
    let detail = detail();
    assert!(
        detail.contains("return followLead({ sessionId, projectRoot: root }, (status) => {")
            && detail.contains("{:else if id === \"tasks\"}")
            && detail.contains("<PanelTasks"),
        "the session follows its team and draws it as a tab of its panel"
    );
    let tab = panel_tasks();
    assert!(
        tab.contains("<LeadPanel {sessionId} {projectRoot} {lead} {lanes} {onOpenSession} />")
            && tab.contains(
                "request<{ worktrees: Lane[] }>(\"worktree/list\", { projectRoot: root })"
            ),
        "the tab lists the team, with the project's worktrees"
    );
    // Each worker: its state in a glyph and a word, its agent and its branch,
    // and opening and stopping.
    let team = lead_panel();
    let row = team
        .split("<li class=\"worker\"")
        .nth(1)
        .expect("a worker is a line")
        .split("</li>")
        .next()
        .expect("the line closes");
    for part in [
        "<span class=\"glyph\" aria-hidden=\"true\">{workerGlyph(state)}</span>",
        "<span class=\"state\">{word ? $t(word) : state}</span>",
        "?.displayName ?? worker.agent}</span>",
        "{#if branch}<code class=\"branch\" title={worker.worktree}>{branch}</code>{/if}",
        "}}>{$t(\"lead.openWorker\")}</button>",
        "{#if stoppable(worker)}",
        "onclick={() => void stopWorker(worker)}>{$t(\"panel.tasks.stopWorker\")}</button>",
    ] {
        assert!(row.contains(part), "a worker's line carries {part}");
    }
    // Stopping a worker cancels its own session's turn, and nobody else's.
    assert!(
        team.contains(
            "await invoke(\"daemon_notify\", { method: \"session/cancel\", params: { sessionId: worker.sessionId } });"
        ),
        "a worker is stopped as any turn is"
    );
    // The participants of a work with several agents, and what waits.
    assert!(
        tab.contains("<ul class=\"participants\">")
            && tab.contains("<StatusBadge state={shownState(member)} />")
            && tab.contains("<ol class=\"queue\">"),
        "the tab also lists the participants and the queue"
    );
    assert!(
        tab.contains("<p class=\"empty\">{$t(\"panel.tasks.empty\")}</p>"),
        "and says so when nothing else is running"
    );
    driven(&[
        "The workers a coordinator launched are not in Tasks",
        "A worker does not say its state in a glyph and a word, its agent and its branch",
        "A waiting worker does not say so",
        "The branch of a worker is not the one of its worktree",
        "A worker that is not running is offered to stop",
        "Stopping a worker did not cancel its own session's turn",
        "Stopping a worker stopped the coordinator",
        "A message that waits for the turn is not in Tasks",
        "A message that was sent is still counted as waiting",
        "The participants of a work with several agents are not in Tasks",
        "The tab does not say which participant is the one on screen",
        "An empty tasks tab does not say that nothing else is running",
    ]);
}

// Scenario: La conversación empieza bajo la cabecera
#[test]
fn nothing_sits_between_the_header_and_the_conversation() {
    let detail = detail();
    // The team is not drawn in the conversation's column any more.
    let column = detail
        .split("<section aria-label={$t(\"sessions.detail.transcript\")}>")
        .nth(1)
        .expect("the conversation's column")
        .split("</section>")
        .next()
        .expect("the column closes");
    assert!(
        !column.contains("<LeadPanel") && !detail.contains("import LeadPanel"),
        "the coordinator's team is not a strip over the conversation"
    );
    // After the header comes the conversation; only the word that the session
    // is gone may stand between them.
    let after = column
        .split("</header>")
        .nth(1)
        .expect("what follows the header");
    let next = after.trim_start();
    assert!(
        next.starts_with("{#if gone}"),
        "what follows the header is the conversation, or the word that it is gone: {}",
        &next[..next.len().min(80)]
    );
    // The team's own component no longer bounds its height as a strip did.
    assert!(
        !lead_panel().contains("max-height: 35vh"),
        "the team is read in a tab, not in a strip with a height of its own"
    );
    driven(&[
        "Something sits between the header and the conversation",
        "The coordinator's team takes room in the conversation's column",
    ]);
}

// Scenario: La cuenta lleva a la pestaña
#[test]
fn the_count_in_the_header_opens_the_panel_on_tasks() {
    executed_in(
        TASKS_UNIT,
        "La cuenta lleva a la pestaña",
        "the header counts what runs besides the turn, and nothing that has ended",
    );
    let detail = detail();
    let header = detail
        .split("<header>")
        .nth(1)
        .expect("the header")
        .split("</header>")
        .next()
        .expect("the header closes");
    assert!(
        header.contains("{#if tasks > 0}")
            && header.contains("onclick={() => void showTab(\"tasks\")}")
            && header.contains("$t(\"panel.tasks.count.many\", { n: tasks })"),
        "the header shows the count, and activating it opens Tasks"
    );
    assert!(
        detail.contains("workers: (lead?.workers ?? []).filter(workerRuns).length,")
            && detail.contains("queued: queued.length,"),
        "it counts the workers that run, the other participants alive and what waits"
    );
    driven(&[
        "A session with nothing running besides its turn shows a count",
        "The header does not count what runs besides the turn",
        "Activating the count did not open the panel on Tasks",
        "A finished team is still counted as running",
        "The other participant of the work is not counted in the header",
    ]);
}

#[test]
fn the_header_of_the_session_is_one_row_and_the_rest_is_the_session_tab() {
    // Design D7. The living scenario "La cabecera cabe en una fila" is held by
    // `scenarios_shell.rs`; this holds what left the header and where it went.
    let detail = detail();
    let header = detail
        .split("<header>")
        .nth(1)
        .expect("the header")
        .split("</header>")
        .next()
        .expect("the header closes");
    assert_eq!(
        header.matches("<div class=\"row\">").count(),
        1,
        "the header has one row"
    );
    for gone in [
        "class=\"participants\"",
        "<select",
        "<details",
        "<ForgeSession",
        "work.add",
        "work.variant",
    ] {
        assert!(
            !header.contains(gone),
            "the header no longer carries `{gone}`"
        );
    }
    // Who it is and how it stands, and to the right the search, the count of
    // tasks and the way into the panel.
    for kept in [
        "<Avatar",
        "<span class=\"title\">{workTitle}</span>",
        "<StatusBadge state={shownState(session)} />",
        "aria-label={$t(\"transcript.search\")}",
        "class=\"ghost tasks\"",
        "<PanelMenu entries={panelEntries}",
    ] {
        assert!(header.contains(kept), "the header keeps `{kept}`");
    }
    // What left is the Session tab: adding an agent, a variant, the Forge
    // profile and the session's details.
    let tab = detail
        .split("{#snippet sessionTab()}")
        .nth(1)
        .expect("the session tab")
        .split("{/snippet}")
        .next()
        .expect("the snippet closes");
    for moved in [
        "onclick={() => void addParticipant(false)}",
        "onclick={() => void addParticipant(true)}",
        "<ForgeSession {sessionId} projectRoot={session.projectRoot} {latestPreview} bind:installation />",
        "<dd>{session.projectRoot}</dd>",
        "<dd><code>{sessionId}</code></dd>",
    ] {
        assert!(tab.contains(moved), "the session tab holds `{moved}`");
    }
    assert!(
        detail.contains("{:else if id === \"session\"}\n          {@render sessionTab()}"),
        "and the panel draws it"
    );
    // Measured on the real shell: closed, with the count, at the conversation's
    // minimum beside the widest panel, and in the narrowest window.
    driven(&[
        ": the header carries a second row",
        ": a piece of the header is pushed out of it",
        ": a piece of the header went to a second row",
        ": the header lost who the session is, how it stands or its search",
        "oneRow(\"with the panel closed\");",
        "oneRow(\"with the count of tasks\");",
        "oneRow(\"at the conversation's minimum width\");",
        "oneRow(\"in the narrowest window\");",
        "At the minimum width the header lost the count of tasks",
        "The header still offers what moved to the Session tab",
        "The Session tab does not offer to add an agent",
        "The Session tab does not say the session's folder, its agent and its id",
    ]);
}

#[test]
fn the_panel_has_a_browser_scenario_of_its_own() {
    // Task 5.1. The scenario drives the real shell over a fake daemon; it is
    // run by hand (`npm run test:panels-ui`), like the other browser scenarios.
    let package = read("desktop/ui/package.json");
    assert!(
        package.contains("\"test:panels-ui\": \"node scripts/forge-browser-smoke.mjs panels\""),
        "the scenario has its own script"
    );
    assert!(
        read("desktop/ui/scripts/forge-browser-smoke.mjs").contains("\n  panels: \"Passed "),
        "and the harness knows it"
    );
    let browser = browser();
    assert!(
        browser
            .contains("document.getElementById(\"result\").textContent = \"PANELS-BROWSER-PASS\";"),
        "it says when every step held"
    );
    // Each tab that has a chord is opened by it.
    for chord in [
        "chord(\"D\", { shiftKey: true });",
        "chord(\"F\", { shiftKey: true });",
        "chord(\"L\", { shiftKey: true });",
        "chord(\"b\", { altKey: true });",
    ] {
        assert!(browser.contains(chord), "the scenario presses {chord}");
    }
    // The window is narrowed until the panel sits over the conversation, and
    // widened back, at the three widths the design names.
    for width in ["narrow(900);", "narrow(1600);", "narrow(0);"] {
        assert!(browser.contains(width), "the scenario goes through {width}");
    }
    // A notice keeps its corner with the panel open.
    driven(&[
        "A notice sits over the composer with the panel open",
        "A notice is drawn under the session's panel",
        "A notice pushed the panel out of its place",
        "At 1600 px the panel does not stop at sixty per cent of the area",
        "Back at 1280 px the panel kept a width that leaves the conversation under its minimum",
    ]);
}
