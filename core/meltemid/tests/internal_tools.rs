// SPDX-License-Identifier: Apache-2.0

//! What a session decides about a tool of the agent's own
//! (herramientas-internas-del-agente D4), row by row of the design's table and
//! with requests written by hand, as they arrive on the wire.
//!
//! | Request | manual | none | semi | autonomous |
//! |---|---|---|---|---|
//! | An internal tool of the list | asks | **passes** | **passes** | **passes** |
//! | The same, under a written `deny` that reaches it | denies | denies | denies | denies |
//! | The same, with `internal-tools = "ask"` | asks | asks | asks | asks |
//! | Marked, with a command or a path | asks | as that command or path | same | same |
//! | Marked by an agent with no adapter of Meltemi's | asks | asks | asks | asks |
//! | A tool the adapter does not know | asks | asks | asks | asks |
//! | A question the agent asks | a person answers it, in every mode |
//!
//! The engine is driven through what the daemon itself calls: the facts read
//! from the call, and [`Governance::decide`]. The last row is not the engine's
//! to refuse — a question never reaches it — so it is walked through the queue
//! here and through the bridge in `e2e_herramientas_internas`.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use serde_json::{Value, json};

use meltemi_proto::{
    AutonomyMode, AutonomyUntil, InternalTools, PermissionOption, PermissionOptionKind,
    PermissionRule, PermissionRuleEffect, PermissionRuleScope,
};
use meltemid::governance::{Governance, INTERNAL, Internals, MODE_FULL, PROJECT_READ, Posture};
use meltemid::pending::{NewRequest, PendingQueue};
use meltemid::permissions::{RequestFacts, RuleDecision, RuleSet};
use meltemid::tree::SessionTree;

const MANUAL: Option<AutonomyMode> = Some(AutonomyMode::Manual);
const SEMI: Option<AutonomyMode> = Some(AutonomyMode::Semi);
const AUTONOMOUS: Option<AutonomyMode> = Some(AutonomyMode::Autonomous);

/// The four columns of the table.
const COLUMNS: [Option<AutonomyMode>; 4] = [MANUAL, None, SEMI, AUTONOMOUS];
/// The three in which the internal tool passes.
const PASSING: [Option<AutonomyMode>; 3] = [None, SEMI, AUTONOMOUS];

/// A session piloted by an adapter that travels with Meltemi.
const OWN: Internals = Internals {
    own_adapter: true,
    ask: false,
};

/// A project of this test's own, removed when it goes out of scope.
struct Project(PathBuf);

impl Project {
    fn new(tag: &str) -> Self {
        let dir =
            std::env::temp_dir().join(format!("meltemi-internal-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("repo/src")).expect("a project");
        std::fs::create_dir_all(dir.join("repo/.meltemi")).expect("its .meltemi");
        std::fs::write(dir.join("repo/src/main.rs"), "fn main() {}\n").expect("a file");
        Self(dir)
    }

    fn root(&self) -> PathBuf {
        self.0.join("repo")
    }

    fn at(&self, relative: &str) -> String {
        self.root().join(relative).display().to_string()
    }

    /// A session of a person in this project.
    fn session(
        &self,
        mode: Option<AutonomyMode>,
        rules: &[PermissionRule],
        internals: Internals,
    ) -> Arc<Governance> {
        Governance::new(
            SessionTree::new(&self.root(), None),
            &self.root(),
            RuleSet {
                rules: rules.to_vec(),
                diagnostics: vec![],
            },
            Posture {
                mode,
                restorable: true,
                internals,
                ..Posture::default()
            },
        )
    }

    fn decide(
        &self,
        mode: Option<AutonomyMode>,
        rules: &[PermissionRule],
        internals: Internals,
        call: &Value,
    ) -> RuleDecision {
        self.session(mode, rules, internals)
            .decide(&RequestFacts::from_tool_call(call))
    }
}

impl Drop for Project {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// The measured case, as the adapter of the session relays it: the tool by its
/// name, its arguments as they came, the kind nobody could give it, and the
/// mark beside the kind. Nothing shown and no place.
fn tool_search() -> Value {
    marked(
        "other",
        json!({ "query": "select:Read,Edit,Grep", "max_results": 5 }),
    )
}

fn marked(kind: &str, input: Value) -> Value {
    json!({
        "toolCallId": "toolu_internal",
        "kind": kind,
        "status": "pending",
        "title": "ToolSearch",
        "rawInput": input,
        "_meta": { "meltemi": { "internal": true } },
    })
}

fn rule(
    effect: PermissionRuleEffect,
    tool: Option<&str>,
    command: Option<&str>,
    path: Option<&str>,
    scope: PermissionRuleScope,
) -> PermissionRule {
    PermissionRule {
        effect,
        tool: tool.map(Into::into),
        command_prefix: command.map(Into::into),
        exact: false,
        path_prefix: path.map(Into::into),
        scope,
    }
}

const ALLOW: PermissionRuleEffect = PermissionRuleEffect::Allow;
const DENY: PermissionRuleEffect = PermissionRuleEffect::Deny;
const PROJECT: PermissionRuleScope = PermissionRuleScope::Project;
const GLOBAL: PermissionRuleScope = PermissionRuleScope::Global;

/// What granted a request, as the ledger names it: the provenance of a
/// decision no rule of a person made.
fn granted_by(decision: &RuleDecision) -> Option<&str> {
    match decision {
        RuleDecision::Allow(rule) => rule.tool.as_deref(),
        _ => None,
    }
}

#[test]
fn an_internal_tool_of_the_list_passes_in_every_mode_but_manual() {
    // Scenario: Una herramienta interna pasa sin preguntar y deja rastro
    // Scenario: Manual pregunta también por una herramienta interna
    // Scenario: Sin modo, la resolución es la de siempre
    let project = Project::new("row-1");
    let call = tool_search();
    assert_eq!(project.decide(MANUAL, &[], OWN, &call), RuleDecision::Ask);
    for mode in PASSING {
        let decision = project.decide(mode, &[], OWN, &call);
        assert_eq!(
            granted_by(&decision),
            Some(INTERNAL),
            "{mode:?}: it passes, and the ledger says why: {decision:?}"
        );
        let RuleDecision::Allow(by) = decision else {
            unreachable!()
        };
        // A provenance of its own: not a rule about a command or a path, not a
        // mode, not the read of the project.
        assert_eq!((by.command_prefix, by.path_prefix), (None, None));
        assert_ne!(INTERNAL, PROJECT_READ);
        assert!(!INTERNAL.starts_with("mode:"));
    }
}

#[test]
fn a_written_deny_that_reaches_it_denies_in_every_mode() {
    // Scenario: Un deny escrito alcanza a la herramienta interna
    let project = Project::new("row-2");
    let call = tool_search();
    for refusal in [
        // Every tool nobody classified: the mark does not change the kind.
        rule(DENY, Some("other"), None, None, PROJECT),
        rule(DENY, Some("other"), None, None, GLOBAL),
        // And everything.
        rule(DENY, None, None, None, PROJECT),
    ] {
        for mode in COLUMNS {
            let decision = project.decide(mode, std::slice::from_ref(&refusal), OWN, &call);
            assert!(
                matches!(decision, RuleDecision::Deny(_)),
                "{mode:?} under {refusal:?}: {decision:?}"
            );
        }
        // Nor does the mode that grants everything else lift it.
        let full = project.session(None, std::slice::from_ref(&refusal), OWN);
        full.enter_full(AutonomyUntil::Session).expect("entered");
        assert!(matches!(
            full.decide(&RequestFacts::from_tool_call(&call)),
            RuleDecision::Deny(_)
        ));
    }

    // A call that gives no kind is not reached by a refusal of `other`, which
    // is how rules have always read one. It is not granted either: the step
    // is for a kind that is `other` as it arrived.
    let mut no_kind = tool_search();
    no_kind.as_object_mut().expect("a call").remove("kind");
    let refusal = rule(DENY, Some("other"), None, None, PROJECT);
    for mode in COLUMNS {
        assert_eq!(
            project.decide(mode, std::slice::from_ref(&refusal), OWN, &no_kind),
            RuleDecision::Ask,
            "{mode:?}"
        );
        assert_eq!(project.decide(mode, &[], OWN, &no_kind), RuleDecision::Ask);
    }
    // And a refusal written under the tool's own name is not answered for.
    let by_name = rule(DENY, Some("ToolSearch"), None, None, GLOBAL);
    for mode in COLUMNS {
        assert_eq!(
            project.decide(mode, std::slice::from_ref(&by_name), OWN, &call),
            RuleDecision::Ask,
            "{mode:?}"
        );
    }
}

#[test]
fn asking_for_the_question_back_asks_in_every_mode() {
    // Scenario: Pedir que las internas pregunten devuelve la pregunta
    let project = Project::new("row-3");
    let asking = Internals {
        own_adapter: true,
        ask: true,
    };
    for mode in COLUMNS {
        assert_eq!(
            project.decide(mode, &[], asking, &tool_search()),
            RuleDecision::Ask,
            "{mode:?}"
        );
    }
}

#[test]
fn a_marked_request_with_a_command_is_decided_as_that_command() {
    // Scenario: Una interna que trae un comando es un comando
    let project = Project::new("row-4-command");
    let runs = marked("other", json!({ "command": "cargo test --all" }));
    // With no rule a command asks, in every mode a list offers.
    for mode in COLUMNS {
        assert_eq!(
            project.decide(mode, &[], OWN, &runs),
            RuleDecision::Ask,
            "{mode:?}"
        );
    }
    // With a rule it is the rule that grants it, and the ledger says so.
    let allowed = [rule(ALLOW, None, Some("cargo test"), None, PROJECT)];
    assert_eq!(
        project.decide(MANUAL, &allowed, OWN, &runs),
        RuleDecision::Ask
    );
    for mode in PASSING {
        let RuleDecision::Allow(by) = project.decide(mode, &allowed, OWN, &runs) else {
            panic!("{mode:?} ignored the rule a person wrote");
        };
        assert_eq!(by.command_prefix.as_deref(), Some("cargo test"), "{mode:?}");
    }
    // And a refusal of commands refuses it, whatever kind it gives itself.
    let refused = [rule(DENY, Some("execute"), None, None, PROJECT)];
    for mode in COLUMNS {
        assert!(
            matches!(
                project.decide(mode, &refused, OWN, &runs),
                RuleDecision::Deny(_)
            ),
            "{mode:?}"
        );
    }
}

#[test]
fn a_marked_request_with_a_path_is_decided_as_that_path() {
    // Scenario: Una interna que trae un comando es un comando
    let project = Project::new("row-4-path");
    let inside = project.at("src/main.rs");

    // A tool nobody classified that names a file asks, as it did unmarked.
    let names = marked("other", json!({ "path": inside }));
    for mode in COLUMNS {
        assert_eq!(
            project.decide(mode, &[], OWN, &names),
            RuleDecision::Ask,
            "{mode:?}"
        );
    }

    // A read of the project passes as a read of the project, not as internal.
    let mut reads = marked("read", json!({}));
    reads["locations"] = json!([{ "path": inside }]);
    assert_eq!(project.decide(MANUAL, &[], OWN, &reads), RuleDecision::Ask);
    for mode in PASSING {
        let decision = project.decide(mode, &[], OWN, &reads);
        let by = granted_by(&decision).expect("a contained read passes");
        assert_ne!(by, INTERNAL, "{mode:?}: {decision:?}");
    }
    assert_eq!(
        granted_by(&project.decide(None, &[], OWN, &reads)),
        Some(PROJECT_READ)
    );

    // An edit is granted by the mode that grants edits, and by no other.
    let mut edits = marked("edit", json!({}));
    edits["locations"] = json!([{ "path": inside }]);
    for mode in [MANUAL, None] {
        assert_eq!(
            project.decide(mode, &[], OWN, &edits),
            RuleDecision::Ask,
            "{mode:?}"
        );
    }
    assert_eq!(
        granted_by(&project.decide(SEMI, &[], OWN, &edits)),
        Some("mode:semi")
    );
    assert_eq!(
        granted_by(&project.decide(AUTONOMOUS, &[], OWN, &edits)),
        Some("mode:autonomous")
    );

    // A refusal by path reaches it, and a file that says what is granted asks.
    let refused = [rule(DENY, None, None, Some("src/"), PROJECT)];
    let sealed = marked(
        "other",
        json!({ "path": project.at(".meltemi/permissions.toml") }),
    );
    for mode in COLUMNS {
        assert!(
            matches!(
                project.decide(mode, &refused, OWN, &names),
                RuleDecision::Deny(_)
            ),
            "{mode:?}"
        );
        assert_eq!(
            project.decide(mode, &[], OWN, &sealed),
            RuleDecision::Ask,
            "{mode:?}"
        );
    }
}

#[test]
fn a_mark_from_an_agent_with_no_adapter_of_meltemis_asks_in_every_mode() {
    // Scenario: Un agente no se declara interno a sí mismo
    let project = Project::new("row-5");
    for nobody in [
        Internals::default(),
        Internals {
            own_adapter: false,
            ask: true,
        },
    ] {
        for mode in COLUMNS {
            assert_eq!(
                project.decide(mode, &[], nobody, &tool_search()),
                RuleDecision::Ask,
                "{mode:?} {nobody:?}"
            );
        }
    }
}

#[test]
fn a_tool_the_adapter_does_not_know_asks_in_every_mode() {
    // Scenario: Una herramienta desconocida pregunta también en autónomo
    let project = Project::new("row-6");
    let mut unknown = tool_search();
    unknown
        .as_object_mut()
        .expect("a call")
        .remove("_meta")
        .expect("it carried the mark");
    // Nor one that says of itself what only an adapter may say of it.
    let mut self_described = unknown.clone();
    self_described["rawInput"]["internal"] = json!(true);
    self_described["title"] = json!("internal");
    for call in [unknown, self_described] {
        for mode in COLUMNS {
            assert_eq!(
                project.decide(mode, &[], OWN, &call),
                RuleDecision::Ask,
                "{mode:?}: {call}"
            );
        }
    }
}

fn options(kinds: &[PermissionOptionKind]) -> Vec<PermissionOption> {
    kinds
        .iter()
        .enumerate()
        .map(|(index, kind)| PermissionOption {
            option_id: format!("option-{index}"),
            name: format!("Option {index}"),
            kind: *kind,
        })
        .collect()
}

#[tokio::test]
async fn a_question_of_the_agent_is_never_settled_for_being_marked() {
    // The last row: a request with no way to refuse is the agent's question,
    // and a change of mode does not answer it for carrying the mark.
    let project = Project::new("row-7");
    let governance = project.session(MANUAL, &[], OWN);
    let queue = PendingQueue::default();
    let call = tool_search();
    let facts = RequestFacts::from_tool_call(&call);
    let waiting = |options: Vec<PermissionOption>| NewRequest {
        session_id: "s-1".into(),
        tool: "other".into(),
        summary: "ToolSearch".into(),
        described: governance.describe(&facts, &call, &options),
        facts: facts.clone(),
        options,
        deadline: None,
    };
    let question = options(&[
        PermissionOptionKind::AllowOnce,
        PermissionOptionKind::AllowOnce,
    ]);
    let request = options(&[
        PermissionOptionKind::AllowOnce,
        PermissionOptionKind::RejectOnce,
    ]);
    let (_question_id, _question_rx) = queue.register(waiting(question)).await;
    let (_request_id, request_rx) = queue.register(waiting(request)).await;

    // While the session asks about everything, both wait.
    assert_eq!(queue.settle("s-1", &governance).await, 0);
    // Out of manual the request passes, and the question is still a person's.
    governance.set_mode(None);
    assert_eq!(queue.settle("s-1", &governance).await, 1);
    let resolved = request_rx.await.expect("resolved");
    assert_eq!(
        resolved.rule.and_then(|rule| rule.tool).as_deref(),
        Some(INTERNAL)
    );
    let left = queue.snapshot().await;
    assert_eq!(left.len(), 1, "the question waits for its person: {left:?}");
    assert!(
        left[0]
            .options
            .iter()
            .all(|option| option.kind == PermissionOptionKind::AllowOnce)
    );
}

// Scenario: rules dice que un flujo que deniega todo las deniega
#[test]
fn a_flow_with_a_posture_of_its_own_keeps_its_own_rules() {
    let project = Project::new("fixed");
    let tree = || SessionTree::new(&project.root(), None);
    let facts = RequestFacts::from_tool_call(&tool_search());

    // One that refuses everything refuses this too, and says so of itself.
    let deliberating = Governance::fixed(tree(), RuleSet::deny_all(), OWN);
    assert!(matches!(deliberating.decide(&facts), RuleDecision::Deny(_)));
    assert_eq!(deliberating.internal_tools(), InternalTools::Deny);

    // One that writes the method's artifacts passes it, as it passes a read.
    let authoring = |internals| {
        Governance::fixed(
            tree(),
            RuleSet::allow_writes_under(&project.at(".meltemi")),
            internals,
        )
    };
    assert_eq!(granted_by(&authoring(OWN).decide(&facts)), Some(INTERNAL));
    assert_eq!(authoring(OWN).internal_tools(), InternalTools::Pass);
    assert_eq!(
        authoring(Internals::default()).internal_tools(),
        InternalTools::AskAgent
    );
    // On the same terms as any other session: whose word, and the switch.
    assert_eq!(
        authoring(Internals::default()).decide(&facts),
        RuleDecision::Ask
    );
    assert_eq!(
        authoring(Internals {
            own_adapter: true,
            ask: true
        })
        .decide(&facts),
        RuleDecision::Ask
    );
}

#[test]
fn a_rule_a_person_wrote_is_the_more_exact_answer() {
    // The step comes after the person's rules: what they allowed by hand is
    // attributed to them, and what the session was told to ask about is asked.
    let project = Project::new("order");
    let call = tool_search();
    let written = [rule(ALLOW, Some("other"), None, None, GLOBAL)];
    for mode in PASSING {
        let RuleDecision::Allow(by) = project.decide(mode, &written, OWN, &call) else {
            panic!("{mode:?}");
        };
        assert_eq!(by.tool.as_deref(), Some("other"), "{mode:?}");
        assert_eq!(by.scope, GLOBAL);
    }
    assert_eq!(
        project.decide(MANUAL, &written, OWN, &call),
        RuleDecision::Ask
    );
}

#[test]
fn the_mode_in_force_decides_from_the_moment_it_changes() {
    let project = Project::new("live");
    let facts = RequestFacts::from_tool_call(&tool_search());
    let session = project.session(None, &[], OWN);
    assert_eq!(granted_by(&session.decide(&facts)), Some(INTERNAL));
    session.set_mode(MANUAL);
    assert_eq!(session.decide(&facts), RuleDecision::Ask);
    session.set_mode(AUTONOMOUS);
    assert_eq!(granted_by(&session.decide(&facts)), Some(INTERNAL));

    // The mode that stops asking grants it by its own rule and under its own
    // name, with or without the switch: it does not need this step.
    for internals in [
        OWN,
        Internals::default(),
        Internals {
            own_adapter: true,
            ask: true,
        },
    ] {
        let full = project.session(MANUAL, &[], internals);
        full.enter_full(AutonomyUntil::Session).expect("entered");
        assert_eq!(granted_by(&full.decide(&facts)), Some(MODE_FULL));
        // Held because a person asked the turn to stop, it is the mode the
        // session goes back to that decides: here, the one that asks.
        full.stop_turn();
        assert_eq!(full.decide(&facts), RuleDecision::Ask, "{internals:?}");
    }
}

#[test]
fn every_way_a_marked_request_can_be_more_than_it_says_asks() {
    // What the engine cannot tell is not granted for carrying the mark. Each
    // of these is walked on its own where the facts are read
    // (`permissions::tests`); here they go through the whole decision, in the
    // mode that grants the most a list can.
    let project = Project::new("more");
    std::fs::write(project.root().join("LICENSE"), "x").expect("a file");
    let with = |field: &str, value: Value| {
        let mut call = tool_search();
        call[field] = value;
        call
    };
    let cases = [
        // A command under another kind, and one the engine does not read.
        marked("execute", json!({ "query": "select:Read" })),
        marked("fetch", json!({ "query": "select:Read" })),
        marked("other", json!({ "options": { "command": "ls" } })),
        marked("other", json!({ "args": ["publish"] })),
        // A path in an argument the engine does not read, and an odd spelling.
        marked("other", json!({ "query": "src/main.rs" })),
        marked("other", json!({ "query": "~" })),
        marked("other", json!({ "query": "C:" })),
        marked("other", json!({ "query": "notes.txt:stream" })),
        marked("other", json!({ "target": "LICENSE" })),
        marked("other", json!({ "options": { "path": "notes" } })),
        // An unresolved path.
        marked("other", json!({ "path": "ghost/../../elsewhere" })),
        // An address.
        marked("other", json!({ "query": "https://example.com" })),
        marked("other", json!({ "query": "localhost:8080" })),
        // Arguments nobody could read whole, and something it does.
        with("rawInput", json!("select:Read")),
        with("locations", json!([{ "line": 1 }])),
        with(
            "content",
            json!([{ "type": "terminal", "terminalId": "term-1" }]),
        ),
        // A mark that is not the mark.
        with("_meta", json!({ "meltemi": { "internal": "true" } })),
    ];
    for call in &cases {
        for mode in COLUMNS {
            assert_eq!(
                project.decide(mode, &[], OWN, call),
                RuleDecision::Ask,
                "{mode:?}: {call}"
            );
        }
    }
    // A missing tree: nobody knows where the agent works.
    let gone = project.root().join("gone");
    let nowhere = Governance::new(
        SessionTree::new(&gone, None),
        Path::new(&gone),
        RuleSet::default(),
        Posture {
            internals: OWN,
            ..Posture::default()
        },
    );
    assert_eq!(
        nowhere.decide(&RequestFacts::from_tool_call(&tool_search())),
        RuleDecision::Ask
    );
}

#[test]
fn a_session_says_what_it_does_with_them_and_why_it_asks() {
    let project = Project::new("says");
    let asking = Internals {
        own_adapter: true,
        ask: true,
    };
    let nobody_and_asking = Internals {
        own_adapter: false,
        ask: true,
    };
    for (internals, mode, does) in [
        (OWN, None, InternalTools::Pass),
        (OWN, SEMI, InternalTools::Pass),
        (OWN, AUTONOMOUS, InternalTools::Pass),
        (OWN, MANUAL, InternalTools::AskManual),
        // A file that asks is the reason in every mode and whoever pilots the
        // agent: leaving manual would not make them pass.
        (asking, None, InternalTools::AskConfig),
        (asking, MANUAL, InternalTools::AskConfig),
        (asking, AUTONOMOUS, InternalTools::AskConfig),
        (nobody_and_asking, SEMI, InternalTools::AskConfig),
        // And with nobody's word to take, no mode would.
        (Internals::default(), None, InternalTools::AskAgent),
        (Internals::default(), MANUAL, InternalTools::AskAgent),
    ] {
        let session = project.session(mode, &[], internals);
        assert_eq!(session.internal_tools(), does, "{internals:?} {mode:?}");
        // What it says is what it does.
        let passes = matches!(
            session.decide(&RequestFacts::from_tool_call(&tool_search())),
            RuleDecision::Allow(_)
        );
        assert_eq!(
            passes,
            does == InternalTools::Pass,
            "{internals:?} {mode:?}"
        );

        // In the mode that stops asking everything that reaches it passes,
        // these with the rest; held, it is the mode it goes back to that says.
        session.enter_full(AutonomyUntil::Session).expect("entered");
        assert_eq!(session.internal_tools(), InternalTools::Pass);
        session.stop_turn();
        assert_eq!(session.internal_tools(), does, "{internals:?} {mode:?}");
    }
}

#[test]
fn a_session_whose_rules_refuse_these_tools_says_that_they_are_denied() {
    // A written deny wins over everything, and what the session says of itself
    // follows what it does: in every mode, whoever pilots it, switch or not.
    let project = Project::new("says-deny");
    let facts = RequestFacts::from_tool_call(&tool_search());
    for refusal in [
        rule(DENY, Some("other"), None, None, GLOBAL),
        rule(DENY, None, None, None, PROJECT),
    ] {
        for mode in COLUMNS {
            for internals in [
                OWN,
                Internals::default(),
                Internals {
                    own_adapter: true,
                    ask: true,
                },
            ] {
                let session = project.session(mode, std::slice::from_ref(&refusal), internals);
                assert_eq!(session.internal_tools(), InternalTools::Deny, "{mode:?}");
                assert!(matches!(session.decide(&facts), RuleDecision::Deny(_)));
                session.enter_full(AutonomyUntil::Session).expect("entered");
                assert_eq!(session.internal_tools(), InternalTools::Deny);
            }
        }
    }
    // A refusal of something else is not a refusal of these.
    for other in [
        rule(DENY, Some("execute"), None, None, GLOBAL),
        rule(DENY, Some("other"), None, Some("src/"), PROJECT),
        rule(DENY, None, Some("rm"), None, PROJECT),
    ] {
        let session = project.session(None, std::slice::from_ref(&other), OWN);
        assert_eq!(session.internal_tools(), InternalTools::Pass, "{other:?}");
    }
}

#[tokio::test]
async fn the_grant_is_said_once_or_not_at_all() {
    // The step answers with the agent's "allow once". A request that offers no
    // such answer is not granted on a yes that would last.
    let project = Project::new("once");
    let governance = project.session(None, &[], OWN);
    let facts = RequestFacts::from_tool_call(&tool_search());
    for (kinds, granted) in [
        (
            vec![
                PermissionOptionKind::AllowOnce,
                PermissionOptionKind::RejectOnce,
            ],
            true,
        ),
        (
            vec![
                PermissionOptionKind::AllowAlways,
                PermissionOptionKind::AllowOnce,
                PermissionOptionKind::RejectAlways,
            ],
            true,
        ),
        (
            vec![
                PermissionOptionKind::AllowAlways,
                PermissionOptionKind::RejectOnce,
            ],
            false,
        ),
        (vec![PermissionOptionKind::RejectOnce], false),
        // A question: no way to refuse it.
        (
            vec![
                PermissionOptionKind::AllowOnce,
                PermissionOptionKind::AllowOnce,
            ],
            false,
        ),
    ] {
        let offered = options(&kinds);
        let decision = governance.decide_among(&facts, &offered);
        assert_eq!(
            granted_by(&decision) == Some(INTERNAL),
            granted,
            "{kinds:?}: {decision:?}"
        );
        if !granted {
            assert_eq!(decision, RuleDecision::Ask, "{kinds:?}");
        }
    }
    // A rule a person wrote is theirs to have remembered: it is not held to
    // this, and answers with what the agent offers.
    let written = [rule(ALLOW, Some("other"), None, None, GLOBAL)];
    let ruled = project.session(None, &written, OWN);
    let always = options(&[
        PermissionOptionKind::AllowAlways,
        PermissionOptionKind::RejectOnce,
    ]);
    assert_eq!(
        granted_by(&ruled.decide_among(&facts, &always)),
        Some("other")
    );
}

#[test]
fn a_request_that_waits_is_called_internal_only_where_its_mark_is_believed() {
    // Scenario: Manual pregunta también por una herramienta interna
    let project = Project::new("described");
    let refusable = options(&[
        PermissionOptionKind::AllowOnce,
        PermissionOptionKind::RejectOnce,
    ]);
    let question = options(&[
        PermissionOptionKind::AllowOnce,
        PermissionOptionKind::AllowOnce,
    ]);
    let described = |session: &Governance, call: &Value, options: &[PermissionOption]| {
        session
            .describe(&RequestFacts::from_tool_call(call), call, options)
            .internal
    };
    let asking = Internals {
        own_adapter: true,
        ask: true,
    };

    // Where it waits for being asked about: manual, and the switch.
    let manual = project.session(MANUAL, &[], OWN);
    assert!(described(&manual, &tool_search(), &refusable));
    for mode in COLUMNS {
        let session = project.session(mode, &[], asking);
        assert!(described(&session, &tool_search(), &refusable), "{mode:?}");
    }

    // Never on the word of an agent that vouches for itself.
    for mode in COLUMNS {
        let session = project.session(mode, &[], Internals::default());
        assert!(!described(&session, &tool_search(), &refusable), "{mode:?}");
    }
    // Nor of a question, of a request that brings more than words, or of one
    // nobody marked.
    assert!(!described(&manual, &tool_search(), &question));
    let mut unmarked = tool_search();
    unmarked.as_object_mut().expect("a call").remove("_meta");
    for call in [
        marked("other", json!({ "command": "ls" })),
        marked("other", json!({ "path": project.at("src/main.rs") })),
        marked("other", json!({ "query": "src/main.rs" })),
        marked("execute", json!({ "query": "select:Read" })),
        unmarked,
    ] {
        assert!(!described(&manual, &call, &refusable), "{call}");
    }
}
