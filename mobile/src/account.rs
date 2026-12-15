// SPDX-License-Identifier: Apache-2.0

use std::path::Path;

use meltemi_remote::{Grant, Login};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager, Runtime, State};
use tauri_plugin_meltemi_vault::{Sealer, Vault};
use tokio::sync::Mutex;

use crate::host::data_dir;
use crate::store::write_whole;

const LINK: &str = "lan-link.json";
const CREDENTIAL: &str = "identity.sealed";

#[derive(Default)]
pub struct Account(Mutex<Option<Login>>);

#[derive(Serialize, Deserialize)]
struct LinkedHost {
    destination: String,
    pinned: String,
}

pub fn remember_link(dir: &Path, destination: &str, pinned: &str) -> Result<(), String> {
    let link = LinkedHost {
        destination: destination.into(),
        pinned: pinned.into(),
    };
    let bytes = serde_json::to_vec(&link).map_err(|error| error.to_string())?;
    write_whole(&dir.join(LINK), &bytes)
}

fn remove(path: &Path) -> Result<(), String> {
    match std::fs::remove_file(path) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(error.to_string()),
    }
}

pub fn forget_link(dir: &Path) -> Result<(), String> {
    remove(&dir.join(LINK))
}

pub(crate) fn grant<R: Runtime>(app: &AppHandle<R>, dir: &Path) -> Result<Option<Grant>, String> {
    if !meltemi_remote::available() {
        return Ok(None);
    }
    let bytes = match std::fs::read(dir.join(CREDENTIAL)) {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error.to_string()),
    };
    let clear = app.state::<Vault<R>>().open(&bytes)?;
    let grant: Grant = serde_json::from_slice(&clear).map_err(|error| error.to_string())?;
    Ok((!grant.expired()).then_some(grant))
}

pub fn linked_pin(dir: &Path, destination: &str) -> Result<Option<String>, String> {
    let bytes = match std::fs::read(dir.join(LINK)) {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error.to_string()),
    };
    let link: LinkedHost = serde_json::from_slice(&bytes).map_err(|error| error.to_string())?;
    Ok((link.destination == destination).then_some(link.pinned))
}

#[tauri::command]
pub async fn mobile_account_start<R: Runtime>(
    app: AppHandle<R>,
    state: State<'_, Account>,
    lang: String,
) -> Result<String, String> {
    let mut pending = state.0.lock().await;
    let login = Login::begin("Meltemi Android", &lang).await?;
    app.state::<Vault<R>>().browser(login.verification_uri())?;
    let code = login.prompt().code.to_owned();
    *pending = Some(login);
    Ok(code)
}

#[tauri::command]
pub async fn mobile_account_finish<R: Runtime>(
    app: AppHandle<R>,
    state: State<'_, Account>,
) -> Result<bool, String> {
    let mut pending = state.0.lock().await;
    let login = pending.as_ref().ok_or("Start sign-in in the app first.")?;
    let Some(grant) = login.exchange().await? else {
        return Ok(false);
    };
    let bytes = serde_json::to_vec(&grant).map_err(|error| error.to_string())?;
    let sealed = app.state::<Vault<R>>().seal(&bytes)?;
    write_whole(&data_dir(&app)?.join(CREDENTIAL), &sealed)?;
    *pending = None;
    Ok(true)
}

#[tauri::command]
pub fn mobile_account_status<R: Runtime>(app: AppHandle<R>) -> Result<Option<bool>, String> {
    if !meltemi_remote::available() {
        return Ok(None);
    }
    Ok(Some(grant(&app, &data_dir(&app)?)?.is_some()))
}

#[tauri::command]
pub async fn mobile_account_logout<R: Runtime>(
    app: AppHandle<R>,
    state: State<'_, Account>,
) -> Result<(), String> {
    let mut pending = state.0.lock().await;
    let dir = data_dir(&app)?;
    if let Some(grant) = grant(&app, &dir)? {
        meltemi_remote::sign_out(&grant).await?;
    }
    *pending = None;
    remove(&dir.join(CREDENTIAL))
}
