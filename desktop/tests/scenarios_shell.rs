// SPDX-License-Identifier: Apache-2.0

//! Verification of the desktop-shell scenarios of `gui-tauri-paridad` and
//! `gui-clase-mundial`.
//!
//! A Svelte view cannot be driven from a Rust test, so — following the
//! convention `surface.rs` already established for this surface — each check
//! reads the source and asserts the specific wiring its scenario claims: a
//! symbol, a string, a store call, an attribute. Where the frontend has an
//! executed unit test for the behaviour (`desktop/ui/tests/*.test.ts`, run by
//! CI), the check also asserts that the case is named there, so the link is to
//! something that runs and not merely to something that exists.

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

fn app() -> String {
    read("desktop/ui/src/App.svelte")
}

/// The markup of the routed view region, i.e. what a view can influence.
fn main_region(app: &str) -> &str {
    let start = app.find("<main>").expect("the shell has a main region");
    let end = app.find("</main>").expect("main closes");
    &app[start..end]
}

// ---- shell architecture ------------------------------------------------------

// Scenario: Tres zonas presentes
// Scenario: Aterrizaje con daemon y sesiones
#[test]
fn the_shell_has_three_zones_and_lands_on_the_composer() {
    let app = app();
    // Sidebar, top bar and status bar are mounted once, OUTSIDE the routed view,
    // so no view can remove or displace them.
    for component in ["<Sidebar", "<TopBar", "<StatusBar"] {
        assert_eq!(
            app.matches(component).count(),
            1,
            "{component} is mounted exactly once"
        );
        assert!(
            !main_region(&app).contains(component),
            "{component} must live outside the routed view"
        );
    }
    // The type goes on the rune's generic, not on the binding: with
    // `let view: ViewId = $state("home")` the checker narrows `view` to the
    // literal "home" and calls every later comparison against another view
    // impossible. The landing value is what this scenario pins.
    assert!(
        app.contains("let view = $state<ViewId>(\"home\")"),
        "a first run lands on the conversational composer"
    );
    // And the composer is remembered like any other view, so restoring the last
    // view on open keeps holding rather than being excepted for the landing.
    assert!(
        app.contains("[\"home\", ...KEYED_VIEWS,"),
        "the composer is restorable, not a view the shell forgets"
    );
    // The chrome carries the three signals the scenario names.
    let status = read("desktop/ui/src/lib/components/StatusBar.svelte");
    assert!(
        status.contains("$conn.state === \"connected\"") && status.contains("conn.unreachable"),
        "the status bar states the daemon's connection either way"
    );
    let top = read("desktop/ui/src/lib/components/TopBar.svelte");
    assert!(
        top.contains("$pending.length") && top.contains("permissions.waitingWord"),
        "the top bar carries the permission counter with its word"
    );
    let sidebar = read("desktop/ui/src/lib/components/Sidebar.svelte");
    assert!(
        sidebar.contains("nav.noProject") && sidebar.contains("$activeProject"),
        "the sidebar names the project scope, or says there is none"
    );
}

#[test]
fn the_chrome_seeds_the_project_registry_on_connect() {
    // The sidebar tree groups sessions under the KNOWN projects, so the registry
    // must be fetched as part of connecting. Without it every session becomes its
    // own inferred node and a worktree session reads as a separate project.
    let app = app();
    let seed = app
        .split("const seed = conn.subscribe")
        .nth(1)
        .expect("the shell seeds state on connect")
        // The closing brace of the subscribe, at its own indentation: `});`
        // alone also matches the `.catch(() => {});` inside the block.
        .split(
            "
    });",
        )
        .next()
        .expect("seed body");
    for fetch in ["refreshPending()", "refreshProjects()", "refreshSessions()"] {
        assert!(seed.contains(fetch), "connecting must seed {fetch}: {seed}");
    }
}

// Scenario: Contadores vivos en el sidebar
#[test]
fn the_sidebar_counters_come_from_live_state() {
    let sidebar = read("desktop/ui/src/lib/components/Sidebar.svelte");
    let counter = sidebar
        .split("function counterFor")
        .nth(1)
        .expect("the sidebar computes its counters");
    let body = counter.split("\n  }").next().expect("body");
    assert!(
        body.contains("liveSessions") && body.contains("$pending.length"),
        "sessions and pending permissions feed their own counters: {body}"
    );
    // "Live" is a state of the session, not a guess — and it stopped being a
    // list the sidebar keeps privately. It asks the one place that answers the
    // question, whose `Record` over the contract's union is what makes adding a
    // state a compile error instead of a silent miscount (sesion-que-espera).
    assert!(
        sidebar.contains("isLive(session.state)"),
        "the sidebar reads liveness from the shared predicate"
    );
    let shared = read("desktop/ui/src/lib/session-state.ts");
    assert!(
        shared.contains("Record<SessionState, boolean>")
            && shared.contains("waiting_permission: true")
            && shared.contains("ended: false"),
        "and that predicate is exhaustive over the contract's states: {shared}"
    );
    // A permission counter is a warning; a session counter is not.
    assert!(
        body.contains("warn: true") && body.contains("warn: false"),
        "the two counters are distinguishable beyond their number"
    );
}

// Scenario: La barra de estado dice la verdad de conexión
#[test]
fn the_status_bar_tells_the_truth_about_the_connection() {
    let status = read("desktop/ui/src/lib/components/StatusBar.svelte");
    for state in ["connected", "connecting", "unreachable"] {
        assert!(
            status.contains(state),
            "the status bar has a rendering for `{state}`"
        );
    }
    assert!(
        status.contains("$conn.endpoint"),
        "it names the endpoint, so a wrong socket is diagnosable"
    );
    // Symbol plus word, never colour alone.
    assert!(
        status.contains("aria-hidden=\"true\"") && status.contains("$t("),
        "the state is a glyph and a localized word"
    );
}

// ---- density and depth -------------------------------------------------------

// Scenario: Fila con jerarquía y selección visible
// Scenario: Categorías como pills
#[test]
fn rows_have_hierarchy_and_categories_render_as_pills() {
    let css = read("desktop/ui/src/app.css");
    let cell = css
        .split("table.dense td {")
        .nth(1)
        .expect("dense cells")
        .split('}')
        .next()
        .expect("body");
    assert!(
        cell.contains("height: var(--row-h)") && cell.contains("var(--cell-pad)"),
        "the dense row is 32/8 by token: {cell}"
    );
    // Selection is visible without relying on colour: a left border marks it.
    assert!(
        css.contains("table.dense tbody tr") && css.contains("border-left"),
        "a row's selection is a shape, not only a tint"
    );
    let pill = css
        .split(".pill {")
        .nth(1)
        .expect(".pill")
        .split('}')
        .next()
        .expect("body");
    assert!(
        pill.contains("border-radius: var(--radius-control)"),
        "a pill takes the 4 px control radius, never a lozenge: {pill}"
    );
    // Categories in the palette are pills, not headings.
    let palette = read("desktop/ui/src/lib/components/Palette.svelte");
    assert!(
        palette.contains("class=\"pill") || palette.contains("class=\"group"),
        "the palette groups by category visibly"
    );
}

// Scenario: La bandeja no se mueve bajo el cursor
// Scenario: Orden de prioridad de señales
#[test]
fn the_tray_never_moves_and_the_signal_order_is_explicit() {
    let app = app();
    // The order is computed, not implied by markup.
    assert!(
        app.contains("const topSignal = $derived.by<\"daemon\" | \"permission\" | \"none\">"),
        "the shell computes which signal outranks the others"
    );
    let signal = app
        .split("const topSignal")
        .nth(1)
        .expect("topSignal")
        .split("});")
        .next()
        .expect("body");
    let daemon_at = signal.find("return \"daemon\"").expect("daemon leg");
    let permission_at = signal
        .find("return \"permission\"")
        .expect("permission leg");
    assert!(
        daemon_at < permission_at,
        "an unreachable daemon outranks a pending permission: {signal}"
    );
    // And the DOM order matches it: the banner precedes the tray.
    let banner_at = app
        .find("$conn.state === \"unreachable\"")
        .expect("the daemon banner");
    let topbar_at = app.find("<TopBar").expect("the top bar");
    assert!(
        banner_at < topbar_at,
        "the banner is met before the tray, by both eye and screen reader"
    );
    // The tray only announces itself while it IS the top signal.
    assert!(
        app.contains("urgent={topSignal === \"permission\"}"),
        "the tray's urgency follows the computed order"
    );
    let top = read("desktop/ui/src/lib/components/TopBar.svelte");
    assert!(
        top.contains("aria-live={urgent ? \"polite\" : \"off\"}"),
        "with the daemon down the tray does not also shout"
    );
    // Nothing in the tray animates its layout.
    let permissions = read("desktop/ui/src/lib/views/Permissions.svelte");
    // Declaring `transition: none` is the opposite of animating; what must not
    // appear is an actual animation of the layout.
    for forbidden in ["transition:in", "animate:", "@keyframes", "animation-name"] {
        assert!(
            !permissions.contains(forbidden),
            "the tray must not animate its layout ({forbidden})"
        );
    }
    for line in permissions
        .lines()
        .filter(|l| l.trim_start().starts_with("transition:"))
    {
        assert!(
            line.contains("none"),
            "the tray declares no transition of its own: {line}"
        );
    }
}

// Scenario: Avatar estable por id
#[test]
fn an_avatar_is_stable_for_an_id() {
    let agents = read("desktop/ui/src/lib/agents.ts");
    assert!(
        agents.contains("fnv1a") || agents.contains("hash"),
        "the tone comes from a hash of the id, so it never moves"
    );
    let tests = read("desktop/ui/tests/agents.test.ts");
    assert!(
        tests.contains("stable") || tests.contains("same id"),
        "the stability has an executed unit test"
    );
    let avatar = read("desktop/ui/src/lib/components/Avatar.svelte");
    assert!(
        avatar.contains("toneFor(id)") && avatar.contains("initialsFor("),
        "the avatar is derived from the id, never random"
    );
}

// ---- the drawer --------------------------------------------------------------

// Scenario: Drawer de agente con acciones
// Scenario: Esc cierra el panel primero
#[test]
fn the_drawer_keeps_the_list_and_escape_closes_it_first() {
    let fleet = read("desktop/ui/src/lib/views/Fleet.svelte");
    assert!(
        fleet.contains("<Drawer"),
        "the detail is a drawer, so the list stays on screen"
    );
    let drawer = read("desktop/ui/src/lib/components/Drawer.svelte");
    assert!(
        drawer.contains("event.key === \"Escape\"") && drawer.contains("onClose"),
        "Escape closes the drawer"
    );
    assert!(
        drawer.contains("stopPropagation"),
        "and it closes the drawer FIRST: the key does not also reach the shell"
    );
    // The drawer carries the remedy actions the fleet needs.
    assert!(
        fleet.contains("remedyCommand") && fleet.contains("legalNote"),
        "the drawer offers the per-layer remedy and states the legal note"
    );
}

// ---- settings ----------------------------------------------------------------

// Scenario: La plantilla de Abrir con se configura y persiste
#[test]
fn the_open_with_template_is_configurable_and_persisted() {
    let settings = read("desktop/ui/src/lib/views/Settings.svelte");
    assert!(
        settings.contains("openWithTemplate"),
        "Settings edits the template"
    );
    assert!(
        settings.contains("setOpenWithTemplate") || settings.contains("saveUiState"),
        "the edit is persisted, not held in memory"
    );
    let uistate = read("desktop/src/uistate.rs");
    assert!(
        uistate.contains("open_with_template"),
        "the persisted UI state carries it"
    );
    // And the opener honors it before any fallback.
    let fsops = read("desktop/src/fsops.rs");
    let open_with = fsops.split("pub fn open_with").nth(1).expect("open_with");
    let template_at = open_with.find("template").expect("template is consulted");
    let env_at = open_with.find("MELTEMI_OPEN_WITH").expect("env fallback");
    assert!(
        template_at < env_at,
        "the configured template wins over the environment fallback"
    );
}

// Scenario: Ver y editar la configuración efectiva
#[test]
fn settings_shows_the_effective_configuration_and_can_edit_it() {
    let settings = read("desktop/ui/src/lib/views/Settings.svelte");
    assert!(
        settings.contains("context/project") || settings.contains("effective"),
        "Settings surfaces the effective configuration"
    );
    assert!(
        settings.contains("onEditFile"),
        "and it offers editing the file that produced it"
    );
}

// Scenario: La promesa de privacidad es visible
#[test]
fn the_privacy_promise_is_visible_in_settings() {
    let settings = read("desktop/ui/src/lib/views/Settings.svelte");
    assert!(
        settings.contains("settings.privacy"),
        "Settings states the privacy posture"
    );
    let catalog = read("desktop/ui/src/lib/messages.ts");
    let privacy: Vec<&str> = catalog
        .lines()
        .filter(|line| line.contains("\"settings.privacy"))
        .collect();
    assert!(
        privacy.len() >= 2,
        "the promise is translated in both catalogs: {privacy:?}"
    );
    let text = privacy.join(" ").to_lowercase();
    assert!(
        text.contains("telemetr") && (text.contains("local") || text.contains("máquina")),
        "it says what it promises: no telemetry, everything local"
    );
}

// ---- the user's machines (maquinas-remotas) ----------------------------------

// Scenario: Ajustes lista las máquinas con su endpoint
// Scenario: Probar una máquina dice si respondió y cuánto tardó
#[test]
fn settings_lists_the_machines_with_their_endpoint_and_a_test_that_reports() {
    let settings = read("desktop/ui/src/lib/views/Settings.svelte");
    for key in [
        "settings.machines",
        "settings.machines.hint",
        "settings.machines.here",
        "settings.machines.use",
        "settings.machines.test",
    ] {
        assert!(settings.contains(key), "Settings is missing `{key}`");
    }
    // The way in is shown, falling back to what the user wrote.
    assert!(
        settings.contains("machine.via ?? machine.configured"),
        "each row shows how it is reached"
    );
    // A test reports the version and the time, or why not — through the one
    // place that spells that sentence.
    assert!(
        settings.contains("probeLine(probe, {"),
        "the probe's line comes from the module with the test"
    );
    assert!(
        settings.contains("settings.machines.answered")
            && settings.contains("settings.machines.failed"),
        "and both outcomes have words"
    );
    // Testing does not change the active machine: there is no switch call in
    // the test path, which is what would make it one.
    let probe = settings
        .split_once("async function testMachine(")
        .expect("the test function")
        .1;
    let probe = &probe[..probe.find("\n  }").expect("it ends")];
    assert!(
        !probe.contains("switchMachine"),
        "testing is a question, not a move: {probe}"
    );
}

// Scenario: Cambiar de máquina avisa del trabajo sin guardar
#[test]
fn changing_machines_runs_the_same_unsaved_work_guard_as_leaving_the_editor() {
    let settings = read("desktop/ui/src/lib/views/Settings.svelte");
    // The guard is HANDED DOWN, not reimplemented: two guards for one danger is
    // how two behaviours appear for one question.
    assert!(
        settings.contains("onGuarded: (go: () => void) => void"),
        "the view takes the guard as a prop"
    );
    let switch = settings
        .split_once("function useMachine(")
        .expect("the switch function")
        .1;
    let switch = &switch[..switch.find("\n  }").expect("it ends")];
    assert!(
        switch.contains("onGuarded(() =>"),
        "the switch goes through the guard: {switch}"
    );

    // And the guard it receives is the editor's own.
    let app = read("desktop/ui/src/App.svelte");
    assert!(
        app.contains("onGuarded={(go) => leaveEditor(go)}"),
        "App hands down `leaveEditor`, the same one navigation uses"
    );

    // Switching clears the tabs of the machine being left: they point at
    // sessions of another daemon and stop meaning anything.
    let stores = read("desktop/ui/src/lib/stores.ts");
    let switching = stores
        .split_once("export async function switchMachine(")
        .expect("the store function")
        .1;
    let switching = &switching[..switching.find("\n}").expect("it ends")];
    assert!(
        switching.contains("sessions.set([])") && switching.contains("allSessions.set([])"),
        "the sessions of the old machine do not survive the switch: {switching}"
    );
}

// Scenario: Sin máquinas configuradas el cromo no cambia
// Scenario: La presencia se muestra a pedido y no es una prueba de conexión
#[test]
fn the_chrome_says_nothing_about_machines_unless_there_is_a_choice() {
    let bar = read("desktop/ui/src/lib/components/StatusBar.svelte");
    // The decision is a pure function with its own executed test, not a
    // condition written into the markup.
    assert!(
        bar.contains("worthShowing($machines.machines)"),
        "the bar asks the one place that decides"
    );

    let decided = read("desktop/ui/src/lib/machines.ts");
    // Presence is crossed by NAME and never invented, which is the rule that
    // keeps a mesh machine from being read as a machine with a daemon.
    assert!(
        decided.contains("export function withPresence("),
        "the crossing lives in one place"
    );
    assert!(
        decided.contains("mesh.get(machine.name.toLowerCase())"),
        "crossed by name, the only thing the two lists share"
    );
    assert!(
        decided.contains("presence ? { ...machine, presence } : { ...machine }"),
        "and nothing is invented when they do not cross"
    );

    // Read when asked for, never polled: no interval, no timer, no watcher
    // anywhere near the machine list.
    let stores = read("desktop/ui/src/lib/stores.ts");
    let reading = stores
        .split_once("export async function refreshMachines(")
        .expect("the reader")
        .1;
    let reading = &reading[..reading.find("\n}").expect("it ends")];
    for polling in ["setInterval", "setTimeout", "watch("] {
        assert!(
            !reading.contains(polling),
            "the machine list is read on demand (`{polling}`): {reading}"
        );
    }
    let test = read("desktop/ui/tests/machines.test.ts");
    assert!(
        test.contains("worthShowing([configured[0]])"),
        "one machine is not a fleet, and that is executed"
    );
}

// ---- the user's mesh identity (identidad-propia) -----------------------------

// Scenario: Ajustes muestra quién soy y mis equipos
// Scenario: La promesa de privacidad sigue siendo cierta
#[test]
fn settings_shows_the_mesh_identity_with_presence_and_a_copyable_gesture() {
    let settings = read("desktop/ui/src/lib/views/Settings.svelte");
    // Who, whose mesh, this machine, and the machines.
    for key in [
        "settings.identity",
        "settings.identity.whose",
        "settings.identity.provider",
        "settings.identity.this",
        "settings.identity.machines",
    ] {
        assert!(settings.contains(key), "Settings is missing `{key}`");
    }
    // Presence as a SYMBOL and a WORD: the symbol comes from the shared helper
    // and the word from the catalogue, so neither can be shown alone.
    assert!(
        settings.contains("presenceGlyph(machine.presence)"),
        "the presence symbol comes from the one place that spells it"
    );
    assert!(
        settings.contains("settings.identity.online")
            && settings.contains("settings.identity.offline"),
        "and the word is always beside it"
    );
    // The gesture is offered as text with a copy control, and this surface does
    // NOT run it: no launcher, no opener, no https origin (design D3).
    assert!(
        settings.contains("settings.identity.copy") && settings.contains("clipboard.writeText"),
        "the gesture is copied, not executed"
    );
    assert!(
        !settings.contains("shell.open") && !settings.contains("plugin-opener"),
        "the desktop surface gains no way to launch or to open a URL here"
    );
    // And the platform's own form is what gets copied: the plain reading is the
    // one that breaks when pasted into a shell that quotes differently.
    assert!(
        settings.contains("gesture.powershell") && settings.contains("gesture.posix"),
        "both forms exist and the platform picks"
    );

    // The privacy promise is untouched and now has a neighbour that says whose
    // identity this is, so nobody reads the section as a Meltemi account.
    assert!(
        settings.contains("settings.privacy.noAccounts"),
        "the `no accounts` declaration stays exactly as it was"
    );
    let catalog = read("desktop/ui/src/lib/messages.ts");
    assert_eq!(
        catalog.matches("\"settings.privacy.noAccounts\"").count(),
        2,
        "in both catalogues, unchanged"
    );
    let whose: Vec<&str> = catalog
        .lines()
        .filter(|line| line.contains("\"settings.identity.whose\""))
        .collect();
    assert_eq!(whose.len(), 2, "the sentence is translated: {whose:?}");
    let said = whose.join(" ").to_lowercase();
    assert!(
        said.contains("malla") && said.contains("no la guarda"),
        "it says the identity is the mesh's and that Meltemi does not keep it: {said}"
    );
    assert!(
        said.contains("mesh") && said.contains("does not keep"),
        "in English too: {said}"
    );
}

// Scenario: Sin enlazar, la barra ofrece enlazar y no exige nada
// Scenario: Sin configurar, el cromo no pide nada
#[test]
fn the_foot_offers_linking_only_when_configured_and_asks_for_nothing_otherwise() {
    let sidebar = read("desktop/ui/src/lib/components/Sidebar.svelte");
    // The decision is NOT in the component: it is a pure function with its own
    // executed test, so "the chrome asks for nothing" is driven by a test rather
    // than by whoever last edited the markup.
    assert!(
        sidebar.contains("footIdentity($identity)"),
        "the foot asks the one place that decides"
    );
    assert!(
        sidebar.contains("{#if foot.kind !== \"hidden\"}"),
        "and renders nothing when the answer is nothing"
    );
    assert!(
        sidebar.contains("nav.identity.link"),
        "the one offer it makes, when this machine is what is missing"
    );
    // It leads to Settings and does nothing itself.
    assert!(
        sidebar.contains("onclick={() => onPreferences(\"connections\")}"),
        "the row navigates and never acts"
    );
    // Settings stays the LAST entry of the foot: the row goes above it.
    let foot = sidebar
        .split_once("<div class=\"bottom\">")
        .expect("the foot exists")
        .1;
    let identity_at = foot
        .find("class=\"item ghost identity\"")
        .expect("the identity row");
    let settings_at = foot
        .find("class:current={view === \"settings\" && !accountSelected}")
        .expect("the settings entry");
    assert!(
        identity_at < settings_at,
        "identity sits ABOVE settings, which stays the last entry"
    );

    // The decision module exists and the rule is executed there.
    let decided = read("desktop/ui/src/lib/identity.ts");
    assert!(
        decided.contains("case \"not_configured\":") && decided.contains("kind: \"hidden\""),
        "not configured means the chrome does not change"
    );
    let test = read("desktop/ui/tests/identity.test.ts");
    assert!(
        test.contains("footIdentity(null)"),
        "including before the daemon has answered, which is most of the first second"
    );
}

// Scenario: Presencia no es control
#[test]
fn a_machine_being_online_opens_nothing_in_any_surface() {
    // The claim is about what is NOT there, which is the only way it can keep
    // being true: knowing a machine is reachable must not become a way to reach
    // it. The path to another machine's daemon stays the user's own tunnel, and
    // whether `meltemid` runs there is learned by connecting, never assumed.

    // The desktop's machine list: rows of text, with nothing to press.
    let settings = read("desktop/ui/src/lib/views/Settings.svelte");
    let list = settings
        .split_once("<ul class=\"machines\">")
        .expect("the machine list exists")
        .1;
    let list = &list[..list.find("</ul>").expect("the list closes")];
    for interactive in ["<button", "onclick", "<a ", "href="] {
        assert!(
            !list.contains(interactive),
            "a machine row must not be actionable (`{interactive}`): {list}"
        );
    }

    // And nothing anywhere turns a machine into an endpoint. This is the shape
    // the feature would take if it ever crossed the line, so it is named.
    let decided = read("desktop/ui/src/lib/identity.ts");
    for reaching in ["endpoint", "connect", "invoke(", "tunnel", "ssh"] {
        assert!(
            !decided.to_lowercase().contains(reaching),
            "the identity module must not know how to reach anything (`{reaching}`)"
        );
    }

    // The terminal draws the same list as lines, and its keymap gains no action
    // on a machine: the identity block is read, never operated.
    let render = read("tui/src/shell/render.rs");
    let block = render
        .split_once("fn append_identity(")
        .expect("the terminal renders identity")
        .1;
    let block = &block[..block
        .find("\n/// The name of a harness layer")
        .expect("the function ends")];
    for reaching in ["endpoint", "connect(", "Effect::", "Command::"] {
        assert!(
            !block.contains(reaching),
            "the identity block renders and does not act (`{reaching}`)"
        );
    }

    // The posture is written where a reader looks for it, not only in code.
    let doc = read("docs/acceso-remoto.md").to_lowercase();
    assert!(
        doc.contains("presencia no es control"),
        "the page states it"
    );
    assert!(
        doc.contains("sigue siendo tu túnel ssh"),
        "and says what the path to another machine still is"
    );
}

// Scenario: Plegada, la identidad sigue alcanzable
#[test]
fn folded_to_a_rail_the_identity_row_keeps_its_label_and_its_focus() {
    let sidebar = read("desktop/ui/src/lib/components/Sidebar.svelte");
    let foot = sidebar
        .split_once("<div class=\"bottom\">")
        .expect("the foot exists")
        .1;
    let row = foot
        .split_once("class=\"item ghost identity\"")
        .expect("the identity row")
        .1;
    let row = &row[..row.find("</button>").expect("the row closes")];
    // A real button, so it keeps focus when folded; and an accessible label, so
    // the rail is not a mystery mark.
    assert!(
        row.contains("aria-label="),
        "the row carries its own accessible label: {row}"
    );
    assert!(
        row.contains("class=\"label\""),
        "and the visible label is the thing the rail hides, not the whole row"
    );
    // Its mark is its own, never the agents' initials avatar: that palette
    // identifies agents, and a login with the same initials would render the
    // same chip (design D6).
    assert!(
        row.contains("<Icon name=\"identity\""),
        "its own mark: {row}"
    );
    assert!(
        !row.contains("<Avatar"),
        "and not the agents' avatar: {row}"
    );
    // The foot is a sibling of the navigation and the tree, so the row takes no
    // part in the split between them.
    let split = read("desktop/ui/src/lib/nav-split.ts");
    assert!(
        !split.contains("identity"),
        "the height arithmetic knows nothing about identity"
    );
}

// Scenario: La identidad nunca es requisito
#[test]
fn onboarding_never_mentions_identity_and_never_asks_for_it() {
    // Nothing of this is a requirement, so the first run says nothing about it.
    let onboarding = read("desktop/ui/src/lib/components/Onboarding.svelte");
    let lowered = onboarding.to_lowercase();
    assert!(
        !lowered.contains("identity") && !lowered.contains("identidad"),
        "the onboarding does not mention identity"
    );
    let catalog = read("desktop/ui/src/lib/messages.ts");
    for line in catalog
        .lines()
        .filter(|line| line.contains("\"onboarding."))
    {
        let lowered = line.to_lowercase();
        assert!(
            !lowered.contains("identidad")
                && !lowered.contains("mesh")
                && !lowered.contains("malla"),
            "no onboarding string mentions identity: {line}"
        );
    }
}

// ---- identity ----------------------------------------------------------------

// Scenario: Marca presente en el chrome
// Scenario: Alto contraste no borra la marca
#[test]
fn the_mark_is_in_the_chrome_and_survives_forced_colors() {
    let sidebar = read("desktop/ui/src/lib/components/Sidebar.svelte");
    assert!(
        sidebar.contains("class=\"mark\""),
        "the chrome carries the brand mark"
    );
    let css = read("desktop/ui/src/app.css");
    let forced = css
        .split("@media (forced-colors: active)")
        .nth(1)
        .expect("the client honors forced colors");
    assert!(
        forced.contains("wordmark") || forced.contains("Meltemi") || forced.contains("mark"),
        "the mark has a forced-colors fallback: {forced}"
    );
}

// Scenario: Estados vacíos sin emoji de plataforma
#[test]
fn empty_states_use_the_line_icons_not_platform_emoji() {
    let empty = read("desktop/ui/src/lib/components/EmptyState.svelte");
    assert!(
        empty.contains("<Icon"),
        "an empty state draws its own line icon"
    );
    // No emoji anywhere in the shell's components: they are platform art.
    let root = repo_root().join("desktop/ui/src");
    let mut stack = vec![root];
    let mut offenders: Vec<String> = Vec::new();
    while let Some(dir) = stack.pop() {
        for entry in std::fs::read_dir(&dir).expect("read src").flatten() {
            let path = entry.path();
            if path.is_dir() {
                stack.push(path);
                continue;
            }
            let is_source = path
                .extension()
                .is_some_and(|e| e == "svelte" || e == "ts" || e == "css");
            if !is_source {
                continue;
            }
            let text = std::fs::read_to_string(&path).unwrap_or_default();
            for ch in text.chars() {
                let code = ch as u32;
                // Emoji blocks (pictographs, transport, misc symbols) — the
                // geometric glyphs the design system uses are NOT in these.
                let emoji = (0x1F300..=0x1FAFF).contains(&code)
                    || (0x1F000..=0x1F2FF).contains(&code)
                    || code == 0xFE0F;
                if emoji {
                    offenders.push(format!("{}: {ch}", path.display()));
                    break;
                }
            }
        }
    }
    assert!(offenders.is_empty(), "platform emoji found: {offenders:?}");
}

// ---- the palette -------------------------------------------------------------

// Scenario: Subsecuencia encuentra el método
// Scenario: Recientes primero
// Scenario: Capacidad sin vista dedicada alcanzable
#[test]
fn the_palette_ranks_by_subsequence_and_remembers_what_was_used() {
    let fuzzy = read("desktop/ui/src/lib/fuzzy.ts");
    assert!(
        fuzzy.contains("export function fuzzyRank"),
        "the palette ranks with its own subsequence matcher"
    );
    let tests = read("desktop/ui/tests/fuzzy.test.ts");
    assert!(
        tests.contains("subsequence") || tests.contains("ranks"),
        "the matcher has an executed unit test"
    );
    let palette = read("desktop/ui/src/lib/components/Palette.svelte");
    assert!(
        palette.contains("paletteUsage")
            || palette.contains("frecency")
            || palette.contains("recent"),
        "recently used methods are offered first"
    );
    let uistate = read("desktop/src/uistate.rs");
    assert!(
        uistate.contains("palette_usage"),
        "that memory is persisted with the rest of the UI state"
    );
    // Every method is reachable, view or no view.
    let registry = read("desktop/ui/src/lib/registry.ts");
    assert!(
        registry.contains("REGISTRY: RegistryEntry[]"),
        "the palette is backed by the typed registry"
    );
}

// Scenario: Formulario tipado con obligatorios marcados
// Scenario: La frescura del generador es un gate
#[test]
fn typed_forms_mark_required_fields_and_their_freshness_is_a_gate() {
    let forms = read("desktop/ui/src/lib/generated/method-forms.ts");
    assert!(
        forms.contains("\"required\": true"),
        "the generated forms know which fields are required"
    );
    let component = read("desktop/ui/src/lib/components/MethodForm.svelte");
    assert!(
        component.contains("{#if field.required}") && component.contains("class=\"req\""),
        "a required field is marked to the eye"
    );
    assert_eq!(
        component.matches("aria-required={field.required}").count(),
        3,
        "and to assistive technology, on every kind of control"
    );
    let package = read("desktop/ui/package.json");
    assert!(
        package.contains("check:forms"),
        "there is a freshness check for the generator"
    );
    let ci = read(".github/workflows/ci.yml");
    assert!(
        ci.contains("check:forms"),
        "and CI runs it, so a stale form fails the build"
    );
    let tests = read("desktop/ui/tests/forms.test.ts");
    assert!(
        tests.contains("required"),
        "the required-field handling has an executed unit test"
    );
}

// Scenario: Un schema nombrado por sus verbos pasa el gate
// Scenario: Los dos métodos del taller se ligan a su schema
#[test]
fn the_form_gate_accepts_a_schema_named_after_its_verbs() {
    // The generator binds a method through the claims of the schema's `title`,
    // never through its filename, so a file named after the verbs it declares
    // is as correct as one named after its family (familia-por-titulo D1).
    let generator = read("desktop/ui/scripts/gen-method-forms.mjs");
    assert!(
        generator.contains("schema.claims.some"),
        "the binding is decided by what the schema's title claims"
    );

    // One schema declares both workshop methods, and its name comes from its
    // verbs — the same shape as verify-archive.schema.json.
    let workspace = read("proto/schemas/v1/workspace.schema.json");
    let title = workspace
        .lines()
        .find(|line| line.contains("\"title\""))
        .expect("the workshop schema declares a title");
    let forms = read("desktop/ui/src/lib/generated/method-forms.ts");
    for method in ["change/workspace", "change/land"] {
        assert!(
            title.contains(method),
            "the schema's title declares {method}, which is what binds its form"
        );
        assert!(
            forms.contains(&format!("\"{method}\"")),
            "{method} has a generated form"
        );
    }

    let tests = read("desktop/ui/tests/forms.test.ts");
    assert!(
        tests.contains("\"workspace\","),
        "the family gate accepts the schema named after its verbs"
    );
    assert!(
        tests.contains("change/land"),
        "and change/land is pinned by its own executed case, not left to the \
         assert that stopped at change/workspace"
    );
}

// ---- the session as the primary action ---------------------------------------

// Scenario: Nueva sesión desde el chrome
// Scenario: Proponer sigue a una tecla
#[test]
fn a_new_session_is_the_primary_action_and_propose_is_one_key_away() {
    let top = read("desktop/ui/src/lib/components/TopBar.svelte");
    assert!(
        top.contains("class=\"primary\"") && top.contains("session.new"),
        "the chrome's primary button starts a session"
    );
    let app = app();
    assert!(
        app.contains("event.key.toLowerCase() === \"n\""),
        "and a key does the same"
    );
    // Both go through the one door, and it opens the composer — which is now a
    // TAB inside the sessions view, not a view of its own. `home` stays the
    // ViewId of the door; what it resolves to is that tab in front
    // (sesiones-en-la-barra design D4).
    assert!(
        app.contains("onNewSession={() => openComposer()}")
            && app.contains("setLastView(\"home\");")
            && app.contains("openTab(openSessions, NEW_SESSION_TAB)"),
        "the primary action and its key open the conversational composer"
    );
    assert!(
        !app.contains("{:else if view === \"home\"}"),
        "and the composer is no longer routed to as a view of its own"
    );
    // Free is what a new session is, before anything is chosen.
    let home = read("desktop/ui/src/lib/views/Home.svelte");
    assert!(
        home.contains("initialMode = \"free\""),
        "the composer preselects the free mode"
    );
    // Propose is a mode of that same composer, reached from the Project view
    // rather than from the chrome: a tool, not the centre of the shell.
    assert!(
        app.contains("onPropose={() => openComposer(\"propose\")}"),
        "proposing routes to the composer with its mode already chosen"
    );
    assert!(
        !top.contains("propose"),
        "the chrome does not make propose the headline action"
    );
}

// Scenario: Inicializar desde el vacío de Proyecto
// Scenario: Solo Proyecto queda vacío sin `.meltemi/`
#[test]
fn only_the_project_view_degrades_without_a_meltemi_directory() {
    let project = read("desktop/ui/src/lib/views/Project.svelte");
    // The absence is PROBED, not inferred from an empty list: the daemon
    // tolerates a directory with no `.meltemi/`.
    assert!(
        project.contains("isMeltemiProject(root)"),
        "the view asks whether the marker exists"
    );
    let files = read("desktop/ui/src/lib/editor/files.ts");
    let probe = files
        .split("export async function isMeltemiProject")
        .nth(1)
        .expect("the probe exists");
    assert!(
        probe.contains(".meltemi/constitution.md"),
        "it looks for a real marker of an initialized project"
    );
    assert!(
        project.contains("isProject = false") && project.contains("<EmptyState"),
        "without it the view offers the initialization path"
    );
    // And nothing else in the shell depends on the project being initialized.
    let app = app();
    assert!(
        !app.contains("isProject"),
        "the shell does not gate other views on the project marker"
    );
}

// Scenario: Flota vacía ofrece refrescar
#[test]
fn an_empty_fleet_offers_to_look_again() {
    let fleet = read("desktop/ui/src/lib/views/Fleet.svelte");
    assert!(
        fleet.contains("<EmptyState") && fleet.contains("refreshFleet"),
        "with nothing detected the view offers a refresh instead of a dead end"
    );
    let catalog = read("desktop/ui/src/lib/messages.ts");
    assert!(
        catalog.contains("\"fleet.empty."),
        "the empty state's words live in the catalog"
    );
}

// ---- sessions ----------------------------------------------------------------

// Scenario: Filtrar por agente
// Scenario: Tiempo relativo con absoluto accesible
// Scenario: Cancelar desde la fila
#[test]
fn the_session_list_filters_shows_human_time_and_acts_per_row() {
    let view = read("desktop/ui/src/lib/views/Sessions.svelte");
    let rows = view
        .split("const rows = $derived.by")
        .nth(1)
        .expect("the rows are derived")
        .split("return list;")
        .next()
        .expect("body");
    assert!(
        rows.contains("agentLabelOf(session).toLowerCase().includes(needle)"),
        "the filter reaches the agent: {rows}"
    );
    // Relative time with the absolute one reachable, not lost.
    assert!(
        view.contains("relativeTime(session.startedAt, $locale)")
            && view.contains("title={absoluteTime(session.startedAt, $locale)}")
            && view.contains("aria-label={absoluteTime(session.startedAt, $locale)}"),
        "the row shows relative time and exposes the absolute one"
    );
    // Cancelling from the row is gated by a confirmation.
    assert!(
        view.contains("cancelTarget = session.sessionId") && view.contains("<ConfirmDialog"),
        "cancelling from the row asks first"
    );
}

// Scenario: Sesión finalizada sigue accesible
#[test]
fn a_finished_session_stays_in_the_list_marked_as_finished() {
    let view = read("desktop/ui/src/lib/views/Sessions.svelte");
    let rows = view
        .split("const rows = $derived.by")
        .nth(1)
        .expect("rows")
        .split("return list;")
        .next()
        .expect("body");
    assert!(
        rows.contains("if (stateFilter && shownState(session) !== stateFilter) return false;"),
        "the only state comparison is the explicit filter"
    );
    assert!(
        !rows.contains("\"ended\"") && !rows.contains("isLive"),
        "nothing drops a session for having finished: {rows}"
    );
    assert!(
        view.contains("<StatusBadge state={shownState(session)} />"),
        "the row carries its own state mark"
    );
    let badge = read("desktop/ui/src/lib/components/StatusBadge.svelte");
    assert!(
        badge.contains("ended:") && badge.contains("$t((\"state.\" + state)"),
        "the finished mark is glyph plus localized word"
    );
    // The daemon keeps reporting it, which is what the list reads.
    let server = read("core/meltemid/src/server.rs");
    assert!(
        server.contains("None if record.ended_at.is_some() => SessionState::Ended"),
        "the source of the list keeps the finished session"
    );
}

// ---- the transcript ----------------------------------------------------------

// Scenario: Evento con texto expandible
// Scenario: Buscar en el transcript
// Scenario: Tipo desconocido no rompe
#[test]
fn the_transcript_expands_searches_and_survives_an_unknown_event() {
    let detail = read("desktop/ui/src/lib/views/SessionDetail.svelte");
    assert!(
        detail.contains("let expanded: Record<number, boolean>")
            && detail.contains("expanded[line.id] && line.full"),
        "a long event keeps its full payload behind an expand"
    );
    assert!(
        detail.contains("class=\"link expand\""),
        "and the expand is an affordance, not a hidden gesture"
    );
    assert!(
        detail.contains("transcript.search"),
        "the transcript is searchable"
    );
    // Search highlights lines of the operator log, so opening it opens the log
    // beside the conversation rather than leaving a field that finds what
    // nothing on screen can show (paneles-a-un-gesto D5).
    assert!(
        detail.contains("setPanel(openPanelTab(panel, \"log\"));"),
        "searching opens the reading that can show the hits"
    );
    // An unknown event type renders instead of throwing: the style table is
    // consulted with a fallback, never indexed blindly.
    assert!(
        detail.contains("const EVENT_STYLE: Record<string, { glyph: string; tone: string }>"),
        "known types have a glyph and a tone"
    );
    assert!(
        detail.contains("EVENT_STYLE[") && detail.contains("??"),
        "and an unrecognized type falls back to the neutral style"
    );
}

// Scenario: Caída durante el streaming
// Scenario: Reconexión a un daemon sin la sesión
#[test]
fn a_disconnection_is_loud_and_a_vanished_session_is_stated() {
    let detail = read("desktop/ui/src/lib/views/SessionDetail.svelte");
    assert!(
        detail.contains("transcript.cut") || detail.contains("cut"),
        "the transcript marks where it was cut instead of pretending to continue"
    );
    let app = app();
    assert!(
        app.contains("banner.daemonDown") && app.contains("role=\"alert\""),
        "the daemon going away is announced, not hinted"
    );
    // On reconnection a session the daemon no longer knows is stated as gone.
    assert!(
        detail.contains("let gone = $state(false)")
            && detail.contains("sessions.detail.goneAfterReconnect"),
        "a session the daemon no longer knows is reported, not spun forever"
    );
    assert!(
        detail.contains("if (!session) gone = true"),
        "the check is explicit on reconnection"
    );
}

// ---- unsaved work ------------------------------------------------------------

// Scenario: Cerrar pestaña sucia pide decisión
// Scenario: Salir del editor con sucios pide decisión
// Scenario: Cerrar la ventana con sucios pide decisión
#[test]
fn no_edit_is_lost_silently_on_any_exit_path() {
    let editor = read("desktop/ui/src/lib/views/Editor.svelte");
    assert!(
        editor.contains("closeGuard") && editor.contains("<ConfirmDialog"),
        "closing a dirty tab asks first"
    );
    let app = app();
    assert!(
        app.contains("guard = { kind: \"leave\", go }"),
        "leaving the editor with unsaved work asks first"
    );
    assert!(
        app.contains("listen(\"app:close-requested\"")
            && app.contains("guard = { kind: \"close\" }"),
        "closing the window asks first"
    );
    let host = read("desktop/src/lib.rs");
    assert!(
        host.contains("api.prevent_close()") && host.contains("app:close-requested"),
        "the host holds the close until the surface has decided"
    );
    assert!(
        host.contains("close_confirmed"),
        "and closes only when the surface says so"
    );
    // The dirty set itself has an executed unit test.
    let tests = read("desktop/ui/tests/dirty.test.ts");
    assert!(
        tests.contains("dirty"),
        "the dirty bookkeeping has a unit test"
    );
}

// Scenario: Quick-open por nombre
#[test]
fn quick_open_finds_a_file_by_name() {
    let editor = read("desktop/ui/src/lib/views/Editor.svelte");
    assert!(
        editor.contains("quickOpen") && editor.contains("fuzzyRank"),
        "quick-open ranks files with the same matcher as the palette"
    );
    assert!(
        editor.contains("Ctrl P") || editor.contains("\"p\""),
        "it has a keyboard shortcut"
    );
}

// ---- persistence -------------------------------------------------------------

// Scenario: El tema sobrevive al reinicio
// Scenario: Override de idioma
#[test]
fn theme_and_locale_survive_a_restart_and_the_override_wins() {
    let uistate = read("desktop/src/uistate.rs");
    assert!(
        uistate.contains("theme") && uistate.contains("locale"),
        "both are persisted in the data directory"
    );
    let app = app();
    assert!(
        app.contains("if (state.locale) setLocale(state.locale)"),
        "the persisted locale is applied on boot"
    );
    let css = read("desktop/ui/src/app.css");
    assert!(
        css.contains(":root[data-theme=\"light\"]") && css.contains(":root[data-theme=\"dark\"]"),
        "the explicit theme override wins over the OS in both directions"
    );
    // No user-visible string bypasses the catalog — including the OS title the
    // host sets, which the surface now supplies.
    let host = read("desktop/src/lib.rs");
    assert!(
        !host.contains("permiso)") && !host.contains("permisos)"),
        "the host no longer writes Spanish prose of its own"
    );
    assert!(
        host.contains("title: Option<String>"),
        "the host receives the localized title from the surface"
    );
    let stores = read("desktop/ui/src/lib/stores.ts");
    assert!(
        stores.contains("window.title.pending"),
        "and the surface takes it from the catalog"
    );
}

// Scenario: El contador de la barra cuenta una sesión de otro cliente
// Scenario: El sondeo solo reconcilia
#[test]
fn the_indicators_are_fed_by_the_live_state_and_not_by_polling() {
    let stores = read("desktop/ui/src/lib/stores.ts");
    assert!(
        stores.contains("case \"session/state\""),
        "the surface takes the daemon's affirmation where it takes its other pushes"
    );
    // Patched into the array every indicator derives from, which is why no
    // component needed touching (estado-en-vivo design D7).
    assert!(
        stores.contains("allSessions.set(patched)"),
        "the affirmation patches the session store rather than a private flag"
    );
    assert!(
        stores.contains("void refreshSessions().catch(() => {})") && stores.contains("at === -1"),
        "a session another client just opened is fetched once, not invented from a thin payload"
    );

    // And the four indicators still derive from that one array: if any of them
    // grew its own source, patching the store would stop being the whole fix.
    let bar = read("desktop/ui/src/lib/components/StatusBar.svelte");
    assert!(
        bar.contains("$sessions.filter((s) => s.state === \"active\" || s.state === \"starting\")"),
        "the bar's counter reads the store"
    );
    let sidebar = read("desktop/ui/src/lib/components/Sidebar.svelte");
    assert!(
        sidebar.contains("$sessions.filter((session) => isLive(session.state))"),
        "the sidebar bucket reads the store"
    );
    let tree = read("desktop/ui/src/lib/tree.ts");
    assert!(
        tree.contains("if (isLive(session.state)) group.live += 1"),
        "the tree buckets read the sessions they are given"
    );
}

// Scenario: El cromo nombra la vía
#[test]
fn the_status_bar_says_when_the_fleet_belongs_to_another_machine() {
    let bar = read("desktop/ui/src/lib/components/StatusBar.svelte");
    assert!(
        bar.contains("via($conn.endpoint)"),
        "the bar asks whether this endpoint names a command"
    );
    assert!(
        bar.contains("conn.via"),
        "and labels the segment from the catalog, not with prose of its own"
    );
    // The raw endpoint stays reachable, because the abbreviation is for reading
    // and the whole command is what someone debugging needs.
    assert!(
        bar.contains("title={$conn.endpoint ?? \"\"}"),
        "the whole command is still there, on hover"
    );

    // The rule lives in a leaf module both the surface and its tests can load.
    let helper = read("desktop/ui/src/lib/via.ts");
    assert!(
        helper.contains("const PREFIX = \"exec:\""),
        "the prefix is the one the client uses"
    );
    assert!(
        helper.contains("if (!endpoint || !endpoint.startsWith(PREFIX)) return null"),
        "a local socket has no via, and the surface invents none"
    );

    // Both languages carry the label: a segment that appeared only in one would
    // be a segment missing in the other.
    let messages = read("desktop/ui/src/lib/messages.ts");
    assert_eq!(
        messages.matches("\"conn.via\"").count(),
        2,
        "the label is in both catalogs"
    );
}

// Scenario: La prueba usa el mismo camino que el aviso real
#[test]
fn the_notice_is_run_by_the_native_process_and_rehearsed_from_settings() {
    // The command runs in the native process, never in the webview: a view that
    // could run commands is a surface nobody needs to open
    // (aviso-de-espera-opt-in design D2).
    // The actor is the shared one (companero-que-conecta D1); the desktop host
    // is what hands it an emitter, because only the desktop can run a command.
    let bridge = read("core/meltemi-client/src/bridge.rs");
    assert!(
        bridge.contains("notice_for(notices, &method, &params)"),
        "the bridge decides the notice where it reads the daemon's pushes"
    );
    assert!(
        bridge.contains("notices.resolved()"),
        "and an emptied queue says nothing, rather than spending the floor"
    );
    // The emitter lives outside the reconnection loop, or a daemon that drops and
    // comes back would reset the floor and let a burst through: the host
    // creates it once and the actor owns it as a parameter, across every
    // iteration of its loop.
    let desktop = read("desktop/src/bridge.rs");
    assert!(
        desktop.contains("notices::Emitter::new(") && desktop.contains("Some(notices)"),
        "the desktop creates the emitter once and hands it to the actor"
    );
    assert!(
        bridge.contains("mut notices: Option<notices::Emitter>,"),
        "the actor owns the emitter for as long as it runs"
    );
    let inside_loop = bridge
        .split("let mut backoff = MIN_BACKOFF;")
        .nth(1)
        .expect("the actor's loop");
    assert!(
        !inside_loop.contains("Emitter::new"),
        "and never makes a fresh one on reconnection"
    );

    let host = read("desktop/src/lib.rs");
    assert!(
        host.contains("fn notice_test()") && host.contains("emitter.test("),
        "the rehearsal goes through the same emitter as the real notice"
    );
    assert!(
        host.contains("notice_test,") && host.contains("notice_state,"),
        "and both are reachable from the surface"
    );

    let settings = read("desktop/ui/src/lib/views/Settings.svelte");
    assert!(
        settings.contains("notice_test"),
        "settings rehearses it where a person is already configuring things"
    );
    // The command itself is NOT editable here: it is user-scope, and a field in
    // this view would suggest a project could carry it.
    assert!(
        !settings.contains("on-waiting"),
        "the command is edited in the user's own file, not in this view"
    );

    let messages = read("desktop/ui/src/lib/messages.ts");
    assert_eq!(
        messages.matches("\"settings.notices.hint\"").count(),
        2,
        "both catalogues explain where it is configured and what travels"
    );
}

// Scenario: El atajo de la paleta es visible
#[test]
fn the_palette_shortcut_is_visible_in_the_chrome() {
    let top = read("desktop/ui/src/lib/components/TopBar.svelte");
    assert!(
        top.contains("<kbd>Ctrl K</kbd>"),
        "the chrome shows how to open the palette"
    );
}

// ---- attention ---------------------------------------------------------------

// Scenario: Permiso sin foco reclama atención
// Scenario: El foco limpia la señal
// Scenario: Atender un permiso pendiente
// Scenario: Vencimiento anunciado
#[test]
fn a_permission_claims_attention_and_the_tray_can_be_attended() {
    let stores = read("desktop/ui/src/lib/stores.ts");
    assert!(
        stores.contains("invoke(\"request_attention\""),
        "a permission asks the OS for attention"
    );
    let host = read("desktop/src/lib.rs");
    let attention = host
        .split("fn request_attention")
        .nth(1)
        .expect("the host command exists");
    let body = attention.split("\n}").next().expect("body");
    assert!(
        body.contains("is_focused") && body.contains("pending > 0 && !focused"),
        "attention is asked only while the window is NOT focused: {body}"
    );
    assert!(
        body.contains("None") && body.contains("request_user_attention"),
        "and it is cleared when there is nothing pending"
    );
    // Attending the tray focuses a request however the user got there.
    let app = app();
    assert!(
        app.contains("if (target === \"permissions\" && !permission) focusPendingRequest();")
            && app.contains("navigate(\"permissions\", { sessionId, requestId })"),
        "the general tray focuses a pending request and a targeted review passes its request id"
    );
    assert!(
        app.contains("[data-autofocus]"),
        "the tray marks what should take the focus"
    );
    let permissions = read("desktop/ui/src/lib/views/Permissions.svelte");
    assert!(
        permissions.contains("autofocus={index === 0}")
            && read("desktop/ui/src/lib/components/PermissionAsk.svelte")
                .contains("data-autofocus={autofocus && at === 0")
            && permissions.contains("heading?.focus()"),
        "the tray focuses the general anchor or the targeted review heading"
    );
    // The expiry notice names the operation it knew about, never "?".
    let timeout = stores
        .split("case \"permission/timeout\"")
        .nth(1)
        .expect("the timeout is routed");
    let case = timeout
        .split("case \"session/event\"")
        .next()
        .expect("case body");
    assert!(
        case.contains("get(pending).find("),
        "the operation comes from the queue the client already holds: {case}"
    );
    assert!(
        case.contains("permissions.timeout.unknownTool"),
        "and an unknown one is named honestly rather than shown as a question mark"
    );
    assert!(
        !case.contains("params.tool ??"),
        "the notice no longer reads a field the contract never sends"
    );
}

// Scenario: Dos sesiones esperan un permiso
// Scenario: Se busca una sesión por su título
#[test]
fn direct_work_navigation_has_browser_coverage() {
    let browser = read("desktop/ui/tests/permissions-browser.mjs");
    for witness in [
        "Another session's request leaked into the scoped review",
        "Desktop review did not receive focus",
        "Ctrl+K from the composer did not open the palette",
        "Canceling the palette lost the composer focus",
        "A session result did not show its project",
        "Enter did not open the session selected by the palette",
    ] {
        assert!(
            browser.contains(witness),
            "missing browser assertion: {witness}"
        );
    }
}

// ---- notices -----------------------------------------------------------------

// Scenario: Overflow de avisos colapsa con historial
// Scenario: Copiar el diagnóstico de conexión
#[test]
fn notices_are_bounded_with_history_and_the_banner_is_actionable() {
    let notices = read("desktop/ui/src/lib/components/Notices.svelte");
    assert!(
        notices.contains("MAX") || notices.contains("slice("),
        "the notice list is bounded"
    );
    assert!(
        notices.contains("notices.more") && notices.contains("onclick={openTray}"),
        "the overflow collapses into a counter that opens the tray, where it is read whole"
    );
    let app = app();
    assert!(
        app.contains("copyDiagnostics") && app.contains("banner.copyDiagnostics"),
        "the daemon-down banner offers to copy its diagnosis"
    );
    let copy = app
        .split("async function copyDiagnostics")
        .nth(1)
        .expect("copyDiagnostics")
        .split("\n  }")
        .next()
        .expect("body");
    assert!(
        copy.contains("endpoint") && copy.contains("detail"),
        "the copied text carries the endpoint and the detail: {copy}"
    );
}

// Scenario: El banner de conexión no caduca
#[test]
fn the_connection_banner_has_no_life_and_stays_while_the_daemon_is_unreachable() {
    // The banner is the state of the application, not a notice: it is drawn
    // from the connection and from nothing else, so it lasts what that lasts.
    let app = app();
    let banner = app
        .split("<!-- Signal 1: the daemon being unreachable outranks everything. -->")
        .nth(1)
        .and_then(|rest| rest.split("<TopBar").next())
        .expect("the banner of the daemon")
        .trim();
    assert!(
        banner.starts_with("{#if $conn.state === \"unreachable\"}") && banner.ends_with("{/if}"),
        "the banner is there exactly while the daemon is unreachable: {banner}"
    );
    // Nothing on it closes it: its two controls retry and copy.
    assert_eq!(
        banner.matches("<button").count(),
        2,
        "the banner offers to retry and to copy, and nothing else: {banner}"
    );
    assert!(
        banner.contains("banner.retryNow")
            && banner.contains("banner.copyDiagnostics")
            && !banner.contains("notices.dismiss")
            && !banner.contains("name=\"close\""),
        "the banner has no control that puts it away: {banner}"
    );
    // It never goes through the module that gives a notice its life.
    assert_eq!(
        app.matches("banner.daemonDown").count(),
        1,
        "that the daemon is down is said by the banner alone"
    );
    for module in [
        "desktop/ui/src/lib/notices.ts",
        "desktop/ui/src/lib/stores.ts",
    ] {
        assert!(
            !read(module).contains("banner.daemonDown"),
            "{module} turns the banner into a notice"
        );
    }
    // And the state it reads has no clock: only the bridge's report changes it.
    let daemon = read("desktop/ui/src/lib/daemon.ts");
    assert!(
        daemon.contains("export const conn: Readable<ConnState> = readonly(connStore);")
            && !daemon.contains("setTimeout"),
        "the connection's state is what the bridge last said, for as long as it says it"
    );
    // Measured on the real shell, past the longest life a notice can have.
    let browser = read("desktop/ui/tests/notices-browser.mjs");
    for witness in [
        "The daemon going away raised no banner",
        "The connection banner can be closed like a notice",
        "The connection banner left while the daemon was still unreachable",
        "The banner stayed after the daemon came back",
    ] {
        assert!(
            browser.contains(witness),
            "missing browser assertion: {witness}"
        );
    }
}

// ---- the spec editor and the diff review ------------------------------------

// Scenario: Findings de validación en vivo
#[test]
fn validation_findings_are_about_the_artifact_in_front_of_the_user() {
    let editor = read("desktop/ui/src/lib/views/Editor.svelte");
    let validate = editor
        .split("async function validate()")
        .nth(1)
        .expect("validate exists")
        .split("\n  }")
        .next()
        .expect("body");
    assert!(
        validate.contains("changeOfPath(activePath)"),
        "the scope is the change the open file belongs to: {validate}"
    );
    assert!(
        validate.contains("await save(false, file)")
            && validate.contains("if (file?.dirty || file !== active) return;"),
        "a dirty buffer is saved first, so the findings describe what the user sees"
    );
    assert!(
        validate.contains("change ? { projectRoot: root, change } : { projectRoot: root }"),
        "and the request carries that scope"
    );
    assert!(
        editor.contains("if (file === active && isMethodFile) void validate();"),
        "editing a method artifact validates it without being asked"
    );
}

// Scenario: Guardado trazable de un artefacto
#[test]
fn every_save_goes_through_the_daemon_with_its_trace() {
    let files = read("desktop/ui/src/lib/editor/files.ts");
    assert!(
        files.contains("request<SaveOutcome>(\"worktree/apply-edit\""),
        "the only writer is the daemon's apply-edit"
    );
    let editor = read("desktop/ui/src/lib/views/Editor.svelte");
    assert!(
        !editor.contains("invoke(\"tree_write") && !editor.contains("writeTextFile"),
        "the surface has no writing path of its own"
    );
    assert!(
        editor.contains("editor.saved") && editor.contains("editor.saved.project"),
        "the surface states where the trace landed"
    );
}

// Scenario: Comparar competidores de una carrera
// Scenario: Edición de un hunk pasa por el daemon
// Scenario: Abrir con el editor del usuario
#[test]
fn the_review_compares_competitors_and_acts_per_hunk_and_per_line() {
    let review = read("desktop/ui/src/lib/views/Review.svelte");
    // Competitors of one task, side by side, over a common base. They used to
    // be tabs — one lane visible at a time, which is not a comparison — and are
    // now lanes laid out beside each other (tablero-de-carrera D3).
    assert!(
        review.contains("class=\"lanes\"") && review.contains("{#each competitors as lane"),
        "every competitor of the race is on screen at once"
    );
    assert!(
        review.contains("review.base") && review.contains("baseRev"),
        "the common base is stated, so the diffs are comparable"
    );
    // Per-hunk unit with its own affordances. The grammar itself lives in the
    // shared module every diff surface reads, so the review and the race board
    // cannot drift into two readings of the same text (tablero-de-carrera D3).
    assert!(
        review.contains("import { fileSections, hunksOf } from \"../diff\"")
            && review.contains("class=\"hunk\""),
        "the diff is grouped into hunks, by the shared parser"
    );
    let diff = read("desktop/ui/src/lib/diff.ts");
    assert!(
        diff.contains("export function fileSections(") && diff.contains("export function hunksOf("),
        "and the shared module is where those two live"
    );
    let diff_test = read("desktop/ui/tests/diff.test.ts");
    assert!(
        diff_test.contains("Los hunks conservan su cabecera y su primera línea nueva"),
        "the grammar has an executed unit test, not merely a home"
    );
    assert!(
        review.contains("review.editHunk"),
        "each hunk offers to be edited"
    );
    assert!(
        review.contains("hunk.startLine ?? undefined"),
        "editing starts at the hunk's own line"
    );
    // Editing goes to the editor, whose only writer is the daemon.
    let app = app();
    assert!(
        app.contains("onEditWorktree={(worktreePath, target, file, line)")
            && app.contains("initialLine: line ?? null"),
        "the shell carries the hunk's line into the editor"
    );
    let editor = read("desktop/ui/src/lib/views/Editor.svelte");
    assert!(
        editor.contains("void openFile(initialFile, initialLine ?? undefined)"),
        "and the editor opens the file at that line"
    );
    // Per-line "open with", carrying the exact line.
    assert!(
        review.contains("class=\"lineNo\"") && review.contains("review.openLine"),
        "every line offers to open the user's editor"
    );
    assert!(
        review.contains("openExternally(\n                                    activeDiff.path,\n                                    section.file,\n                                    line.newLine,\n                                  )")
            || review.contains("line.newLine,"),
        "and it passes that line, not the head of the file"
    );
}

/// Every style-bearing source of the desktop surface, for sweeps that must not
/// miss a file just because nobody remembered to name it.
fn walk_ui_sources() -> Vec<std::path::PathBuf> {
    let mut stack = vec![repo_root().join("desktop/ui/src")];
    let mut found = Vec::new();
    while let Some(dir) = stack.pop() {
        for entry in std::fs::read_dir(&dir).expect("read src").flatten() {
            let path = entry.path();
            if path.is_dir() {
                stack.push(path);
            } else if path
                .extension()
                .is_some_and(|e| e == "svelte" || e == "css")
            {
                found.push(path);
            }
        }
    }
    found
}

// Scenario: El reparto tiene suelo por los dos lados
// Scenario: Abrir dos veces la misma sesión enfoca, no duplica
// Scenario: Cerrar la pestaña activa cae en la vecina
// Scenario: El tope se rehúsa nombrando el remedio
#[test]
fn the_rules_that_can_lose_work_are_driven_by_executed_tests() {
    // These four are decided by pure modules, so the link is to a test that
    // RUNS (`node --test`, in CI) rather than to a source assertion. This check
    // pins that the case exists there and that the surface uses that module —
    // the convention this file's header describes.
    let split = read("desktop/ui/tests/nav-split.test.ts");
    assert!(
        split.contains(
            "the split is floored on both sides, and the cramped bar favours the entries"
        ),
        "the split's bounds are executed, cramped window included"
    );
    let sidebar = read("desktop/ui/src/lib/components/Sidebar.svelte");
    assert!(
        sidebar.contains("from \"../nav-split\""),
        "the sidebar takes its arithmetic from the tested module"
    );

    let tabs = read("desktop/ui/tests/session-tabs.test.ts");
    for case in [
        "opening focuses an already-open session instead of duplicating it",
        "closing the active tab falls to the left neighbour, then the last, then the list",
        "the cap refuses instead of evicting, so no unsent draft is discarded",
        "unread accumulates for the tab it belongs to and clears when it is read",
    ] {
        assert!(tabs.contains(case), "the executed case is missing: {case}");
    }
    let app = app();
    assert!(
        app.contains("from \"./lib/session-tabs\""),
        "the shell takes its tab rules from the tested module"
    );
    // The reducers are pure and the shell owns the state: no tab decision may
    // be re-implemented inline where the executed test cannot see it.
    for inline in ["openSessions.filter(", "openSessions.push("] {
        assert!(
            !app.contains(inline),
            "a tab rule is being decided outside the tested module: {inline}"
        );
    }
}

// Scenario: Una pestaña de fondo conserva su lectura y su borrador
// Scenario: La pestaña de fondo dice que llegó algo
// Scenario: Cada sesión abierta lee su propio registro y su propio flujo
#[test]
fn a_background_tab_keeps_its_reading_its_draft_and_its_own_stream() {
    let detail = read("desktop/ui/src/lib/views/SessionDetail.svelte");

    assert!(
        detail.contains("active?: boolean;") && detail.contains("onActivity?: () => void;"),
        "the panel knows whether it is the tab in front, and can say something arrived"
    );
    // Optional with a default, so this component alone is unchanged.
    assert!(
        detail.contains("active = true,") && detail.contains("onActivity = () => {},"),
        "a session shown on its own behaves exactly as it did"
    );

    let append = detail
        .split("function append(added: Line[])")
        .nth(1)
        .expect("the append")
        .split("\n  }")
        .next()
        .expect("body");
    assert!(
        append.contains("if (!active) onActivity();"),
        "arrivals off screen are reported to the tab: {append}"
    );

    // A hidden subtree reports scrollHeight 0, so the tail pin inside append is
    // a no-op in the background and the tab would open at line 1.
    assert!(
        detail.contains("if (!active || !atBottom || !scroller) return;"),
        "a tab coming to the front re-pins to the tail it was left at"
    );

    // The one that is silent and permanent if forgotten: without the guard,
    // every background panel marks the session focused from where `.focus()`
    // does nothing, so that tab never focuses its composer afterwards.
    assert!(
        detail.contains("if (!active || !field || focusedFor === sessionId) return;"),
        "only the tab in front may claim the caret"
    );

    // Each panel owns its own subscription. Lifting it to the shell would make
    // two owners of a per-connection, idempotent watch set: one unwatch would
    // deafen the other, and the symptom is a transcript that simply stops.
    // The subscription is the conversation's, so its next stretch is followed
    // too (conversacion-que-continua D2).
    assert!(
        detail.contains("watchThread(watched, stretch, true)"),
        "the subscription stays with the session that needs it"
    );
    assert!(
        !app().contains("session/watch"),
        "the shell never subscribes on a session's behalf"
    );
}

// Scenario: Abrir una segunda sesión no reemplaza la primera
// Scenario: Cambiar de vista no cierra las pestañas; reiniciar sí las olvida
// Scenario: Esc vuelve a la lista antes de actuar sobre la vista
#[test]
fn several_sessions_stay_open_as_tabs_and_none_replaces_another() {
    let app = app();

    // The shell holds a LIST of open sessions, not one id that gets overwritten.
    assert!(
        app.contains("let openSessions: SessionTab[] = $state([])")
            && app.contains("let activeSession: string | null = $state(null)"),
        "the shell holds every open session and which one is in front"
    );
    assert!(
        !app.contains("detailSession"),
        "nothing writes a single visible session any more"
    );

    // Every entry point goes through one function, so open-or-focus cannot be
    // implemented in one of them and forgotten in the others: the sidebar tree,
    // the sessions table, a session resuming another — and the composer, which
    // reaches it through `adoptComposerTab` when there is no composer tab to
    // turn into the session (sesiones-en-la-barra design D4). And the status
    // bar, whose segment for a session that runs with no questions leads to
    // that session (modo-sin-preguntas D7). And a notice, from the corner or
    // from its tray, which leads to the session it names (avisos-que-se-van D7).
    assert_eq!(
        app.matches("openSessionTab(").count(),
        8,
        "every way into a session goes through one door"
    );
    for door in [
        "onOpen={(sessionId) => openSessionTab(sessionId)}",
        "onOpenSession={(id) => openSessionTab(id)}",
        "onOpenSession={(id) => leaveEditor(() => openSessionTab(id))}",
        "openSessionTab(sessionId);",
    ] {
        assert!(
            app.contains(door),
            "an entry point still opens by hand: {door}"
        );
    }
    assert!(
        app.contains("onOpenSession={(sessionId) => adoptComposerTab(sessionId)}"),
        "the composer's arrival goes through the adopter"
    );
    let adopter = app
        .split("function adoptComposerTab")
        .nth(1)
        .expect("the shell declares the adopter")
        .split(
            "
  }",
        )
        .next()
        .expect("body");
    assert!(
        adopter.contains("openSessionTab(sessionId);"),
        "and with no composer tab to turn into the session it uses the same one door: {adopter}"
    );
    assert!(
        app.contains("const next = openTab(openSessions, sessionId)")
            && app.contains("pushNotice($t(\"sessions.tabs.full\""),
        "the cap is refused with the remedy named, by the tested module"
    );

    // Panels are hidden, never unmounted: that is what keeps a transcript, a
    // search and an unsent draft alive in a tab that is not on screen.
    let region = main_region(&app);
    assert!(
        region.contains("{#each openSessions as tab (tab.sessionId)}")
            && region.contains("hidden={tab.sessionId !== activeSession}"),
        "each open session is its own keyed, mounted panel"
    );
    assert!(
        region.contains("role=\"tabpanel\"")
            && region.contains("aria-labelledby=\"tab-{tab.sessionId}\""),
        "each panel names the tab that controls it"
    );
    // The listing is the view the strip sits in, not a panel a tab controls.
    // It claims no tabpanel role and is labelled by no tab, because there is no
    // longer a tab to be labelled by (sesiones-en-la-barra design D2).
    assert!(
        region.contains("<div class=\"panel\" hidden={activeSession !== null}>"),
        "the listing is shown when no tab is in front, and claims no tab role"
    );
    for orphan in ["panel-__list__", "tab-__list__"] {
        assert!(
            !region.contains(orphan),
            "no relation to a tab that no longer exists survives: {orphan}"
        );
    }

    // Navigating away keeps the tabs: approving a permission must not cost
    // three transcripts.
    let navigate = app
        .split("function navigate(target: ViewId")
        .nth(1)
        .expect("the navigate function")
        .split("\n  }")
        .next()
        .expect("body");
    assert!(
        !navigate.contains("openSessions ="),
        "navigating to another view does not close a single tab: {navigate}"
    );

    // And restarting forgets them — the negative half, which is the claim.
    let ui_state = read("desktop/ui/src/lib/ui-state.ts");
    assert!(
        !ui_state.contains("sessionTabs") && !ui_state.contains("openSessions"),
        "no tab set is persisted"
    );
    let rust = read("desktop/src/uistate.rs");
    assert!(
        !rust.contains("session_tabs") && !rust.contains("open_sessions"),
        "and the host stores none either"
    );

    // Escape returns to the list without closing anything, after the editor
    // and the review, in the order the shell already had.
    let escape = app
        .split("if (event.key === \"Escape\")")
        .nth(1)
        .expect("the escape chain")
        .split("\n    }")
        .next()
        .expect("body");
    assert!(
        escape.contains("if (editorContext)")
            && escape.contains("else if (reviewOpen)")
            && escape.contains("else if (inSession) activeSession = null;"),
        "editor, then review, then back to the list — an assignment, not a close: {escape}"
    );
}

// Scenario: Pedir una sesión nueva abre su pestaña y da el foco
// Scenario: Pedirla de nuevo enfoca, no duplica
// Scenario: Enviar convierte la pestaña en la sesión
// Scenario: Llegar es llegar a la pestaña nueva
// Scenario: Cerrar con borrador pide decisión
#[test]
fn a_new_session_is_born_as_a_tab_with_the_caret_already_in_it() {
    // The reducers are executed by `session-tabs.test.ts`; this pins that those
    // cases exist and that the shell consumes them rather than deciding inline.
    let tests = read("desktop/ui/tests/session-tabs.test.ts");
    for case in [
        "asking for a new session twice focuses the composer instead of opening a second",
        "sending turns the composer tab into the session's own, in place",
        "the composer tab counts against the cap like any other",
    ] {
        assert!(tests.contains(case), "the executed case is missing: {case}");
    }

    let app = app();
    // Asking opens or focuses ONE composer tab, inside the sessions view.
    let door = app
        .split("function openComposer(")
        .nth(1)
        .expect("the shell declares the door")
        .split(
            "
  }",
        )
        .next()
        .expect("body");
    assert!(
        door.contains("view = \"sessions\";")
            && door.contains("openTab(openSessions, NEW_SESSION_TAB)"),
        "the composer opens as a tab in the sessions view: {door}"
    );
    assert!(
        door.contains("sessions.tabs.full"),
        "and at the cap it refuses with the remedy named, like any other tab"
    );

    // The caret: the composer holds it while it is the tab in front, and lets
    // go when it is not — a hidden field taking the focus would type into what
    // nobody can see.
    let home = read("desktop/ui/src/lib/views/Home.svelte");
    assert!(
        home.contains("if (focused) box?.focus();"),
        "the composer takes the caret only while its tab is in front"
    );
    assert!(
        app.contains("focused={showSessions && tab.sessionId === activeSession}"),
        "and the shell tells it which one that is"
    );

    // Sending turns THIS tab into the session's: no second tab is opened.
    assert!(
        app.contains("onOpenSession={(sessionId) => adoptComposerTab(sessionId)}"),
        "the arrival adopts the composer tab"
    );

    // Arriving. A remembered `home` and a profile that remembered nothing both
    // land on the composer tab — `home` stays the identity of the door.
    assert!(
        app.contains("if (state.lastView === \"home\") openComposer();"),
        "a remembered `home` resolves to the composer tab"
    );
    assert!(
        app.contains(
            "} else {
        openComposer();
      }"
        ),
        "and a profile that remembered nothing lands there too"
    );

    // Closing it with an unsent instruction asks; empty, it just closes.
    let closer = app
        .split("function closeComposerTab")
        .nth(1)
        .expect("the shell declares the composer's closer")
        .split(
            "
  }",
        )
        .next()
        .expect("body");
    assert!(
        closer.contains("if (composerDirty) {") && closer.contains("discardComposer = true;"),
        "an unsent instruction is a decision, not a discard: {closer}"
    );
    assert!(
        closer.contains("closeSessionTab(NEW_SESSION_TAB);"),
        "and an empty composer closes without a question: {closer}"
    );
    assert!(
        app.contains("{#if discardComposer}") && app.contains("sessions.composer.discard.message"),
        "the decision is asked with the shared dialog"
    );
    assert!(
        home.contains("onDraftChange?.(text.trim() !== \"\");"),
        "and what makes it dirty is an instruction, not whitespace"
    );
}

// Scenario: La lista es la vista, no una pestaña
#[test]
fn the_renamed_scenario_replaces_the_old_one_in_the_living_truth() {
    // The rename guard of `migration.rs` does NOT reach here: it walks the
    // directories of `openspec/specs/`, and `gui-shell` was born after that
    // migration, so a SUPERSEDED entry there would be dead code. This is the
    // pin instead (sesiones-en-la-barra design D2).
    let root = repo_root();
    let old = "La lista es la primera pestaña y nunca se cierra";
    let new = "La lista es la vista, no una pestaña";
    let delta = root.join(".meltemi/changes/sesiones-en-la-barra/specs/gui-shell/spec.md");
    if delta.is_file() {
        // Still active: the delta is where the rename has to be declared, and
        // it has to restate the whole living block to be a legal MODIFIED.
        let text = std::fs::read_to_string(&delta).expect("the delta");
        assert!(
            text.contains("## MODIFIED Requirements")
                && text.contains("### Requirement: Varias sesiones abiertas a la vez en pestañas"),
            "the rename travels as a MODIFIED of the requirement that owns the sentence"
        );
        assert!(
            text.contains(new) && !text.contains(old),
            "the delta carries the new scenario and not the old one"
        );
        return;
    }
    // Archived: the living truth is what must have changed.
    let living = std::fs::read_to_string(root.join(".meltemi/specs/gui-shell/spec.md"))
        .expect("the living gui-shell spec");
    assert!(
        living.contains(new),
        "the living spec carries the renamed scenario"
    );
    assert!(
        !living.contains(old),
        "and no longer carries the one it replaced"
    );
}

// Scenario: La lista es la vista, no una pestaña
// Scenario: El estado de cada pestaña se lee sin color
#[test]
fn the_listing_is_the_view_and_every_tab_states_its_condition_in_words() {
    let tabs = read("desktop/ui/src/lib/components/SessionTabs.svelte");

    // Every tab stands for a session, and every one of them can be closed. The
    // listing is not among them: a tab that only took you to the page you were
    // already on was a control with nothing to do.
    let items = tabs
        .split("const items: TabItem[] = $derived(")
        .nth(1)
        .expect("the item list")
        .split(
            "
  );",
        )
        .next()
        .expect("body");
    assert!(
        items.starts_with(
            "
    tabs.map((tab) => {"
        ),
        "the items are the open sessions and nothing else: {items}"
    );
    assert!(
        items.contains("closable: true") && !items.contains("closable: false"),
        "every tab can be closed, because every tab is a session: {items}"
    );
    assert!(
        !tabs.contains("__list__") && !tabs.contains("sessions.tabs.list"),
        "no sentinel tab survives anywhere in the strip's vocabulary"
    );
    // With nothing in front the strip selects nothing, which is how the listing
    // gets to be what is on screen.
    assert!(
        tabs.contains("activeId={active}"),
        "the strip is handed the tab in front, or null when none is"
    );

    // Symbol and word, never colour alone — the badge that already covers all
    // five states, rather than a colour invented here. Inside a tab it runs
    // compact: the glyph shows, the word travels in the accessible name (see
    // `the_tab_spends_its_width_on_the_label`), which is the icon rule the
    // design system states as label visible OR accessible.
    assert!(
        tabs.contains("<StatusBadge state={shownState(info)} compact />"),
        "a tab states its session's condition with the shared badge"
    );
    assert!(
        tabs.contains("state,") && tabs.contains("$t((\"state.\" + shownState(info))"),
        "and the word it compressed is handed to the strip, not dropped"
    );
    assert!(
        tabs.contains("aria-label={$t(\"sessions.tabs.unread\""),
        "the unread count is a number with a name, not a coloured dot"
    );

    // Resolved against the FULL listing: a tab holding a session from another
    // project must not go blank after a project switch.
    assert!(
        tabs.contains("rowOf($allSessions,"),
        "a tab resolves its session against every session, not the scoped list"
    );
}

// Scenario: Una pestaña pertenece a un grupo y lo dice
// Scenario: Salir del grupo y el grupo que se queda vacío
// Scenario: Plegar guarda espacio, no trabajo
// Scenario: Plegar el grupo de la pestaña activa mueve la actividad
#[test]
fn a_tab_group_says_its_name_and_collapsing_never_closes_anything() {
    // The rules are executed by `tab-groups.test.ts`; this pins the cases and
    // that the surface routes through the module rather than deciding inline.
    let tests = read("desktop/ui/tests/tab-groups.test.ts");
    for case in [
        "a tab belongs to at most one group, and joining moves it",
        "the last tab leaving destroys the group, and the tab stays open",
        "collapsing hides tabs from the strip and closes none of them",
        "collapsing the active tab's group moves the activity to a visible tab",
    ] {
        assert!(tests.contains(case), "the executed case is missing: {case}");
    }

    let strip = read("desktop/ui/src/lib/components/TabStrip.svelte");
    // Colour identifies; the NAME is what the accessible name carries, so the
    // membership means something to whoever does not separate these hues. The
    // composition moved into `accessibleName` when the state's word joined it;
    // the guarantee did not move.
    assert!(
        strip.contains("aria-label={accessibleName(item)}"),
        "the tab's accessible name is composed in one place"
    );
    assert!(
        strip.contains("[item.state, item.group?.name].filter(Boolean)"),
        "a grouped tab carries its group's name in its accessible name"
    );
    assert!(
        strip.contains("class=\"swatch\"") && strip.contains("aria-hidden=\"true\""),
        "the colour swatch is decoration, announced to nobody"
    );
    // Collapsed, the group states its count as text, not as a shrunken bar.
    assert!(
        strip.contains("collapsedLabel({ name: group.name, size: group.size })"),
        "a collapsed group says how many tabs it is holding"
    );
    // Collapsing hides tabs from the strip; it never renders a close.
    assert!(
        strip.contains("{#if !group?.collapsed}"),
        "a collapsed group's members are hidden from the row"
    );

    let app = app();
    assert!(
        app.contains("tabGroups = forgetTab(tabGroups, sessionId)"),
        "closing a tab takes it out of its group, so an empty group can go"
    );
    let toggle = app
        .split("function toggleTabGroup")
        .nth(1)
        .expect("the collapse handler")
        .split("\n  }")
        .next()
        .expect("body");
    assert!(
        toggle.contains("setCollapsed(") && toggle.contains("activeSession = out.active"),
        "collapsing may move the activity, and it goes through the tested rule: {toggle}"
    );
    assert!(
        !toggle.contains("openSessions ="),
        "collapsing never touches the open set: {toggle}"
    );

    // Not persisted, like the tabs themselves — asserted by absence.
    let ui_state = read("desktop/ui/src/lib/ui-state.ts");
    assert!(
        !ui_state.contains("tabGroups") && ui_state.contains("workGroups: WorkGroups"),
        "only participant relationships persist, never visual tab groups"
    );
}

// Scenario: Muchas pestañas no producen un segundo renglón
// Scenario: Los controles aparecen solo cuando sobran pestañas
// Scenario: La pestaña activa nunca queda fuera de vista
#[test]
fn the_tab_strip_is_one_row_that_scrolls_when_it_has_to() {
    let strip = read("desktop/ui/src/lib/components/TabStrip.svelte");
    let styles = strip.split("<style>").nth(1).expect("styles");

    // One row, always. A tab whose row changes with the count is a tab the eye
    // cannot find again.
    let tabs_rule = styles
        .split("\n  .tabs {")
        .nth(1)
        .expect("the tabs rule")
        .split("\n  }")
        .next()
        .expect("body");
    assert!(
        tabs_rule.contains("flex-wrap: nowrap"),
        "the strip never wraps to a second row: {tabs_rule}"
    );
    assert!(
        tabs_rule.contains("overflow-x: auto") && tabs_rule.contains("min-width: 0"),
        "it scrolls instead, and can shrink below its content: {tabs_rule}"
    );

    // Shrink FIRST, scroll after: the tab keeps a floor so it still says
    // something, and that floor is a number a test can read.
    let tab_rule = styles
        .split("\n  .tab {")
        .nth(1)
        .expect("the tab rule")
        .split("\n  }")
        .next()
        .expect("body");
    assert!(
        tab_rule.contains("flex: 0 1 auto") && tab_rule.contains("min-width: var(--tab-min)"),
        "tabs shrink to a legible floor before the strip scrolls: {tab_rule}"
    );
    let numbers = read("desktop/ui/src/lib/tab-strip.ts");
    assert!(
        numbers.contains("MIN_TAB_PX = 96"),
        "the floor lives in the module the CSS agrees with"
    );
    // Agrees THROUGH the element, not by a second copy of the number: the strip
    // publishes what the module declares (piel-de-pestanas design D8).
    assert!(
        strip.contains("--tab-min: {MIN_TAB_PX}px"),
        "the element publishes the module's floor to the stylesheet"
    );

    // The controls exist ONLY while there is something to scroll, and each is
    // disabled at its end rather than vanishing under the pointer.
    assert_eq!(
        strip.matches("{#if overflowing}").count(),
        2,
        "both controls are conditional on real overflow"
    );
    assert!(
        strip.contains("disabled={!reach.left}") && strip.contains("disabled={!reach.right}"),
        "each control is disabled at its own end"
    );
    assert!(
        strip.contains("new ResizeObserver"),
        "overflow is measured, not assumed"
    );

    // The active tab is brought into view with `nearest`: it moves the minimum,
    // so a visible tab does not jump. Without it the ARIA arrows move focus off
    // screen and the user types into something they cannot see.
    assert!(
        strip.contains("scrollIntoView({ block: \"nearest\", inline: \"nearest\" })"),
        "the active tab is brought into view, moving the minimum"
    );
}

// Scenario: La activa se distingue por su forma
#[test]
fn the_active_tab_joins_its_panel_instead_of_wearing_an_accent() {
    let strip = read("desktop/ui/src/lib/components/TabStrip.svelte");
    let styles = strip.split("<style>").nth(1).expect("the strip's styles");
    let rule = |name: &str| {
        styles
            .split(&format!("\n  {name} {{"))
            .nth(1)
            .unwrap_or_else(|| panic!("the {name} rule"))
            .split("\n  }")
            .next()
            .expect("body")
            .to_owned()
    };

    // The strip is a layer of its own; without it the active tab has no darker
    // surface to rise from and both states sit a step apart on the panel.
    assert!(
        rule(".tabs").contains("background: var(--surface-2)"),
        "the strip carries its own layer"
    );
    let active = rule(".tab.active");
    assert!(
        active.contains("background: var(--surface)"),
        "the active tab takes the surface of the panel it governs: {active}"
    );
    // An accent border is the shape of a focused text field, not of a raised
    // tab. Selection is carried by surface and seam; the focus ring is a
    // separate thing and stays untouched.
    assert!(
        !active.contains("--accent"),
        "selection is not marked with an accent border: {active}"
    );
    assert!(
        rule(".tab").contains("border: 1px solid transparent"),
        "inactive tabs stop drawing a box each"
    );
    // The seam, drawn by composition alone.
    assert!(
        styles.contains(".tab.active::before") && styles.contains(".tab.active::after"),
        "the active tab has both feet"
    );
    // Read the declarations, not the prose: a comment naming what the rule
    // avoids must not read as the rule using it.
    let mut code = String::new();
    let mut rest = styles;
    while let Some((before, after)) = rest.split_once("/*") {
        code.push_str(before);
        rest = after.split_once("*/").map(|(_, tail)| tail).unwrap_or("");
    }
    code.push_str(rest);
    assert!(
        code.matches("radial-gradient").count() >= 2
            && !code.contains("mask-composite")
            && !code.contains("@property"),
        "the curve stays inside the cross-webview budget"
    );
}

// Scenario: Se pide atención cuando un permiso queda esperando
// Scenario: Con la ventana al frente no se pide atención
// Scenario: Una compuerta que espera pide atención
// Scenario: Una sesión que termina pide atención
// Scenario: Lo mismo no se pide dos veces
// Scenario: El motivo viaja, el contenido no
// Scenario: El permiso se pide cuando hay algo que decir
// Scenario: Sin permiso, se dice y no se finge
// Scenario: El aviso se puede apagar
// Scenario: Un turno que termina pide atención
// Scenario: Una clase apagada no avisa
#[test]
fn the_surface_claims_attention_and_says_what_happened() {
    // The rules are executed by `attention.test.ts`; this pins the cases and
    // that the surface routes through the module rather than deciding inline.
    let cases = read("desktop/ui/tests/attention.test.ts");
    for case in [
        "with the window in front nothing is raised",
        "a waiting permission is raised when the window is behind",
        "a gate and a session end are raised too, not only permissions",
        "the same moment is not announced twice",
        "a burst becomes one moment with a count",
        "switched off, nothing is raised",
        "no turn text ever leaves the window",
        "a turn that finishes is raised when the window is behind, naming who finished",
        "a turn finished when a session that worked comes to wait for the next instruction",
        "a session that starts waiting, or says again where it stands, finished nothing",
        "each session has its own moment outside the window too",
    ] {
        assert!(cases.contains(case), "the executed case is missing: {case}");
    }

    // The module cannot leak turn text because it never receives any: what it
    // takes is a reason, a count and a subject the surface composes. Pinned by
    // shape, which is stronger than a promise not to pass prose.
    let module = read("desktop/ui/src/lib/attention.ts");
    assert!(
        module.contains(
            "export type Reason = \"permission\" | \"gate\" | \"session\" | \"turn\" | \"expired\";"
        ),
        "the moments a person is needed are the module's whole vocabulary"
    );
    assert!(
        !module.contains("prompt") && !module.contains("transcript"),
        "the module has no notion of turn text at all"
    );

    let stores = read("desktop/ui/src/lib/stores.ts");
    // Every moment routes through it: what waits, a gate, a turn that
    // finished or a session that left life, and a permission that was lost.
    for moment in [
        "reason: \"permission\"",
        "reason: \"gate\"",
        "reason: what === \"turn\" ? \"turn\" : \"session\"",
        "reason: \"expired\"",
    ] {
        assert!(stores.contains(moment), "the surface announces {moment}");
    }
    // A finished turn and an ended session are read from the state every
    // session affirms, on its transition and nowhere else.
    assert!(
        stores.contains("sayWhatHappened(patched[at], sessionMoment(known[at].state, state));"),
        "what a change of state means is decided from the transition"
    );
    // Each class answers to its own switch, and what waits keeps saying it
    // when another class is off.
    assert!(
        stores.contains(
            "enabled: classOn(noticeSettings(get(uiState)), CLASS_OF[moment.reason], \"outside\"),"
        ),
        "a class the person switched off says nothing outside"
    );
    // What travels outside is who and where, never the session's title.
    let outside = stores
        .split("const outside = waitingTransitions(waitingBefore, now, null).raise;")
        .nth(1)
        .and_then(|rest| {
            rest.split("for (const { sessionId, count } of change.raise)")
                .next()
        })
        .expect("what is said outside about a queue that grew");
    assert!(
        outside.contains("who: owner && agentNameOf(owner),")
            && !outside.contains("title")
            && !outside.contains("sessionName("),
        "outside the window a session is named by its agent and its project: {outside}"
    );
    // Asked at the first real moment, not at startup.
    assert!(
        stores.contains("if (!granted) granted = (await requestPermission())"),
        "the OS permission is requested when there is something to say"
    );
    assert!(
        !stores.contains("void requestPermission()"),
        "and never eagerly on boot"
    );
    // A refusal or a missing service is recorded as what it is, and nothing is
    // logged as notified that the system did not deliver.
    assert!(
        stores.contains("noticesBlocked.set(\"denied\")")
            && stores.contains("noticesBlocked.set(\"unavailable\")"),
        "silence is declared with its reason"
    );
    let denied = stores
        .split("noticesBlocked.set(\"denied\");")
        .nth(1)
        .expect("the denied branch")
        .split('}')
        .next()
        .expect("its body");
    assert!(
        denied.contains("return"),
        "a denied permission stops before sending: {denied}"
    );
    // And the choice is persisted, so turning it off stays off: "nothing" is
    // one of the media, and the switch older files carry is kept in step. With
    // no medium no class says anything outside, which `classOn` decides.
    let ui = read("desktop/ui/src/lib/ui-state.ts");
    assert!(
        ui.contains("noticesEnabled: boolean")
            && ui.contains(
                "persist({ ...get(store), noticeMedium: medium, noticesEnabled: medium !== \"none\" });"
            ),
        "the notices can be turned off and stay off"
    );
    let chosen = read("desktop/ui/src/lib/notice-settings.ts");
    assert!(
        chosen.contains("if (where === \"outside\" && settings.medium === \"none\") return false;"),
        "and the surface asks the choice, not a default"
    );
}

// Scenario: La flota vacía se dice antes de fallar
// Scenario: El menú vacío abre la flota
// Scenario: El reconocimiento se dice una vez
#[test]
fn the_first_arrival_says_what_the_fleet_has_before_a_send_refuses() {
    let home = read("desktop/ui/src/lib/views/Home.svelte");

    // Proactive, not reactive: the face of the chip warns before the send is
    // refused, the same treatment the project chip gives a missing folder.
    assert!(
        home.contains("const noFleet = $derived(agents.length > 0 && launchable.length === 0)")
            && home.contains("home.agent.none"),
        "an empty fleet is said on the chip's face"
    );
    // In the warning tone, not only in words: the smoke on the binary found
    // the label said it while the chip looked like every other one.
    assert!(
        home.contains("tone={refusal || noFleet ? \"warn\" : \"plain\"}"),
        "the empty fleet warns in tone as well as in words"
    );
    let chip = read("desktop/ui/src/lib/components/Chip.svelte");
    let warn_rule = chip
        .split(".face.warn {")
        .nth(1)
        .and_then(|rest| rest.split('}').next())
        .unwrap_or_default();
    assert!(
        warn_rule.contains("max-width: none"),
        "and a warning is never cut to its first words: {warn_rule}"
    );
    // And the unresolvable default stops being offered as a choice.
    assert!(
        home.contains("{:else if !noFleet}"),
        "the default is not offered when nothing can resolve it"
    );

    // The hint named the fleet; now it opens it.
    assert!(
        home.contains("home.agent.seeFleet") && home.contains("onOpenFleet?.()"),
        "the empty menu can go where it points"
    );
    let app = read("desktop/ui/src/App.svelte");
    assert!(
        app.contains("onOpenFleet={() => navigate(\"fleet\")}"),
        "and the shell wires that exit to its own navigation"
    );

    // Said once and remembered, so it is a greeting rather than a badge.
    assert!(
        home.contains("home.agent.detected") && home.contains("markFleetGreeted()"),
        "the recognition is said on the first arrival that has something to launch"
    );
    let state = read("desktop/ui/src/lib/ui-state.ts");
    assert!(
        state.contains("fleetGreeted: boolean") && state.contains("fleetGreeted: false"),
        "and it is remembered, so the next window does not repeat it"
    );
}

// Scenario: El compositor abierto no muestra su id
#[test]
fn the_composer_tab_is_named_in_words_everywhere() {
    // The smoke on the binary read «Registro de la sesión · __new__» in the
    // breadcrumb and «__new__» in the open list: both cut the tab's id to eight
    // characters without knowing the composer's marker.
    let app = read("desktop/ui/src/App.svelte");
    assert!(
        app.contains("if (inSession && activeSession === NEW_SESSION_TAB) {\n      return [root, $t(\"nav.open.newSession\")];")
            && app.contains("if (inSession && activeSession === NEW_SESSION_TAB) return $t(\"nav.open.newSession\");"),
        "the breadcrumb and the title name the composer, not a transcript"
    );
    let bar = read("desktop/ui/src/lib/components/Sidebar.svelte");
    assert!(
        bar.contains("sessionId === NEW_SESSION_TAB\n            ? $t(\"nav.open.newSession\")"),
        "the open list names the composer as the strip does"
    );
    assert!(
        !bar.contains("row.sessionId.slice(0, 8)"),
        "no row composes its own fallback: the label is decided once"
    );
    let strip = read("desktop/ui/src/lib/components/SessionTabs.svelte");
    assert!(
        strip.contains("$t(\"nav.open.newSession\")"),
        "the same words as the strip"
    );
}

// Scenario: El consumo medido se muestra
// Scenario: Sin medición no se inventa un cero
#[test]
fn the_bar_reports_measured_consumption_or_none_at_all() {
    let bar = read("desktop/ui/src/lib/components/StatusBar.svelte");
    // Measured: shown. The condition is the total's truthiness, so a zero
    // total never reaches the first branch.
    assert!(
        bar.contains("{#if $usageToday?.total}") && bar.contains("status.usage"),
        "measured consumption is shown"
    );
    // Unmeasured consumption has no segment in the compact bar.
    assert!(
        bar.contains("{#if $usageToday?.total}") && !bar.contains("status.usage.unreported"),
        "unmeasured usage adds neither a number nor a placeholder to the bar"
    );

    let store = read("desktop/ui/src/lib/stores.ts");
    // The store keeps `null` distinct from zero, which is the whole point:
    // ACP carries no usage for levels 1 and 2, so most sessions measure
    // nothing and a zero would be a claim about them.
    assert!(
        store.contains("usageToday = writable<{ total?: number; unreported: number } | null>"),
        "nothing-to-say is a state of its own, not a zero"
    );
    assert!(
        store.contains("granularity: \"day\"") && store.contains("coverage.unreportedSessions"),
        "the day's totals come with the coverage that qualifies them"
    );
    // Refreshed by events, never by a clock.
    assert!(
        store.contains("event.event?.type === \"session_ended\"")
            && !store.contains("setInterval(() => void refreshUsage"),
        "the figure refreshes when a session ends, not on a timer"
    );
}

// Scenario: La barra nombra el proyecto y la compuerta que espera
// Scenario: Sin compuerta pendiente, la barra dice cuántas changes hay
// Scenario: Las sesiones que trabajan se distinguen de las que esperan
// Scenario: Un segmento lleva a su vista
// Scenario: Al estrecharse, lo último que se cae
#[test]
fn the_status_bar_says_what_is_being_worked_on_and_what_waits() {
    let bar = read("desktop/ui/src/lib/components/StatusBar.svelte");

    // Context: the project, by its short name, with the full path in the
    // tooltip — the pattern the sidebar already uses.
    assert!(
        bar.contains("projectName($activeProject)") && bar.contains("title={$activeProject}"),
        "the bar names the project and keeps its path within reach"
    );

    // The gate is a property of a CHANGE. The bar names the one asking for a
    // decision, and falls back to the count when none is.
    assert!(
        bar.contains("gateWaiting($changes)") && bar.contains("status.gate"),
        "the bar names the change that asks for a decision"
    );
    assert!(
        bar.contains("status.changes"),
        "and says how many are active when none asks"
    );
    // Pinned by the negative: a gate must never be dressed as a session state,
    // which the contract does not have.
    assert!(
        !bar.contains("waiting_gate") && !bar.contains("\"gate\" as SessionState"),
        "the gate is never a session state"
    );

    // Two counts, because working and waiting-on-you are different facts.
    assert!(
        bar.contains("status.working") && bar.contains("status.waiting"),
        "sessions that work are counted apart from those waiting on a decision"
    );
    assert!(
        bar.contains("s.state === \"waiting_permission\"")
            .then_some(true)
            .is_some(),
        "and the split uses the states the contract actually has"
    );

    // Segments lead somewhere, through the shell's own navigation.
    assert!(
        bar.contains("onNavigate")
            && bar.contains("go(\"sessions\")")
            && bar.contains("go(\"project\")"),
        "a segment leads to the view that owns what it names"
    );
    let app = read("desktop/ui/src/App.svelte");
    assert!(
        app.contains(
            "<StatusBar\n      onGate={openGate}\n      onNavigate={navigate}\n      onOpenSession="
        ),
        "and the shell hands it its own navigation, and its own door into a session"
    );

    // The declared order of yielding width, and what never yields.
    let styles = bar.split("<style>").nth(1).expect("the bar's styles");
    let order: Vec<usize> = [
        ".usage {\n      display: none",
        ".activity { display: none",
        ".project {\n      display: none",
    ]
    .iter()
    .map(|needle| {
        styles
            .find(needle)
            .unwrap_or_else(|| panic!("missing rule: {needle}"))
    })
    .collect();
    assert!(
        order[0] < order[1] && order[1] < order[2],
        "width is given up in the declared order: usage, activity, project"
    );
    for never in [".ok {\n      display: none", ".warn {\n      display: none"] {
        assert!(
            !styles.contains(never),
            "connection and pending decisions never yield: {never}"
        );
    }
}

// Scenario: El pensamiento se ve mientras el turno corre
// Scenario: Plegarlo a mano no se deshace solo
// Scenario: Sin pensamiento no hay sección
#[test]
fn the_thinking_of_a_turn_in_flight_is_shown_while_it_happens() {
    let detail = read("desktop/ui/src/lib/views/SessionDetail.svelte");
    // Open while the turn runs, folded when it closes.
    assert!(
        detail.contains("<details class=\"thought\" open={!item.closed}>"),
        "the thinking is open while its turn is in flight"
    );
    // And folding it by hand survives the next chunk, because the expression
    // does not change while the turn runs and Svelte only writes an attribute
    // when its value changes. If that ever became a boolean recomputed per
    // chunk, a user who folded it would have it reopened under their eyes.
    assert!(
        !detail.contains("open={thoughtOpen") && !detail.contains("open={true}"),
        "the open state follows the turn, not a per-chunk recomputation"
    );

    // Nothing is drawn for a turn that emitted no thinking: the block only
    // exists inside the branch that has a thought part.
    let branch = detail
        .split("part.kind === \"thought\"")
        .nth(1)
        .expect("the thought branch")
        .split("{:else if")
        .next()
        .expect("its body");
    assert!(
        branch.contains("part.text"),
        "the block renders the thought it was given: {branch}"
    );
    assert!(
        !detail.contains("conv.thinkingPlaceholder") && !detail.contains("conv.noThought"),
        "no placeholder stands in for thinking that never arrived"
    );

    // The chain that feeds it is the one that already streams: chunks of the
    // same kind accumulate rather than replacing each other.
    let fold = read("desktop/ui/src/lib/conversation.ts");
    assert!(
        fold.contains("last.text += part.text"),
        "consecutive chunks grow the same part, which is what makes it live"
    );
}

// Scenario: Detener desde el compositor
// Scenario: Un verbo, dos accesos
/// Source with `//` and `/* */` comments removed. Prose that names a thing is
/// not the same as code that handles it, and more than one guard in this file
/// has been satisfied by its own explanation.
fn strip_comments(source: &str) -> String {
    let mut out = String::with_capacity(source.len());
    let mut rest = source;
    loop {
        let line = rest.find("//");
        let block = rest.find("/*");
        match (line, block) {
            (None, None) => {
                out.push_str(rest);
                return out;
            }
            (Some(at), None) => {
                out.push_str(&rest[..at]);
                rest = rest[at..].find('\n').map_or("", |nl| &rest[at + nl..]);
            }
            (None, Some(at)) => {
                out.push_str(&rest[..at]);
                rest = rest[at..]
                    .find("*/")
                    .map_or("", |end| &rest[at + end + 2..]);
            }
            (Some(l), Some(b)) if l < b => {
                out.push_str(&rest[..l]);
                rest = rest[l..].find('\n').map_or("", |nl| &rest[l + nl..]);
            }
            (Some(_), Some(b)) => {
                out.push_str(&rest[..b]);
                rest = rest[b..].find("*/").map_or("", |end| &rest[b + end + 2..]);
            }
        }
    }
}

// Scenario: La pregunta aparece en el compositor y se contesta con teclado
// Scenario: La pregunta aparece sin mover nada
// Scenario: Muchas opciones se desplazan dentro del listado
// Scenario: La salida de texto libre dice lo que hará
#[test]
fn a_question_is_answered_in_the_composer_without_moving_anything() {
    let detail = read("desktop/ui/src/lib/views/SessionDetail.svelte");
    let code = strip_comments(&detail);

    // In the composer, and it decides through the SAME verb the tray uses:
    // another access to one queue, never a second one.
    let composer = code
        .split(r#"<div class="composer""#)
        .nth(1)
        .expect("the composer");
    assert!(
        composer.contains("<PermissionAsk") && composer.contains("item={waitingOn}"),
        "the question and its options are in the composer: {composer}"
    );
    assert!(
        code.contains("await decidePending(waitingOn.requestId, optionId, rule)")
            && read("desktop/ui/src/lib/views/Permissions.svelte")
                .contains("await decidePending(requestId, optionId, persistRule)")
            && read("desktop/ui/src/lib/stores.ts").contains(r#"("permission/decide""#),
        "the composer and tray use the shared permission RPC"
    );
    assert_eq!(
        code.matches("decidePending(").count(),
        1,
        "one call site, so there is one queue"
    );

    // Keyboard: arrows, Enter on the button it is on, and digits for the list a
    // person learns — with the focus on the question, because everywhere else the
    // digits change the view.
    let ask = read("desktop/ui/src/lib/components/PermissionAsk.svelte");
    assert!(
        ask.contains("ArrowDown") && ask.contains("/^[1-9]$/") && ask.contains("{onkeydown}"),
        "the options are walked and chosen from the keyboard"
    );
    assert!(
        !ask.contains("svelte:window"),
        "a key pressed anywhere else decides nothing"
    );

    // No animation of layout. The rule is standing, not new: nothing moves
    // under the cursor while a permission is being decided.
    let styles = ask.split("<style>").nth(1).expect("the styles");
    assert!(
        styles.contains("transition: none !important") && !styles.contains("animation"),
        "the question appears at once: {styles}"
    );

    // Bounded, with a scroll of its own — never the panel's.
    assert!(
        styles.contains("max-height: 11rem") && styles.contains("overflow: auto"),
        "a long change scrolls inside itself rather than growing the composer: {styles}"
    );

    // The escape says what it really does, and does not claim to answer.
    let messages = read("desktop/ui/src/lib/messages.ts");
    for key in ["ask.free", "conv.ask.up", "conv.ask.relayPlaceholder"] {
        assert_eq!(
            messages.matches(&format!("\"{key}\":")).count(),
            2,
            "`{key}` is written in both languages"
        );
    }
    assert!(
        !messages.contains("conv.ask.answerHint"),
        "there is no wording for answering with text, because the protocol carries none"
    );
    let escape = strip_comments(&read("desktop/ui/src/lib/views/SessionDetail.svelte"))
        .split("async function answerFreely")
        .nth(1)
        .expect("the escape")
        .split(
            "
  }",
        )
        .next()
        .expect("its body")
        .to_string();
    assert!(
        escape.contains("direct(true)"),
        "the escape interrupts and relays, which is what its label promises: {escape}"
    );
    assert!(
        !escape.contains("updatedInput") && !escape.contains("answer:"),
        "and it does not pretend to carry an answer the wire cannot take: {escape}"
    );
}

// Scenario: El compositor no muere al terminar el turno
// Scenario: Esperar no enciende el indicador de trabajo
#[test]
fn a_waiting_session_keeps_its_composer_and_leaves_the_ring_dark() {
    let detail = strip_comments(&read("desktop/ui/src/lib/views/SessionDetail.svelte"));

    // The composer sends (rather than resumes) for every ALIVE state, and the
    // list of alive states is no longer written here — it is derived from the
    // contract's own answer, so a session waiting for its next instruction gets
    // a working composer without this file naming it.
    assert!(
        detail.contains("const LIVE = (Object.keys(LIVE_STATE) as SessionState[]).filter(isLive)"),
        "the composer takes its notion of alive from the one place that decides it"
    );
    let shared = strip_comments(&read("desktop/ui/src/lib/session-state.ts"));
    assert!(
        shared.contains("waiting_instruction: true"),
        "and waiting for an instruction is alive: {shared}"
    );

    // Alive means SEND, and `resumes` is the negation — so a waiting session is
    // never offered "Resume", which would relaunch a subprocess already running.
    // A paused conversation is continued like one that resumes
    // (conversacion-que-continua D5).
    assert!(
        detail.contains("const resumes = $derived(")
            && detail.contains(
                "!LIVE.includes(session.state) && (session.pause !== undefined || session.resumable)"
            ),
        "resuming is offered only where the session is NOT alive"
    );

    // And the ring stays dark, by construction: it is a literal comparison
    // against the two states where an agent is actually running, not the LIVE
    // list beside it. Waiting is not working.
    let working = detail
        .split("const working = $derived(")
        .nth(1)
        .expect("the composer decides when it looks busy")
        .split(");")
        .next()
        .expect("the derivation closes");
    assert!(
        working.contains("\"active\"") && working.contains("\"starting\""),
        "the ring spins for a running turn: {working}"
    );
    assert!(
        !working.contains("waiting_instruction") && !working.contains("LIVE"),
        "and not for a session that is merely alive: {working}"
    );
}

// Scenario: Ninguna superficie omite el estado de espera
#[test]
fn every_session_state_is_declared_by_every_surface_that_shows_state() {
    // The compiler catches THREE sites when a state is added: one `match` in
    // the TUI and two `Record<SessionState, …>` here. Everything else that
    // paints a session state is a positive list or a `default:` arm, and will
    // accept a sixth state in silence and paint it as "ended" or as nothing.
    // This is the guard for those.
    let contract = read("proto/meltemi-proto/src/lib.rs");
    let block = contract
        .split("pub enum SessionState {")
        .nth(1)
        .expect("the contract declares session states")
        .split('}')
        .next()
        .expect("the enum closes");
    let states: Vec<String> = block
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with("///") && !l.starts_with("//"))
        .filter_map(|l| l.strip_suffix(','))
        .map(|name| {
            let mut snake = String::new();
            for (index, character) in name.char_indices() {
                if character.is_uppercase() && index > 0 {
                    snake.push('_');
                }
                snake.extend(character.to_lowercase());
            }
            snake
        })
        .collect();
    assert!(
        states.len() >= 5 && states.contains(&"waiting_instruction".to_string()),
        "the enum was parsed: {states:?}"
    );

    // Every surface that maps a state to something a human reads, with comments
    // STRIPPED — a state named only in prose is a state the code does not
    // handle, and a guard a comment can satisfy guards nothing.
    let surfaces: &[(&str, &str)] = &[
        (
            "desktop/ui/src/lib/components/StatusBadge.svelte",
            "the badge's glyph and tone",
        ),
        (
            "desktop/ui/src/lib/components/Sidebar.svelte",
            "the sidebar's leaf",
        ),
        (
            "desktop/ui/src/lib/session-state.ts",
            "the one place that decides what alive means",
        ),
    ];
    for (path, what) in surfaces {
        let text = strip_comments(&read(path));
        for state in &states {
            assert!(
                text.contains(state.as_str()),
                "{what} ({path}) never names `{state}` in code — a state it does not name is a state it paints wrong"
            );
        }
    }

    // And nothing keeps its own private idea of which states are alive: four
    // independent positive lists is how they drift.
    for (path, what) in [
        ("desktop/ui/src/lib/tree.ts", "the project tree"),
        (
            "desktop/ui/src/lib/views/Sessions.svelte",
            "the session table",
        ),
        (
            "desktop/ui/src/lib/components/Sidebar.svelte",
            "the sidebar counter",
        ),
    ] {
        let text = strip_comments(&read(path));
        assert!(
            text.contains("isLive("),
            "{what} ({path}) asks the shared predicate instead of listing states itself"
        );
    }

    // And both languages have the word, because a glyph alone is exactly what
    // the accessibility rule forbids.
    let messages = read("desktop/ui/src/lib/messages.ts");
    for state in &states {
        assert_eq!(
            messages.matches(&format!("\"state.{state}\":")).count(),
            2,
            "`state.{state}` is written in both languages"
        );
    }

    // The TUI's own vocabulary, whose `match` IS exhaustive — so what is checked
    // here is that the state got a distinct glyph rather than borrowing one that
    // already means something else.
    let render = read("tui/src/shell/render.rs");
    assert!(
        render.contains(
            "SessionState::WaitingInstruction => (
            glyphs::IDLE,"
        ),
        "the TUI gives waiting its own glyph, not the working or permission one"
    );
    let glyphs = read("tui/src/shell/glyphs.rs");
    assert!(
        glyphs.contains("pub const IDLE: Glyph") && glyphs.contains("IDLE, ENDED"),
        "and IDLE joined the audited table, which is the only thing that reads it"
    );
}

// Scenario: Ctrl+Enter despacha cuando la sesión espera
// Scenario: Ctrl+Shift+Enter encola y nunca interrumpe
// Scenario: Ctrl+Enter mientras trabaja avisa antes y releva
// Scenario: Con el compositor vacío no hay nada que relevar
// Scenario: Los acordes viejos no se pisan
// Scenario: Enter envía cuando la sesión espera
// Scenario: Enter inicia la sesión nueva
// Scenario: Enter con un turno en vuelo encola
// Scenario: El campo dice lo que hará la tecla
#[test]
fn the_sending_keys_say_what_they_do() {
    let detail = read("desktop/ui/src/lib/views/SessionDetail.svelte");
    let keys = detail
        .split("function onDraftKeydown")
        .nth(1)
        .expect("the composer's key handler")
        .split(
            "
  }",
        )
        .next()
        .expect("body");

    // What a press means is read in one module, whose own test executes it; a
    // press it does not claim stays with the field, the line break included.
    assert!(
        keys.contains("const act = sendAct(event);") && keys.contains("if (!act) return;"),
        "the composer reads its keys where every composer does: {keys}"
    );
    // Only the dispatching chord may interrupt, and only when there is a turn to
    // relay and something to relay with, which is what `relays` answers. Enter
    // and the queueing chord reach the same call without it.
    assert!(
        keys.contains("void direct(act === \"dispatch\" && relays);")
            && !keys.contains("direct(true)"),
        "Enter queues behind a turn in flight and never interrupts it: {keys}"
    );
    // The pair of buttons is drawn under the SAME answer, so the keys and the
    // labels cannot disagree about what the chord will do.
    assert!(
        detail.contains("{#if relays}"),
        "the labels are drawn from the same condition the keys read"
    );
    // And the empty field says which of the two it will be, in the state the
    // session is in; with a question open, how to reach it.
    assert!(
        detail.contains(
            "$t(waitingOn ? \"conv.ask.up\" : working ? \"composer.newline.queue\" : \"composer.newline\")"
        ),
        "the field never says it sends when it queues"
    );
    // With a turn in flight, nothing is labelled "Send" — which is what keeps
    // `conversational-session`'s "sending does not interrupt" literally true.
    let row = detail
        .split("<div class=\"turnActions\">")
        .nth(1)
        .expect("the composer's row")
        .split("</div>")
        .next()
        .expect("its body");
    let in_flight = row
        .split("{#if relays}")
        .nth(1)
        .expect("the in-flight pair")
        .split("{:else if canSend}")
        .next()
        .expect("the pair closes");
    assert!(
        !in_flight.contains("$t(\"home.send\")"),
        "with a turn in flight no control is called Send: {in_flight}"
    );
    // Both carry their chord where the eye is: the shortcut keeps its
    // affordance rather than living only in a help screen.
    assert!(
        in_flight.contains("$t(\"conv.chord.queue\")")
            && in_flight.contains("$t(\"conv.chord.dispatch\")"),
        "each control says which chord performs it: {in_flight}"
    );

    // The older chords are not trodden on. The palette runs its command on the
    // plain chord only, so the queueing chord does not mean two things
    // depending on where the focus is.
    let palette = read("desktop/ui/src/lib/components/Palette.svelte");
    assert!(
        palette.contains("(event.ctrlKey || event.metaKey) && !event.shiftKey"),
        "the palette answers the plain chord and leaves the other alone"
    );
    // And the new-session composer sends on all of them, because there is no
    // turn behind which to queue.
    let home = read("desktop/ui/src/lib/views/Home.svelte");
    assert!(
        home.contains(
            "if (!sendAct(event)) return;\n    event.preventDefault();\n    void send();"
        ),
        "a new session starts on any sending key"
    );

    // `help.keys` names them, in both languages.
    let catalog = read("desktop/ui/src/lib/messages.ts");
    for named in [
        "Ctrl+Enter despachar ahora · Ctrl+Shift+Enter encolar",
        "Ctrl+Enter dispatch now · Ctrl+Shift+Enter queue",
    ] {
        assert!(
            catalog.contains(named),
            "the help names the chords: {named}"
        );
    }
}

// Scenario: Interrumpir y enviar se ofrece con texto y sesión trabajando
// Scenario: Sin texto no hay nada que relevar
#[test]
fn interrupting_and_sending_sits_beside_the_send_that_queues() {
    let detail = read("desktop/ui/src/lib/views/SessionDetail.svelte");
    let row = detail
        .split("<div class=\"turnActions\">")
        .nth(1)
        .expect("the composer's row")
        .split("</div>")
        .next()
        .expect("its body");

    // The condition moved into a named derived so the keys and the labels are
    // drawn from ONE answer; the guard it expresses is unchanged
    // (sesiones-en-la-barra design D5).
    let relay = detail
        .split("const relays = $derived(")
        .nth(1)
        .expect("the relay control and its guard")
        .split(");")
        .next()
        .expect("the guard closes");
    assert!(
        row.contains("{#if relays}") && row.contains("class=\"primary relay\""),
        "interrupting is offered in the composer, beside the send that queues: {row}"
    );
    assert!(
        row.contains("$t(\"conv.queue\")"),
        "and the queueing send is the one beside it, named for what it does: {row}"
    );
    // With text, and only with text: an empty box has nothing to relay with,
    // and offering it there would promise an action the daemon must refuse.
    assert!(
        relay.contains("draft.trim() !== \"\""),
        "not offered with an empty composer: {relay}"
    );
    // While a turn is RUNNING — narrower than the stop beside it, which stays
    // offered while the session waits on a decision.
    assert!(
        relay.contains("canSend && session && WORKING.includes(session.state)"),
        "offered while a turn runs, not merely while the session is alive: {relay}"
    );
    assert!(
        detail.contains("const WORKING = [\"active\", \"starting\"]"),
        "and `working` excludes waiting on your own decision"
    );

    // It is a different verb from stopping the session, which keeps its
    // confirmation. Interrupting has none: what it costs is the turn, and the
    // session survives.
    assert!(
        !relay.contains("confirmCancel"),
        "interrupting is not stopping and does not borrow its confirmation: {relay}"
    );
    assert!(
        row.contains("class=\"ghost destructive stop\""),
        "stopping is still there, unchanged: {row}"
    );

    // The three outcomes read differently. Relayed says a turn was stopped;
    // queued still says the turn was left alone.
    assert!(
        detail.contains("conv.relayed") && detail.contains("conv.queued"),
        "queued and relayed are told apart in the composer's own words"
    );
    let messages = read("desktop/ui/src/lib/messages.ts");
    for key in ["conv.relay", "conv.relayHint", "conv.relayed"] {
        assert_eq!(
            messages.matches(&format!("\"{key}\":")).count(),
            2,
            "`{key}` is written in both languages"
        );
    }
}

#[test]
fn stopping_is_within_reach_of_the_box_you_type_in() {
    let detail = read("desktop/ui/src/lib/views/SessionDetail.svelte");
    let row = detail
        .split("<div class=\"turnActions\">")
        .nth(1)
        .expect("the composer's row")
        .split("</div>")
        .next()
        .expect("its body");
    assert!(
        row.contains("class=\"ghost destructive stop\"") && row.contains("confirmCancel = true"),
        "the composer offers stopping beside the send: {row}"
    );
    // Offered while the session is alive — `LIVE`, which includes waiting on a
    // decision, because stopping there is legitimate. Unlike the light, whose
    // condition is narrower on purpose.
    assert!(
        row.contains("LIVE.includes(session.state)"),
        "stopping stays offered while a session waits on a decision: {row}"
    );

    // One verb, two accesses: both open the SAME confirmation, and the
    // header's access is not removed in the process.
    assert_eq!(
        detail.matches("confirmCancel = true").count(),
        2,
        "the working and idle actions share one confirmation"
    );
    assert_eq!(
        detail.matches("<ConfirmDialog").count(),
        1,
        "and both go through a single confirmation, not one each"
    );
    assert!(
        detail.contains("method: \"session/cancel\""),
        "against the verb that already exists"
    );
}

// Scenario: El compositor se enciende mientras el agente trabaja
// Scenario: La luz se apaga cuando la sesión espera una decisión
// Scenario: Sin movimiento, el estado se sigue diciendo
#[test]
fn the_composer_says_an_agent_is_working_and_stops_saying_it_when_it_is_not() {
    for view in [
        "desktop/ui/src/lib/views/Home.svelte",
        "desktop/ui/src/lib/views/SessionDetail.svelte",
    ] {
        let source = read(view);
        let styles = source.split("<style>").nth(1).unwrap_or(&source);

        // Transform only, and its own layer: nothing moves because something
        // is working.
        assert!(
            styles.contains("animation: composer-wind")
                && styles.contains("@keyframes composer-wind"),
            "{view} runs the ambient indicator"
        );
        let frames = styles
            .split("@keyframes composer-wind")
            .nth(1)
            .expect("the keyframes")
            .split("\n  }\n")
            .next()
            .expect("body");
        for animated in ["width:", "height:", "margin", "padding", "top:", "left:"] {
            assert!(
                !frames.contains(animated),
                "{view} animates layout through {animated}: {frames}"
            );
        }
        assert!(
            frames.matches("transform:").count() == 2,
            "the loop turns and does nothing else: {frames}"
        );

        // Removed under reduced motion, not left frozen: the global switch
        // shortens durations and cannot clear a painted background.
        let reduced = styles
            .split("@media (prefers-reduced-motion: reduce)")
            .nth(1)
            .unwrap_or_else(|| panic!("{view} has no reduced-motion branch of its own"))
            .split("\n  }\n")
            .next()
            .expect("body");
        assert!(
            reduced.contains(".wind") && reduced.contains("display: none"),
            "{view} withdraws the light rather than freezing it: {reduced}"
        );

        // It wears the brand, which the design system now allows for this one
        // thing, and nothing else in the file claims that exception.
        assert!(
            styles.contains("var(--mel-aegean)") && styles.contains("var(--mel-wind)"),
            "{view} paints the gradient from the brand tokens"
        );
    }

    // And the condition: the detail lights on work, never on `LIVE`, which
    // includes waiting on the user.
    let detail = read("desktop/ui/src/lib/views/SessionDetail.svelte");
    assert!(
        detail.contains("session?.state === \"active\" || session?.state === \"starting\"")
            && detail.contains("class:busy={working}"),
        "the light follows the agent working, not the session being alive"
    );
    assert!(
        !detail.contains("class:busy={canSend}") && !detail.contains("class:busy={LIVE"),
        "a session waiting on a decision must not look like one that is working"
    );
    // The amendment that allows all this is written down, not assumed.
    let system = read("docs/ux/design-system.md");
    assert!(
        system.contains("### Ambient working indicator") && system.contains("removed, not frozen"),
        "the design system carries the amendment this change relies on"
    );
}

// ---- motion vocabulary (senales-de-vida) ------------------------------------

/// The named animations the motion vocabulary allows (senales-de-vida D2).
const MOTION_NAMES: &[&str] = &["composer-wind", "arrive", "skeleton-pulse", "mark-draw"];

/// The tokens an animation takes its duration from, one per class.
const MOTION_TOKENS: &[&str] = &[
    "var(--dur-1)",
    "var(--dur-2)",
    "var(--dur-pulse)",
    "var(--dur-ambient)",
    "var(--dur-mark)",
];

/// The query under which motion is withdrawn.
const REDUCED: &str = "@media (prefers-reduced-motion: reduce)";

/// The stylesheet of a UI source — a component's `<style>`, or the whole of a
/// `.css` — without its `/* */` comments: a comment that names an animation is
/// not one.
fn stylesheet(path: &std::path::Path) -> String {
    let source = std::fs::read_to_string(path).expect("read a UI source");
    let css = if path.extension().is_some_and(|e| e == "css") {
        source.as_str()
    } else {
        source
            .split("<style>")
            .nth(1)
            .and_then(|rest| rest.split("</style>").next())
            .unwrap_or("")
    };
    let mut out = String::with_capacity(css.len());
    let mut rest = css;
    while let Some(at) = rest.find("/*") {
        out.push_str(&rest[..at]);
        rest = rest[at..]
            .find("*/")
            .map_or("", |end| &rest[at + end + 2..]);
    }
    out.push_str(rest);
    out
}

/// The body of the first `{ … }` block of `text`, braces balanced.
fn block(text: &str) -> &str {
    let open = text.find('{').expect("a block opens");
    let mut depth = 0usize;
    for (at, ch) in text[open..].char_indices() {
        match ch {
            '{' => depth += 1,
            '}' => {
                depth -= 1;
                if depth == 0 {
                    return &text[open + 1..open + at];
                }
            }
            _ => {}
        }
    }
    panic!("an unbalanced block: {text}");
}

/// Every reduced-motion branch of a stylesheet, by body.
fn reduced_branches(css: &str) -> Vec<&str> {
    css.match_indices(REDUCED)
        .map(|(at, _)| block(&css[at..]))
        .collect()
}

/// A stylesheet without its reduced-motion branches: that is where motion is
/// withdrawn, not where it is declared.
fn outside_reduced(css: &str) -> String {
    let mut out = String::new();
    let mut rest = css;
    while let Some(at) = rest.find(REDUCED) {
        out.push_str(&rest[..at]);
        let open = rest[at..].find('{').expect("the branch opens");
        let body = block(&rest[at..]);
        rest = &rest[at + open + body.len() + 2..];
    }
    out.push_str(rest);
    out
}

/// The `property: value` declarations of a stylesheet. A selector such as
/// `.row:hover` also carries a colon; it never parses as a property, which is
/// one lowercase word with dashes.
fn declarations(css: &str) -> Vec<(String, String)> {
    css.split(['{', '}', ';'])
        .filter_map(|piece| {
            let (property, value) = piece.split_once(':')?;
            let property = property.trim();
            if property.is_empty() || !property.chars().all(|c| c.is_ascii_lowercase() || c == '-')
            {
                return None;
            }
            Some((property.to_string(), value.trim().to_string()))
        })
        .collect()
}

/// A duration written as a number rather than taken from a token.
fn is_literal_duration(word: &str) -> bool {
    word.starts_with(|c: char| c.is_ascii_digit() || c == '.')
        && (word.ends_with("ms") || word.ends_with('s'))
}

// Scenario: Una animación fuera de la lista rompe la suite
// Scenario: Toda animación se retira con movimiento reducido
// Scenario: Las duraciones salen de los tokens
#[test]
fn every_animation_belongs_to_the_closed_vocabulary() {
    let mut declared = std::collections::BTreeSet::new();
    for path in walk_ui_sources() {
        let file = path.display().to_string();
        let css = stylesheet(&path);

        // Only the listed names, and each body animates only what its class
        // may: opacity or transform — and the mark, its outline.
        for (at, _) in css.match_indices("@keyframes ") {
            let after = &css[at + "@keyframes ".len()..];
            let name = after
                .split(|c: char| c.is_whitespace() || c == '{')
                .next()
                .unwrap_or("");
            assert!(
                MOTION_NAMES.contains(&name),
                "{file} declares the animation `{name}`, which is not in the motion vocabulary"
            );
            declared.insert(name.to_string());
            let allowed: &[&str] = if name == "mark-draw" {
                &["stroke-dashoffset"]
            } else {
                &["opacity", "transform"]
            };
            for (property, _) in declarations(block(after)) {
                assert!(
                    allowed.contains(&property.as_str()),
                    "{file}: `{name}` animates `{property}`, which its class may not"
                );
            }
        }

        // Every animation outside a reduced-motion branch names a listed
        // animation and takes its duration from a token; a transition is
        // motion no class declares.
        let mut animates = false;
        for (property, value) in declarations(&outside_reduced(&css)) {
            match property.as_str() {
                "animation" | "animation-name" | "animation-duration" => {
                    if value.starts_with("none") {
                        continue;
                    }
                    animates = true;
                    if property != "animation-duration" {
                        let name = value.split_whitespace().next().unwrap_or("");
                        assert!(
                            MOTION_NAMES.contains(&name),
                            "{file} runs `{name}`, which is not in the motion vocabulary"
                        );
                    }
                    if property != "animation-name" {
                        assert!(
                            MOTION_TOKENS.iter().any(|token| value.contains(token)),
                            "{file}: `{property}: {value}` takes no duration token"
                        );
                        assert!(
                            !value.split_whitespace().any(is_literal_duration),
                            "{file}: `{property}: {value}` writes its duration as a literal"
                        );
                    }
                }
                "transition" | "transition-property" | "transition-duration" => {
                    assert!(
                        value.starts_with("none"),
                        "{file}: `{property}: {value}` is motion outside the vocabulary"
                    );
                }
                _ => {}
            }
        }

        // And a file that animates withdraws what it runs in its own branch.
        if animates {
            let branches = reduced_branches(&css);
            assert!(
                branches
                    .iter()
                    .any(|body| body.contains("animation: none") || body.contains("display: none")),
                "{file} animates without withdrawing it under reduced motion"
            );
        }
    }

    // Nothing drives motion from script, where no stylesheet guard can see it.
    let mut stack = vec![repo_root().join("desktop/ui/src")];
    while let Some(dir) = stack.pop() {
        for entry in std::fs::read_dir(&dir).expect("read src").flatten() {
            let path = entry.path();
            if path.is_dir() {
                stack.push(path);
                continue;
            }
            if !path.extension().is_some_and(|e| e == "ts" || e == "svelte") {
                continue;
            }
            let source = std::fs::read_to_string(&path).expect("read a UI source");
            for scripted in [
                "svelte/transition",
                "svelte/animate",
                "svelte/motion",
                ".animate(",
            ] {
                assert!(
                    !source.contains(scripted),
                    "{} drives motion from script: `{scripted}`",
                    path.display()
                );
            }
        }
    }

    // The shared animations live where every component can use them.
    let app_css = stylesheet(&repo_root().join("desktop/ui/src/app.css"));
    for token in [
        "--dur-1: 120ms",
        "--dur-2: 160ms",
        "--dur-pulse: 1.2s",
        "--dur-ambient: 2.4s",
        "--dur-mark: 600ms",
    ] {
        assert!(app_css.contains(token), "app.css declares `{token}`");
    }
    for shared in [
        "@keyframes arrive",
        "@keyframes skeleton-pulse",
        "@keyframes mark-draw",
    ] {
        assert!(app_css.contains(shared), "app.css declares `{shared}`");
    }
    assert!(
        declared.contains("composer-wind"),
        "the ambient ring is still the one loop"
    );

    // The vocabulary this guard enforces is the one the design system writes.
    let system = read("docs/ux/design-system.md");
    assert!(
        system.contains("### Motion vocabulary"),
        "the design system carries the vocabulary"
    );
    for name in MOTION_NAMES {
        assert!(
            system.contains(&format!("`{name}`")),
            "the design system names `{name}`"
        );
    }
}

/// The class names a Svelte source puts on its elements, from `class="…"` and
/// `class:name` — what the markup wears, not what its comments say.
fn classes(source: &str) -> Vec<String> {
    let mut found = Vec::new();
    for (at, _) in source.match_indices("class=\"") {
        let value = &source[at + "class=\"".len()..];
        let value = value.split('"').next().unwrap_or("");
        found.extend(value.split_whitespace().map(str::to_string));
    }
    for (at, _) in source.match_indices("class:") {
        let name = source[at + "class:".len()..]
            .split(|c: char| !(c.is_ascii_alphanumeric() || c == '-' || c == '_'))
            .next()
            .unwrap_or("");
        found.push(name.to_string());
    }
    found
}

// Scenario: Las superficies de decisión no se mueven
#[test]
fn the_surfaces_of_a_decision_arrive_still() {
    // The tray and its indicator, the notices, the bar, and the banners of the
    // shell: nothing on them moves, because they are where a decision is made
    // or claimed.
    for still in [
        "desktop/ui/src/lib/views/Permissions.svelte",
        "desktop/ui/src/lib/components/TopBar.svelte",
        "desktop/ui/src/lib/components/Notices.svelte",
        "desktop/ui/src/lib/components/Sidebar.svelte",
        "desktop/ui/src/App.svelte",
    ] {
        let css = stylesheet(&repo_root().join(still));
        assert!(!css.contains("@keyframes"), "{still} declares an animation");
        for (property, value) in declarations(&css) {
            if property.starts_with("animation") || property.starts_with("transition") {
                assert!(
                    value.starts_with("none"),
                    "{still} moves: `{property}: {value}`"
                );
            }
        }
        let source = read(still);
        for class in classes(&source) {
            assert!(
                class != "arrive",
                "{still} wears the arrival class, and it arrives still"
            );
        }
        assert!(
            !source.contains("<Skeleton"),
            "{still} pulses while a decision is in front of the user"
        );
    }

    // The permission card of the transcript is the one item that does not
    // arrive: it is where the user decides.
    let detail = read("desktop/ui/src/lib/views/SessionDetail.svelte");
    let card = detail
        .split("{:else if item.kind === \"permission\"}")
        .nth(1)
        .expect("the transcript draws a permission card")
        .split("{:else")
        .next()
        .expect("the card's branch closes");
    assert!(
        !classes(card).iter().any(|class| class == "arrive"),
        "the permission card arrives still: {card}"
    );
    // And its siblings do arrive, so the rule is about the card and not an
    // accident of a transcript that never moves.
    for sibling in [
        "<div class=\"turn human arrive\">",
        "<div class=\"turn agent arrive\">",
        "<div class=\"sysLine arrive tone-{style.tone}\">",
    ] {
        assert!(
            detail.contains(sibling),
            "a new item of the conversation arrives: {sibling}"
        );
    }
}

// Scenario: Una carga rápida no parpadea
// Scenario: Una carga lenta muestra el esqueleto
#[test]
fn a_wait_is_shown_only_past_its_threshold() {
    // The threshold is decided by a pure module and EXECUTED (`node --test`):
    // this pins the cases there and that the component takes it from there.
    let executed = read("desktop/ui/tests/skeleton.test.ts");
    for case in [
        "a load that answers before the threshold never shows the skeleton",
        "a load that outlasts the threshold shows the skeleton, once",
    ] {
        assert!(
            executed.contains(case),
            "the executed case is missing: {case}"
        );
    }
    let module = read("desktop/ui/src/lib/skeleton.ts");
    assert!(
        module.contains("export const SKELETON_DELAY_MS = 150;"),
        "the threshold is the one the spec states"
    );

    let skeleton = read("desktop/ui/src/lib/components/Skeleton.svelte");
    assert!(
        skeleton.contains("import { revealAfter, skeletonWidths } from \"../skeleton\";"),
        "the component takes its threshold and its widths from the tested module"
    );
    // Nothing is drawn before the reveal, and the effect hands the cancel back
    // as its teardown: the data arriving unmounts the skeleton and the reveal
    // never fires.
    assert!(
        skeleton.contains("$effect(() =>\n    revealAfter(") && skeleton.contains("{#if shown}"),
        "the skeleton waits for its reveal and cancels it on unmount"
    );
    // What it draws once shown: busy, with the word for a screen reader, in
    // the density of the table it stands in for.
    assert_eq!(
        skeleton
            .matches("role=\"status\" aria-busy=\"true\"")
            .count(),
        2,
        "both forms say they are busy"
    );
    assert_eq!(
        skeleton
            .matches("<span class=\"label\">{$t(\"common.loading\")}</span>")
            .count(),
        2,
        "both forms carry the word for a screen reader"
    );
    let css = stylesheet(&repo_root().join("desktop/ui/src/lib/components/Skeleton.svelte"));
    assert!(css.contains("height: var(--row-h);"), "32 px rows");

    // And every view that waits puts it inside its waiting branch, so the
    // answer is what withdraws it.
    for (view, branch) in [
        (
            "desktop/ui/src/lib/views/Project.svelte",
            "{#if loading}\n  <Skeleton",
        ),
        (
            "desktop/ui/src/lib/views/Review.svelte",
            "{#if loading}\n    <Skeleton",
        ),
        (
            "desktop/ui/src/lib/views/Fleet.svelte",
            "{:else if !harness}\n        <Skeleton",
        ),
        (
            "desktop/ui/src/lib/views/Settings.svelte",
            "{#if loadingConfig}\n        <Skeleton",
        ),
        (
            "desktop/ui/src/lib/views/Usage.svelte",
            "{#if !result && !error}\n    <Skeleton",
        ),
    ] {
        // Nesting a section in a tab panel changes indentation, not whether
        // its loading branch owns the skeleton.
        assert!(
            read(view)
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ")
                .contains(&branch.split_whitespace().collect::<Vec<_>>().join(" ")),
            "{view} waits with a skeleton: {branch}"
        );
    }
    // A refresh keeps the table on screen and says the wait beside it.
    assert!(
        read("desktop/ui/src/lib/views/Usage.svelte")
            .contains("{#if loading && result}\n      <Skeleton compact />"),
        "a refresh does not empty the table it refreshes"
    );
}

// Scenario: El esqueleto se queda quieto con movimiento reducido
#[test]
fn a_skeleton_stands_still_and_speaks_under_reduced_motion() {
    let css = stylesheet(&repo_root().join("desktop/ui/src/lib/components/Skeleton.svelte"));
    assert!(
        css.contains("animation: skeleton-pulse var(--dur-pulse) var(--ease-out) infinite;"),
        "the bars pulse by opacity"
    );
    assert!(
        !css.contains("gradient"),
        "a skeleton never sweeps a gradient: that belongs to the ring"
    );
    let branch = reduced_branches(&css).concat();
    let bar = block(&branch[branch.find(".bar {").expect("the bars are named")..]);
    assert!(
        bar.contains("animation: none;"),
        "the bars stand still: {bar}"
    );
    // Still bars say nothing about progress, so the word becomes visible.
    let label = block(&branch[branch.find(".label {").expect("the word is named")..]);
    assert!(
        label.contains("position: static;") && label.contains("clip-path: none;"),
        "the word is shown when the bars stop: {label}"
    );
}

// Scenario: Ninguna vista espera con una palabra suelta
#[test]
fn no_view_waits_with_a_bare_word() {
    // Anywhere in the surface, the loading word is either a skeleton's label or
    // the hidden twin of a control that keeps its width — never the whole of a
    // wait, and never a label that makes its button jump.
    for path in walk_ui_sources() {
        if !path.extension().is_some_and(|e| e == "svelte") {
            continue;
        }
        let file = path.display().to_string();
        let source = std::fs::read_to_string(&path).expect("read a UI source");
        for (at, _) in source.match_indices("$t(\"common.loading\")") {
            let line_start = source[..at].rfind('\n').map_or(0, |nl| nl + 1);
            let line = source[line_start..at].trim_start();
            if file.ends_with("Skeleton.svelte") {
                assert!(
                    line.starts_with("<span class=\"label\">"),
                    "{file}: the word is the skeleton's label: {line}"
                );
                continue;
            }
            assert!(
                line.starts_with("<span hidden={!"),
                "{file}: the loading word stands alone: {line}"
            );
            let before = &source[at.saturating_sub(240)..at];
            assert!(
                before.contains("<span class=\"steady\">"),
                "{file}: a waiting label keeps its control's width"
            );
        }
    }
    // One grid cell for both labels: the control is as wide as the longer one.
    let app_css = read("desktop/ui/src/app.css");
    assert!(
        app_css.contains(".steady > * {\n  grid-area: 1 / 1;\n}")
            && app_css
                .contains(".steady > [hidden] {\n  display: block;\n  visibility: hidden;\n}"),
        "a steady control stacks its labels and hides the one not in use"
    );
}

// Scenario: Antes del primer fragmento se dice que trabaja
// Scenario: El cursor sigue al último fragmento sin parpadear
// Scenario: Esperar una decisión no es trabajar
// Scenario: El tiempo de la sesión corre mientras vive
#[test]
fn a_turn_in_flight_says_it_is_working() {
    // Decided by a pure module over the same fold the transcript draws, and
    // EXECUTED (`node --test`): this pins the cases and the wiring.
    let executed = read("desktop/ui/tests/turn-signal.test.ts");
    for case in [
        "before the first fragment the turn is waiting, timed from its instruction",
        "an open turn with fragments is where the cursor goes, and a closed one has none",
        "waiting on a decision or an instruction is not working",
        "the clock reads m:ss past the instruction, and a session's time runs until it ends",
    ] {
        assert!(
            executed.contains(case),
            "the executed case is missing: {case}"
        );
    }

    let detail = read("desktop/ui/src/lib/views/SessionDetail.svelte");
    // The signal answers to the SAME `working` that lights the ring: a session
    // waiting on its user is not working, and says nothing of the kind.
    assert!(
        detail.contains("const signal = $derived(lifeSignal(conversation, working));"),
        "the transcript takes its signal from the tested module"
    );

    // Waiting: a glyph, a word, and a clock the live region does not read out.
    let waiting = detail
        .split("{#if signal.kind === \"waiting\"}")
        .nth(1)
        .expect("the transcript says the agent is working")
        .split("{#if conversation.length === 0")
        .next()
        .expect("the waiting line closes");
    assert!(
        waiting.contains("$t(\"conv.working\")")
            && waiting.contains("<span class=\"clock\" aria-hidden=\"true\"")
            && waiting.contains("elapsedClock(now - Date.parse(signal.since))"),
        "the waiting line says the word and counts from the instruction: {waiting}"
    );
    // "No output" is a verdict on a turn that ended, never on one in flight.
    assert!(
        detail.contains("{#if item.parts.length === 0 && item.closed}"),
        "an open turn is not called empty"
    );

    // The cursor follows the turn where the words arrive, and does not blink.
    assert!(
        detail.contains(
            "{@const flowing = signal.kind === \"streaming\" && signal.itemId === item.id}"
        ),
        "the cursor belongs to the one turn in flight"
    );
    assert_eq!(
        detail.matches("class=\"cursor\"").count(),
        2,
        "after the last words, or after the last part when it is not words"
    );
    let css = stylesheet(&repo_root().join("desktop/ui/src/lib/views/SessionDetail.svelte"));
    let cursor = block(&css[css.find(".cursor {").expect("the cursor is styled")..]);
    assert!(
        !cursor.contains("animation"),
        "the cursor stays still: a blink would be a second ambient loop: {cursor}"
    );

    // The session's time runs: one clock for header and transcript, ticking
    // while the session lives and its tab is in front, in tabular figures.
    assert!(
        detail.contains("durationLabel(session.startedAt, session.endedAt, now)"),
        "the header's time is measured against the ticking clock"
    );
    let clock = detail
        .split("let now = $state(Date.now());")
        .nth(1)
        .expect("the view keeps one clock")
        .split("});")
        .next()
        .expect("its effect closes");
    assert!(
        clock.contains("if (!active || !session || !LIVE.includes(session.state)) return;")
            && clock.contains("setInterval(() => (now = Date.now()), 1000)")
            && clock.contains("return () => clearInterval(tick);"),
        "one tick a second, only while it has something to count: {clock}"
    );
    let figures = block(&css[css.find(".clock {").expect("the clocks are styled")..]);
    assert!(
        figures.contains("font-variant-numeric: tabular-nums;"),
        "a ticking second never shifts what follows it"
    );

    let messages = read("desktop/ui/src/lib/messages.ts");
    assert_eq!(
        messages.matches("\"conv.working\":").count(),
        2,
        "the word is written in both languages"
    );
}

// Scenario: La ventana nace oculta y con su geometría
// Scenario: La interfaz lista muestra la ventana
#[test]
fn the_window_is_shown_once_the_interface_exists() {
    // Created hidden: the system never paints an empty frame of it.
    let config: serde_json::Value =
        serde_json::from_str(&read("desktop/tauri.conf.json")).expect("the config parses");
    assert_eq!(
        config["app"]["windows"][0]["visible"],
        serde_json::json!(false),
        "the main window is created hidden"
    );

    // The restored geometry lands while it is hidden: restoring comes before
    // the gate and before the cap, the two ways it can be shown.
    let host = read("desktop/src/lib.rs");
    let setup = host
        .split(".setup(|app| {")
        .nth(1)
        .expect("the host has a setup")
        .split(".invoke_handler(")
        .next()
        .expect("the setup closes");
    let restored = setup
        .find("restore_window(app.handle(), &stored);")
        .expect("the geometry is restored in setup");
    let gate = setup
        .find("app.manage(reveal::Reveal::default());")
        .expect("the reveal gate is managed");
    let cap = setup
        .find("std::thread::sleep(reveal::REVEAL_CAP);")
        .expect("the cap is armed");
    assert!(
        restored < gate && gate < cap,
        "the geometry is applied before anything can show the window"
    );
    // One place shows the window, and only through the gate.
    assert_eq!(
        host.matches(".show()").count(),
        1,
        "nothing but the gate shows the window"
    );
    assert!(
        host.contains("if !reveal.first() {"),
        "the window is shown once, by whoever arrives first"
    );

    // The interface signals right after it mounts — not after a paint, which
    // a hidden webview may never produce — and the host serves the signal.
    let main = read("desktop/ui/src/main.ts");
    let mounted = main
        .find("const app = mount(App,")
        .expect("the interface mounts");
    let signalled = main
        .find("void invoke(\"first_frame\")")
        .expect("the interface signals its first frame");
    assert!(mounted < signalled, "the signal follows the mount");
    assert!(
        !main.contains("requestAnimationFrame("),
        "the signal does not wait for a frame the hidden window may never paint"
    );
    assert!(
        host.contains("fn first_frame(app: tauri::AppHandle)")
            && host.contains("            first_frame,\n"),
        "the host answers the signal"
    );
}

// Scenario: La marca se dibuja una vez en la bienvenida
#[test]
fn the_mark_draws_itself_once_in_the_welcome() {
    let welcome = read("desktop/ui/src/lib/components/Onboarding.svelte");
    // The mark itself, with a gradient id of its own: two `melMark` ids in one
    // document would leave one of the two marks painted by the wrong one.
    assert!(
        welcome.contains("<svg class=\"mark\"")
            && welcome.contains("id=\"melMarkWelcome\"")
            && welcome.contains("stroke=\"url(#melMarkWelcome)\""),
        "the welcome carries the mark with its own gradient"
    );
    let sidebar = read("desktop/ui/src/lib/components/Sidebar.svelte");
    assert!(
        !sidebar.contains("melMarkWelcome"),
        "and the bar keeps its own"
    );
    // The outline is measured as one, so the draw is the same whatever the
    // path's real length.
    assert!(
        welcome.contains("class=\"stroke\"\n        pathLength=\"1\""),
        "the outline is normalised to a length of one"
    );

    // Drawn once, in its token's 600 ms; the resting state is the drawn mark,
    // so withdrawing the animation leaves it drawn.
    let css = stylesheet(&repo_root().join("desktop/ui/src/lib/components/Onboarding.svelte"));
    let stroke = block(&css[css.find(".mark .stroke {").expect("the outline is styled")..]);
    assert!(
        stroke.contains("animation: mark-draw var(--dur-mark) var(--ease-out) both;")
            && !stroke.contains("infinite"),
        "the outline draws once: {stroke}"
    );
    assert!(
        stroke.contains("stroke-dasharray: 1;") && stroke.contains("stroke-dashoffset: 0;"),
        "at rest the outline is whole: {stroke}"
    );
    let reduced = reduced_branches(&css).concat();
    assert!(
        reduced.contains(".mark .stroke") && reduced.contains("animation: none;"),
        "under reduced motion it is simply drawn: {reduced}"
    );
    assert!(
        read("desktop/ui/src/app.css").contains("--dur-mark: 600ms;"),
        "the brand's one movement lasts 600 ms"
    );
}

/// The classes of the vocabulary are worn where the design system says: the
/// palette fades in as it opens, and a status badge fades its glyph when the
/// state changes rather than every time a list mounts (senales-de-vida D1).
#[test]
fn arrival_and_state_change_are_worn_where_the_vocabulary_says() {
    let palette = stylesheet(&repo_root().join("desktop/ui/src/lib/components/Palette.svelte"));
    let rule = block(&palette[palette.find(".palette {").expect("the panel's rule")..]);
    assert!(
        rule.contains("animation: arrive var(--dur-1) var(--ease-out)"),
        "the palette arrives: {rule}"
    );

    let badge = read("desktop/ui/src/lib/components/StatusBadge.svelte");
    assert_eq!(
        badge
            .matches("{#key state}<span class:changed={$changed} aria-hidden=\"true\">")
            .count(),
        2,
        "both forms of the badge redraw their glyph on a change"
    );
    assert!(
        badge.contains("if (seen !== null && seen !== state) changed.set(true);"),
        "the fade is earned by a change, not by mounting"
    );
    let css = stylesheet(&repo_root().join("desktop/ui/src/lib/components/StatusBadge.svelte"));
    assert!(
        css.contains("animation: arrive var(--dur-2) var(--ease-out)"),
        "a state change takes the state-change duration"
    );
}

// Scenario: La pestaña dice de qué trata la sesión
// Scenario: Una sesión sin título se nombra como antes
// Scenario: El proyecto se antepone ante ambigüedad
// Scenario: Con un solo proyecto el rótulo no lo repite
#[test]
fn a_tab_is_named_after_the_work_and_falls_back_when_it_cannot_be() {
    let tabs = read("desktop/ui/src/lib/components/SessionTabs.svelte");
    assert!(
        tabs.contains("info?.title ||")
            && tabs.contains("dayTime(info.startedAt, $locale)")
            && !tabs.contains("tab.sessionId.slice("),
        "the tab uses a title or an agent and time, never a shortened ID"
    );
    // The identifier does not disappear: the tooltip still carries it whole,
    // with the project, which is what makes the strip unable to lie about
    // where a session lives.
    assert!(
        tabs.contains("`${agent} · ${state} · ${tab.sessionId} · ${info.projectRoot}`"),
        "the full id and the project stay in the tooltip"
    );

    // The project is prepended only when the open tabs cross more than one:
    // with a single project the navigation already says it, and repeating it
    // would spend width the name needs.
    assert!(
        tabs.contains("const crossesProjects = $derived("),
        "the strip knows whether its tabs cross projects"
    );
    assert!(
        tabs.contains(").size > 1"),
        "more than one distinct project root is what makes it ambiguous"
    );
    assert!(
        tabs.contains("crossesProjects && info?.projectRoot ? projectName(info.projectRoot)")
            && tabs.contains("scope ? `${scope} · ${named}` : named"),
        "the project is prepended only under ambiguity"
    );
}

// Scenario: La pertenencia se ve en la pestaña, no solo en la etiqueta
#[test]
fn a_grouped_tab_wears_its_groups_colour_without_relying_on_it() {
    let strip = read("desktop/ui/src/lib/components/TabStrip.svelte");
    let styles = strip.split("<style>").nth(1).expect("the strip's styles");
    assert!(
        strip.contains("class=\"tab {group ? `tone-${group.color}` : ''}\""),
        "a member tab carries its group's tone"
    );
    for tone in ["ok", "warn", "danger", "info"] {
        assert!(
            styles.contains(&format!(".tab.grouped.tone-{tone} {{")),
            "the band is drawn for the {tone} group"
        );
    }
    // Reserved by every tab, so joining a group never shifts one against its
    // neighbours.
    let tab_rule = styles
        .split("\n  .tab {")
        .nth(1)
        .expect("the tab rule")
        .split("\n  }")
        .next()
        .expect("body");
    assert!(
        tab_rule.contains("border-top-width: var(--group-band)"),
        "every tab reserves the band: {tab_rule}"
    );
    // And colour is never the only carrier: the name still travels in the
    // accessible name, which the composer above already guarantees.
    assert!(
        strip.contains("[item.state, item.group?.name].filter(Boolean)"),
        "the group's name stays in the tab's accessible name"
    );
}

// Scenario: El estado no gasta ancho en repetirse
#[test]
fn the_tab_spends_its_width_on_the_label() {
    // Six sessions of one agent used to print the same state word six times,
    // eating the width the name needed. The glyph stays; the word moves to the
    // accessible name, which is the icon rule the design system already allows.
    let badge = read("desktop/ui/src/lib/components/StatusBadge.svelte");
    assert!(
        badge.contains("compact = false"),
        "the shared badge grew a compact form rather than a second badge"
    );
    let compact = badge
        .split("{#if compact}")
        .nth(1)
        .expect("the compact branch")
        .split("{:else}")
        .next()
        .expect("body");
    assert!(
        compact.contains("aria-label={$t((\"state.\" + state)") && compact.contains("title="),
        "compact keeps the word as the accessible name and as the tooltip: {compact}"
    );
    // Exactly two uses of the word — the accessible name and the tooltip — so
    // none of them is the visible content the glyph replaced.
    assert!(
        compact.contains("aria-hidden=\"true\"") && compact.matches("$t((\"state.\"").count() == 2,
        "the glyph is what shows; the word is named, not printed: {compact}"
    );

    // The strip is what says it out loud, so the tab's own name carries it.
    let strip = read("desktop/ui/src/lib/components/TabStrip.svelte");
    assert!(
        strip.contains("state?: string;"),
        "a tab item can carry a word it shows as a glyph"
    );
    assert!(
        strip.contains("[item.state, item.group?.name].filter(Boolean)")
            && strip.contains("carried.length > 0 ? [item.label, ...carried]"),
        "the accessible name is the label plus whatever the tab compressed"
    );
}

// Scenario: El cierre se revela sin perder el camino de teclado
#[test]
fn the_close_control_is_revealed_without_becoming_pointer_only() {
    let strip = read("desktop/ui/src/lib/components/TabStrip.svelte");
    let styles = strip.split("<style>").nth(1).expect("the strip's styles");
    let hidden = styles
        .split(".tab .x {")
        .nth(1)
        .expect("the close control's resting rule")
        .split('}')
        .next()
        .expect("body");
    // Hidden by visibility, never by display: the space stays reserved, so
    // revealing the control cannot narrow the label or shift its neighbours.
    assert!(
        hidden.contains("visibility: hidden") && !hidden.contains("display:"),
        "the close control keeps its space while hidden: {hidden}"
    );
    // Focus reveals it too — otherwise closing by pointer would be the only
    // way to reach a control that exists.
    assert!(
        styles.contains(".tab:focus-within .x") && styles.contains(".tab:hover .x"),
        "the control is revealed by focus as well as by the pointer"
    );
    assert!(
        styles.contains(".tab.active .x"),
        "the active tab keeps its close control visible"
    );
    // And the keyboard route that never depended on any of this still holds.
    assert!(
        strip.contains("event.key === \"Delete\"") && strip.contains("onClose(items[current].id)"),
        "Delete still closes the focused tab"
    );
}

// Scenario: La inactiva responde al puntero
#[test]
fn an_inactive_tab_answers_the_pointer() {
    let strip = read("desktop/ui/src/lib/components/TabStrip.svelte");
    let styles = strip.split("<style>").nth(1).expect("the strip's styles");
    assert!(
        styles.contains(".tab:not(.active):hover"),
        "the tab itself answers the pointer"
    );
    // Why it cannot be left to the global rule: that rule moves a border
    // colour, and the inner button has no border to move. If this stops being
    // true, the hover silently goes away again.
    let app_css = read("desktop/ui/src/app.css");
    assert!(
        app_css.contains("button:hover:not(:disabled) {\n  border-color:"),
        "the global hover is still border-only, which a borderless button cannot show"
    );
    assert!(
        styles.contains(".tab button {") && styles.contains("border: 0;"),
        "the inner button is still borderless"
    );
}

// Scenario: Las inactivas comparten silueta
#[test]
fn inactive_tabs_are_separated_by_a_hairline_that_knows_its_neighbours() {
    let strip = read("desktop/ui/src/lib/components/TabStrip.svelte");
    let styles = strip.split("<style>").nth(1).expect("the strip's styles");
    assert!(
        styles.contains(".tab:not(.active)::before"),
        "inactive tabs carry the separator, and the active one keeps its seam"
    );
    // Off next to the active tab and next to the hovered one, exactly where a
    // browser drops it — and every one of those selectors must exclude the
    // active tab, which spends the same pseudo-element on its seam. They have
    // equal specificity and come later, so without `:not(.active)` they win
    // and the seam vanishes wherever the active tab is first or follows a
    // group label. Found on the real binary, pinned here.
    for neighbour in [
        ".tab.active + .tab:not(.active)::before",
        ".tab:hover + .tab:not(.active)::before",
        ".tab:not(.active):hover::before",
        ".tab:not(.active):first-child::before",
    ] {
        assert!(
            styles.contains(neighbour),
            "the separator is dropped for {neighbour}, and only for inactive tabs"
        );
    }
    // Dropped by paint, never by layout: `display: none` on a separator would
    // move every tab after it each time the pointer crossed the strip.
    let dropped = styles
        .split(".tab:not(.active):first-child::before,")
        .nth(1)
        .expect("the dropping rule")
        .split("\n  }")
        .next()
        .expect("body");
    assert!(
        dropped.contains("background: transparent")
            && !dropped.contains("display:")
            && !dropped.contains("width:"),
        "hiding the separator must not move anything: {dropped}"
    );
}

// Scenario: La selección sobrevive a la sustitución de colores
#[test]
fn the_selected_tab_survives_forced_colors() {
    let strip = read("desktop/ui/src/lib/components/TabStrip.svelte");
    let styles = strip.split("<style>").nth(1).expect("the strip's styles");
    let forced = styles
        .split("@media (forced-colors: active)")
        .nth(1)
        .expect("a forced-colors branch: the seam is a fill the system removes");
    assert!(
        forced.contains(".tab.active") && forced.contains("border-color:"),
        "selection falls back to a border when surfaces are substituted: {forced}"
    );
    // The other two carriers are independent of the skin and must stay.
    assert!(
        strip.contains("aria-selected={active}"),
        "the selected state is still announced"
    );
    let app_css = read("desktop/ui/src/app.css");
    assert!(
        app_css.contains("--focus"),
        "the surface keeps its own focus ring, which selection never replaces"
    );
}

// Scenario: La hoja de estilo no repite lo que el módulo declara
#[test]
fn the_strips_measurements_have_a_single_owner() {
    // Every pixel value the module declares must reach the stylesheet through a
    // custom property. A literal copy is a second owner, and the pair drifts in
    // silence: that is how MIN_TAB_PX ended up imported and unused while its 96
    // sat hand-copied in the CSS (piel-de-pestanas design D8).
    let numbers = read("desktop/ui/src/lib/tab-strip.ts");
    let declared: Vec<String> = numbers
        .lines()
        .filter_map(|line| line.split_once("_PX = "))
        .filter_map(|(_, tail)| tail.trim().trim_end_matches(';').parse::<u32>().ok())
        .map(|value| format!("{value}px"))
        .collect();
    assert!(
        declared.len() >= 3,
        "the module still declares the strip's numbers: {declared:?}"
    );

    let strip = read("desktop/ui/src/lib/components/TabStrip.svelte");
    let styles = strip.split("<style>").nth(1).expect("the strip's styles");
    for literal in &declared {
        assert!(
            !styles.contains(literal.as_str()),
            "{literal} is declared in tab-strip.ts and copied into the stylesheet"
        );
    }
}

// Scenario: Declarado no es verificado
#[test]
fn the_fleet_says_declared_and_verified_in_words() {
    // How the fleet reads by agent and by configuration is the tree's business
    // now, and is linked in `scenarios_fleet.rs` (flota-en-arbol). What stays
    // here is the level.
    //
    // The level distinction is a WORD, which is what the living requirement
    // asks for: a bare check mark is exactly what it forbids. The words live in
    // the tested module — with the version the level was measured against
    // (codex-al-dia D11) — and the view says them through it, in the detail.
    let fleet = read("desktop/ui/src/lib/views/Fleet.svelte");
    let tree = read("desktop/ui/src/lib/fleet-tree.ts");
    let tests = read("desktop/ui/tests/fleet-tree.test.ts");
    assert!(
        tree.contains("export function levelState(")
            && tree.contains("t(\"fleet.level.verified\")")
            && tree.contains("t(\"fleet.level.declared\")")
            && tree.contains("t(\"fleet.level.verifiedWith\""),
        "declared and verified are said in words"
    );
    assert_eq!(
        fleet.matches("levelState(").count(),
        1,
        "the detail explains the level, while the list offers the next action"
    );
    assert!(
        tests.contains("a verified level says which version it was measured against"),
        "the executed case for the words is there"
    );
    let messages = read("desktop/ui/src/lib/messages.ts");
    for key in [
        "\"fleet.level.declared\": \"declarado\"",
        "\"fleet.level.verified\": \"verificado\"",
        "\"fleet.level.verifiedWith\": \"verificado con {version}\"",
        "\"fleet.level.declared\": \"declared\"",
        "\"fleet.level.verified\": \"verified\"",
        "\"fleet.level.verifiedWith\": \"verified with {version}\"",
    ] {
        assert!(
            messages.contains(key),
            "both languages carry the word: {key}"
        );
    }
}

// Scenario: El error también se va
// Scenario: La vida se elige
// Scenario: Quien lo necesita quita el límite
// Scenario: Nada desaparece bajo la mano que iba a leerlo
#[test]
fn every_notice_has_a_life_and_the_person_chooses_it() {
    // The policy is executed by `desktop/ui/tests/notices.test.ts`; this pins
    // that the cases exist there and that the surface routes through it.
    let tests = read("desktop/ui/tests/notices.test.ts");
    for case in [
        "an error leaves the corner when its life is over, like any other notice",
        "a notice that confirms nothing lasts the life the person chose",
        "the life rules from the next notice on",
        "with the life switched off a notice stays until the person closes it",
        "a confirmation keeps its short, fixed term whatever the life",
        "a hand on one notice stops the clock of every visible one, and leaving restarts them",
        "the class and the session are what make two notices the same one",
    ] {
        assert!(tests.contains(case), "the executed case is missing: {case}");
    }

    let module = read("desktop/ui/src/lib/notices.ts");
    // One place says how long each class lasts: the confirmation's fixed term
    // and the life the person chose for everything else. No class is left
    // without a clock, which is what the rule this replaced did to an error.
    assert!(
        module.contains("return kind === \"info\" ? NOTICE_TTL_MS : lifeSeconds * 1000;"),
        "the class decides between the fixed term and the chosen life"
    );
    assert!(
        module.contains("export const NOTICE_LIVES = [10, 15, 20, 0] as const;")
            && module.contains("export const DEFAULT_LIFE_S = 10;"),
        "ten, fifteen or twenty seconds, or until closed; ten when nothing was chosen"
    );
    assert!(
        module.contains("if (held || life === 0) return;"),
        "a held region and a life switched off are the two cases with no clock"
    );
    assert!(
        module.contains("clearTimeout") && module.contains("timers.delete(id)"),
        "a dismissal cancels the timer that would have fired"
    );

    // The timers live in the module, not in the component: the component
    // unmounts on a view change, and a timer that went with it would leave the
    // notice up forever for the sole reason that someone navigated.
    let component = read("desktop/ui/src/lib/components/Notices.svelte");
    assert!(
        !component.contains("setTimeout"),
        "no notice clock lives in a component that unmounts"
    );
    // One hand on the region holds every notice of it: the handlers are the
    // region's, not each card's, and the pointer and the focus both count.
    let region = component
        .split("class=\"notices\"")
        .nth(1)
        .and_then(|rest| rest.split("{#each shown as notice").next())
        .expect("the region opens before its notices");
    for handler in [
        "onpointerenter=",
        "onpointerleave=",
        "onfocusin=",
        "onfocusout=",
    ] {
        assert!(region.contains(handler), "the region listens to {handler}");
    }
    assert!(
        component.contains("if (want) holdNotices();")
            && component.contains("else releaseNotices();"),
        "pointer AND focus hold every notice open: a keyboard reader is a reader"
    );
}

// Scenario: Un aviso no mueve la vista
// Scenario: Abajo a la derecha no tapa el compositor
// Scenario: El cuarto aviso se cuenta
// Scenario: El aviso no quita el foco
#[test]
fn the_notices_float_in_a_corner_and_cover_nothing_one_writes_in() {
    let component = read("desktop/ui/src/lib/components/Notices.svelte");
    let css = stylesheet(&repo_root().join("desktop/ui/src/lib/components/Notices.svelte"));
    let region = block(&css[css.find(".notices {").expect("the region is styled")..]);
    assert!(
        region.contains("position: fixed") && region.contains("right:"),
        "the region floats over a corner, outside the document's flow: {region}"
    );
    assert!(
        region.contains("width: min(360px, calc(100vw - 2 * var(--sp-4)))"),
        "360 px at most, and never wider than the window leaves: {region}"
    );
    assert!(
        css.contains("@media (max-width: 600px)"),
        "a narrow window gives it the width there is"
    );
    // Mounted outside the shell, so it takes no height from the column.
    let app = app();
    let shell = app
        .split("<div class=\"shell\">")
        .nth(1)
        .and_then(|rest| rest.split("<Notices ").next())
        .expect("the shell comes before the notices");
    assert!(
        shell.contains("<StatusBar") && !main_region(&app).contains("<Notices"),
        "the notices are mounted after the shell, never inside the column or the view"
    );
    assert_eq!(app.matches("<Notices ").count(), 1, "and only once");

    // Where it sits is a rule, executed by `notice-place.test.ts`; the
    // component measures the composer and the questions and obeys.
    let place = read("desktop/ui/tests/notice-place.test.ts");
    for case in [
        "in the bottom corner the region ends above the composer, never over it",
        "a view with no composer anchors the region to the status bar",
        "in the top corner the region hangs under the top bar and stops at what it would cover",
        "a question listed in the view is stepped over, and the nearest free room is taken",
        "with no room left the region is not shown at all",
    ] {
        assert!(place.contains(case), "the executed case is missing: {case}");
    }
    assert!(
        component.contains("avoid = \".composer, .ask\"")
            && component.contains("placeRegion(corner, frame(), found.bands, GAP)"),
        "what it never covers is the composer and a question that waits"
    );

    // Three at most; the rest is a count that opens the tray.
    let module = read("desktop/ui/src/lib/notices.ts");
    assert!(module.contains("export const VISIBLE_NOTICES = 3;"));
    assert!(
        component.contains("ordered.slice(0, VISIBLE_NOTICES)")
            && component.contains("<button class=\"more\" onclick={openTray}>"),
        "the fourth notice is counted in a control that opens the tray"
    );

    // It never takes the focus: nothing in it asks for it.
    assert!(
        !component.contains(".focus(") && !component.contains("autofocus"),
        "a notice arrives without touching the focus"
    );
    // Its consequence is said with an icon and a word, and a failure or
    // something lost interrupts a screen reader.
    assert!(
        component.contains("aria-live=\"polite\"")
            && component.contains("role={ALERT.has(notice.kind) ? \"alert\" : undefined}")
            && component.contains("$t((\"notices.kind.\" + notice.kind) as MessageKey)")
            && component.contains("<Icon name={NOTICE_ICON[notice.kind]}"),
        "the class is an icon and a word, never the colour alone"
    );
    let messages = read("desktop/ui/src/lib/messages.ts");
    for kind in [
        "waiting", "turn", "failed", "expired", "update", "info", "warn", "danger",
    ] {
        assert_eq!(
            messages
                .matches(&format!("\"notices.kind.{kind}\""))
                .count(),
            2,
            "both languages say the class `{kind}` in a word"
        );
    }
}

// Scenario: Cambiar la esquina rige en el siguiente aviso
// Scenario: El bloqueo del sistema se dice
#[test]
fn the_notices_are_configured_and_rehearsed_in_settings() {
    // What a state file means, old or new, is executed by `notice-settings.test.ts`.
    let cases = read("desktop/ui/tests/notice-settings.test.ts");
    for case in [
        "nothing chosen is the bottom right corner, ten seconds, Meltemi's popup and every class on",
        "what was chosen is what is read back, as the state file keeps it",
        "a state written before these fields existed keeps what its only switch said",
        "a class switched off says nothing, and the others keep saying it",
        "that something waits cannot be switched off inside the window, only outside",
        "with no medium nothing is said outside, whatever the classes say",
    ] {
        assert!(cases.contains(case), "the executed case is missing: {case}");
    }

    let settings = read("desktop/ui/src/lib/views/Settings.svelte");
    assert!(
        settings.contains(
            "{ id: \"settings-notices\", label: $t(\"settings.tabs.notices\"), icon: \"bell\" }"
        ),
        "the notices have a destination of their own in Settings"
    );
    // Where, how long, by which way and which ones: each offers its values and
    // writes the one chosen.
    for (values, setter) in [
        (
            "{#each NOTICE_CORNERS as corner (corner)}",
            "onclick={() => setNoticeCorner(corner)}",
        ),
        (
            "{#each NOTICE_LIVES as seconds (seconds)}",
            "onclick={() => setNoticeLifeChoice(seconds)}",
        ),
        (
            "{#each NOTICE_MEDIA as medium (medium)}",
            "onclick={() => setNoticeMedium(medium)}",
        ),
        (
            "{#each NOTICE_CLASSES as cls (cls)}",
            "setNoticeOff(toggledOff(noticeChoice.off, cls, event.currentTarget.checked))",
        ),
    ] {
        assert!(
            settings.contains(values) && settings.contains(setter),
            "settings offers {values} and writes the choice"
        );
    }
    // The rehearsal goes through the same module as a real notice, so it shows
    // what was chosen: the corner the shell reads and the life the module holds.
    assert!(
        settings.contains("notify({ kind: \"waiting\", key: \"sample\", text, detail });")
            && settings.contains("void rehearseOutside({ title: text, body: detail });"),
        "the test notice is a notice like any other, inside and outside"
    );
    let app = app();
    assert!(
        app.contains("corner={noticeSettings($uiState).corner}"),
        "the corner in force is the one just chosen"
    );
    let ui = read("desktop/ui/src/lib/ui-state.ts");
    assert_eq!(
        ui.matches("setNoticeLife(noticeSettings(").count(),
        2,
        "the life chosen reaches the module when it is read and when it is changed"
    );

    // The system's block is read when the person comes to look, and said with
    // its remedy.
    assert!(
        settings.contains("if (category === \"settings-notices\") void readNoticesBlocked();")
            && settings.contains("{#if $noticesBlocked}")
            && settings.contains("{$t(BLOCKED_WORD[$noticesBlocked])}"),
        "settings says that the system is blocking the notifications"
    );
    let messages = read("desktop/ui/src/lib/messages.ts");
    for remedy in [
        "Actívalas en Configuración › Notificaciones, o usa la ventana de Meltemi.",
        "Turn them on in Settings › Notifications, or use Meltemi's own window.",
    ] {
        assert!(
            messages.contains(remedy),
            "the block is said with its remedy: {remedy}"
        );
    }
}

#[test]
fn every_notice_says_its_class_and_a_form_keeps_its_error_beside_its_field() {
    // A notice pushed with no class would take the default, and the default
    // is a guess about its consequence: each site says which one it is.
    let mut stack = vec![repo_root().join("desktop/ui/src")];
    let mut sites = 0;
    while let Some(dir) = stack.pop() {
        for entry in std::fs::read_dir(&dir).expect("read src").flatten() {
            let path = entry.path();
            if path.is_dir() {
                stack.push(path);
                continue;
            }
            let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
            if !(name.ends_with(".svelte") || name.ends_with(".ts")) || name == "notices.ts" {
                continue;
            }
            let text = std::fs::read_to_string(&path).unwrap_or_default();
            for (at, _) in text.match_indices("pushNotice(") {
                let call = block_of_call(&text[at + "pushNotice".len()..]);
                let class = call
                    .trim()
                    .trim_end_matches(',')
                    .trim_end()
                    .rsplit(',')
                    .next()
                    .unwrap_or("")
                    .trim();
                assert!(
                    matches!(class, "\"info\"" | "\"warn\"" | "\"danger\""),
                    "{}: a notice is pushed without saying its class: pushNotice({call})",
                    path.display()
                );
                sites += 1;
            }
        }
    }
    assert!(sites > 40, "the sites were found: {sites}");

    // What keeps a form from being sent is said beside its field, not in a
    // corner that leaves in ten seconds (avisos-que-se-van D5).
    let home = read("desktop/ui/src/lib/views/Home.svelte");
    assert!(
        home.contains("launchError = $t(\"session.new.noProject\");")
            && !home.contains("pushNotice($t(\"session.new.noProject\")"),
        "an instruction with no project says so beside the composer"
    );
    // The fleet's forms are the dialog that adds a configuration and the one
    // that renames it (flota-en-arbol): a refusal is read into the form and
    // said beside the field it is about, and the dialog pushes no notice.
    let dialog = read("desktop/ui/src/lib/components/FleetConfigDialog.svelte");
    assert!(
        dialog.contains("await show(readRefusal(raw));")
            && dialog.contains("<p class=\"error\" id=\"fleet-new-name-error\">")
            && dialog.contains("<p class=\"error\" role=\"alert\">")
            && !dialog.contains("pushNotice("),
        "a configuration that was refused says so beside its form"
    );
    let fleet = read("desktop/ui/src/lib/views/Fleet.svelte");
    assert!(
        fleet.contains("renameRefusal = readRefusal(raw);")
            && fleet.contains("<p class=\"error\" id=\"fleet-rename-error\">"),
        "a name that was refused says so beside its field"
    );
    let review = read("desktop/ui/src/lib/views/Review.svelte");
    for (state, markup) in [
        (
            "assignError = `${$t(\"common.error\")}: ${e?.message ?? String(raw)}`;",
            "{#if assignError}<p class=\"fieldError\" role=\"alert\">{assignError}</p>{/if}",
        ),
        (
            "actionError = `${e?.message ?? String(raw)}${detail}${remedy}`;",
            "{#if actionError}<p class=\"fieldError\" role=\"alert\">{actionError}</p>{/if}",
        ),
    ] {
        assert!(
            review.contains(state) && review.contains(markup),
            "the review keeps a form's error beside it: {markup}"
        );
    }
}

/// The arguments of a call whose opening parenthesis starts `text`.
fn block_of_call(text: &str) -> &str {
    let mut depth = 0usize;
    for (at, ch) in text.char_indices() {
        match ch {
            '(' => depth += 1,
            ')' => {
                depth -= 1;
                if depth == 0 {
                    return &text[1..at];
                }
            }
            _ => {}
        }
    }
    panic!("a call that never closes");
}

// Scenario: El aviso que se fue sigue en la bandeja
// Scenario: Abrir la bandeja lo da por visto
// Scenario: Desde la bandeja se va a lo que nombra
// Scenario: Vaciar no borra lo que nadie vio
#[test]
fn what_left_the_corner_waits_in_the_tray_of_the_status_bar() {
    // What is seen and what is not is executed by `notice-tray.test.ts`.
    let tests = read("desktop/ui/tests/notice-tray.test.ts");
    for case in [
        "an error that left the corner is listed unseen, and the status bar counts it",
        "what waits, what was lost and what failed stay unseen; the rest is seen by leaving",
        "closing a notice is a look, and so is going where it leads",
        "opening the tray leaves the count of unseen at zero",
        "emptying the seen ones keeps what arrived since the tray was closed",
        "the tray lists the run, the most recent first, and no more than its cap",
        "over the cap, what was seen goes before what nobody saw",
    ] {
        assert!(tests.contains(case), "the executed case is missing: {case}");
    }
    let module = read("desktop/ui/src/lib/notices.ts");
    assert!(
        module.contains("export const TRAY_CAP = 50;"),
        "the tray remembers the last fifty of the run"
    );
    // In the client's memory and nowhere else: marks kept by the daemon are
    // another change's.
    assert!(
        !module.contains("invoke(") && !module.contains("localStorage"),
        "the tray is not written anywhere"
    );

    // The status bar carries it, with the count of what nobody has looked at.
    let bar = read("desktop/ui/src/lib/components/StatusBar.svelte");
    assert!(
        bar.contains("<NoticeTray onGo={(target) => onNotice?.(target)} />"),
        "the status bar offers the tray"
    );
    let tray = read("desktop/ui/src/lib/components/NoticeTray.svelte");
    assert!(
        tray.contains("{#if $unseenCount > 0}<span class=\"count\">{$unseenCount}</span>{/if}")
            && tray.contains("$t(\"notices.bell\", { n: $unseenCount })"),
        "the count is a number beside a word, and it is said to a screen reader"
    );
    assert!(
        tray.contains("aria-haspopup=\"dialog\"") && tray.contains("aria-expanded={$trayOpen}"),
        "the control says what it opens and whether it is open"
    );
    // Each row: its class in an icon and a word, its words, its hour and, when
    // it names something, the way there.
    for part in [
        "<Icon name={NOTICE_ICON[notice.kind]}",
        "$t((\"notices.kind.\" + notice.kind) as MessageKey)",
        "relativeTime(iso(notice), $locale)",
        "{#if notice.target}",
        "onclick={() => go(notice)}",
        "onclick={clearSeen}",
    ] {
        assert!(tray.contains(part), "a row of the tray carries `{part}`");
    }
    // Going from the tray is the same way as going from the corner.
    let app = app();
    assert!(
        app.contains("onNotice={goToNotice}")
            && app.contains("<Notices frame={noticeFrame} onGo={goToNotice}"),
        "the tray and the corner lead through one function"
    );
    let go = app
        .split("function goToNotice(target: NoticeTarget) {")
        .nth(1)
        .and_then(|rest| rest.split("\n  }").next())
        .expect("the way to what a notice names");
    assert!(
        go.contains("openSessionTab(target.sessionId)"),
        "a notice that names a session opens it: {go}"
    );
    // It has a key and an entry in the palette, and it owns its Escape.
    assert!(
        app.contains("if (event.key === \"b\") {"),
        "the tray has a key"
    );
    let palette = read("desktop/ui/src/lib/components/Palette.svelte");
    assert!(
        palette.contains("else if (target.kind === \"notices\") openTray();"),
        "and an entry in the palette"
    );
    assert!(
        tray.contains("event.key !== \"Escape\"") && tray.contains("event.stopPropagation();"),
        "Escape closes the tray and nothing behind it"
    );
    let css = stylesheet(&repo_root().join("desktop/ui/src/lib/components/NoticeTray.svelte"));
    let panel = block(&css[css.find(".tray {").expect("the tray is styled")..]);
    assert!(
        panel.contains("overflow-y: auto") && panel.contains("overflow-x: hidden"),
        "the tray scrolls only down: {panel}"
    );
}

// Scenario: El cajón parte la ruta larga en vez de desplazarla
// Scenario: Hacer clic fuera cierra la paleta
// Scenario: Ningún velo queda sin cierre
#[test]
fn no_floating_surface_scrolls_sideways_and_every_scrim_closes() {
    let drawer = read("desktop/ui/src/lib/components/Drawer.svelte");
    let body = drawer
        .split("\n  .body {")
        .nth(1)
        .expect("the drawer body rule")
        .split("\n  }")
        .next()
        .expect("body");
    assert!(
        body.contains("overflow-y: auto") && body.contains("overflow-x: hidden"),
        "the drawer scrolls on one axis only: {body}"
    );
    assert!(
        drawer.contains("min-width: 0") && drawer.contains("overflow-wrap: anywhere"),
        "its content breaks to fit rather than pushing past the panel"
    );

    // Every scrim in the surface, not just the palette: the class of failure is
    // what dies here.
    let mut offenders = Vec::new();
    for path in walk_ui_sources() {
        let text = std::fs::read_to_string(&path).unwrap_or_default();
        let mut from = 0usize;
        while let Some(found) = text[from..].find("class=\"scrim\"") {
            let at = from + found;
            // The rest of the opening tag: scan to the first `>` that is not
            // part of an arrow function, since these handlers contain both.
            let rest = &text[at..];
            let mut end = rest.len();
            let bytes = rest.as_bytes();
            let mut i = 0;
            while i < bytes.len() {
                if bytes[i] == b'>' && (i == 0 || bytes[i - 1] != b'=') {
                    end = i;
                    break;
                }
                i += 1;
            }
            if !rest[..end].contains("onclick") {
                offenders.push(path.display().to_string());
            }
            from = at + 1;
        }
    }
    assert!(
        offenders.is_empty(),
        "a scrim covers something the user cannot click away: {offenders:?}"
    );

    // And the palette specifically, since that is the one the maintainer hit.
    let palette = read("desktop/ui/src/lib/components/Palette.svelte");
    assert!(
        palette.contains(r#"onkeydown={onKeydown} onclick={() => onClose()}"#),
        "clicking outside the palette closes it"
    );
    // A confirmation may only ever be CANCELLED by a gesture outside it.
    let confirm = read("desktop/ui/src/lib/components/ConfirmDialog.svelte");
    assert!(
        confirm.contains("onclick={onCancel}")
            && !confirm.contains(
                "scrim\" role=\"presentation\" onkeydown={onKeydown} onclick={onConfirm}"
            ),
        "clicking away from a confirmation cancels; it can never confirm"
    );
}

// Scenario: La tira se recorre entera con el teclado
#[test]
fn the_tab_strip_is_traversable_by_arrow_keys() {
    let strip = read("desktop/ui/src/lib/components/TabStrip.svelte");

    // The full tabs pattern, not a row of buttons that looks like one.
    for attr in [
        "role=\"tablist\"",
        "role=\"tab\"",
        "aria-selected={active}",
        "aria-controls=\"panel-{item.id}\"",
        "id=\"tab-{item.id}\"",
        "aria-orientation=\"horizontal\"",
    ] {
        assert!(strip.contains(attr), "the strip declares {attr}");
    }

    // Roving tabindex: exactly one tab in the tab order at a time. This is what
    // the widened sweep is exempted for, and the exemption is paid for here.
    //
    // It follows `focusIndex`, not the selection, because a tablist may have
    // nothing selected — the listing is on screen — and what it may never have
    // is nothing focusable. `focusIndex` falls back to the first tab, so the
    // keyboard always has a way in (sesiones-en-la-barra design D2).
    assert!(
        strip.contains("tabindex={index === focusIndex ? 0 : -1}"),
        "one tab is in the tab order, and the arrows reach the others"
    );
    assert!(
        strip.contains("items.findIndex((item) => item.id === activeId),")
            && strip.contains(
                "Math.max(
      0,"
            ),
        "and with nothing selected the keyboard still enters on the first tab"
    );

    let keys = strip
        .split("function onKeys")
        .nth(1)
        .expect("the key handler")
        .split("\n  }")
        .next()
        .expect("body");
    for key in ["ArrowRight", "ArrowLeft", "Home", "End", "Delete"] {
        assert!(keys.contains(key), "the strip answers to {key}: {keys}");
    }
    assert!(
        keys.contains("% items.length") && keys.contains("+ items.length"),
        "the arrows wrap at both ends rather than stopping: {keys}"
    );
    assert!(
        keys.contains("preventDefault()") && keys.contains("stopPropagation()"),
        "the strip's keys do not leak to the shell: {keys}"
    );
    assert!(
        keys.contains("if (!items[current].closable) return;"),
        "Delete never closes a tab that has no close control: {keys}"
    );

    // Selection alone is not enough: if focus does not follow, the next arrow
    // press moves from wherever focus actually was.
    let focus = strip
        .split("function focusTab")
        .nth(1)
        .expect("the focus mover")
        .split("\n  }")
        .next()
        .expect("body");
    assert!(
        focus.contains("onSelect(") && focus.contains(".focus()"),
        "selection and DOM focus move together: {focus}"
    );
}

// Scenario: El árbol de proyectos desplaza sin comerse la columna
// Scenario: La barra sigue el tema sin una segunda declaración
#[test]
fn the_surface_declares_a_thin_scrollbar_from_its_own_tokens() {
    let css = read("desktop/ui/src/app.css");

    assert!(
        css.contains("scrollbar-width: thin"),
        "the surface asks for a bar without stepper buttons"
    );
    assert!(
        css.contains("scrollbar-color: var(--text-faint) transparent"),
        "the bar takes its colour from the token the rest of the chrome uses"
    );

    // One declaration each, for the whole surface — never one per region.
    // TWO MECHANISMS, EXCLUSIVE BY CONSTRUCTION. Measured on the packaged
    // build: in WebView2 the legacy pseudo-elements are ignored whenever either
    // standard property is set, and the native thin bar keeps its stepper
    // buttons. So each lives in its own @supports branch and they can never
    // both apply — which is the property this pins.
    assert!(
        css.contains("@supports selector(::-webkit-scrollbar) {")
            && css.contains("@supports not selector(::-webkit-scrollbar) {"),
        "each mechanism is chosen by the engine, never layered on the other"
    );
    let legacy = css
        .split("@supports selector(::-webkit-scrollbar) {")
        .nth(1)
        .expect("the legacy branch")
        .split(
            "
@supports",
        )
        .next()
        .expect("branch body");
    assert!(
        legacy.contains("::-webkit-scrollbar-button") && legacy.contains("display: none"),
        "the branch that can remove the stepper buttons does remove them"
    );
    assert!(
        legacy.contains("background: var(--text-faint)"),
        "and its thumb takes the same token as the rest of the chrome"
    );
    assert!(
        !legacy.contains("scrollbar-width") && !legacy.contains("scrollbar-color"),
        "no standard property inside the legacy branch, or it would disable it"
    );

    let standard = css
        .split("@supports not selector(::-webkit-scrollbar) {")
        .nth(1)
        .expect("the standard branch")
        .split(
            "
@media",
        )
        .next()
        .expect("branch body");
    assert!(
        standard.contains("scrollbar-width: thin")
            && standard.contains("scrollbar-color: var(--text-faint) transparent"),
        "the branch for any other engine still gets a thin, themed bar"
    );
    // `scrollbar-color` inherits and `scrollbar-width` does not — measured, not
    // assumed. The width therefore cannot sit in `:root` alone.
    assert!(
        standard.contains("* {"),
        "the width is declared for every element, since it does not inherit"
    );

    // Counted as DECLARATIONS — a line whose first token is the property — so
    // prose in a comment explaining the decision is not mistaken for a rule.
    let declares = |property: &str| {
        css.lines()
            .filter(|line| line.trim_start().starts_with(property))
            .count()
    };
    assert_eq!(
        declares("scrollbar-width:"),
        1,
        "one width declaration for the whole surface, not one per region"
    );
    assert_eq!(
        declares("scrollbar-color:"),
        1,
        "one colour declaration, carried by inheritance"
    );

    // Scrollbar APPEARANCE is decided once, in the stylesheet — never per
    // component. A component may still SUPPRESS the bar on one of its own
    // scrollers, but only by paying for it: it has to offer another way to
    // scroll. Hiding a bar and leaving no control is how a region becomes
    // unreachable for anyone who does not have a wheel.
    let mut offenders = Vec::new();
    for path in walk_ui_sources() {
        if path.ends_with("app.css") {
            continue;
        }
        let text = std::fs::read_to_string(&path).unwrap_or_default();
        let touches_scrollbar =
            text.contains("::-webkit-scrollbar") || text.contains("scrollbar-width");
        if !touches_scrollbar {
            continue;
        }
        let suppresses_only = text.contains("scrollbar-width: none")
            && !text.contains("scrollbar-width: thin")
            && !text.contains("scrollbar-color")
            && !text.contains("::-webkit-scrollbar-thumb");
        let offers_controls = text.contains("scrollBy(") && text.contains("aria-label={scroll");
        if !(suppresses_only && offers_controls) {
            offenders.push(path.display().to_string());
        }
    }
    assert!(
        offenders.is_empty(),
        "scrollbar chrome is decided once, in the stylesheet — or suppressed          only by a component that offers its own controls: {offenders:?}"
    );

    // Narrowing the bar must not narrow a row: the tree still scrolls its
    // overflow rather than compressing it.
    let sidebar = read("desktop/ui/src/lib/components/Sidebar.svelte");
    let tree_rule = sidebar
        .split("\n  .tree {")
        .nth(1)
        .expect("the tree rule")
        .split("\n  }")
        .next()
        .expect("body");
    assert!(
        tree_rule.contains("overflow-y: auto") && tree_rule.contains("min-height: 0"),
        "the tree scrolls its overflow instead of compressing it: {tree_rule}"
    );
}

// Scenario: El reparto se recuerda, el primer arranque no
// Scenario: Una ventana más pequeña no deja el reparto inservible
#[test]
fn the_split_is_remembered_beside_the_other_layout_preferences() {
    let sidebar = read("desktop/ui/src/lib/components/Sidebar.svelte");
    assert!(
        sidebar.contains("$state($uiState.navSplit)") && sidebar.contains("setNavSplit("),
        "the split is read back on mount and written when it changes"
    );
    // Written on release, not per pointermove: `persist` writes the WHOLE
    // object, and ~200 writes per drag would feed the race the host already has
    // with its own load-modify-save of the window geometry.
    let moved = sidebar
        .split("function onDragMove")
        .nth(1)
        .expect("the move handler")
        .split("\n  }")
        .next()
        .expect("body");
    assert!(
        !moved.contains("setNavSplit"),
        "the drag does not persist on every move: {moved}"
    );
    let ended = sidebar
        .split("function endDrag")
        .nth(1)
        .expect("the release handler")
        .split("\n  }")
        .next()
        .expect("body");
    assert!(
        ended.contains("setNavSplit(navSplit)"),
        "the release is what persists: {ended}"
    );

    // A remembered split is re-clamped against the bar that exists now.
    assert!(
        sidebar.contains("<svelte:window bind:innerWidth={windowWidth} onresize={reclamp} />"),
        "a smaller window re-clamps the split"
    );
    let reclamp = sidebar
        .split("function reclamp()")
        .nth(1)
        .expect("the reclamp")
        .split("\n  }")
        .next()
        .expect("body");
    assert!(
        reclamp.contains("clampNavHeight(") && reclamp.contains("if (fixed !== navSplit)"),
        "the inequality is what stops the effect writing what it just read: {reclamp}"
    );

    // Both sides of the round trip, or the value is dropped in transit.
    let ui_state = read("desktop/ui/src/lib/ui-state.ts");
    assert!(
        ui_state.contains("navSplit: number | null") && ui_state.contains("navSplit: null"),
        "the preference lives with the others and defaults to the browser's layout"
    );
    let rust = read("desktop/src/uistate.rs");
    let field = rust
        .split("pub nav_split: Option<u32>")
        .next()
        .expect("the field's preamble");
    assert!(
        rust.contains("pub nav_split: Option<u32>"),
        "the host stores the split as an optional number"
    );
    assert!(
        field.rfind("#[serde(default)]").unwrap_or(0)
            > field.rfind("pub nav_collapsed").unwrap_or(0),
        "a profile saved before this field existed still loads, at the default split"
    );
}

// Scenario: Arrastrar la línea reparte el alto
// Scenario: El reparto se ajusta con el teclado
// Scenario: Plegada la barra, no hay reparto que hacer
// Scenario: Ninguna entrada se pierde al encoger la navegación
#[test]
fn the_divider_between_the_entries_and_the_tree_is_a_control() {
    let sidebar = read("desktop/ui/src/lib/components/Sidebar.svelte");

    // A separator element of its own. The projects header could not be the
    // handle: it holds a title and a button, and interactive descendants inside
    // a focusable separator is invalid ARIA.
    assert!(
        sidebar.contains("class=\"split\"") && sidebar.contains("role=\"separator\""),
        "the divider is its own element with the separator role"
    );
    for attr in [
        "tabindex=\"0\"",
        "aria-orientation=\"horizontal\"",
        "aria-controls=\"nav-entries\"",
        "aria-label={$t(\"nav.split.label\")}",
        "aria-valuenow=",
        "aria-valuemin=",
        "aria-valuemax=",
    ] {
        assert!(
            sidebar.contains(attr),
            "the divider states its role, name, value and bounds: missing {attr}"
        );
    }

    // Pointer: capture, so the drag survives the pointer leaving a 12px strip.
    for hook in [
        "onpointerdown={startDrag}",
        "onpointermove={onDragMove}",
        "onpointerup={endDrag}",
        "onpointercancel={endDrag}",
        "setPointerCapture",
    ] {
        assert!(sidebar.contains(hook), "the drag is wired: missing {hook}");
    }
    assert!(
        sidebar.contains("clampNavHeight(") && sidebar.contains("stepNavHeight("),
        "both the drag and the keys go through the tested arithmetic"
    );

    // Keyboard: a step each way and the two ends by name. No global key minted.
    let keys = sidebar
        .split("function onSplitKeys")
        .nth(1)
        .expect("the key handler")
        .split("\n  }")
        .next()
        .expect("body");
    for key in ["ArrowUp", "ArrowDown", "Home", "End"] {
        assert!(keys.contains(key), "the divider answers to {key}: {keys}");
    }
    assert!(
        keys.contains("preventDefault()") && keys.contains("stopPropagation()"),
        "the divider's keys do not leak to the shell"
    );

    let styles = sidebar.split("<style>").nth(1).expect("styles");

    // Sizing the entries without letting them shrink is how they spill out of
    // the box: a column flex item defaults to min-height auto.
    let nav_rule = styles
        .split("\n  nav {")
        .nth(1)
        .expect("the nav rule")
        .split("\n  }")
        .next()
        .expect("body");
    assert!(
        nav_rule.contains("min-height: 0") && nav_rule.contains("overflow-y: auto"),
        "shrinking the navigation scrolls it instead of losing entries: {nav_rule}"
    );

    // The hairline moved from the heading to the control that now divides.
    let section_rule = styles
        .split("\n  .section {")
        .nth(1)
        .expect("the section rule")
        .split("\n  }")
        .next()
        .expect("body");
    assert!(
        !section_rule.contains("border-top"),
        "the projects heading no longer draws the divider: {section_rule}"
    );
    assert!(
        styles.contains(".split::after"),
        "the divider draws its own hairline"
    );

    // Folded, there are no two zones to split.
    assert!(
        styles.contains("aside.folded .split"),
        "the divider retires with the tree on the rail"
    );
    assert!(
        sidebar.contains("style:height={folded || navSplit === null ? null : navSplit + \"px\"}"),
        "no height is imposed on the rail, nor on a profile that never dragged"
    );
}

// Scenario: Plegar y desplegar desde la cabecera
// Scenario: Plegada no pierde alcance
// Scenario: El pliegue se recuerda, el primer arranque no
#[test]
fn the_sidebar_folds_to_a_rail_without_losing_a_single_entry() {
    let sidebar = read("desktop/ui/src/lib/components/Sidebar.svelte");
    // A visible control in the header, not a hover reveal — the rule this
    // shell already applies to its per-row actions.
    assert!(
        sidebar.contains("class=\"fold ghost\"") && sidebar.contains("onclick={toggleFold}"),
        "the fold control is a real button in the header"
    );
    assert!(
        sidebar.contains("aria-expanded={!folded}"),
        "the control states the bar's state to assistive tech"
    );
    // One toggle, both ways, and the label says which way it goes.
    let toggle = sidebar
        .split("function toggleFold()")
        .nth(1)
        .expect("the fold action")
        .split("\n  }")
        .next()
        .expect("body");
    assert!(
        toggle.contains("folded = !folded"),
        "the same control folds and unfolds: {toggle}"
    );
    assert!(
        sidebar.contains("nav.fold.expand") && sidebar.contains("nav.fold.collapse"),
        "the control names the direction it will move"
    );

    // Folded, the words go and the reach stays: every entry keeps an
    // accessible name, and the rules hide labels — never the entries.
    // Every navigation entry, not just the ones the loop emits: the settings
    // entry lives outside it, and a smoke run on the real binary found it
    // nameless while a check written against the loop alone passed.
    let entries: Vec<&str> = sidebar.split("class=\"item ghost\"").skip(1).collect();
    assert!(
        entries.len() >= 2,
        "the bar has entries inside the loop and outside it"
    );
    for entry in &entries {
        // Up to the icon it renders: the attribute region. Not `split('>')` —
        // an arrow function in an `onclick` carries a `>` of its own.
        let attrs = entry.split("<Icon").next().expect("the attribute region");
        assert!(
            attrs.contains("aria-label="),
            "a folded entry is an icon; every entry needs its own name: {attrs}"
        );
    }
    let styles = sidebar.split("<style>").nth(1).expect("styles").to_string();
    assert!(
        styles.contains("aside.folded .label") && styles.contains("display: none"),
        "folding hides the words"
    );
    // The tree goes as a whole rather than reflowing into a column of single
    // letters — a smoke run on the real binary showed exactly that. Nothing is
    // lost with it: its content stays reachable from entries that remain.
    assert!(
        styles.contains("aside.folded .tree"),
        "folding retires the project tree instead of squeezing it into 52px"
    );
    for kept in [".item", ".counter"] {
        assert!(
            !styles.contains(&format!("aside.folded {kept} {{\n    display: none")),
            "folding must not hide `{kept}`: the entries and the permission counter stay"
        );
    }

    // Remembered beside the theme, and a fresh profile starts unfolded.
    assert!(
        sidebar.contains("setNavCollapsed(folded)") && sidebar.contains("$uiState.navCollapsed"),
        "the choice is persisted and read back"
    );
    let ui_state = read("desktop/ui/src/lib/ui-state.ts");
    assert!(
        ui_state.contains("navCollapsed: boolean") && ui_state.contains("navCollapsed: false"),
        "the preference lives with the others and defaults to unfolded"
    );
    let rust = read("desktop/src/uistate.rs");
    assert!(
        rust.contains("pub nav_collapsed: bool") && rust.contains("#[serde(default)]"),
        "a profile saved before this field existed still loads, unfolded"
    );
}

// Scenario: Ninguna variable de estilo se usa sin existir
// Scenario: El conmutador de proyectos cubre lo que tapa
#[test]
fn every_style_variable_used_by_the_surface_is_one_that_exists() {
    // A `var(--typo)` does not fail and does not warn: it paints nothing. That
    // is how a floating panel shipped with no background at all, letting the
    // navigation tree read through it. Source assertions could not see it —
    // the node was there, correct, and invisible — so the guard is this lint:
    // every variable used must be one the design system defines.
    let root = repo_root().join("desktop/ui/src");
    let mut stack = vec![root];
    let mut defined: std::collections::HashSet<String> = std::collections::HashSet::new();
    let mut used: Vec<(String, usize, String)> = Vec::new();

    while let Some(dir) = stack.pop() {
        for entry in std::fs::read_dir(&dir).expect("read src").flatten() {
            let path = entry.path();
            if path.is_dir() {
                stack.push(path);
                continue;
            }
            let is_style = path
                .extension()
                .is_some_and(|e| e == "svelte" || e == "css");
            if !is_style {
                continue;
            }
            let text = std::fs::read_to_string(&path).unwrap_or_default();
            let shown = path
                .strip_prefix(repo_root())
                .unwrap_or(&path)
                .display()
                .to_string();
            for (number, line) in text.lines().enumerate() {
                // Definitions: `--name:` anywhere (`:root`, a theme block, a
                // component's own scope).
                let mut rest = line;
                while let Some(at) = rest.find("--") {
                    let tail = &rest[at..];
                    let name: String = tail
                        .chars()
                        .take_while(|c| c.is_ascii_alphanumeric() || *c == '-')
                        .collect();
                    let after = &tail[name.len()..];
                    if after.trim_start().starts_with(':') && !name.is_empty() {
                        defined.insert(name.clone());
                    }
                    rest = &tail[name.len().max(2)..];
                }
                // Uses: `var(--name`.
                let mut rest = line;
                while let Some(at) = rest.find("var(--") {
                    let tail = &rest[at + 4..];
                    let name: String = tail
                        .chars()
                        .take_while(|c| c.is_ascii_alphanumeric() || *c == '-')
                        .collect();
                    if !name.is_empty() {
                        used.push((shown.clone(), number + 1, name.clone()));
                    }
                    rest = &tail[name.len().max(1)..];
                }
            }
        }
    }

    assert!(
        defined.len() > 20,
        "the lint found almost no definitions — it stopped seeing the design system"
    );
    let ghosts: Vec<String> = used
        .iter()
        .filter(|(_, _, name)| !defined.contains(name))
        .map(|(file, line, name)| format!("{file}:{line} uses `var({name})`, never defined"))
        .collect();
    assert!(
        ghosts.is_empty(),
        "style variables used without being defined paint NOTHING:\n{}",
        ghosts.join("\n")
    );

    // And the panel that shipped broken states its background from a token.
    let switcher = read("desktop/ui/src/lib/components/ProjectSwitcher.svelte");
    assert!(
        switcher.contains("background: var(--surface)"),
        "the project switcher paints an opaque surface"
    );
}

fn race_board() -> String {
    read("desktop/ui/src/lib/views/Review.svelte")
}

// Scenario: Calles lado a lado con procedencia visible
#[test]
fn each_lane_shows_its_agent_its_subscription_its_state_and_its_diff() {
    let board = race_board();
    // The provenance the contract now carries, all of it read from the lane and
    // none of it inferred from a neighbour.
    for field in [
        "lane.source",
        "lane.profile",
        "lane.level",
        "lane.sessionId",
        "lane.committed",
        "lane.baseRev",
    ] {
        assert!(board.contains(field), "the lane header reads {field}");
    }
    // Absence has exactly one face, and it is not a blank.
    assert!(
        board.contains("$t(\"race.unknown\")"),
        "a lane the daemon said nothing about is marked unknown, not left empty"
    );
    // A lane that has one is named by what its configuration is called today
    // (flota-en-arbol D2); one that has none still says so.
    assert!(
        board.contains("lane.profile ? configNameOf(lane.profile, $fleet) : $t(\"race.unknown\")"),
        "a lane with no subscription says so instead of borrowing one"
    );
    // State is signal plus word in all three rows, never colour alone.
    for pair in [
        ("race.turn.running", "▸"),
        ("race.commit.done", "◆"),
        ("race.checkpoint.have", "⌖"),
    ] {
        assert!(board.contains(pair.0), "{} is a word, not a colour", pair.0);
        assert!(board.contains(pair.1), "{} carries a signal too", pair.0);
    }
    // The turn state is the live session's, not a guess from the diff.
    assert!(
        board.contains("$allSessions.find((s) => s.sessionId === lane.sessionId)"),
        "a running turn is one the daemon still lists as live"
    );
    // Each lane renders its own diff against its own base, with the shared
    // parser: the board and the review cannot read the same text two ways.
    assert!(
        board.contains("fileSections(lane.diff)")
            && board.contains("short(lane.baseRev ?? baseRev)"),
        "the lane's diff is against the lane's base"
    );
    let messages = read("desktop/ui/src/lib/messages.ts");
    for key in [
        "race.turn.never",
        "race.commit.none",
        "race.checkpoint.none",
    ] {
        assert_eq!(
            messages.matches(&format!("\"{key}\"")).count(),
            2,
            "{key} is catalogued in both languages"
        );
    }
}

// Scenario: Carrera sin competidores, estado vacío honesto
#[test]
fn a_task_without_competitors_says_so_and_offers_the_way_in() {
    let board = race_board();
    let empty = board
        .split("{#if picked && competitors.length === 0}")
        .nth(1)
        .expect("the board tells an empty race apart from a loaded one");
    let empty = empty
        .split("{:else if picked}")
        .next()
        .expect("empty branch");
    assert!(
        empty.contains("race.empty.title") && empty.contains("race.empty.hint"),
        "the empty board says what is missing: {empty}"
    );
    assert!(
        empty.contains("race.empty.assign") && empty.contains("assignRace()"),
        "and offers the gesture that fixes it, not a dead end: {empty}"
    );
    // The gesture is the contract's own assignment, with the picked task
    // already filled in — the user names the agents and nothing else.
    assert!(
        board.contains("request(\"worktree/assign\", {")
            && board.contains("tasks: [{ change: picked.change, task: picked.task, agents }]"),
        "assigning goes through the daemon with the task already known"
    );
    assert!(
        board.contains("await refreshBoard(picked.change, picked.task)"),
        "and the board shows the lanes it just created"
    );
}

// Scenario: El tablero refleja el turno concluido
#[test]
fn the_board_follows_the_turns_it_started_and_says_which_ones_it_cannot() {
    let board = race_board();
    // The board listens to the session stream while a task is open.
    assert!(
        board.contains("onSessionEvent((message) =>"),
        "the board subscribes to the session stream"
    );
    let listener = board
        .split("onSessionEvent((message) =>")
        .nth(1)
        .expect("the board listens")
        .split("\n  );")
        .next()
        .expect("body");
    // A turn is followed when it belongs to this board: one it started, or one
    // already named by a lane. Anything else is somebody else's stream.
    assert!(
        listener.contains("ownTurns.has(message.sessionId)")
            && listener
                .contains("competitors.some((lane) => lane.sessionId === message.sessionId)"),
        "the board follows its own turns and its lanes', not every session: {listener}"
    );
    // A dispatch answers only when the turn is over, so the session id is
    // learned from the stream that runs meanwhile.
    assert!(
        listener.contains("message.event.type === \"session_started\"")
            && listener.contains("running"),
        "a session started while dispatching is adopted as this board's: {listener}"
    );
    // The end of a followed turn re-reads the board — no reload.
    assert!(
        listener.contains("message.event.type === \"session_ended\"")
            && listener.contains("refreshBoard(picked.change, picked.task)"),
        "a finished turn re-reads the lanes in place: {listener}"
    );
    // What it cannot follow, it declares — with the gesture that fixes it.
    assert!(
        board.contains("race.live.note") && board.contains("race.live.refresh"),
        "the board states the limit of what it can follow, and offers the refresh"
    );
    let es = read("desktop/ui/src/lib/messages.ts");
    assert!(
        es.contains("no llega hasta aquí") && es.contains("does not reach here"),
        "the limitation is spelled in both languages, not implied"
    );
}

// Scenario: Acción destructiva solo con confirmación explícita
#[test]
fn a_destructive_race_action_reaches_the_daemon_only_after_a_confirmation() {
    let board = race_board();
    // The race acts through the contract's own verbs, on the lane it acts on.
    for method in [
        "worktree/dispatch",
        "checkpoint/revert",
        "commit/task",
        "worktree/merge-file",
    ] {
        assert!(
            board.contains(&format!("openAction(\"{method}\"")),
            "the board offers `{method}` on the lane"
        );
    }
    // Which of them is destructive is the registry's word, not this view's
    // opinion: the same mark the palette obeys.
    assert!(
        board.contains("REGISTRY.find((entry) => entry.method === action?.method)?.dangerous"),
        "the danger of an action is read from the registry, never hardcoded here"
    );

    // Submitting a destructive action raises the dialog INSTEAD of sending.
    let submit = board
        .split("function submit()")
        .nth(1)
        .expect("the board has a send button")
        .split("\n  }")
        .next()
        .expect("body");
    assert!(
        submit.contains("if (dangerous) {") && submit.contains("confirming = true;"),
        "a destructive action raises the confirmation: {submit}"
    );
    assert!(
        submit.contains("return;"),
        "and returns without sending anything: {submit}"
    );
    assert!(
        !submit.contains("request("),
        "the send path of a destructive action never reaches the daemon directly: {submit}"
    );

    // The dialog's two exits: confirm sends, cancel sends nothing at all — it
    // only lowers the dialog, leaving the composed action untouched.
    let dialog = board
        .split("{#if confirming && action}")
        .nth(1)
        .expect("the board raises a confirmation dialog")
        .split("{/if}")
        .next()
        .expect("dialog");
    assert!(
        dialog.contains("onConfirm={() => void perform()}"),
        "confirming is what performs the action: {dialog}"
    );
    let cancel = dialog
        .split("onCancel=")
        .nth(1)
        .expect("the dialog can be cancelled")
        .split('\n')
        .next()
        .expect("handler");
    assert!(
        cancel.contains("confirming = false"),
        "cancelling only lowers the dialog: {cancel}"
    );
    assert!(
        !cancel.contains("perform") && !cancel.contains("request("),
        "cancelling sends nothing at all: {cancel}"
    );

    // The parameters are the contract's own typed form, and the `confirm` a
    // destructive verb carries is left FALSE: the daemon's guard stays a
    // decision the human takes, not a default this surface ticked for them.
    assert!(
        board.contains("<MethodForm") && board.contains("method={action.method}"),
        "the action is composed in the generated typed form"
    );
    assert!(
        board.contains("confirm: false"),
        "the contract's confirm is never pre-ticked by the board"
    );
}

// Scenario: Inteligencia con servidor del usuario
// Scenario: Degradación honesta sin servidor
#[test]
fn code_intelligence_rides_the_users_own_server_or_says_it_cannot() {
    let lsp = read("desktop/ui/src/lib/editor/lsp.ts");
    for method in [
        "textDocument/completion",
        "textDocument/definition",
        "textDocument/formatting",
        "textDocument/references",
        "textDocument/rename",
    ] {
        assert!(
            lsp.contains(method),
            "the surface asks the server for {method}"
        );
    }
    let hub = read("desktop/src/lsp.rs");
    assert!(
        hub.contains("publishDiagnostics"),
        "diagnostics arrive from the server, not from a local guess"
    );
    // Nothing is bundled: the server is found on PATH or it is absent.
    assert!(
        hub.contains("which") || hub.contains("PATH") || hub.contains("probe"),
        "the server is the user's own, discovered on PATH"
    );
    // Without a server the actions are not offered and the state is stated.
    let editor = read("desktop/ui/src/lib/views/Editor.svelte");
    assert!(
        editor.contains("{#if lspLabel}"),
        "the server-backed actions appear only with a server"
    );
    let catalog = read("desktop/ui/src/lib/messages.ts");
    assert!(
        catalog.contains("\"editor.lsp.none\""),
        "and the absence is stated in words"
    );
    // A rename lands through the daemon like any other edit.
    assert!(
        editor.contains("await saveFile(root, path, after, target, true)"),
        "the rename's edits are written by the daemon, file by file"
    );
}

// Scenario: Primer uso enseña el modelo
#[test]
fn the_first_run_teaches_the_shell_that_exists() {
    let onboarding = read("desktop/ui/src/lib/components/Onboarding.svelte");
    for key in [
        "onboarding.intro",
        "onboarding.views",
        "onboarding.palette",
        "onboarding.permissions",
    ] {
        assert!(onboarding.contains(key), "the first run teaches {key}");
    }
    let catalog = read("desktop/ui/src/lib/messages.ts");
    let views: Vec<&str> = catalog
        .lines()
        .filter(|line| line.contains("Cinco vistas") || line.contains("Five views"))
        .collect();
    assert_eq!(
        views.len(),
        2,
        "the lesson counts the views the shell actually keys, in both languages: {views:?}"
    );
    // What it teaches matches what the shell binds.
    let app = app();
    let keyed = app
        .split("const KEYED_VIEWS: ViewId[] = [")
        .nth(1)
        .expect("KEYED_VIEWS")
        .split(']')
        .next()
        .expect("list");
    assert_eq!(
        keyed.matches('"').count() / 2,
        5,
        "five views are keyed: {keyed}"
    );
    assert!(
        app.contains("event.key >= \"1\" && event.key <= \"5\""),
        "and the digits cover them"
    );
}

// Scenario: Flujo completo por teclado
#[test]
fn every_action_of_the_shell_is_reachable_from_the_keyboard() {
    let app = app();
    // Views, palette, launcher, tray, help and back: all keyed.
    for (key, what) in [
        ("event.key >= \"1\" && event.key <= \"5\"", "the views"),
        ("event.key === \":\"", "the palette"),
        ("=== \"n\"", "a new session"),
        ("event.key === \"a\"", "the tray"),
        ("event.key === \"?\"", "the help"),
        ("event.key === \"Escape\"", "going back"),
    ] {
        assert!(app.contains(key), "{what} has a key: {key}");
    }
    // Overlays trap Escape themselves, so the shell never swallows their keys.
    for overlay in [
        "desktop/ui/src/lib/components/Palette.svelte",
        "desktop/ui/src/lib/components/Onboarding.svelte",
        "desktop/ui/src/lib/components/ProjectSwitcher.svelte",
        "desktop/ui/src/lib/components/ConfirmDialog.svelte",
    ] {
        let source = read(overlay);
        assert!(source.contains("Escape"), "{overlay} closes on Escape");
        assert!(
            source.contains("stopPropagation") || source.contains("svelte:window"),
            "{overlay} owns its keys while it is open"
        );
    }
    // Focus is always visible, and no control is removed from the tab order.
    let css = read("desktop/ui/src/app.css");
    assert!(
        css.contains(":focus-visible") && css.contains("outline"),
        "focus is visible by rule"
    );
    let root = repo_root().join("desktop/ui/src");
    let mut stack = vec![root];
    let mut offenders = Vec::new();
    while let Some(dir) = stack.pop() {
        for entry in std::fs::read_dir(&dir).expect("read src").flatten() {
            let path = entry.path();
            if path.is_dir() {
                stack.push(path);
                continue;
            }
            if path.extension().is_some_and(|e| e == "svelte") {
                let text = std::fs::read_to_string(&path).unwrap_or_default();
                // A container taking programmatic focus (a dialog panel) is
                // correct focus management; an INTERACTIVE control removed from
                // the tab order is not.
                //
                // The detector now sees BOTH forms. It used to match only the
                // literal `tabindex="-1"`, so a control taken out of the tab
                // order by an expression — `tabindex={x ? 0 : -1}` — passed
                // unseen. That was the blind spot, and closing it is the point
                // of this amendment (sidebar-ajustable-y-pestanas design D8).
                for (index, line) in text.lines().enumerate() {
                    let literal = line.contains("tabindex=\"-1\"");
                    let dynamic = line.contains("tabindex={") && line.contains("-1");
                    if !literal && !dynamic {
                        continue;
                    }
                    let head = text.lines().take(index + 1).collect::<Vec<_>>().join(
                        "
",
                    );
                    let tag_start = head.rfind('<').unwrap_or(0);
                    let tag = &head[tag_start..];
                    let interactive = tag.starts_with("<button")
                        || tag.starts_with("<a ")
                        || tag.starts_with("<input")
                        || tag.starts_with("<select")
                        || tag.starts_with("<textarea");
                    // The one exemption, and it is narrow: the WAI-ARIA tabs
                    // pattern REQUIRES a roving tabindex — exactly one tab in
                    // the tab order, the arrows moving between the rest. The
                    // strip is reached by Tab and traversed by arrow keys, so
                    // nothing is unreachable; `the_tab_strip_is_traversable_by_
                    // arrow_keys` is what pays for this exemption.
                    let roving_tab = tag.contains("role=\"tab\"");
                    // A second exemption, as narrow as the first and for the
                    // same reason: the WAI-ARIA treegrid pattern makes a tree
                    // ONE tab stop — the row the keyboard is on — and puts the
                    // controls of that row, and of no other, in the tab order.
                    // Every row is reached with the arrows and its controls
                    // with Tab from it, so nothing is unreachable;
                    // `the_fleet_is_a_tree_grid_with_one_tab_stop`, in
                    // `scenarios_fleet.rs`, is what pays for this one and keeps
                    // the mark inside the fleet's tree (flota-en-arbol D1).
                    let row_control = tag.contains("data-row-control");
                    if interactive && !roving_tab && !row_control {
                        offenders.push(format!("{}:{}", path.display(), index + 1));
                    }
                }
            }
        }
    }
    assert!(
        offenders.is_empty(),
        "no control is taken out of the tab order: {offenders:?}"
    );
}

// ---- shell canvas (gui-acabado-y-cierre-sdd) ---------------------------------

// Scenario: La vista ocupa el alto disponible
#[test]
fn the_routed_view_owns_the_height_between_the_bars() {
    let app = app();
    // The central column is a flex column: bars at natural height, the routed
    // view takes the remainder. A fixed grid row template is forbidden here —
    // the daemon banner and the notices are conditional children, and a
    // template that counts rows stops filling the window when they are absent.
    assert!(
        app.contains("flex-direction: column"),
        "the central column stacks as a flex column"
    );
    assert!(
        !app.contains("grid-template-rows"),
        "no fixed row template: conditional bars would displace the view"
    );
    assert!(
        app.contains("flex: 1 1 0"),
        "the routed view claims the remaining height"
    );
}

// Scenario: Filas del árbol sin recorte
#[test]
fn tree_rows_never_compress_below_their_line() {
    let editor = read("desktop/ui/src/lib/views/Editor.svelte");
    // `.tree` and `.results` are scrolling flex columns; without an explicit
    // no-shrink their rows compress below the line height when the tree
    // outgrows the panel, clipping every label.
    let node_rule = editor
        .find(".node,")
        .and_then(|start| {
            editor[start..]
                .find('}')
                .map(|end| &editor[start..start + end])
        })
        .expect("the tree row rule exists");
    assert!(
        node_rule.contains("flex: 0 0 auto"),
        "tree and result rows never shrink: {node_rule}"
    );
}

// ---- pending gate in the change listing (sesion-esperando) -------------------

// Scenario: Gate pendiente descubrible en el listado
#[test]
fn the_change_table_shows_which_artifact_awaits_a_gate() {
    let project = read("desktop/ui/src/lib/views/Project.svelte");
    // The listing carries the gate as its own column, so a change awaiting a
    // human decision is legible without opening it.
    assert!(
        project.contains("project.col.gate"),
        "the changes table has a gate column"
    );
    assert!(
        project.contains("change.gatePending"),
        "the row reads the contract's gatePending"
    );
    assert!(
        project.contains("project.gateOn") && project.contains("change.gateArtifact"),
        "a pending gate names the artifact it is about"
    );
    // Absence is stated, never invented.
    assert!(
        project.contains(":else"),
        "a change with no gate renders the empty marker, not a blank cell"
    );
    // Both languages carry the new keys (the i18n lint enforces parity; this
    // asserts the keys exist at all).
    let messages = read("desktop/ui/src/lib/messages.ts");
    for key in ["project.col.gate", "project.gateOn", "project.gateWaiting"] {
        assert_eq!(
            messages.matches(&format!("\"{key}\"")).count(),
            2,
            "`{key}` is defined in both languages"
        );
    }
}

// ---- icon-and-label controls (pulido-pre-anuncio) ----------------------------

// Scenario: Icono y etiqueta en una línea
#[test]
fn the_global_button_skin_lays_icon_and_label_on_one_line() {
    let css = read("desktop/ui/src/app.css");
    // The bare element rule, not `.ghost`/`.primary` variants: the alignment
    // must come from the skin itself, so a plain `<button>` with an icon and a
    // label renders correct without any local re-declaration (design D1 — the
    // per-component repetition WAS the root cause).
    let rule = css
        .split("\nbutton {")
        .nth(1)
        .expect("the shared button skin has a bare element rule")
        .split('}')
        .next()
        .expect("rule body");
    for declaration in [
        "display: inline-flex",
        "align-items: center",
        "gap: var(--sp-2)",
    ] {
        assert!(
            rule.contains(declaration),
            "the global button rule declares `{declaration}`: {rule}"
        );
    }
    // The root cause pair: Icon's svg is a block box, which is exactly why a
    // button without a flex display breaks the line. If Icon ever stops doing
    // this, the global rule still holds; if the rule ever goes, this test says
    // why it existed.
    let icon = read("desktop/ui/src/lib/components/Icon.svelte");
    assert!(
        icon.contains("display: block"),
        "Icon's svg is a block box, which is what the skin's flex display absorbs"
    );
}

// Scenario: La acción de flota sin falso contador
#[test]
fn the_fleet_action_carries_no_embedded_shortcut_hint() {
    let messages = read("desktop/ui/src/lib/messages.ts");
    let labels: Vec<&str> = messages
        .lines()
        .filter(|line| line.contains("\"sessions.empty.fleet\""))
        .collect();
    assert_eq!(labels.len(), 2, "the label exists in both languages");
    for label in labels {
        // In an empty state that says "no sessions", a parenthesized number
        // next to "fleet" reads as a live agent count — which it is not. The
        // shortcut hint does not travel embedded in a catalog string.
        assert!(
            !label.contains('(') && !label.contains(')'),
            "the fleet action label suggests no count: {label}"
        );
    }
}

// Scenario: El atajo conserva su afordancia
#[test]
fn the_fleet_shortcut_keeps_its_home_in_the_sidebar() {
    let sidebar = read("desktop/ui/src/lib/components/Sidebar.svelte");
    // The shortcut's dedicated affordance: the sidebar renders a `kbd` per
    // keyed navigation item, and the Fleet item is keyed 4.
    assert!(
        sidebar.contains("<kbd>{item.key}</kbd>"),
        "the sidebar shows each item's shortcut as kbd"
    );
    assert!(
        sidebar.contains("{ id: \"fleet\", icon: \"fleet\", key: \"4\" }"),
        "the Fleet item keeps its key"
    );
}

// Scenario: Par de acciones del estado vacío a altura pareja
#[test]
fn empty_state_actions_keep_their_natural_height() {
    let empty = read("desktop/ui/src/lib/components/EmptyState.svelte");
    let rule = empty
        .split(".actions {")
        .nth(1)
        .expect("the empty state has an actions row")
        .split('}')
        .next()
        .expect("rule body");
    // The default `stretch` was what equalized a healthy button to a broken
    // one — and what made wrapped lines diverge, each stretching on its own.
    assert!(
        rule.contains("align-items: center"),
        "each action keeps its natural height instead of stretching: {rule}"
    );
    assert!(
        rule.contains("flex-wrap: wrap"),
        "the row wraps, so the alignment rule must cover the wrapped case: {rule}"
    );
}

// ---- the conversational reading ----------------------------------------------

// Scenario: Un turno se pliega de prompt a cierre
// Scenario: El pensamiento no se mezcla con la respuesta
// Scenario: Evento no clasificable cae a la vista, no al olvido
#[test]
fn the_conversation_is_a_fold_over_the_log_that_drops_nothing() {
    // The fold is a pure module precisely so its grammar can be executed rather
    // than inspected: the cases below run in CI (`npm test --prefix
    // desktop/ui`), and this test links them to the scenarios they prove.
    let tests = read("desktop/ui/tests/conversation.test.ts");
    for case in [
        "Un turno se pliega de prompt a cierre",
        "El pensamiento no se mezcla con la respuesta",
        "Evento no clasificable cae a la vista, no al olvido",
        "Las tres formas de actualizacion del agente se leen como prosa",
    ] {
        assert!(
            tests.contains(case),
            "the fold has an executed case for: {case}"
        );
    }
    // And the drill-in renders that fold rather than a second source of truth.
    let detail = read("desktop/ui/src/lib/views/SessionDetail.svelte");
    assert!(
        detail.contains("fold(") && detail.contains("from \"../conversation\""),
        "the conversation view reads the fold, not its own parse of the events"
    );
    // The operator log is a tab of the session's panel, read beside the
    // conversation instead of in its place (paneles-a-un-gesto D5).
    assert!(
        detail.contains("{#snippet logTab()}") && detail.contains("{#if id === \"log\"}"),
        "the operator log stays one gesture away"
    );
    assert!(
        !detail.contains("conv.reading.") && !detail.contains("class:log="),
        "and no switch in the header replaces one reading with the other"
    );
}

// Scenario: El turno vacío se lee en la conversación
// Scenario: Un turno con salida no muestra el aviso
#[test]
fn an_empty_turn_is_told_as_a_state_with_a_glyph_a_word_and_a_remedy() {
    // The fold's grammar is executed by `conversation.test.ts`; this pins the
    // cases and that the view renders the item it produces (turno-vacio-es-error
    // design D5).
    let tests = read("desktop/ui/tests/conversation.test.ts");
    for case in [
        "El turno vacío se lee en la conversación",
        "Un turno con salida no muestra el aviso",
    ] {
        assert!(
            tests.contains(case),
            "the fold has an executed case for: {case}"
        );
    }
    let fold = read("desktop/ui/src/lib/conversation.ts");
    assert!(
        fold.contains("event.type === \"turn_empty\"") && fold.contains("kind: \"empty\""),
        "the fold reads the verdict as its own item"
    );
    let detail = read("desktop/ui/src/lib/views/SessionDetail.svelte");
    let block = detail
        .split("{:else if item.kind === \"empty\"}")
        .nth(1)
        .expect("the conversation renders the empty-turn item")
        .split("{:else if")
        .next()
        .expect("its block");
    for piece in [
        "∅",
        "$t(\"conv.emptyTurn\")",
        "$t(\"conv.emptyTurn.remedy\")",
    ] {
        assert!(
            block.contains(piece),
            "a glyph, a word and the remedy, never colour alone: {piece}"
        );
    }
    let messages = read("desktop/ui/src/lib/messages.ts");
    for key in ["\"conv.emptyTurn\":", "\"conv.emptyTurn.remedy\":"] {
        assert_eq!(
            messages.matches(key).count(),
            2,
            "both languages carry {key}"
        );
    }
}

// Scenario: El conmutador no pierde nada
// Scenario: Conmutar entre conversación y log de operador
#[test]
fn switching_readings_keeps_every_event_and_the_reader_s_place() {
    // The invariant is a property of the fold, and it is executed: each item
    // carries the ids of the events it accounts for, and the union of those is
    // exactly the events handed in — so the two readings cannot show different
    // sets, whatever the grammar does with them.
    let tests = read("desktop/ui/tests/conversation.test.ts");
    for case in [
        "El conmutador no pierde nada",
        "Conmutar entre conversación y log de operador",
    ] {
        assert!(
            tests.contains(case),
            "the switch invariant has an executed case for: {case}"
        );
    }
    let fold = read("desktop/ui/src/lib/conversation.ts");
    assert!(
        fold.contains("eventIds"),
        "every item declares which events it accounts for"
    );

    let detail = read("desktop/ui/src/lib/views/SessionDetail.svelte");
    // The count is on screen in both readings, so the user can check it rather
    // than take the design note's word for it.
    assert!(
        detail.contains("conv.events") && detail.contains("events.length"),
        "the event count is rendered, and it counts received events"
    );
    // The injected "cut" marker is NOT a received event and must not inflate it.
    assert!(
        detail.contains("lines.filter((line) => !line.cut)"),
        "the connection-cut marker is excluded from the count and from the fold"
    );
    // The log is read beside the conversation, so opening it is not a switch:
    // the conversation stays where its reader left it, and nothing that opens a
    // tab of the panel moves it (paneles-a-un-gesto D5).
    let opener = detail
        .split("async function showTab")
        .nth(1)
        .expect("a tab of the panel is opened by a function")
        .split("\n  function ")
        .next()
        .expect("the function's body");
    assert!(
        !opener.contains("scroller") && !opener.contains("scrollTop"),
        "opening the log leaves the conversation's reader where they were"
    );
    assert!(
        !detail.contains("function switchReading"),
        "there is no switch left to lose one's place in"
    );
}

// Scenario: Decidir un permiso sin salir de la conversación
// Scenario: Tarjeta ya resuelta no es accionable
// Scenario: La bandeja sigue siendo la vista completa
#[test]
fn an_inline_permission_card_decides_the_same_queue_or_decides_nothing() {
    let detail = read("desktop/ui/src/lib/views/SessionDetail.svelte");
    // The same method the tray calls: another view of one queue, not a second.
    assert!(
        detail.contains("await decidePending(waitingOn.requestId, optionId, rule)"),
        "the composer resolves the proxy's request by id"
    );
    // The request id lives in the queue, not in the log event, so a card is
    // actionable only WHILE the queue still holds a request for this session.
    assert!(
        detail.contains("if (!waitingOn || waitingOn.expired) return null;"),
        "an expired or absent request leaves no live card"
    );
    assert!(
        detail.contains("{:else}") && detail.contains("conv.permissionStale"),
        "a card that no longer decides says so instead of keeping its buttons"
    );
    // And the tray keeps listing it: the conversation removes nothing from it.
    let tray = read("desktop/ui/src/lib/views/Permissions.svelte");
    assert!(
        tray.contains("refreshPending") && tray.contains("$pending"),
        "the tray still renders the whole queue on its own"
    );
}

#[test]
fn every_declared_event_type_has_a_glyph_and_a_tone() {
    // The map covered 19 of the contract's 20 types, and the gap was invisible
    // because an unmapped type falls back to the neutral style — correct
    // behaviour that also hides the omission. Derived from the contract rather
    // than counted by hand, so the next variant cannot slip in unstyled.
    let proto = read("proto/meltemi-proto/src/lib.rs");
    let body = proto
        .split("pub enum SessionEventKind {")
        .nth(1)
        .expect("the contract declares its session events")
        .split("\n}")
        .next()
        .expect("the enum closes");
    let variants: Vec<String> = body
        .lines()
        // `SessionCancelled {},` carries no field and closes on its own line.
        .filter_map(|line| {
            let name = line.strip_prefix("    ")?.trim_end_matches(',');
            name.strip_suffix(" {").or_else(|| name.strip_suffix(" {}"))
        })
        .filter(|name| name.chars().next().is_some_and(char::is_uppercase))
        .map(|name| {
            let mut snake = String::new();
            for (index, character) in name.char_indices() {
                if character.is_uppercase() && index > 0 {
                    snake.push('_');
                }
                snake.extend(character.to_lowercase());
            }
            snake
        })
        .collect();
    assert!(variants.len() >= 20, "the enum was parsed: {variants:?}");

    let detail = read("desktop/ui/src/lib/views/SessionDetail.svelte");
    let style = detail
        .split("const EVENT_STYLE")
        .nth(1)
        .expect("the transcript styles its events")
        .split("};")
        .next()
        .expect("the map closes");
    for variant in &variants {
        assert!(
            style.contains(&format!("{variant}: {{")),
            "event type `{variant}` has no glyph and tone"
        );
    }
}

// ---- projects in the navigation ----------------------------------------------

// Scenario: La sección de proyectos está siempre visible
#[test]
fn the_projects_section_is_permanent_chrome() {
    let sidebar = read("desktop/ui/src/lib/components/Sidebar.svelte");
    // A titled section in the sidebar itself, not something a modal reveals.
    assert!(
        sidebar.contains("class=\"sectionTitle\"") && sidebar.contains("projects.title"),
        "the projects section is named where it lives"
    );
    assert!(
        sidebar.contains("role=\"tree\""),
        "and it renders the tree of known projects"
    );
    // With no projects it says so rather than rendering an unexplained gap.
    assert!(
        sidebar.contains("projects.empty"),
        "an empty registry is stated, not left blank"
    );
    // The shell mounts it once, outside the routed view, so no view can hide it.
    let app = app();
    assert!(
        !main_region(&app).contains("<Sidebar"),
        "the section cannot be displaced by whatever view is open"
    );
}

// ---- the buckets inside each project ------------------------------------------

// Scenario: Cuatro estados, cuatro cubetas en orden de señal
// Scenario: Una cubeta vacía no ocupa sitio
// Scenario: Las detenidas no desbordan la barra
#[test]
fn each_project_node_orders_its_sessions_by_what_they_ask_of_you() {
    // The split itself is executed by `tree.test.ts`; this pins that those
    // cases exist and that the bar consumes that module rather than deciding
    // the order inline, where the executed test could not see it.
    let tests = read("desktop/ui/tests/tree.test.ts");
    for case in [
        "four states, four buckets in signal order",
        "an empty bucket takes up no room",
        "the stopped bucket shows only the most recent, and says how many there are",
    ] {
        assert!(tests.contains(case), "the executed case is missing: {case}");
    }

    let sidebar = read("desktop/ui/src/lib/components/Sidebar.svelte");
    assert!(
        sidebar.contains("bucketSessions,") && sidebar.contains("bucketSessions(group.sessions)"),
        "the tree iterates the tested buckets, not the flat listing"
    );
    assert!(
        !sidebar.contains("group.sessions.slice("),
        "no second cut of the sessions survives beside the bucket's own"
    );
    // Glyph AND word AND count in the header: the terminal rule applies here
    // too, because colour alone is not a status.
    assert!(
        sidebar.contains("BUCKET_GLYPH[bucket.id]")
            && sidebar.contains("$t((\"nav.bucket.\" + bucket.id) as never)")
            && sidebar.contains("{bucket.total}"),
        "a bucket header says its glyph, its word and how many it holds"
    );
    // The count is the whole bucket, so the offer to see the rest can only
    // appear when the cap actually left something out.
    assert!(
        sidebar.contains("{#if bucket.capped}") && sidebar.contains("nav.bucket.seeAll"),
        "a capped bucket offers the way to the rest, by the count it declared"
    );
    assert!(
        sidebar.contains("switchProject(group.root); onNavigate(\"sessions\")"),
        "and that way switches the project before it goes to the view"
    );

    // The glyph table of the bar and the design system's status vocabulary are
    // one table. `waiting_permission` is the one the bar used to spell its own
    // way, so it is the one worth reading out of both files.
    let design = read("docs/ux/design-system.md");
    assert!(
        design.contains("| waiting_permission | `●`"),
        "the design system spells a pending decision `●`"
    );
    let glyphs = sidebar
        .split("function stateGlyph")
        .nth(1)
        .expect("the bar declares its glyphs")
        .split(
            "
  }",
        )
        .next()
        .expect("body");
    assert!(
        glyphs.contains("case \"waiting_permission\":") && glyphs.contains("return \"●\";"),
        "and the bar spells it the same way: {glyphs}"
    );
}

// Scenario: La fila dice el título y si está abierta
#[test]
fn a_session_row_says_what_it_is_about_and_whether_it_is_open() {
    let sidebar = read("desktop/ui/src/lib/components/Sidebar.svelte");
    // Untitled rows carry the agent and the local start time.
    assert!(
        sidebar.contains("if (session.title) return session.title;")
            && sidebar.contains("dayTime(session.startedAt, $locale)")
            && !sidebar.contains("session.sessionId.slice("),
        "the row leads with the title, and says agent and time without one"
    );
    assert!(
        sidebar.contains("{rowLabel(session)}"),
        "and the row draws that label"
    );
    // The subscription pill survives this change: two subscriptions of the same
    // agent have to stay distinguishable in the tree.
    assert!(
        sidebar.contains("{#if session.profile}") && sidebar.contains("class=\"pill sub\""),
        "the row keeps the subscription name that tells two of the same agent apart"
    );
    // Open in a tab is shape AND word, never colour alone.
    assert!(
        sidebar.contains("openIds.has(conversationIdOf(session))")
            && sidebar.contains("class=\"openMark\"")
            && sidebar.contains("nav.bucket.open"),
        "a session that holds a tab is marked with a shape and a word"
    );
    // The bar reads the shell's list; it does not keep a second one.
    let app = app();
    assert!(
        app.contains("openSessions={openSessions.map((t) => t.sessionId)}"),
        "the open ids come from the shell's own tab state, not from a copy"
    );
    // Activating a row goes through the same opener as everywhere else, which
    // is what makes it focus an existing tab instead of creating a second.
    assert!(
        sidebar.contains("onOpenSession(session.sessionId)"),
        "and activating a row opens or focuses its tab through the one opener"
    );
}

// Scenario: Seleccionar en la barra trae la pestaña al frente
// Scenario: Cerrar desde la barra cae en la vecina
// Scenario: Cerrar no es olvidar
// Scenario: Plegada, la tira sigue siendo el camino
#[test]
fn the_bar_governs_the_open_tabs_without_becoming_a_second_truth() {
    let sidebar = read("desktop/ui/src/lib/components/Sidebar.svelte");
    let app = app();

    // The section is the strip seen from the side: same set, same order.
    assert!(
        sidebar.contains("nav.open.title") && sidebar.contains("{#each openRows as row"),
        "the bar lists the open tabs in a section of its own, with the count"
    );
    assert!(
        sidebar.contains("openSessions.map((sessionId) => {"),
        "driven by the open ids, so a tab whose session the listing has not          caught up with still has a row"
    );
    // Selecting goes through the ONE opener, which is what makes it focus an
    // existing tab rather than create a second.
    assert!(
        sidebar.contains("onclick={() => onOpenSession(row.sessionId)}"),
        "activating a row brings its tab to the front through the one opener"
    );
    assert!(
        sidebar.contains("aria-current={current ? \"true\" : undefined}")
            && sidebar.contains("nav.open.current"),
        "the tab in front is marked by shape and word, not by colour alone"
    );

    // Closing is the SAME function the strip closes with, so the fallback —
    // left neighbour, then last, then the listing — cannot drift between them.
    assert!(
        sidebar.contains("onCloseSession?.(row.sessionId)") && sidebar.contains("nav.open.close"),
        "each row offers a close control with an accessible name"
    );
    assert!(
        app.contains("onCloseSession={closeSessionTab}"),
        "and the bar closes through the shell's own closer, not a copy of it"
    );
    assert!(
        sidebar.contains("if (event.key !== \"Delete\") return;"),
        "Delete on a focused row closes it, as in the strip"
    );
    // Closing a tab is not ending a session: the shell's closer only touches
    // tab state, so the session stays in its bucket with its state.
    let closer = app
        .split("function closeSessionTab")
        .nth(1)
        .expect("the shell declares its closer")
        .split(
            "
  }",
        )
        .next()
        .expect("body");
    for ending in ["session/cancel", "cancelSession", "session/stop"] {
        assert!(
            !closer.contains(ending),
            "closing a tab must not end the session: found `{ending}`"
        );
    }

    // Folded to the rail the section goes with the tree, and the strip is still
    // the way to every tab — nothing becomes unreachable.
    assert!(
        sidebar.contains(
            "aside.folded .tree,
  aside.folded .tabs,"
        ),
        "folded, the section hides with the tree"
    );
    assert!(
        app.contains("<SessionTabs"),
        "and the strip is mounted regardless of how the bar is folded"
    );
}

// Scenario: Un cambio de estado salta de cubeta sin animarse
#[test]
fn nothing_in_the_bar_animates_its_position() {
    // The bar now holds the bucket a permission request lands in. A row that
    // slid into place would be movement under the cursor while a decision is
    // being made, which the signal rules forbid — so the rule is enforced on
    // the file rather than left to discipline.
    let sidebar = read("desktop/ui/src/lib/components/Sidebar.svelte");
    for forbidden in [
        "transition:",
        "animate:",
        "@keyframes",
        "animation-name",
        "animation:",
    ] {
        assert!(
            !sidebar.contains(forbidden),
            "the bar must not animate: found `{forbidden}`"
        );
    }
    // A bucket is a plain element in document order: a row that changes state
    // is drawn in its new bucket on the next pass, and nothing moves it there.
    assert!(
        sidebar.contains("{#each bucketSessions(group.sessions) as bucket (bucket.id)}"),
        "the buckets are re-derived per draw rather than mutated in place"
    );
}

// Scenario: Acción rápida por proyecto lleva al compositor
#[test]
fn each_project_node_can_start_work_in_it() {
    let sidebar = read("desktop/ui/src/lib/components/Sidebar.svelte");
    assert!(
        sidebar.contains("onNewSessionIn(group.root)"),
        "each project node offers to start a session in it"
    );
    // Named for the screen reader as well as the eye, and always rendered: a
    // control revealed on hover is a control the keyboard cannot reach.
    assert!(
        sidebar.contains("nav.tree.newSession"),
        "the quick action says which project it starts work in"
    );
    assert!(
        !sidebar.contains(":hover .quick"),
        "the quick action must not be hover-revealed"
    );
    // Switching the scope stays a separate gesture on the same node.
    assert!(
        sidebar.contains("switchProject(group.root)"),
        "the node still switches the active project"
    );
    // And the action lands on the composer with that project already chosen.
    let app = app();
    assert!(
        app.contains("onNewSessionIn={(root) => openComposer(\"free\", root)}"),
        "the quick action routes to the composer, naming the project"
    );
    let home = read("desktop/ui/src/lib/views/Home.svelte");
    assert!(
        home.contains("$state(untrack(() => initialProject))"),
        "the composer opens on the project it was handed"
    );
}

// Scenario: Abrir una carpeta la registra antes de lanzar
#[test]
fn opening_a_folder_registers_it_by_contract_before_anything_runs() {
    let stores = read("desktop/ui/src/lib/stores.ts");
    let pick = stores
        .split("export async function pickAndRegisterProject")
        .nth(1)
        .expect("the surface has one place that opens and registers")
        .split("\n}")
        .next()
        .expect("body");
    assert!(
        pick.contains("pick_project_folder") && pick.contains("registerProject(picked)"),
        "the dialog's answer goes straight to the registry: {pick}"
    );
    assert!(
        pick.contains("if (!picked) return null;"),
        "a dismissed dialog sends nothing to the daemon: {pick}"
    );
    let register = stores
        .split("export async function registerProject")
        .nth(1)
        .expect("registerProject exists")
        .split("\n}")
        .next()
        .expect("body");
    assert!(
        register.contains("\"project/register\"") && register.contains("result.project.root"),
        "it registers by the contract method and keeps the CANONICAL root: {register}"
    );

    // Both doors the requirement names: the nav and the composer's chip.
    for (file, surface) in [
        ("desktop/ui/src/lib/components/Sidebar.svelte", "the nav"),
        ("desktop/ui/src/lib/views/Home.svelte", "the composer"),
    ] {
        let source = read(file);
        assert!(
            source.contains("projects.open") && source.contains("pickAndRegisterProject()"),
            "{surface} offers to open a folder through that one path"
        );
    }
}

// Scenario: Proyecto ausente en disco marcado en el árbol
#[test]
fn forgetting_says_what_it_does_not_do_and_an_absent_root_keeps_its_node() {
    let sidebar = read("desktop/ui/src/lib/components/Sidebar.svelte");
    // Forget is offered per node and confirmed with text about a LISTING.
    assert!(
        sidebar.contains("forgetProject(root)") && sidebar.contains("projects.forget.warning"),
        "forgetting goes through the contract method, behind its own confirmation"
    );
    // An absent root keeps its node, its mark and its next step.
    assert!(
        sidebar.contains("{#if !group.exists}") && sidebar.contains("projects.absent.remedy"),
        "a vanished root is marked and given its remedy instead of disappearing"
    );
    // The words matter more than the wiring here: the warning must not read as
    // a deletion, in either language.
    let catalog = read("desktop/ui/src/lib/messages.ts");
    for promise in [
        "No borra nada del disco",
        "Nothing on disk is deleted",
        "Reaparecerá en cuanto se vuelva a usar",
        "It comes back the moment it is used",
    ] {
        assert!(
            catalog.contains(promise),
            "the confirmation states: {promise}"
        );
    }
}

// ---- the conversational home -------------------------------------------------

// Scenario: Llegar y escribir
// Scenario: El método está a un gesto en el mismo compositor
// Scenario: El compositor no inventa contrato
#[test]
fn the_composer_arrives_focused_with_its_context_and_names_its_method() {
    let home = read("desktop/ui/src/lib/views/Home.svelte");
    // The three chips the scenario names, inside the composer.
    for chip in ["nav.project", "session.new.agent", "session.new.mode"] {
        assert!(home.contains(chip), "the composer shows its {chip} chip");
    }
    assert!(
        home.contains("initialMode = \"free\""),
        "and free is what is already selected"
    );
    // The caret is in the field on arrival: the user arrived to write.
    assert!(
        home.contains("box?.focus();"),
        "the composer takes the focus when it appears"
    );
    // The method each mode dispatches is declared before sending, not after.
    assert!(
        home.contains("{METHOD[option]}") && home.contains("each MODES as option"),
        "the mode menu names each method before it is selected"
    );

    // And it is never a method the parity matrix does not carry: read the map
    // out of the source rather than trusting a list written here.
    let map = home
        .split("const METHOD: Record<Mode, string> = {")
        .nth(1)
        .expect("the composer declares one method per mode")
        .split("};")
        .next()
        .expect("the map closes");
    let matrix = read("docs/paridad-nucleo.md");
    let mut modes = 0;
    for line in map.lines() {
        let Some((_, value)) = line.split_once(": \"") else {
            continue;
        };
        let method = value.split('"').next().expect("a method name");
        modes += 1;
        assert!(
            matrix.contains(&format!("`{method}`")),
            "the composer dispatches `{method}`, which the parity matrix does not carry"
        );
    }
    assert_eq!(modes, 3, "free, propose and explore: {map}");
}

// Scenario: Enviar navega hacia adentro
// Scenario: Los puntos de entrada vigentes rutean al compositor
#[test]
fn sending_walks_in_and_every_entry_point_arrives_at_the_composer() {
    let home = read("desktop/ui/src/lib/views/Home.svelte");
    let send = home
        .split("async function send()")
        .nth(1)
        .expect("the composer sends")
        .split("\n  }")
        .next()
        .expect("body");
    assert!(
        send.contains("message.event.type !== \"session_started\"")
            && send.contains("onOpenSession(message.sessionId)"),
        "the surface navigates on the session's own arrival event: {send}"
    );
    // And it does NOT settle for announcing a launch when it walked in.
    assert!(
        send.contains("if (!entered) {"),
        "the \"launched\" notice is only for the case where nothing was entered"
    );

    let app = app();
    // One door, and every entry point goes through it.
    // The thirteenth: a conversation whose configuration is gone continues in
    // a new one (conversacion-que-continua D5).
    assert_eq!(
        app.matches("openComposer(").count(),
        13,
        "all launch paths share the composer, including File, folder and Fleet"
    );
    for entry in [
        "openComposer();\n      return;",              // the shortcut
        "onNewSession={() => openComposer()}",         // the chrome
        "onPropose={() => openComposer(\"propose\")}", // the Project view
        "onNewSessionIn={(root) => openComposer(\"free\", root)}", // a nav node
    ] {
        assert!(app.contains(entry), "an entry point is missing: {entry}");
    }
    // And no modal launcher survives to compete with it.
    assert!(
        !app.contains("<NewSession"),
        "the modal launcher is retired, not merely bypassed"
    );
}

// Scenario: Instrucción encolada se declara encolada
// Scenario: Sesión terminada ofrece reanudar, no enviar
// Scenario: Enviar no interrumpe
#[test]
fn the_conversation_composer_states_what_the_daemon_answered() {
    let detail = read("desktop/ui/src/lib/views/SessionDetail.svelte");
    // Queued is queued, with the position the daemon gave.
    assert!(
        detail.contains("result.disposition === \"queued\"")
            && detail.contains("queuePosition: result.queuePosition"),
        "a queued instruction is reported as queued, with its place in the queue"
    );
    assert!(
        detail.contains("conv.queued"),
        "and it is stated in the composer, not implied by silence"
    );
    // A terminated but resumable session offers Resume in place of Send.
    assert!(
        detail.contains(
            "!LIVE.includes(session.state) && (session.pause !== undefined || session.resumable)"
        ) && detail.contains("? $t(\"sessions.resume\")"),
        "the button says resume when resuming is what would happen"
    );
    assert!(
        detail.contains("if (refused) return false;"),
        "a session that refused direction stops being offered a send"
    );
    // Sending never cancels: cancelling is its own control, behind confirmation.
    let send = detail
        .split("async function direct(")
        .nth(1)
        .expect("the composer directs")
        .split("\n  }")
        .next()
        .expect("body");
    assert!(
        !send.contains("session/cancel"),
        "sending must not touch the running turn: {send}"
    );
    // Interrupting, added later, does stop the turn in flight — but through
    // `session/direct` with a flag the user armed, never through
    // `session/cancel`, which ends the session (redirigir-turno).
    assert!(
        detail.contains("onclick={() => void direct()}"),
        "the primary send carries no interruption: it queues, as it always did"
    );
    assert!(
        detail.contains("confirmCancel = true") && detail.contains("<ConfirmDialog"),
        "cancelling stays a separate, explicit control"
    );
}

// Scenario: El modo se elige al lanzar y se ve en la sesión
// Scenario: Semi sin worktree dice cuál es su ámbito real
#[test]
fn the_mode_is_chosen_at_launch_and_visible_in_the_session() {
    let home = strip_comments(&read("desktop/ui/src/lib/views/Home.svelte"));
    // Chosen BEFORE the session starts, because a mode is a decision about
    // what this task may do, not a setting to discover afterwards.
    assert!(
        home.contains("bind:open={autonomyMenuOpen}") && home.contains("AUTONOMY_MODES"),
        "the launcher offers the modes: {home}"
    );
    // Declaring none is offered first and BY NAME: "your rules decide" is a
    // real answer, not the absence of one — and it is what every session did
    // before modes existed.
    assert!(
        home.contains(r#"$t("mode.none")"#)
            && home.contains("[AUTONOMY_MODES[0], null, ...AUTONOMY_MODES.slice(1)]")
            && home.contains("autonomy = option"),
        "declaring no mode is an option with a name of its own"
    );
    assert!(
        home.contains(r#"if (autonomy && mode === "free") params.mode = autonomy;"#),
        "and it travels only where a mode means something: the free session"
    );

    let detail = strip_comments(&read("desktop/ui/src/lib/views/SessionDetail.svelte"));
    // Always there while the session lives, and changed from there
    // (permisos-sin-ruido D7).
    // The menu is handed the session too, for what the warning of the mode
    // that stops asking says of its restore point (modo-sin-preguntas D3).
    assert!(
        detail.contains("<AutonomyMenu {sessionId} mode={session.mode} {session} />"),
        "the session shows what it is allowed to decide, where deciding happens"
    );
    let menu = read("desktop/ui/src/lib/components/AutonomyMenu.svelte");
    assert!(
        menu.contains("hint(one)") && menu.contains("setAutonomy("),
        "and each choice says what it lets through"
    );

    // A session started here runs on the user's project and creates no worktree:
    // what `semi` lets through is the project, and its line says so.
    let catalog = read("desktop/ui/src/lib/messages.ts");
    for says in [
        "\"mode.semi.hint\": \"Además, editar archivos del proyecto.\"",
        "\"mode.semi.hint\": \"Also editing files of the project.\"",
    ] {
        assert!(catalog.contains(says), "{says}");
    }

    let messages = read("desktop/ui/src/lib/messages.ts");
    for key in [
        "mode.label",
        "mode.manual",
        "mode.semi",
        "mode.autonomous",
        "mode.none",
        "mode.semi.hint",
        "mode.autonomous.hint",
    ] {
        assert_eq!(
            messages.matches(&format!("\"{key}\":")).count(),
            2,
            "`{key}` is written in both languages"
        );
    }
}

// Scenario: Se elige con búsqueda y se admite entrada libre
// Scenario: La ficha no inventa lo que no sabe
// Scenario: Cambiar en marcha se advierte
#[test]
fn the_model_is_searched_offered_and_never_priced() {
    let home = strip_comments(&read("desktop/ui/src/lib/views/Home.svelte"));

    // Searched, and free text admitted — the string is opaque to this surface
    // too, so it offers what it knows and accepts what it does not.
    assert!(
        home.contains("bind:value={modelQuery}") && home.contains("offeredModels"),
        "the picker searches: {home}"
    );
    assert!(
        home.contains(r#"$t("model.free""#) && home.contains("model = modelQuery.trim()"),
        "and a name it has never seen can still be chosen"
    );
    // Choosing nothing is offered first and by name.
    assert!(
        home.contains(r#"$t("model.default")"#) && home.contains("model = null"),
        "letting the agent's own configuration decide is an option with a name"
    );

    // What it knows is three things and no fourth: declared in a profile, seen
    // running here, and nothing else.
    assert!(
        home.contains("model.declared") && home.contains("model.known"),
        "the card names where each candidate came from"
    );

    // No prices, no credits. Meltemi has neither, and a price table would age
    // in silence — the worst kind of data, the kind that looks like authority.
    let messages = read("desktop/ui/src/lib/messages.ts");
    assert!(
        home.contains("model.noPrices"),
        "the picker says why there are no prices, instead of leaving a gap"
    );
    // The key that SAYS there are no prices is not pricing data, so it is taken
    // out of the haystack before the scan — otherwise this guard trips on its
    // own explanation, which it did the first time it ran.
    let without_the_disclaimer = home.replace("model.noPrices", "");
    for forbidden in [
        "price",
        "usd",
        "$/",
        "credit",
        "per 1m",
        "per million",
        "cost per",
    ] {
        assert!(
            !without_the_disclaimer.to_lowercase().contains(forbidden),
            "the picker must not carry pricing: found `{forbidden}`"
        );
    }

    // Changing it while a turn runs warns about what it actually costs.
    let detail = strip_comments(&read("desktop/ui/src/lib/views/SessionDetail.svelte"));
    assert!(
        detail.contains("model.live.warn") && detail.contains("{#if working}"),
        "a live change is warned about, and only while something is running"
    );
    assert!(
        detail.contains("governed.model") && detail.contains("session?.model"),
        "and the session shows the model that governed it: what the agent confirmed, \
         else its record (modelo-por-opcion-anunciada D6)"
    );

    for key in [
        "model.label",
        "model.default",
        "model.search",
        "model.free",
        "model.known",
        "model.declared",
        "model.noPrices",
        "model.live.warn",
    ] {
        assert_eq!(
            messages.matches(&format!("\"{key}\":")).count(),
            2,
            "`{key}` is written in both languages"
        );
    }
}

// ---- the harness in the Fleet drill-in -----------------------------------

// Scenario: La ficha de un agente muestra su harness con el origen
#[test]
fn the_fleet_drill_in_shows_the_harness_with_the_layer_each_piece_comes_from() {
    let fleet = strip_comments(&read("desktop/ui/src/lib/views/Fleet.svelte"));

    // It asks the daemon for the SELECTED agent, and for the project only when
    // one is open — without a project the answer is the user's own scopes,
    // which is what the panel then says.
    assert!(
        fleet.contains(r#""harness/effective""#) && fleet.contains("agent };"),
        "the drill-in asks about the agent it is showing: {fleet}"
    );
    assert!(
        fleet.contains("if (root) params.projectRoot = root;")
            && fleet.contains(r#"$t("harness.globalOnly")"#),
        "without a project it reads the global scopes and says so"
    );

    // Every piece carries the layer it came from.
    assert!(
        fleet.contains(r#"$t(("harness.layer." + rule.origin.layer) as never)"#),
        "each piece names its layer"
    );

    // And what does NOT apply is shown: covered by a more specific layer, or
    // unreadable with its reason, or an agent id the catalog does not know.
    assert!(
        fleet.contains("rule.problems") && fleet.contains(r#"$t("harness.covered""#),
        "the covered and the unreadable are on screen, not omitted"
    );
    assert!(
        fleet.contains("harness.unknownAgent"),
        "and so is a per-agent directory nobody can name"
    );

    // Read only: the authoring of a rule lives in its file.
    assert!(
        fleet.contains(r#"$t("harness.readOnly")"#),
        "the panel says it does not edit"
    );
    assert!(
        !fleet.contains("harness/set") && !fleet.contains("harness/write"),
        "and it invokes no writing verb, because none exists"
    );
}

// Scenario: La conversación dice la palanca rehusada
#[test]
fn the_conversation_says_the_refused_lever_what_was_asked_and_why() {
    // The fold reads the refusal as its own item, bounded, and an executed case
    // pins it; the view says it in words in both languages, and the session's
    // own ending is translated like every other (modelo-por-opcion-anunciada
    // design D4).
    let tests = read("desktop/ui/tests/conversation.test.ts");
    assert!(
        tests.contains("La conversación dice la palanca rehusada"),
        "the fold has an executed case for the refused lever"
    );
    let fold = read("desktop/ui/src/lib/conversation.ts");
    assert!(
        fold.contains("event.type === \"lever_refused\"")
            && fold.contains("kind: \"lever\"")
            && fold.contains("LEVER_LISTED"),
        "the fold reads the refusal as its own, bounded item"
    );
    let detail = read("desktop/ui/src/lib/views/SessionDetail.svelte");
    let block = detail
        .split("{:else if item.kind === \"lever\"}")
        .nth(1)
        .expect("the conversation renders the refused lever")
        .split("{:else if")
        .next()
        .expect("its block");
    for piece in [
        "⊘",
        "$t(\"conv.lever.refused\"",
        "requested: item.requested",
        "leverReason(item)",
        "$t(\"conv.lever.announced\"",
        "$t(\"conv.lever.more\"",
    ] {
        assert!(
            block.contains(piece),
            "a glyph, the lever, what was asked, why and what was announced: {piece}"
        );
    }
    assert!(
        detail.contains("`conv.lever.reason.${item.reason}`"),
        "the reason is put in words, never shown as the contract's identifier"
    );
    let messages = read("desktop/ui/src/lib/messages.ts");
    for key in [
        "\"conv.lever.refused\":",
        "\"conv.lever.model\":",
        "\"conv.lever.effort\":",
        "\"conv.lever.reason.not_announced\":",
        "\"conv.lever.reason.ambiguous\":",
        "\"conv.lever.reason.not_a_value\":",
        "\"conv.lever.reason.not_confirmed\":",
        "\"conv.lever.reason.mode_changed\":",
        "\"conv.lever.reason.no_answer\":",
        "\"conv.lever.kept\":",
        "\"conv.lever.movedMode\":",
        "\"conv.lever.announced\":",
        "\"conv.lever.more\":",
        "\"end.lever_refused\":",
    ] {
        assert_eq!(
            messages.matches(key).count(),
            2,
            "both languages carry {key}"
        );
    }
    // What governed is read off the log while the session runs: the record
    // learns an announced lever only when the session closes.
    assert!(
        detail.contains("lines[index].kind !== \"levers_applied\"")
            && detail.contains("staticModel || staticEffort")
            && detail.contains("governed.model")
            && detail.contains("governed.effort"),
        "the chip shows what the agent confirmed, not only what the record says"
    );
}

// Scenario: Ajustes muestra el diagnóstico y lo copia
#[test]
fn settings_shows_the_diagnosis_and_copies_it() {
    let host = read("desktop/src/lib.rs");
    assert!(
        host.contains("async fn doctor_report(") && host.contains("doctor::compose("),
        "the host composes the same report as the command line"
    );
    assert!(
        host.contains("doctor::ask_daemon(")
            && !host.contains("connect_or_start(&endpoint).await;\n    let report"),
        "asked on a connection of its own, which never starts a daemon"
    );
    assert!(
        host.contains("doctor_report,"),
        "and it is reachable from the surface"
    );

    let settings = read("desktop/ui/src/lib/views/Settings.svelte");
    assert!(settings.contains(r#"invoke<DoctorView>("doctor_report")"#));
    assert!(
        settings.contains("$locale === \"es\" ? row.es : row.en"),
        "each row in the surface's language"
    );
    assert!(
        settings.contains("doctorGlyph[row.status]")
            && settings.contains("$t(doctorWord[row.status])"),
        "a symbol and a word for every state"
    );
    assert!(settings.contains("words.remedy"), "and the remedy under it");
    assert!(
        settings.contains("navigator.clipboard.writeText(doctor.text)"),
        "copying puts the report on the clipboard"
    );
    for forbidden in ["fetch(", "XMLHttpRequest", "sendBeacon"] {
        assert!(
            !settings.contains(forbidden),
            "and nothing is sent anywhere: `{forbidden}` in Settings"
        );
    }
}

// ---- pantalla-quieta --------------------------------------------------------

// Scenario: Refrescar la lista no toca el transcript
// Scenario: Una sesión larga se lee entera
// Scenario: Un corte no deja huecos ni repite eventos
#[test]
fn the_transcript_is_read_once_and_only_grows() {
    let detail = read("desktop/ui/src/lib/views/SessionDetail.svelte");
    // One reader, and it is the only thing that asks for the log. What it does
    // with pages, bells and cuts runs in tests/log-tail.test.ts.
    // The thread of the conversation, every stretch of it
    // (conversacion-que-continua D2).
    assert_eq!(
        detail.matches("readThread(").count()
            + detail.matches("\"conversation/log\"").count()
            + detail.matches("\"session/log\"").count(),
        1,
        "the log has one reader"
    );
    assert!(
        detail.contains("const tail = tailLog({") && detail.contains("$effect(() => tail.stop);"),
        "and the reader lives as long as the panel"
    );
    // The daemon answers a page at a time, and one page was all the transcript of
    // a long session ever showed.
    let reader = read("desktop/ui/src/lib/log-tail.ts");
    assert!(
        reader.contains("read(held + missing.length, PAGE)")
            && reader.contains("held + missing.length >= page.total) break;"),
        "pages are asked for until the log's own total"
    );
    // What re-reads it is a string and a boolean: the session object is replaced
    // every few seconds by the list's own polling, and depending on it was what
    // reloaded the transcript with nothing having happened.
    let watching = detail
        .split("if (!projectRoot || !linked) return;")
        .nth(1)
        .expect("the subscription")
        .split("\n  });")
        .next()
        .expect("body");
    assert!(
        watching.contains("watchThread(") && watching.contains(".then(() => tail.pull())"),
        "interest comes before the read, so nothing falls between them: {watching}"
    );
    assert!(
        detail.contains("const projectRoot = $derived(session?.projectRoot ?? null);")
            && detail.contains("const linked = $derived($conn.state === \"connected\");"),
        "a refresh that says the same thing re-runs nothing"
    );
    let stores = read("desktop/ui/src/lib/stores.ts");
    assert!(
        stores.contains(
            "keepUnchanged(get(allSessions), onePerConversation(result.sessions, threads))"
        ),
        "and the list keeps the object of a session that did not change"
    );
}

// Scenario: Quien está al final sigue al final
// Scenario: Quien lee más arriba no se mueve
#[test]
fn the_reading_position_belongs_to_the_reader() {
    let detail = read("desktop/ui/src/lib/views/SessionDetail.svelte");
    // Every move to the end asks first whether the reader was there, except the
    // two gestures that go there on purpose.
    let observer = detail
        .split("new ResizeObserver(() => {")
        .nth(1)
        .expect("the end pin")
        .split("\n    });")
        .next()
        .expect("body");
    assert!(
        observer.contains("if (atBottom) box.scrollTo({ top: box.scrollHeight });"),
        "only a reader at the end is kept there: {observer}"
    );
    assert!(
        detail.contains("watch.observe(box);") && detail.contains("watch.observe(content);"),
        "whether the transcript grew or the panel shrank"
    );
    assert!(
        detail.contains("if (!atBottom) newLines += added.length;"),
        "a reader further up is told how much arrived"
    );
    // Being short of the end is also what a transcript that just grew looks
    // like, so only going up lets go of it.
    assert!(
        detail.contains("} else if (top < lastTop) {"),
        "growth alone never unpins the end"
    );
}

// Scenario: La cabecera cabe en una fila
// Scenario: El compositor nace con su alto
#[test]
fn the_session_screen_keeps_its_measures() {
    let detail = read("desktop/ui/src/lib/views/SessionDetail.svelte");
    let styles = detail.split("<style>").nth(1).expect("the styles");
    let header = styles
        .split("\n  header {")
        .nth(1)
        .expect("the header's rule")
        .split("\n  .transcript {")
        .next()
        .expect("the header's block");
    assert!(
        !header.contains("flex-wrap"),
        "a row that could become two moved the transcript every time a piece arrived"
    );
    assert!(
        header.contains("container-type: inline-size;") && header.contains("@container"),
        "what yields, yields by the header's own width"
    );
    assert!(
        header.contains(".row .clock { width: 10ch;")
            && !header.contains(".badge")
            && detail.contains("<StatusBadge state={shownState(session)}")
            && detail.contains("class=\"participants\""),
        "the clock may collapse, while identity and status remain separate from participants"
    );
    assert!(
        detail.contains("{:else if !session && !gone}") && detail.contains("class=\"fieldRoom\""),
        "the field's room is taken before the session is known"
    );
}

// Scenario: El documento no se desplaza
// Scenario: El arranque no pasa por otra vista
#[test]
fn the_shell_neither_scrolls_nor_opens_on_another_view() {
    let app = app();
    let styles = app.split("<style>").nth(1).expect("the shell's styles");
    for region in ["\n  .shell {", "\n  main {"] {
        let rule = styles
            .split(region)
            .nth(1)
            .unwrap_or_else(|| panic!("missing rule: {region}"))
            .split("\n  }")
            .next()
            .expect("body");
        assert!(
            rule.contains("overflow: clip;"),
            "a hidden box still scrolls when a control inside is focused: {rule}"
        );
    }
    let bar = read("desktop/ui/src/lib/components/StatusBar.svelte");
    assert!(
        bar.contains("container-type: inline-size;") && !bar.contains("@media (max-width"),
        "the bar yields by its own width, not by the window's"
    );

    // `home` is where `view` waits until the remembered one is known. Falling
    // through to Settings showed it for an instant on every launch — and for
    // good when the sidebar's own "New session" navigated there.
    assert!(
        main_region(&app).contains("{:else if view === \"settings\"}")
            && main_region(&app).contains("hidden={!showSessions}"),
        "the waiting state draws no other view"
    );
    let navigate = app
        .split("function navigate(target: ViewId")
        .nth(1)
        .expect("navigate")
        .split("leaveEditor(")
        .next()
        .expect("its first branch");
    assert!(
        navigate.contains("if (target === \"home\") {") && navigate.contains("openComposer();"),
        "and the door opens the composer, whoever knocks"
    );
}

// ---- conversacion-en-calma ----------------------------------------------------

// Scenario: Una herramienta con permiso sigue siendo una fila
// Scenario: El fallo dice su motivo
// Scenario: Un permiso decidido por una regla ocupa una línea
// Scenario: Un permiso pendiente ofrece sus opciones
#[test]
fn a_tool_and_its_permission_read_as_one_row() {
    // The grammar is executed (`npm test --prefix desktop/ui`); this pins the cases
    // and that the view draws what the fold produces.
    let tests = read("desktop/ui/tests/conversation.test.ts");
    for case in [
        "Una herramienta con permiso sigue siendo una fila",
        "El fallo dice su motivo",
        "Un permiso decidido por una regla ocupa una linea",
        "Un permiso pendiente ofrece sus opciones",
    ] {
        assert!(tests.contains(case), "the fold has a case for: {case}");
    }
    let detail = read("desktop/ui/src/lib/views/SessionDetail.svelte");
    let row = detail
        .split("<div class=\"tool\"")
        .nth(1)
        .expect("a tool call is a row")
        .split("</div>")
        .next()
        .expect("the row closes");
    assert!(
        !row.contains("toolCallId"),
        "the call's identifier is the log's, not the reader's: {row}"
    );
    assert!(
        row.contains("conv.tool.${state}") && row.contains("part.reason"),
        "how it stands is a word beside the glyph, and a failure says why"
    );
    assert!(
        row.contains("{@render resolved(part.permission, part.title)}"),
        "a decided permission is read with the call that asked for it"
    );
    // The pending one says that it waits, in its own row; the answers are in the
    // composer and nowhere else in the conversation (permisos-sin-ruido D9).
    assert!(
        row.contains("part.permission.id === liveCard") && row.contains("conv.waitsForYou"),
        "a call that waits says so where it is"
    );
    assert_eq!(
        detail.matches("<PermissionAsk").count(),
        1,
        "and it is asked once"
    );
}

// Scenario: La apertura de la sesión ocupa una línea
// Scenario: Un error nunca se pliega
// Scenario: El log de operador conserva todo
#[test]
fn system_events_are_said_in_words_and_the_log_keeps_them_whole() {
    let tests = read("desktop/ui/tests/conversation.test.ts");
    for case in [
        "La apertura de la sesion ocupa una linea",
        "Un error nunca se pliega",
    ] {
        assert!(tests.contains(case), "the fold has a case for: {case}");
    }
    let fold = read("desktop/ui/src/lib/conversation.ts");
    let facts = fold
        .split("const FACTS = new Set([")
        .nth(1)
        .expect("the facts are a closed list")
        .split("]);")
        .next()
        .expect("the list closes");
    for never in [
        "error",
        "session_ended",
        "session_cancelled",
        "mcp_not_delivered",
        "checkpoint",
        "lever_refused",
    ] {
        assert!(!facts.contains(never), "`{never}` is never folded away");
    }

    let detail = read("desktop/ui/src/lib/views/SessionDetail.svelte");
    // Every type the transcript styles has a word, unless an item of its own says it.
    let words = read("desktop/ui/src/lib/messages.ts");
    let style = detail
        .split("const EVENT_STYLE")
        .nth(1)
        .expect("the transcript styles its events")
        .split("};")
        .next()
        .expect("the map closes");
    let own = [
        "prompt_sent",
        "agent_update",
        "permission_requested",
        "instruction_queued",
        "turn_empty",
        "lever_refused",
    ];
    for line in style.lines().filter(|line| line.contains(": { glyph")) {
        let kind = line.trim().split(':').next().expect("a type");
        assert!(
            own.contains(&kind) || words.matches(&format!("\"event.{kind}\"")).count() == 2,
            "event type `{kind}` has no word in both languages"
        );
    }
    // And the operator log goes on naming each event as the contract does.
    assert!(
        detail.contains("<span class=\"kind\">{line.kind}</span>")
            && detail.contains("{expanded[line.id] && line.full ? line.full : line.text}"),
        "the log keeps the raw name and the whole payload"
    );
}

// Scenario: El título no invade la vista
#[test]
fn a_long_title_ends_in_its_own_place() {
    let strip = read("desktop/ui/src/lib/components/TabStrip.svelte");
    assert!(
        strip.contains(".tab [role=\"tab\"] {\n    min-width: 0;"),
        "a tab's label can be narrower than its words"
    );
    let sidebar = read("desktop/ui/src/lib/components/Sidebar.svelte");
    assert!(
        sidebar.contains("grid-template-columns: minmax(0, 1fr);")
            && sidebar.contains(".leaf {\n    display: flex;\n    min-width: 0;"),
        "and so can a row of the sidebar"
    );
}

// ---- abiertas-plegadas --------------------------------------------------------

// Scenario: La sección nace plegada y recuerda la elección
#[test]
fn the_open_tabs_start_as_a_title_and_a_count() {
    let sidebar = read("desktop/ui/src/lib/components/Sidebar.svelte");
    let section = sidebar
        .split("<div class=\"tabs\">")
        .nth(1)
        .expect("the section")
        .split("{#each openRows as row")
        .next()
        .expect("what comes before its rows");
    assert!(
        section.contains("aria-expanded={$uiState.navOpenExpanded}")
            && section.contains("nav.open.title"),
        "the title folds the section and keeps the count: {section}"
    );
    assert!(
        section.contains("{#if $uiState.navOpenExpanded}"),
        "and the rows are drawn only when it is open"
    );
    // Both halves of the persisted state know the field: the host writes the whole
    // object, and drops what it does not declare.
    assert!(
        read("desktop/ui/src/lib/ui-state.ts").contains("navOpenExpanded: false,")
            && read("desktop/src/uistate.rs").contains("pub nav_open_expanded: bool,"),
        "the choice is remembered, and absent means folded"
    );
}

// ---- markdown-que-se-lee --------------------------------------------------------

// Scenario: El mensaje se lee con su formato
// Scenario: El HTML de un mensaje se ve como texto
// Scenario: Un mensaje a medias se lee sin saltos
#[test]
fn an_agents_message_is_drawn_from_data_and_never_from_html() {
    // The reading is executed (`npm test --prefix desktop/ui`), hostile text included.
    let tests = read("desktop/ui/tests/markdown.test.ts");
    for case in [
        "El mensaje se lee con su formato",
        "El HTML de un mensaje se ve como texto",
        "Un mensaje a medias se lee sin saltos",
    ] {
        assert!(tests.contains(case), "the reader has a case for: {case}");
    }
    let component = read("desktop/ui/src/lib/components/Markdown.svelte");
    let markup = component
        .split("</script>")
        .nth(1)
        .expect("the component's markup")
        .split("<style>")
        .next()
        .expect("before its styles");
    for never in ["{@html", "<a ", "href=", "<img", "src="] {
        assert!(
            !markup.contains(never),
            "a message can neither bring markup nor reach an origin: `{never}`"
        );
    }
    let detail = read("desktop/ui/src/lib/views/SessionDetail.svelte");
    assert!(
        detail.contains("<Markdown text={part.text} flowing={edge} />")
            && detail.contains("md.asText"),
        "the conversation draws it, and offers it as it was written"
    );
    // The edge of the words arriving stays still here too.
    let css = stylesheet(&repo_root().join("desktop/ui/src/lib/components/Markdown.svelte"));
    let cursor = block(&css[css.find(".cursor {").expect("the cursor is styled")..]);
    assert!(
        component.matches("class=\"cursor\"").count() == 1 && !cursor.contains("animation"),
        "one fixed cursor, after the last words: {cursor}"
    );
}

// Scenario: El aviso no mueve la vista
// Scenario: El aviso no tapa dónde se escribe ni se decide
// Scenario: El aviso dice qué y cómo
// Scenario: Irse solo cuenta como más tarde
#[test]
fn the_update_notice_is_a_notice_and_names_each_piece_with_both_versions() {
    let notice = read("desktop/ui/src/lib/components/UpdateNotice.svelte");
    let css = stylesheet(&repo_root().join("desktop/ui/src/lib/components/UpdateNotice.svelte"));
    // It has no place of its own any more: the region of the notices, which
    // floats outside the flow and never sits over the composer, places it.
    assert!(
        !css.contains("position:") && !css.contains("z-index"),
        "the card takes its place from the region of the notices: {css}"
    );
    let region = read("desktop/ui/src/lib/components/Notices.svelte");
    assert!(
        region.contains("{#if notice.kind === \"update\" && update}")
            && region.contains("{@render update()}"),
        "the region draws the notice of a new version among the others"
    );
    let app = read("desktop/ui/src/App.svelte");
    assert!(
        app.contains("{#snippet updateCard()}<UpdateNotice />{/snippet}")
            && app.contains("update={updateCard}"),
        "and the shell hands it the card"
    );
    assert!(
        read("desktop/ui/tests/polish-browser.mjs")
            .contains("The update card covered the composer"),
        "which the browser scenario measures on the real shell"
    );
    for gesture in ["updates.apply", "updates.notes", "updates.later"] {
        assert!(notice.contains(gesture), "the notice offers `{gesture}`");
    }
    assert!(
        notice.contains("installed: row.installed") && notice.contains("latest: row.latest"),
        "each line says the installed version and the new one"
    );
    // What an update asks before it runs does not live in a card that leaves.
    assert!(
        !notice.contains("ConfirmDialog") && app.contains("<UpdateFlow />"),
        "the questions of an update are mounted by the shell, apart from the card"
    );

    // Its life ending with nobody having touched it is "Later": the same call
    // as the button, so the same versions do not open it again.
    let module = read("desktop/ui/src/lib/updates.ts");
    assert!(
        module.contains("kind: \"update\",")
            && module.contains("onExpire: () => void dismissNotice(),"),
        "the card is raised as a notice whose clock ends in Later"
    );
    assert!(
        module.contains(
            "pinNotice(UPDATE_NOTICE, get(flow).step !== \"idle\" || get(results).length > 0);"
        ),
        "and it stays while an update runs or its result is still to be read"
    );
    let executed = read("desktop/ui/tests/notices.test.ts");
    for case in [
        "the clock tells whoever raised the notice that it left on its own",
        "a notice that something still running keeps stays, and gets its clock back afterwards",
    ] {
        assert!(
            executed.contains(case),
            "the executed case is missing: {case}"
        );
    }
    let browser = read("desktop/ui/tests/polish-browser.mjs");
    for witness in [
        "The update card kept a place of its own",
        "The update card stayed past its life",
        "Leaving on its own did not count as Later",
        "The version that left on its own was lost",
    ] {
        assert!(
            browser.contains(witness),
            "missing browser assertion: {witness}"
        );
    }
}

// Scenario: Ajustes consulta cuando se le pide
// Scenario: La configuración apaga el interruptor
#[test]
fn settings_checks_on_demand_and_shows_the_switch_config_toml_turned_off() {
    let settings = read("desktop/ui/src/lib/views/Settings.svelte");
    assert!(
        settings.contains("checkUpdates(true)"),
        "\"Check now\" forces the check"
    );
    assert!(
        settings.contains("disabled={!!$updates?.configOff}")
            && settings.contains("settings.updates.configOff"),
        "config.toml turns the switch off and says why"
    );
    let host = read("desktop/src/updates.rs");
    assert!(
        host.contains("if force || (allowed && Memory::load(&data).due(prefs::now()))"),
        "the forced check asks whatever the switch and the day say"
    );
}

// Scenario: Apagada no se consulta sola
// Scenario: Una consulta reciente no se repite
#[test]
fn the_webview_asks_the_host_and_never_the_network() {
    let module = read("desktop/ui/src/lib/updates.ts");
    for never in [
        "fetch(",
        "XMLHttpRequest",
        "WebSocket",
        "http://",
        "https://",
    ] {
        assert!(
            !module.contains(never),
            "the surface's updater never reaches the network itself: `{never}`"
        );
    }
    let host = read("desktop/src/updates.rs");
    assert!(
        host.contains("updates_enabled != Some(false)") && host.contains("prefs::config_turns_off"),
        "the automatic check needs the switch and config.toml"
    );
    assert!(
        host.contains("remembered(Surface::Desktop, &data)"),
        "otherwise it answers from memory, with no request"
    );
}

// Scenario: Un permiso pendiente se queda quieto
// Scenario: Reconectar sí reconcilia
#[test]
fn a_status_of_the_same_link_reaches_nobody() {
    let daemon = read("desktop/ui/src/lib/daemon.ts");
    assert!(
        daemon.contains("if (sameLink(get(connStore), event.payload)) return;"),
        "the store drops a report that says nothing new, before any reader runs"
    );
    let app = read("desktop/ui/src/App.svelte");
    let seed = app
        .split("const seed = conn.subscribe((state) => {")
        .nth(1)
        .and_then(|rest| rest.split("\n    });").next())
        .expect("the shell seeds itself from the connection");
    assert!(
        seed.contains("invalidatePendingSnapshot();") && seed.contains("refreshPending()"),
        "a new link drops the old queue and asks for the current one: {seed}"
    );
    // What the daemon never announces is asked for again, and never emptied.
    let quiet = app
        .split("const quiet = setInterval(() => {")
        .nth(1)
        .and_then(|rest| rest.split("}, QUIET_REFRESH_MS);").next())
        .expect("the quiet refresh");
    assert!(
        quiet.contains("refreshProjects()") && quiet.contains("refreshChanges()"),
        "the registry and the changes have no push of their own: {quiet}"
    );
    assert!(
        !quiet.contains("invalidate") && !quiet.contains("refreshIdentity"),
        "it empties nothing, and it never runs the user's mesh client on a timer: {quiet}"
    );
}

// Scenario: Una sesión que termina dice si se puede reanudar
#[test]
fn an_ending_session_is_read_once_more() {
    let stores = read("desktop/ui/src/lib/stores.ts");
    let state = stores
        .split("case \"session/state\": {")
        .nth(1)
        .and_then(|rest| rest.split("case \"permission/changed\"").next())
        .expect("the state affirmation");
    assert!(
        state.contains(
            "if (isLive(known[at].state) && !isLive(state)) void refreshSessions().catch(() => {});"
        ),
        "the affirmation does not say whether it can be resumed, so the list does: {state}"
    );
}

// Scenario: Un aviso no mueve la vista
// Scenario: El error también se va
// Scenario: El aviso que se fue sigue en la bandeja
// Scenario: Doce permisos fuera de la vista son un aviso
// Scenario: Abajo a la derecha no tapa el compositor
// Scenario: El aviso no quita el foco
// Scenario: Un turno que termina fuera de la vista avisa
// Scenario: Un turno que termina a la vista no avisa
// Scenario: Ir a responder deja el foco en la pregunta
// Scenario: Cambiar la esquina rige en el siguiente aviso
#[test]
fn the_notices_are_driven_on_the_real_shell() {
    // `npm run test:notices-ui` drives the real desktop over a fake daemon and
    // measures what a reading of the sources cannot: where a notice sits, what
    // it moves, where the focus is and when it leaves. Here it is checked that
    // the scenario is still offered and that each witness is still there.
    let package = read("desktop/ui/package.json");
    assert!(
        package.contains("\"test:notices-ui\": \"node scripts/forge-browser-smoke.mjs notices\""),
        "the scenario of the notices can be run"
    );
    let browser = read("desktop/ui/tests/notices-browser.mjs");
    for witness in [
        // an error leaves at ten seconds and waits in the tray
        "A failed action raised no notice",
        "A notice moved the view",
        "A notice that left moved the view",
        "A notice took the focus from who was writing",
        "The notice covered the composer",
        "The notices take room from the view",
        "The error left before its ten seconds",
        "The error stayed past its ten seconds",
        "The status bar did not count the error nobody saw",
        "The tray did not keep the error as unseen",
        "Opening the tray did not leave the count at zero",
        "A confirmation outlived its six seconds",
        // twelve permissions out of view are one notice
        "Twelve permissions out of view piled",
        "The notice did not carry its count",
        "A notice offered to decide a permission",
        "A permission of the session in view left a notice",
        "The notice covered the composer that grew",
        "The notice covered the options of a permission that waits",
        // the finished turn, the counter and the ways to what a notice names
        "A turn that finished out of view left no notice",
        "A turn that finished in view left a notice",
        "The fourth notice was not counted",
        "The tray did not open the session a notice names",
        "Going to answer did not leave the focus on the question",
        "Following a notice decided a permission",
        // the pause and the settings
        "A notice left under the pointer that held it",
        "Leaving the notice resumed its clock instead of restarting it",
        "The test notice did not appear in the corner just chosen",
        "The popup was not handed the test notice in the chosen corner",
        "A life of twenty seconds ended at ten",
        "A notice left although its life was switched off",
    ] {
        assert!(
            browser.contains(witness),
            "missing browser assertion: {witness}"
        );
    }
}

// Scenario: La ventana emergente no roba el foco
// Scenario: Se cierra sola
// Scenario: Pulsarla trae la sesión
// Scenario: Doce permisos, una ventana
#[test]
fn the_popup_outside_the_window_keeps_the_focus_where_it_was_and_leads_to_the_session() {
    // What the popup shows and for how long is executed by `popup-sheet.test.ts`,
    // over the same board of notices the window uses for its own corner.
    let cases = read("desktop/ui/tests/popup-sheet.test.ts");
    for case in [
        "twelve permissions of one session are one card of the popup, with its count",
        "the popup shows three notices at most and counts the rest",
        "a card of the popup lasts what a notice lasts, and a hand on it stops the clock",
        "the sheet carries words and never a way to decide",
    ] {
        assert!(cases.contains(case), "the executed case is missing: {case}");
    }
    let module = read("desktop/ui/src/lib/notices.ts");
    assert!(
        module.contains("export const outside: NoticeBoard = createBoard();"),
        "the popup has a board of its own, made like the one inside the window"
    );

    // The window: created unfocused and unfocusable, always on top and out of
    // the taskbar, and never shown before its page measured what it shows.
    // That those four words keep the focus where it was is measured in
    // `docs/research/ventana-emergente-de-avisos.md`.
    let host = read("desktop/src/popup.rs");
    let build = host
        .split("fn build(app: &tauri::AppHandle)")
        .nth(1)
        .and_then(|rest| rest.split("\n}").next())
        .expect("how the popup is created");
    for word in [
        ".focused(false)",
        ".focusable(false)",
        ".always_on_top(true)",
        ".skip_taskbar(true)",
        ".decorations(false)",
        ".visible(false)",
    ] {
        assert!(
            build.contains(word),
            "the popup is created with `{word}`: {build}"
        );
    }
    assert!(
        host.contains("pub async fn notice_popup_show("),
        "the popup is created from an asynchronous command: a synchronous one deadlocks on Windows"
    );
    let research = read("docs/research/ventana-emergente-de-avisos.md");
    assert!(
        research.contains("¿Toma el foco al mostrarse? | **No**")
            && research.contains("¿Y al ocultarse y volver a mostrarse con otro tamaño? | **No**"),
        "the measurement the popup rests on is written down"
    );

    // One popup for every notice: the main webview mirrors its board to it,
    // and hides it when the last one left. The clocks never leave the webview.
    let stores = read("desktop/ui/src/lib/stores.ts");
    assert!(
        stores.contains("outside.notices.subscribe(mirrorOutside),"),
        "what is live outside the window is what the popup shows"
    );
    let mirror = stores
        .split("function mirrorOutside(live: readonly Notice[]): void {")
        .nth(1)
        .and_then(|rest| rest.split("\n}").next())
        .expect("the mirror of the popup");
    assert!(
        mirror.contains("void invoke(\"notice_popup_hide\")")
            && mirror.contains("void invoke(\"notice_popup_show\", { corner: noticeSettings(state).corner, sheet })"),
        "the popup is shown in the chosen corner and hidden when nothing is left: {mirror}"
    );
    assert!(
        !host.contains("sleep") && !host.contains("Duration"),
        "the host keeps no clock of its own"
    );
    // The pointer on the popup stops the same clocks, and a notice closed
    // there leaves the same board.
    let app = app();
    for wiring in [
        "listen<boolean>(\"notice:hold\", (event) => {",
        "if (event.payload) outside.holdNotices();",
        "else outside.releaseNotices();",
        "listen<number>(\"notice:dismiss\", (event) => outside.dismissNotice(event.payload)),",
    ] {
        assert!(
            app.contains(wiring),
            "the shell listens to the popup: {wiring}"
        );
    }

    // Following it brings the app to the front, minimized or not, and the
    // shell opens what the notice names: the question, when one waits.
    let front = host
        .split("pub fn front(app: &tauri::AppHandle) {")
        .nth(1)
        .and_then(|rest| rest.split("\n}").next())
        .expect("how the app comes to the front");
    let unminimize = front
        .find("main.unminimize()")
        .expect("it leaves the taskbar");
    let focus = front.find("main.set_focus()").expect("it takes the focus");
    assert!(
        unminimize < focus && front.contains("main.show()"),
        "a minimized window is restored before it is given the focus: {front}"
    );
    let activate = host
        .split("pub fn notice_popup_activate(app: tauri::AppHandle, id: u64) {")
        .nth(1)
        .and_then(|rest| rest.split("\n}").next())
        .expect("what following a notice of the popup does");
    assert!(
        activate.contains("front(&app);")
            && activate.contains("app.emit_to(\"main\", \"notice:go\", id)"),
        "the popup hands the notice back to the shell and decides nothing: {activate}"
    );
    let followed = app
        .split("listen<number>(\"notice:go\", (event) => {")
        .nth(1)
        .and_then(|rest| rest.split("}),").next())
        .expect("what the shell does with a followed notice");
    assert!(
        followed.contains("if (followed?.target) goToNotice(followed.target);"),
        "a followed notice leads where a notice of the corner leads: {followed}"
    );
    assert!(
        stores.contains("? { type: \"session\", sessionId: moment.sessionId, ask: moment.reason === \"permission\" }"),
        "and one about a permission leads to its question"
    );

    // The main window coming back closes the popup, from both sides.
    assert!(
        app.contains("outside.reset();")
            && read("desktop/src/lib.rs")
                .contains("tauri::WindowEvent::Focused(true) => popup::hide(&closer),"),
        "the popup closes when the main window has the focus again"
    );
    // The popup's page has no words of its own and no way to decide.
    let page = read("desktop/ui/src/Popup.svelte");
    for absent in [
        "$t(",
        "decidePending",
        "PermissionAsk",
        "permission/decide",
        "daemon_request",
    ] {
        assert!(
            !page.contains(absent),
            "the popup's page reaches for `{absent}`"
        );
    }
}

// Scenario: Ir a responder deja el foco en la pregunta
// Scenario: El aviso no decide
#[test]
fn a_notice_leads_to_the_question_and_never_decides() {
    // The notice of a session that waits says so in its target, and the shell
    // follows it to the question.
    let stores = read("desktop/ui/src/lib/stores.ts");
    assert!(
        stores.contains("target: { type: \"session\", sessionId, ask: true },"),
        "a notice of something that waits leads to its question"
    );
    let app = app();
    assert!(
        app.contains("if (target.ask) leadToQuestion(target.sessionId);"),
        "activating it opens the session on its question"
    );
    // The session's own view takes the lead when it has the question on
    // screen, and puts the focus where the up arrow would.
    let detail = read("desktop/ui/src/lib/views/SessionDetail.svelte");
    let lead = detail
        .split(
            "if ($askFocus !== sessionId || !active || !question || permissionUnavailable) return;",
        )
        .nth(1)
        .and_then(|rest| rest.split("});").next())
        .expect("the session's view takes the lead");
    assert!(
        lead.contains("askFocus.set(null);") && lead.contains("question.focusFirst();"),
        "the focus lands on the question, once: {lead}"
    );
    // A lead nobody took is dropped: a later question must not take the focus
    // from whoever is writing.
    assert!(
        stores.contains("askFocus.update((at) => (at === sessionId ? null : at))"),
        "the lead does not outlive the moment it was given in"
    );

    // Neither the corner nor the tray can decide a permission: they have no
    // way to, and nothing in them knows how.
    for surface in [
        "desktop/ui/src/lib/components/Notices.svelte",
        "desktop/ui/src/lib/components/NoticeTray.svelte",
    ] {
        let source = read(surface);
        for decider in [
            "decidePending",
            "onDecide",
            "PermissionAsk",
            "permission/decide",
            "permissions.option.",
        ] {
            assert!(
                !source.contains(decider),
                "{surface} offers to decide a permission: {decider}"
            );
        }
    }
}

// Scenario: Un turno que termina fuera de la vista avisa
// Scenario: Un turno que termina a la vista no avisa
#[test]
fn a_turn_that_finishes_out_of_view_leaves_a_notice_that_leads_to_its_session() {
    let cases = read("desktop/ui/tests/attention.test.ts");
    for case in [
        "a turn finished when a session that worked comes to wait for the next instruction",
        "a session that starts waiting, or says again where it stands, finished nothing",
        "a session that leaves life by itself is said once, by the door it left through",
    ] {
        assert!(cases.contains(case), "the executed case is missing: {case}");
    }
    let stores = read("desktop/ui/src/lib/stores.ts");
    let said = stores
        .split("const sayWhatHappened = (")
        .nth(1)
        .and_then(|rest| rest.split("const watching = [").next())
        .expect("what a change of state says");
    // Never for the session in front, and only if the person kept the class on.
    assert!(
        said.contains(
            "if (sessionId !== get(viewedSession) && classOn(noticeSettings(get(uiState)), cls, \"inside\")) {"
        ),
        "the session in view gets no notice for its own turn: {said}"
    );
    assert!(
        said.contains("say(\"notices.turn.text\", named)")
            && said.contains("target: { type: \"session\", sessionId },"),
        "the notice names the session and leads to it: {said}"
    );
    // A turn that starts again takes the notice back.
    assert!(
        said.contains("if (session.state === \"active\") withdrawNotice(`turn:${sessionId}`);"),
        "a notice that stopped being true is not left in the corner: {said}"
    );
}

// Scenario: Doce permisos no apilan nada
// Scenario: Doce permisos fuera de la vista son un aviso
// Scenario: El vencimiento nombra la sesión
#[test]
fn a_permission_leaves_one_notice_per_session_out_of_view_and_none_in_view() {
    // The rule is a function of how the queue changed, executed by
    // `attention.test.ts` through the same notices module the surface uses.
    let cases = read("desktop/ui/tests/attention.test.ts");
    for case in [
        "twelve permissions of a session that is not in view are one notice, with its count",
        "a session in view gets no notice for what it asks: the question is in its composer",
        "the same queue read twice raises nothing, and a count that goes down is not news",
        "a request that expired waits for nobody",
    ] {
        assert!(cases.contains(case), "the executed case is missing: {case}");
    }

    let stores = read("desktop/ui/src/lib/stores.ts");
    // The arrival itself still says nothing: it calls the person, and the
    // corner follows the queue, not each push.
    let arrival = stores
        .split("case \"permission/request\": {")
        .nth(1)
        .and_then(|rest| rest.split("case \"permission/timeout\"").next())
        .expect("the arrival of a request");
    assert!(
        !arrival.contains("pushNotice(")
            && !arrival.contains("notify(")
            && arrival.contains("attention("),
        "a request calls the person and piles nothing: {arrival}"
    );
    assert!(
        stores.contains("waitingTransitions(waitingBefore, now, get(viewedSession))"),
        "the corner follows the transitions of the queue, and knows which session is in view"
    );
    assert!(
        stores.contains("kind: \"waiting\"")
            && stores.contains("target: { type: \"session\", sessionId, ask: true }")
            && stores.contains("withdrawNotice(`waiting:${sessionId}`)"),
        "one notice per session, which leads to its question and leaves when nothing waits"
    );
    assert!(
        stores.contains("if (get(pendingStatus) !== \"ready\") return;"),
        "a queue being read again is not a queue that emptied"
    );
    // The shell is what knows which session is in front.
    let app = app();
    assert!(
        app.contains("viewedSession.set(")
            && app.contains(
                "showSessions && activeSession !== null && activeSession !== NEW_SESSION_TAB"
            ),
        "the shell says which session is in view"
    );
    assert!(
        stores.contains("if (sessionId) visitSession(sessionId);"),
        "and looking at a session is seeing what the corner said of it"
    );

    let timeout = stores
        .split("case \"permission/timeout\": {")
        .nth(1)
        .and_then(|rest| rest.split("case \"session/event\"").next())
        .expect("a request that timed out");
    assert!(
        timeout.contains("kind: \"expired\"")
            && timeout.contains("session: owner?.title || sessionId || \"?\""),
        "what was lost is said, by the session's title: {timeout}"
    );
    assert!(
        timeout.contains("target: sessionId ? { type: \"session\", sessionId } : undefined"),
        "and it leads to the session it names: {timeout}"
    );
    for view in ["SessionDetail", "Permissions"] {
        let source = read(&format!("desktop/ui/src/lib/views/{view}.svelte"));
        let decide = source
            .split("async function decide(")
            .nth(1)
            .and_then(|rest| rest.split("\n  }").next())
            .expect("the decision");
        assert!(
            decide.contains("await decidePending(")
                && decide.contains("failed")
                && !decide.contains("pushNotice("),
            "{view}: deciding says nothing but its failure: {decide}"
        );
    }
}

// Scenario: Un rótulo genérico se dice en el idioma de la superficie
// Scenario: La espera se explica en el idioma de la superficie
#[test]
fn every_surface_says_a_permission_in_its_own_words() {
    // One component says it, so it is said once.
    let ask = read("desktop/ui/src/lib/components/PermissionAsk.svelte");
    assert!(
        ask.contains("inWords($t, optionWord(choice.option), choice.option.name)"),
        "a generic label is the surface's to say"
    );
    assert!(
        ask.contains("$t(askTitle(item), { who })"),
        "what it would do is said in words"
    );
    for path in [
        "desktop/ui/src/lib/views/SessionDetail.svelte",
        "desktop/ui/src/lib/views/Permissions.svelte",
        "desktop/ui/src/Mobile.svelte",
    ] {
        assert!(read(path).contains("<PermissionAsk"), "{path}");
    }
    // And the wait is explained with the kind in words, never the protocol's.
    assert!(
        read("desktop/ui/src/lib/views/SessionDetail.svelte")
            .contains("inWords($t, kindWord(waitingOn.tool), waitingOn.tool)"),
        "the kind of operation is said in words"
    );
}

// Scenario: El arrastre ajusta y se recuerda
// Scenario: El teclado llega a los mismos límites
// Scenario: La vista conserva su sitio
#[test]
fn the_edge_of_the_sidebar_is_a_control_that_remembers() {
    let sidebar = read("desktop/ui/src/lib/components/Sidebar.svelte");
    let edge = sidebar
        .split("class=\"edge\"")
        .nth(1)
        .and_then(|rest| rest.split("></div>").next())
        .expect("the bar's edge");
    for needed in [
        "role=\"separator\"",
        "tabindex=\"0\"",
        "aria-orientation=\"vertical\"",
        "aria-valuenow=",
        "aria-valuemin=",
        "aria-valuemax=",
        "onkeydown={onEdgeKeys}",
        "ondblclick={resetWidth}",
    ] {
        assert!(
            edge.contains(needed),
            "the edge declares `{needed}`: {edge}"
        );
    }
    // Written on release and never mid-drag, like the split inside the bar.
    let body = |name: &str| {
        sidebar
            .split(&format!("function {name}("))
            .nth(1)
            .and_then(|rest| rest.split("\n  }").next())
            .unwrap_or_else(|| panic!("{name}"))
            .to_string()
    };
    assert!(body("endEdge").contains("setNavWidth(navWidth)"));
    assert!(
        !body("onEdgeMove").contains("setNavWidth("),
        "a drag writes once, when it ends"
    );
    // What is drawn is what the window admits; what is remembered is untouched.
    assert!(
        sidebar.contains("clampNavWidth(navWidth, windowWidth)")
            && sidebar.contains("bind:innerWidth={windowWidth}"),
        "a narrow window borrows the room and gives it back"
    );
    assert!(
        sidebar.contains("{#if !folded}\n    <!-- The bar's own edge"),
        "the rail offers no width to adjust"
    );
    assert!(
        read("desktop/src/uistate.rs").contains("pub nav_width: Option<u32>"),
        "the host keeps the field instead of dropping it on save"
    );
}

// Scenario: Una aplicación abierta varios días se entera
#[test]
fn an_open_app_keeps_asking_the_host() {
    let app = read("desktop/ui/src/App.svelte");
    let again = app
        .split("const checkAgain = setInterval(() => {")
        .nth(1)
        .and_then(|rest| rest.split("}, CHECK_EVERY_MS);").next())
        .expect("the repeated check");
    assert!(
        again.contains("checkUpdates(false)"),
        "it is the automatic check, so the host keeps its once-a-day rule: {again}"
    );
    assert!(
        again.contains("get(flow).step === \"idle\""),
        "and it never runs over an update in progress: {again}"
    );
    assert!(app.contains("clearInterval(checkAgain)"));
    // Only opens: the card may be open because the person asked for it back.
    let module = read("desktop/ui/src/lib/updates.ts");
    assert!(
        module.contains("if (opensCard(force, view.notice) && says) noticeOpen.set(true);"),
        "an answer opens the card or leaves it as it was"
    );
}

// Scenario: Lo pendiente queda en la barra de estado
// Scenario: Sin versión nueva no hay control
#[test]
fn a_new_version_put_off_waits_in_the_status_bar() {
    let bar = read("desktop/ui/src/lib/components/StatusBar.svelte");
    assert!(
        bar.contains("{#if newer.length > 0 && !$noticeOpen}"),
        "it exists only while there is something to apply, and not beside the card"
    );
    let pill = bar
        .split("class=\"seg newer\"")
        .nth(1)
        .and_then(|rest| rest.split("</button>").next())
        .expect("the segment");
    assert!(
        pill.contains("noticeOpen.set(true)") && pill.contains("status.newVersion"),
        "in words, and it brings the card back: {pill}"
    );
    let notice = read("desktop/ui/src/lib/components/UpdateNotice.svelte");
    assert!(
        notice.contains("applicable($updates?.report.rows ?? [])"),
        "the card names what can be applied, put off or not"
    );
    // The top strip carries no permanent control; Help keeps the way in.
    let menu = read("desktop/ui/src/lib/components/DesktopMenu.svelte");
    assert!(
        !menu.contains("class=\"ghost update\"") && !menu.contains("$updates"),
        "the strip says nothing about updates"
    );
    assert!(menu.contains("[\"updates\",\"settings.updates\""));
}

// Scenario: La regla del proyecto se confirma con su archivo
// Scenario: Volver no decide
// Scenario: Escribir no decide
// Scenario: Se cambia sin salir de la conversación
// Scenario: Autónomo dice que los comandos siguen preguntando
// Scenario: Una regla de sesión se retira desde el compositor
// Scenario: Permitir en la sesión es un gesto
#[test]
fn deciding_is_driven_on_the_real_shell() {
    // `npm run test:decisions-ui` drives the real desktop and the real companion
    // over a fake daemon; here it is checked that each witness is still there.
    let browser = read("desktop/ui/tests/decisions-browser.mjs");
    for witness in [
        "The change was not shown",
        "The request was asked more than once",
        "The request took the focus of who was writing",
        "Typing decided a request",
        "A key pressed before the request could be read decided it",
        "The session rule was not the one offered",
        "Always did not say where the rule is kept",
        "Going back decided the request",
        "A rule that was lost was said to be kept",
        "The autonomy of a session with none was hidden",
        "Un comando sin regla sigue preguntando",
        "The rule was not taken back",
        "What the mode grants kept waiting",
        "The offer came back in the same session",
        "The agent's options were reworded",
    ] {
        assert!(
            browser.contains(witness),
            "missing browser assertion: {witness}"
        );
    }
    // The answers' order and each rule's words are executed by `npm test`.
    let order = read("desktop/ui/tests/permission-ask.test.ts");
    for case in [
        "the order is once, this session, always, no",
        "what the agent remembers on its own is kept inside always",
        "a question keeps the agent's own list",
        "what can be remembered is listed once, narrowest first, with each place",
    ] {
        assert!(order.contains(case), "{case}");
    }
}

// Scenario: Mayús+Enter salta de línea
// Scenario: Confirmar una composición no envía
// Scenario: El rótulo propio del agente no se toca
// Scenario: El mismo error dos veces es una línea
// Scenario: Pensar sin texto no pinta líneas
#[test]
fn the_rules_that_are_pure_are_executed_where_they_live() {
    // `npm test` runs these on every platform; here it is checked that each one
    // is still there and still exercises the module the surface imports.
    for (test, module, witness) in [
        (
            "send-key.test.ts",
            "../src/lib/send-key.ts",
            "Shift+Enter is the field's, like every other key",
        ),
        (
            "send-key.test.ts",
            "../src/lib/send-key.ts",
            "the Enter that accepts a composition sends nothing, however it is reported",
        ),
        (
            "permission-words.test.ts",
            "../src/lib/permission-words.ts",
            "an option the agent wrote keeps its words, whatever its kind",
        ),
        (
            "notices.test.ts",
            "../src/lib/notices.ts",
            "a notice that repeats another renews it and adds no line",
        ),
        (
            "conversation.test.ts",
            "../src/lib/conversation.ts",
            "a fragment with nothing in it is counted and draws nothing",
        ),
    ] {
        let source = read(&format!("desktop/ui/tests/{test}"));
        assert!(
            source.contains(module) && source.contains(witness),
            "{test} no longer holds «{witness}»"
        );
    }
    // And the same rules on the real shell, with a fake daemon behind it.
    let browser = read("desktop/ui/tests/polish-browser.mjs");
    for witness in [
        "The waiting permission blinked",
        "Twelve permissions piled notices",
        "The conversation showed the protocol",
        "A line break or a composition started a session",
        "Enter interrupted the turn in flight",
        "The width was not remembered",
        "The version put off was lost",
    ] {
        assert!(
            browser.contains(witness),
            "missing browser assertion: {witness}"
        );
    }
}

// ---- conversacion-que-continua ----------------------------------------------

// Scenario: Dos pausas, un hilo
// Scenario: El separador de un informe dice que el agente empezó de nuevo
// Scenario: El mensaje que no salió no queda encolado
// Scenario: Lo antiguo no ofrece reenviar
// Scenario: La frase sale de la clase registrada
// Scenario: Un registro anterior sigue leyéndose
// Scenario: Una conversación de otro día lleva su fecha
// Scenario: Una conversación de hoy lleva solo la hora
// Scenario: Una pestaña sin título de otro día lleva la fecha
// Scenario: Una conversación sin proceso no se lee como terminada
// Scenario: Un fallo se distingue de una pausa
// Scenario: Una pestaña guardada con un tramo antiguo abre la conversación
#[test]
fn a_conversation_is_one_thread_and_its_rules_are_executed_where_they_live() {
    // `npm test` runs these on every platform; here it is checked that each one
    // is still there and still exercises the module the surface imports.
    for (test, module, witness) in [
        (
            "thread.test.ts",
            "../src/lib/conversation.ts",
            "a conversation of three stretches reads as one thread with two separators",
        ),
        (
            "thread.test.ts",
            "../src/lib/conversation.ts",
            "the separator of a hand-off says the agent started anew, in words of its own",
        ),
        (
            "thread.test.ts",
            "../src/lib/conversation.ts",
            "an instruction the stretch never sent is said as not sent, with its reason",
        ),
        (
            "thread.test.ts",
            "../src/lib/conversation.ts",
            "only an instruction nothing was sent after may be sent again",
        ),
        (
            "thread.test.ts",
            "../src/lib/failure-words.ts",
            "the sentence comes from the recorded class, never from the detail",
        ),
        (
            "thread.test.ts",
            "../src/lib/failure-words.ts",
            "a record from before the cause keeps its detail, and the expression picks only the sentence",
        ),
        (
            "thread.test.ts",
            "../src/lib/conversation.ts",
            "a prompt that carries expanded references resolves its instruction, not a stale queued bubble",
        ),
        (
            "day-time.test.ts",
            "../src/lib/time.ts",
            "an instant of another day says the day, the month and the time",
        ),
        (
            "day-time.test.ts",
            "../src/lib/time.ts",
            "an instant of today says the time without repeating the day",
        ),
        (
            "conversations.test.ts",
            "../src/lib/conversations.ts",
            "a row with no process says paused, never ended",
        ),
        (
            "conversations.test.ts",
            "../src/lib/conversations.ts",
            "a failed pause says failed, with the failure's row",
        ),
        (
            "conversations.test.ts",
            "../src/lib/conversations.ts",
            "a tab that names an old stretch opens the conversation",
        ),
    ] {
        let source = read(&format!("desktop/ui/tests/{test}"));
        assert!(
            source.contains(module) && source.contains(witness),
            "{test} no longer holds «{witness}»"
        );
    }

    // The surface reads the thread by conversation and draws what the rules
    // say: the separator, the failure in words, the badge of a pause.
    let detail = read("desktop/ui/src/lib/views/SessionDetail.svelte");
    for witness in [
        "readThread(conversationId, sessionId, projectRoot, offset, limit)",
        "watchThread(watched, stretch, true)",
        "<PauseLine {item} />",
        "<FailureNote",
        "$t(\"unsent.label\"",
        "canResend(conversation, item)",
        "dayTime(begun, $locale)",
        "<StatusBadge state={shownState(session)} />",
    ] {
        assert!(detail.contains(witness), "the conversation lost {witness}");
    }
    // The verbs themselves are the store's, with the reading by session of a
    // daemon from before conversations.
    let store = read("desktop/ui/src/lib/conversation-store.ts");
    assert!(
        store.contains("\"conversation/log\"")
            && store.contains("\"conversation/watch\"")
            && store.contains("unknownMethod(error)"),
        "the thread is read and followed by conversation"
    );
    let badge = read("desktop/ui/src/lib/components/StatusBadge.svelte");
    assert!(
        badge.contains("paused: \"‖\"") && badge.contains("paused: \"muted\""),
        "a pause is `‖` in the muted tone, with its word"
    );
    assert!(
        badge.contains("failed: \"▲\"") && badge.contains("failed: \"danger\""),
        "a failed pause wears the failure's row"
    );
    let line = read("desktop/ui/src/lib/components/PauseLine.svelte");
    assert!(
        line.contains("role=\"separator\""),
        "the separator is one, to a screen reader as well"
    );
    let tabs = read("desktop/ui/src/lib/components/SessionTabs.svelte");
    assert!(
        tabs.contains("rowOf($allSessions, sessionId, $stretches)"),
        "a tab finds its conversation by any of its stretches"
    );
    let app = app();
    assert!(
        app.contains("const sessionId = conversationOf($stretches, named);"),
        "a tab holds the conversation, whichever stretch named it"
    );
    let messages = read("desktop/ui/src/lib/messages.ts");
    assert!(
        !messages.contains("\"conv.closed\""),
        "the sentence that said an agent had ended is gone"
    );
}

// Scenario: Pausar dice lo que queda
// Scenario: El texto del agente se despliega en su sitio
#[test]
fn pausing_says_what_stays_and_the_agents_text_is_one_gesture_away() {
    let detail = read("desktop/ui/src/lib/views/SessionDetail.svelte");
    assert!(
        detail.contains("$t(\"pause.action\")")
            && detail.contains("$t(\"pause.confirm\", { agent: agentNameOf(session) })"),
        "the gesture is called pausing and its confirmation says what stays"
    );
    let messages = read("desktop/ui/src/lib/messages.ts");
    assert!(
        messages.contains("La conversación queda aquí y se retoma al escribir.")
            && messages.contains("The conversation stays here and resumes when you write."),
        "in both languages"
    );
    let note = read("desktop/ui/src/lib/components/FailureNote.svelte");
    assert!(
        note.contains("aria-expanded={open}")
            && note.contains("translate=\"no\"")
            && note.contains("$t(\"fail.agentText\")")
            && note.contains("$t(\"fail.openLog\")"),
        "the agent's text unfolds in place, untranslated, with the log a gesture away"
    );
}

// Scenario: Una conversación en pausa se retoma escribiendo
// Scenario: Tras un arranque fallido se ofrece reintentar
// Scenario: Un agente que no retoma continúa con un informe
// Scenario: El informe se edita antes de enviar
// Scenario: La autonomía se baja antes de retomar
// Scenario: Retomar no abre otra pestaña
// Scenario: Reenviar reintenta con el mismo texto
#[test]
fn a_paused_conversation_is_continued_on_the_real_shell() {
    // `npm run test:conversation-ui` drives the real desktop and the real
    // companion over a fake daemon; here it is checked that each witness is
    // still there.
    let browser = read("desktop/ui/tests/conversation-browser.mjs");
    for witness in [
        "The composer of a paused conversation was withdrawn",
        "The send control did not name the action",
        "The composer did not say the cause and that the message was not sent",
        "Trying again was not offered",
        "The composer did not say the agent starts anew with a report",
        "Reading the report was not offered",
        "The edited report did not travel",
        "Lowering the autonomy was not said before sending",
        "Lowering the autonomy asked for a confirmation",
        "The continuation was not asked as declared",
        "Resuming opened another tab",
        "The reply did not arrive in the same tab",
        "Sending again did not send the same text",
        "Sending again took what was written in the field",
        "The failure was deduced from the detail",
        "The confirmation did not say what stays",
    ] {
        assert!(
            browser.contains(witness),
            "missing browser assertion: {witness}"
        );
    }
    let smoke = read("desktop/ui/scripts/forge-browser-smoke.mjs");
    assert!(
        smoke.contains("conversation:"),
        "the scenario is one the smoke runner knows"
    );

    // The composer says what the daemon declared and decides nothing itself;
    // raising the autonomy asks, lowering does not; a refused load offers both
    // ways out, and a configuration that is gone leads to a new conversation.
    let pause = read("desktop/ui/src/lib/components/PauseComposer.svelte");
    for witness in [
        "pause?.continuation ?? \"resume\"",
        "continuation === \"resume\" && pause?.reason === \"start_failed\"",
        "$t(\"compose.refused\", { cause })",
        "$t(\"compose.handoff.button\")",
        "$t(\"compose.config\", { name: configMissing })",
        "$t(\"compose.config.button\")",
        "if (RANK[value] <= from) {",
        "<ConfirmDialog",
        "<HandoffDialog",
    ] {
        assert!(pause.contains(witness), "the pause composer lost {witness}");
    }
    let detail = read("desktop/ui/src/lib/views/SessionDetail.svelte");
    assert!(
        detail.contains("...(paused && pauseMode !== undefined ? { mode: pauseMode } : {}),")
            && detail.contains("...(paused && handoff !== undefined ? { handoff } : {}),")
            && detail.contains("detach: true,"),
        "a continuation travels by `session/direct`, detached, with the mode and the report"
    );
    let dialog = read("desktop/ui/src/lib/components/HandoffDialog.svelte");
    assert!(
        dialog.contains("$t(\"report.reset\")") && dialog.contains("$t(\"report.without\")"),
        "the report can be reset and left out"
    );
}

// ---- one word for what hangs from an agent (flota-en-arbol D2) ----------------

/// The entries of one language of the message catalog, key and value. An entry
/// is written on one line, or with its value alone on the next.
fn catalog_entries(chunk: &str) -> Vec<(String, String)> {
    fn text_of(literal: &str) -> Option<String> {
        let inner = literal
            .trim()
            .trim_end_matches(',')
            .strip_prefix('"')?
            .strip_suffix('"')?;
        Some(inner.replace("\\\"", "\""))
    }
    let lines: Vec<&str> = chunk.lines().collect();
    let mut entries = Vec::new();
    for (index, line) in lines.iter().enumerate() {
        let Some(rest) = line.strip_prefix("  \"") else {
            continue;
        };
        let Some((key, value)) = rest.split_once("\":") else {
            continue;
        };
        let literal = if value.trim().is_empty() {
            lines.get(index + 1).copied().unwrap_or_default()
        } else {
            value
        };
        if let Some(text) = text_of(literal) {
            entries.push((key.to_string(), text));
        }
    }
    entries
}

/// The words of a message, lowercased, without what is put in at run time.
fn message_words(text: &str) -> Vec<String> {
    let mut plain = String::new();
    let mut depth = 0usize;
    for c in text.chars() {
        match c {
            '{' => depth += 1,
            '}' => depth = depth.saturating_sub(1),
            _ if depth == 0 => plain.push(c),
            _ => {}
        }
    }
    plain
        .to_lowercase()
        .split(|c: char| !c.is_alphabetic())
        .filter(|word| !word.is_empty())
        .map(str::to_string)
        .collect()
}

/// Whether a Spanish word is one of the four that used to name the node.
fn old_word_es(word: &str) -> bool {
    word.starts_with("suscrip")
        || matches!(word, "perfil" | "perfiles" | "cuenta" | "cuentas")
        || word.contains("vincul")
        || word.contains("víncul")
}

/// Whether an English word is one of the four that used to name the node.
fn old_word_en(word: &str) -> bool {
    word.starts_with("subscri")
        || matches!(
            word,
            "profile"
                | "profiles"
                | "account"
                | "accounts"
                | "link"
                | "links"
                | "linked"
                | "linking"
                | "unlink"
                | "unlinks"
                | "unlinked"
                | "unlinking"
        )
}

/// The messages that say one of those words about SOMETHING ELSE, each with
/// what it is about. A message that is not here and says one of them is naming
/// what hangs from an agent, and that has one name: «configuración».
const OTHER_THINGS: &[(&str, &str)] = &[
    // The Meltemi account, and the profile a person has in it.
    ("prefs.account", "the Meltemi account"),
    ("prefs.manage", "the Meltemi account"),
    (
        "prefs.webHint",
        "the person's profile in the Meltemi account",
    ),
    ("remote.account.title", "the Meltemi account"),
    ("remote.account.hint", "the Meltemi account"),
    ("settings.privacy.noAccounts", "the Meltemi account"),
    ("mobile.settings.noaccounts", "the Meltemi account"),
    // The Forge profile.
    ("forge.profile", "the Forge profile"),
    ("forge.choose", "the Forge profile"),
    ("work.forgeError", "the Forge profile"),
    ("palette.m.forge.profiles", "the Forge profile"),
    ("palette.m.forge.session", "the Forge profile"),
    ("fail.class.forge", "the Forge profile"),
    // Pairing a phone with this machine.
    ("mobile.nochannel.how", "pairing the phone"),
    ("lan.qr.title", "pairing the phone"),
    ("lan.qr.review", "pairing the phone"),
    ("lan.qr.approve", "pairing the phone"),
    ("lan.qr.manual", "pairing the phone"),
    ("mobile.qr.compare", "pairing the phone"),
    ("mobile.qr.unavailable", "pairing the phone"),
    ("lan.title", "pairing the phone"),
    // Linking this machine to the person's mesh.
    ("nav.identity.link", "linking this machine to the mesh"),
    (
        "settings.identity.gesture",
        "linking this machine to the mesh",
    ),
    (
        "palette.m.identity.link",
        "linking this machine to the mesh",
    ),
    // «Cuenta» as the kind of access of a configuration: the account the
    // person has with the provider, which the delta keeps the word for.
    ("fleet.config.account", "the kind of access"),
    ("fleet.new.access", "the kind of access"),
    ("fleet.new.var.help", "the account with the provider"),
    ("fleet.config.access.own", "the kind of access"),
    ("fleet.config.access.default", "the kind of access"),
    ("work.optionError", "the account with the provider"),
    (
        "usage.disclosure.no-quota-balance-or-billing",
        "the account with the provider",
    ),
    // Spanish homographs: «por su cuenta» is "on its own", «la cuenta» a count.
    ("conv.emptyTurn.remedy", "an idiom: on its own"),
    ("compose.mode.raise", "an idiom: on its own"),
    ("settings.notices.hint", "a count"),
];

// Scenario: Ningún mensaje nombra el nodo con otra palabra
#[test]
fn what_hangs_from_an_agent_has_one_name_in_every_view() {
    let messages = read("desktop/ui/src/lib/messages.ts");
    let (es, en) = messages
        .split_once("const en: Record<MessageKey, string> = {")
        .expect("the catalog declares both languages");
    let es = catalog_entries(es);
    let en = catalog_entries(en);
    assert!(
        es.len() > 1000 && es.len() == en.len(),
        "both catalogs were read whole: {} and {}",
        es.len(),
        en.len()
    );

    // Neither catalog names it «suscripción», «perfil», «cuenta» or «vínculo» —
    // nor subscription, profile, account or link — outside the list above.
    let mut said: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
    let mut offenders = Vec::new();
    for (language, entries, is_old) in [
        ("es", &es, old_word_es as fn(&str) -> bool),
        ("en", &en, old_word_en as fn(&str) -> bool),
    ] {
        for (key, text) in entries {
            let Some(word) = message_words(text).into_iter().find(|word| is_old(word)) else {
                continue;
            };
            said.insert(key.clone());
            if !OTHER_THINGS.iter().any(|(other, _)| other == key) {
                offenders.push(format!("{language} `{key}` says «{word}»: {text}"));
            }
        }
    }
    assert!(
        offenders.is_empty(),
        "a message names a configuration with another word, or names something else and is not \
         in the list of what else these words name:\n{}",
        offenders.join("\n")
    );
    // The list does not outlive what it excuses: an entry that no longer says
    // one of the words is a hole left open for the next message.
    for (key, about) in OTHER_THINGS {
        assert!(
            said.contains(*key),
            "`{key}` ({about}) no longer says any of those words: take it off the list"
        );
    }

    // The words keep naming what is theirs.
    let value = |entries: &[(String, String)], key: &str| {
        entries
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, text)| text.clone())
            .unwrap_or_else(|| panic!("`{key}` is in the catalog"))
    };
    assert_eq!(value(&es, "prefs.account"), "Cuenta Meltemi");
    assert_eq!(value(&en, "prefs.account"), "Meltemi account");
    assert_eq!(value(&es, "forge.profile"), "Perfil Forge");
    assert_eq!(value(&en, "forge.profile"), "Forge profile");

    // And each view that names the node says the one word, through the key it
    // shows: the Fleet, the composer, the sessions, the usage, the race and
    // Settings.
    for (view, key, spanish, english) in [
        (
            "views/Fleet.svelte",
            "fleet.config.add",
            "Añadir configuración",
            "Add configuration",
        ),
        (
            "views/Home.svelte",
            "session.new.agent",
            "Agente o configuración",
            "Agent or configuration",
        ),
        (
            "views/Sessions.svelte",
            "sessions.subscription",
            "Configuración",
            "Configuration",
        ),
        (
            "views/Usage.svelte",
            "usage.col.profile",
            "Configuración",
            "Configuration",
        ),
        (
            "views/Review.svelte",
            "race.profile",
            "configuración",
            "configuration",
        ),
        (
            "views/Settings.svelte",
            "prefs.agents",
            "Configuraciones de agentes",
            "Agent configurations",
        ),
    ] {
        assert!(
            read(&format!("desktop/ui/src/lib/{view}")).contains(&format!("$t(\"{key}\")")),
            "{view} no longer shows `{key}`"
        );
        assert_eq!(value(&es, key), spanish, "`{key}` in Spanish");
        assert_eq!(value(&en, key), english, "`{key}` in English");
    }
    // The three labels of the Fleet that collided with the word are gone (D2).
    for gone in ["Configurado\"", "\"Configurar\"", "Ver cómo configurarlo"] {
        assert!(
            !messages.contains(gone),
            "the label `{gone}` is back in the catalog"
        );
    }
    assert_eq!(value(&es, "fleet.projectAgent"), "Agente de este proyecto");
    assert_eq!(value(&es, "fleet.howToInstall"), "Cómo instalarlo");
}
// Scenario: Una herramienta interna concedida dice por qué no se preguntó
// Scenario: Pregunta todo explica la herramienta interna
// Scenario: El menú de autonomía nombra las herramientas internas
#[test]
fn what_is_an_internal_tool_is_said_in_the_row_the_menu_and_the_question() {
    // `npm test` executes the words in both languages on every platform; here
    // it is checked that each case is still there and still reads what the
    // surface imports.
    let words = read("desktop/ui/tests/internal-tools.test.ts");
    for needed in [
        "../src/lib/event-words.ts",
        "../src/lib/messages.ts",
        "../src/lib/permission-ask.ts",
        "the row of an internal tool says that nobody was asked, and whose tool it is",
        "the autonomy menu says in which modes the internal tools pass",
        "the question says that it is an internal tool and what it does not touch",
    ] {
        assert!(words.contains(needed), "internal-tools.test.ts: {needed}");
    }
    let asks = read("desktop/ui/tests/permission-ask.test.ts");
    for case in [
        "an internal tool is announced as one only on the daemon's word",
        "a request that brings more than words is never told that it touches nothing",
    ] {
        assert!(asks.contains(case), "{case}");
    }

    // The provenance is read by its exact name and said with the agent's, in
    // the catalogue's words: the identifier is never what is drawn.
    assert!(
        read("desktop/ui/src/lib/event-words.ts")
            .contains("if (rule?.tool === \"internal\") return { by: \"internal\" };"),
        "the log's name for it is matched whole"
    );
    let detail = read("desktop/ui/src/lib/views/SessionDetail.svelte");
    let said = detail
        .split("{:else if unasked?.by === \"internal\"}")
        .nth(1)
        .and_then(|rest| rest.split("{:else").next())
        .expect("the row's branch for an internal tool");
    assert!(
        said.contains("$t(\"conv.by.internal\", { who: session ? agentNameOf(session)"),
        "with the name of the agent that pilots the session: {said}"
    );
    assert!(
        !said.contains("unasked.by}") && !said.contains("decided.rule.tool"),
        "and never the identifier: {said}"
    );

    // The question: a title of its own and what the tool does not touch, only
    // where the daemon says that the request is one. No rule is offered because
    // the daemon offers none, which `e2e_herramientas_internas` asserts.
    let logic = read("desktop/ui/src/lib/permission-ask.ts");
    assert!(
        logic.contains("if (isInternal(item)) return \"ask.internal\";")
            && logic.contains("item.internal === true"),
        "the title follows the daemon's word and nothing the request calls itself"
    );
    let ask = read("desktop/ui/src/lib/components/PermissionAsk.svelte");
    let explained = ask
        .split("{#if internal}")
        .nth(1)
        .and_then(|rest| rest.split("{/if}").next())
        .expect("the explanation");
    assert!(
        explained.contains("$t(\"ask.internal.what\")"),
        "{explained}"
    );
    // The composer, the tray and the phone draw that one component.
    for view in [
        "desktop/ui/src/lib/views/SessionDetail.svelte",
        "desktop/ui/src/lib/views/Permissions.svelte",
        "desktop/ui/src/Mobile.svelte",
    ] {
        assert!(read(view).contains("<PermissionAsk"), "{view}");
    }

    // Both languages hold every word, so neither falls back to the other.
    let catalogue = read("desktop/ui/src/lib/messages.ts");
    for key in [
        "\"ask.internal\":",
        "\"ask.internal.what\":",
        "\"conv.by.internal\":",
    ] {
        assert_eq!(
            catalogue.matches(key).count(),
            2,
            "{key} in Spanish and English"
        );
    }
    for words in [
        "Leer el proyecto y las herramientas internas del agente pasan.",
        "También lo que tus reglas permiten y las herramientas internas del agente.",
        "Reading the project and the agent's internal tools pass.",
        "Also what your rules allow and the agent's internal tools.",
    ] {
        assert!(catalogue.contains(words), "{words}");
    }
}

// Scenario: Una herramienta interna concedida dice por qué no se preguntó
// Scenario: Pregunta todo explica la herramienta interna
// Scenario: El menú de autonomía nombra las herramientas internas
#[test]
fn an_internal_tool_is_driven_on_the_real_shell() {
    // `npm run test:decisions-ui` drives the real desktop over a fake daemon:
    // one internal tool the daemon granted, and one that waits where the
    // session asks about everything. Here it is checked that each witness is
    // still there.
    let browser = read("desktop/ui/tests/decisions-browser.mjs");
    for witness in [
        "An internal tool that passed did not say why: ",
        "The row showed the identifier of the provenance: ",
        "The menu did not say in which modes the internal tools pass: ",
        "The question did not say that the tool is internal: ",
        "The question did not name the tool",
        "The question did not say what an internal tool does not touch: ",
        "An internal tool was offered a rule: ",
        "An internal tool was offered something to remember",
        "A tool was called internal without the daemon saying so: ",
        "A tool nobody vouched for was said to touch nothing",
        "A command was announced as an internal tool",
        "The digit did not decide the internal tool",
    ] {
        assert!(
            browser.contains(witness),
            "missing browser assertion: {witness}"
        );
    }
    // The fake daemon says it the way the real one does: a provenance in the
    // rule's place for the grant, and a field of the entry for the question.
    assert!(
        browser.contains("rule: rule(\"project\", { tool: \"internal\" })")
            && browser.contains("noRule: \"manual\", internal: true"),
        "the scenario speaks the contract"
    );
}

// Scenario: Un proyecto con reglas que esperan las muestra en palabras
// Scenario: Aceptar todas con una regla amplia pide confirmación
// Scenario: Las reglas cambiaron mientras se miraban
#[test]
fn the_rules_a_project_brings_are_shown_in_words_and_accepted_as_they_were_seen() {
    // The words, the confirmation and the refusal are executed by
    // `project-rules.test.ts`; this pins the cases and the wiring of the view
    // that uses them (reglas-de-un-repositorio-ajeno, design "Pantallas").
    let tests = read("desktop/ui/tests/project-rules.test.ts");
    for case in [
        "a rule is said in words, never as an identifier of the contract",
        "accepting all has to name the broad rule that waits",
        "the refusal for a changed file is told apart from any other",
    ] {
        assert!(tests.contains(case), "the executed case is missing: {case}");
    }
    let section = read("desktop/ui/src/lib/components/ProjectRules.svelte");
    for wiring in [
        // Every change travels with the fingerprint of what is on screen.
        "acceptRules(projectRoot, listing.fingerprint, action, rules)",
        // The three ways out, and taking an acceptance back.
        "rules.review",
        "rules.leaveAll",
        "act(\"withdraw\", [row.rule])",
        // "Accept all" names the broad rule before anything happens.
        "if (broad.length > 0) confirming = true;",
        "rules.confirm.broad",
        // The refusal is said where the person looks, and the list read again.
        "if (rulesChanged(raw)) {",
        "rules.changed",
        "await read();",
        // The broad rule: a symbol and its sentence, not the colour alone.
        "<span class=\"mark\" aria-hidden=\"true\">!</span>",
        "rules.broad",
        // That one can work without accepting, and what an accepted rule weighs.
        "rules.note",
    ] {
        assert!(section.contains(wiring), "the section lost: {wiring}");
    }
    assert!(
        !section.contains("commandPrefix") || section.contains("ruleWords"),
        "the rules are said through the words, not their fields"
    );
    let view = read("desktop/ui/src/lib/views/Permissions.svelte");
    assert!(view.contains("<ProjectRules projectRoot={reviewing} focus />"));
    assert!(view.contains("(project.rulesWaiting ?? 0) > 0"));
    // Both languages, every key of the block.
    let catalog = read("desktop/ui/src/lib/messages.ts");
    for key in [
        "\"rules.title\"",
        "\"rules.changed\"",
        "\"rules.confirm.broad\"",
        "\"rules.note\"",
        "\"rules.ask.waiting\"",
        "\"rules.ask.phone\"",
        "\"rules.menu.waiting\"",
        "\"rules.notice.title\"",
    ] {
        assert_eq!(
            catalog.matches(key).count(),
            2,
            "{key} in Spanish and English"
        );
    }
}

// Scenario: Dejar sin aceptar no bloquea el compositor
// Scenario: La petición explica por qué pregunta
#[test]
fn a_request_says_a_rule_waits_the_menu_counts_them_and_a_notice_names_the_project() {
    let tests = read("desktop/ui/tests/project-rules.test.ts");
    for case in [
        "a request says a rule would have granted it only on the daemon's word",
        "a project is announced when it has rules nobody saw, and not again until one is new",
    ] {
        assert!(tests.contains(case), "the executed case is missing: {case}");
    }
    // The phrase, on the daemon's word, with a way to the rules on the desktop.
    let ask = read("desktop/ui/src/lib/components/PermissionAsk.svelte");
    assert!(ask.contains("const waits = $derived(waitsOnARule(item));"));
    assert!(ask.contains("{$t(\"rules.ask.waiting\")}"));
    assert!(ask.contains("{#if onReviewRules && !touch}"));
    for surface in [
        "desktop/ui/src/lib/views/SessionDetail.svelte",
        "desktop/ui/src/lib/views/Permissions.svelte",
    ] {
        assert!(
            read(surface).contains("onReviewRules="),
            "{surface} leads to the rules"
        );
    }
    // The autonomy menu counts what waits, from the daemon's answer.
    let menu = read("desktop/ui/src/lib/components/AutonomyMenu.svelte");
    assert!(menu.contains("governing?.waiting?.length"));
    assert!(menu.contains("rules.menu.waiting"));
    // The notice: named after the project, leading to its rules, decided from
    // what nobody saw; the desktop turns it on and nothing else.
    let stores = read("desktop/ui/src/lib/stores.ts");
    assert!(stores.contains("newlyWaiting(rulesAnnounced, listed)"));
    assert!(stores.contains("target: { type: \"rules\", projectRoot: project.root }"));
    let app = app();
    assert!(app.contains("announceProjectRules(true);"));
    assert!(app.contains("} else if (target.type === \"rules\") {"));
    // Leaving the rules unaccepted touches nothing the composer needs.
    let composer = read("desktop/ui/src/lib/views/SessionDetail.svelte");
    assert!(
        !composer.contains("rulesWaiting") && !composer.contains("projectRules("),
        "the composer does not depend on what waits"
    );
}

// Scenario: Un proyecto con reglas que esperan las muestra en palabras
// Scenario: Aceptar todas con una regla amplia pide confirmación
// Scenario: Dejar sin aceptar no bloquea el compositor
// Scenario: La petición explica por qué pregunta
// Scenario: Las reglas cambiaron mientras se miraban
#[test]
fn the_rules_a_project_brings_are_driven_on_the_real_shell() {
    // `npm run test:rules-ui` drives the real desktop over a fake daemon that
    // answers like the real one: accept all, one by one, leave, withdraw, and
    // the fingerprint that changed. Here it is checked that each witness is
    // still there.
    let browser = read("desktop/ui/tests/rules-browser.mjs");
    for witness in [
        "The project's rules were not announced: ",
        "The notice did not lead to the project's rules",
        "The section did not say «",
        "The section showed an identifier of the contract: ",
        "The broad rule was not marked with its symbol and tone",
        "The confirmation did not name the broad rule: ",
        "Something was accepted before the person confirmed",
        "A file that changed was not said: ",
        "The rules were not read again",
        "The change did not travel with the fingerprint that was shown: ",
        "A rule figured as accepted by a refused gesture",
        "Reviewing one by one did not put Accept and Leave on each rule",
        "Leaving all did not leave them",
        "Withdrawing did not withdraw",
        "The request did not say why it asks: ",
        "Leaving the rules unaccepted blocked the composer",
        "The autonomy menu did not count the rules that wait: ",
        "The request did not lead to the rules with the keyboard on them",
        "The project was announced again without a new rule",
    ] {
        assert!(
            browser.contains(witness),
            "missing browser assertion: {witness}"
        );
    }
    // The fake daemon refuses as the real one does: the code and the kind.
    assert!(
        browser.contains("code: 7000, kind: \"project_rules_changed\""),
        "the scenario speaks the contract"
    );
    let runner = read("desktop/ui/scripts/forge-browser-smoke.mjs");
    assert!(runner.contains("  rules: \"Passed the rules a repository brings"));
    assert!(read("desktop/ui/package.json").contains("\"test:rules-ui\""));
}
