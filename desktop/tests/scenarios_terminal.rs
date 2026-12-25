// SPDX-License-Identifier: Apache-2.0

//! The person's terminal in the side panel (terminal-en-el-panel): the
//! scenarios that are proven in the surface's own tests — the executed
//! TypeScript ones and the browser scenario over a fake host — linked here so
//! that the Rust suite fails when one of them stops being there. What only the
//! host can prove is tested beside it, in `desktop/src/terminal.rs`.

use std::fs;
use std::path::{Path, PathBuf};

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("desktop/ lives under the repo root")
        .to_path_buf()
}

fn read(relative: &str) -> String {
    fs::read_to_string(repo_root().join(relative))
        .unwrap_or_else(|e| panic!("read {relative}: {e}"))
}

/// Asserts that `file` still carries each of `witnesses`: the failure message
/// of an assertion, or the name of an executed test.
fn witnessed(file: &str, witnesses: &[&str]) {
    let text = read(file);
    for witness in witnesses {
        assert!(
            text.contains(witness),
            "{file} no longer proves what it proved: `{witness}` is gone"
        );
    }
}

// Scenario: El tope de terminales se dice
// Scenario: Un comando tecleado no pide permiso
#[test]
fn the_terminal_is_driven_on_the_real_shell() {
    // `npm run test:terminal-ui` drives the real desktop over a fake daemon and
    // a fake host, which is what a reading of the sources cannot do: where the
    // shell starts, what typing reaches, what the cap says.
    assert!(
        read("desktop/ui/package.json")
            .contains("\"test:terminal-ui\": \"node scripts/forge-browser-smoke.mjs terminal\""),
        "the terminal's scenario can be run"
    );
    witnessed(
        "desktop/ui/tests/terminal-browser.mjs",
        &[
            "The terminal's chord did not open a Terminal tab",
            "not in the session's folder",
            "Typing in the terminal asked the daemon something",
            "Typing in the terminal told the daemon something",
            "not the dark theme's",
            "not the light theme's",
            "The terminal does not keep 5,000 lines",
            "Widening the panel did not widen the shell",
            "Hiding the panel ended the shell",
            "Past the cap, the refusal does not say the cap",
            "Past the cap, a fifth terminal was opened",
            "Closing the tab did not end its shell",
        ],
    );
    witnessed(
        "desktop/ui/tests/terminal.test.ts",
        &[
            "a conversation numbers its terminals from the lowest free, up to the cap",
            "the colours come from the design system's tokens, in whatever theme is in force",
        ],
    );
}

// Scenario: Esc llega al programa
// Scenario: Siempre se sale con el teclado
#[test]
fn the_terminal_keeps_its_keys_and_lets_go_with_its_chord() {
    // Proven over the real shell: the keys reach the fake host's shell and the
    // shell's chrome does not act on them; and executed in TypeScript, for
    // both platforms' copy and paste.
    witnessed(
        "desktop/ui/tests/terminal-browser.mjs",
        &[
            "Escape did not reach the shell",
            "Escape in the terminal closed the panel",
            "A digit in the terminal changed the view",
            "Ctrl+Shift+D in the terminal opened the changes",
            "Ctrl+K in the terminal opened the palette",
            "Ctrl+P in the terminal opened a file",
            "F10 in the terminal opened the menu bar",
            "The terminal's chord did not give the focus back to the composer",
            "Ctrl+Shift+C did not copy the selection",
            "Ctrl+C did not reach the shell as an interrupt",
            "A paste did not reach the shell",
        ],
    );
    witnessed(
        "desktop/ui/tests/terminal.test.ts",
        &[
            "copy and paste take the platform's keys and leave the shell its own",
            "in the terminal every key is the shell's but its own chord and the panel's",
        ],
    );
    // Each handler of the shell's keys gives way inside a terminal.
    for (file, guard) in [
        ("desktop/ui/src/App.svelte", "inTerminal(event.target)"),
        (
            "desktop/ui/src/lib/components/DesktopMenu.svelte",
            "inTerminal(event.target)",
        ),
        (
            "desktop/ui/src/lib/views/SessionDetail.svelte",
            "inTerminal(event.target)",
        ),
    ] {
        assert!(
            read(file).contains(guard),
            "{file} does not give way to the terminal"
        );
    }
}

// Scenario: Pegar varias líneas se confirma
// Scenario: Una secuencia de escape no toca el portapapeles
#[test]
fn a_paste_is_confirmed_and_the_clipboard_is_closed_to_programs() {
    witnessed(
        "desktop/ui/tests/terminal-browser.mjs",
        &[
            "A paste of six lines was not shown before it was written",
            "The confirmation does not say how many lines",
            "The confirmation does not show the lines",
            "The lines reached the shell before they were confirmed",
            "The confirmation does not start on Cancel",
            "A cancelled paste reached the shell",
            "The confirmed lines did not reach the shell",
            "A program wrote to the clipboard through an escape sequence",
        ],
    );
    witnessed(
        "desktop/ui/tests/terminal.test.ts",
        &[
            "a paste with a line ending is shown, line by line, before it is written",
            "a web address in the terminal is found whole, without the sentence around it",
            "a link opens only with the gesture: Ctrl+click, or Cmd+click on macOS",
        ],
    );
    // No clipboard addon is installed, and the sequence is answered in code.
    let package = read("desktop/ui/package.json");
    assert!(
        !package.contains("addon-clipboard"),
        "the emulator's clipboard addon would let a program write to the clipboard"
    );
    assert!(
        read("desktop/ui/src/lib/live-terminals.ts").contains("registerOscHandler(52, () => true)"),
        "the terminal does not swallow the sequence that writes to the clipboard"
    );
}

// Scenario: Cerrar termina lo que corría
#[test]
fn closing_a_busy_terminal_or_the_window_asks_first() {
    // The host says whether something runs (tested in desktop/src/terminal.rs
    // and core/meltemi-process); the surface asks before ending it.
    witnessed(
        "desktop/ui/tests/terminal-browser.mjs",
        &[
            "Closing a terminal with something running did not ask first",
            "The question does not say that closing ends what runs",
            "Cancelling closed the terminal",
            "Confirming did not end the terminal",
            "A terminal the host cannot read did not ask before closing",
            "Closing the window with a terminal open did not ask first",
            "Cancelling closed the window",
            "Confirming did not close the window",
        ],
    );
    witnessed(
        "desktop/src/terminal.rs",
        &["fn the_terminal_says_when_something_runs_besides_its_shell()"],
    );
    witnessed(
        "core/meltemi-process/src/windows.rs",
        &["fn a_scope_counts_what_is_inside_it_at_any_depth()"],
    );
}

// Scenario: La primera vez se dice de quién es
// Scenario: Enviar al compositor no envía
#[test]
fn the_terminal_says_whose_it_is_and_quotes_without_sending() {
    witnessed(
        "desktop/ui/tests/terminal-browser.mjs",
        &[
            "The first terminal does not say whose it is",
            "Got it did not put the line away for good",
            "A selection does not offer to send it to the composer and to copy it",
            "The selection did not reach the composer as a quote",
            "Sending to the composer sent something to the agent",
        ],
    );
    witnessed(
        "desktop/ui/tests/terminal.test.ts",
        &["a selection of the terminal waits in the composer as a quote"],
    );
    // The line's words are the design's, in both languages.
    witnessed(
        "desktop/ui/src/lib/messages.ts",
        &[
            "Esta terminal es tuya. Lo que escribas no pasa por los permisos de Meltemi ni queda en el registro de la sesión.",
            "This terminal is yours.",
        ],
    );
}

// Scenario: El shell no se toma del proyecto
#[test]
fn the_shell_is_chosen_in_settings_and_named_by_the_host_alone() {
    // The surface never names a program to the host, and Settings keeps the
    // choice in the person's state; the host reads it there and nowhere else
    // (tested in desktop/src/terminal.rs).
    witnessed(
        "desktop/ui/tests/terminal-browser.mjs",
        &[
            "The host was told what to open",
            "Settings does not show the terminal's shell with the platform's default",
            "Saving did not keep the chosen shell in the person's state",
            "Reset did not go back to the platform's shell",
        ],
    );
    witnessed(
        "desktop/src/terminal.rs",
        &[
            "fn the_shell_is_never_read_from_a_project()",
            "fn the_shell_chosen_in_settings_is_a_program_by_its_full_path()",
        ],
    );
    // What the surface hands the host's `open`: a folder, a size, a channel.
    let live = read("desktop/ui/src/lib/live-terminals.ts");
    let asked = live
        .split("command(\"open\"), {")
        .nth(1)
        .and_then(|rest| rest.split("});").next())
        .expect("the surface opens a terminal through the host's command");
    assert!(
        asked.contains("cwd: terminal.folder,"),
        "the folder is not handed over"
    );
    assert!(
        !asked.contains("shell") && !asked.contains("program"),
        "the surface names a program when it opens a terminal: {asked}"
    );
}

#[test]
fn the_terminal_reads_for_a_screen_reader_and_stills_its_cursor() {
    // Design D6. The walk with a real screen reader is not here: it is task 3.3
    // of the change, left open until a person does it.
    witnessed(
        "desktop/ui/tests/terminal-browser.mjs",
        &[
            "The cursor's blink does not follow the system's wish for less motion",
            "The terminal reads for a screen reader nobody runs",
            "Turning on the reading mode in Settings did not reach the terminal",
        ],
    );
    witnessed(
        "desktop/ui/tests/terminal.test.ts",
        &[
            "the terminal reads for a screen reader when the system or the person says so, and stills its cursor",
        ],
    );
    witnessed(
        "desktop/src/terminal.rs",
        &["fn the_system_is_asked_whether_a_screen_reader_runs_where_it_can_be()"],
    );
}

#[test]
fn the_terminal_is_said_in_both_languages_and_its_guides() {
    // Every word of the terminal goes through the catalogue, in Spanish and in
    // English; the i18n lint and the surface's parity test hold the rest.
    let messages = read("desktop/ui/src/lib/messages.ts");
    let (es, en) = messages
        .split_once("const en: Record<MessageKey, string> = {")
        .expect("the catalogue declares both languages");
    for key in [
        "\"terminal.yours\"",
        "\"terminal.toComposer\"",
        "\"terminal.paste.title\"",
        "\"terminal.close.running\"",
        "\"terminal.quit.many\"",
        "\"terminal.refused.limit\"",
        "\"settings.terminal.shell\"",
        "\"settings.terminal.screenReader\"",
        "\"panel.tab.terminalN\"",
    ] {
        assert!(
            es.contains(key) && en.contains(key),
            "{key} is not in both languages"
        );
    }
    // The guide says what the terminal is, and the FAQ says it is not governed.
    witnessed(
        "docs/sesion-libre.md",
        &[
            "### Your terminal",
            "The terminal is yours, not the agent's.",
        ],
    );
    witnessed(
        "docs/es/sesion-libre.md",
        &["### Tu terminal", "La terminal es tuya, no del agente."],
    );
    witnessed(
        "docs/faq.md",
        &[
            "## Is the terminal governed?",
            "sesion-libre.md#your-terminal",
        ],
    );
    witnessed(
        "docs/es/faq.md",
        &[
            "## ¿La terminal está gobernada?",
            "sesion-libre.md#tu-terminal",
        ],
    );
}

#[test]
fn the_design_system_carries_the_terminals_colours_and_focus() {
    // Every colour token the terminal reads is written down, with its two
    // themes, and so are its keys, its focus ring and its one blink.
    let system = read("docs/ux/design-system.md");
    let terminal = read("desktop/ui/src/lib/terminal.ts");
    let tokens: Vec<&str> = terminal
        .split('"')
        .filter(|part| part.starts_with("--term-"))
        .collect();
    assert!(
        tokens.len() >= 17,
        "the terminal reads its sixteen colours and its selection: {tokens:?}"
    );
    for token in tokens {
        assert!(
            system.contains(&format!("| `{token}` |")),
            "the design system does not write down {token}"
        );
    }
    for rule in [
        "The terminal's focus ring is drawn around the whole terminal",
        "In the person's terminal every key is the shell's",
        "The terminal's cursor blinks as the emulator draws it",
        "**The terminal** (`terminal-en-el-panel`)",
    ] {
        assert!(system.contains(rule), "the design system lacks: {rule}");
    }
    // And the stylesheet draws the ring it describes.
    assert!(
        read("desktop/ui/src/lib/components/PanelTerminal.svelte")
            .contains(".screen:focus-within {\n    outline: 2px solid var(--focus);"),
        "the terminal's focus ring is not the one the design system writes"
    );
}

#[test]
fn the_surface_and_the_host_agree_on_the_cap() {
    // The surface says the cap before the host refuses; both must say the same.
    assert!(
        read("desktop/ui/src/lib/terminal.ts").contains("export const TERMINAL_LIMIT = 4;"),
        "the surface's cap is four"
    );
    assert!(
        read("desktop/src/terminal.rs").contains("pub const LIMIT_PER_WINDOW: usize = 4;"),
        "the host's cap is four"
    );
}

#[test]
fn the_phone_has_no_terminal() {
    // Design D2: the terminal lives in the desktop, and the companion has none.
    let mobile = read("desktop/ui/src/Mobile.svelte");
    // "terminal" alone is the TUI's name too, which the companion mentions.
    for name in [
        "PanelTerminal",
        "live-terminals",
        "@xterm",
        "plugin:terminal",
        "terminal.ts",
    ] {
        assert!(
            !mobile.contains(name),
            "Mobile.svelte names `{name}`: the phone has no terminal"
        );
    }
    let sheets = read("desktop/ui/src/lib/mobile-sheets.ts");
    // Its comment says the terminal is not there; no sheet is named after it.
    assert!(
        !sheets.contains("\"terminal\""),
        "the phone's sheets name a terminal"
    );

    // And nothing of the emulator is in what the phone loads: its entry in the
    // built bundle, and every module it imports, carry none of xterm.
    let dist = repo_root().join("desktop/ui/dist");
    let html = fs::read_to_string(dist.join("mobile.html"))
        .expect("the bundle is built before the desktop crate, which embeds it");
    let mut pending: Vec<String> = quoted_paths(&html, ".js")
        .into_iter()
        .map(|path| path.trim_start_matches('/').to_owned())
        .collect();
    let mut seen = std::collections::BTreeSet::new();
    while let Some(path) = pending.pop() {
        if !seen.insert(path.clone()) {
            continue;
        }
        let file = dist.join(&path);
        let code =
            fs::read_to_string(&file).unwrap_or_else(|e| panic!("read {}: {e}", file.display()));
        assert!(
            !code.contains("xterm-helper-textarea"),
            "{path}, which the phone loads, carries the terminal's emulator"
        );
        let folder = Path::new(&path)
            .parent()
            .map(Path::to_path_buf)
            .unwrap_or_default();
        for relative in quoted_paths(&code, ".js") {
            if let Some(name) = relative.strip_prefix("./") {
                pending.push(folder.join(name).to_string_lossy().replace('\\', "/"));
            }
        }
    }
    assert!(!seen.is_empty(), "the phone's entry names no module");
}

/// Every quoted path in `text` that ends in `suffix`: found from its end, the
/// suffix and a closing quote, back to the quote that opens it.
fn quoted_paths(text: &str, suffix: &str) -> Vec<String> {
    let mut found = Vec::new();
    for quote in ['"', '\''] {
        let closing = format!("{suffix}{quote}");
        for (at, _) in text.match_indices(&closing) {
            let end = at + suffix.len();
            let Some(start) = text[..at].rfind(quote) else {
                continue;
            };
            let path = &text[start + 1..end];
            if (path.starts_with("./") || path.starts_with('/') || path.starts_with("assets/"))
                && !path.contains(char::is_whitespace)
                && path.len() < 200
            {
                found.push(path.to_owned());
            }
        }
    }
    found
}
