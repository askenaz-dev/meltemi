// SPDX-License-Identifier: Apache-2.0

//! The companion's dialer (companero-que-conecta D1): what the shared bridge
//! actor calls to open its stream, which here is an SSH channel that ends in
//! `meltemi bridge` on the user's machine.
//!
//! The actor does not know this is a phone. It asks for a stream, serves it,
//! and asks again when it ends; what it learns from a failure is only whether
//! waiting could help. A machine that does not answer may answer in a moment;
//! a machine that refused this app's key, or that is not the machine it was,
//! will not — and the actor stops on those rather than knocking again.

use std::time::Duration;

use meltemi_client::bridge::{Dial, Dialer, Refused};
use meltemi_client::transport::Stream;
use russh::keys::PrivateKey;

use crate::ssh::{self, Destination, HostKeys, Refusal, Tunnel};

/// Dials `meltemi bridge` over SSH with the app's own key.
pub struct SshDialer {
    destination: Destination,
    key: PrivateKey,
    hosts: Box<dyn HostKeys>,
    /// The live session behind the stream the actor is serving. The stream
    /// borrows nothing, so this is what keeps it open: replaced on every dial
    /// and dropped with the dialer, which is dropped with the actor.
    tunnel: Option<Tunnel>,
    link: Option<LinkedRoute>,
    pump: Option<tokio::task::JoinHandle<()>>,
}

impl SshDialer {
    #[must_use]
    pub fn new(destination: Destination, key: PrivateKey, hosts: Box<dyn HostKeys>) -> Self {
        Self {
            destination,
            key,
            hosts,
            tunnel: None,
            link: None,
            pump: None,
        }
    }
    #[must_use]
    pub fn with_link(mut self, pinned: String, grant: Option<meltemi_remote::Grant>) -> Self {
        self.link = Some(LinkedRoute { pinned, grant });
        self
    }

    async fn open_remote(&mut self) -> Result<(Stream, Tunnel), Refusal> {
        let route = self.link.as_ref().expect("a linked host");
        let grant = route.grant.as_ref().expect("a configured relay route");
        let id = meltemi_remote::host_id(&route.pinned);
        let socket = tokio::time::timeout(
            Duration::from_secs(12),
            meltemi_remote::open(&id, grant, false),
        )
        .await
        .map_err(|_| Refusal::Transport("The remote host did not answer in time.".into()))?
        .map_err(Refusal::Transport)?;
        let (client, relay) = tokio::io::duplex(64 * 1024);
        let destination = self.destination.clone();
        let key = self.key.clone();
        let mut probe_pin = Pinned(route.pinned.clone());
        self.pump = Some(tokio::spawn(async move {
            let wait_for_lan = async {
                loop {
                    tokio::time::sleep(Duration::from_secs(5)).await;
                    if tokio::time::timeout(
                        Duration::from_secs(2),
                        ssh::open(&destination, key.clone(), &mut probe_pin),
                    )
                    .await
                    .is_ok_and(|connected| connected.is_ok())
                    {
                        break;
                    }
                }
            };
            tokio::select! {
                _ = meltemi_remote::pump(socket, relay) => {}
                _ = wait_for_lan => {}
            }
        }));
        let mut pinned = Pinned(route.pinned.clone());
        ssh::open_on(&self.destination, self.key.clone(), &mut pinned, client).await
    }
}

struct LinkedRoute {
    pinned: String,
    grant: Option<meltemi_remote::Grant>,
}

struct Pinned(String);

impl HostKeys for Pinned {
    fn remembered(&self, _host: &str) -> Option<String> {
        Some(self.0.clone())
    }
    fn remember(&mut self, _host: &str, _fingerprint: &str) {}
}

impl Drop for SshDialer {
    fn drop(&mut self) {
        if let Some(pump) = self.pump.take() {
            pump.abort();
        }
    }
}

impl Dialer for SshDialer {
    async fn dial(&mut self) -> Result<Stream, Dial> {
        // The previous session goes first: the stream it carried has already
        // ended, or the actor would not be dialling again.
        self.tunnel = None;
        if let Some(pump) = self.pump.take() {
            pump.abort();
        }
        let local = if let Some(route) = &self.link {
            let mut pinned = Pinned(route.pinned.clone());
            tokio::time::timeout(
                Duration::from_secs(2),
                ssh::open(&self.destination, self.key.clone(), &mut pinned),
            )
            .await
            .unwrap_or_else(|_| Err(Refusal::Transport("LAN unavailable".into())))
        } else {
            ssh::open(&self.destination, self.key.clone(), self.hosts.as_mut()).await
        };
        let connected = match local {
            Err(Refusal::Transport(_))
                if self.link.as_ref().is_some_and(|route| {
                    route.grant.as_ref().is_some_and(|grant| !grant.expired())
                }) =>
            {
                self.open_remote().await
            }
            other => other,
        };
        match connected {
            Ok((stream, tunnel)) => {
                self.tunnel = Some(tunnel);
                Ok(stream)
            }
            Err(refusal) => Err(classify(refusal)),
        }
    }

    fn shown(&self) -> String {
        self.destination.shown()
    }

    fn switch(&mut self, to: String) {
        // Nobody sends `Switch` to the companion today: changing destination
        // restarts the actor from the host. If somebody does, a target that
        // does not parse keeps the current one — dialling something half-read
        // is how a connection goes somewhere else.
        if let Ok(destination) = Destination::parse(&to) {
            self.destination = destination;
            self.link = None;
        }
    }
}

/// Which refusals the actor waits out, and which end it.
#[must_use]
pub fn classify(refusal: Refusal) -> Dial {
    match refusal {
        Refusal::HostKeyChanged { .. } => Dial::Terminal {
            kind: Refused::HostKeyChanged,
            detail: refusal.to_string(),
        },
        Refusal::Rejected(_) => Dial::Terminal {
            kind: Refused::Rejected,
            detail: refusal.to_string(),
        },
        // `open` never produces this one — it takes a parsed destination — but
        // the type carries it, and a bad destination is not fixed by waiting.
        // The host parses before it dials, so this stays unreachable in
        // practice; if it ever were reached, the honest reading is "refused".
        Refusal::Destination(_) => Dial::Terminal {
            kind: Refused::Rejected,
            detail: refusal.to_string(),
        },
        Refusal::Transport(said) => Dial::Transient(said),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Scenario: Un rechazo detiene el actor y lo publica
    #[test]
    fn a_changed_host_key_and_a_rejected_key_are_terminal_and_say_which() {
        let changed = classify(Refusal::HostKeyChanged {
            host: "mac-studio".into(),
            remembered: "SHA256:old".into(),
            offered: "SHA256:new".into(),
        });
        match changed {
            Dial::Terminal { kind, detail } => {
                assert_eq!(kind, Refused::HostKeyChanged);
                assert!(detail.contains("Nothing was sent"), "{detail}");
                assert!(detail.contains("not that machine"), "{detail}");
            }
            Dial::Transient(said) => panic!("a changed host key is never transient: {said}"),
        }

        let rejected = classify(Refusal::Rejected(
            "`ana@mac-studio` did not accept it".into(),
        ));
        match rejected {
            Dial::Terminal { kind, detail } => {
                assert_eq!(kind, Refused::Rejected);
                assert!(detail.contains("authorized_keys"), "{detail}");
            }
            Dial::Transient(said) => panic!("a rejected key is never transient: {said}"),
        }
    }

    // Scenario: Un fallo de transporte reintenta con backoff
    #[test]
    fn a_transport_failure_is_waited_out_with_what_the_transport_said() {
        match classify(Refusal::Transport("could not reach ana@mac-studio".into())) {
            Dial::Transient(said) => assert_eq!(said, "could not reach ana@mac-studio"),
            Dial::Terminal { detail, .. } => {
                panic!("a tunnel that comes and goes is not a refusal: {detail}")
            }
        }
    }
}
