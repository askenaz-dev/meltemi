// SPDX-License-Identifier: Apache-2.0

//! The conversation: what lasts (conversacion-que-continua design D2).
//!
//! A session is one **stretch** of a conversation — a process, a session of the
//! agent and a log that only grows — and none of that changes here. What this
//! module adds is the thing a person means when they say "that conversation":
//! every stretch of it, in order, under the id of the first.
//!
//! Nothing is migrated. A record written before conversations existed names no
//! conversation, and its chain of `resumed_from` is followed to its root: the
//! chains that already exist are conversations as they stand. A chain that was
//! branched before conversations were linear keeps every branch, ordered by
//! when each started.
//!
//! The daemon does this once so that four surfaces do not each join chains
//! their own way.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::Path;

use crate::session_index::{self, SessionRecord};

/// A conversation and its stretches, oldest first. Never empty.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Conversation {
    /// The id of its first stretch.
    pub id: String,
    /// Its stretches, in the order they started.
    pub stretches: Vec<SessionRecord>,
}

impl Conversation {
    /// The stretch a continuation continues: the one that started last.
    #[must_use]
    pub fn last(&self) -> &SessionRecord {
        self.stretches.last().expect("a conversation has a stretch")
    }

    /// The stretch the conversation began with, as far as the records go.
    #[must_use]
    pub fn first(&self) -> &SessionRecord {
        self.stretches
            .first()
            .expect("a conversation has a stretch")
    }

    /// Whether `session_id` names this conversation: its own id, or the id of
    /// any of its stretches. Every verb that takes a session takes either.
    #[must_use]
    pub fn is_named_by(&self, session_id: &str) -> bool {
        self.id == session_id
            || self
                .stretches
                .iter()
                .any(|stretch| stretch.session_id == session_id)
    }
}

/// The conversation each session of `records` is a stretch of, by session id.
///
/// A record that names its conversation is believed. One that does not — every
/// record written before conversations existed — belongs to the conversation
/// of the session it resumed, up to the root of the chain; a session that
/// resumed nothing, or whose parent is not among the records, is the first
/// stretch of its own.
#[must_use]
pub fn ids(records: &[SessionRecord]) -> HashMap<String, String> {
    let by_id: HashMap<&str, &SessionRecord> = records
        .iter()
        .map(|record| (record.session_id.as_str(), record))
        .collect();
    records
        .iter()
        .map(|record| (record.session_id.clone(), root_of(record, &by_id)))
        .collect()
}

fn root_of(record: &SessionRecord, by_id: &HashMap<&str, &SessionRecord>) -> String {
    let mut current = record;
    // A chain somebody wrote in a circle ends where it comes back to itself.
    let mut seen: HashSet<&str> = HashSet::from([record.session_id.as_str()]);
    loop {
        if let Some(conversation) = &current.stretch.conversation_id {
            return conversation.clone();
        }
        let parent = current
            .resumed_from
            .as_deref()
            .and_then(|parent| by_id.get(parent));
        match parent {
            Some(parent) if seen.insert(parent.session_id.as_str()) => current = parent,
            _ => return current.session_id.clone(),
        }
    }
}

/// Groups the records of a project into its conversations, the one with the
/// latest activity first.
#[must_use]
pub fn fold(records: Vec<SessionRecord>) -> Vec<Conversation> {
    let conversation_of = ids(&records);
    let mut grouped: BTreeMap<String, Vec<SessionRecord>> = BTreeMap::new();
    for record in records {
        let conversation = conversation_of
            .get(&record.session_id)
            .cloned()
            .unwrap_or_else(|| record.session_id.clone());
        grouped.entry(conversation).or_default().push(record);
    }
    let mut conversations: Vec<Conversation> = grouped
        .into_iter()
        .map(|(id, mut stretches)| {
            stretches.sort_by(|a, b| {
                a.started_at
                    .cmp(&b.started_at)
                    .then_with(|| a.session_id.cmp(&b.session_id))
            });
            Conversation { id, stretches }
        })
        .collect();
    conversations.sort_by(|a, b| last_heard(b).cmp(last_heard(a)));
    conversations
}

/// When a conversation was last heard of, as far as its records say: the end
/// of its last stretch, or its start when it has none.
fn last_heard(conversation: &Conversation) -> &str {
    let last = conversation.last();
    last.ended_at.as_deref().unwrap_or(&last.started_at)
}

/// The conversations of one project, by the key its sessions are logged under.
#[must_use]
pub fn of_project(data_dir: &Path, project_key: &str) -> Vec<Conversation> {
    fold(session_index::records_for_project(data_dir, project_key))
}

/// Finds the conversation `session_id` names — by its own id or by the id of
/// any of its stretches — within one project when a root is given, or across
/// every project otherwise. Answers it with the key its sessions are logged
/// under.
#[must_use]
pub fn find(
    data_dir: &Path,
    project_root: Option<&str>,
    session_id: &str,
) -> Option<(String, Conversation)> {
    let keys = match project_root {
        Some(root) => vec![crate::worktrees::log_key(Path::new(root))],
        None => session_index::all_project_keys(data_dir),
    };
    keys.into_iter().find_map(|key| {
        of_project(data_dir, &key)
            .into_iter()
            .find(|conversation| conversation.is_named_by(session_id))
            .map(|conversation| (key, conversation))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::session_index::StretchFacts;

    fn stretch(id: &str, started_at: &str, resumed_from: Option<&str>) -> SessionRecord {
        SessionRecord {
            session_id: id.into(),
            agent_command: vec!["mock-agent".into()],
            project_root: "/repo".into(),
            level: 1,
            started_at: started_at.into(),
            ended_at: None,
            final_status: None,
            agent_session_id: None,
            supports_load: false,
            resumed_from: resumed_from.map(str::to_string),
            agent_id: None,
            profile: None,
            mode: None,
            model: None,
            effort: None,
            source: None,
            title: None,
            stretch: StretchFacts::default(),
        }
    }

    fn declared(mut record: SessionRecord, conversation: &str) -> SessionRecord {
        record.stretch.conversation_id = Some(conversation.into());
        record
    }

    fn order(conversation: &Conversation) -> Vec<&str> {
        conversation
            .stretches
            .iter()
            .map(|stretch| stretch.session_id.as_str())
            .collect()
    }

    // Scenario: Tres tramos declaran una conversación
    #[test]
    fn three_stretches_that_declare_one_conversation_are_one() {
        let records = vec![
            declared(stretch("c", "2026-12-24T12:00:00Z", Some("b")), "a"),
            declared(stretch("a", "2026-12-24T10:00:00Z", None), "a"),
            declared(stretch("b", "2026-12-24T11:00:00Z", Some("a")), "a"),
            declared(stretch("other", "2026-12-24T09:00:00Z", None), "other"),
        ];
        let conversations = fold(records);
        assert_eq!(conversations.len(), 2);
        let one = &conversations[0];
        assert_eq!(one.id, "a", "the id of the first stretch");
        assert_eq!(order(one), ["a", "b", "c"]);
        assert_eq!(one.last().session_id, "c");
        // Any of its stretches names it, and so does its own id.
        for name in ["a", "b", "c"] {
            assert!(one.is_named_by(name), "{name}");
        }
        assert!(!one.is_named_by("other"));
    }

    // Scenario: Una cadena anterior al cambio es una conversación
    #[test]
    fn a_chain_written_before_conversations_is_the_conversation_of_its_root() {
        // Two sessions linked by `resumedFrom` and naming no conversation.
        let records = vec![
            stretch("second", "2026-08-16T09:00:00Z", Some("first")),
            stretch("first", "2026-08-16T08:36:00Z", None),
        ];
        let conversation_of = ids(&records);
        assert_eq!(conversation_of["first"], "first");
        assert_eq!(conversation_of["second"], "first");
        let conversations = fold(records);
        assert_eq!(conversations.len(), 1, "nothing was migrated to get here");
        assert_eq!(order(&conversations[0]), ["first", "second"]);

        // And a stretch opened after the change continues that same one.
        let records = vec![
            stretch("first", "2026-08-16T08:36:00Z", None),
            stretch("second", "2026-08-16T09:00:00Z", Some("first")),
            declared(
                stretch("third", "2026-12-24T10:00:00Z", Some("second")),
                "first",
            ),
        ];
        let conversations = fold(records);
        assert_eq!(conversations.len(), 1);
        assert_eq!(order(&conversations[0]), ["first", "second", "third"]);
    }

    #[test]
    fn a_chain_that_was_branched_keeps_every_branch_in_the_order_they_started() {
        // Before conversations were linear, one session could be resumed
        // twice. Both branches are stretches of the root's conversation.
        let records = vec![
            stretch("root", "2026-08-16T08:00:00Z", None),
            stretch("late-branch", "2026-08-16T11:00:00Z", Some("root")),
            stretch("early-branch", "2026-08-16T09:00:00Z", Some("root")),
            stretch("leaf", "2026-08-16T10:00:00Z", Some("early-branch")),
        ];
        let conversations = fold(records);
        assert_eq!(conversations.len(), 1);
        assert_eq!(conversations[0].id, "root");
        assert_eq!(
            order(&conversations[0]),
            ["root", "early-branch", "leaf", "late-branch"]
        );
        assert_eq!(
            conversations[0].last().session_id,
            "late-branch",
            "what a continuation continues is the stretch that started last"
        );
    }

    #[test]
    fn a_broken_or_circular_chain_still_folds() {
        // The parent is not among the records: the session is the first
        // stretch it can be.
        let orphan = fold(vec![stretch(
            "orphan",
            "2026-08-16T08:00:00Z",
            Some("gone"),
        )]);
        assert_eq!(orphan[0].id, "orphan");
        // A file somebody wrote in a circle does not hang the fold.
        let circle = fold(vec![
            stretch("x", "2026-08-16T08:00:00Z", Some("y")),
            stretch("y", "2026-08-16T09:00:00Z", Some("x")),
        ]);
        assert_eq!(circle.iter().map(|c| c.stretches.len()).sum::<usize>(), 2);
    }

    #[test]
    fn conversations_are_listed_by_their_latest_activity() {
        let mut old = stretch("old", "2026-12-20T10:00:00Z", None);
        old.ended_at = Some("2026-12-20T10:05:00Z".into());
        // Started long ago, continued today: it is the one heard of last.
        let ancient = stretch("ancient", "2026-08-16T08:00:00Z", None);
        let mut today = stretch("today", "2026-12-24T10:00:00Z", Some("ancient"));
        today.ended_at = Some("2026-12-24T10:10:00Z".into());
        let conversations = fold(vec![old, ancient, today]);
        assert_eq!(
            conversations
                .iter()
                .map(|c| c.id.as_str())
                .collect::<Vec<_>>(),
            ["ancient", "old"]
        );
    }
}
