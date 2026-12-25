// SPDX-License-Identifier: Apache-2.0

//! Persistent surface state (gui-clase-mundial design D3): theme, window
//! geometry, last view, editor recents, palette frecency and the "open with"
//! template live in `<data_dir>/desktop-ui.json` — the user's data directory,
//! like the onboarding flag, because webview storage is wiped by runtime
//! reinstalls. Nothing here leaves the machine and nothing is a credential.

use std::collections::HashMap;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

/// The window's remembered geometry, in physical pixels.
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WindowState {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
    #[serde(default)]
    pub maximized: bool,
}

/// One palette entry's usage record (recency + count = frecency).
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Usage {
    pub count: u32,
    /// Unix seconds of the last invocation.
    pub last_at: u64,
}

/// What one conversation remembers of its side panel (paneles-a-un-gesto D1):
/// its tabs by name, the one in front and whether the panel shows. The names
/// are the surface's; one this version does not know is kept as it came, so a
/// file written by a later version is not shortened by an earlier one.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct SidePanel {
    /// The session the panel belongs to.
    pub id: String,
    pub tabs: Vec<String>,
    pub front: Option<String>,
    pub open: bool,
}

/// How many conversations keep their side panel. The surface sends the most
/// recent first, and what is past this is the oldest.
pub const REMEMBERED_PANELS: usize = 50;

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct UiState {
    /// `system` (default), `light` or `dark`.
    pub theme: Option<String>,
    /// Presentation only. Older preference files use the standard scale and spacing.
    pub text_scale: Option<u8>,
    pub compact: bool,
    /// `es`, `en`, or absent to follow the system.
    pub locale: Option<String>,
    pub last_view: Option<String>,
    pub window: Option<WindowState>,
    /// `{file}` / `{line}` template handed to the user's editor.
    pub open_with_template: Option<String>,
    /// Recently opened files per project root.
    pub editor_recents: HashMap<String, Vec<String>>,
    /// Desktop work groups. Only session IDs, never prompts or profile data.
    pub work_groups: HashMap<String, Vec<Vec<String>>>,
    /// Palette frecency per contract method.
    pub palette_usage: HashMap<String, Usage>,
    /// The project the surface was last scoped to.
    pub active_project: Option<String>,
    /// BYO language servers the user configured, by LSP language id: the argv to
    /// run, the first element being the binary. Overrides the well-known default
    /// for that language and adds languages Meltemi knows nothing about. Nothing
    /// is bundled either way — the binary is always the user's.
    #[serde(default)]
    pub lsp_servers: HashMap<String, Vec<String>>,
    /// Whether the navigation sidebar is folded to its rail. Absent — a fresh
    /// profile — means unfolded: the first run shows the whole navigation,
    /// which is what the onboarding promises (panel-opaco-y-nav-plegable D3).
    #[serde(default)]
    pub nav_collapsed: bool,

    /// Height of the navigation entries in px, as the divider left it. Absent
    /// — the only value a profile written before this field existed has —
    /// means the default split: the entries take their natural height and the
    /// tree takes the rest.
    #[serde(default)]
    pub nav_split: Option<u32>,

    /// Width of the sidebar in px, as its edge left it. Absent means the
    /// default, which follows the window (pulido-de-la-sesion D7).
    #[serde(default)]
    pub nav_width: Option<u32>,

    /// Whether the composer already acknowledged the detected fleet once
    /// (primer-arranque-del-home D3). Absent means not yet. Without this field
    /// every save dropped it, and the greeting came back with every window —
    /// what the smoke on the binary found (primer-arranque-del-home 3.2).
    #[serde(default)]
    pub fleet_greeted: bool,

    /// What the person folded and unfolded in the fleet tree, by node key: an
    /// agent, or one of the two groups (flota-en-arbol design D1). A node that
    /// is absent is shown as it is born, which is all a profile written before
    /// this field has.
    #[serde(default)]
    pub fleet_folds: HashMap<String, bool>,

    /// Whether OS notices are on (avisos-de-escritorio D1). Absent means on, so
    /// it stays absent until the user decides: a `false` default here would
    /// turn notices off for every profile written before the field existed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub notices_enabled: Option<bool>,

    /// The corner the notices float in: `bottom` or `top`. Absent — every
    /// profile written before the choice existed — means the bottom right
    /// (avisos-que-se-van D3).
    #[serde(default)]
    pub notice_corner: Option<String>,

    /// How long a notice lives, in seconds; `0` keeps it until it is closed.
    /// Absent means ten (avisos-que-se-van D2).
    #[serde(default)]
    pub notice_life: Option<u32>,

    /// How the app says it outside its window: `popup`, `system` or `none`.
    /// Absent means its own popup, unless `notices_enabled` said off before
    /// this field existed: the surface reads the two together
    /// (avisos-que-se-van D6).
    #[serde(default)]
    pub notice_medium: Option<String>,

    /// The classes of notice that were switched off. Empty means none
    /// (avisos-que-se-van D5).
    #[serde(default)]
    pub notice_off: Vec<String>,

    /// Whether the sidebar lists the open tabs (abiertas-plegadas). Absent means
    /// folded: the tabs are already in the strip and in the tree.
    #[serde(default)]
    pub nav_open_expanded: bool,

    /// Whether the desktop looks for new versions on its own when it opens
    /// (actualizar-desde-el-cliente design D5). Absent means on, like
    /// `notices_enabled`; `config.toml` can still turn it off.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub updates_enabled: Option<bool>,
    /// Explicit consent to prepare the desktop installer on a quiet exit.
    pub update_on_exit: bool,

    /// Width of a session's side panel in px, as its edge left it. Absent —
    /// every profile written before the panel existed — means its default
    /// (paneles-a-un-gesto D1).
    #[serde(default)]
    pub side_panel_width: Option<u32>,

    /// What each conversation remembers of its side panel, the most recent
    /// first and never more than [`REMEMBERED_PANELS`]. Absent means none: every
    /// conversation opens with its panel closed.
    #[serde(default)]
    pub side_panels: Vec<SidePanel>,

    /// Whether the person read the terminal's first line, which says the
    /// terminal is theirs and not governed (terminal-en-el-panel D1). Absent
    /// means not yet: it is said the first time one opens.
    #[serde(default)]
    pub terminal_notice_seen: bool,

    /// The program the person chose for the panel's terminal, by its full
    /// path (terminal-en-el-panel D4). Absent means the platform's default.
    /// Kept here, in the person's own data, and never read from a project.
    #[serde(default)]
    pub terminal_shell: Option<String>,

    /// Whether the person turned on the terminal's reading mode for screen
    /// readers themselves, where the system does not say it runs one
    /// (terminal-en-el-panel D6).
    #[serde(default)]
    pub terminal_screen_reader: bool,
}

/// Whether a side panel's tab is one of the person's terminals: `terminal`,
/// `terminal-2` and so on (terminal-en-el-panel D5).
fn is_terminal_tab(tab: &str) -> bool {
    tab == "terminal" || tab.starts_with("terminal-")
}

/// The command the user configured for a language, if any.
pub fn configured_lsp(_app: &tauri::AppHandle, language: &str) -> Option<Vec<String>> {
    UiState::load().lsp_servers.get(language).cloned()
}

fn state_path() -> PathBuf {
    meltemi_client::paths::data_dir().join("desktop-ui.json")
}

impl UiState {
    /// Reads the persisted state; a missing or corrupt file yields defaults, so
    /// a first run behaves exactly like the pre-persistence surface.
    pub fn load() -> Self {
        std::fs::read_to_string(state_path())
            .ok()
            .and_then(|raw| serde_json::from_str(&raw).ok())
            .unwrap_or_default()
    }

    /// Writes the state; best-effort, a failure never breaks the surface.
    pub fn save(&self) {
        let path = state_path();
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        if let Ok(raw) = serde_json::to_string_pretty(&self.clone().bounded()) {
            let _ = std::fs::write(path, raw);
        }
    }

    /// The state as it may be kept: what grows with use is cut where the design
    /// says, whatever the surface sent.
    #[must_use]
    pub fn bounded(mut self) -> Self {
        // A terminal dies with its window (terminal-en-el-panel D2): a tab of
        // one is never written down, so none comes back after a restart
        // pointing at a shell that is gone.
        for panel in &mut self.side_panels {
            panel.tabs.retain(|tab| !is_terminal_tab(tab));
            if panel.front.as_deref().is_some_and(is_terminal_tab) {
                panel.front = panel.tabs.first().cloned();
            }
        }
        self.side_panels.retain(|panel| !panel.tabs.is_empty());
        self.side_panels.truncate(REMEMBERED_PANELS);
        self
    }
}

#[tauri::command]
pub fn ui_state_load() -> UiState {
    UiState::load()
}

#[tauri::command]
pub fn ui_state_save(state: UiState) {
    state.save();
}

/// Whether a remembered geometry is still usable: its top-left must fall
/// inside a currently attached monitor, or a monitor change would strand the
/// window off-screen (design D3 / gui-clase-mundial spec).
pub fn geometry_is_visible(monitors: &[(i32, i32, u32, u32)], state: &WindowState) -> bool {
    // A margin so a window remembered flush against an edge still counts.
    const MARGIN: i32 = 8;
    monitors.iter().any(|&(mx, my, mw, mh)| {
        state.x + MARGIN >= mx
            && state.y + MARGIN >= my
            && state.x + MARGIN < mx + mw as i32
            && state.y + MARGIN < my + mh as i32
    })
}

#[cfg(test)]
mod tests {
    #[test]
    fn every_field_the_surface_persists_survives_a_save() {
        // The surface sends its whole state and the host writes back only
        // the fields it declares: a field missing here is silently dropped on
        // every save. Two were — the fleet greeting and the notices switch —
        // until the smoke on the binary saw the greeting come back.
        let ts = std::fs::read_to_string(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("ui/src/lib/ui-state.ts"),
        )
        .expect("the surface's state module is beside the host");
        let body = ts
            .split("export interface UiState {")
            .nth(1)
            .and_then(|rest| rest.split("\n}").next())
            .expect("the surface declares its state");
        let declared: Vec<&str> = body
            .lines()
            .map(str::trim)
            .filter(|line| !line.starts_with('/') && !line.starts_with('*'))
            .filter_map(|line| line.split_once(':').map(|(name, _)| name.trim()))
            .filter(|name| !name.is_empty() && name.chars().all(|c| c.is_ascii_alphanumeric()))
            .collect();
        assert!(declared.contains(&"fleetGreeted"), "{declared:?}");
        let kept = serde_json::to_value(super::UiState {
            notices_enabled: Some(true),
            updates_enabled: Some(true),
            window: Some(super::WindowState {
                x: 0,
                y: 0,
                width: 1,
                height: 1,
                maximized: false,
            }),
            ..super::UiState::default()
        })
        .expect("serializes");
        for name in declared {
            assert!(
                kept.get(name).is_some(),
                "the surface persists `{name}`, and the host drops it on save"
            );
        }
    }

    // Scenario: Nada queda en disco
    #[test]
    fn a_terminal_tab_is_never_written_down() {
        // What the surface sends while two conversations have terminals open.
        let raw = r#"{"sidePanels": [
            {"id": "a", "tabs": ["changes", "terminal", "terminal-2"], "front": "terminal-2", "open": true},
            {"id": "b", "tabs": ["terminal"], "front": "terminal", "open": true}
        ]}"#;
        let state: super::UiState = serde_json::from_str(raw).expect("parses");
        let kept = state.bounded();
        assert_eq!(
            kept.side_panels.len(),
            1,
            "a panel of terminals only is not kept"
        );
        assert_eq!(kept.side_panels[0].tabs, vec!["changes".to_owned()]);
        assert_eq!(kept.side_panels[0].front.as_deref(), Some("changes"));
    }

    #[test]
    fn reading_preferences_round_trip_and_upgrade_old_files() {
        let old: super::UiState = serde_json::from_str("{}").unwrap();
        assert_eq!(old.text_scale, None);
        assert!(!old.compact);
        let saved = super::UiState {
            text_scale: Some(120),
            compact: true,
            ..old
        };
        let json = serde_json::to_value(saved).unwrap();
        assert_eq!(json["textScale"], 120);
        let restored: super::UiState = serde_json::from_value(json).unwrap();
        assert!(restored.compact);
        assert_eq!(restored.text_scale, Some(120));
    }

    #[test]
    fn preparing_an_installer_on_exit_requires_explicit_consent() {
        let old: super::UiState = serde_json::from_str(r#"{"updatesEnabled":true}"#).unwrap();
        assert!(!old.update_on_exit);
        let enabled: super::UiState = serde_json::from_str(r#"{"updateOnExit":true}"#).unwrap();
        assert_eq!(serde_json::to_value(enabled).unwrap()["updateOnExit"], true);
    }

    #[test]
    fn the_greeting_and_the_notices_switch_round_trip() {
        let raw = r#"{"fleetGreeted": true, "noticesEnabled": false, "locale": "es"}"#;
        let state: super::UiState = serde_json::from_str(raw).expect("parses");
        assert!(state.fleet_greeted);
        assert_eq!(state.notices_enabled, Some(false));
        let saved = serde_json::to_value(&state).expect("serializes");
        assert_eq!(saved["fleetGreeted"], true);
        assert_eq!(saved["noticesEnabled"], false);

        // A profile written before either field existed: not greeted, and the
        // notices switch stays absent so the surface's own default (on) holds.
        let old: super::UiState = serde_json::from_str(r#"{"locale": "es"}"#).expect("parses");
        assert!(!old.fleet_greeted);
        let saved = serde_json::to_value(&old).expect("serializes");
        assert!(saved.get("noticesEnabled").is_none(), "{saved}");
    }

    // Scenario: Lo plegado se recuerda
    #[test]
    fn what_was_folded_in_the_fleet_tree_round_trips() {
        let raw = r#"{"fleetFolds": {"agent:claude-code": false, "group:not-installed": true}}"#;
        let state: super::UiState = serde_json::from_str(raw).expect("parses");
        assert_eq!(state.fleet_folds.get("agent:claude-code"), Some(&false));
        assert_eq!(state.fleet_folds.get("group:not-installed"), Some(&true));
        let saved = serde_json::to_value(&state).expect("serializes");
        assert_eq!(saved["fleetFolds"]["agent:claude-code"], false);
        assert_eq!(saved["fleetFolds"]["group:not-installed"], true);

        // A profile written before the tree existed: nothing folded, and the
        // key is still written so the surface's own save does not drop it.
        let old: super::UiState = serde_json::from_str(r#"{"locale": "es"}"#).expect("parses");
        assert!(old.fleet_folds.is_empty());
        assert!(serde_json::to_value(&old).expect("serializes")["fleetFolds"].is_object());
    }
    // Scenario: La elección vuelve al arrancar
    #[test]
    fn what_was_chosen_about_the_notices_survives_a_restart() {
        // What the surface sends when the person chooses twenty seconds, the
        // top corner, the system's notification and no notice for a turn.
        let raw = r#"{
            "noticeCorner": "top",
            "noticeLife": 20,
            "noticeMedium": "system",
            "noticeOff": ["turn"],
            "noticesEnabled": true
        }"#;
        let state: super::UiState = serde_json::from_str(raw).expect("parses");
        assert_eq!(state.notice_life, Some(20));
        // Saved, and read again by the next run.
        let saved = serde_json::to_string(&state).expect("serializes");
        let again: super::UiState = serde_json::from_str(&saved).expect("parses again");
        assert_eq!(again.notice_corner.as_deref(), Some("top"));
        assert_eq!(
            again.notice_life,
            Some(20),
            "twenty seconds are twenty seconds after a restart"
        );
        assert_eq!(again.notice_medium.as_deref(), Some("system"));
        assert_eq!(again.notice_off, vec!["turn".to_string()]);

        // "Until I close it" is zero, and zero is kept: it is a life, not an absence.
        let forever: super::UiState = serde_json::from_str(r#"{"noticeLife": 0}"#).expect("parses");
        let saved = serde_json::to_value(&forever).expect("serializes");
        assert_eq!(saved["noticeLife"], 0);
    }

    #[test]
    fn a_file_from_before_the_notice_settings_reads_as_their_defaults() {
        // An earlier file: none of the four fields, and the one switch it had.
        let old: super::UiState =
            serde_json::from_str(r#"{"locale": "es", "noticesEnabled": false}"#).expect("parses");
        assert!(old.notice_corner.is_none());
        assert!(old.notice_life.is_none());
        assert!(old.notice_medium.is_none());
        assert!(old.notice_off.is_empty());
        // The old switch is kept as it was: the surface reads "off" as "say
        // nothing outside" until the person chooses a medium.
        assert_eq!(old.notices_enabled, Some(false));
        let saved = serde_json::to_value(&old).expect("serializes");
        assert_eq!(saved["noticesEnabled"], false);
        assert!(saved["noticeMedium"].is_null(), "{saved}");
    }

    // Scenario: Cada conversación recuerda su panel
    #[test]
    fn what_a_conversation_had_in_its_panel_survives_a_restart() {
        // What the surface sends: Changes and Files open, Changes in front, and
        // the width the person left the panel at.
        let raw = r#"{
            "sidePanelWidth": 512,
            "sidePanels": [
                {"id": "s-1", "tabs": ["changes", "files"], "front": "changes", "open": true},
                {"id": "s-2", "tabs": ["log"], "front": "log", "open": false}
            ]
        }"#;
        let state: super::UiState = serde_json::from_str(raw).expect("parses");
        let saved = serde_json::to_string(&state.bounded()).expect("serializes");
        let again: super::UiState = serde_json::from_str(&saved).expect("parses again");
        assert_eq!(again.side_panel_width, Some(512));
        assert_eq!(again.side_panels.len(), 2);
        assert_eq!(again.side_panels[0].id, "s-1");
        assert_eq!(again.side_panels[0].tabs, ["changes", "files"]);
        assert_eq!(again.side_panels[0].front.as_deref(), Some("changes"));
        assert!(again.side_panels[0].open && !again.side_panels[1].open);
        // The surface's own names for the fields, which is what it reads back.
        let json = serde_json::to_value(&again).expect("serializes");
        assert_eq!(json["sidePanelWidth"], 512);
        assert_eq!(json["sidePanels"][0]["front"], "changes");
    }

    #[test]
    fn the_panels_are_bounded_and_a_file_from_before_them_reads_as_none() {
        // A file of an earlier version: no width, no panels, and what it had.
        let old: super::UiState =
            serde_json::from_str(r#"{"locale": "es", "navWidth": 240}"#).expect("parses");
        assert!(old.side_panel_width.is_none());
        assert!(old.side_panels.is_empty());
        assert_eq!(old.nav_width, Some(240));

        // More conversations than are kept: the most recent fifty stay, and
        // they are the first ones the surface sent.
        let many: Vec<super::SidePanel> = (0..super::REMEMBERED_PANELS + 20)
            .map(|n| super::SidePanel {
                id: format!("s-{n}"),
                tabs: vec!["changes".into()],
                front: Some("changes".into()),
                open: true,
            })
            .collect();
        let kept = super::UiState {
            side_panels: many,
            ..super::UiState::default()
        }
        .bounded();
        assert_eq!(kept.side_panels.len(), super::REMEMBERED_PANELS);
        assert_eq!(kept.side_panels[0].id, "s-0");
        assert_eq!(kept.side_panels.last().unwrap().id, "s-49");

        // A tab of a later version, and a panel with fields this one never
        // heard of, are kept as they came rather than refused.
        let later: super::UiState = serde_json::from_str(
            r#"{"sidePanels": [{"id": "s-1", "tabs": ["terminal"], "front": "terminal",
                "open": true, "pinned": true}]}"#,
        )
        .expect("parses");
        assert_eq!(later.side_panels[0].tabs, ["terminal"]);
    }

    use super::*;

    const MONITOR: (i32, i32, u32, u32) = (0, 0, 1920, 1080);

    // Scenario: Ventana restaurada con regla de visibilidad
    #[test]
    fn a_geometry_outside_every_monitor_is_refused() {
        let inside = WindowState {
            x: 100,
            y: 80,
            width: 1200,
            height: 800,
            maximized: false,
        };
        assert!(geometry_is_visible(&[MONITOR], &inside));

        // The second monitor is gone: the remembered position is stranded.
        let stranded = WindowState { x: 2600, ..inside };
        assert!(!geometry_is_visible(&[MONITOR], &stranded));
        // With that monitor attached again it is usable once more.
        assert!(geometry_is_visible(
            &[MONITOR, (1920, 0, 1920, 1080)],
            &stranded
        ));

        // Negative coordinates (a monitor left of the primary) are honored.
        let left = WindowState { x: -1800, ..inside };
        assert!(!geometry_is_visible(&[MONITOR], &left));
        assert!(geometry_is_visible(&[(-1920, 0, 1920, 1080)], &left));
    }

    #[test]
    fn defaults_survive_a_missing_or_corrupt_file() {
        let state: UiState = serde_json::from_str("{}").expect("empty object");
        assert!(state.theme.is_none());
        assert!(state.window.is_none());
        assert!(state.editor_recents.is_empty());
        assert!(!state.nav_collapsed);
        assert!(state.nav_split.is_none());
        // A partial file keeps the fields it does carry.
        let partial: UiState =
            serde_json::from_str(r#"{"theme":"dark","lastView":"fleet"}"#).expect("partial");
        assert_eq!(partial.theme.as_deref(), Some("dark"));
        assert_eq!(partial.last_view.as_deref(), Some("fleet"));
    }
}
