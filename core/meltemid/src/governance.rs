// SPDX-License-Identifier: Apache-2.0

//! What a session decides on its own, and what goes to a person
//! (modos-de-autonomia, permisos-sin-ruido D3).
//!
//! One function, [`Governance::decide`], in one fixed order:
//!
//! 1. **A written `deny` wins.** No mode and no later rule lifts it: it is the
//!    one thing a person wrote down so as not to decide it again.
//! 2. **The files that say what is granted ask, always.** An agent that could
//!    write them would be granting itself the rest.
//! 3. **`manual` asks.** It is the mode that takes something back, which is why
//!    modes cannot be expressed as rules.
//! 4. **A person's `allow` grants**, in every other mode. Constitution §3 wants
//!    explicit approval for what cannot be undone, and a rule somebody confirmed
//!    with the command in front of them is that.
//! 5. **The mode grants by list**, and only over files it can prove are in the
//!    tree. What it does not know it does not grant.
//! 6. **Otherwise a person decides.**

use std::sync::{Arc, RwLock};

use meltemi_proto::{AutonomyMode, PermissionRule, PermissionRuleEffect, PermissionRuleScope};

use crate::permissions::{Asked, RequestFacts, RuleDecision, RuleSet};
use crate::tree::SessionTree;

/// The posture of one session: the rules that reach it, its autonomy, and the
/// tree both are read against.
#[derive(Debug)]
pub struct Governance {
    tree: SessionTree,
    /// Whether what happens to the tree can be undone: deleting and moving are
    /// only granted by a mode where it can.
    restorable: bool,
    live: RwLock<Live>,
}

#[derive(Debug)]
struct Live {
    rules: RuleSet,
    mode: Option<AutonomyMode>,
}

impl Governance {
    /// A session governed by the user's rules and, when one was declared, by a
    /// mode.
    #[must_use]
    pub fn new(
        tree: SessionTree,
        rules: RuleSet,
        mode: Option<AutonomyMode>,
        restorable: bool,
    ) -> Arc<Self> {
        Arc::new(Self {
            tree,
            restorable,
            live: RwLock::new(Live { rules, mode }),
        })
    }

    /// A flow with a posture of its own — deliberating, or writing the method's
    /// artifacts. No mode composes with it.
    #[must_use]
    pub fn fixed(tree: SessionTree, rules: RuleSet) -> Arc<Self> {
        Self::new(tree, rules, None, false)
    }

    /// The mode in force.
    #[must_use]
    pub fn mode(&self) -> Option<AutonomyMode> {
        self.read().mode
    }

    /// Decides a request, or says that a person has to.
    #[must_use]
    pub fn decide(&self, facts: &RequestFacts) -> RuleDecision {
        let asked = Asked::new(facts, &self.tree);
        let live = self.read();
        let written = live.rules.evaluate(&asked);
        if matches!(written, RuleDecision::Deny(_)) {
            return written;
        }
        if !asked.only_reads() && asked.any(|place| place.sealed) {
            return RuleDecision::Ask;
        }
        if live.mode == Some(AutonomyMode::Manual) {
            return RuleDecision::Ask;
        }
        if matches!(written, RuleDecision::Allow(_)) {
            return written;
        }
        match live.mode {
            Some(mode) if self.mode_grants(mode, &asked) => RuleDecision::Allow(mode_rule(mode)),
            _ => RuleDecision::Ask,
        }
    }

    /// What a mode grants over files of the tree. The list is the whole of it:
    /// a kind that is not here — a command, the network, a tool nobody
    /// classified — is a person's, in every mode.
    fn mode_grants(&self, mode: AutonomyMode, asked: &Asked<'_>) -> bool {
        if asked.facts.command.is_some() || !asked.contained() {
            return false;
        }
        let ordinary = !asked.any(|place| place.governs);
        let autonomous = mode == AutonomyMode::Autonomous;
        match asked.facts.tool.as_deref() {
            _ if mode == AutonomyMode::Manual => false,
            Some("read" | "search") => !asked.any(|place| place.secret),
            Some("edit") => ordinary,
            Some("delete") => autonomous && self.restorable && ordinary,
            // A move is contained when both of its ends are, and a call that
            // names one end has said nothing about the other.
            Some("move") => autonomous && self.restorable && ordinary && asked.places.len() > 1,
            _ => false,
        }
    }

    fn read(&self) -> std::sync::RwLockReadGuard<'_, Live> {
        self.live
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }
}

/// The provenance a mode-granted decision carries.
///
/// A decision has to say what decided it, and "the mode" is a different answer
/// from "a rule you wrote". Without this the ledger would attribute to the user
/// a grant they never configured.
fn mode_rule(mode: AutonomyMode) -> PermissionRule {
    PermissionRule {
        effect: PermissionRuleEffect::Allow,
        tool: Some(format!("mode:{}", mode.as_str())),
        command_prefix: None,
        path_prefix: None,
        scope: PermissionRuleScope::Project,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tree::tests::Scratch;

    fn request(tool: &str, command: Option<&str>, paths: &[String]) -> RequestFacts {
        RequestFacts {
            tool: Some(tool.into()),
            command: command.map(Into::into),
            path: paths.first().cloned(),
            more_paths: paths.iter().skip(1).cloned().collect(),
        }
    }

    fn command(command: &str) -> RequestFacts {
        request("execute", Some(command), &[])
    }

    fn rule(
        effect: PermissionRuleEffect,
        tool: Option<&str>,
        command: Option<&str>,
        path: Option<&str>,
    ) -> PermissionRule {
        PermissionRule {
            effect,
            tool: tool.map(Into::into),
            command_prefix: command.map(Into::into),
            path_prefix: path.map(Into::into),
            scope: PermissionRuleScope::Project,
        }
    }

    const ALLOW: PermissionRuleEffect = PermissionRuleEffect::Allow;
    const DENY: PermissionRuleEffect = PermissionRuleEffect::Deny;

    /// One scratch project and the question every test asks of it.
    struct Bench {
        scratch: Scratch,
        rules: Vec<PermissionRule>,
        restorable: bool,
    }

    impl Bench {
        fn new(tag: &str) -> Self {
            Self {
                scratch: Scratch::new(&format!("governance-{tag}")),
                rules: Vec::new(),
                restorable: true,
            }
        }

        fn with(mut self, rule: PermissionRule) -> Self {
            self.rules.push(rule);
            self
        }

        fn at(&self, path: &str) -> Vec<String> {
            vec![self.scratch.at(path)]
        }

        fn edit(&self, path: &str) -> RequestFacts {
            request("edit", None, &self.at(path))
        }

        fn decide(&self, mode: Option<AutonomyMode>, facts: &RequestFacts) -> RuleDecision {
            Governance::new(
                SessionTree::new(&self.scratch.repo(), None),
                RuleSet {
                    rules: self.rules.clone(),
                    diagnostics: vec![],
                },
                mode,
                self.restorable,
            )
            .decide(facts)
        }

        fn grants(&self, mode: Option<AutonomyMode>, facts: &RequestFacts) -> bool {
            matches!(self.decide(mode, facts), RuleDecision::Allow(_))
        }
    }

    const MANUAL: Option<AutonomyMode> = Some(AutonomyMode::Manual);
    const SEMI: Option<AutonomyMode> = Some(AutonomyMode::Semi);
    const AUTONOMOUS: Option<AutonomyMode> = Some(AutonomyMode::Autonomous);

    #[test]
    fn a_users_deny_outlives_every_mode() {
        // Scenario: El deny del usuario sobrevive a cualquier modo
        let bench = Bench::new("deny").with(rule(DENY, Some("edit"), None, None));
        for mode in [None, MANUAL, SEMI, AUTONOMOUS] {
            assert!(
                matches!(
                    bench.decide(mode, &bench.edit("src/main.rs")),
                    RuleDecision::Deny(_)
                ),
                "{mode:?} must not lift a refusal the user wrote down"
            );
        }
    }

    #[test]
    fn what_a_restore_cannot_undo_escalates_in_every_mode() {
        // Scenario: Lo irreversible escala aunque el modo sea autónomo
        let bench = Bench::new("irreversible");
        for mode in [None, MANUAL, SEMI, AUTONOMOUS] {
            for facts in [command("rm -rf /"), request("fetch", None, &[])] {
                assert_eq!(bench.decide(mode, &facts), RuleDecision::Ask, "{mode:?}");
            }
        }
    }

    #[test]
    fn a_rule_the_person_confirmed_grants_in_every_mode_but_manual() {
        // Scenario: Una regla del usuario concede también en semi y en autónomo
        let bench = Bench::new("rule").with(rule(ALLOW, None, Some("cargo test"), None));
        let test = command("cargo test --all");
        for mode in [None, SEMI, AUTONOMOUS] {
            let RuleDecision::Allow(by) = bench.decide(mode, &test) else {
                panic!("{mode:?} ignored a rule the person wrote")
            };
            assert_eq!(by.command_prefix.as_deref(), Some("cargo test"));
        }
        assert_eq!(bench.decide(MANUAL, &test), RuleDecision::Ask);
    }

    #[test]
    fn manual_takes_back_what_the_rules_would_have_granted() {
        // Scenario: Manual retira lo que las reglas concederían
        let bench = Bench::new("manual").with(rule(ALLOW, Some("edit"), None, None));
        assert!(bench.grants(None, &bench.edit("src/main.rs")));
        assert_eq!(
            bench.decide(MANUAL, &bench.edit("src/main.rs")),
            RuleDecision::Ask,
            "manual means ask me everything, including what I configured"
        );
    }

    #[test]
    fn nothing_outside_the_tree_is_granted_by_a_mode() {
        // Scenario: Fuera del árbol pregunta también en autónomo
        // Scenario: Semi concede solo lo contenido
        let bench = Bench::new("outside");
        for mode in [SEMI, AUTONOMOUS] {
            assert!(bench.grants(mode, &bench.edit("src/main.rs")), "{mode:?}");
            for outside in [
                bench.edit("../elsewhere"),
                bench.edit("src/../../elsewhere"),
                bench.edit("ghost/../../elsewhere"),
                request("edit", None, &[]),
                request("edit", None, &["src/main.rs".into()]),
                // Two files, one of them outside.
                request(
                    "edit",
                    None,
                    &[bench.scratch.at("src/a.rs"), bench.scratch.at("../b")],
                ),
            ] {
                assert_eq!(
                    bench.decide(mode, &outside),
                    RuleDecision::Ask,
                    "{mode:?} granted {outside:?}"
                );
            }
        }
    }

    #[test]
    fn a_tool_nobody_classified_is_not_granted_by_a_mode() {
        // Scenario: Una herramienta desconocida pregunta también en autónomo
        let bench = Bench::new("unknown");
        for mode in [SEMI, AUTONOMOUS] {
            for tool in ["other", "mcp__mail__send", "switch_mode"] {
                assert_eq!(
                    bench.decide(mode, &request(tool, None, &[])),
                    RuleDecision::Ask
                );
                assert_eq!(
                    bench.decide(mode, &request(tool, None, &bench.at("src/a"))),
                    RuleDecision::Ask,
                    "naming a file of the tree does not classify it"
                );
            }
        }
    }

    #[test]
    fn autonomous_deletes_only_what_can_be_restored() {
        // Scenario: Autónomo borra solo lo que se puede restaurar
        let mut bench = Bench::new("delete");
        let delete = request("delete", None, &bench.at("src/a.rs"));
        let ends = [bench.scratch.at("src/a.rs"), bench.scratch.at("src/b.rs")];
        let moved = request("move", None, &ends);
        assert!(bench.grants(AUTONOMOUS, &delete));
        assert!(bench.grants(AUTONOMOUS, &moved));
        assert!(!bench.grants(SEMI, &delete), "semi edits");
        assert!(
            !bench.grants(AUTONOMOUS, &request("move", None, &ends[..1])),
            "one end of a move says nothing about the other"
        );
        bench.restorable = false;
        assert!(!bench.grants(AUTONOMOUS, &delete));
        assert!(!bench.grants(AUTONOMOUS, &moved));
        assert!(
            bench.grants(AUTONOMOUS, &bench.edit("src/a.rs")),
            "edits flow"
        );
    }

    #[test]
    fn what_governs_the_agent_is_opened_only_by_a_rule_that_names_it() {
        // Scenario: Ningún modo escribe un gancho de git
        // Scenario: Una regla amplia no alcanza la configuración del agente
        // Scenario: Una regla que la nombra la concede
        let broad = rule(ALLOW, Some("edit"), None, None);
        let whole = rule(ALLOW, Some("edit"), None, Some("."));
        let bench = Bench::new("governs").with(broad).with(whole);
        for mode in [None, SEMI, AUTONOMOUS] {
            for path in [
                ".git/hooks/pre-commit",
                ".claude/settings.json",
                ".mcp.json",
                ".meltemi/harness/rules/a/RULE.md",
            ] {
                assert_eq!(
                    bench.decide(mode, &bench.edit(path)),
                    RuleDecision::Ask,
                    "{mode:?} wrote {path}"
                );
            }
            assert!(bench.grants(mode, &bench.edit("src/main.rs")));
        }
        let bench = bench.with(rule(ALLOW, Some("edit"), None, Some(".claude/agents/")));
        assert!(bench.grants(None, &bench.edit(".claude/agents/coder.md")));
        assert!(!bench.grants(None, &bench.edit(".claude/settings.json")));
    }

    #[test]
    fn nobody_but_a_person_writes_what_is_granted() {
        // Scenario: Nadie se concede permisos
        let bench = Bench::new("sealed")
            .with(rule(ALLOW, None, None, None))
            .with(rule(ALLOW, None, None, Some(".meltemi/permissions.toml")));
        for mode in [None, MANUAL, SEMI, AUTONOMOUS] {
            for path in [".meltemi/permissions.toml", ".meltemi/config.toml"] {
                assert_eq!(
                    bench.decide(mode, &bench.edit(path)),
                    RuleDecision::Ask,
                    "{mode:?} wrote {path}"
                );
            }
        }
    }

    #[test]
    fn a_grant_by_the_mode_is_attributed_to_the_mode() {
        // Scenario: Ningún modo omite el proxy
        let bench = Bench::new("provenance");
        let RuleDecision::Allow(by) = bench.decide(AUTONOMOUS, &bench.edit("src/a")) else {
            panic!("autonomous grants a contained edit")
        };
        assert_eq!(by.tool.as_deref(), Some("mode:autonomous"));
        // There are three modes, not four: one that skipped the proxy would have
        // to be added here first, which is the point of pinning the count.
        assert_eq!(AutonomyMode::ALL.len(), 3);
        assert_eq!(AutonomyMode::parse("bypass"), None);
        assert_eq!(AutonomyMode::parse("yolo"), None);
    }

    #[test]
    fn a_fixed_posture_composes_with_no_mode() {
        let scratch = Scratch::new("governance-fixed");
        let tree = SessionTree::new(&scratch.repo(), None);
        let deliberating = Governance::fixed(tree, RuleSet::deny_all());
        assert_eq!(deliberating.mode(), None);
        assert!(matches!(
            deliberating.decide(&request("edit", None, &[scratch.at("src/a.rs")])),
            RuleDecision::Deny(_)
        ));
    }
}
