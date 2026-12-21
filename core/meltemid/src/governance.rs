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
//!    with the command in front of them is that. A rule of the session comes
//!    after the written ones, so it never opens what a file refuses.
//! 5. **The mode grants by list**, and only over files it can prove are in the
//!    tree. What it does not know it does not grant.
//! 6. **Reading the project passes.** Knowing what is in it has no effect to
//!    approve, and asking about it spends the attention the next command needs.
//!    Files that usually hold secrets ask, and so does everything where the user
//!    said so.
//! 7. **Otherwise a person decides.**
//!
//! It is live: a rule made while deciding a request, and a change of mode,
//! govern from that moment in every session they reach. What does *not* reach a
//! live session is an edit of the rules file nobody decided — an agent can write
//! files.

use std::path::{Path, PathBuf};
use std::sync::{Arc, RwLock};

use serde_json::Value;

use meltemi_proto::{
    AutonomyMode, NoRuleReason, PermissionOption, PermissionPreview, PermissionRule,
    PermissionRuleEffect, PermissionRuleScope,
};

use crate::offers::{self, Offers};
use crate::permissions::{Asked, RequestFacts, RuleDecision, RuleSet, rule_matches};
use crate::tree::SessionTree;

/// The posture of one session: the rules that reach it, its autonomy, and the
/// tree both are read against.
#[derive(Debug)]
pub struct Governance {
    tree: SessionTree,
    /// The project whose rules reach this session.
    project: PathBuf,
    /// Whether a rule written in the tree outlives the session.
    keeps_rules: bool,
    /// Whether the flow carries a posture of its own, which no person's rule and
    /// no mode changes.
    fixed: bool,
    /// Whether what happens to the tree can be undone.
    restorable: bool,
    /// Whether reading the project asks too.
    reads_ask: bool,
    live: RwLock<Live>,
}

/// How a session starts out deciding on its own.
#[derive(Debug, Clone, Copy, Default)]
pub struct Posture {
    /// The declared mode, or none.
    pub mode: Option<AutonomyMode>,
    /// Whether what happens to the tree can be undone: deleting and moving are
    /// only granted by a mode where it can.
    pub restorable: bool,
    /// Whether reading the project asks too, because the user wants it to.
    pub reads_ask: bool,
}

#[derive(Debug)]
struct Live {
    /// The rules written in a file: as it was when the session opened, and those
    /// a person decided since.
    rules: RuleSet,
    /// The rules of this session alone.
    session: Vec<PermissionRule>,
    mode: Option<AutonomyMode>,
}

impl Live {
    /// Where the rules of a scope are kept.
    fn of(&mut self, scope: PermissionRuleScope) -> &mut Vec<PermissionRule> {
        match scope {
            PermissionRuleScope::Session => &mut self.session,
            PermissionRuleScope::Project | PermissionRuleScope::Global => &mut self.rules.rules,
        }
    }
}

/// What a person is shown about a request, and what they can make of it.
#[derive(Debug, Clone, Default)]
pub struct Described {
    /// The command, whole.
    pub command: Option<String>,
    /// The path, relative to the project when inside it.
    pub path: Option<String>,
    /// The other paths, in the same form.
    pub more_paths: Vec<String>,
    /// The change.
    pub preview: Option<PermissionPreview>,
    /// Whether it changes what an agent may do.
    pub governs: bool,
    /// The rules that can be made from it.
    pub offers: Offers,
    /// The narrowest mode, other than the one in force, that would have granted
    /// it.
    pub granted_by: Option<AutonomyMode>,
}

impl Governance {
    /// A session governed by the rules of `project` and of the user, from a
    /// posture. The tree is the project's or one of its lanes.
    #[must_use]
    pub fn new(tree: SessionTree, project: &Path, rules: RuleSet, posture: Posture) -> Arc<Self> {
        let keeps_rules = crate::worktrees::owning_project(tree.root()).is_none();
        Arc::new(Self {
            keeps_rules,
            ..Self::build(tree, project, rules, posture)
        })
    }

    /// A flow with a posture of its own — deliberating, or writing the method's
    /// artifacts. No mode composes with it and no live rule reaches it.
    #[must_use]
    pub fn fixed(tree: SessionTree, rules: RuleSet) -> Arc<Self> {
        let project = tree.root().to_path_buf();
        Arc::new(Self {
            fixed: true,
            ..Self::build(tree, &project, rules, Posture::default())
        })
    }

    fn build(tree: SessionTree, project: &Path, rules: RuleSet, posture: Posture) -> Self {
        Self {
            tree,
            project: project.to_path_buf(),
            keeps_rules: true,
            fixed: false,
            restorable: posture.restorable,
            reads_ask: posture.reads_ask,
            live: RwLock::new(Live {
                rules,
                session: Vec::new(),
                mode: posture.mode,
            }),
        }
    }

    /// The project whose rules reach this session.
    #[must_use]
    pub fn project(&self) -> &Path {
        &self.project
    }

    /// Whether the flow carries a posture of its own.
    #[must_use]
    pub const fn is_fixed(&self) -> bool {
        self.fixed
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
        if let Some(rule) = live.session.iter().find(|rule| rule_matches(rule, &asked)) {
            return RuleDecision::Allow(rule.clone());
        }
        match live.mode {
            Some(mode) if self.mode_grants(mode, &asked) => {
                RuleDecision::Allow(granted_by(&format!("mode:{}", mode.as_str())))
            }
            _ if !self.reads_ask && reads_the_project(&asked) => {
                RuleDecision::Allow(granted_by(PROJECT_READ))
            }
            _ => RuleDecision::Ask,
        }
    }

    /// What a person is shown about a request that came to them, and the rules
    /// they can make from it.
    #[must_use]
    pub fn describe(
        &self,
        facts: &RequestFacts,
        tool_call: &Value,
        options: &[PermissionOption],
    ) -> Described {
        let asked = Asked::new(facts, &self.tree);
        let mode = self.mode();
        // All of them: what is allowed is the call, not the file it names first.
        let mut paths = facts.paths().zip(&asked.places).map(|(named, place)| {
            place
                .as_ref()
                .and_then(|place| self.tree.relative(place))
                .filter(|relative| !relative.is_empty())
                .unwrap_or_else(|| named.to_string())
        });
        let path = paths.next();
        let more_paths = paths.filter(|more| Some(more) != path.as_ref()).collect();
        let offers = if self.fixed {
            Offers::none(NoRuleReason::FixedPosture)
        } else if mode == Some(AutonomyMode::Manual) && offers::can_be_refused(options) {
            Offers::none(NoRuleReason::Manual)
        } else {
            offers::for_request(&asked, options, &self.tree, self.keeps_rules)
        };
        let granted_by = [AutonomyMode::Semi, AutonomyMode::Autonomous]
            .into_iter()
            .filter(|_| !self.fixed && mode != Some(AutonomyMode::Manual))
            .find(|other| Some(*other) != mode && self.mode_grants(*other, &asked));
        Described {
            command: facts.command.clone(),
            path,
            more_paths,
            preview: offers::preview_of(tool_call),
            governs: asked.touches_what_governs(),
            offers,
            granted_by,
        }
    }

    /// Puts a rule in force. Whether it was not already.
    pub fn add(&self, rule: &PermissionRule) -> bool {
        let mut live = self.write();
        let rules = live.of(rule.scope);
        let new = !rules.contains(rule);
        if new {
            rules.push(rule.clone());
        }
        new
    }

    /// Takes a rule out of force in this session. Whether it was there.
    pub fn forget(&self, rule: &PermissionRule) -> bool {
        let mut live = self.write();
        let rules = live.of(rule.scope);
        let before = rules.len();
        rules.retain(|known| known != rule);
        rules.len() != before
    }

    /// Puts a mode in force, or none, and says which one was.
    pub fn set_mode(&self, mode: Option<AutonomyMode>) -> Option<AutonomyMode> {
        std::mem::replace(&mut self.write().mode, mode)
    }

    /// Every rule that reaches this session: its own first, then the project's,
    /// then the user's.
    #[must_use]
    pub fn rules(&self) -> Vec<PermissionRule> {
        let live = self.read();
        let written = |scope: PermissionRuleScope| {
            live.rules
                .rules
                .iter()
                .filter(move |rule| rule.scope == scope)
        };
        live.session
            .iter()
            .chain(written(PermissionRuleScope::Project))
            .chain(written(PermissionRuleScope::Global))
            .cloned()
            .collect()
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
            Some("read" | "search") => !self.reads_ask && reads_the_project(asked),
            // An edit of a folder is leave to write anywhere in it.
            Some("edit") => ordinary && !asked.any(|place| place.real.is_dir()),
            Some("delete") => autonomous && self.restorable && ordinary,
            // A move is contained when both of its ends are, and a call that
            // names one end has said nothing about the other.
            Some("move") => autonomous && self.restorable && ordinary && asked.places.len() > 1,
            _ => false,
        }
    }

    fn write(&self) -> std::sync::RwLockWriteGuard<'_, Live> {
        self.live
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    fn read(&self) -> std::sync::RwLockReadGuard<'_, Live> {
        self.live
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }
}

/// What decided a read of the project, as the ledger names it.
pub const PROJECT_READ: &str = "read:project";

/// Whether a request only reads, inside the tree, nothing that usually holds a
/// secret.
fn reads_the_project(asked: &Asked<'_>) -> bool {
    asked.only_reads() && asked.contained() && !asked.any(|place| place.secret)
}

/// The provenance of a decision no rule made: the mode, or the project's reads.
///
/// A decision has to say what decided it, and "the mode" is a different answer
/// from "a rule you wrote". Without this the ledger would attribute to the user
/// a grant they never configured.
fn granted_by(what: &str) -> PermissionRule {
    PermissionRule {
        effect: PermissionRuleEffect::Allow,
        tool: Some(what.to_string()),
        exact: false,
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
            exact: false,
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
        reads_ask: bool,
    }

    impl Bench {
        fn new(tag: &str) -> Self {
            Self {
                scratch: Scratch::new(&format!("governance-{tag}")),
                rules: Vec::new(),
                restorable: true,
                reads_ask: false,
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

        fn governance(&self, mode: Option<AutonomyMode>) -> Arc<Governance> {
            Governance::new(
                SessionTree::new(&self.scratch.repo(), None),
                &self.scratch.repo(),
                RuleSet {
                    rules: self.rules.clone(),
                    diagnostics: vec![],
                },
                Posture {
                    mode,
                    restorable: self.restorable,
                    reads_ask: self.reads_ask,
                },
            )
        }

        fn decide(&self, mode: Option<AutonomyMode>, facts: &RequestFacts) -> RuleDecision {
            self.governance(mode).decide(facts)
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
        // The count is pinned so that a mode cannot arrive without somebody
        // coming here to say what it does. The fourth came with the constitution
        // amended in writing, and it does not skip the proxy either.
        assert_eq!(AutonomyMode::ALL.len(), 4);
        assert_eq!(AutonomyMode::parse("bypass"), None);
        assert_eq!(AutonomyMode::parse("yolo"), None);
    }

    fn of_the_session(rule: PermissionRule) -> PermissionRule {
        PermissionRule {
            scope: PermissionRuleScope::Session,
            ..rule
        }
    }

    #[test]
    fn a_rule_of_the_session_governs_at_once_and_can_be_taken_back() {
        // Scenario: La segunda llamada ya no pregunta
        // Scenario: Retirar una regla devuelve la pregunta
        let governance = Bench::new("live").governance(None);
        let test = command("npm test");
        let rule = of_the_session(rule(ALLOW, Some("execute"), Some("npm test"), None));
        assert_eq!(governance.decide(&test), RuleDecision::Ask);
        assert!(governance.add(&rule));
        assert!(!governance.add(&rule));
        assert_eq!(governance.decide(&test), RuleDecision::Allow(rule.clone()));
        assert_eq!(
            governance.rules(),
            std::slice::from_ref(&rule),
            "and it is there once"
        );
        assert!(governance.forget(&rule));
        assert!(!governance.forget(&rule));
        assert_eq!(governance.decide(&test), RuleDecision::Ask);
    }

    #[test]
    fn a_rule_of_the_session_does_not_open_what_a_file_refuses() {
        // Scenario: Una regla de sesión no pisa un deny escrito
        let bench = Bench::new("session-deny").with(rule(DENY, None, Some("git push"), None));
        let governance = bench.governance(None);
        governance.add(&of_the_session(rule(ALLOW, None, Some("git"), None)));
        assert!(matches!(
            governance.decide(&command("git status")),
            RuleDecision::Allow(_)
        ));
        assert!(matches!(
            governance.decide(&command("git push origin main")),
            RuleDecision::Deny(_)
        ));
    }

    #[test]
    fn a_change_of_mode_governs_from_the_next_request() {
        // Scenario: Bajar la autonomía rige desde la siguiente
        let bench = Bench::new("mode").with(rule(ALLOW, Some("edit"), None, None));
        let governance = bench.governance(SEMI);
        let edit = bench.edit("src/a.rs");
        assert!(matches!(governance.decide(&edit), RuleDecision::Allow(_)));
        assert_eq!(governance.set_mode(MANUAL), SEMI);
        assert_eq!(governance.decide(&edit), RuleDecision::Ask);
        assert_eq!(governance.set_mode(None), MANUAL);
        assert!(matches!(governance.decide(&edit), RuleDecision::Allow(_)));
    }

    #[test]
    fn the_mode_that_would_have_granted_it_is_known() {
        // Scenario: No se ofrece lo que no ayudaría
        let bench = Bench::new("would");
        let would = |mode, facts: &RequestFacts| {
            bench
                .governance(mode)
                .describe(facts, &Value::Null, &[])
                .granted_by
        };
        let delete = request("delete", None, &bench.at("src/a.rs"));
        assert_eq!(would(None, &bench.edit("src/a.rs")), SEMI);
        assert_eq!(would(None, &delete), AUTONOMOUS);
        assert_eq!(would(SEMI, &delete), AUTONOMOUS);
        assert_eq!(would(None, &command("cargo test")), None);
        assert_eq!(would(None, &bench.edit("../outside")), None);
        assert_eq!(
            would(MANUAL, &bench.edit("src/a.rs")),
            None,
            "who asked to be asked is not asked to stop"
        );
    }

    #[test]
    fn reading_the_project_does_not_ask() {
        // Scenario: Buscar en el proyecto no pregunta
        // Scenario: Leer un archivo de secretos pregunta
        // Scenario: Leer fuera del proyecto pregunta
        // Scenario: Sin modo, la resolución es la de siempre
        let mut bench = Bench::new("reads");
        let search = request(
            "search",
            None,
            &[bench.scratch.repo().display().to_string()],
        );
        let read = |path: &str| request("read", None, &bench.at(path));
        let settings = read(".claude/settings.json");
        let secret = read(".env");
        let outside = read("../elsewhere");
        for mode in [None, SEMI, AUTONOMOUS] {
            for inside in [&search, &read("src/main.rs"), &settings] {
                assert!(
                    bench.grants(mode, inside),
                    "{mode:?} asked about {inside:?}"
                );
            }
            for asks in [&secret, &outside, &request("read", None, &[])] {
                assert_eq!(bench.decide(mode, asks), RuleDecision::Ask, "{asks:?}");
            }
            assert_eq!(
                bench.decide(mode, &request("read", Some("cat x"), &bench.at("src/a"))),
                RuleDecision::Ask,
                "a command is a command, whatever it calls itself"
            );
        }
        let RuleDecision::Allow(by) = bench.decide(None, &search) else {
            panic!("a search of the project passes")
        };
        assert_eq!(by.tool.as_deref(), Some(PROJECT_READ), "and it says why");
        assert_eq!(bench.decide(MANUAL, &search), RuleDecision::Ask);
        assert!(
            !bench.grants(None, &bench.edit("src/main.rs")),
            "with no mode an edit is still a person's"
        );
        bench.reads_ask = true;
        for mode in [None, SEMI, AUTONOMOUS] {
            assert_eq!(bench.decide(mode, &search), RuleDecision::Ask);
        }
        let refusing = bench.with(rule(DENY, Some("search"), None, None));
        assert!(matches!(
            refusing.decide(None, &search),
            RuleDecision::Deny(_)
        ));
    }

    #[test]
    fn a_fixed_posture_composes_with_no_mode() {
        let scratch = Scratch::new("governance-fixed");
        let tree = SessionTree::new(&scratch.repo(), None);
        let deliberating = Governance::fixed(tree, RuleSet::deny_all());
        assert_eq!(deliberating.mode(), None);
        assert_eq!(
            deliberating
                .describe(&command("ls"), &Value::Null, &[])
                .offers
                .none,
            Some(NoRuleReason::FixedPosture)
        );
        assert!(matches!(
            deliberating.decide(&request("edit", None, &[scratch.at("src/a.rs")])),
            RuleDecision::Deny(_)
        ));
    }

    #[test]
    fn a_folder_that_governs_is_not_moved_nor_written_whole() {
        // Scenario: Mover una carpeta al sitio de lo que gobierna pregunta
        let bench = Bench::new("folders");
        let repo = bench.scratch.repo();
        for folder in ["tmp", ".meltemi", "packages/web/.claude", "packages/api"] {
            std::fs::create_dir_all(repo.join(folder)).expect("a folder");
        }
        let moves = |from: &str, to: &str| {
            request(
                "move",
                None,
                &[bench.scratch.at(from), bench.scratch.at(to)],
            )
        };
        for asks in [
            moves("tmp", ".meltemi"),
            moves(".meltemi", "tmp2"),
            moves("packages/web", "web"),
            request("delete", None, &bench.at(".meltemi")),
            request("delete", None, &bench.at("packages")),
            request("delete", None, &[repo.display().to_string()]),
        ] {
            assert_eq!(
                bench.decide(AUTONOMOUS, &asks),
                RuleDecision::Ask,
                "{asks:?}"
            );
        }
        assert!(bench.grants(AUTONOMOUS, &moves("tmp", "tmp2")));
        assert!(bench.grants(
            AUTONOMOUS,
            &request("delete", None, &bench.at("packages/api"))
        ));
        // Leave to write anywhere in a folder is more than an edit.
        assert_eq!(
            bench.decide(SEMI, &bench.edit("packages/api")),
            RuleDecision::Ask
        );
        assert!(bench.grants(SEMI, &bench.edit("packages/api/a.rs")));
    }

    #[test]
    fn the_folder_a_command_runs_in_is_not_what_it_writes() {
        let bench = Bench::new("runs-in").with(rule(ALLOW, None, Some("cargo test"), None));
        let repo = bench.scratch.repo();
        std::fs::create_dir_all(repo.join(".git")).expect("a folder");
        let root = [repo.display().to_string()];
        let test = request("execute", Some("cargo test --all"), &root);
        for mode in [None, SEMI, AUTONOMOUS] {
            assert!(bench.grants(mode, &test), "{mode:?}");
        }
        let said = |facts: &RequestFacts| {
            bench
                .governance(None)
                .describe(facts, &Value::Null, &[])
                .governs
        };
        // Nor is a person warned of a folder a tool may only be looking at.
        assert!(!said(&test));
        assert!(!said(&request("other", None, &root)));
        assert!(said(&request("other", None, &bench.at(".git/config"))));
        assert!(said(&request("delete", None, &root)));
    }

    #[test]
    fn a_person_sees_every_path_they_allow() {
        // Scenario: Se ven todas las rutas que se permiten
        let bench = Bench::new("every-path");
        let both = [
            bench.scratch.at("src/a.rs"),
            bench.scratch.at(".git/hooks/pre-commit"),
        ];
        let described =
            bench
                .governance(None)
                .describe(&request("move", None, &both), &Value::Null, &[]);
        assert_eq!(described.path.as_deref(), Some("src/a.rs"));
        assert_eq!(described.more_paths, [".git/hooks/pre-commit"]);
        assert!(described.governs);
    }

    #[test]
    fn a_search_for_secrets_asks_like_reading_them() {
        // Scenario: Un patrón que nombra secretos pregunta
        let bench = Bench::new("patterns");
        let search = |pattern: &str| {
            request(
                "search",
                None,
                &[bench.scratch.at(""), bench.scratch.at(pattern)],
            )
        };
        for ordinary in ["**/*.ts", "src/*.{ts,tsx}", "*", "environment.ts"] {
            assert!(bench.grants(None, &search(ordinary)), "{ordinary}");
        }
        for secret in [
            ".env",
            "**/.env",
            ".env*",
            "*.pem",
            "**/*.{crt,key}",
            "id_rsa*",
        ] {
            assert_eq!(
                bench.decide(None, &search(secret)),
                RuleDecision::Ask,
                "{secret}"
            );
        }
        assert_eq!(bench.decide(None, &search("../../**")), RuleDecision::Ask);
    }
}
