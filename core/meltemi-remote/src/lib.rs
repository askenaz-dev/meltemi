// SPDX-License-Identifier: Apache-2.0

//! Optional, native account and opaque byte transport for the two graphical clients.

use std::sync::Arc;
use std::time::Duration;

use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use futures::{SinkExt, StreamExt};
use reqwest::{Client, StatusCode, Url};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};
use tokio_tungstenite::tungstenite::{
    Message, client::IntoClientRequest, http::header::AUTHORIZATION, protocol::WebSocketConfig,
};
use tokio_tungstenite::{
    Connector, MaybeTlsStream, WebSocketStream, connect_async_tls_with_config,
};

pub mod pairing;

pub type RelaySocket = WebSocketStream<MaybeTlsStream<tokio::net::TcpStream>>;

#[must_use]
pub fn available() -> bool {
    origin().is_ok()
}

fn origin() -> Result<Url, String> {
    let text = option_env!("MELTEMI_REMOTE_ORIGIN").ok_or("The remote pilot is disabled")?;
    let url = Url::parse(text).map_err(|_| "Invalid Identity origin")?;
    let secure = url.scheme() == "https"
        || (cfg!(debug_assertions)
            && url.scheme() == "http"
            && matches!(url.host_str(), Some("localhost" | "127.0.0.1")));
    if secure
        && url.host_str().is_some()
        && url.username().is_empty()
        && url.password().is_none()
        && url.path() == "/"
        && url.query().is_none()
        && url.fragment().is_none()
    {
        Ok(url)
    } else {
        Err("Configure a bare HTTPS origin for the Identity pilot".into())
    }
}

fn url(path: &str) -> Result<Url, String> {
    origin()?
        .join(path)
        .map_err(|_| "Invalid Identity URL".into())
}

fn tls() -> Result<rustls::ClientConfig, String> {
    // The public Identity endpoint uses the same certificate roots for HTTPS and WSS.
    // Using bundled roots also avoids an Android Java verifier initialization dependency.
    let roots = rustls::RootCertStore::from_iter(webpki_roots::TLS_SERVER_ROOTS.iter().cloned());
    #[expect(
        deprecated,
        reason = "The workspace uses the Ring provider for classical TLS"
    )]
    let provider = rustls::crypto::ring::default_provider();
    rustls::ClientConfig::builder_with_provider(Arc::new(provider))
        .with_safe_default_protocol_versions()
        .map(|builder| builder.with_root_certificates(roots).with_no_client_auth())
        .map_err(|error| error.to_string())
}

fn client() -> Result<Client, String> {
    Client::builder()
        .tls_backend_preconfigured(tls()?)
        .timeout(Duration::from_secs(12))
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .map_err(|e| e.to_string())
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Grant {
    access_token: String,
    expires_at: u64,
}

impl Grant {
    #[must_use]
    pub fn expired(&self) -> bool {
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(u64::MAX, |time| time.as_secs());
        self.expires_at <= now
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Started {
    device_code: String,
    user_code: String,
    verification_uri: String,
}

pub struct Login {
    started: Started,
    verifier: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Prompt<'a> {
    pub code: &'a str,
}

impl Login {
    #[must_use]
    pub fn prompt(&self) -> Prompt<'_> {
        Prompt {
            code: &self.started.user_code,
        }
    }

    #[must_use]
    pub fn verification_uri(&self) -> &str {
        &self.started.verification_uri
    }

    /// Implements a native challenge transaction against Meltemi's approval page.
    ///
    /// # Errors
    /// Fails when the pilot is unavailable or returns a verification URL outside Identity.
    pub async fn begin(name: &str, lang: &str) -> Result<Self, String> {
        let mut random = [0u8; 32];
        getrandom::fill(&mut random).map_err(|e| e.to_string())?;
        let verifier = URL_SAFE_NO_PAD.encode(random);
        let challenge = URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes()));
        let mut start = url("/api/native/start")?;
        start
            .query_pairs_mut()
            .append_pair("lang", if lang == "es" { "es" } else { "en" });
        let started: Started = client()?
            .post(start)
            .json(&serde_json::json!({"challenge":challenge,"deviceName":name}))
            .send()
            .await
            .map_err(|e| e.to_string())?
            .error_for_status()
            .map_err(|e| e.to_string())?
            .json()
            .await
            .map_err(|e| e.to_string())?;
        let verification = Url::parse(&started.verification_uri)
            .map_err(|_| "Invalid browser verification URL")?;
        if verification.origin() != origin()?.origin() || verification.path() != "/native/approve" {
            return Err("Refused an unexpected sign-in destination".into());
        }
        Ok(Self { started, verifier })
    }

    /// Returns None while the browser approval is still pending.
    ///
    /// # Errors
    /// Fails if the request is expired, unauthorized or unavailable.
    pub async fn exchange(&self) -> Result<Option<Grant>, String> {
        let answer = client()?.post(url("/api/native/exchange")?)
            .json(&serde_json::json!({"deviceCode":self.started.device_code,"verifier":self.verifier}))
            .send().await.map_err(|e| e.to_string())?;
        if answer.status() == StatusCode::CONFLICT {
            return Ok(None);
        }
        answer
            .error_for_status()
            .map_err(|e| e.to_string())?
            .json()
            .await
            .map(Some)
            .map_err(|e| e.to_string())
    }
}

#[must_use]
pub fn host_id(public_key: &str) -> String {
    use std::fmt::Write as _;
    Sha256::digest(public_key)
        .iter()
        .fold(String::with_capacity(64), |mut text, byte| {
            let _ = write!(text, "{byte:02x}");
            text
        })
}

/// Enable or disable this signed-in installation's host registration.
///
/// # Errors
/// Fails when Identity is unreachable or a different installation owns the host.
pub async fn register(host: &str, grant: &Grant, enabled: bool) -> Result<(), String> {
    let path = format!("/api/native/hosts/{host}");
    let method = if enabled {
        reqwest::Method::POST
    } else {
        reqwest::Method::DELETE
    };
    let response = client()?
        .request(method, url(&path)?)
        .bearer_auth(&grant.access_token)
        .send()
        .await
        .map_err(|e| e.to_string())?;
    if !enabled
        && matches!(
            response.status(),
            StatusCode::NOT_FOUND | StatusCode::UNAUTHORIZED
        )
    {
        return Ok(());
    }
    response
        .error_for_status()
        .map(|_| ())
        .map_err(|e| e.to_string())
}

/// Revoke the native grant from this installation.
///
/// # Errors
/// Fails when Identity is unreachable.
pub async fn sign_out(grant: &Grant) -> Result<(), String> {
    let response = client()?
        .delete(url("/api/native/account")?)
        .bearer_auth(&grant.access_token)
        .send()
        .await
        .map_err(|e| e.to_string())?;
    if response.status() == StatusCode::UNAUTHORIZED {
        return Ok(());
    }
    response
        .error_for_status()
        .map(|_| ())
        .map_err(|e| e.to_string())
}

#[derive(Deserialize)]
struct RelayTicket {
    ticket: String,
}

/// Open the relay socket and wait for the other side's connection.
///
/// # Errors
/// Fails if the relay refuses the account, the peers fail to meet or the grant expires.
pub async fn open(host: &str, grant: &Grant, desktop: bool) -> Result<RelaySocket, String> {
    if grant.expired() {
        return Err("Meltemi sign-in expired".into());
    }
    let role = if desktop { "host" } else { "phone" };
    let mut endpoint = url(&format!("/api/native/relay/{host}/{role}"))?;
    let authorization: RelayTicket = client()?
        .post(endpoint.clone())
        .bearer_auth(&grant.access_token)
        .send()
        .await
        .map_err(|e| e.to_string())?
        .error_for_status()
        .map_err(|e| e.to_string())?
        .json()
        .await
        .map_err(|e| e.to_string())?;
    endpoint
        .set_scheme(if endpoint.scheme() == "https" {
            "wss"
        } else {
            "ws"
        })
        .map_err(|()| "Invalid WebSocket scheme")?;
    let mut request = endpoint
        .as_str()
        .into_client_request()
        .map_err(|e| e.to_string())?;
    request.headers_mut().insert(
        AUTHORIZATION,
        format!("Bearer {}", authorization.ticket)
            .parse()
            .map_err(|_| "Invalid device credential")?,
    );
    let config = WebSocketConfig::default()
        .max_write_buffer_size(256 * 1024)
        .max_message_size(Some(64 * 1024))
        .max_frame_size(Some(64 * 1024));
    let (mut socket, _) = tokio::time::timeout(
        Duration::from_secs(10),
        connect_async_tls_with_config(
            request,
            Some(config),
            true,
            Some(Connector::Rustls(Arc::new(tls()?))),
        ),
    )
    .await
    .map_err(|_| "The relay did not respond")?
    .map_err(|e| e.to_string())?;
    // Detect a half-open connection while the desktop waits for a phone.
    let mut heartbeat = tokio::time::interval(Duration::from_secs(20));
    heartbeat.tick().await;
    let mut awaiting_pong = false;
    loop {
        tokio::select! {
            _ = heartbeat.tick() => {
                if awaiting_pong {
                    return Err("The relay stopped responding".into());
                }
                socket.send(Message::Ping(Vec::new().into())).await.map_err(|e| e.to_string())?;
                awaiting_pong = true;
            }
            frame = socket.next() => match frame {
                Some(Ok(Message::Text(text))) if text == "ready" => return Ok(socket),
                Some(Ok(Message::Ping(_))) => socket.flush().await.map_err(|e| e.to_string())?,
                Some(Ok(Message::Pong(_))) => awaiting_pong = false,
                _ => return Err("The relay closed before the two devices connected".into()),
            }
        }
    }
}

/// Adapts the established WebSocket to the byte stream SSH uses.
///
/// # Errors
/// Fails if a frame is malformed or either side stops accepting data.
pub async fn pump<T: AsyncRead + AsyncWrite + Unpin>(
    mut socket: RelaySocket,
    mut stream: T,
) -> Result<(), String> {
    let mut buffer = [0u8; 16 * 1024];
    loop {
        tokio::select! {
            read = stream.read(&mut buffer) => {
                let size = read.map_err(|e| e.to_string())?;
                if size == 0 { break; }
                socket.send(Message::Binary(buffer[..size].to_vec().into())).await.map_err(|e| e.to_string())?;
            }
            frame = socket.next() => match frame.transpose().map_err(|e| e.to_string())? {
                Some(Message::Binary(data)) => stream.write_all(&data).await.map_err(|e| e.to_string())?,
                Some(Message::Ping(_)) => socket.flush().await.map_err(|e| e.to_string())?,
                Some(Message::Pong(_)) => {}
                Some(Message::Close(_)) | None => break,
                _ => return Err("Unexpected relay frame".into()),
            }
        }
    }
    let _ = socket.close(None).await;
    Ok(())
}
