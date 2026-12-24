// SPDX-License-Identifier: Apache-2.0

//! First-class pending-permission queue (proxy-permisos D2).
//!
//! When a permission request must be escalated to the human (no rule decides
//! it), it lives here — in the daemon, not in one connection — so the tray
//! survives reconnection and is shared across clients. Every resolution path
//! (the answer to the live `permission/request` push, a `permission/decide`
//! call from any client, a timeout, or a session cancel) funnels through
//! [`PendingQueue::resolve`], and the **first one wins**; later ones are told
//! the request was already resolved.
//!
//! A change to the queue ticks a broadcast so every connection re-sends a
//! fresh `permission/changed` snapshot. Expired entries stay visible (marked
//! `expired`) for a short grace so an immediate query still shows them, then
//! are pruned — never dropped silently.

use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};

use tokio::sync::{Mutex, broadcast, oneshot};

use meltemi_proto::{
    AutonomyMode, PendingPermission, PermissionDecideStatus, PermissionDecidedBy, PermissionOption,
    PermissionOptionKind, PermissionOutcome, PermissionRule,
};

use crate::governance::{Described, Governance};
use crate::offers::can_be_refused;
use crate::permissions::{RequestFacts, RuleDecision};

/// How long an expired entry stays visible before it is pruned.
const EXPIRED_GRACE: Duration = Duration::from_secs(10);

/// How many requests a person grants in a session, of those a mode would have
/// granted, before the next one offers that mode (permisos-sin-ruido D7).
const GRANTS_BEFORE_AN_OFFER: u32 = 3;

/// The resolution handed back to the ACP bridge for one request.
#[derive(Debug, Clone)]
pub struct Resolution {
    /// The ACP outcome to return to the agent.
    pub outcome: PermissionOutcome,
    /// Who/what decided it (for the audit trail).
    pub decided_by: PermissionDecidedBy,
    /// The rule that decided it, when `decided_by` is `rule`.
    pub rule: Option<PermissionRule>,
    /// Whether this counts as a denial (for the propose honesty count).
    pub denied: bool,
}

struct Entry {
    request_id: String,
    session_id: String,
    tool: String,
    summary: String,
    options: Vec<PermissionOption>,
    /// What the rules and the mode read, to decide it again when they change.
    facts: RequestFacts,
    /// What a person is shown, and the rules they can make from it.
    described: Described,
    /// The mode this request offers.
    offered_mode: Option<AutonomyMode>,
    created: Instant,
    /// `None` when the wait policy imposes no deadline (waiting for the
    /// human, espera-humana D4).
    deadline: Option<Instant>,
    /// `Some` while unresolved; taken by the first resolver (first-wins).
    resolver: Option<oneshot::Sender<Resolution>>,
    /// When the entry expired (timeout); kept visible until the grace passes.
    expired_at: Option<Instant>,
}

#[derive(Default)]
struct Inner {
    /// Live entries, oldest first (insertion order preserved).
    entries: Vec<Entry>,
    /// How many requests each session's person granted that each mode would have
    /// granted for them.
    granted: HashMap<(String, AutonomyMode), u32>,
    /// Monotonic counter for request ids (avoids any time/random source).
    next_id: u64,
}

/// The daemon's shared pending-permission queue.
#[derive(Clone)]
pub struct PendingQueue {
    inner: Arc<Mutex<Inner>>,
    /// Ticks whenever the queue changes; connections re-broadcast a snapshot.
    changed: broadcast::Sender<()>,
    /// How long an expired entry stays in the snapshot.
    grace: Duration,
}

impl Default for PendingQueue {
    fn default() -> Self {
        Self::with_grace(EXPIRED_GRACE)
    }
}

/// What the ACP bridge needs to register one request.
pub struct NewRequest {
    pub session_id: String,
    pub tool: String,
    pub summary: String,
    pub options: Vec<PermissionOption>,
    /// What the rules and the mode read.
    pub facts: RequestFacts,
    /// What a person is shown, and the rules they can make from it.
    pub described: Described,
    /// `None` = no deadline (the policy waits for the human).
    pub deadline: Option<Instant>,
}

impl PendingQueue {
    fn with_grace(grace: Duration) -> Self {
        let (changed, _) = broadcast::channel(64);
        Self {
            inner: Arc::new(Mutex::new(Inner::default())),
            changed,
            grace,
        }
    }

    /// Subscribes to change ticks; a connection forwards a fresh snapshot on
    /// each tick as `permission/changed`.
    pub fn subscribe(&self) -> broadcast::Receiver<()> {
        self.changed.subscribe()
    }

    /// Registers a request and returns its id plus the receiver the bridge
    /// awaits. Offers the mode that would have granted it, once the person has
    /// granted enough like it.
    pub async fn register(&self, request: NewRequest) -> (String, oneshot::Receiver<Resolution>) {
        let (tx, rx) = oneshot::channel();
        let mut inner = self.inner.lock().await;
        inner.next_id += 1;
        let request_id = format!("perm-{}", inner.next_id);
        let offered_mode = request.described.granted_by.filter(|mode| {
            let key = (request.session_id.clone(), *mode);
            inner.granted.get(&key).copied().unwrap_or(0) >= GRANTS_BEFORE_AN_OFFER
        });
        inner.entries.push(Entry {
            request_id: request_id.clone(),
            session_id: request.session_id,
            tool: request.tool,
            summary: request.summary,
            options: request.options,
            facts: request.facts,
            described: request.described,
            offered_mode,
            created: Instant::now(),
            deadline: request.deadline,
            resolver: Some(tx),
            expired_at: None,
        });
        drop(inner);
        let _ = self.changed.send(());
        (request_id, rx)
    }

    /// Resolves a request by id (first-wins). Feeds the awaiting bridge and
    /// removes the entry. Returns whether this call applied or lost the race.
    pub async fn resolve(
        &self,
        request_id: &str,
        resolution: Resolution,
    ) -> PermissionDecideStatus {
        let mut inner = self.inner.lock().await;
        let Some(pos) = inner
            .entries
            .iter()
            .position(|e| e.request_id == request_id)
        else {
            return PermissionDecideStatus::AlreadyResolved;
        };
        let Some(sender) = inner.entries[pos].resolver.take() else {
            return PermissionDecideStatus::AlreadyResolved;
        };
        // What a person grants by hand is what a mode could be granting.
        if matches!(resolution.decided_by, PermissionDecidedBy::Client)
            && !resolution.denied
            && let Some(mode) = inner.entries[pos].described.granted_by
        {
            let key = (inner.entries[pos].session_id.clone(), mode);
            *inner.granted.entry(key).or_insert(0) += 1;
        }
        inner.entries.remove(pos);
        drop(inner);
        // The receiver may be gone if the bridge already stopped awaiting
        // (e.g. its own timeout fired first); that simply means we lost.
        if sender.send(resolution).is_err() {
            return PermissionDecideStatus::AlreadyResolved;
        }
        let _ = self.changed.send(());
        PermissionDecideStatus::Applied
    }

    /// Resolves a request from a client's chosen option id (the human path,
    /// via the live push answer or `permission/decide`). `None` cancels.
    /// Classifies the denial from the option kind so the propose honesty
    /// count and the audit stay accurate.
    pub async fn decide(
        &self,
        request_id: &str,
        option_id: Option<String>,
    ) -> PermissionDecideStatus {
        let denied = {
            let inner = self.inner.lock().await;
            match inner.entries.iter().find(|e| e.request_id == request_id) {
                Some(entry) => is_denial(&entry.options, option_id.as_deref()),
                // Unknown/already-resolved: resolve() reports it below.
                None => return PermissionDecideStatus::AlreadyResolved,
            }
        };
        let outcome = match option_id {
            Some(option_id) => PermissionOutcome::Selected { option_id },
            None => PermissionOutcome::Cancelled,
        };
        self.resolve(
            request_id,
            Resolution {
                outcome,
                decided_by: PermissionDecidedBy::Client,
                rule: None,
                denied,
            },
        )
        .await
    }

    /// Whether `rule` can be made while deciding a request with `option_id`: it
    /// is one of those the request offers, and the option allows it. `None` when
    /// the request no longer waits.
    pub async fn can_make(
        &self,
        request_id: &str,
        option_id: Option<&str>,
        rule: &PermissionRule,
    ) -> Option<bool> {
        let inner = self.inner.lock().await;
        inner
            .entries
            .iter()
            .find(|e| e.request_id == request_id && e.resolver.is_some())
            .map(|e| e.described.offers.rules.contains(rule) && !is_denial(&e.options, option_id))
    }

    /// Decides again what a session is waiting on, after its rules or its mode
    /// changed, and resolves what they now grant. Only grants: a person is
    /// looking at these, and nothing but their own answer refuses one. Returns
    /// how many it resolved.
    pub async fn settle(&self, session_id: &str, governance: &Governance) -> u32 {
        let waiting: Vec<(String, RequestFacts, PermissionOutcome)> = {
            let inner = self.inner.lock().await;
            inner
                .entries
                .iter()
                .filter(|e| e.session_id == session_id && e.resolver.is_some())
                // A question has no answer a rule can give (preguntas-del-agente).
                .filter(|e| can_be_refused(&e.options))
                .map(|e| {
                    (
                        e.request_id.clone(),
                        e.facts.clone(),
                        allow_outcome(&e.options),
                    )
                })
                .collect()
        };
        // Deciding reads the disk, and the queue is every session's: it is not
        // held meanwhile. One that somebody answers first stays answered.
        let mut resolved = 0;
        for (request_id, facts, outcome) in waiting {
            let RuleDecision::Allow(rule) = governance.decide(&facts) else {
                continue;
            };
            let resolution = Resolution {
                outcome,
                decided_by: PermissionDecidedBy::Rule,
                rule: Some(rule),
                denied: false,
            };
            if self.resolve(&request_id, resolution).await == PermissionDecideStatus::Applied {
                resolved += 1;
            }
        }
        resolved
    }

    /// Marks a request expired: its resolver is consumed (so a late decide is
    /// told "already resolved"), and it stays visible as expired for the grace
    /// window. Called by the bridge when its own timeout fires.
    pub async fn expire(&self, request_id: &str) {
        let mut inner = self.inner.lock().await;
        if let Some(entry) = inner
            .entries
            .iter_mut()
            .find(|e| e.request_id == request_id)
        {
            entry.resolver = None;
            entry.expired_at = Some(Instant::now());
        }
        drop(inner);
        let _ = self.changed.send(());
        // Leaving the queue is a change too, and only the clock causes it: with
        // no tick a client that trusts the notifications would count a lost
        // request as waiting until something else happened
        // (pulido-de-la-sesion D8).
        let changed = self.changed.clone();
        let grace = self.grace;
        tokio::spawn(async move {
            tokio::time::sleep(grace).await;
            let _ = changed.send(());
        });
    }

    /// Drops a request outright (session cancelled); no grace.
    pub async fn drop_request(&self, request_id: &str) {
        let mut inner = self.inner.lock().await;
        inner.entries.retain(|e| e.request_id != request_id);
        drop(inner);
        let _ = self.changed.send(());
    }

    /// The current queue snapshot, pruning entries whose expiry grace has
    /// passed. Waiting and freshly-expired entries are included.
    pub async fn snapshot(&self) -> Vec<PendingPermission> {
        let mut inner = self.inner.lock().await;
        let now = Instant::now();
        inner.entries.retain(|e| {
            e.expired_at
                .is_none_or(|at| now.duration_since(at) < self.grace)
        });
        inner
            .entries
            .iter()
            .map(|e| {
                let expired = e.expired_at.is_some() || e.deadline.is_some_and(|d| now >= d);
                // Signed seconds to the deadline: negative once past it, and
                // clamped to at most -1 for any expired entry so it always
                // reads as overdue. A deadline-free entry declares none.
                let expires_in_seconds = e.deadline.map(|deadline| {
                    let remaining = if now >= deadline {
                        -(now.duration_since(deadline).as_secs() as i64)
                    } else {
                        deadline.duration_since(now).as_secs() as i64
                    };
                    if expired {
                        remaining.min(-1)
                    } else {
                        remaining
                    }
                });
                PendingPermission {
                    coordinator_session_id: None,
                    request_id: e.request_id.clone(),
                    session_id: e.session_id.clone(),
                    tool: e.tool.clone(),
                    summary: e.summary.clone(),
                    options: e.options.clone(),
                    waiting_seconds: now.duration_since(e.created).as_secs(),
                    expires_in_seconds,
                    expired,
                    suggested_rule: e.described.offers.rules.first().cloned(),
                    command: e.described.command.clone(),
                    path: e.described.path.clone(),
                    more_paths: e.described.more_paths.clone(),
                    preview: e.described.preview.clone(),
                    governs: e.described.governs,
                    offers: e.described.offers.rules.clone(),
                    no_rule: e.described.offers.none,
                    offered_mode: e.offered_mode,
                    internal: e.described.internal,
                }
            })
            .collect()
    }

    /// The session a pending request belongs to, when it exists.
    pub async fn session_of(&self, request_id: &str) -> Option<String> {
        let inner = self.inner.lock().await;
        inner
            .entries
            .iter()
            .find(|e| e.request_id == request_id)
            .map(|e| e.session_id.clone())
    }
}

/// Whether choosing `option_id` (or cancelling, when `None`) denies the
/// request: a missing choice denies, and a chosen reject option denies.
pub fn is_denial(options: &[PermissionOption], option_id: Option<&str>) -> bool {
    match option_id {
        None => true,
        Some(id) => match options.iter().find(|o| o.option_id == id) {
            Some(option) => matches!(
                option.kind,
                PermissionOptionKind::RejectOnce | PermissionOptionKind::RejectAlways
            ),
            // An unknown option id is treated as a denial (safe default).
            None => true,
        },
    }
}

/// The outcome that grants a request: one of the options the agent offered, and
/// the one for this time when there is a choice.
pub fn allow_outcome(options: &[PermissionOption]) -> PermissionOutcome {
    [
        PermissionOptionKind::AllowOnce,
        PermissionOptionKind::AllowAlways,
    ]
    .iter()
    .find_map(|kind| options.iter().find(|option| option.kind == *kind))
    .map_or(PermissionOutcome::Cancelled, |option| {
        PermissionOutcome::Selected {
            option_id: option.option_id.clone(),
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::governance::Posture;
    use crate::permissions::RuleSet;
    use crate::tree::SessionTree;
    use crate::tree::tests::Scratch;
    use meltemi_proto::PermissionOptionKind;

    fn option(id: &str, kind: PermissionOptionKind) -> PermissionOption {
        PermissionOption {
            option_id: id.into(),
            name: id.into(),
            kind,
        }
    }

    fn new_request(command: &str) -> NewRequest {
        NewRequest {
            session_id: "sess-1".into(),
            tool: "execute".into(),
            summary: "run a command".into(),
            facts: RequestFacts {
                tool: Some("execute".into()),
                command: Some(command.into()),
                ..RequestFacts::default()
            },
            described: Described::default(),
            options: vec![
                option("allow", PermissionOptionKind::AllowOnce),
                option("reject", PermissionOptionKind::RejectOnce),
            ],
            deadline: Some(Instant::now() + Duration::from_secs(120)),
        }
    }

    fn allow_resolution() -> Resolution {
        Resolution {
            outcome: PermissionOutcome::Selected {
                option_id: "allow".into(),
            },
            decided_by: PermissionDecidedBy::Client,
            rule: None,
            denied: false,
        }
    }

    #[tokio::test]
    async fn register_appears_in_snapshot_then_resolves_away() {
        let queue = PendingQueue::default();
        let (id, rx) = queue.register(new_request("cargo test")).await;

        let snap = queue.snapshot().await;
        assert_eq!(snap.len(), 1);
        assert_eq!(snap[0].request_id, id);
        assert!(!snap[0].expired);
        assert_eq!(snap[0].options.len(), 2);

        let status = queue.resolve(&id, allow_resolution()).await;
        assert_eq!(status, PermissionDecideStatus::Applied);
        // The bridge receives the resolution.
        let resolution = rx.await.expect("resolver fired");
        assert!(matches!(
            resolution.outcome,
            PermissionOutcome::Selected { .. }
        ));
        assert!(queue.snapshot().await.is_empty(), "resolved entry is gone");
    }

    #[tokio::test]
    async fn first_resolution_wins_second_is_already_resolved() {
        // Scenario: Doble resolución reconciliada.
        let queue = PendingQueue::default();
        let (id, _rx) = queue.register(new_request("cargo test")).await;

        assert_eq!(
            queue.resolve(&id, allow_resolution()).await,
            PermissionDecideStatus::Applied
        );
        assert_eq!(
            queue.resolve(&id, allow_resolution()).await,
            PermissionDecideStatus::AlreadyResolved,
            "the second path is told it was already resolved"
        );
    }

    #[tokio::test]
    async fn deciding_an_unknown_request_is_already_resolved() {
        let queue = PendingQueue::default();
        assert_eq!(
            queue.resolve("perm-999", allow_resolution()).await,
            PermissionDecideStatus::AlreadyResolved
        );
    }

    #[tokio::test]
    async fn expired_entry_stays_visible_then_prunes() {
        let queue = PendingQueue::default();
        // A request already past its deadline.
        let mut request = new_request("cargo test");
        request.deadline = Some(Instant::now());
        let (id, _rx) = queue.register(request).await;
        queue.expire(&id).await;

        let snap = queue.snapshot().await;
        assert_eq!(snap.len(), 1, "expired entry stays visible immediately");
        assert!(snap[0].expired);
        assert!(
            snap[0]
                .expires_in_seconds
                .expect("bounded entry keeps its clock")
                < 0
        );
        // A late decide finds it already resolved (resolver consumed).
        assert_eq!(
            queue.resolve(&id, allow_resolution()).await,
            PermissionDecideStatus::AlreadyResolved
        );
    }

    // Scenario: Un vencido que sale de la cola se notifica
    #[tokio::test]
    async fn an_expired_entry_leaves_the_queue_with_a_tick_of_its_own() {
        let queue = PendingQueue::with_grace(Duration::from_millis(40));
        let (id, _rx) = queue.register(new_request("cargo test")).await;
        let mut ticks = queue.subscribe();
        queue.expire(&id).await;

        ticks.recv().await.expect("the expiry itself");
        assert_eq!(queue.snapshot().await.len(), 1, "still shown as expired");

        tokio::time::timeout(Duration::from_secs(5), ticks.recv())
            .await
            .expect("its leaving is announced, with nothing else happening")
            .expect("tick");
        assert!(
            queue.snapshot().await.is_empty(),
            "and the snapshot that tick asks for no longer holds it"
        );
    }

    /// A contained edit of `scratch`, as the bridge would register it.
    fn edit_in(scratch: &Scratch, governance: &Governance) -> NewRequest {
        let facts = RequestFacts {
            tool: Some("edit".into()),
            path: Some(scratch.at("src/a.rs")),
            ..RequestFacts::default()
        };
        let request = new_request("");
        NewRequest {
            described: governance.describe(&facts, &serde_json::Value::Null, &request.options),
            facts,
            ..request
        }
    }

    fn governing(scratch: &Scratch) -> Arc<Governance> {
        Governance::new(
            SessionTree::new(&scratch.repo(), None),
            &scratch.repo(),
            RuleSet::default(),
            Posture::default(),
        )
    }

    #[tokio::test]
    async fn after_enough_grants_the_mode_that_would_have_made_them_is_offered() {
        // Scenario: La cuarta edición ofrece dejar de preguntar
        let scratch = Scratch::new("pending-offer");
        let governance = governing(&scratch);
        let queue = PendingQueue::default();
        for _ in 0..GRANTS_BEFORE_AN_OFFER {
            let (id, _rx) = queue.register(edit_in(&scratch, &governance)).await;
            assert_eq!(queue.snapshot().await[0].offered_mode, None);
            queue.resolve(&id, allow_resolution()).await;
        }
        let (_id, _rx) = queue.register(edit_in(&scratch, &governance)).await;
        assert_eq!(
            queue.snapshot().await[0].offered_mode,
            Some(AutonomyMode::Semi)
        );
        // Another session starts its own count, and a command is no mode's.
        let mut elsewhere = edit_in(&scratch, &governance);
        elsewhere.session_id = "sess-2".into();
        let (_id, _rx) = queue.register(elsewhere).await;
        let (_id, _rx) = queue.register(new_request("cargo test")).await;
        for entry in &queue.snapshot().await[1..] {
            assert_eq!(entry.offered_mode, None, "{entry:?}");
        }
    }

    #[tokio::test]
    async fn what_waits_and_is_now_granted_is_resolved_with_what_granted_it() {
        // Scenario: Lo que esperaba y casa se resuelve
        // Scenario: Subir la autonomía resuelve lo que esperaba
        let scratch = Scratch::new("pending-settle");
        let governance = governing(&scratch);
        let queue = PendingQueue::default();
        let (_id, edit) = queue.register(edit_in(&scratch, &governance)).await;
        let (_id, test) = queue.register(new_request("npm test")).await;
        let (_id, push) = queue.register(new_request("git push")).await;
        let mut question = new_request("npm test");
        question.options.retain(|o| o.option_id == "allow");
        let (_id, _asked) = queue.register(question).await;
        assert_eq!(queue.settle("sess-1", &governance).await, 0);

        governance.set_mode(Some(AutonomyMode::Semi));
        governance.add(&PermissionRule {
            effect: meltemi_proto::PermissionRuleEffect::Allow,
            tool: None,
            exact: false,
            command_prefix: Some("npm test".into()),
            path_prefix: None,
            scope: meltemi_proto::PermissionRuleScope::Session,
        });
        assert_eq!(queue.settle("sess-other", &governance).await, 0);
        assert_eq!(queue.settle("sess-1", &governance).await, 2);
        for (resolved, by) in [(edit, "mode:semi"), (test, "npm test")] {
            let resolution = resolved.await.expect("resolved");
            assert_eq!(resolution.decided_by, PermissionDecidedBy::Rule);
            let rule = resolution.rule.expect("and it says by what");
            assert_eq!(rule.tool.or(rule.command_prefix).as_deref(), Some(by));
        }
        let left = queue.snapshot().await;
        assert_eq!(
            left.len(),
            2,
            "the push still waits, and a question is a person's: {left:?}"
        );
        drop(push);
    }

    #[tokio::test]
    async fn full_resolves_what_waits_but_not_a_question_nor_the_rules_file() {
        // Scenario: Una pregunta del agente espera también sin preguntas
        // Scenario: Sin preguntas no abre los archivos de reglas de Meltemi
        let scratch = Scratch::new("pending-full");
        let governance = governing(&scratch);
        let queue = PendingQueue::default();
        let (_id, push) = queue.register(new_request("git push")).await;
        let mut question = new_request("which of the two?");
        question.options.retain(|o| o.option_id == "allow");
        let (question_id, _asked) = queue.register(question).await;
        let mut rules = new_request("");
        rules.facts = RequestFacts {
            tool: Some("edit".into()),
            path: Some(scratch.at(".meltemi/permissions.toml")),
            ..RequestFacts::default()
        };
        let (rules_id, _sealed) = queue.register(rules).await;

        governance
            .enter_full(meltemi_proto::AutonomyUntil::Turn)
            .expect("a person's session enters it");
        assert_eq!(queue.settle("sess-1", &governance).await, 1);
        let resolution = push.await.expect("resolved");
        assert_eq!(resolution.decided_by, PermissionDecidedBy::Rule);
        assert!(crate::governance::granted_by_full(resolution.rule.as_ref()));
        let left: Vec<String> = queue
            .snapshot()
            .await
            .into_iter()
            .map(|entry| entry.request_id)
            .collect();
        assert_eq!(
            left,
            [question_id, rules_id],
            "the mode does not answer for a person, nor write what is granted"
        );
    }

    #[tokio::test]
    async fn decide_classifies_denial_from_the_chosen_option() {
        let queue = PendingQueue::default();

        // Choosing the reject option is a denial.
        let (deny_id, deny_rx) = queue.register(new_request("cargo test")).await;
        queue.decide(&deny_id, Some("reject".into())).await;
        assert!(deny_rx.await.unwrap().denied);

        // Choosing the allow option is not.
        let (allow_id, allow_rx) = queue.register(new_request("cargo test")).await;
        queue.decide(&allow_id, Some("allow".into())).await;
        assert!(!allow_rx.await.unwrap().denied);

        // Cancelling (no option) is a denial.
        let (cancel_id, cancel_rx) = queue.register(new_request("cargo test")).await;
        queue.decide(&cancel_id, None).await;
        assert!(cancel_rx.await.unwrap().denied);
    }

    #[tokio::test]
    async fn is_denial_reads_the_option_kind() {
        let options = [
            option("ok", PermissionOptionKind::AllowOnce),
            option("no", PermissionOptionKind::RejectOnce),
        ];
        assert!(!is_denial(&options, Some("ok")));
        assert!(is_denial(&options, Some("no")));
        assert!(is_denial(&options, None), "cancel denies");
        assert!(is_denial(&options, Some("ghost")), "unknown id denies");
    }

    #[tokio::test]
    async fn subscribers_are_ticked_on_change() {
        let queue = PendingQueue::default();
        let mut rx = queue.subscribe();
        let (id, _keep) = queue.register(new_request("cargo test")).await;
        assert!(rx.try_recv().is_ok(), "register ticks subscribers");
        queue.resolve(&id, allow_resolution()).await;
        assert!(rx.try_recv().is_ok(), "resolve ticks subscribers");
    }
}

#[cfg(test)]
mod espera_humana_tests {
    use super::*;
    use std::time::Duration;

    #[tokio::test]
    async fn a_deadline_free_entry_declares_no_expiry() {
        // Scenario: Espera sin plazo declarada sin plazo.
        let queue = PendingQueue::default();
        let (_id, _rx) = queue
            .register(NewRequest {
                session_id: "sess-1".into(),
                tool: "execute".into(),
                summary: "run".into(),
                facts: RequestFacts::default(),
                described: Described::default(),
                options: vec![PermissionOption {
                    option_id: "allow".into(),
                    name: "Allow".into(),
                    kind: meltemi_proto::PermissionOptionKind::AllowOnce,
                }],
                deadline: None,
            })
            .await;
        // Even well past any historical default, it neither expires nor
        // invents a countdown.
        tokio::time::sleep(Duration::from_millis(20)).await;
        let snap = queue.snapshot().await;
        assert_eq!(snap.len(), 1);
        assert!(!snap[0].expired, "no deadline, never expired by time");
        assert!(
            snap[0].expires_in_seconds.is_none(),
            "no invented countdown: {:?}",
            snap[0].expires_in_seconds
        );
    }
}
