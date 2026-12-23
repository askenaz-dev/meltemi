// SPDX-License-Identifier: Apache-2.0

//! Count of initialized client connections, observable via a watch channel
//! (espera-humana D3).
//!
//! The permission escalation waits on this count to apply the
//! wait-while-connected policy and to fire the constitutional no-client deny
//! (§3) behind its reconnect grace. The daemon always knew how many clients
//! it had; this module makes the fact consultable.
//!
//! It also keeps the name each client gave when it connected, for the one
//! place where the log has to say which client declared something on a
//! person's behalf (modo-sin-preguntas D3). A name is what the client said of
//! itself: it identifies a program, not a person, and it authorizes nothing.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use tokio::sync::watch;

/// The name each connection gave at `initialize`, by connection id.
type Names = Arc<Mutex<HashMap<u64, String>>>;

/// Shared registry of initialized client connections.
#[derive(Clone)]
pub struct ClientRegistry {
    count: Arc<watch::Sender<usize>>,
    names: Names,
}

impl Default for ClientRegistry {
    fn default() -> Self {
        let (count, _) = watch::channel(0);
        Self {
            count: Arc::new(count),
            names: Arc::default(),
        }
    }
}

/// Registration of one initialized client; deregisters on drop, so a
/// connection that ends any way — clean close, error, task abort — always
/// leaves the count honest.
pub struct ClientGuard {
    count: Arc<watch::Sender<usize>>,
    named: Option<(Names, u64)>,
}

/// What a client is called when it gave no name worth writing down.
const UNNAMED: &str = "unnamed-client";

/// How much of a client's name is kept: it goes into a log line.
const LONGEST_NAME: usize = 64;

impl ClientRegistry {
    /// Counts one initialized client until the guard drops.
    pub fn register(&self) -> ClientGuard {
        self.count.send_modify(|n| *n += 1);
        ClientGuard {
            count: self.count.clone(),
            named: None,
        }
    }

    /// Counts one initialized client and keeps the name it gave, until the
    /// guard drops.
    pub fn register_as(&self, connection: u64, name: &str) -> ClientGuard {
        let name: String = name
            .chars()
            .filter(|c| !c.is_control())
            .take(LONGEST_NAME)
            .collect();
        let name = name.trim();
        let name = if name.is_empty() { UNNAMED } else { name };
        self.lock().insert(connection, name.to_string());
        let mut guard = self.register();
        guard.named = Some((Arc::clone(&self.names), connection));
        guard
    }

    /// The name a connection gave when it initialized.
    #[must_use]
    pub fn name_of(&self, connection: u64) -> String {
        self.lock()
            .get(&connection)
            .cloned()
            .unwrap_or_else(|| UNNAMED.to_string())
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, HashMap<u64, String>> {
        self.names
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// A receiver observing the live count.
    pub fn watch(&self) -> watch::Receiver<usize> {
        self.count.subscribe()
    }

    /// The current number of initialized clients.
    pub fn connected(&self) -> usize {
        *self.count.borrow()
    }
}

impl Drop for ClientGuard {
    fn drop(&mut self) {
        self.count.send_modify(|n| *n = n.saturating_sub(1));
        if let Some((names, connection)) = self.named.take() {
            names
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .remove(&connection);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn guards_count_up_and_down() {
        let registry = ClientRegistry::default();
        assert_eq!(registry.connected(), 0);
        let first = registry.register();
        let second = registry.register();
        assert_eq!(registry.connected(), 2);
        drop(first);
        assert_eq!(registry.connected(), 1);
        drop(second);
        assert_eq!(registry.connected(), 0);
    }

    #[test]
    fn a_client_is_known_by_the_name_it_gave_while_it_is_connected() {
        let registry = ClientRegistry::default();
        let desktop = registry.register_as(7, "  meltemi-desktop\n ");
        let noisy = registry.register_as(8, &"x".repeat(200));
        let silent = registry.register_as(9, " \u{7} ");
        assert_eq!(registry.connected(), 3);
        assert_eq!(registry.name_of(7), "meltemi-desktop");
        assert_eq!(registry.name_of(8).len(), LONGEST_NAME);
        assert_eq!(registry.name_of(9), UNNAMED);
        assert_eq!(registry.name_of(1), UNNAMED, "one that never said");
        drop((desktop, noisy, silent));
        assert_eq!(registry.connected(), 0);
        assert_eq!(registry.name_of(7), UNNAMED, "and it is gone with it");
    }

    #[tokio::test]
    async fn the_watch_observes_transitions() {
        let registry = ClientRegistry::default();
        let mut rx = registry.watch();
        let guard = registry.register();
        rx.changed().await.expect("count changed");
        assert_eq!(*rx.borrow_and_update(), 1);
        drop(guard);
        rx.changed().await.expect("count changed");
        assert_eq!(*rx.borrow_and_update(), 0);
    }
}
