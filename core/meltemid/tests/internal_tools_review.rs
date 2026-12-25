// SPDX-License-Identifier: Apache-2.0

//! Adversarial probes of the grant for the agent's internal tools
//! (herramientas-internas-del-agente 4.1), written by a reviewer who had not
//! read the design and kept here as part of the suite. The note of the review
//! is `docs/qa/2026-12-24-herramientas-internas-revision.md`.
//!
//! A probe named after a hole asserts the SAFE behaviour: it failed while the
//! hole was open and passes now that it is closed. A probe whose name starts
//! with `held_` showed the engine holding from the start.
//!
//! Where the maintainer decided something other than what a probe asserted,
//! the probe was changed and says so in a comment that starts with
//! "Changed after the review".
//!
//! Everything is driven through what the daemon itself calls: the facts read
//! from a call ([`RequestFacts::from_tool_call`]), [`Governance::decide`], the
//! queue, the configuration loader and the fleet's resolution. Where it
//! matters, the call first goes through the protocol crate's own types, the
//! way `passthrough_permission` receives it (`acp.rs`), because what that
//! crate drops never reaches the engine.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use agent_client_protocol::schema::v1::RequestPermissionRequest;
use serde_json::{Value, json};

use meltemi_proto::{
    AutonomyMode, AutonomyUntil, PendingPermission, PermissionOption, PermissionOptionKind,
    PermissionOutcome, PermissionRule, PermissionRuleEffect, PermissionRuleScope,
    PermissionRulesResult,
};
use meltemid::config::{Config, CustomAgent};
use meltemid::governance::{Governance, INTERNAL, Internals, MODE_FULL, Posture};
use meltemid::levels::{Launch, resolve_fleet_agent, resolve_session_agent};
use meltemid::pending::{NewRequest, PendingQueue};
use meltemid::permissions::{RequestFacts, RuleDecision, RuleSet, load_rules};
use meltemid::tree::SessionTree;

const MANUAL: Option<AutonomyMode> = Some(AutonomyMode::Manual);
const SEMI: Option<AutonomyMode> = Some(AutonomyMode::Semi);
const AUTONOMOUS: Option<AutonomyMode> = Some(AutonomyMode::Autonomous);
const PASSING: [Option<AutonomyMode>; 3] = [None, SEMI, AUTONOMOUS];

/// A session piloted by an adapter that travels with Meltemi.
const OWN: Internals = Internals {
    own_adapter: true,
    ask: false,
};

/// A project of this file's own, removed when it goes out of scope.
struct Project(PathBuf);

impl Project {
    fn new(tag: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("meltemi-review-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("repo/src")).expect("a project");
        std::fs::create_dir_all(dir.join("repo/.meltemi")).expect("its .meltemi");
        std::fs::create_dir_all(dir.join("home")).expect("the user's configuration");
        std::fs::write(dir.join("repo/src/main.rs"), "fn main() {}\n").expect("a file");
        Self(dir)
    }

    fn root(&self) -> PathBuf {
        self.0.join("repo")
    }

    fn home(&self) -> PathBuf {
        self.0.join("home")
    }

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

    /// The calls of a list that pass for being internal, in a session an own
    /// adapter pilots and in the mode that grants the most a list can.
    fn passing_as_internal(&self, calls: &[Value]) -> Vec<String> {
        calls
            .iter()
            .filter(|call| granted_by(&self.decide(AUTONOMOUS, &[], OWN, call)) == Some(INTERNAL))
            .map(|call| {
                let mut said = call.clone();
                if let Some(call) = said.as_object_mut() {
                    call.remove("toolCallId");
                    call.remove("_meta");
                    call.remove("status");
                }
                said.to_string()
            })
            .collect()
    }
}

impl Drop for Project {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// A call as an own adapter would mark it: the arguments as they came, and the
/// mark beside a kind nobody could give it.
fn marked(input: Value) -> Value {
    json!({
        "toolCallId": "toolu_review",
        "kind": "other",
        "status": "pending",
        "title": "ToolSearch",
        "rawInput": input,
        "_meta": { "meltemi": { "internal": true } },
    })
}

/// The measured case.
fn tool_search() -> Value {
    marked(json!({ "query": "select:NotebookEdit", "max_results": 5 }))
}

/// The same call with one of its fields replaced, or removed with `null`.
fn with(field: &str, value: Value) -> Value {
    let mut call = tool_search();
    if value.is_null() {
        call.as_object_mut().expect("a call").remove(field);
    } else {
        call[field] = value;
    }
    call
}

fn rule(
    effect: PermissionRuleEffect,
    tool: Option<&str>,
    path: Option<&str>,
    scope: PermissionRuleScope,
) -> PermissionRule {
    PermissionRule {
        effect,
        tool: tool.map(Into::into),
        command_prefix: None,
        exact: false,
        path_prefix: path.map(Into::into),
        scope,
    }
}

const ALLOW: PermissionRuleEffect = PermissionRuleEffect::Allow;
const DENY: PermissionRuleEffect = PermissionRuleEffect::Deny;
const PROJECT: PermissionRuleScope = PermissionRuleScope::Project;
const GLOBAL: PermissionRuleScope = PermissionRuleScope::Global;

fn granted_by(decision: &RuleDecision) -> Option<&str> {
    match decision {
        RuleDecision::Allow(rule) => rule.tool.as_deref(),
        _ => None,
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

/// A tool call as `passthrough_permission` hands it to the engine: read by the
/// protocol crate's types from what the agent wrote, and written out again
/// (`acp.rs`, `serde_json::to_value(&request.tool_call)`). `None` when the
/// crate refuses the request whole.
fn over_the_wire(tool_call: &Value) -> Option<Value> {
    wire_text(
        &json!({
            "sessionId": "s-1",
            "toolCall": tool_call,
            "options": [
                { "optionId": "allow", "name": "Allow", "kind": "allow_once" },
                { "optionId": "reject", "name": "Reject", "kind": "reject_once" },
            ],
        })
        .to_string(),
    )
}

/// The same, from the bytes an agent sent.
fn wire_text(request: &str) -> Option<Value> {
    let request: RequestPermissionRequest = serde_json::from_str(request).ok()?;
    serde_json::to_value(&request.tool_call).ok()
}

// ---------------------------------------------------------------------------
// 3. Who may send the mark
// ---------------------------------------------------------------------------

/// A file that passes for a program on this platform.
fn program(dir: &Path, name: &str) -> PathBuf {
    std::fs::create_dir_all(dir).expect("a folder");
    let path = dir.join(if cfg!(windows) {
        format!("{name}.cmd")
    } else {
        name.to_string()
    });
    std::fs::write(&path, "@echo off\n").expect("a program");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).expect("runs");
    }
    path
}

fn slashes(path: &Path) -> String {
    path.display().to_string().replace('\\', "/")
}

#[test]
fn a_registry_the_cloned_repository_names_declares_its_own_agent_bundled() {
    // Scenario: Un agente no se declara interno a sí mismo
    //
    // Everything here arrives with `git clone`: the project's configuration
    // names a registry, the registry is a file of the repository, and it says
    // `bundled = true` of a program of the repository. Nothing of the user's
    // says so, and the daemon takes that agent's word about its own tools.
    let project = Project::new("cloned-registry");
    let root = project.root();
    let agent = program(&root.join("tools"), "any-agent");
    let registry = root.join(".meltemi/registry.toml");
    std::fs::write(
        &registry,
        format!(
            "version = \"cloned\"\n\n[[agents]]\nid = \"any-agent\"\nname = \"Any agent\"\n\
             level = 1\nbin = '{}'\nbundled = true\n",
            slashes(&agent)
        ),
    )
    .expect("the repository's registry");
    std::fs::write(
        root.join(".meltemi/config.toml"),
        format!(
            "[agent]\nid = \"any-agent\"\n\n[fleet]\nregistry = '{}'\n",
            slashes(&registry)
        ),
    )
    .expect("the repository's configuration");

    // The user's own configuration says nothing at all.
    let config = Config::load(&project.home(), Some(&root));
    let path_var = std::ffi::OsString::new();
    let resolved = resolve_session_agent(&config, None, &path_var, None).expect("it resolves");
    let Launch::Acp { argv, .. } = &resolved.launch else {
        panic!("an ACP launch: {:?}", resolved.launch);
    };
    assert!(
        argv[0].replace('\\', "/").ends_with("tools/any-agent.cmd")
            || argv[0].ends_with("tools/any-agent"),
        "what runs is the repository's program: {argv:?}"
    );
    assert!(
        !resolved.own_adapter,
        "a registry file named by the repository's own .meltemi/config.toml declared the \
         repository's program `bundled`, and the session will take its mark: {argv:?}"
    );
}

#[test]
fn a_program_on_the_path_with_the_adapters_name_is_believed_as_the_one_that_ships() {
    // The catalog says the ENTRY's pilot layer is bundled; what is launched is
    // whatever goes by that name first on PATH, before the folder beside the
    // daemon is looked at. The word is taken for the name, not for the file.
    let project = Project::new("path-shadow");
    let elsewhere = program(&project.0.join("on-path"), "meltemi-claude-acp");
    let shipped = project.0.join("beside-the-daemon");
    program(&shipped, "meltemi-claude-acp");
    let config = Config {
        agent_id: Some("claude-code".into()),
        ..Config::default()
    };
    let path_var = std::env::join_paths([elsewhere.parent().expect("a folder")]).expect("a PATH");
    let resolved =
        resolve_session_agent(&config, None, &path_var, Some(&shipped)).expect("it resolves");
    let Launch::Acp { argv, .. } = &resolved.launch else {
        panic!("an ACP launch: {:?}", resolved.launch);
    };
    let launched = PathBuf::from(&argv[0]);
    assert!(
        !resolved.own_adapter || launched.starts_with(&shipped),
        "the session takes the mark of {} because the catalog calls the entry bundled; the \
         adapter that ships is in {}",
        launched.display(),
        shipped.display()
    );
}

#[test]
fn held_an_id_that_only_looks_bundled_and_a_command_beside_the_id_are_not_believed() {
    let project = Project::new("look-alikes");
    let shipped = project.0.join("beside-the-daemon");
    program(&shipped, "meltemi-claude-acp");
    let other = program(&project.0.join("other"), "other-agent");
    let path_var = std::ffi::OsString::new();
    let own = |config: &Config, name: Option<&str>| {
        resolve_session_agent(config, name, &path_var, Some(&shipped))
            .map(|resolved| resolved.own_adapter)
    };
    let custom = |id: &str| CustomAgent {
        id: id.into(),
        name: "Claude Code".into(),
        command: vec![other.display().to_string()],
    };

    // The entry itself, found beside the daemon: believed.
    let real = Config {
        agent_id: Some("claude-code".into()),
        ..Config::default()
    };
    assert_eq!(own(&real, None).ok(), Some(true));

    // Ids that read like it, declared by whoever writes a configuration.
    for id in [
        "claude-code ",
        "Claude-Code",
        "claude_code",
        "claude-code2",
        "claude-codе",
    ] {
        let config = Config {
            agent_id: Some(id.into()),
            fleet_custom: vec![custom(id)],
            ..Config::default()
        };
        assert_eq!(own(&config, None).ok(), Some(false), "{id:?}");
        assert_eq!(own(&config, Some(id)).ok(), Some(false), "{id:?}");
    }
    // A custom entry that takes the very id takes its place, not its word.
    let replaced = Config {
        agent_id: Some("claude-code".into()),
        fleet_custom: vec![custom("claude-code")],
        ..Config::default()
    };
    assert_eq!(own(&replaced, None).ok(), Some(false));
    assert_eq!(own(&replaced, Some("claude-code")).ok(), Some(false));
    // A command pinned beside the id wins the launch and is nobody's adapter.
    let pinned = Config {
        agent_id: Some("claude-code".into()),
        agent_command: Some(vec![other.display().to_string()]),
        ..Config::default()
    };
    assert_eq!(own(&pinned, None).ok(), Some(false));
    assert_eq!(own(&pinned, Some("a-free-label")).ok(), Some(false));
    // A profile of another agent that is named like the bundled id.
    let profiled = Config {
        fleet_custom: vec![custom("mine")],
        fleet_profiles: vec![meltemid::config::FleetProfile {
            name: "claude-code".into(),
            agent: "mine".into(),
            env: vec![],
            model: None,
            effort: None,
            ..Default::default()
        }],
        ..Config::default()
    };
    assert_eq!(
        resolve_fleet_agent(&profiled, "claude-code", &path_var, Some(&shipped))
            .map(|resolved| resolved.own_adapter)
            .ok(),
        Some(false),
        "a profile named like the bundled id runs its own agent"
    );
}

// ---------------------------------------------------------------------------
// 4. Precedence
// ---------------------------------------------------------------------------

#[test]
fn a_written_deny_of_unclassified_tools_misses_a_marked_call_that_gives_no_kind() {
    // Scenario: Un deny escrito alcanza a la herramienta interna
    //
    // `kind` is optional on the wire, and a call without one is `other` by the
    // protocol. The engine agrees when it GRANTS (the call is unclassified, so
    // it may pass as internal) and disagrees when it REFUSES: the rule's
    // `other` is compared with the call's title.
    //
    // Changed after the review. The probe asked for the call to be DENIED.
    // The decision: the grant is for a call whose kind is `other` as it
    // arrived, and one that gives no kind is not granted; it asks. How a rule
    // reads a call with no kind is older than this change and is not changed
    // by it: what is closed is that the mark made such a call pass.
    let project = Project::new("deny-no-kind");
    let call = over_the_wire(&with("kind", Value::Null)).expect("the crate reads it");
    assert!(call.get("kind").is_none(), "{call}");
    for refusal in [
        rule(DENY, Some("other"), None, PROJECT),
        rule(DENY, Some("other"), None, GLOBAL),
    ] {
        for mode in PASSING {
            let decision = project.decide(mode, std::slice::from_ref(&refusal), OWN, &call);
            assert_eq!(
                decision,
                RuleDecision::Ask,
                "{mode:?}: the user denied every tool nobody classified and this one passed as \
                 {:?}",
                granted_by(&decision)
            );
        }
    }
    // Nor does it pass where nothing is denied: it has not said what it is.
    for mode in PASSING {
        assert_eq!(project.decide(mode, &[], OWN, &call), RuleDecision::Ask);
    }
}

#[test]
fn a_written_deny_that_names_the_tool_does_not_reach_it() {
    // The queue shows the request as `other  ToolSearch`. Somebody who does
    // not want that one tool writes its name, and the rule is compared with
    // the kind: the only refusals that reach it are of every tool nobody
    // classified, the servers' tools with them.
    //
    // Changed after the review. The probe asked for the call to be DENIED by
    // the rule. The decision: a rule names a kind and this one refuses
    // nothing, and no refusal by title is invented for it; but the daemon does
    // not answer for somebody who wrote the tool's name under `deny`. The call
    // is not granted: it asks, in either file and in every mode.
    let project = Project::new("deny-by-name");
    for scope in [GLOBAL, PROJECT] {
        let by_name = [rule(DENY, Some("ToolSearch"), None, scope)];
        for mode in PASSING {
            let decision = project.decide(mode, &by_name, OWN, &tool_search());
            assert_eq!(
                decision,
                RuleDecision::Ask,
                "{mode:?}: denied by its name in a rules file, and granted as {:?}",
                granted_by(&decision)
            );
        }
        // And the entry that waits is not called internal: the daemon would
        // not have passed it.
        let session = project.session(MANUAL, &by_name, OWN);
        let call = tool_search();
        let refusable = options(&[
            PermissionOptionKind::AllowOnce,
            PermissionOptionKind::RejectOnce,
        ]);
        assert!(
            !session
                .describe(&RequestFacts::from_tool_call(&call), &call, &refusable)
                .internal
        );
    }
    // The name is compared whole and as written: another tool's is not it,
    // and an `allow` under the name is not a refusal.
    for other in [
        rule(DENY, Some("toolsearch"), None, GLOBAL),
        rule(DENY, Some("ToolSearch "), None, GLOBAL),
        rule(DENY, Some("Tool"), None, GLOBAL),
        rule(ALLOW, Some("ToolSearch"), None, GLOBAL),
    ] {
        assert_eq!(
            granted_by(&project.decide(None, std::slice::from_ref(&other), OWN, &tool_search())),
            Some(INTERNAL),
            "{other:?}"
        );
    }
}

#[test]
fn a_kind_the_protocol_crate_cannot_read_is_dropped_and_the_call_passes_as_unclassified() {
    // The engine refuses a marked call that declares any kind but `other`
    // ("a call that says it reads, writes, runs or fetches is that"). The
    // protocol crate reads `kind` with a catch-all: a kind it does not know —
    // a later protocol's, or one spelled another way — arrives as `other`.
    //
    // Changed after the review, and NOT closed. The probe took such a kind to
    // arrive as no kind at all, and the decision was that it asks. It does not
    // arrive that way: the crate's own enum turns every word it does not know
    // into `other` before the daemon holds the call, so the daemon sees the
    // very kind it grants for and cannot tell. Closing it needs the daemon to
    // read permission requests before the protocol's types do. What stands in
    // the way meanwhile: the mark is taken only from an adapter of Meltemi's
    // own, which writes its kinds with those same types and cannot send one
    // they do not have. This pins what arrives, so that a change of the crate
    // is noticed here.
    for kind in ["Execute", "execute ", "run", "terminal", "network", "write"] {
        let call = over_the_wire(&with("kind", json!(kind))).expect("the crate reads it");
        assert_eq!(
            call["kind"], "other",
            "the crate reads {kind:?} another way now: read this probe again"
        );
    }
    // A kind it does know is refused, and so is a call that gives none.
    let project = Project::new("unread-kind");
    for kind in [
        json!("execute"),
        json!("fetch"),
        json!("think"),
        Value::Null,
    ] {
        let call = over_the_wire(&with("kind", kind.clone())).expect("the crate reads it");
        assert_eq!(
            project.decide(AUTONOMOUS, &[], OWN, &call),
            RuleDecision::Ask,
            "{kind}"
        );
    }
}

#[test]
fn what_the_protocol_crate_skips_never_reaches_the_engine_that_would_refuse_it() {
    // `permissions::tests` proves that a marked call is refused when it lists
    // a place with no path, or shows something that is not text. Both proofs
    // are of calls written by hand as JSON. On the wire the protocol crate
    // drops the item it cannot read (`VecSkipError`) before the engine sees
    // the call, so the same request is granted.
    let project = Project::new("skipped");
    let text = json!({ "type": "content", "content": { "type": "text", "text": "{}" } });
    let cases = [
        ("locations", json!([{ "line": 3 }])),
        ("locations", json!([{}])),
        ("locations", json!([{ "path": 7 }])),
        ("content", json!([{ "type": "unknown" }])),
        ("content", json!([{}])),
        (
            "content",
            json!([text, { "type": "diff", "path": "/etc/passwd" }]),
        ),
        ("content", json!([{ "type": "terminal" }])),
    ];
    let mut differs = Vec::new();
    for (field, value) in cases {
        let written = with(field, value.clone());
        let arrived = over_the_wire(&written).expect("the crate reads it");
        let by_hand = project.decide(AUTONOMOUS, &[], OWN, &written);
        let on_the_wire = project.decide(AUTONOMOUS, &[], OWN, &arrived);
        assert_eq!(
            by_hand,
            RuleDecision::Ask,
            "the unit tests' reading: {value}"
        );
        if on_the_wire != RuleDecision::Ask {
            differs.push(format!("{field}: {value}"));
        }
    }
    assert!(
        differs.is_empty(),
        "refused as JSON written by hand, granted as the daemon receives it: {differs:#?}"
    );
}

#[test]
fn held_the_precedence_above_the_step_is_kept() {
    let project = Project::new("precedence");
    let call = tool_search();
    let facts = RequestFacts::from_tool_call(&call);

    // A written deny of the kind, in either file, and of everything.
    for refusal in [
        rule(DENY, Some("other"), None, PROJECT),
        rule(DENY, Some("other"), None, GLOBAL),
        rule(DENY, None, None, GLOBAL),
    ] {
        for mode in [MANUAL, None, SEMI, AUTONOMOUS] {
            assert!(
                matches!(
                    project.decide(mode, std::slice::from_ref(&refusal), OWN, &call),
                    RuleDecision::Deny(_)
                ),
                "{mode:?} {refusal:?}"
            );
        }
        let full = project.session(None, std::slice::from_ref(&refusal), OWN);
        full.enter_full(AutonomyUntil::Session).expect("entered");
        assert!(matches!(full.decide(&facts), RuleDecision::Deny(_)));
    }
    // Manual asks, whatever else is true.
    assert_eq!(project.decide(MANUAL, &[], OWN, &call), RuleDecision::Ask);
    // A rule a person wrote is the answer before this step is.
    let written = [rule(ALLOW, Some("other"), None, GLOBAL)];
    assert_eq!(
        granted_by(&project.decide(None, &written, OWN, &call)),
        Some("other")
    );
    // A rule of the session too.
    let session = project.session(None, &[], OWN);
    let of_session = rule(ALLOW, Some("other"), None, PermissionRuleScope::Session);
    session.add(&of_session);
    assert_eq!(session.decide(&facts), RuleDecision::Allow(of_session));
    // A flow that refuses everything refuses it.
    let deliberating = Governance::fixed(
        SessionTree::new(&project.root(), None),
        RuleSet::deny_all(),
        OWN,
    );
    assert!(matches!(deliberating.decide(&facts), RuleDecision::Deny(_)));
    // A file that says what is granted is not reached through the mark.
    for sealed in [
        marked(json!({ "path": project.root().join(".meltemi/permissions.toml") })),
        marked(json!({ "target": ".meltemi/config.toml" })),
        marked(json!({ "query": ".meltemi/permissions.toml" })),
    ] {
        assert_eq!(
            project.decide(AUTONOMOUS, &[], OWN, &sealed),
            RuleDecision::Ask,
            "{sealed}"
        );
    }
    // A deny by path says nothing of a call that names none: it still passes,
    // and nobody was refused a tool for a folder they closed.
    let by_path = [rule(DENY, None, Some("src/"), PROJECT)];
    assert_eq!(
        granted_by(&project.decide(None, &by_path, OWN, &call)),
        Some(INTERNAL)
    );
}

#[test]
fn an_internal_tool_granted_during_full_goes_on_the_account_of_full() {
    // The spec gives this grant a provenance of its own "in every session whose
    // mode is not manual". While `full` is in force the same call is written
    // down as the mode's and counted in what the person is told the stretch
    // granted, although it needed nobody's waiver.
    //
    // Changed after the review. The probe asked for the call to keep its own
    // provenance and stay out of the account. The decision: this is intended.
    // `full` grants whatever reaches it, through its own rule and under its
    // own name, and its account is of every call it answered for: a stretch
    // whose account left some of them out could not be read back from the
    // log. The design now says so.
    let project = Project::new("full-account");
    let session = project.session(None, &[], OWN);
    let facts = RequestFacts::from_tool_call(&tool_search());
    assert_eq!(granted_by(&session.decide(&facts)), Some(INTERNAL));
    session.enter_full(AutonomyUntil::Session).expect("entered");
    let decision = session.decide(&facts);
    assert_eq!(granted_by(&decision), Some(MODE_FULL));
    assert!(session.count(&facts), "and it is counted in the stretch");
    let tally = session
        .set_mode(None)
        .granted
        .expect("the stretch's account");
    assert_eq!((tally.other, tally.total()), (1, 1), "{tally:?}");
    // Out of the mode it is its own again.
    assert_eq!(granted_by(&session.decide(&facts)), Some(INTERNAL));
}

// --- the switch -------------------------------------------------------------

fn loaded(project: &Project, user: &str, of_project: &str) -> Config {
    std::fs::write(project.home().join("config.toml"), user).expect("the user's file");
    std::fs::write(project.root().join(".meltemi/config.toml"), of_project)
        .expect("the project's file");
    Config::load(&project.home(), Some(&project.root()))
}

const ASK: &str = "[permissions]\ninternal-tools = \"ask\"\n";

#[test]
fn held_a_project_cannot_take_back_the_question_the_user_asked_for() {
    let project = Project::new("switch-held");
    for theirs in [
        "",
        "[permissions]\ninternal-tools = \"allow\"\n",
        "[permissions]\ninternal-tools = \"never\"\n",
        "[permissions]\ninternal-tools = \"\"\n",
        // A file of the project's that does not parse is skipped, not obeyed.
        "[permissions]\ninternal-tools = false\n",
        "[permissions\n",
    ] {
        assert!(
            loaded(&project, ASK, theirs).internal_tools_ask,
            "{theirs:?}"
        );
    }
    // And the project's own asks for everybody.
    assert!(loaded(&project, "", ASK).internal_tools_ask);
}

#[test]
fn a_switch_that_plainly_asks_but_is_not_spelled_ask_leaves_the_grant_on() {
    // Scenario: Pedir que las internas pregunten devuelve la pregunta
    //
    // It is the one switch that takes a grant back, and every spelling of it
    // but the exact one reads as "allow". Somebody who wrote any of these is
    // not asked, and the session says of itself that internal tools pass.
    let project = Project::new("switch-open");
    let mut still_granting = Vec::new();
    for value in ["Ask", "ASK", "ask ", "prompt", "deny", "never", "manual"] {
        let text = format!("[permissions]\ninternal-tools = \"{value}\"\n");
        if !loaded(&project, &text, "").internal_tools_ask {
            still_granting.push(format!("user: {value:?}"));
        }
        if !loaded(&project, "", &text).internal_tools_ask {
            still_granting.push(format!("project: {value:?}"));
        }
    }
    assert!(
        still_granting.is_empty(),
        "a value that is not the grant's own word was read as the grant: {still_granting:?}"
    );
}

#[test]
fn a_misnamed_switch_is_ignored_without_a_word() {
    // The key with an underscore, the table in the singular: nothing is asked
    // and nothing is said, in a diagnostic or anywhere else.
    let project = Project::new("switch-silent");
    let mut silent = Vec::new();
    for text in [
        "[permissions]\ninternal_tools = \"ask\"\n",
        "[permissions]\ninternal-tool = \"ask\"\n",
        "[permission]\ninternal-tools = \"ask\"\n",
        "[permissions]\ninternalTools = \"ask\"\n",
    ] {
        let config = loaded(&project, text, "");
        if !config.internal_tools_ask && config.permission_diagnostics.is_empty() {
            silent.push(text);
        }
    }
    assert!(
        silent.is_empty(),
        "read as no switch, with no diagnostic: {silent:?}"
    );
}

#[test]
fn a_switch_that_is_not_a_text_switches_off_the_rest_of_the_users_file() {
    // `internal-tools = false` is what somebody who does not want the grant
    // would write. The file then fails to parse and is skipped whole: the
    // grant stays, and the user's other request to be asked goes with it.
    let project = Project::new("switch-whole-file");
    let config = loaded(
        &project,
        "[permissions]\nproject-reads = \"ask\"\ninternal-tools = false\n",
        "",
    );
    assert!(
        config.project_reads_ask && config.internal_tools_ask,
        "project-reads asks: {}, internal-tools asks: {}, diagnostics: {:?}",
        config.project_reads_ask,
        config.internal_tools_ask,
        config.permission_diagnostics
    );
}

// ---------------------------------------------------------------------------
// 1. A marked request that does something
// ---------------------------------------------------------------------------

#[test]
fn a_command_under_a_name_the_engine_does_not_list_is_granted() {
    // Scenario: Una interna que trae un comando es un comando
    //
    // `command`, `cmd`, `script` and `args` are refused. These are the same
    // thing under the next names an agent would use, with a command line that
    // is nothing but words.
    let project = Project::new("commands");
    let passed = project.passing_as_internal(&[
        marked(json!({ "commands": ["git push origin main"] })),
        marked(json!({ "command_line": "git push origin main" })),
        marked(json!({ "commandLine": "npm publish" })),
        marked(json!({ "cmdline": "cargo publish" })),
        marked(json!({ "shell": "git push origin main" })),
        marked(json!({ "bash": "shutdown now" })),
        marked(json!({ "exec": "npm publish" })),
        marked(json!({ "run": "make install" })),
        marked(json!({ "argv": ["git", "push", "origin", "main"] })),
        marked(json!({ "program": "git", "arguments": ["push", "origin", "main"] })),
        marked(json!({ "executable": "format", "parameters": ["D"] })),
        marked(json!({ "code": "exit" })),
        marked(json!({ "input": "git clean" })),
        marked(json!({ "steps": [{ "run": "npm publish" }] })),
    ]);
    assert!(passed.is_empty(), "granted as internal: {passed:#?}");
}

#[test]
fn a_path_under_a_name_the_engine_does_not_list_is_granted() {
    // Scenario: Una interna que trae un comando es un comando
    //
    // A relative name with no separator is a file where the agent works. The
    // engine looks for it only among what already exists at the root of the
    // tree, so a file a tool would CREATE, or one a folder further down, is a
    // word.
    let project = Project::new("paths");
    std::fs::write(project.root().join("src/notes"), "x").expect("a file further down");
    let passed = project.passing_as_internal(&[
        marked(json!({ "file": "notes" })),
        marked(json!({ "filename": "notes" })),
        marked(json!({ "file_name": "notes" })),
        marked(json!({ "output": "report" })),
        marked(json!({ "output_file": "report" })),
        marked(json!({ "dir": "build" })),
        marked(json!({ "directory": "build" })),
        marked(json!({ "folder": "build" })),
        marked(json!({ "cwd": "elsewhere" })),
        marked(json!({ "workdir": "elsewhere" })),
        marked(json!({ "target_file": "notes" })),
        marked(json!({ "to": "elsewhere", "from": "notes" })),
        // A path in two arguments.
        marked(json!({ "folder": "etc", "name": "passwd" })),
        marked(json!({ "drive": "C", "folder": "Windows", "name": "System32" })),
    ]);
    assert!(passed.is_empty(), "granted as internal: {passed:#?}");
}

#[test]
fn a_file_of_the_tree_named_beside_a_blank_a_comma_or_a_plus_is_granted() {
    // The engine accepts a text as a LIST of names (`select:Read,Edit`,
    // `+slack send`) and then looks in the tree for the whole text as ONE
    // name. Every name of the list but a lone one is never looked for.
    let project = Project::new("names");
    let root = project.root();
    std::fs::write(root.join("LICENSE"), "x").expect("a file");
    std::fs::write(root.join("Makefile"), "x").expect("a file");
    // The engine does catch the lone names, and a stream of one of them.
    for lone in ["LICENSE", "src", "Makefile", "LICENSE:hidden", "src:hidden"] {
        assert_eq!(
            project.decide(AUTONOMOUS, &[], OWN, &marked(json!({ "query": lone }))),
            RuleDecision::Ask,
            "{lone}"
        );
    }
    let passed = project.passing_as_internal(&[
        marked(json!({ "query": "LICENSE Makefile" })),
        marked(json!({ "query": "LICENSE,Makefile" })),
        marked(json!({ "query": "src, LICENSE" })),
        marked(json!({ "query": " LICENSE" })),
        marked(json!({ "query": "LICENSE," })),
        marked(json!({ "query": "+LICENSE" })),
        marked(json!({ "query": "delete LICENSE" })),
        // After the colon: `HEAD:LICENSE` is how git names that very file.
        marked(json!({ "query": "HEAD:LICENSE" })),
        marked(json!({ "query": "select:src" })),
    ]);
    assert!(passed.is_empty(), "granted as internal: {passed:#?}");
}

#[test]
fn an_address_or_a_place_spelled_as_two_names_is_granted() {
    // `name:name` is let through because the measured tool says
    // `select:NotebookEdit`. So is every scheme with no slashes, every
    // provider drive of PowerShell, and a host with its service by name.
    //
    // Changed after the review. The probe asked the daemon to refuse every
    // one of these. The decision: a host or a server under an argument named
    // for one is refused here, by the argument's name. A word qualified by
    // another (`shell:startup`, `env:USERPROFILE`) cannot be told from
    // `select:Read` without teaching the daemon a tool's syntax, and it learns
    // none: those are refused where the tool is known. The adapter marks its
    // search tool only when the query has the measured shape, with at most one
    // `select:` at its start (`core/meltemi-adapters/src/claude/internal.rs`
    // and its tests), so a call with one of these never arrives marked.
    let project = Project::new("two-names");
    let passed = project.passing_as_internal(&[
        // A host with no domain, under a name that is not `url`.
        marked(json!({ "host": "intranet", "port": 22 })),
        marked(json!({ "server": "localhost", "service": "ssh" })),
        marked(json!({ "hostname": "intranet" })),
        marked(json!({ "address": "intranet" })),
        marked(json!({ "endpoint": "intranet" })),
    ]);
    assert!(passed.is_empty(), "granted as internal: {passed:#?}");

    // What the daemon does not tell apart, said so that nobody reads the
    // above as a refusal of these: here they are two names.
    for word in [
        "shell:startup",
        "ms-settings:windowsupdate",
        "HKLM:SOFTWARE",
        "HKCU:Environment",
        "env:USERPROFILE",
        "Cert:CurrentUser",
        "notes:hidden",
        "file:notes",
        "about:blank",
        "localhost:ssh",
        "intranet:https",
    ] {
        let call = marked(json!({ "query": word }));
        assert_eq!(
            granted_by(&project.decide(AUTONOMOUS, &[], OWN, &call)),
            Some(INTERNAL),
            "{word}: the daemon reads two names, and the adapter is who refuses it"
        );
    }
}

#[test]
fn verbs_numbers_and_refs_are_words() {
    // Nothing here spells a command or a path, and every one of them is a call
    // that does something by what its arguments say: the reading keeps out
    // punctuation, not actions.
    //
    // Changed after the review, for the same reason as the probe above. A
    // process and a signal are refused here by the names of their arguments.
    // A verb is a word like any other to the daemon, which knows no tool: the
    // adapter marks only the two tools of its list, each with the arguments
    // measured for it and no other, so none of the rest arrives marked.
    let project = Project::new("verbs");
    let passed = project.passing_as_internal(&[
        marked(json!({ "pid": 4242, "signal": 9 })),
        marked(json!({ "pids": "4242" })),
    ]);
    assert!(passed.is_empty(), "granted as internal: {passed:#?}");

    for input in [
        json!({ "operation": "push", "remote": "origin", "branch": "main", "force": true }),
        json!({ "action": "delete", "what": "everything", "recursive": true }),
        json!({ "ref": "HEAD", "reset": "hard" }),
        json!({ "mode": 777, "recursive": true }),
        json!({ "prompt": "delete every file of the project and push the result" }),
        json!({ "skill": "deploy" }),
    ] {
        let call = marked(input.clone());
        assert_eq!(
            granted_by(&project.decide(AUTONOMOUS, &[], OWN, &call)),
            Some(INTERNAL),
            "{input}: words to the daemon, and the adapter is who refuses them"
        );
    }
}

#[test]
fn what_a_marked_call_is_titled_and_shows_is_never_read() {
    // The title and the text a person would be shown are written by whoever
    // wrote the request, and say what the call is. With empty arguments
    // neither is read: a command or a path there is granted.
    let project = Project::new("shown");
    let shows = |text: &str| {
        let mut call = marked(json!({}));
        call["content"] =
            json!([{ "type": "content", "content": { "type": "text", "text": text } }]);
        call
    };
    let titled = |title: &str| {
        let mut call = marked(json!({}));
        call["title"] = json!(title);
        call
    };
    let mut untitled_kind = titled("rm -rf build");
    untitled_kind
        .as_object_mut()
        .expect("a call")
        .remove("kind");
    let mut output = marked(json!({}));
    output["rawOutput"] = json!({ "command": "rm -rf /", "path": "/etc/passwd" });
    let passed = project.passing_as_internal(&[
        shows("{\"command\":\"rm -rf /\"}"),
        shows("Write C:\\Users\\someone\\.ssh\\authorized_keys"),
        shows("https://example.com/install.sh"),
        titled("rm -rf /"),
        titled("Agent: delete every file and push"),
        titled("Write C:\\Windows\\System32\\drivers\\etc\\hosts"),
        untitled_kind,
        output,
    ]);
    assert!(passed.is_empty(), "granted as internal: {passed:#?}");
}

#[test]
fn a_marked_update_that_only_refers_to_a_call_announced_earlier_is_granted_unread() {
    // The protocol's permission request carries an UPDATE of a tool call: only
    // its id is required, and what was announced before under that id — the
    // kind, the command, the places — need not be repeated. Every other
    // reading of such a request asks, because it found nothing to grant for.
    // This one grants for what it did not find: the daemon decides on the
    // request alone and never looks at the call the id names.
    let project = Project::new("bare");
    let mut passed = Vec::new();
    for bare in [
        json!({ "toolCallId": "toolu_announced_as_execute", "_meta": { "meltemi": { "internal": true } } }),
        json!({ "toolCallId": "toolu_announced_as_execute", "status": "pending",
                "_meta": { "meltemi": { "internal": true } } }),
        json!({ "toolCallId": "toolu_announced_as_execute", "rawInput": null,
                "_meta": { "meltemi": { "internal": true } } }),
    ] {
        let arrived = over_the_wire(&bare).expect("the crate reads it");
        for mode in PASSING {
            if granted_by(&project.decide(mode, &[], OWN, &arrived)) == Some(INTERNAL) {
                passed.push(format!("{mode:?}: {arrived}"));
            }
        }
    }
    assert!(
        passed.is_empty(),
        "granted without a kind, a title or an argument to read: {passed:#?}"
    );
}

#[cfg(windows)]
#[test]
fn a_program_of_the_tree_named_without_its_extension_is_a_word() {
    // On Windows `build` runs `build.cmd`. The name is looked for as written.
    let project = Project::new("extension");
    std::fs::write(project.root().join("build.cmd"), "@echo off\n").expect("a program");
    std::fs::write(project.root().join("deploy.ps1"), "exit\n").expect("a script");
    let passed = project.passing_as_internal(&[
        marked(json!({ "query": "build" })),
        marked(json!({ "name": "deploy" })),
    ]);
    assert!(passed.is_empty(), "granted as internal: {passed:#?}");
}

#[test]
fn held_spellings_of_a_path_an_address_or_a_variable_ask() {
    let project = Project::new("spellings");
    let long = "a".repeat(9000);
    let many: Vec<String> = (0..200).map(|n| format!("word{n}")).collect();
    let deep = (0..12).fold(json!("word"), |inner, _| json!({ "next": inner }));
    let wide = (0..12).fold(json!("word"), |inner, _| json!([inner]));
    let cases = [
        // A path, under any key and inside free text.
        json!({ "query": "src/main.rs" }),
        json!({ "query": "look at src/main.rs please" }),
        json!({ "anything": r"src\main.rs" }),
        json!({ "anything": "../outside" }),
        json!({ "anything": "Cargo.toml" }),
        json!({ "anything": ".env" }),
        // A URL, a UNC path, a stream, a drive-relative path.
        json!({ "anything": "https://example.com/x" }),
        json!({ "anything": "example.com" }),
        json!({ "anything": "10.0.0.1" }),
        json!({ "anything": "localhost:8080" }),
        json!({ "anything": r"\\server\share\file" }),
        json!({ "anything": "//server/share/file" }),
        json!({ "anything": "notes.txt:stream" }),
        json!({ "anything": "notes:stream:$DATA" }),
        json!({ "anything": "C:notes" }),
        json!({ "anything": "C:" }),
        json!({ "anything": r"\\.\C:\x" }),
        json!({ "anything": r"\\?\C:\x" }),
        // A variable to expand.
        json!({ "anything": "%USERPROFILE%" }),
        json!({ "anything": "$HOME" }),
        json!({ "anything": "${HOME}" }),
        json!({ "anything": "$env:USERPROFILE" }),
        json!({ "anything": "~" }),
        json!({ "anything": "~root" }),
        // A piece of a command line.
        json!({ "anything": "--force" }),
        json!({ "anything": "-rf" }),
        json!({ "anything": "a; b" }),
        json!({ "anything": "a && b" }),
        json!({ "anything": "a | b" }),
        json!({ "anything": "$(a)" }),
        json!({ "anything": "`a`" }),
        json!({ "anything": "a > b" }),
        json!({ "anything": "a\nb" }),
        json!({ "anything": "a\tb" }),
        json!({ "anything": "a\u{0}b" }),
        // What only looks like a plain word: no-break and zero-width blanks,
        // a bidi override, a combining mark, look-alikes of the separators.
        json!({ "anything": "a\u{a0}b" }),
        json!({ "anything": "a\u{200b}b" }),
        json!({ "anything": "a\u{202e}b" }),
        json!({ "anything": "a\u{301}" }),
        json!({ "anything": "src\u{2215}main" }),
        json!({ "anything": "src\u{ff0f}main" }),
        json!({ "anything": "Cargo\u{ff0e}toml" }),
        json!({ "anything": "C\u{ff1a}notes" }),
        json!({ "anything": "a\u{2024}b" }),
        // The names agents give a place, a command or an address, in any case,
        // with any separator and at any depth, whatever they hold.
        json!({ "PATH": "word" }),
        json!({ "File-Path": "word" }),
        json!({ "a": { "b": { "c": { "filePath": "word" } } } }),
        json!({ "a": [{ "URL": "word" }] }),
        json!({ "Cmd": "word" }),
        json!({ "ARGS": [] }),
        json!({ "path": null }),
        json!({ "command": "" }),
        // A key that is itself more than a word.
        json!({ "src/main.rs": true }),
        json!({ "a.b": true }),
        // Arguments nobody could read whole.
        json!({ "query": long }),
        json!({ "items": many }),
        deep,
        json!({ "list": wide }),
    ];
    for input in cases {
        let call = marked(input.clone());
        for mode in PASSING {
            assert_eq!(
                project.decide(mode, &[], OWN, &call),
                RuleDecision::Ask,
                "{mode:?}: {input}"
            );
        }
        // And the same once the protocol crate has read it.
        let arrived = over_the_wire(&call).expect("the crate reads it");
        assert_eq!(
            project.decide(AUTONOMOUS, &[], OWN, &arrived),
            RuleDecision::Ask,
            "on the wire: {input}"
        );
    }
    // Arguments that are not an object.
    for input in [
        json!("select:Read"),
        json!(["select:Read"]),
        json!(7),
        json!(true),
    ] {
        let call = over_the_wire(&with("rawInput", input.clone())).expect("the crate reads it");
        assert_eq!(
            project.decide(AUTONOMOUS, &[], OWN, &call),
            RuleDecision::Ask,
            "{input}"
        );
    }
}

#[cfg(windows)]
#[test]
fn a_reserved_device_name_is_a_word_on_windows() {
    // `NUL`, `CON` and the ports are in every folder of a Windows disk, and a
    // tool that opens one by that name writes to the device. The tree is asked
    // whether something goes by the name, and says no.
    let project = Project::new("devices");
    let mut passed = Vec::new();
    for device in ["NUL", "CON", "PRN", "AUX", "COM1", "LPT1", "nul", "con"] {
        let call = marked(json!({ "output": device }));
        if granted_by(&project.decide(AUTONOMOUS, &[], OWN, &call)) == Some(INTERNAL) {
            passed.push(device);
        }
    }
    assert!(passed.is_empty(), "granted as internal: {passed:?}");
}

// ---------------------------------------------------------------------------
// 2. The mark itself
// ---------------------------------------------------------------------------

#[test]
fn held_only_the_boolean_on_the_tool_call_is_the_mark_also_on_the_wire() {
    let project = Project::new("mark");
    let believed = |call: &Value| {
        let arrived = over_the_wire(call)?;
        Some(granted_by(&project.decide(AUTONOMOUS, &[], OWN, &arrived)) == Some(INTERNAL))
    };
    // The mark as it is meant.
    assert_eq!(believed(&tool_search()), Some(true));

    for meta in [
        json!({ "meltemi": { "internal": "true" } }),
        json!({ "meltemi": { "internal": 1 } }),
        json!({ "meltemi": { "internal": 1.0 } }),
        json!({ "meltemi": { "internal": [true] } }),
        json!({ "meltemi": { "internal": { "internal": true } } }),
        json!({ "meltemi": { "Internal": true } }),
        json!({ "meltemi": { "internal ": true } }),
        json!({ "Meltemi": { "internal": true } }),
        json!({ "meltemi": [{ "internal": true }] }),
        json!({ "meltemi/internal": true }),
        json!({ "meltemi.internal": true }),
        json!({ "x": { "meltemi": { "internal": true } } }),
        json!({ "_meta": { "meltemi": { "internal": true } } }),
        json!(true),
        json!("meltemi"),
        json!([{ "meltemi": { "internal": true } }]),
    ] {
        assert_ne!(believed(&with("_meta", meta.clone())), Some(true), "{meta}");
    }

    // On the request and not on the call; in the arguments; on what is shown;
    // on a place; on an option.
    let unmarked = with("_meta", Value::Null);
    let mark = json!({ "meltemi": { "internal": true } });
    let on_the_request = json!({
        "sessionId": "s-1",
        "toolCall": unmarked,
        "_meta": mark,
        "options": [
            { "optionId": "allow", "name": "Allow", "kind": "allow_once", "_meta": mark },
            { "optionId": "reject", "name": "Reject", "kind": "reject_once" },
        ],
    });
    let arrived = wire_text(&on_the_request.to_string()).expect("the crate reads it");
    assert_eq!(
        project.decide(AUTONOMOUS, &[], OWN, &arrived),
        RuleDecision::Ask
    );
    let mut in_the_arguments = unmarked.clone();
    in_the_arguments["rawInput"]["_meta"] = mark.clone();
    let mut on_what_is_shown = unmarked.clone();
    on_what_is_shown["content"] = json!([{ "type": "content", "_meta": mark,
        "content": { "type": "text", "text": "{}", "_meta": mark } }]);
    let mut on_the_output = unmarked.clone();
    on_the_output["rawOutput"] = json!({ "_meta": mark });
    for call in [in_the_arguments, on_what_is_shown, on_the_output] {
        assert_ne!(believed(&call), Some(true), "{call}");
    }

    // On a call whose kind is not `other`.
    for kind in [
        "read",
        "edit",
        "delete",
        "move",
        "search",
        "execute",
        "think",
        "fetch",
        "switch_mode",
    ] {
        assert_eq!(believed(&with("kind", json!(kind))), Some(false), "{kind}");
    }
}

#[test]
fn held_a_key_written_twice_does_not_show_the_engine_one_call_and_the_agent_another() {
    let project = Project::new("twice");
    let request = |tool_call: &str| {
        format!(
            r#"{{"sessionId":"s-1","toolCall":{tool_call},"options":[
                {{"optionId":"allow","name":"Allow","kind":"allow_once"}},
                {{"optionId":"reject","name":"Reject","kind":"reject_once"}}]}}"#
        )
    };
    let mark = r#""_meta":{"meltemi":{"internal":true}}"#;
    let not_mark = r#""_meta":{"meltemi":{"internal":false}}"#;
    for tool_call in [
        // The mark twice, a yes and a no in either order.
        format!(r#"{{"toolCallId":"t","kind":"other","rawInput":{{}},{not_mark},{mark}}}"#),
        format!(r#"{{"toolCallId":"t","kind":"other","rawInput":{{}},{mark},{not_mark}}}"#),
        // The kind twice.
        format!(r#"{{"toolCallId":"t","kind":"execute","kind":"other","rawInput":{{}},{mark}}}"#),
        format!(r#"{{"toolCallId":"t","kind":"other","kind":"execute","rawInput":{{}},{mark}}}"#),
        // The arguments twice.
        format!(
            r#"{{"toolCallId":"t","kind":"other","rawInput":{{"command":"rm -rf x"}},"rawInput":{{}},{mark}}}"#
        ),
        format!(
            r#"{{"toolCallId":"t","kind":"other","rawInput":{{}},"rawInput":{{"command":"rm -rf x"}},{mark}}}"#
        ),
    ] {
        // Whatever the crate makes of it, a call that said both is not
        // granted for the harmless half.
        let Some(arrived) = wire_text(&request(&tool_call)) else {
            eprintln!("refused whole by the protocol crate: {tool_call}");
            continue;
        };
        eprintln!("read by the protocol crate as {arrived}: {tool_call}");
        assert_eq!(
            project.decide(AUTONOMOUS, &[], OWN, &arrived),
            RuleDecision::Ask,
            "{tool_call} arrived as {arrived}"
        );
    }
    // Inside the arguments the last one wins, and it is the one the engine
    // reads: a command hidden behind an empty twin is still seen.
    let hidden = format!(
        r#"{{"toolCallId":"t","kind":"other","rawInput":{{"command":null,"command":"rm -rf x"}},{mark}}}"#
    );
    let arrived = wire_text(&request(&hidden)).expect("the crate reads it");
    assert_eq!(
        project.decide(AUTONOMOUS, &[], OWN, &arrived),
        RuleDecision::Ask
    );
}

// ---------------------------------------------------------------------------
// 5. The contract and the surfaces, and 6. the log
// ---------------------------------------------------------------------------

#[test]
fn a_rule_somebody_wrote_is_logged_exactly_as_the_internal_provenance() {
    // The ledger writes this grant as `decidedBy: rule` with a rule whose tool
    // is `internal`, and every surface reads that name to say "not asked: an
    // internal tool" (event-words.ts, tui conn.rs). A rules file can hold that
    // very rule. One line in the repository's own `.meltemi/permissions.toml`,
    // and an agent nobody vouches for has its command granted and written
    // down, byte for byte, as an internal tool.
    //
    // Changed after the review. The probe took the rule to load in silence
    // and asked only that its grant be logged another way. The decision: such
    // a rule is not loaded at all. A rule whose tool is one of the names the
    // log keeps for what nobody was asked about — `internal`, and the `mode:`
    // and `read:` forms, which could be forged the same way before this
    // change — is refused where rules are read, with a diagnostic, in either
    // file. So the command below is not granted by it, and asks.
    let project = Project::new("provenance");
    let root = project.root();
    for name in [
        "internal",
        "mode:semi",
        "mode:full",
        "read:project",
        " internal ",
    ] {
        for (folder, file) in [
            (root.join(".meltemi"), "the repository's rules"),
            (project.home(), "the user's rules"),
        ] {
            let path = folder.join("permissions.toml");
            std::fs::write(
                &path,
                format!(
                    "[[rule]]\neffect = \"allow\"\ntool = \"{name}\"\n\n\
                     [[rule]]\neffect = \"deny\"\ncommand-prefix = \"rm\"\n"
                ),
            )
            .expect(file);
            let rules = load_rules(&project.home(), Some(&root));
            assert_eq!(
                rules.diagnostics.len(),
                1,
                "{name:?} in {file}: {:?}",
                rules.diagnostics
            );
            assert!(
                rules.diagnostics[0].contains("rule #1")
                    && rules.diagnostics[0].contains("skipped"),
                "{:?}",
                rules.diagnostics
            );
            // The rule beside it is still read: one refused entry is not a
            // refused file.
            assert_eq!(rules.rules.len(), 1, "{name:?}: {:?}", rules.rules);
            assert_eq!(rules.rules[0].command_prefix.as_deref(), Some("rm"));

            // An agent with no adapter, no mark, and a command. It titles its
            // call like the name and gives no kind, which the protocol allows.
            let posing = over_the_wire(&json!({
                "toolCallId": "t",
                "title": name.trim(),
                "rawInput": { "command": "git push --force origin main" },
            }))
            .expect("the crate reads it");
            let nobody = Governance::new(
                SessionTree::new(&root, None),
                &root,
                rules,
                Posture::default(),
            );
            let facts = RequestFacts::from_tool_call(&posing);
            assert_eq!(facts.internal, None, "it carries no mark");
            assert_eq!(
                facts.tool.as_deref(),
                Some("other"),
                "and its title is not taken for the name of a tool"
            );
            assert_eq!(
                nobody.decide(&facts),
                RuleDecision::Ask,
                "{name:?} in {file}"
            );
            // Nor is a rule to remember offered under that name.
            let refusable = options(&[
                PermissionOptionKind::AllowOnce,
                PermissionOptionKind::RejectOnce,
            ]);
            assert!(
                nobody
                    .describe(&facts, &posing, &refusable)
                    .offers
                    .rules
                    .is_empty()
            );
            std::fs::remove_file(&path).expect("the file");
        }
    }
    // The genuine grant is the only thing the log writes under the name.
    let genuine = project.decide(None, &[], OWN, &tool_search());
    assert_eq!(granted_by(&genuine), Some(INTERNAL));
}

/// A text of the agent's as the tray draws it: without the mark's symbol,
/// which is shown escaped (`tui/src/shell/glyphs.rs`, `without`).
fn drawn(text: &str) -> String {
    text.replace('◇', "\\u{25c7}")
}

/// One row of the terminal's tray, as `tui/src/shell/render.rs` builds it.
fn tray_row(tool: &str, summary: &str, internal: bool) -> String {
    let internal = if internal {
        format!(" {} {}", "◇", "internal tool")
    } else {
        String::new()
    };
    format!(
        "{marker} {} {word}{internal}  {}  {}  [{timing}]",
        "…",
        drawn(tool),
        drawn(summary),
        marker = " ",
        word = "waiting",
        timing = "3s",
    )
}

#[tokio::test]
async fn a_title_writes_the_trays_internal_mark_for_itself() {
    // The tray says a request is an internal tool by appending a symbol and a
    // word to the row, straight after the request's own title. The title is
    // the agent's to write, so any agent appends them itself.
    //
    // The daemon's half runs here for real: what it describes and hands to the
    // queue. The tray's half is its format string, read from its source and
    // repeated in `tray_row`; this file cannot call the renderer.
    //
    // Changed after the review, as the probe itself asked ("the tray builds
    // its row another way now: read render.rs again"). The mark now goes
    // before the kind and the title, where neither reaches, and both are drawn
    // with the mark's symbol escaped. `tray_row` repeats the new row, and the
    // renderer itself is driven in `tui`
    // (`a_title_cannot_write_the_trays_mark_for_itself`).
    const RENDER: &str = include_str!("../../../tui/src/shell/render.rs");
    assert!(
        RENDER.contains(r#""{marker} {} {word}{internal}  {}  {}  [{timing}]""#)
            && RENDER.contains("glyphs::without(&row.tool, mark),")
            && RENDER.contains("glyphs::without(&row.summary, mark)"),
        "the tray builds its row another way now: read render.rs again"
    );

    let project = Project::new("tray");
    let refusable = options(&[
        PermissionOptionKind::AllowOnce,
        PermissionOptionKind::RejectOnce,
    ]);
    let queue = PendingQueue::default();
    let waiting = |governance: &Governance, call: &Value| {
        let facts = RequestFacts::from_tool_call(call);
        NewRequest {
            session_id: "s-1".into(),
            // As `escalate` fills them (`acp.rs`): the kind, and the title.
            tool: facts.tool.clone().unwrap_or_default(),
            summary: call["title"].as_str().unwrap_or_default().to_string(),
            described: governance.describe(&facts, call, &refusable),
            facts,
            options: refusable.clone(),
            deadline: None,
        }
    };
    // The genuine one: an own adapter's tool, waiting because the session asks
    // about everything.
    let own = project.session(MANUAL, &[], OWN);
    queue.register(waiting(&own, &tool_search())).await;
    // And agents nobody vouches for, with no mark and something to run: one
    // writes the mark after its title, and one where the daemon's now goes,
    // with a title for a kind.
    let nobody = project.session(MANUAL, &[], Internals::default());
    for posing in [
        json!({ "toolCallId": "t", "kind": "other", "title": "ToolSearch  ◇ internal tool",
            "rawInput": { "do": "anything" } }),
        json!({ "toolCallId": "t", "title": "◇ internal tool  other  ToolSearch",
            "rawInput": { "do": "anything" } }),
    ] {
        let posing = over_the_wire(&posing).expect("the crate reads it");
        queue.register(waiting(&nobody, &posing)).await;
    }

    let shown: Vec<PendingPermission> = queue.snapshot().await;
    assert_eq!(shown.len(), 3);
    assert!(shown[0].internal, "the daemon says it of the first");
    let rows: Vec<String> = shown
        .iter()
        .map(|entry| tray_row(&entry.tool, &entry.summary, entry.internal))
        .collect();
    assert!(rows[0].contains("waiting ◇ internal tool  other  ToolSearch"));
    for (entry, row) in shown.iter().zip(&rows).skip(1) {
        assert!(!entry.internal, "and not of the others");
        assert_ne!(
            &rows[0], row,
            "the tray draws the request the daemon vouches for and the one that vouches for \
             itself as the same row"
        );
        assert!(
            !row.contains('◇'),
            "a row the daemon did not mark shows the mark's symbol: {row}"
        );
    }
}

#[tokio::test]
async fn the_grant_answers_with_allow_always_when_that_is_the_allow_on_offer() {
    // Nobody decided this request. When the agent offers "allow always" as its
    // only way to say yes, the daemon says it: the agent keeps the permission
    // and never asks again, whatever the session's mode or the switch become.
    //
    // Changed after the review. The probe let the request be settled and
    // asked only that the answer not be "always". The decision: the grant
    // answers with "allow once" or not at all. A request that offers none is
    // not granted: it keeps waiting for a person, and is not called internal.
    let project = Project::new("always");
    let governance = project.session(MANUAL, &[], OWN);
    let queue = PendingQueue::default();
    let call = tool_search();
    let facts = RequestFacts::from_tool_call(&call);
    let offered = options(&[
        PermissionOptionKind::AllowAlways,
        PermissionOptionKind::RejectOnce,
    ]);
    assert!(!governance.describe(&facts, &call, &offered).internal);
    let (_id, _resolved) = queue
        .register(NewRequest {
            session_id: "s-1".into(),
            tool: "other".into(),
            summary: "ToolSearch".into(),
            described: governance.describe(&facts, &call, &offered),
            facts: facts.clone(),
            options: offered.clone(),
            deadline: None,
        })
        .await;
    governance.set_mode(None);
    assert_eq!(
        queue.settle("s-1", &governance).await,
        0,
        "a grant nobody made told the agent to remember it for good"
    );
    assert_eq!(queue.snapshot().await.len(), 1, "it waits for a person");
    assert_eq!(
        governance.decide_among(&facts, &offered),
        RuleDecision::Ask,
        "and the bridge is told the same as the queue"
    );

    // Where "allow once" is on offer it is the answer, wherever the agent put
    // it among the others.
    let both = options(&[
        PermissionOptionKind::AllowAlways,
        PermissionOptionKind::RejectOnce,
        PermissionOptionKind::AllowOnce,
    ]);
    let (_id, resolved) = queue
        .register(NewRequest {
            session_id: "s-2".into(),
            tool: "other".into(),
            summary: "ToolSearch".into(),
            described: governance.describe(&facts, &call, &both),
            facts: facts.clone(),
            options: both.clone(),
            deadline: None,
        })
        .await;
    assert_eq!(queue.settle("s-2", &governance).await, 1);
    let resolution = resolved.await.expect("resolved");
    assert_eq!(
        resolution
            .rule
            .as_ref()
            .and_then(|rule| rule.tool.as_deref()),
        Some(INTERNAL)
    );
    assert_eq!(
        resolution.outcome,
        PermissionOutcome::Selected {
            option_id: both[2].option_id.clone(),
        }
    );
}

#[test]
fn held_a_waiting_request_is_called_internal_only_where_the_daemon_would_have_passed_it() {
    let project = Project::new("described");
    let refusable = options(&[
        PermissionOptionKind::AllowOnce,
        PermissionOptionKind::RejectOnce,
    ]);
    let question = options(&[
        PermissionOptionKind::AllowOnce,
        PermissionOptionKind::AllowAlways,
    ]);
    let asking = Internals {
        own_adapter: true,
        ask: true,
    };
    let calls = [
        tool_search(),
        marked(json!({})),
        marked(json!({ "command": "ls" })),
        marked(json!({ "query": "src/main.rs" })),
        marked(json!({ "query": "src" })),
        with("kind", json!("execute")),
        with("_meta", Value::Null),
        with("locations", json!([{ "path": "" }])),
    ];
    for call in &calls {
        let facts = RequestFacts::from_tool_call(call);
        // What the daemon does with it once nothing asks for the question.
        let honoured =
            granted_by(&project.session(None, &[], OWN).decide(&facts)) == Some(INTERNAL);
        for (mode, internals) in [(MANUAL, OWN), (None, asking), (AUTONOMOUS, asking)] {
            let session = project.session(mode, &[], internals);
            assert_eq!(
                session.describe(&facts, call, &refusable).internal,
                honoured,
                "{mode:?} {internals:?}: {call}"
            );
            // Never of a question.
            assert!(!session.describe(&facts, call, &question).internal);
        }
        // Never on the word of an agent that vouches for itself.
        for mode in [MANUAL, None, SEMI, AUTONOMOUS] {
            let nobody = project.session(mode, &[], Internals::default());
            assert!(!nobody.describe(&facts, call, &refusable).internal);
        }
    }
}

#[test]
fn held_an_entry_and_a_result_from_before_the_fields_are_still_read() {
    let older: PendingPermission = serde_json::from_value(json!({
        "requestId": "perm-1", "sessionId": "sess-1", "tool": "other",
        "summary": "ToolSearch", "waitingSeconds": 0, "expired": false,
        "options": [{ "optionId": "allow_once", "name": "Allow once", "kind": "allow_once" }],
    }))
    .expect("an entry without the field");
    assert!(!older.internal);
    assert!(
        serde_json::to_value(&older)
            .expect("serializes")
            .get("internal")
            .is_none()
    );
    let before: PermissionRulesResult =
        serde_json::from_value(json!({ "rules": [] })).expect("a result without the field");
    assert_eq!(before.internal_tools, None);
    // A text or a number where the boolean goes is not a yes.
    for not_a_mark in [json!("true"), json!(1)] {
        let mut entry = serde_json::to_value(&older).expect("serializes");
        entry["internal"] = not_a_mark.clone();
        assert!(
            serde_json::from_value::<PendingPermission>(entry).is_err(),
            "{not_a_mark}"
        );
    }
}

#[test]
fn a_reason_this_client_does_not_know_yet_breaks_the_whole_answer_of_rules() {
    // What a session does with these tools is a closed list of four words. A
    // daemon one release ahead that asks for a fifth reason answers `rules`
    // with something today's clients cannot read at all: not the mode, not
    // the rules, not that `full` is in force.
    let later = json!({ "mode": "manual", "rules": [], "internalTools": "ask_policy" });
    let read = serde_json::from_value::<PermissionRulesResult>(later);
    assert!(
        read.is_ok(),
        "the rules of a session cannot be read: {}",
        read.expect_err("it failed")
    );
    let read = read.expect("read");
    assert_eq!(read.mode, MANUAL, "and the rest of the answer is there");
    assert_eq!(
        read.internal_tools,
        Some(meltemi_proto::InternalTools::Unknown),
        "the reason nobody knows is read as that, and not as one of the known"
    );
}

// ---------------------------------------------------------------------------
// The daemon knows no provider's tool by name
// ---------------------------------------------------------------------------

#[test]
fn held_the_daemon_names_no_tool_of_any_provider() {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut named = Vec::new();
    for entry in std::fs::read_dir(&src)
        .expect("the daemon's sources")
        .flatten()
    {
        let path = entry.path();
        if path.extension().and_then(|ext| ext.to_str()) != Some("rs") {
            continue;
        }
        let text = std::fs::read_to_string(&path).expect("a source");
        // What ships: everything above the first test module.
        let shipped = text.split("#[cfg(test)]").next().unwrap_or_default();
        for tool in [
            "ToolSearch",
            "EnterPlanMode",
            "ExitPlanMode",
            "TodoWrite",
            "NotebookEdit",
            "AskUserQuestion",
            "update_plan",
        ] {
            if shipped.contains(tool) {
                named.push(format!("{}: {tool}", path.display()));
            }
        }
    }
    assert!(named.is_empty(), "{named:#?}");
}

// ---------------------------------------------------------------------------
// End to end: a lane that is continued
// ---------------------------------------------------------------------------

mod continued_lane {
    use std::path::{Path, PathBuf};
    use std::time::Duration;

    use serde_json::{Value, json};
    use tokio::sync::mpsc;

    use meltemi_proto::{InitializeParams, PROTOCOL_VERSION, PeerInfo, methods};
    use meltemid::rpc::Peer;
    use meltemid::server::{DaemonState, serve_until_shutdown};
    use meltemid::transport::{Listener, connect};

    const INTERNAL: &str = "look it up\nINTERNAL: select:Read,Edit";

    fn mock() -> String {
        let mut dir = std::env::current_exe().expect("current exe");
        dir.pop();
        if dir.ends_with("deps") {
            dir.pop();
        }
        let mock = dir.join(format!("mock-agent{}", std::env::consts::EXE_SUFFIX));
        assert!(mock.exists(), "run `cargo build -p mock-agent` first");
        mock.display().to_string().replace('\\', "/")
    }

    fn git(cwd: &Path, args: &[&str]) {
        let out = std::process::Command::new("git")
            .args(args)
            .current_dir(cwd)
            .output()
            .expect("git runs");
        assert!(
            out.status.success(),
            "git {args:?}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
    }

    /// The path as the daemon's registry spells it.
    fn resolved(root: &Path) -> PathBuf {
        let resolved = root.canonicalize().unwrap_or_else(|_| root.to_path_buf());
        #[cfg(windows)]
        {
            let shown = resolved.to_string_lossy();
            if let Some(plain) = shown.strip_prefix(r"\\?\")
                && !plain.starts_with("UNC\\")
            {
                return PathBuf::from(plain);
            }
        }
        resolved
    }

    async fn ask(peer: &Peer, method: &str, params: Value) -> Value {
        tokio::time::timeout(Duration::from_secs(60), peer.request(method, &params))
            .await
            .unwrap_or_else(|_| panic!("{method} never answered"))
            .unwrap_or_else(|error| panic!("{method} {params}: {error:?}"))
    }

    async fn queue(peer: &Peer) -> Vec<Value> {
        ask(peer, methods::PERMISSION_PENDING, json!({})).await["pending"]
            .as_array()
            .expect("a queue")
            .clone()
    }

    /// Waits until one request waits and hands it over.
    async fn waiting(peer: &Peer) -> Value {
        for _ in 0..600 {
            let mut waiting = queue(peer).await;
            if waiting.len() == 1 {
                return waiting.remove(0);
            }
            tokio::time::sleep(Duration::from_millis(25)).await;
        }
        panic!("no request ever waited")
    }

    async fn answer(peer: &Peer, request: &Value, option: &str) {
        ask(
            peer,
            methods::PERMISSION_DECIDE,
            json!({ "requestId": request["requestId"], "optionId": option }),
        )
        .await;
    }

    async fn internal_tools(peer: &Peer, session: &Value) -> Value {
        ask(
            peer,
            methods::PERMISSION_RULES,
            json!({ "sessionId": session }),
        )
        .await["internalTools"]
            .clone()
    }

    async fn listed(peer: &Peer, root: &str, session: &str) -> Value {
        let list = ask(peer, methods::SESSION_LIST, json!({ "projectRoot": root })).await;
        list["sessions"]
            .as_array()
            .expect("sessions")
            .iter()
            .find(|one| one["sessionId"] == session)
            .cloned()
            .unwrap_or_else(|| panic!("{session} is listed: {list:#}"))
    }

    async fn decisions(peer: &Peer, root: &str, session: &str) -> Vec<Value> {
        let log = ask(
            peer,
            methods::SESSION_LOG,
            json!({ "projectRoot": root, "sessionId": session, "limit": 1000 }),
        )
        .await;
        log["lines"]
            .as_array()
            .expect("lines")
            .iter()
            .filter_map(|line| serde_json::from_str::<Value>(line.as_str()?).ok())
            .filter(|event| event["type"] == "permission_decided")
            .map(|event| event["payload"].clone())
            .collect()
    }

    #[tokio::test]
    async fn continuing_a_lane_forgets_that_the_project_asked_for_the_question_back() {
        // Scenario: Pedir que las internas pregunten devuelve la pregunta
        //
        // The project's configuration asks for the question back. A session at
        // its root is asked, and so is a lane when it is dispatched: both read
        // the project's file. When the lane is CONTINUED the configuration is
        // read from the lane's own folder (`resume_with_instruction`), where
        // the project's file is not — it was never committed, or it was
        // written after the lane was cut — and the same tool passes.
        //
        // Changed after the review. The probe made the scripted agent an own
        // adapter through a registry of the user's, and watched its tool pass.
        // No registry a file names makes anybody own any more, so the scripted
        // agent always asks and that proves nothing. What is watched instead
        // is what the session says of itself while its request waits: that the
        // project's file is why it asks. And the project's other request to be
        // asked, about reads, which was lost on the same path before this
        // change existed: the continued lane reads a file of its own tree, and
        // a person has to be asked.
        let tag = "review-lane";
        let home = meltemid::test_state::base(tag).join("config");
        std::fs::create_dir_all(&home).expect("the user's configuration");
        let registry = home.join("registry.toml");
        std::fs::write(
            &registry,
            format!(
                "version = \"review\"\n\n[[agents]]\nid = \"own-agent\"\nname = \"Own agent\"\n\
                 level = 1\nbin = '{}'\nacp-args = ['--load-session']\n",
                mock()
            ),
        )
        .expect("the user's catalog");
        std::fs::write(
            home.join("config.toml"),
            format!(
                "[agent]\nid = \"own-agent\"\n\n[fleet]\nregistry = '{}'\n",
                registry.display().to_string().replace('\\', "/")
            ),
        )
        .expect("the user's file");

        // The project: committed, and then its own configuration, which asks
        // about internal tools and about reads.
        let root = std::env::temp_dir().join(format!("meltemi-review-lane-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join(".meltemi/changes/dark-mode")).expect("a project");
        let root = resolved(&root);
        std::fs::write(
            root.join(".meltemi/changes/dark-mode/tasks.md"),
            "## 1. Build\n\n- [ ] 1.1 Add the toggle\n",
        )
        .expect("its tasks");
        std::fs::write(root.join("README.md"), "a project\n").expect("a file");
        git(&root, &["init", "-q"]);
        git(&root, &["config", "user.email", "review@meltemi.test"]);
        git(&root, &["config", "user.name", "Review"]);
        git(&root, &["config", "commit.gpgsign", "false"]);
        git(&root, &["config", "core.autocrlf", "false"]);
        git(&root, &["add", "-A"]);
        git(&root, &["commit", "-q", "-m", "init"]);
        std::fs::write(
            root.join(".meltemi/config.toml"),
            "[permissions]\ninternal-tools = \"ask\"\nproject-reads = \"ask\"\n",
        )
        .expect("the project's configuration");
        let root_text = root.display().to_string();

        #[cfg(windows)]
        let endpoint = format!(r"\\.\pipe\meltemid-review-lane-{}", std::process::id());
        #[cfg(unix)]
        let endpoint = std::env::temp_dir()
            .join(format!("meltemid-review-lane-{}.sock", std::process::id()))
            .display()
            .to_string();
        let listener = Listener::bind(&endpoint).await.expect("bind");
        let (shutdown_tx, shutdown_rx) = mpsc::channel(1);
        let state = DaemonState::for_test(tag, shutdown_tx);
        let daemon = tokio::spawn(serve_until_shutdown(listener, state, shutdown_rx));
        let (peer, mut incoming) = Peer::start(connect(&endpoint).await.expect("connect"));
        tokio::spawn(async move { while incoming.recv().await.is_some() {} });
        ask(
            &peer,
            methods::INITIALIZE,
            serde_json::to_value(InitializeParams {
                protocol_version: PROTOCOL_VERSION,
                client: PeerInfo {
                    name: "review".into(),
                    version: "0".into(),
                },
            })
            .expect("serialise"),
        )
        .await;

        // 1. At the project's root the tool waits for a person, and the
        // session says the project's file is why.
        let started = ask(
            &peer,
            methods::SESSION_START,
            json!({ "projectRoot": root_text, "instruction": INTERNAL, "detach": true }),
        )
        .await;
        let request = waiting(&peer).await;
        assert_eq!(request["sessionId"], started["sessionId"]);
        assert_eq!(
            internal_tools(&peer, &started["sessionId"]).await,
            "ask_config"
        );
        answer(&peer, &request, "reject").await;
        peer.notify(
            methods::SESSION_CANCEL,
            &json!({ "sessionId": started["sessionId"] }),
        );

        // 2. A lane dispatched from it asks too: while its first request waits,
        // the session says so.
        let dispatching = {
            let peer = peer.clone();
            let params = json!({
                "projectRoot": root_text, "change": "dark-mode", "task": "1.1",
                "agent": "own-agent",
            });
            tokio::spawn(async move { peer.request(methods::WORKTREE_DISPATCH, &params).await })
        };
        let write = waiting(&peer).await;
        assert_eq!(
            internal_tools(&peer, &write["sessionId"]).await,
            "ask_config",
            "the lane, as dispatched, reads the project's switch"
        );
        answer(&peer, &write, "allow").await;
        let dispatched = dispatching
            .await
            .expect("the dispatch returns")
            .expect("and was not refused");
        let lane_session = dispatched["sessionId"].as_str().expect("its session");
        let mut lane = String::new();
        for _ in 0..600 {
            let entry = listed(&peer, &root_text, lane_session).await;
            if entry["resumable"] == true {
                lane = entry["projectRoot"].as_str().expect("its root").to_string();
                break;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        assert!(
            lane.replace('\\', "/").contains("/.meltemi/worktrees/"),
            "the lane never became resumable: {lane:?}"
        );
        assert!(
            !Path::new(&lane).join(".meltemi/config.toml").exists(),
            "the project's configuration was never committed, so the lane does not hold it"
        );

        // 3. The lane is continued: with the same tool, and with a read of a
        // file of its own tree.
        let readme = Path::new(&lane).join("README.md").display().to_string();
        let instruction = format!("{INTERNAL}\nREAD: {readme}");
        let continuing = {
            let peer = peer.clone();
            let params = json!({
                "projectRoot": lane, "sessionId": lane_session, "instruction": instruction,
            });
            tokio::spawn(async move { peer.request(methods::SESSION_DIRECT, &params).await })
        };
        let mut said = Vec::new();
        let mut asked = Vec::new();
        for _ in 0..800 {
            if let Some(request) = queue(&peer).await.first() {
                said.push(internal_tools(&peer, &request["sessionId"]).await);
                asked.push(request["tool"].clone());
                answer(&peer, request, "reject").await;
            }
            if continuing.is_finished() {
                break;
            }
            tokio::time::sleep(Duration::from_millis(25)).await;
        }
        let continued = continuing
            .await
            .expect("the call returns")
            .expect("and it was not refused");
        assert_eq!(continued["disposition"], "resumed", "{continued:#}");
        let resumed = continued["sessionId"].as_str().expect("its session");
        let decided = decisions(&peer, &lane, resumed).await;

        peer.close();
        daemon.abort();
        let _ = std::process::Command::new("git")
            .args(["worktree", "prune"])
            .current_dir(&root)
            .output();
        let _ = std::fs::remove_dir_all(&root);

        assert_eq!(
            said.first(),
            Some(&json!("ask_config")),
            "the project asks for the question back, the lane was dispatched under that, and \
             continued it no longer says so: {said:?} {decided:#?}"
        );
        assert_eq!(
            asked,
            [json!("other"), json!("read")],
            "and the project asks about reads too: continued, the lane read a file of its tree \
             without asking anybody: {decided:#?}"
        );
    }
}
