// SPDX-License-Identifier: Apache-2.0

use std::sync::Arc;

use meltemi_remote::{Grant, Login};
use tauri::State;
use tokio::sync::Mutex;

#[derive(Default)]
pub struct DesktopAccount {
    pending: Mutex<Option<Login>>,
    active: Mutex<Option<Arc<Grant>>>,
}

impl DesktopAccount {
    pub(crate) async fn grant(&self) -> Option<Arc<Grant>> {
        self.active
            .lock()
            .await
            .as_ref()
            .filter(|grant| !grant.expired())
            .cloned()
    }
}

#[tauri::command]
pub async fn desktop_account_start(
    state: State<'_, DesktopAccount>,
    lang: String,
) -> Result<String, String> {
    let mut pending = state.pending.lock().await;
    let login = Login::begin("Meltemi IDE", &lang).await?;
    crate::fsops::open_official_page(login.verification_uri().into())
        .map_err(|error| error.message)?;
    let code = login.prompt().code.to_owned();
    *pending = Some(login);
    Ok(code)
}

#[tauri::command]
pub async fn desktop_account_finish(state: State<'_, DesktopAccount>) -> Result<bool, String> {
    let mut pending = state.pending.lock().await;
    let login = pending.as_ref().ok_or("Start sign-in in the app first.")?;
    let Some(grant) = login.exchange().await? else {
        return Ok(false);
    };
    *state.active.lock().await = Some(Arc::new(grant));
    *pending = None;
    Ok(true)
}

#[tauri::command]
pub async fn desktop_account_status(
    state: State<'_, DesktopAccount>,
) -> Result<Option<bool>, String> {
    if !meltemi_remote::available() {
        return Ok(None);
    }
    Ok(Some(state.grant().await.is_some()))
}

#[tauri::command]
pub async fn desktop_account_logout(state: State<'_, DesktopAccount>) -> Result<(), String> {
    let mut active = state.active.lock().await;
    if let Some(grant) = active.as_ref().filter(|grant| !grant.expired()) {
        meltemi_remote::sign_out(grant).await?;
    }
    *active = None;
    Ok(())
}
