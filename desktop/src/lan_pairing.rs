// SPDX-License-Identifier: Apache-2.0

use std::net::SocketAddrV4;
use std::path::Path;
use std::sync::{
    Mutex, MutexGuard,
    atomic::{AtomicBool, Ordering},
};
use std::time::{Duration, Instant};

use meltemi_remote::pairing::{self, Invitation, Reply, Request, Token};
use qrcode::{Color, QrCode};
use russh::keys::{PublicKey, PublicKeyBase64};
use serde::Serialize;
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite};
use tokio::sync::{oneshot, watch};

use crate::lan::{Pairing, save_pairing};

pub(super) struct Gate {
    invite: Mutex<Option<Issued>>,
    closed: AtomicBool,
    pub(super) authorized: watch::Sender<Option<PublicKey>>,
}

struct Issued {
    token: Token,
    until: Instant,
    size: usize,
    pixels: Vec<bool>,
    pending: Option<Pending>,
}

struct Pending {
    view: Review,
    key: PublicKey,
    decision: oneshot::Sender<bool>,
}

#[derive(Clone, Serialize)]
struct Review {
    id: String,
    device: String,
    code: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Status {
    remaining: u64,
    size: usize,
    pixels: Vec<bool>,
    pending: Option<Review>,
}

impl Gate {
    pub(super) fn new(key: Option<PublicKey>) -> Self {
        Self {
            invite: Mutex::new(None),
            closed: AtomicBool::new(false),
            authorized: watch::channel(key).0,
        }
    }

    fn current(&self) -> MutexGuard<'_, Option<Issued>> {
        let mut invite = self
            .invite
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if invite
            .as_ref()
            .is_some_and(|issued| issued.until <= Instant::now())
        {
            *invite = None;
        }
        invite
    }

    pub(super) fn close_if_idle(&self) -> bool {
        let invite = self.current();
        let idle = invite.is_none() && self.authorized.borrow().is_none();
        if idle {
            self.closed.store(true, Ordering::Relaxed);
        }
        idle
    }

    #[cfg(test)]
    pub(super) fn test_token(&self) -> Token {
        self.current()
            .as_ref()
            .expect("active test QR")
            .token
            .clone()
    }

    #[cfg(test)]
    pub(super) fn test_review(&self) -> (String, String) {
        let view = self.status().unwrap().pending.unwrap();
        (view.id, view.code)
    }

    pub(super) fn issuing(&self) -> bool {
        self.current().is_some()
    }

    pub(super) fn authorizes(&self, key: &PublicKey) -> bool {
        same_key(self.authorized.borrow().as_ref(), key)
    }

    pub(super) fn begin(&self, address: SocketAddrV4, key: &PublicKey) -> Result<(), String> {
        let invite = Invitation {
            address,
            host_key: key.public_key_base64(),
            token: Token::generate()?,
        };
        let qr = QrCode::new(invite.encode()).map_err(|_| "Could not draw the pairing QR.")?;
        let mut locked = self.current();
        if self.closed.load(Ordering::Relaxed) {
            return Err("The pairing invitation expired. Create a new QR.".into());
        }
        *locked = Some(Issued {
            token: invite.token,
            until: Instant::now() + pairing::LIFETIME,
            size: qr.width(),
            pixels: qr
                .to_colors()
                .into_iter()
                .map(|color| color == Color::Dark)
                .collect(),
            pending: None,
        });
        Ok(())
    }

    pub(super) fn status(&self) -> Option<Status> {
        let locked = self.current();
        let issued = locked.as_ref()?;
        let pending = issued.pending.as_ref().map(|pending| pending.view.clone());
        Some(Status {
            remaining: issued
                .until
                .saturating_duration_since(Instant::now())
                .as_secs()
                + 1,
            size: issued.size,
            pixels: if pending.is_none() {
                issued.pixels.clone()
            } else {
                Vec::new()
            },
            pending,
        })
    }

    pub(super) fn cancel(&self) {
        *self.current() = None;
    }

    pub(super) fn decide(&self, dir: &Path, id: &str, approved: bool) -> Result<(), String> {
        let mut locked = self.current();
        let pending = locked
            .as_mut()
            .and_then(|issued| issued.pending.as_mut())
            .filter(|pending| pending.view.id == id && !pending.decision.is_closed())
            .ok_or("This pairing request is no longer active.")?;
        if approved {
            save_pairing(
                dir,
                &Pairing {
                    device: pending.view.device.clone(),
                    public_key: pending.key.to_openssh().map_err(|e| e.to_string())?,
                },
            )?;
            self.authorized.send_replace(Some(pending.key.clone()));
        }
        if let Some(pending) = locked.take().and_then(|issued| issued.pending) {
            let _ = pending.decision.send(approved);
        }
        Ok(())
    }

    fn request(
        &self,
        request: &Request,
        key: PublicKey,
    ) -> Result<(Review, Duration, oneshot::Receiver<bool>), String> {
        let mut locked = self.current();
        let issued = locked
            .as_mut()
            .filter(|issued| issued.pending.is_none() && issued.token.matches(&request.token))
            .ok_or("This pairing invitation is no longer active.")?;
        let device = request.device.trim();
        if device.is_empty() || device.chars().count() > 80 || device.chars().any(char::is_control)
        {
            return Err("Invalid device name.".into());
        }
        let view = Review {
            id: uuid::Uuid::new_v4().to_string(),
            device: device.into(),
            code: pairing::comparison_code()?,
        };
        let (decision, result) = oneshot::channel();
        issued.pending = Some(Pending {
            view: view.clone(),
            key,
            decision,
        });
        Ok((
            view,
            issued.until.saturating_duration_since(Instant::now()),
            result,
        ))
    }

    pub(super) async fn enroll(
        &self,
        mut io: impl AsyncRead + AsyncWrite + Unpin,
        key: PublicKey,
    ) -> Result<(), String> {
        let request = tokio::time::timeout(pairing::HANDSHAKE, pairing::read::<Request>(&mut io))
            .await
            .map_err(|_| "The phone did not send a pairing request.")??;
        let Ok((view, remaining, decision)) = self.request(&request, key) else {
            return pairing::write(&mut io, &Reply::Rejected).await;
        };
        let _request = CancelOnDrop(self, view.id);
        let flow = async {
            pairing::write(&mut io, &Reply::Code(view.code)).await?;
            let mut unexpected = [0];
            let approved = tokio::select! {
                result = decision => result.unwrap_or(false),
                _ = io.read(&mut unexpected) => return Ok(()),
            };
            pairing::write(
                &mut io,
                &if approved {
                    Reply::Approved
                } else {
                    Reply::Rejected
                },
            )
            .await
        };
        tokio::time::timeout(remaining, flow)
            .await
            .unwrap_or(Ok(()))
    }
}

struct CancelOnDrop<'a>(&'a Gate, String);

impl Drop for CancelOnDrop<'_> {
    fn drop(&mut self) {
        let mut locked = self.0.current();
        if locked
            .as_ref()
            .and_then(|issued| issued.pending.as_ref())
            .is_some_and(|pending| pending.view.id == self.1)
        {
            *locked = None;
        }
    }
}

pub(super) fn same_key(known: Option<&PublicKey>, supplied: &PublicKey) -> bool {
    known.is_some_and(|key| key.key_data() == supplied.key_data())
}

#[cfg(test)]
mod tests {
    use super::*;
    use russh::keys::{Algorithm, PrivateKey, ssh_key};

    fn key() -> PublicKey {
        let mut rng = ssh_key::rand_core::UnwrapErr(ssh_key::getrandom::SysRng);
        PrivateKey::random(&mut rng, Algorithm::Ed25519)
            .unwrap()
            .public_key()
            .clone()
    }

    fn begin(gate: &Gate) -> Token {
        gate.begin("192.168.10.4:6768".parse().unwrap(), &key())
            .unwrap();
        gate.test_token()
    }

    #[tokio::test]
    async fn approval_is_bound_to_the_visible_request_and_consumes_the_invitation() {
        let old = key();
        let phone = key();
        let stranger = key();
        let gate = Gate::new(Some(old.clone()));
        let dir = tempfile::tempdir().unwrap();
        let request = Request {
            token: begin(&gate),
            device: "Samsung".into(),
        };
        let (view, _, approved) = gate.request(&request, phone.clone()).unwrap();
        assert!(gate.authorizes(&old));
        assert!(!gate.authorizes(&phone));
        assert!(gate.request(&request, stranger.clone()).is_err());
        assert!(gate.decide(dir.path(), "stale request", true).is_err());
        gate.decide(dir.path(), &view.id, true).unwrap();
        assert!(approved.await.unwrap());
        assert!(gate.authorizes(&phone));
        assert!(!gate.authorizes(&stranger));
        assert!(!gate.authorizes(&old));
        assert!(gate.request(&request, stranger).is_err());
    }

    #[tokio::test]
    async fn cancelled_rejected_and_expired_invitations_preserve_the_old_link() {
        let phone = key();
        let old = key();
        let gate = Gate::new(Some(old.clone()));
        let dir = tempfile::tempdir().unwrap();
        for decision in ["cancel", "reject", "expire"] {
            let request = Request {
                token: begin(&gate),
                device: "Samsung".into(),
            };
            let (view, _, approved) = gate.request(&request, phone.clone()).unwrap();
            match decision {
                "cancel" => gate.cancel(),
                "reject" => gate.decide(dir.path(), &view.id, false).unwrap(),
                "expire" => {
                    gate.current().as_mut().unwrap().until = Instant::now();
                    assert!(!gate.issuing());
                }
                _ => unreachable!(),
            }
            assert!(!approved.await.unwrap_or(false));
            assert!(gate.authorizes(&old));
            assert!(!gate.authorizes(&phone));
            assert!(gate.request(&request, phone.clone()).is_err());
            assert!(!dir.path().join("phone.json").exists());
        }
    }

    #[tokio::test]
    async fn comparison_code_travels_on_the_enrollment_channel_and_disconnect_cancels_it() {
        let gate = Gate::new(None);
        let request = Request {
            token: begin(&gate),
            device: "Samsung".into(),
        };
        let (mut phone, desktop) = tokio::io::duplex(1024);
        let pair = async {
            pairing::write(&mut phone, &request).await.unwrap();
            let Reply::Code(code) = pairing::read(&mut phone).await.unwrap() else {
                panic!("the phone did not receive a comparison code");
            };
            let review = gate.status().unwrap().pending.unwrap();
            assert_eq!(review.code, code);
            drop(phone);
        };
        let (result, ()) = tokio::join!(gate.enroll(desktop, key()), pair);
        result.unwrap();
        assert!(!gate.issuing());
    }
}
