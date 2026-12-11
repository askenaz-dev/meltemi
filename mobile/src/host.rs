// SPDX-License-Identifier: Apache-2.0

//! The companion's host (companero-que-conecta D4): what the webview may
//! invoke, and the actor's life — which is the app's time in front.
//!
//! The webview's door to the daemon is the desktop's door, `daemon_request`
//! and `daemon_notify` with the same names and the same events back, so
//! `daemon.ts` and every store above it run here unchanged. What is the
//! companion's own is the pairing: the key to authorise, the destination to
//! dial, and connect/disconnect, which the surface ties to visibility. Nothing
//! here holds a socket while the app is in the background, because nothing
//! here holds an actor then.

use std::path::PathBuf;
use std::sync::Mutex;

use serde_json::{Value, json};
use tauri::{AppHandle, Emitter, Manager, Runtime, State};
use tokio::sync::{mpsc, oneshot};

use meltemi_client::bridge::{BridgeCommand, BridgeError, BridgeEvent, bridge_actor};
use tauri_plugin_meltemi_vault::Vault;

use crate::dial::SshDialer;
use crate::keys::AppKey;
use crate::ssh::Destination;
use crate::store::{KnownHosts, Remembered};
use crate::vault::Sealed;

/// The name this surface gives the daemon in `initialize`.
pub const CLIENT: &str = "meltemi-mobile";

/// What the surface is told when it asks the daemon something with no actor.
const NO_TUNNEL: &str = "no tunnel: the companion is not connected";

/// The running actor's command sender, while the app is in front.
#[derive(Default)]
pub struct Host {
    actor: Mutex<ActiveBridge>,
}

#[derive(Default)]
struct ActiveBridge {
    generation: u64,
    sender: Option<mpsc::UnboundedSender<BridgeCommand>>,
}

impl Host {
    fn active(&self) -> std::sync::MutexGuard<'_, ActiveBridge> {
        self.actor
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// Replacing the sender ends the old actor. Its queued events must not be
    /// published to the new connection, even when both actors use one host.
    fn replace(&self, sender: Option<mpsc::UnboundedSender<BridgeCommand>>) -> u64 {
        let mut active = self.active();
        active.generation += 1;
        active.sender = sender;
        active.generation
    }
}

/// Where the companion keeps its files, made on first use.
pub(crate) fn data_dir<R: Runtime>(app: &AppHandle<R>) -> Result<PathBuf, String> {
    let dir = app
        .path()
        .app_data_dir()
        .map_err(|e| format!("no data directory for the app: {e}"))?;
    std::fs::create_dir_all(&dir).map_err(|e| format!("could not make {}: {e}", dir.display()))?;
    Ok(dir)
}

/// This app's key, through the keystore: made once, opened every time after.
fn app_key<R: Runtime>(app: &AppHandle<R>) -> Result<AppKey, String> {
    let dir = data_dir(app)?;
    let sealer = app.state::<Vault<R>>();
    let mut vault = Sealed::open(&dir, &*sealer)?;
    AppKey::load_or_create(&mut vault)
}

/// Generic RPC passthrough for the webview: the same door the desktop has.
#[tauri::command]
pub async fn daemon_request(
    host: State<'_, Host>,
    method: String,
    params: Option<Value>,
) -> Result<Value, BridgeError> {
    let (reply, response) = oneshot::channel();
    let generation = {
        let active = host.active();
        let sender = active
            .sender
            .as_ref()
            .ok_or_else(|| BridgeError::unreachable(NO_TUNNEL))?;
        sender
            .send(BridgeCommand::Request {
                method,
                params: params.unwrap_or_else(|| json!({})),
                reply,
            })
            .map_err(|_| BridgeError::unreachable("bridge stopped"))?;
        active.generation
    };
    let result = response
        .await
        .map_err(|_| BridgeError::unreachable("bridge stopped"))?;
    if host.active().generation != generation {
        return Err(BridgeError::unreachable("the companion connection changed"));
    }
    result
}

/// Fire-and-forget notification passthrough (e.g. `session/cancel`).
#[tauri::command]
pub fn daemon_notify(
    host: State<'_, Host>,
    method: String,
    params: Option<Value>,
) -> Result<(), BridgeError> {
    let active = host.active();
    let sender = active
        .sender
        .as_ref()
        .ok_or_else(|| BridgeError::unreachable(NO_TUNNEL))?;
    sender
        .send(BridgeCommand::Notify {
            method,
            params: params.unwrap_or_else(|| json!({})),
        })
        .map_err(|_| BridgeError::unreachable("bridge stopped"))
}

/// The line to add to `authorized_keys`: the only half of the key that leaves.
#[tauri::command]
pub fn companion_key<R: Runtime>(app: AppHandle<R>) -> Result<String, String> {
    Ok(app_key(&app)?.authorized_line())
}

/// The destination remembered from the last connection, if any.
#[tauri::command]
pub fn companion_destination<R: Runtime>(app: AppHandle<R>) -> Result<Option<String>, String> {
    Ok(Remembered::in_dir(&data_dir(&app)?).read())
}

/// Approves the host key that the desktop supplied out-of-band, before dialling.
#[tauri::command]
pub fn companion_pair<R: Runtime>(
    app: AppHandle<R>,
    host: State<'_, Host>,
    invitation: String,
) -> Result<String, String> {
    let text = invitation
        .trim()
        .strip_prefix("meltemi-lan:1:")
        .ok_or("This is not a Meltemi LAN invitation.")?;
    let (address, pinned) = text.rsplit_once(':').ok_or("Missing host key.")?;
    let address: std::net::SocketAddrV4 = address.parse().map_err(|_| "Invalid LAN address.")?;
    if !address.ip().is_private() || address.port() == 0 || pinned.len() > 128 {
        return Err("Invalid private LAN address or host key.".into());
    }
    let key = russh::keys::PublicKey::from_openssh(&format!("ssh-ed25519 {pinned}"))
        .map_err(|_| "Invalid host key.")?;
    let pinned = russh::keys::PublicKeyBase64::public_key_base64(&key);
    let dir = data_dir(&app)?;
    let destination = format!("meltemi@{address}");
    crate::account::remember_link(&dir, &destination, &pinned)?;
    companion_connect(app, host, destination.clone())?;
    Ok(destination)
}

/// Dials `destination`, and keeps dialling it until told to stop — or refused.
///
/// Parsed before anything else: a destination that does not read as
/// `user@host[:port]` is refused here, with the shape it wanted, and is never
/// remembered. Connecting while connected replaces the actor.
#[tauri::command]
pub fn companion_connect<R: Runtime>(
    app: AppHandle<R>,
    host: State<'_, Host>,
    destination: String,
) -> Result<(), String> {
    let parsed = Destination::parse(&destination)?;
    let dir = data_dir(&app)?;
    let key = app_key(&app)?;
    let hosts = KnownHosts::open(&dir)?;
    Remembered::in_dir(&dir).write(&destination)?;

    let mut dialer = SshDialer::new(parsed, key.private(), Box::new(hosts));
    if let Some(pinned) = crate::account::linked_pin(&dir, destination.trim())? {
        let grant = crate::account::grant(&app, &dir).ok().flatten();
        dialer = dialer.with_link(pinned, grant);
    }
    let (command_tx, command_rx) = mpsc::unbounded_channel();
    let (event_tx, mut events) = mpsc::unbounded_channel();
    let generation = host.replace(Some(command_tx));
    // No notice emitter: a phone has no command of the user's to run, and the
    // notice that brings them back comes from their own infrastructure (D2).
    tauri::async_runtime::spawn(bridge_actor(dialer, command_rx, event_tx, None, CLIENT));
    let surface = app.clone();
    tauri::async_runtime::spawn(async move {
        while let Some(event) = events.recv().await {
            let host = surface.state::<Host>();
            let active = host.active();
            if active.generation != generation {
                break;
            }
            forward(&surface, event);
        }
    });
    Ok(())
}

/// Ends the actor. The surface calls this when it leaves the front: suspended
/// is not connected, and nothing holds the socket in the background.
#[tauri::command]
pub fn companion_disconnect(host: State<'_, Host>) {
    host.replace(None);
}

/// Forgets the key of the host in `destination`, which is what a reinstalled
/// machine needs — and the only way past a changed host key, because the
/// actor never offers one. Takes the destination as typed so the host is
/// named by the same parse that dialled it, and not by a second one in the
/// surface.
#[tauri::command]
pub fn companion_forget_host<R: Runtime>(
    app: AppHandle<R>,
    destination: String,
) -> Result<bool, String> {
    let parsed = Destination::parse(&destination)?;
    let dir = data_dir(&app)?;
    crate::account::forget_link(&dir)?;
    KnownHosts::open(&dir)?.forget(&parsed.host)
}

/// Forgets the destination and ends the actor.
#[tauri::command]
pub fn companion_forget_destination<R: Runtime>(
    app: AppHandle<R>,
    host: State<'_, Host>,
) -> Result<(), String> {
    host.replace(None);
    let dir = data_dir(&app)?;
    crate::account::forget_link(&dir)?;
    Remembered::in_dir(&dir).clear()
}

/// The actor's events, as the webview expects them: the desktop's two names.
fn forward<R: Runtime>(app: &AppHandle<R>, event: BridgeEvent) {
    match event {
        BridgeEvent::State(state) => {
            let _ = app.emit("daemon:state", &state);
        }
        BridgeEvent::Incoming { method, params } => {
            let _ = app.emit(
                "daemon:incoming",
                &json!({ "method": method, "params": params }),
            );
        }
    }
}
