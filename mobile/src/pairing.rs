// SPDX-License-Identifier: Apache-2.0

use serde::Serialize;
use tauri::{AppHandle, Runtime, State, ipc::Channel};

use crate::host::Host;

#[cfg(target_os = "android")]
use {
    crate::{
        account::LinkedHost,
        dial::SshDialer,
        host::{self, Staged},
        ssh::{self, Destination, HostKeys},
        store::KnownHosts,
    },
    meltemi_remote::pairing::{HANDSHAKE, Invitation},
    russh::keys::{PublicKey, PublicKeyBase64},
    tauri::Manager,
    tauri_plugin_meltemi_qr_scanner::Scanner,
    tokio::sync::oneshot,
};

#[derive(Serialize)]
#[serde(tag = "stage", rename_all = "camelCase")]
pub enum Progress {
    #[cfg(target_os = "android")]
    Code { destination: String, code: String },
    #[cfg(target_os = "android")]
    HostChanged { destination: String },
}

#[tauri::command]
pub async fn companion_scan_pairing<R: Runtime>(
    app: AppHandle<R>,
    host: State<'_, Host>,
    prompt: String,
    progress: Channel<Progress>,
) -> Result<Option<String>, String> {
    #[cfg(not(target_os = "android"))]
    {
        let _ = (app, host, prompt, progress);
        Err("Camera unavailable.".into())
    }
    #[cfg(target_os = "android")]
    {
        let scan = app.state::<Scanner<R>>().scan(&prompt).await?;
        let Some(text) = scan.text else {
            return Ok(None);
        };
        let mut cancelled = host.start_qr()?;
        let mut invite = Invitation::decode(&text)?;
        let host_key = PublicKey::from_openssh(&format!("ssh-ed25519 {}", invite.host_key))
            .map_err(|_| "Invalid host key in the QR.")?;
        invite.host_key = host_key.public_key_base64();
        let destination = format!("meltemi@{}", invite.address);
        let parsed = Destination::parse(&destination)?;
        let dir = host::data_dir(&app)?;
        let known = KnownHosts::open(&dir)?;
        let saved = LinkedHost::load(&dir)?;
        let pin_changed = saved.as_ref().is_some_and(|old| {
            Destination::parse(&old.destination).is_ok_and(|old| old.host == parsed.host)
                && old.pinned != invite.host_key
        });
        if pin_changed
            || known
                .remembered(&parsed.host)
                .is_some_and(|old| old != invite.host_key)
        {
            progress
                .send(Progress::HostChanged { destination })
                .map_err(|_| "Pairing screen closed.")?;
            return Ok(None);
        }
        let pinned = invite.host_key.clone();
        let key = host::app_key(&app)?.private();
        let request = ssh::request_pairing(invite, key.clone(), scan.device, |code| {
            progress
                .send(Progress::Code {
                    destination: destination.clone(),
                    code,
                })
                .map_err(|_| "Pairing screen closed.".into())
        });
        tokio::select! {
            biased;
            _ = &mut cancelled => return Ok(None),
            result = request => result?,
        }
        let dialer = SshDialer::new(parsed, key, Box::new(known)).with_link(pinned.clone(), None);
        let (ready, verified) = oneshot::channel();
        let generation = host::start_bridge(
            app,
            &host,
            dialer,
            Some(Staged {
                dir,
                link: LinkedHost {
                    destination: destination.clone(),
                    pinned,
                    current: true,
                },
                ready,
            }),
        );
        let result = tokio::select! {
            biased;
            _ = &mut cancelled => Ok(None),
            result = tokio::time::timeout(HANDSHAKE, verified) => match result {
                Ok(Ok(result)) => result.map(|()| Some(destination)),
                _ => Err("Approved, but the IDE's daemon did not respond. Check the IDE and create a new QR.".into()),
            },
        };
        if !matches!(result, Ok(Some(_))) {
            host.stop_generation(generation);
        }
        result
    }
}

#[tauri::command]
pub fn companion_cancel_pairing(host: State<'_, Host>) {
    host.cancel_qr();
}
