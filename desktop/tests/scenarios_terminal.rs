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
