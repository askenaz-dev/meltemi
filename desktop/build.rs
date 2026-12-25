// SPDX-License-Identifier: Apache-2.0

/// The commands of the person's terminal, the same ones the `terminal` plugin
/// registers in `src/terminal.rs` (terminal-en-el-panel 2.2). Declaring them
/// here is what gives each its permission — `terminal:allow-open` and so on —
/// for a capability to grant: Tauri refuses a plugin command that no
/// capability names.
const TERMINAL_COMMANDS: &[&str] = &[
    "open",
    "write",
    "resize",
    "close",
    "open_link",
    "running",
    "info",
];

fn main() {
    let attributes = tauri_build::Attributes::new().plugin(
        "terminal",
        tauri_build::InlinedPlugin::new().commands(TERMINAL_COMMANDS),
    );
    if let Err(error) = tauri_build::try_build(attributes) {
        // What `tauri_build::build` does with an error: say it and stop.
        println!("{error:#}");
        std::process::exit(1);
    }
}
