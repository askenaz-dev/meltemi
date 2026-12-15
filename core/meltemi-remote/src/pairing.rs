// SPDX-License-Identifier: Apache-2.0

//! Short-lived enrollment messages shared by the graphical clients over SSH.

use std::net::SocketAddrV4;
use std::time::Duration;

use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use subtle::ConstantTimeEq;
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};

const PREFIX: &str = "meltemi-lan:2:";
const MAX_FRAME: usize = 512;

pub const USER: &str = "meltemi-pair";
pub const SUBSYSTEM: &str = "meltemi-pair";
pub const LIFETIME: Duration = Duration::from_secs(120);
pub const HANDSHAKE: Duration = Duration::from_secs(12);

#[derive(Clone, Deserialize, Serialize)]
pub struct Token([u8; 32]);

impl Token {
    /// Creates a token using the system random number generator.
    ///
    /// # Errors
    /// Fails if secure randomness is unavailable.
    pub fn generate() -> Result<Self, String> {
        let mut bytes = [0; 32];
        getrandom::fill(&mut bytes).map_err(|_| "Could not generate an invitation.")?;
        Ok(Self(bytes))
    }

    #[must_use]
    pub fn matches(&self, other: &Self) -> bool {
        bool::from(self.0.ct_eq(&other.0))
    }
}

pub struct Invitation {
    pub address: SocketAddrV4,
    pub host_key: String,
    pub token: Token,
}

impl Invitation {
    #[must_use]
    pub fn encode(&self) -> String {
        let token = URL_SAFE_NO_PAD.encode(self.token.0);
        format!("{PREFIX}{}:{}:{token}", self.address, self.host_key)
    }

    /// Parses the QR payload without contacting any network destination.
    ///
    /// # Errors
    /// Refuses malformed codes and addresses outside private IPv4.
    pub fn decode(text: &str) -> Result<Self, String> {
        const INVALID: &str = "Scan a valid Meltemi LAN pairing QR.";
        if text.len() > MAX_FRAME {
            return Err(INVALID.into());
        }
        let (address, tail) = text
            .strip_prefix(PREFIX)
            .and_then(|text| text.rsplit_once(':'))
            .and_then(|(head, token)| {
                head.rsplit_once(':')
                    .map(|(address, key)| (address, (key, token)))
            })
            .ok_or(INVALID)?;
        let address: SocketAddrV4 = address.parse().map_err(|_| INVALID)?;
        let (host_key, token) = tail;
        let token = URL_SAFE_NO_PAD.decode(token).map_err(|_| INVALID)?;
        if !address.ip().is_private() || address.port() == 0 || host_key.len() > 128 {
            return Err(INVALID.into());
        }
        Ok(Self {
            address,
            host_key: host_key.into(),
            token: Token(token.try_into().map_err(|_| INVALID)?),
        })
    }
}

#[derive(Deserialize, Serialize)]
pub struct Request {
    pub token: Token,
    pub device: String,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Reply {
    Code(String),
    Approved,
    Rejected,
}

/// Makes a short comparison code for one request.
///
/// # Errors
/// Fails if secure randomness is unavailable.
pub fn comparison_code() -> Result<String, String> {
    let mut bytes = [0; 4];
    getrandom::fill(&mut bytes).map_err(|_| "Could not generate a comparison code.")?;
    Ok(format!("{:06}", u32::from_ne_bytes(bytes) % 1_000_000))
}

/// Reads one bounded frame. No error includes QR or request data.
///
/// # Errors
/// Fails for I/O errors or invalid frames.
pub async fn read<T: DeserializeOwned>(io: &mut (impl AsyncRead + Unpin)) -> Result<T, String> {
    const ERROR: &str = "The pairing channel closed or sent invalid data.";
    let length = usize::from(io.read_u16().await.map_err(|_| ERROR)?);
    if length == 0 || length > MAX_FRAME {
        return Err(ERROR.into());
    }
    let mut bytes = [0; MAX_FRAME];
    io.read_exact(&mut bytes[..length])
        .await
        .map_err(|_| ERROR)?;
    serde_json::from_slice(&bytes[..length]).map_err(|_| ERROR.into())
}

/// Writes one bounded frame.
///
/// # Errors
/// Fails for I/O errors or messages that exceed the frame limit.
pub async fn write<T: Serialize>(
    io: &mut (impl AsyncWrite + Unpin),
    message: &T,
) -> Result<(), String> {
    const ERROR: &str = "Could not send the pairing message.";
    let bytes = serde_json::to_vec(message).map_err(|_| ERROR)?;
    if bytes.len() > MAX_FRAME {
        return Err(ERROR.into());
    }
    io.write_u16(u16::try_from(bytes.len()).map_err(|_| ERROR)?)
        .await
        .map_err(|_| ERROR)?;
    io.write_all(&bytes).await.map_err(|_| ERROR)?;
    io.flush().await.map_err(|_| ERROR)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn qr_payload_accepts_only_version_two_on_private_ipv4() {
        let invite = Invitation {
            address: "192.168.0.4:6768".parse().unwrap(),
            host_key: "an-ssh-public-key".into(),
            token: Token::generate().unwrap(),
        };
        let encoded = invite.encode();
        let decoded = Invitation::decode(&encoded).unwrap();
        assert_eq!(decoded.address, invite.address);
        assert_eq!(decoded.host_key, invite.host_key);
        assert!(decoded.token.matches(&invite.token));
        for invalid in [
            encoded.replace("lan:2:", "lan:1:"),
            encoded.replace("192.168.0.4", "127.0.0.1"),
            encoded.replace("192.168.0.4", "8.8.8.8"),
            encoded.replace(":6768:", ":0:"),
            format!("{encoded}invalid"),
        ] {
            assert!(Invitation::decode(&invalid).is_err());
        }
    }

    #[tokio::test]
    async fn oversized_enrollment_message_is_refused_before_reading_a_body() {
        let mut input = u16::MAX.to_be_bytes().as_slice().to_vec();
        assert!(read::<Request>(&mut input.as_slice()).await.is_err());
        input[..2].copy_from_slice(&0_u16.to_be_bytes());
        assert!(read::<Request>(&mut input.as_slice()).await.is_err());
    }
}
