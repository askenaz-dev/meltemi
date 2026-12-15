// SPDX-License-Identifier: Apache-2.0

//! The desktop's opt-in SSH endpoint for paired phones. Its only channel is
//! the local daemon bridge. It never starts a shell or forwards arbitrary ports.

use std::net::{Ipv4Addr, SocketAddrV4};
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use russh::keys::{Algorithm, PrivateKey, PublicKey, PublicKeyBase64};
use russh::server::{self, Auth, ChannelOpenHandle, Handler, Msg, Session, VerifiedPublicKey};
use russh::{Channel, ChannelId, Disconnect, MethodKind, MethodSet};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager, State};
use tokio::net::TcpListener;
use tokio::sync::{Mutex, watch};
use tokio::task::JoinSet;

use meltemi_client::transport::connect;

const BRIDGE: &[u8] = b"meltemi bridge";
const MAX_CONNECTIONS: usize = 16;

#[derive(Serialize, Deserialize)]
struct Pairing {
    device: String,
    public_key: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LanStatus {
    address: Option<SocketAddrV4>,
    device: Option<String>,
    invitation: Option<String>,
    relay: bool,
}

struct Listener {
    address: SocketAddrV4,
    task: tauri::async_runtime::JoinHandle<()>,
    stop: watch::Sender<bool>,
    relay: Option<Relay>,
}

struct Relay {
    id: String,
    grant: Arc<meltemi_remote::Grant>,
    task: tokio::task::JoinHandle<()>,
}

impl Drop for Relay {
    fn drop(&mut self) {
        self.task.abort();
    }
}

impl Drop for Listener {
    fn drop(&mut self) {
        let _ = self.stop.send(true);
        // The accept loop joins sessions before exiting.
    }
}

#[derive(Default)]
pub struct LanLink(Mutex<Option<Listener>>);

fn folder(app: &AppHandle) -> Result<std::path::PathBuf, String> {
    let path = app
        .path()
        .app_local_data_dir()
        .map_err(|e| e.to_string())?
        .join("lan");
    std::fs::create_dir_all(&path).map_err(|e| e.to_string())?;
    Ok(path)
}

fn key_from(dir: &Path) -> Result<PrivateKey, String> {
    let path = dir.join("host-key");
    match std::fs::read_to_string(&path) {
        Ok(saved) => PrivateKey::from_openssh(saved.as_str()).map_err(|e| e.to_string()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            let mut rng =
                russh::keys::ssh_key::rand_core::UnwrapErr(russh::keys::ssh_key::getrandom::SysRng);
            let key =
                PrivateKey::random(&mut rng, Algorithm::Ed25519).map_err(|e| e.to_string())?;
            let openssh = key
                .to_openssh(russh::keys::ssh_key::LineEnding::LF)
                .map_err(|e| e.to_string())?;
            let mut file = tempfile::NamedTempFile::new_in(dir).map_err(|e| e.to_string())?;
            std::io::Write::write_all(file.as_file_mut(), openssh.as_bytes())
                .map_err(|e| e.to_string())?;
            file.as_file().sync_all().map_err(|e| e.to_string())?;
            file.persist_noclobber(&path).map_err(|e| e.to_string())?;
            Ok(key)
        }
        Err(error) => Err(error.to_string()),
    }
}

fn saved_pairing(dir: &Path) -> Result<Option<Pairing>, String> {
    match std::fs::read(dir.join("phone.json")) {
        Ok(bytes) => serde_json::from_slice(&bytes)
            .map(Some)
            .map_err(|e| e.to_string()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error.to_string()),
    }
}

fn save_pairing(dir: &Path, pairing: &Pairing) -> Result<(), String> {
    let mut file = tempfile::NamedTempFile::new_in(dir).map_err(|e| e.to_string())?;
    serde_json::to_writer(file.as_file_mut(), pairing).map_err(|e| e.to_string())?;
    file.as_file().sync_all().map_err(|e| e.to_string())?;
    file.persist(dir.join("phone.json"))
        .map(|_| ())
        .map_err(|e| e.to_string())
}

fn private_address(raw: &str) -> Result<SocketAddrV4, String> {
    let address: SocketAddrV4 = raw.trim().parse().map_err(|_| {
        "Enter this computer's private IPv4 address and port. Example: 192.168.1.20:6768."
            .to_string()
    })?;
    if !address.ip().is_private() || address.port() == 0 {
        return Err("Choose a private IPv4 interface on your LAN and a nonzero port.".into());
    }
    Ok(address)
}

fn status(
    active: Option<&Listener>,
    pairing: Option<Pairing>,
    dir: &Path,
) -> Result<LanStatus, String> {
    let address = active
        .filter(|listener| !listener.task.inner().is_finished())
        .map(|listener| listener.address);
    let invitation = address
        .map(|address| {
            key_from(dir).map(|key| {
                format!(
                    "meltemi-lan:1:{address}:{}",
                    key.public_key().public_key_base64()
                )
            })
        })
        .transpose()?;
    Ok(LanStatus {
        address,
        invitation,
        relay: active
            .and_then(|listener| listener.relay.as_ref())
            .is_some_and(|relay| !relay.task.is_finished()),
        device: pairing.map(|phone| phone.device),
    })
}

#[tauri::command]
pub async fn lan_status(app: AppHandle, link: State<'_, LanLink>) -> Result<LanStatus, String> {
    let dir = folder(&app)?;
    let active = link.0.lock().await;
    status(active.as_ref(), saved_pairing(&dir)?, &dir)
}

#[tauri::command]
pub async fn lan_start(
    app: AppHandle,
    link: State<'_, LanLink>,
    address: String,
    device: String,
    public_key: String,
) -> Result<LanStatus, String> {
    let address = private_address(&address)?;
    let mut active = link.0.lock().await;
    if active.is_some() {
        return Err("Stop the existing LAN connection before changing its configuration.".into());
    }
    let dir = folder(&app)?;
    let device = device.trim();
    let public_key = public_key.trim();
    if device.is_empty()
        || device.chars().count() > 80
        || device.chars().any(char::is_control)
        || public_key.len() > 512
        || public_key.contains(['\r', '\n'])
    {
        return Err("Enter a device name and the public key from the phone.".into());
    }
    let authorized =
        PublicKey::from_openssh(public_key).map_err(|_| "Invalid phone public key.")?;
    if authorized.algorithm() != Algorithm::Ed25519 {
        return Err("The phone's key must be an Ed25519 public key.".into());
    }
    let listener = TcpListener::bind(address)
        .await
        .map_err(|e| e.to_string())?;
    let key = key_from(&dir)?;
    let endpoint = meltemi_client::paths::endpoint();
    if meltemi_client::exec::is_exec(&endpoint) {
        return Err("LAN access can only share the local Meltemi daemon.".into());
    }
    let pairing = Pairing {
        device: device.into(),
        public_key: public_key.into(),
    };
    save_pairing(&dir, &pairing)?;
    let (stop, stop_rx) = watch::channel(false);
    let task = tauri::async_runtime::spawn(serve(listener, key, authorized, endpoint, stop_rx));
    *active = Some(Listener {
        address,
        task,
        stop,
        relay: None,
    });
    status(active.as_ref(), Some(pairing), &dir)
}

#[tauri::command]
pub async fn lan_stop(
    app: AppHandle,
    link: State<'_, LanLink>,
    revoke: bool,
) -> Result<LanStatus, String> {
    let dir = folder(&app)?;
    let mut active = link.0.lock().await;
    let mut disabled = None;
    if let Some(mut listener) = active.take() {
        disabled = listener.relay.take();
        if let Some(relay) = &disabled {
            relay.task.abort();
        }
        let _ = listener.stop.send(true);
        let _ = (&mut listener.task).await;
    }
    if revoke {
        match std::fs::remove_file(dir.join("phone.json")) {
            Ok(()) => {}
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => return Err(error.to_string()),
        }
    }
    if let Some(relay) = disabled {
        meltemi_remote::register(&relay.id, &relay.grant, false).await?;
    }
    status(None, saved_pairing(&dir)?, &dir)
}

#[tauri::command]
pub async fn lan_relay(
    app: AppHandle,
    link: State<'_, LanLink>,
    account: State<'_, crate::identity::DesktopAccount>,
    enabled: bool,
) -> Result<LanStatus, String> {
    let dir = folder(&app)?;
    let mut active = link.0.lock().await;
    let listener = active.as_mut().ok_or("Link a phone on the LAN first.")?;
    if let Some(previous) = listener.relay.take() {
        previous.task.abort();
        if !enabled {
            meltemi_remote::register(&previous.id, &previous.grant, false).await?;
        }
    }
    if enabled {
        let grant = account.grant().await.ok_or("Sign in to Meltemi first.")?;
        let key = key_from(&dir)?;
        let id = meltemi_remote::host_id(&key.public_key().public_key_base64());
        meltemi_remote::register(&id, &grant, true).await?;
        let task = tokio::spawn(relay_loop(id.clone(), grant.clone(), listener.address));
        listener.relay = Some(Relay { id, grant, task });
    }
    status(active.as_ref(), saved_pairing(&dir)?, &dir)
}

async fn relay_loop(id: String, grant: Arc<meltemi_remote::Grant>, address: SocketAddrV4) {
    while !grant.expired() {
        if let Ok(socket) = meltemi_remote::open(&id, &grant, true).await
            && let Ok(stream) = tokio::net::TcpStream::connect(address).await
        {
            let _ = meltemi_remote::pump(socket, stream).await;
        }
        tokio::time::sleep(Duration::from_secs(2)).await;
    }
}

async fn serve(
    listener: TcpListener,
    key: PrivateKey,
    authorized: PublicKey,
    endpoint: String,
    mut stop: watch::Receiver<bool>,
) {
    let mut methods = MethodSet::empty();
    methods.push(MethodKind::PublicKey);
    let config = Arc::new(server::Config {
        methods,
        keys: vec![key],
        inactivity_timeout: Some(Duration::from_secs(45)),
        keepalive_interval: Some(Duration::from_secs(15)),
        keepalive_max: 3,
        ..server::Config::default()
    });
    let mut sessions = JoinSet::new();
    loop {
        tokio::select! {
            _ = stop.changed() => break,
            _ = sessions.join_next(), if !sessions.is_empty() => {}
            accepted = listener.accept(), if sessions.len() < MAX_CONNECTIONS => {
                let Ok((stream, peer)) = accepted else { break };
                if !matches!(peer.ip(), std::net::IpAddr::V4(ip) if ip.is_private() || ip == Ipv4Addr::LOCALHOST) {
                    continue;
                }
                let config = config.clone();
                let mut stop = stop.clone();
                let gate = Phone {
                    authorized: authorized.clone(),
                    endpoint: endpoint.clone(),
                    channel: None,
                    used: false,
                    bridge: None,
                };
                sessions.spawn(async move {
                    let running = tokio::select! {
                        _ = stop.changed() => return,
                        running = server::run_stream(config, stream, gate) => running,
                    };
                    if let Ok(mut running) = running {
                        let handle = running.handle();
                        tokio::select! {
                            _ = &mut running => {}
                            _ = stop.changed() => {
                                let _ = handle.disconnect(Disconnect::ByApplication, "LAN disabled".into(), "".into()).await;
                                let _ = tokio::time::timeout(Duration::from_secs(2), running).await;
                            }
                        }
                    }
                });
            }
        }
    }
    // All tasks observe the same stop flag when explicitly disabled.
    drop(listener);
    while sessions.join_next().await.is_some() {}
}

struct Phone {
    authorized: PublicKey,
    endpoint: String,
    channel: Option<Channel<Msg>>,
    used: bool,
    bridge: Option<tokio::task::JoinHandle<()>>,
}

impl Drop for Phone {
    fn drop(&mut self) {
        if let Some(bridge) = self.bridge.take() {
            bridge.abort();
        }
    }
}

impl Handler for Phone {
    type Error = russh::Error;

    async fn auth_publickey(
        &mut self,
        user: &str,
        key: VerifiedPublicKey<'_>,
    ) -> Result<Auth, Self::Error> {
        Ok(
            if user == "meltemi" && key.public_key.key_data() == self.authorized.key_data() {
                Auth::Accept
            } else {
                Auth::reject()
            },
        )
    }

    async fn channel_open_session(
        &mut self,
        channel: Channel<Msg>,
        reply: ChannelOpenHandle,
        _session: &mut Session,
    ) -> Result<(), Self::Error> {
        if self.used {
            reply
                .reject(russh::ChannelOpenFailure::AdministrativelyProhibited)
                .await;
        } else {
            self.used = true;
            self.channel = Some(channel);
            reply.accept().await;
        }
        Ok(())
    }

    async fn exec_request(
        &mut self,
        id: ChannelId,
        command: &[u8],
        session: &mut Session,
    ) -> Result<(), Self::Error> {
        let Some(channel) = self
            .channel
            .take()
            .filter(|channel| channel.id() == id && command == BRIDGE)
        else {
            session.channel_failure(id)?;
            return Ok(());
        };
        let Ok(mut daemon) = connect(&self.endpoint).await else {
            session.channel_failure(id)?;
            return Ok(());
        };
        session.channel_success(id)?;
        self.bridge = Some(tokio::spawn(async move {
            let mut stream = channel.into_stream();
            let _ = tokio::io::copy_bidirectional(&mut stream, &mut daemon).await;
        }));
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use meltemi_client::rpc::Peer;
    use meltemi_client::transport::Listener as DaemonListener;
    use russh::client;
    use russh::keys::{PrivateKeyWithHashAlg, PublicKeyOrCertificate};
    use tokio::sync::mpsc;

    struct ExpectedHost(PublicKey);

    impl client::Handler for ExpectedHost {
        type Error = russh::Error;

        async fn check_server_key(
            &mut self,
            offered: &PublicKeyOrCertificate,
        ) -> Result<bool, Self::Error> {
            Ok(
                matches!(offered, PublicKeyOrCertificate::PublicKey { key, .. }
                if key.key_data() == self.0.key_data()),
            )
        }
    }

    #[test]
    fn lan_requires_an_explicit_private_interface() {
        for refused in ["0.0.0.0:6768", "8.8.8.8:6768", "192.168.1.2:0", "[::]:6768"] {
            assert!(private_address(refused).is_err(), "{refused}");
        }
        assert!(private_address("192.168.1.2:6768").is_ok());
    }

    #[tokio::test]
    async fn only_the_paired_phone_reaches_the_real_daemon_and_revocation_closes_it() {
        tokio::time::timeout(Duration::from_secs(25), async {
            let scratch = tempfile::tempdir().unwrap();
            let key_dir = |name: &str| {
                let path = scratch.path().join(name);
                std::fs::create_dir(&path).unwrap();
                key_from(&path).unwrap()
            };
            let host = key_dir("host");
            let expected = host.public_key().clone();
            let phone = key_dir("phone");
            let stranger = key_dir("stranger");
            #[cfg(windows)]
            let endpoint = format!(
                r"\\.\pipe\meltemi-lan-test-{}",
                scratch.path().file_name().unwrap().to_string_lossy()
            );
            #[cfg(unix)]
            let endpoint = scratch
                .path()
                .join("daemon.sock")
                .to_string_lossy()
                .into_owned();
            let daemon = DaemonListener::bind(&endpoint).await.unwrap();
            let (shutdown_tx, shutdown_rx) = mpsc::channel(1);
            let state = meltemid::server::DaemonState::for_test("lan", shutdown_tx);
            let daemon = tokio::spawn(meltemid::server::serve_until_shutdown(
                daemon,
                state,
                shutdown_rx,
            ));

            let socket = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await.unwrap();
            let address = socket.local_addr().unwrap();
            let (stop, receiver) = watch::channel(false);
            let listener = tokio::spawn(serve(
                socket,
                host,
                phone.public_key().clone(),
                endpoint,
                receiver,
            ));
            let connect = |key: PrivateKey| {
                let expected = ExpectedHost(expected.clone());
                async move {
                    let mut session =
                        client::connect(Arc::new(client::Config::default()), address, expected)
                            .await
                            .unwrap();
                    let auth = session
                        .authenticate_publickey(
                            "meltemi",
                            PrivateKeyWithHashAlg::new(Arc::new(key), None),
                        )
                        .await
                        .unwrap();
                    (session, auth.success())
                }
            };
            assert!(!connect(stranger).await.1);
            let (session, true) = connect(phone.clone()).await else {
                panic!("paired phone refused")
            };
            let mut channel = session.channel_open_session().await.unwrap();
            channel.exec(true, "unexpected").await.unwrap();
            assert!(matches!(
                channel.wait().await,
                Some(russh::ChannelMsg::Failure)
            ));
            drop(session);
            let (session, true) = connect(phone).await else {
                panic!("paired phone refused")
            };
            let mut channel = session.channel_open_session().await.unwrap();
            channel.exec(true, BRIDGE).await.unwrap();
            let reply = channel.wait().await;
            assert!(
                matches!(reply, Some(russh::ChannelMsg::Success)),
                "bridge response: {reply:?}"
            );
            let (peer, mut incoming) = Peer::start(Box::new(channel.into_stream()));
            peer.request(
                meltemi_proto::methods::INITIALIZE,
                &meltemi_proto::InitializeParams {
                    protocol_version: meltemi_proto::PROTOCOL_VERSION,
                    client: meltemi_proto::PeerInfo {
                        name: "lan-test".into(),
                        version: "1".into(),
                    },
                },
            )
            .await
            .unwrap();
            peer.request(meltemi_proto::methods::STATUS, &serde_json::json!({}))
                .await
                .unwrap();
            stop.send(true).unwrap();
            listener.await.unwrap();
            while incoming.recv().await.is_some() {}
            drop(session);
            daemon.abort();
        })
        .await
        .expect("LAN test completed in time");
    }
}
