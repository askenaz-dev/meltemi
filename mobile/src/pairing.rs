// SPDX-License-Identifier: Apache-2.0

use serde::Serialize;
use tauri::{AppHandle, Runtime, State, ipc::Channel};

use crate::host::Host;

#[cfg(any(target_os = "android", test))]
use crate::{account::LinkedHost, ssh::Destination};

#[cfg(target_os = "android")]
use {
    crate::{
        dial::SshDialer,
        host::{self, Staged},
        ssh::{self, HostKeys},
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
        if pin_changed(
            saved.as_ref(),
            known.remembered(&parsed.host).as_deref(),
            &parsed,
            &invite.host_key,
        ) {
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

#[cfg(any(target_os = "android", test))]
fn pin_changed(
    saved: Option<&LinkedHost>,
    known: Option<&str>,
    target: &Destination,
    offered: &str,
) -> bool {
    let same_host = saved.filter(|old| {
        Destination::parse(&old.destination).is_ok_and(|old| old.host == target.host)
    });
    same_host.is_some_and(|old| old.pinned != offered) || known.is_some_and(|old| old != offered)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_qr_cannot_replace_a_known_host_key_even_if_the_port_changes() {
        let saved = LinkedHost {
            destination: "meltemi@192.168.10.2:6768".into(),
            pinned: "saved-ed25519".into(),
            current: true,
        };
        let changed_port = Destination::parse("meltemi@192.168.10.2:37669").unwrap();
        let other_host = Destination::parse("meltemi@192.168.10.3:6768").unwrap();
        assert!(pin_changed(
            Some(&saved),
            None,
            &changed_port,
            "different-ed25519"
        ));
        assert!(!pin_changed(
            Some(&saved),
            None,
            &changed_port,
            &saved.pinned
        ));
        assert!(pin_changed(
            None,
            Some("known-ed25519"),
            &changed_port,
            "different-ed25519"
        ));
        assert!(!pin_changed(
            Some(&saved),
            None,
            &other_host,
            "different-ed25519"
        ));
    }
}
