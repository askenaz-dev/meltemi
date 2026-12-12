// SPDX-License-Identifier: Apache-2.0

//! The desktop's side of the updater (actualizar-desde-el-cliente design D9).
//!
//! The webview never touches the network: it asks these commands, and they
//! ask `meltemi_client::updates`, which asks the system's `curl`. The automatic
//! check runs at most once a day, and only while both the Settings switch and
//! `config.toml` allow it; a check the user asks for always runs.

use meltemi_client::updates::apply::{PreparedInstaller, prepare_installer};
use meltemi_client::updates::{
    ApplyError, Memory, Outcome, Piece, Report, Row, Surface, apply_now, check_now, prefs,
    remembered,
};
use serde::Serialize;
use std::sync::Mutex;

static STAGED: Mutex<Option<PreparedInstaller>> = Mutex::new(None);

fn exit_candidate() -> Option<Row> {
    let state = UiState::load();
    if !state.update_on_exit
        || state.updates_enabled == Some(false)
        || prefs::config_turns_off(&meltemi_client::paths::config_dir())
    {
        return None;
    }
    let data = meltemi_client::paths::data_dir();
    view(remembered(Surface::Desktop, &data))
        .notice
        .into_iter()
        .find(|row| row.piece == Piece::Desktop && row.is_offered())
}

/// Hold a verified download on the host until the surface checks activity again.
#[tauri::command]
pub async fn updates_prepare_exit() -> Result<bool, String> {
    tauri::async_runtime::spawn_blocking(|| {
        let mut slot = STAGED.try_lock().map_err(|_| "update in progress")?;
        if slot.is_some() {
            return Ok(false);
        }
        let Some(row) = exit_candidate() else {
            return Ok(false);
        };
        let file = prepare_installer(&row, &meltemi_client::paths::data_dir())
            .map_err(|e| e.to_string())?;
        *slot = Some(file);
        Ok(true)
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Consume or discard the prepared installer. No path, URL or version comes from JS.
#[tauri::command]
pub async fn updates_finish_exit(idle: bool) -> Result<bool, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let mut slot = STAGED.try_lock().map_err(|_| "update in progress")?;
        let Some(file) = slot.take() else {
            return Ok(false);
        };
        if !idle {
            return Ok(false);
        }
        let Some(row) = exit_candidate() else {
            return Ok(false);
        };
        file.open(&row).map_err(|e| e.to_string())?;
        Ok(true)
    })
    .await
    .map_err(|e| e.to_string())?
}

use crate::bridge::BridgeError;
use crate::uistate::UiState;

/// What the surface draws: the report, the rows the notice names and whether
/// the automatic check may run.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdatesView {
    report: Report,
    /// Offered and not dismissed at this version: what the notice shows.
    notice: Vec<Row>,
    /// The Settings switch (absent in the stored state means on).
    switch_on: bool,
    /// `config.toml` turns the automatic check off, whatever the switch says.
    config_off: bool,
}

fn view(report: Report) -> UpdatesView {
    let memory = Memory::load(&meltemi_client::paths::data_dir());
    let notice = report.notice(&memory).into_iter().cloned().collect();
    UpdatesView {
        report,
        notice,
        switch_on: UiState::load().updates_enabled != Some(false),
        config_off: prefs::config_turns_off(&meltemi_client::paths::config_dir()),
    }
}

/// The remembered report, with no request: what Settings shows on opening.
#[tauri::command]
pub async fn updates_state() -> Result<UpdatesView, BridgeError> {
    tauri::async_runtime::spawn_blocking(|| {
        view(remembered(
            Surface::Desktop,
            &meltemi_client::paths::data_dir(),
        ))
    })
    .await
    .map_err(|error| BridgeError::unreachable(error.to_string()))
}

/// Checks. `force` is the user's "Check now" and always asks; otherwise this is
/// the automatic check at opening, which asks only when it is on and the last
/// answer is more than a day old, and else answers from memory (update-channel,
/// "Una consulta reciente no se repite", "Apagada no se consulta sola").
#[tauri::command]
pub async fn updates_check(force: bool) -> Result<UpdatesView, BridgeError> {
    tauri::async_runtime::spawn_blocking(move || {
        let data = meltemi_client::paths::data_dir();
        let allowed = UiState::load().updates_enabled != Some(false)
            && !prefs::config_turns_off(&meltemi_client::paths::config_dir());
        let report = if force || (allowed && Memory::load(&data).due(prefs::now())) {
            check_now(Surface::Desktop, &data)
        } else {
            remembered(Surface::Desktop, &data)
        };
        view(report)
    })
    .await
    .map_err(|error| BridgeError::unreachable(error.to_string()))
}

/// What applying answered.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ApplyView {
    #[serde(skip_serializing_if = "Option::is_none")]
    outcome: Option<Outcome>,
    /// Live sessions that would end: ask the person, then call again with
    /// `confirm_sessions`.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    sessions: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    error: Option<String>,
}

/// Applies one piece. The row is read again here, from what is installed now
/// and the remembered answer, never from what the webview sent: the surface
/// names a piece, the host decides what that means.
#[tauri::command]
pub async fn updates_apply(
    piece: String,
    confirm_sessions: bool,
) -> Result<ApplyView, BridgeError> {
    tauri::async_runtime::spawn_blocking(move || {
        let data = meltemi_client::paths::data_dir();
        let Some(_guard) = STAGED.try_lock().ok().filter(|slot| slot.is_none()) else {
            return ApplyView {
                outcome: None,
                sessions: Vec::new(),
                error: Some("update already in progress".into()),
            };
        };
        let Some(piece) = Piece::from_id(&piece) else {
            return ApplyView {
                outcome: None,
                sessions: Vec::new(),
                error: Some(format!("no such piece: {piece}")),
            };
        };
        let report = remembered(Surface::Desktop, &data);
        let Some(row) = report.rows.into_iter().find(|row| row.piece == piece) else {
            return ApplyView {
                outcome: None,
                sessions: Vec::new(),
                error: Some("that piece is not installed here".into()),
            };
        };
        match apply_now(&row, &data, confirm_sessions) {
            Ok(outcome) => ApplyView {
                outcome: Some(outcome),
                sessions: Vec::new(),
                error: None,
            },
            Err(ApplyError::SessionsAlive(sessions)) => ApplyView {
                outcome: None,
                sessions,
                error: None,
            },
            Err(error) => ApplyView {
                outcome: None,
                sessions: Vec::new(),
                error: Some(error.to_string()),
            },
        }
    })
    .await
    .map_err(|error| BridgeError::unreachable(error.to_string()))
}

/// "Not now": the versions the notice named are not named again.
#[tauri::command]
pub async fn updates_dismiss() -> Result<(), BridgeError> {
    tauri::async_runtime::spawn_blocking(|| {
        let data = meltemi_client::paths::data_dir();
        let report = remembered(Surface::Desktop, &data);
        let mut memory = Memory::load(&data);
        for row in report.notice(&memory.clone()) {
            if let Some(key) = row.key()
                && !memory.dismissed(&key)
            {
                memory.dismissed.push(key);
            }
        }
        memory.save(&data);
    })
    .await
    .map_err(|error| BridgeError::unreachable(error.to_string()))
}

/// The pages a release-notes link may open: the project's own releases, and
/// nothing a webview could be talked into.
const NOTES_PREFIXES: [&str; 2] = [
    "https://github.com/askenaz-dev/meltemi/releases/",
    "https://github.com/askenaz-dev/meltemi-diagrams/releases/",
];

/// Whether `url` is a release page this command may open.
#[must_use]
pub fn is_release_page(url: &str) -> bool {
    NOTES_PREFIXES.iter().any(|prefix| url.starts_with(prefix))
        && !url
            .chars()
            .any(|c| c.is_whitespace() || c == '"' || c == '\'' || c == '`' || c == '^' || c == '&')
}

/// Opens a release's notes in the user's browser, with the system's opener.
#[tauri::command]
pub fn open_release_notes(url: String) -> Result<(), BridgeError> {
    if !is_release_page(&url) {
        return Err(BridgeError::unreachable(format!(
            "not a release page: {url}"
        )));
    }
    let mut command = if cfg!(windows) {
        let mut c = std::process::Command::new("explorer.exe");
        c.arg(&url);
        c
    } else if cfg!(target_os = "macos") {
        let mut c = std::process::Command::new("open");
        c.arg(&url);
        c
    } else {
        let mut c = std::process::Command::new("xdg-open");
        c.arg(&url);
        c
    };
    command
        .spawn()
        .map(drop)
        .map_err(|error| BridgeError::unreachable(error.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_projects_release_pages_open() {
        assert!(is_release_page(
            "https://github.com/askenaz-dev/meltemi/releases/tag/v0.2.38"
        ));
        assert!(is_release_page(
            "https://github.com/askenaz-dev/meltemi-diagrams/releases/tag/v1.11.50"
        ));
        for url in [
            "https://github.com/askenaz-dev/meltemi",
            "https://evil.example/askenaz-dev/meltemi/releases/",
            "http://github.com/askenaz-dev/meltemi/releases/tag/v1",
            "https://github.com/askenaz-dev/meltemi/releases/tag/v1 & calc",
            "file:///C:/Windows/System32/calc.exe",
        ] {
            assert!(!is_release_page(url), "{url}");
        }
    }
}
