// SPDX-License-Identifier: Apache-2.0

//! Conformance suite: the serde types of `meltemi-proto` must serialize in
//! accordance with the JSON Schemas under `proto/schemas/v1/`, which are the
//! source of truth of the contract.

use meltemi_proto::*;
use serde_json::{Value, json};

fn schema_doc(file: &str) -> Value {
    let path = format!(
        "{}/../schemas/v1/{file}.schema.json",
        env!("CARGO_MANIFEST_DIR")
    );
    let raw =
        std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("cannot read schema {path}: {e}"));
    serde_json::from_str(&raw).unwrap_or_else(|e| panic!("schema {path} is not valid JSON: {e}"))
}

/// Builds a validator for one `$defs` entry of a schema file. The `$defs`
/// section is grafted onto a synthetic root so internal `#/$defs/...`
/// references keep resolving.
fn validator_for_def(file: &str, def: &str) -> jsonschema::Validator {
    let doc = schema_doc(file);
    let schema = json!({
        "$schema": "https://json-schema.org/draft/2020-12/schema",
        "$ref": format!("#/$defs/{def}"),
        "$defs": doc["$defs"].clone(),
    });
    jsonschema::options()
        .should_validate_formats(true)
        .build(&schema)
        .unwrap_or_else(|e| panic!("schema {file}#/$defs/{def} does not compile: {e}"))
}

#[track_caller]
fn assert_conforms<T: serde::Serialize>(file: &str, def: &str, value: &T) {
    let instance = serde_json::to_value(value).expect("serialization failed");
    let validator = validator_for_def(file, def);
    let errors: Vec<String> = validator
        .iter_errors(&instance)
        .map(|e| format!("{} (at {})", e, e.instance_path()))
        .collect();
    assert!(
        errors.is_empty(),
        "instance does not conform to {file}#/$defs/{def}:\n{instance:#}\nerrors:\n{}",
        errors.join("\n")
    );
}

#[track_caller]
fn assert_rejected(file: &str, def: &str, instance: &Value) {
    let validator = validator_for_def(file, def);
    assert!(
        validator.validate(instance).is_err(),
        "instance unexpectedly conforms to {file}#/$defs/{def}:\n{instance:#}"
    );
}

fn peer() -> PeerInfo {
    PeerInfo {
        name: "meltemi-devclient".into(),
        version: "0.1.0".into(),
    }
}

const TS: &str = "2026-07-11T12:00:00Z";

fn event(kind: SessionEventKind) -> SessionEvent {
    SessionEvent {
        v: SESSION_EVENT_VERSION,
        ts: TS.into(),
        kind,
    }
}

#[test]
fn initialize_conforms() {
    assert_conforms(
        "initialize",
        "params",
        &InitializeParams {
            protocol_version: PROTOCOL_VERSION,
            client: peer(),
        },
    );
    assert_conforms(
        "initialize",
        "result",
        &InitializeResult {
            protocol_version: PROTOCOL_VERSION,
            daemon: PeerInfo {
                name: "meltemid".into(),
                version: "0.1.0".into(),
            },
        },
    );
}

/// Every state the contract declares, in declaration order.
///
/// A list, because Rust cannot iterate an enum — which is exactly the problem
/// this constant exists to bound. Adding a variant without adding it here is
/// caught by [`the_state_enum_is_the_same_in_rust_and_in_both_schemas`], not by
/// the compiler.
const ALL_SESSION_STATES: [SessionState; 6] = [
    SessionState::Starting,
    SessionState::Active,
    SessionState::WaitingPermission,
    SessionState::WaitingInstruction,
    SessionState::Ended,
    SessionState::Interrupted,
];

/// The session-state enum is written FOUR times — once in Rust and once in each
/// of the three schemas that define it independently — and until this test
/// nothing compared them. A state present in Rust and missing from a schema is
/// a conformance failure that only shows up when a real daemon sends a real
/// session; a state in one schema and not another is a contract that
/// contradicts itself.
///
/// The third schema arrived with `session/state` (estado-en-vivo): the
/// notification carries the enum too, so it has to be held to the same
/// comparison as the two that came before it.
#[test]
fn the_state_enum_is_the_same_in_rust_and_in_both_schemas() {
    let in_rust: Vec<String> = ALL_SESSION_STATES
        .iter()
        .map(|state| {
            serde_json::to_value(state)
                .expect("a state serializes")
                .as_str()
                .expect("as a string")
                .to_string()
        })
        .collect();

    for schema in ["status", "session-list", "session-state"] {
        let text = std::fs::read_to_string(format!("../schemas/v1/{schema}.schema.json"))
            .unwrap_or_else(|e| panic!("read {schema}.schema.json: {e}"));
        let doc: serde_json::Value = serde_json::from_str(&text).expect("valid JSON");
        let in_schema: Vec<String> = doc["$defs"]["sessionState"]["enum"]
            .as_array()
            .unwrap_or_else(|| panic!("{schema} declares sessionState"))
            .iter()
            .map(|v| v.as_str().expect("a string").to_string())
            .collect();
        assert_eq!(
            in_rust, in_schema,
            "`{schema}.schema.json` and the Rust enum disagree about session states"
        );
    }
}

#[test]
fn status_conforms() {
    let states = ALL_SESSION_STATES;
    assert_conforms(
        "status",
        "result",
        &StatusResult {
            daemon_version: "0.1.0".into(),
            uptime_seconds: 42,
            sessions: states
                .into_iter()
                .map(|state| SessionSummary {
                    session_id: "sess-1".into(),
                    agent_command: vec!["mock-agent".into(), "--flag".into()],
                    state,
                })
                .collect(),
        },
    );
    // Empty session list is valid too.
    assert_conforms(
        "status",
        "result",
        &StatusResult {
            daemon_version: "0.1.0".into(),
            uptime_seconds: 0,
            sessions: vec![],
        },
    );
}

#[test]
fn propose_conforms() {
    assert_conforms(
        "propose",
        "params",
        &ProposeParams {
            idea: "add dark mode to the settings page".into(),
            project_root: "C:\\repos\\fixture".into(),
            agent: None,
        },
    );
    let statuses = [
        TurnStatus::Completed,
        TurnStatus::Cancelled,
        TurnStatus::Refused,
        TurnStatus::MaxTokens,
        TurnStatus::MaxTurnRequests,
    ];
    for status in statuses {
        assert_conforms(
            "propose",
            "result",
            &ProposeResult {
                change_name: "add-dark-mode".into(),
                proposal_path: "C:\\repos\\fixture\\.meltemi\\changes\\add-dark-mode\\proposal.md"
                    .into(),
                status,
                denied_permissions: 0,
                empty_turn: false,
            },
        );
    }
    // A turn that suffered denials declares the count (honesty of result).
    assert_conforms(
        "propose",
        "result",
        &ProposeResult {
            change_name: "add-dark-mode".into(),
            proposal_path: "/repo/.meltemi/changes/add-dark-mode/proposal.md".into(),
            status: TurnStatus::Completed,
            denied_permissions: 3,
            empty_turn: false,
        },
    );
}

/// The empty-turn verdict (turno-vacio-es-error design D3, D7): additive,
/// present only when true, so a turn that carried work leaves no key behind and
/// a client written before the field reads the same bytes it always did.
#[test]
fn an_empty_turn_verdict_is_present_only_when_true() {
    let worked = ProposeResult {
        change_name: "add-dark-mode".into(),
        proposal_path: "/repo/.meltemi/changes/add-dark-mode/proposal.md".into(),
        status: TurnStatus::Completed,
        denied_permissions: 0,
        empty_turn: false,
    };
    let bytes = serde_json::to_value(&worked).unwrap();
    assert!(
        bytes.get("emptyTurn").is_none(),
        "a turn that carried work leaves no key: {bytes:#}"
    );
    let empty = ProposeResult {
        empty_turn: true,
        ..worked
    };
    assert_conforms("propose", "result", &empty);
    assert_eq!(serde_json::to_value(&empty).unwrap()["emptyTurn"], true);
    // The status is what the agent reported; the verdict sits beside it.
    assert_eq!(serde_json::to_value(&empty).unwrap()["status"], "completed");

    // Every result that reports a turn declares it; written out as false it is
    // not a verdict at all, and the schema says so.
    for (file, def) in [
        ("propose", "result"),
        ("session-start", "result"),
        ("session-direct", "result"),
        ("worktree", "dispatchResult"),
        ("sdd", "result"),
    ] {
        let schema = std::fs::read_to_string(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../schemas/v1")
                .join(format!("{file}.schema.json")),
        )
        .unwrap();
        assert!(
            schema.contains("\"emptyTurn\""),
            "{file} declares the verdict in its {def}"
        );
    }
    let mut forged = bytes;
    forged["emptyTurn"] = serde_json::json!(false);
    assert_rejected("propose", "result", &forged);

    // The empty turn is its own event in the log, and it validates.
    assert_conforms(
        "session-event",
        "sessionEvent",
        &event(SessionEventKind::TurnEmpty {
            stop_reason: TurnStatus::Completed,
        }),
    );

    // And the activity counts them; zero is what a cell without any says.
    let activity = UsageActivity {
        empty_turns: 2,
        ..UsageActivity::default()
    };
    assert_conforms("analytics", "activity", &activity);
    assert_eq!(serde_json::to_value(&activity).unwrap()["emptyTurns"], 2);
    assert_eq!(
        serde_json::to_value(UsageActivity::default()).unwrap()["emptyTurns"],
        0
    );
}

/// The additive agent selector: naming one conforms, and omitting it produces
/// the very bytes a client sent before the field existed.
#[test]
fn propose_and_explore_take_an_optional_agent() {
    let named = ProposeParams {
        idea: "add dark mode to the settings page".into(),
        project_root: "C:\\repos\\fixture".into(),
        agent: Some("claude-code".into()),
    };
    assert_conforms("propose", "params", &named);
    let omitted = ProposeParams {
        agent: None,
        ..named.clone()
    };
    assert_conforms("propose", "params", &omitted);
    assert_eq!(
        serde_json::to_value(&omitted).unwrap(),
        json!({ "idea": "add dark mode to the settings page", "projectRoot": "C:\\repos\\fixture" }),
        "omitting the agent must serialize exactly as before the field existed"
    );

    let explore = SddExploreParams {
        project_root: "C:\\repos\\fixture".into(),
        topic: "how should the launcher work".into(),
        agent: Some("subscription-profile".into()),
    };
    assert_conforms("sdd", "exploreParams", &explore);
    assert_conforms(
        "sdd",
        "exploreParams",
        &SddExploreParams {
            agent: None,
            ..explore.clone()
        },
    );
    // An empty name is not a name: it would resolve to nothing in silence.
    assert_rejected(
        "propose",
        "params",
        &json!({ "idea": "i", "projectRoot": "/r", "agent": "" }),
    );
    assert_rejected(
        "sdd",
        "exploreParams",
        &json!({ "projectRoot": "/r", "agent": "" }),
    );
}

#[test]
fn permission_rules_and_queue_conform() {
    let rule = PermissionRule {
        effect: PermissionRuleEffect::Allow,
        tool: Some("edit".into()),
        exact: false,
        command_prefix: None,
        path_prefix: Some("/repo/src".into()),
        scope: PermissionRuleScope::Project,
    };
    assert_conforms("permission", "rule", &rule);
    // A bare deny rule (matches anything of its scope) is valid.
    assert_conforms(
        "permission",
        "rule",
        &PermissionRule {
            effect: PermissionRuleEffect::Deny,
            tool: None,
            exact: false,
            command_prefix: None,
            path_prefix: None,
            scope: PermissionRuleScope::Global,
        },
    );

    let pending = PendingPermission {
        waiting_rule: None,
        coordinator_session_id: None,
        request_id: "req-1".into(),
        session_id: "sess-1".into(),
        tool: "write-proposal".into(),
        summary: "Write proposal.md".into(),
        options: vec![PermissionOption {
            option_id: "allow".into(),
            name: "Allow".into(),
            kind: PermissionOptionKind::AllowOnce,
        }],
        waiting_seconds: 12,
        expires_in_seconds: Some(108),
        expired: false,
        suggested_rule: Some(rule.clone()),
        command: None,
        path: Some("src/main.rs".into()),
        more_paths: vec!["src/b.rs".into()],
        preview: Some(PermissionPreview {
            created: false,
            lines: vec![" a".into(), "-b".into(), "+c".into()],
            omitted_lines: 3,
        }),
        governs: true,
        offers: vec![
            PermissionRule {
                scope: PermissionRuleScope::Session,
                ..rule.clone()
            },
            rule.clone(),
        ],
        no_rule: None,
        offered_mode: Some(AutonomyMode::Semi),
        internal: false,
    };
    assert_conforms("permission", "pendingPermission", &pending);
    // Every reason there can be for offering no rule, beside the command it is
    // about.
    for reason in [
        NoRuleReason::Question,
        NoRuleReason::NoTool,
        NoRuleReason::NoTarget,
        NoRuleReason::NoSingleApproval,
        NoRuleReason::Meltemi,
        NoRuleReason::OneOff,
        NoRuleReason::FixedPosture,
        NoRuleReason::Manual,
    ] {
        assert_conforms(
            "permission",
            "pendingPermission",
            &PendingPermission {
                waiting_rule: None,
                command: Some("meltemi status".into()),
                path: None,
                preview: None,
                governs: false,
                offers: vec![],
                suggested_rule: None,
                offered_mode: None,
                no_rule: Some(reason),
                ..pending.clone()
            },
        );
    }
    // An expired entry (negative remaining) is still valid and shown.
    assert_conforms(
        "permission",
        "pendingPermission",
        &PendingPermission {
            waiting_rule: None,
            expires_in_seconds: Some(-4),
            expired: true,
            suggested_rule: None,
            ..pending.clone()
        },
    );
    // A deadline-free entry (waiting for the human) omits the field.
    assert_conforms(
        "permission",
        "pendingPermission",
        &PendingPermission {
            waiting_rule: None,
            expires_in_seconds: None,
            suggested_rule: None,
            ..pending.clone()
        },
    );

    assert_conforms(
        "permission",
        "pendingResult",
        &PermissionPendingResult {
            pending: vec![pending.clone()],
        },
    );
    assert_conforms(
        "permission",
        "changedParams",
        &PermissionChangedParams {
            pending: vec![pending],
        },
    );

    assert_conforms(
        "permission",
        "decideParams",
        &PermissionDecideParams {
            request_id: "req-1".into(),
            option_id: Some("allow".into()),
            persist_rule: Some(rule.clone()),
        },
    );
    // What governs a live session, and taking a rule back.
    assert_conforms(
        "permission",
        "rulesParams",
        &PermissionRulesParams {
            session_id: "sess-1".into(),
        },
    );
    assert_conforms(
        "permission",
        "rulesResult",
        &PermissionRulesResult {
            waiting: vec![],
            mode: None,
            until: None,
            returns_to: None,
            rules: vec![
                ReachingRule {
                    rule: PermissionRule {
                        scope: PermissionRuleScope::Session,
                        ..rule.clone()
                    },
                    file: None,
                },
                ReachingRule {
                    rule: rule.clone(),
                    file: Some("/repo/.meltemi/permissions.toml".into()),
                },
            ],
            internal_tools: None,
        },
    );
    assert_conforms(
        "permission",
        "forgetParams",
        &PermissionForgetParams {
            session_id: "sess-1".into(),
            rule: PermissionRule {
                scope: PermissionRuleScope::Session,
                ..rule
            },
        },
    );
    assert_conforms(
        "permission",
        "forgetResult",
        &PermissionForgetResult { forgotten: true },
    );
    // A cancel (deny) carries no option id.
    assert_conforms(
        "permission",
        "decideParams",
        &PermissionDecideParams {
            request_id: "req-1".into(),
            option_id: None,
            persist_rule: None,
        },
    );
    for status in [
        PermissionDecideStatus::Applied,
        PermissionDecideStatus::AlreadyResolved,
    ] {
        assert_conforms(
            "permission",
            "decideResult",
            &PermissionDecideResult {
                status,
                rule_saved: None,
                rule_file: None,
                rule_accepted: None,
            },
        );
    }
    // A decision that stands with a rule that could not be written.
    assert_conforms(
        "permission",
        "decideResult",
        &PermissionDecideResult {
            status: PermissionDecideStatus::Applied,
            rule_saved: Some(false),
            rule_file: Some("/repo/.meltemi/permissions.toml".into()),
            rule_accepted: None,
        },
    );
    // A rule of the project written and not accepted on this machine.
    assert_conforms(
        "permission",
        "decideResult",
        &PermissionDecideResult {
            status: PermissionDecideStatus::Applied,
            rule_saved: Some(true),
            rule_file: Some("/repo/.meltemi/permissions.toml".into()),
            rule_accepted: Some(false),
        },
    );
    assert_rejected(
        "permission",
        "decideResult",
        &json!({ "status": "applied", "ruleAccepted": "yes" }),
    );
}

#[test]
fn the_autonomy_of_a_live_session_conforms() {
    for mode in AutonomyMode::BY_LIST.into_iter().map(Some).chain([None]) {
        assert_conforms(
            "session-autonomy",
            "params",
            &SessionSetAutonomyParams {
                session_id: "sess-1".into(),
                mode,
                until: None,
                acknowledged: false,
            },
        );
        assert_conforms(
            "session-autonomy",
            "result",
            &SessionSetAutonomyResult {
                mode,
                until: None,
                resolved: 2,
            },
        );
    }
}

#[test]
fn full_conforms_only_with_its_reach_and_its_declaration() {
    // Scenario: Sin la declaración no se activa
    for until in [AutonomyUntil::Turn, AutonomyUntil::Session] {
        assert_conforms(
            "session-autonomy",
            "params",
            &SessionSetAutonomyParams {
                session_id: "sess-1".into(),
                mode: Some(AutonomyMode::Full),
                until: Some(until),
                acknowledged: true,
            },
        );
        assert_conforms(
            "session-autonomy",
            "result",
            &SessionSetAutonomyResult {
                mode: Some(AutonomyMode::Full),
                until: Some(until),
                resolved: 0,
            },
        );
    }
    for refused in [
        json!({"sessionId": "sess-1", "mode": "full"}),
        json!({"sessionId": "sess-1", "mode": "full", "until": "turn"}),
        json!({"sessionId": "sess-1", "mode": "full", "acknowledged": true}),
        json!({"sessionId": "sess-1", "mode": "full", "until": "turn", "acknowledged": false}),
        json!({"sessionId": "sess-1", "mode": "full", "until": "forever", "acknowledged": true}),
        // No other mode ends on its own.
        json!({"sessionId": "sess-1", "mode": "semi", "until": "turn"}),
        json!({"sessionId": "sess-1", "until": "session"}),
    ] {
        assert_rejected("session-autonomy", "params", &refused);
    }
    // The declaration alone asks for nothing.
    assert_conforms(
        "session-autonomy",
        "params",
        &SessionSetAutonomyParams {
            session_id: "sess-1".into(),
            mode: Some(AutonomyMode::Semi),
            until: None,
            acknowledged: true,
        },
    );
    // The boundary is not how many modes there are: it is that none skips the
    // proxy, and a name that is not a mode is still not one.
    assert_eq!(AutonomyMode::ALL.len(), 4);
    assert_eq!(AutonomyMode::parse("full"), Some(AutonomyMode::Full));
    assert_eq!(AutonomyMode::parse("bypass"), None);
    assert_eq!(AutonomyMode::BY_LIST.len(), 3);
    assert!(!AutonomyMode::BY_LIST.contains(&AutonomyMode::Full));
    assert_eq!(AutonomyMode::kept(Some(AutonomyMode::Full)), None);
    assert_eq!(
        AutonomyMode::kept(Some(AutonomyMode::Manual)),
        Some(AutonomyMode::Manual)
    );
    assert_eq!(AutonomyUntil::parse("turn"), Some(AutonomyUntil::Turn));
    assert_eq!(AutonomyUntil::parse("always"), None);
}

#[test]
fn what_governs_a_session_says_when_full_ends() {
    assert_conforms(
        "permission",
        "rulesResult",
        &PermissionRulesResult {
            waiting: vec![],
            mode: Some(AutonomyMode::Full),
            until: Some(AutonomyUntil::Turn),
            returns_to: Some(AutonomyMode::Semi),
            rules: Vec::new(),
            internal_tools: Some(InternalTools::Pass),
        },
    );
    // A request never proposes the mode a person has to ask for.
    assert_rejected(
        "permission",
        "pendingPermission",
        &json!({
            "requestId": "perm-1",
            "sessionId": "sess-1",
            "tool": "execute",
            "summary": "npm test",
            "options": [],
            "waitingSeconds": 0,
            "expired": false,
            "offeredMode": "full"
        }),
    );
}

#[test]
fn an_internal_tool_that_waits_says_so_and_a_session_says_what_it_does_with_them() {
    // Scenario: Manual pregunta también por una herramienta interna
    let waiting = PendingPermission {
        waiting_rule: None,
        request_id: "perm-1".into(),
        session_id: "sess-1".into(),
        tool: "other".into(),
        summary: "ToolSearch".into(),
        options: vec![
            PermissionOption {
                option_id: "allow_once".into(),
                name: "Allow once".into(),
                kind: PermissionOptionKind::AllowOnce,
            },
            PermissionOption {
                option_id: "reject".into(),
                name: "Reject".into(),
                kind: PermissionOptionKind::RejectOnce,
            },
        ],
        no_rule: Some(NoRuleReason::Manual),
        internal: true,
        ..PendingPermission::default()
    };
    assert_conforms("permission", "pendingPermission", &waiting);
    let wire = serde_json::to_value(&waiting).expect("serializes");
    assert_eq!(wire["internal"], true);
    assert_conforms(
        "permission",
        "changedParams",
        &PermissionChangedParams {
            pending: vec![waiting.clone()],
        },
    );

    // What is not one does not say so: the field is absent, never `false`, so
    // an entry of any other request is byte for byte what it was.
    let other = PendingPermission {
        waiting_rule: None,
        internal: false,
        ..waiting.clone()
    };
    let wire = serde_json::to_value(&other).expect("serializes");
    assert!(wire.get("internal").is_none(), "{wire:#}");
    assert_conforms("permission", "pendingPermission", &other);

    // A daemon that does not know the field is still read, and reads as no.
    let from_before = json!({
        "requestId": "perm-1", "sessionId": "sess-1", "tool": "other",
        "summary": "ToolSearch", "waitingSeconds": 0, "expired": false,
        "options": [{ "optionId": "allow_once", "name": "Allow once", "kind": "allow_once" }],
    });
    let older: PendingPermission =
        serde_json::from_value(from_before.clone()).expect("an entry without the field");
    assert!(!older.internal);
    // And a client that does not look for it finds the entry it always did:
    // nothing else of it moved, and nothing it required became optional.
    let mut said = serde_json::to_value(&waiting).expect("serializes");
    said.as_object_mut().expect("an entry").remove("internal");
    assert_eq!(
        serde_json::from_value::<PendingPermission>(said).expect("still an entry"),
        other
    );
    // A daemon that says more than this client knows is read too.
    let mut from_after = from_before;
    from_after["internal"] = json!(true);
    from_after["somethingLater"] = json!({ "a": 1 });
    assert!(
        serde_json::from_value::<PendingPermission>(from_after)
            .expect("an entry with a field nobody knows yet")
            .internal
    );
    // It is a boolean and nothing else.
    for not_a_mark in [
        json!("true"),
        json!(1),
        json!(null),
        json!({ "value": true }),
    ] {
        let mut entry = serde_json::to_value(&waiting).expect("serializes");
        entry["internal"] = not_a_mark;
        assert_rejected("permission", "pendingPermission", &entry);
    }

    // What a session does with them, and why it asks when it does.
    for (does, name) in [
        (InternalTools::Pass, "pass"),
        (InternalTools::AskManual, "ask_manual"),
        (InternalTools::AskConfig, "ask_config"),
        (InternalTools::AskAgent, "ask_agent"),
        (InternalTools::Deny, "deny"),
    ] {
        let governing = PermissionRulesResult {
            waiting: vec![],
            mode: None,
            until: None,
            returns_to: None,
            rules: Vec::new(),
            internal_tools: Some(does),
        };
        assert_conforms("permission", "rulesResult", &governing);
        assert_eq!(does.as_str(), name);
        assert_eq!(
            serde_json::to_value(&governing).expect("serializes")["internalTools"],
            name
        );
    }
    // Scenario: Una razón que la CLI no conoce no rompe rules
    //
    // A daemon one release ahead that gives a reason of its own is still read:
    // the reason as unknown, and everything else of the answer as it is. The
    // schema is this version's, and does not hold that word.
    let later: PermissionRulesResult = serde_json::from_value(json!({
        "mode": "manual", "rules": [], "internalTools": "ask_policy"
    }))
    .expect("an answer with a reason this client does not know");
    assert_eq!(later.mode, Some(AutonomyMode::Manual));
    assert_eq!(later.internal_tools, Some(InternalTools::Unknown));
    assert_rejected(
        "permission",
        "rulesResult",
        &json!({ "rules": [], "internalTools": "ask_policy" }),
    );
    // And what a client reads as unknown is nothing a daemon writes.
    assert_rejected(
        "permission",
        "rulesResult",
        &serde_json::to_value(PermissionRulesResult {
            waiting: vec![],
            internal_tools: Some(InternalTools::Unknown),
            ..later
        })
        .expect("serializes"),
    );
    // A daemon from before does not say, and absent is not "they pass".
    let older: PermissionRulesResult =
        serde_json::from_value(json!({ "rules": [] })).expect("a result without the field");
    assert_eq!(older.internal_tools, None);
    assert_rejected(
        "permission",
        "rulesResult",
        &json!({ "rules": [], "internalTools": "allow" }),
    );
    assert_rejected(
        "permission",
        "rulesResult",
        &json!({ "rules": [], "internalTools": true }),
    );
}

#[test]
fn fleet_conforms() {
    assert_conforms("fleet", "params", &FleetListParams { project_root: None });
    assert_conforms(
        "fleet",
        "params",
        &FleetListParams {
            project_root: Some("C:\\repos\\fixture".into()),
        },
    );
    assert_conforms(
        "fleet",
        "result",
        &FleetListResult {
            registry_version: "2026-07-09".into(),
            agents: vec![
                FleetAgent {
                    model: None,
                    effort: None,
                    id: "native-agent".into(),
                    display_name: "Native Agent".into(),
                    source: FleetAgentSource::Registry,
                    integration_level: 1,
                    verified_level: None,
                    verified_at: None,
                    verified_version: None,
                    mcp_support: false,
                    detected: true,
                    binary_path: Some("C:\\bin\\native-agent.exe".into()),
                    configured: true,
                    underlying_agent: None,
                    layers: Vec::new(),
                    install_state: None,
                    remedy: None,
                    remedy_command: None,
                    legal_status: None,
                    legal_note: None,
                    auth_context_var: None,
                    origin: None,
                    context_vars: Vec::new(),
                },
                FleetAgent {
                    model: None,
                    effort: None,
                    id: "absent-agent".into(),
                    display_name: "Absent Agent".into(),
                    source: FleetAgentSource::Registry,
                    integration_level: 4,
                    verified_level: None,
                    verified_at: None,
                    verified_version: None,
                    mcp_support: false,
                    detected: false,
                    binary_path: None,
                    configured: false,
                    underlying_agent: None,
                    layers: Vec::new(),
                    install_state: None,
                    remedy: None,
                    remedy_command: None,
                    legal_status: None,
                    legal_note: None,
                    auth_context_var: None,
                    origin: None,
                    context_vars: Vec::new(),
                },
                FleetAgent {
                    model: None,
                    effort: None,
                    id: "my-agent".into(),
                    display_name: "My Agent".into(),
                    source: FleetAgentSource::Custom,
                    integration_level: 1,
                    verified_level: None,
                    verified_at: None,
                    verified_version: None,
                    mcp_support: false,
                    detected: false,
                    binary_path: None,
                    configured: false,
                    underlying_agent: None,
                    layers: Vec::new(),
                    install_state: None,
                    remedy: None,
                    remedy_command: None,
                    legal_status: None,
                    legal_note: None,
                    auth_context_var: None,
                    origin: None,
                    context_vars: Vec::new(),
                },
                // A launch profile row: a catalog agent under a selected auth
                // context (flota-multiproveedor).
                FleetAgent {
                    model: None,
                    effort: None,
                    id: "work".into(),
                    display_name: "work".into(),
                    source: FleetAgentSource::Profile,
                    integration_level: 1,
                    verified_level: None,
                    verified_at: None,
                    verified_version: None,
                    mcp_support: false,
                    detected: true,
                    binary_path: Some("C:\\bin\\native-agent.exe".into()),
                    configured: false,
                    underlying_agent: Some("native-agent".into()),
                    layers: Vec::new(),
                    install_state: None,
                    remedy: None,
                    remedy_command: None,
                    legal_status: None,
                    legal_note: None,
                    auth_context_var: None,
                    origin: None,
                    context_vars: Vec::new(),
                },
            ],
        },
    );
    // An empty catalog (substituted registry) is valid too.
    assert_conforms(
        "fleet",
        "result",
        &FleetListResult {
            registry_version: "fixture-1".into(),
            agents: vec![],
        },
    );
}

#[test]
fn session_list_and_log_conform() {
    assert_conforms(
        "session-list",
        "params",
        &SessionListParams {
            project_root: Some("C:\\repos\\fixture".into()),
            state: Some(SessionState::Interrupted),
            limit: Some(50),
        },
    );
    assert_conforms("session-list", "params", &SessionListParams::default());

    let info = SessionInfo {
        mode: Some(AutonomyMode::Semi),
        model: None,
        effort: None,
        session_id: "sess-1".into(),
        agent_command: vec!["mock-agent".into()],
        project_root: "C:\\repos\\fixture".into(),
        state: SessionState::Ended,
        level: 1,
        final_status: Some(TurnStatus::Completed),
        started_at: "2026-07-11T12:00:00Z".into(),
        ended_at: Some("2026-07-11T12:05:00Z".into()),
        resumable: true,
        // The additive resolution fields (multiproyecto-suscripciones D4).
        agent_id: Some("opencode".into()),
        profile: Some("work".into()),
        profile_label: None,
        // And what the session is about (titulo-de-sesion D3).
        title: Some("Corregir el login del portal".into()),
        // And the conversation it is a stretch of (conversacion-que-continua).
        conversation_id: Some("sess-0".into()),
        continuity: Some(Continuity::Resumed),
    };
    assert_conforms("session-list", "sessionInfo", &info);
    // An interrupted session has no end and is not resumable.
    assert_conforms(
        "session-list",
        "sessionInfo",
        &SessionInfo {
            state: SessionState::Interrupted,
            final_status: None,
            ended_at: None,
            resumable: false,
            ..info.clone()
        },
    );
    // Three ways for the additive title, the discipline tablero-de-carrera
    // fixed in writing: present, omitted, and the omitted form byte-identical
    // to what a client that never heard of titles would send.
    let untitled = SessionInfo {
        title: None,
        ..info.clone()
    };
    assert_conforms("session-list", "sessionInfo", &untitled);
    let encoded = serde_json::to_value(&untitled).expect("untitled encodes");
    assert!(
        encoded.get("title").is_none(),
        "an absent title is omitted from the wire, never sent as null: {encoded}"
    );
    assert_conforms(
        "session-list",
        "result",
        &SessionListResult {
            sessions: vec![info],
        },
    );

    assert_conforms(
        "session-log",
        "params",
        &SessionLogParams {
            project_root: "C:\\repos\\fixture".into(),
            session_id: "sess-1".into(),
            offset: Some(20),
            limit: Some(100),
        },
    );
    assert_conforms(
        "session-log",
        "result",
        &SessionLogResult {
            session_id: "sess-1".into(),
            total: 42,
            offset: 20,
            lines: vec!["{\"v\":1}".into(), "{\"v\":1}".into()],
        },
    );
}

/// A file of `session/changes` with nothing optional in it.
fn changed(path: &str, kind: ChangeKind) -> ChangedFile {
    ChangedFile {
        path: path.into(),
        kind,
        old_path: None,
        added: None,
        removed: None,
        binary: false,
        secret: false,
    }
}

#[test]
fn session_changes_conform() {
    assert_conforms(
        "session-changes",
        "changesParams",
        &SessionChangesParams {
            project_root: Some("C:\\repos\\fixture".into()),
            session_id: "sess-1".into(),
        },
    );
    // The root is optional: a session id is enough to find it.
    let by_id = SessionChangesParams {
        project_root: None,
        session_id: "sess-1".into(),
    };
    assert_conforms("session-changes", "changesParams", &by_id);
    assert_eq!(
        serde_json::to_value(&by_id).expect("encodes"),
        json!({ "sessionId": "sess-1" }),
        "an absent root is omitted, never sent as null"
    );
    assert_rejected(
        "session-changes",
        "changesParams",
        &json!({ "projectRoot": "C:\\repos\\fixture" }),
    );

    // Against a checkpoint: every kind a comparison can say, with what each
    // one carries.
    let compared = SessionChangesResult {
        session_id: "sess-1".into(),
        tree: "C:\\repos\\fixture".into(),
        point: Some(ChangesPoint {
            kind: ChangesPointKind::Checkpoint,
            rev: "0123456789abcdef0123456789abcdef01234567".into(),
            git_ref: Some("refs/meltemi/checkpoints/free/sess-0-mock-agent".into()),
            taken_at: Some(TS.into()),
            session_id: Some("sess-0".into()),
        }),
        no_point: None,
        files: vec![
            ChangedFile {
                added: Some(30),
                removed: Some(0),
                ..changed("src/new.rs", ChangeKind::Added)
            },
            ChangedFile {
                added: Some(12),
                removed: Some(3),
                ..changed("src/cart/total.ts", ChangeKind::Modified)
            },
            ChangedFile {
                added: Some(0),
                removed: Some(40),
                ..changed("src/old.rs", ChangeKind::Deleted)
            },
            ChangedFile {
                old_path: Some("docs/draft.md".into()),
                added: Some(0),
                removed: Some(0),
                ..changed("docs/final.md", ChangeKind::Renamed)
            },
            ChangedFile {
                binary: true,
                ..changed("logo.png", ChangeKind::Added)
            },
            ChangedFile {
                added: Some(1),
                removed: Some(1),
                secret: true,
                ..changed(".env", ChangeKind::Modified)
            },
        ],
        total: 6,
        added: 43,
        removed: 44,
        truncated: false,
    };
    assert_conforms("session-changes", "changesResult", &compared);
    let encoded = serde_json::to_value(&compared).expect("encodes");
    assert!(
        encoded.get("noPoint").is_none(),
        "with a point there is no reason for its absence: {encoded}"
    );
    assert_eq!(
        encoded["files"][0],
        json!({ "path": "src/new.rs", "kind": "added", "added": 30, "removed": 0 }),
        "what a file does not carry is omitted"
    );

    // A lane compares against the revision it was cut from: no ref of its own
    // and no moment it was taken.
    let lane = SessionChangesResult {
        tree: "C:\\repos\\fixture\\.meltemi\\worktrees\\dark-mode\\1-1-lane".into(),
        point: Some(ChangesPoint {
            kind: ChangesPointKind::LaneBase,
            rev: "0123456789abcdef0123456789abcdef01234567".into(),
            git_ref: None,
            taken_at: None,
            session_id: None,
        }),
        files: vec![],
        total: 0,
        added: 0,
        removed: 0,
        ..compared.clone()
    };
    assert_conforms("session-changes", "changesResult", &lane);
    assert_eq!(
        serde_json::to_value(&lane).expect("encodes")["point"],
        json!({ "kind": "lane_base", "rev": "0123456789abcdef0123456789abcdef01234567" }),
    );

    // No point, for each reason the contract names: the log's files, no counts.
    for reason in [
        NoPointReason::NotAGitRepo,
        NoPointReason::NoHistory,
        NoPointReason::NotTaken,
        NoPointReason::Gone,
        NoPointReason::TreeGone,
    ] {
        assert_conforms(
            "session-changes",
            "changesResult",
            &SessionChangesResult {
                session_id: "sess-1".into(),
                tree: "/home/dev/notes".into(),
                point: None,
                no_point: Some(reason),
                files: vec![
                    changed("draft.md", ChangeKind::Touched),
                    changed("/home/dev/.config/tool.toml", ChangeKind::Touched),
                ],
                total: 2,
                added: 0,
                removed: 0,
                truncated: false,
            },
        );
    }

    // A list cut at the bound says how many there were.
    assert_conforms(
        "session-changes",
        "changesResult",
        &SessionChangesResult {
            files: vec![changed("a.rs", ChangeKind::Modified)],
            total: 5000,
            truncated: true,
            ..compared.clone()
        },
    );

    // What the schema refuses: a file that does not say how it differs, a kind
    // or a reason nobody declared, a point with nothing to compare against, a
    // count below zero and an answer that does not say whether it was cut.
    let answer = |files: Value| {
        json!({
            "sessionId": "sess-1", "tree": "/repo", "files": files,
            "total": 1, "added": 0, "removed": 0, "truncated": false,
        })
    };
    for refused in [
        answer(json!([{ "path": "a.rs" }])),
        answer(json!([{ "path": "a.rs", "kind": "copied" }])),
        answer(json!([{ "path": "", "kind": "added" }])),
        answer(json!([{ "path": "a.rs", "kind": "added", "added": -1 }])),
        json!({ "sessionId": "sess-1", "tree": "/repo", "files": [], "total": 0,
                "added": 0, "removed": 0 }),
        json!({ "sessionId": "sess-1", "tree": "/repo", "files": [], "total": 0,
                "added": 0, "removed": 0, "truncated": false, "noPoint": "unknown" }),
        json!({ "sessionId": "sess-1", "tree": "/repo", "files": [], "total": 0,
                "added": 0, "removed": 0, "truncated": false,
                "point": { "kind": "checkpoint" } }),
        json!({ "sessionId": "sess-1", "tree": "/repo", "files": [], "total": 0,
                "added": 0, "removed": 0, "truncated": false,
                "point": { "kind": "stash", "rev": "0123456" } }),
        json!({ "sessionId": "sess-1", "tree": "/repo", "files": [], "total": 0,
                "added": 0, "removed": 0, "truncated": false,
                "point": { "kind": "checkpoint", "rev": "0123456",
                           "gitRef": "refs/heads/main" } }),
    ] {
        assert_rejected("session-changes", "changesResult", &refused);
    }
}

#[test]
fn session_diff_conforms() {
    assert_conforms(
        "session-changes",
        "diffParams",
        &SessionDiffParams {
            project_root: None,
            session_id: "sess-1".into(),
            path: "src/cart/total.ts".into(),
        },
    );
    for refused in [
        json!({ "sessionId": "sess-1" }),
        json!({ "path": "src/a.rs" }),
        json!({ "sessionId": "sess-1", "path": "" }),
    ] {
        assert_rejected("session-changes", "diffParams", &refused);
    }

    let shown = SessionDiffResult {
        session_id: "sess-1".into(),
        path: "src/cart/total.ts".into(),
        diff: "diff --git a/src/cart/total.ts b/src/cart/total.ts\n@@ -1 +1 @@\n-a\n+b\n".into(),
        truncated: false,
        binary: false,
        secret: false,
        no_point: None,
    };
    assert_conforms("session-changes", "diffResult", &shown);
    assert_eq!(
        serde_json::to_value(&shown)
            .expect("encodes")
            .as_object()
            .expect("an object")
            .len(),
        4,
        "a diff that was shown whole carries no reason for anything"
    );

    // Cut at the bound, and said.
    assert_conforms(
        "session-changes",
        "diffResult",
        &SessionDiffResult {
            truncated: true,
            ..shown.clone()
        },
    );
    // Nothing to send, and why: binary, withheld, or no point at all.
    for empty in [
        SessionDiffResult {
            diff: String::new(),
            binary: true,
            ..shown.clone()
        },
        SessionDiffResult {
            diff: String::new(),
            secret: true,
            ..shown.clone()
        },
        SessionDiffResult {
            diff: String::new(),
            no_point: Some(NoPointReason::NotAGitRepo),
            ..shown.clone()
        },
    ] {
        assert_conforms("session-changes", "diffResult", &empty);
    }
    // An answer always says whether it was cut, and always carries the diff.
    for refused in [
        json!({ "sessionId": "sess-1", "path": "a.rs", "diff": "" }),
        json!({ "sessionId": "sess-1", "path": "a.rs", "truncated": false }),
        json!({ "sessionId": "sess-1", "path": "a.rs", "diff": "", "truncated": "no" }),
    ] {
        assert_rejected("session-changes", "diffResult", &refused);
    }
}

// What a client of before these methods sends and reads is unchanged: the
// methods are new, and no type that existed gained a required field.
#[test]
fn a_reader_of_session_changes_tolerates_what_it_does_not_know() {
    // A daemon of later may say more about a file or about the point; a reader
    // of today keeps what it knows and drops the rest.
    let later = json!({
        "sessionId": "sess-1", "tree": "/repo", "total": 1, "added": 2, "removed": 0,
        "truncated": false, "comparedIn": 41,
        "point": { "kind": "checkpoint", "rev": "0123456", "takenAt": TS, "tree": "abc" },
        "files": [{ "path": "a.rs", "kind": "modified", "added": 2, "removed": 0, "mode": "100755" }],
    });
    let read: SessionChangesResult = serde_json::from_value(later).expect("decodes");
    assert_eq!(read.files[0].added, Some(2));
    assert_eq!(read.point.expect("a point").taken_at.as_deref(), Some(TS));
    // And an answer of the smallest shape the schema allows decodes whole.
    let smallest = json!({
        "sessionId": "sess-1", "tree": "/repo", "files": [],
        "total": 0, "added": 0, "removed": 0, "truncated": false,
    });
    let read: SessionChangesResult = serde_json::from_value(smallest).expect("decodes");
    assert!(read.point.is_none() && read.no_point.is_none());
    let diff: SessionDiffResult = serde_json::from_value(json!({
        "sessionId": "sess-1", "path": "a.rs", "diff": "", "truncated": false,
    }))
    .expect("decodes");
    assert!(!diff.binary && !diff.secret && diff.no_point.is_none());
}

#[test]
fn repo_map_conforms() {
    assert_conforms(
        "repo-map",
        "params",
        &RepoMapParams {
            project_root: "C:\\repo".into(),
            depth: Some(2),
            limit: Some(500),
        },
    );
    assert_conforms(
        "repo-map",
        "result",
        &RepoMapResult {
            entries: vec![
                RepoEntry {
                    path: "src".into(),
                    is_dir: true,
                    size: 0,
                },
                RepoEntry {
                    path: "src/lib.rs".into(),
                    is_dir: false,
                    size: 1234,
                },
            ],
            truncated: true,
            omitted: 12,
        },
    );
}

#[test]
fn context_project_conforms() {
    assert_conforms(
        "context",
        "params",
        &ContextProjectParams {
            project_root: "C:\\repos\\fixture".into(),
            consent_user_scope: Vec::new(),
        },
    );
    // Consenting is additive on the wire: a caller that does not consent sends
    // exactly what it sent before this field existed.
    let silent = ContextProjectParams {
        project_root: "/repos/fixture".into(),
        consent_user_scope: Vec::new(),
    };
    assert!(
        !serde_json::to_string(&silent)
            .unwrap()
            .contains("consentUserScope"),
        "asking for nothing looks like it always did"
    );
    assert_conforms(
        "context",
        "params",
        &ContextProjectParams {
            project_root: "/repos/fixture".into(),
            consent_user_scope: vec!["claude-code".into()],
        },
    );
    assert_conforms(
        "context",
        "result",
        &ContextProjectResult {
            targets: vec![
                ContextTarget {
                    path: "AGENTS.md".into(),
                    fingerprint: "a".repeat(64),
                    written: true,
                },
                ContextTarget {
                    path: "CLAUDE.md".into(),
                    fingerprint: "0".repeat(64),
                    written: false,
                },
            ],
            // The three outcomes a user-scope destination can have besides
            // being written, each of which a surface has to be able to say.
            user_targets: vec![
                UserScopeTarget {
                    agent: "claude-code".into(),
                    path: "/home/x/.claude/CLAUDE.md".into(),
                    state: UserScopeState::Written,
                    overridden_by: None,
                },
                UserScopeTarget {
                    agent: "opencode".into(),
                    path: "/home/x/.config/opencode/AGENTS.md".into(),
                    state: UserScopeState::AwaitingConsent,
                    overridden_by: None,
                },
                UserScopeTarget {
                    agent: "codex-cli".into(),
                    path: "/home/x/.codex/AGENTS.md".into(),
                    state: UserScopeState::IgnoredByAgent,
                    overridden_by: Some("AGENTS.override.md".into()),
                },
            ],
        },
    );
    // A result from before this existed still conforms.
    assert_conforms(
        "context",
        "result",
        &ContextProjectResult {
            targets: Vec::new(),
            user_targets: Vec::new(),
        },
    );
    // An outcome the contract does not name is not an outcome.
    assert_rejected(
        "context",
        "userScopeTarget",
        &json!({"agent": "claude-code", "path": "/x", "state": "probably_fine"}),
    );
    // A non-hex or wrong-length fingerprint is rejected.
    assert_rejected(
        "context",
        "target",
        &json!({ "path": "AGENTS.md", "fingerprint": "nothex", "written": true }),
    );
}

#[test]
fn session_watch_conforms() {
    assert_conforms(
        "session-watch",
        "params",
        &SessionWatchParams {
            session_id: "sess-1".into(),
            watch: true,
        },
    );
    // Dropping interest travels the same shape.
    assert_conforms(
        "session-watch",
        "params",
        &SessionWatchParams {
            session_id: "sess-1".into(),
            watch: false,
        },
    );
    assert_conforms(
        "session-watch",
        "result",
        &SessionWatchResult {
            session_id: "sess-1".into(),
            watching: true,
        },
    );
}

#[test]
fn session_cancel_conforms() {
    assert_conforms(
        "session-cancel",
        "params",
        &SessionCancelParams {
            session_id: "sess-1".into(),
        },
    );
}

#[test]
fn session_direct_conforms() {
    assert_conforms(
        "session-direct",
        "params",
        &SessionDirectParams {
            session_id: "sess-1".into(),
            instruction: "also add a dark theme".into(),
            project_root: Some("C:\\repos\\fixture".into()),
            interrupt: false,
            detach: false,
            mode: None,
            handoff: None,
        },
    );
    // The additive flag, the three ways tablero-de-carrera fixed in writing:
    // present, omitted, and the omitted shape byte-identical to what callers
    // sent before it existed.
    let asking = SessionDirectParams {
        session_id: "sess-1".into(),
        instruction: "no sigas por ahi".into(),
        project_root: None,
        interrupt: true,
        detach: false,
        mode: None,
        handoff: None,
    };
    assert_conforms("session-direct", "params", &asking);
    let plain = SessionDirectParams {
        interrupt: false,
        detach: false,
        ..asking.clone()
    };
    assert_conforms("session-direct", "params", &plain);
    assert!(
        !serde_json::to_string(&plain).unwrap().contains("interrupt"),
        "a caller that does not ask sends exactly what it sent before"
    );
    assert!(
        serde_json::to_string(&asking)
            .unwrap()
            .contains("\"interrupt\":true"),
        "and one that asks says so"
    );
    // Queued: an active session accepted the instruction as its next turn.
    assert_conforms(
        "session-direct",
        "result",
        &SessionDirectResult {
            disposition: DirectDisposition::Queued,
            session_id: "sess-1".into(),
            resumed_from: None,
            queue_position: Some(1),
            status: None,
            denied_permissions: 0,
            empty_turn: false,
            conversation_id: None,
        },
    );
    // Resumed: a terminated resumable session was resumed with the instruction.
    assert_conforms(
        "session-direct",
        "result",
        &SessionDirectResult {
            disposition: DirectDisposition::Resumed,
            session_id: "sess-2".into(),
            resumed_from: Some("sess-1".into()),
            queue_position: None,
            status: Some(TurnStatus::Completed),
            denied_permissions: 2,
            empty_turn: false,
            conversation_id: None,
        },
    );
}

/// The shape of a config option is written twice — once in the verb's schema
/// and once in the log event's — because a cross-file `$ref` cannot resolve
/// under the synthetic root every schema here is compiled against. Two copies
/// that drift would let a surface accept an event it cannot render, so the
/// copies are compared instead of trusted.
#[test]
fn the_two_copies_of_the_config_option_shape_agree() {
    let verb = schema_doc("session-config");
    let event = schema_doc("session-event");
    for def in ["configOption", "configValue"] {
        assert_eq!(
            verb["$defs"][def], event["$defs"][def],
            "`{def}` drifted between session-config.schema.json and session-event.schema.json"
        );
        assert!(
            !verb["$defs"][def].is_null(),
            "`{def}` is missing from session-config.schema.json"
        );
    }
}

/// The refusal a session log records and the one a 2007 carries are one shape,
/// copied into both schemas for the same reason as the config option: this
/// holds the copies together (modelo-por-opcion-anunciada D4).
#[test]
fn the_two_copies_of_the_lever_refusal_shape_agree() {
    let error = schema_doc("error");
    let event = schema_doc("session-event");
    assert!(!error["$defs"]["leverRefusal"].is_null());
    assert_eq!(
        error["$defs"]["leverRefusal"], event["$defs"]["leverRefusal"],
        "`leverRefusal` drifted between error.schema.json and session-event.schema.json"
    );
}

// Scenario: Cada pieza dice de qué capa viene
// Scenario: Lo pisado y lo inválido también se ven
#[test]
fn harness_effective_conforms() {
    assert_conforms("harness", "params", &HarnessEffectiveParams::default());
    assert_conforms(
        "harness",
        "params",
        &HarnessEffectiveParams {
            project_root: Some("/repos/fixture".into()),
            agent: Some("claude-code".into()),
        },
    );
    // A rule that governs, carrying the keys the core does not use.
    let governing = HarnessRule {
        name: "no-any-cast".into(),
        origin: HarnessOrigin {
            layer: HarnessLayer::ProjectAgent,
            agent: Some("claude-code".into()),
            path: "/repos/fixture/.meltemi/harness/per-agent/claude-code/rules/no-any-cast/RULE.md"
                .into(),
        },
        front_matter: vec![
            HarnessField {
                key: "name".into(),
                value: HarnessValue::Scalar("no-any-cast".into()),
            },
            HarnessField {
                key: "scope".into(),
                value: HarnessValue::List(vec!["**/*.{ts,tsx}".into()]),
            },
            HarnessField {
                key: "owner_team".into(),
                value: HarnessValue::Scalar("dx-platform".into()),
            },
        ],
        problems: Vec::new(),
        shadowed: vec![HarnessOrigin {
            layer: HarnessLayer::User,
            agent: None,
            path: "/home/x/.config/meltemi/harness/rules/no-any-cast/RULE.md".into(),
        }],
    };
    // And one that cannot be projected, which must travel with its reason.
    let broken = HarnessRule {
        name: "no-console-log".into(),
        origin: HarnessOrigin {
            layer: HarnessLayer::Project,
            agent: None,
            path: "/repo/.meltemi/harness/rules/no-console-log/RULE.md".into(),
        },
        front_matter: Vec::new(),
        problems: vec!["the front-matter declares no `name`".into()],
        shadowed: Vec::new(),
    };
    assert_conforms(
        "harness",
        "result",
        &HarnessEffectiveResult {
            rules: vec![governing, broken],
            unknown_agents: vec![HarnessUnknownAgent {
                id: "some-agent-9000".into(),
                path: "/repo/.meltemi/harness/per-agent/some-agent-9000".into(),
            }],
        },
    );
    // Nothing configured at all is a valid answer, not an error.
    assert_conforms("harness", "result", &HarnessEffectiveResult::default());
    // The wire keeps the two shapes apart without a discriminator.
    let field = serde_json::to_value(HarnessField {
        key: "scope".into(),
        value: HarnessValue::List(vec!["a".into()]),
    })
    .expect("serializes");
    assert!(field["value"].is_array(), "{field:#}");
    // A layer outside the product's own four is not a layer.
    assert_rejected(
        "harness",
        "harnessOrigin",
        &json!({"layer": "somewhere_else", "path": "/x"}),
    );
}

#[test]
fn session_set_config_option_conforms() {
    assert_conforms(
        "session-config",
        "params",
        &SessionSetConfigOptionParams {
            session_id: "sess-1".into(),
            option_id: "model".into(),
            value: "sonnet".into(),
        },
    );
    let select = SessionConfigOption {
        id: "model".into(),
        name: "Model".into(),
        description: Some("Which model answers".into()),
        category: Some("model".into()),
        kind: SessionConfigKind::Select {
            current_value: "sonnet".into(),
            values: vec![
                SessionConfigValue {
                    id: "sonnet".into(),
                    name: "Sonnet".into(),
                    description: None,
                },
                SessionConfigValue {
                    id: "opus".into(),
                    name: "Opus".into(),
                    description: Some("The slow one".into()),
                },
            ],
        },
    };
    let toggle = SessionConfigOption {
        id: "web-search".into(),
        name: "Web search".into(),
        description: None,
        category: None,
        kind: SessionConfigKind::Boolean {
            current_value: false,
        },
    };
    assert_conforms(
        "session-config",
        "result",
        &SessionSetConfigOptionResult {
            options: vec![select.clone(), toggle.clone()],
        },
    );
    // An agent that announces nothing is a valid answer, not an error: it is
    // exactly the case where no surface may offer the live change.
    assert_conforms(
        "session-config",
        "result",
        &SessionSetConfigOptionResult { options: vec![] },
    );
    // The kind decides how `currentValue` is read, and the schema enforces it:
    // a select with a boolean current value is not a select.
    assert_rejected(
        "session-config",
        "configOption",
        &json!({"id": "model", "name": "Model", "type": "select", "currentValue": true}),
    );
    assert_rejected(
        "session-config",
        "configOption",
        &json!({"id": "toggle", "name": "Toggle", "type": "boolean", "currentValue": "yes"}),
    );
    // A select without its list of values would be a selector that cannot
    // select — the shape a surface must never be handed.
    assert_rejected(
        "session-config",
        "configOption",
        &json!({"id": "model", "name": "Model", "type": "select", "currentValue": "sonnet"}),
    );
    // And the same two options must validate as the log event's payload, which
    // is the only place a surface ever learns them.
    assert_conforms(
        "session-event",
        "sessionEvent",
        &event(SessionEventKind::ConfigOptionsAnnounced {
            options: vec![select, toggle],
        }),
    );
}

#[test]
fn session_start_conforms() {
    assert_conforms(
        "session-start",
        "params",
        &SessionStartParams {
            forge_drawing: None,
            forge_profile: Some("standard".into()),
            forge_installation: None,
            project_root: "C:\\repos\\fixture".into(),
            instruction: "find out why the build is slow".into(),
            agent: Some("claude-code".into()),
            detach: false,
            mode: None,
            until: None,
            acknowledged: false,
            model: None,
            effort: None,
        },
    );
    // No agent named: the project's configured one, exactly as everywhere else.
    assert_conforms(
        "session-start",
        "params",
        &SessionStartParams {
            forge_drawing: None,
            forge_profile: None,
            forge_installation: Some(
                "8c1fb3f9028bf29fa803d39600f51712c2ea25bc28285ec24c5be8c40e0ec0ef".into(),
            ),
            project_root: "/repos/fixture".into(),
            instruction: "find out why the build is slow".into(),
            agent: None,
            detach: false,
            mode: None,
            until: None,
            acknowledged: false,
            model: None,
            effort: None,
        },
    );

    // The additive flag, three ways. Present is valid; omitted is valid; and the
    // omitted shape is BYTE-IDENTICAL to what callers sent before the field
    // existed — the only one of the three that can actually break somebody, and
    // therefore the only one worth asserting on bytes.
    let staying = SessionStartParams {
        forge_drawing: None,
        forge_profile: None,
        forge_installation: None,
        project_root: "/repos/fixture".into(),
        instruction: "keep me alive".into(),
        agent: None,
        detach: true,
        mode: None,
        until: None,
        acknowledged: false,
        model: None,
        effort: None,
    };
    assert_conforms("session-start", "params", &staying);
    assert_rejected(
        "session-start",
        "params",
        &json!({
            "projectRoot": "/repos/fixture", "instruction": "review the guide",
            "forgeInstallation": "one-installation", "forgeProfile": "editorial"
        }),
    );
    assert_eq!(
        serde_json::to_value(&staying).expect("serializes")["detach"],
        serde_json::json!(true),
        "asking to stay travels"
    );
    let one_shot = SessionStartParams {
        detach: false,
        mode: None,
        model: None,
        effort: None,
        ..staying.clone()
    };
    assert_eq!(
        serde_json::to_string(&one_shot).expect("serializes"),
        r#"{"projectRoot":"/repos/fixture","instruction":"keep me alive"}"#,
        "not asking is not saying no: the field vanishes and the wire is what it always was"
    );
    // The mode, same three ways. Present is valid, omitted is valid, and the
    // omitted shape is byte-identical — which for a mode matters more than for
    // most flags, because `manual` is NOT what an omitted mode means: omitted
    // composes nothing, and manual takes grants back (modos-de-autonomia D3).
    for mode in AutonomyMode::BY_LIST {
        assert_conforms(
            "session-start",
            "params",
            &SessionStartParams {
                mode: Some(mode),
                model: None,
                effort: None,
                ..staying.clone()
            },
        );
    }
    // Scenario: Arrancar sin preguntas exige la misma declaración
    assert_conforms(
        "session-start",
        "params",
        &SessionStartParams {
            mode: Some(AutonomyMode::Full),
            until: Some(AutonomyUntil::Turn),
            acknowledged: true,
            ..staying.clone()
        },
    );
    for refused in [
        json!({"projectRoot": "/repos/fixture", "instruction": "go", "mode": "full"}),
        json!({"projectRoot": "/repos/fixture", "instruction": "go", "mode": "full", "until": "session"}),
        json!({"projectRoot": "/repos/fixture", "instruction": "go", "mode": "full", "acknowledged": true}),
        json!({"projectRoot": "/repos/fixture", "instruction": "go", "mode": "semi", "until": "turn"}),
    ] {
        assert_rejected("session-start", "params", &refused);
    }
    assert_eq!(
        serde_json::to_value(SessionStartParams {
            mode: Some(AutonomyMode::Autonomous),
            model: None,
            effort: None,
            ..staying.clone()
        })
        .expect("serializes")["mode"],
        serde_json::json!("autonomous"),
        "the mode travels by its wire name"
    );
    assert!(
        !serde_json::to_string(&one_shot)
            .expect("serializes")
            .contains("mode"),
        "and an unset mode leaves no trace at all: composing nothing is not a mode"
    );

    // And a caller that never heard of the field still parses, with the
    // behaviour it had.
    let legacy: SessionStartParams =
        serde_json::from_str(r#"{"projectRoot":"/repos/fixture","instruction":"keep me alive"}"#)
            .expect("a pre-existing caller still parses");
    assert!(!legacy.detach);

    let started = SessionStartResult {
        session_id: "sess-1".into(),
        agent_command: vec!["mock-agent".into(), "--acp".into()],
        status: Some(TurnStatus::Completed),
        denied_permissions: 0,
        checkpoint_ref: Some("refs/meltemi/checkpoints/free/sess-1-mock".into()),
        checkpoint_unavailable: None,
        checkpoint_remedy: None,
        empty_turn: false,
        model: None,
        effort: None,
    };
    assert_conforms("session-start", "result", &started);
    // What governed, when a lever was asked for (modelo-por-opcion-anunciada
    // D6): additive, and absent means none was asked.
    let governed = SessionStartResult {
        model: Some("slow".into()),
        effort: Some("high".into()),
        ..started.clone()
    };
    assert_conforms("session-start", "result", &governed);
    let value = serde_json::to_value(&governed).unwrap();
    assert_eq!(value["model"], "slow");
    assert_eq!(value["effort"], "high");
    assert!(
        serde_json::to_value(&started)
            .unwrap()
            .get("model")
            .is_none()
    );
    // Every turn outcome the contract knows, including a cancelled one.
    for status in [
        TurnStatus::Completed,
        TurnStatus::Cancelled,
        TurnStatus::Refused,
        TurnStatus::MaxTokens,
        TurnStatus::MaxTurnRequests,
    ] {
        assert_conforms(
            "session-start",
            "result",
            &SessionStartResult {
                status: Some(status),
                denied_permissions: 2,
                ..started.clone()
            },
        );
    }
    // No restore point: the session started anyway, and the result says which
    // of the two causes it was — the remedies are not interchangeable.
    assert_conforms(
        "session-start",
        "result",
        &SessionStartResult {
            checkpoint_ref: None,
            checkpoint_unavailable: Some(CheckpointUnavailable::NotAGitRepo),
            checkpoint_remedy: Some(
                "Run `git init` in this directory to get restore points.".into(),
            ),
            ..started.clone()
        },
    );
    assert_conforms(
        "session-start",
        "result",
        &SessionStartResult {
            checkpoint_ref: None,
            checkpoint_unavailable: Some(CheckpointUnavailable::NoHistory),
            checkpoint_remedy: Some(
                "Make the first commit in this repository to get restore points.".into(),
            ),
            ..started.clone()
        },
    );

    // An instruction is what a free session is made of; there is no default.
    assert_rejected(
        "session-start",
        "params",
        &json!({ "projectRoot": "C:\\repos\\fixture" }),
    );
    assert_rejected(
        "session-start",
        "params",
        &json!({ "projectRoot": "C:\\repos\\fixture", "instruction": "" }),
    );
    // Which binary ran is never ambiguous: an empty command would say nothing.
    assert_rejected(
        "session-start",
        "result",
        &json!({
            "sessionId": "sess-1",
            "agentCommand": [],
            "status": "completed",
            "deniedPermissions": 0
        }),
    );
    // The denial count is part of the honest result, not an optional extra.
    assert_rejected(
        "session-start",
        "result",
        &json!({ "sessionId": "sess-1", "agentCommand": ["mock-agent"], "status": "completed" }),
    );
    // A third cause would need a remedy of its own before it could exist.
    assert_rejected("session-start", "checkpointUnavailable", &json!("no_git"));
}

// The registry's own two verbs (lanzador-conversacional D6).
#[test]
fn project_registry_conforms() {
    assert_conforms(
        "project-registry",
        "projectRegisterParams",
        &ProjectRegisterParams {
            root: "C:\\repos\\fixture".into(),
        },
    );
    let project = ProjectInfo {
        rules_new: 0,
        rules_waiting: 0,
        project_key: "a1b2c3d4e5f60718".into(),
        root: "C:\\repos\\fixture".into(),
        exists: true,
        first_seen_at: TS.into(),
        last_seen_at: TS.into(),
        sessions_total: 0,
        active_sessions: 0,
        resumable_sessions: 0,
    };
    // A folder registered before anything ever ran in it: zeros all the way
    // down, and listed all the same.
    assert_conforms(
        "project-registry",
        "projectRegisterResult",
        &ProjectRegisterResult { project },
    );
    assert_conforms(
        "project-registry",
        "projectForgetParams",
        &ProjectForgetParams {
            root: "/repos/vanished".into(),
        },
    );
    assert_conforms(
        "project-registry",
        "projectForgetResult",
        &ProjectForgetResult { forgotten: true },
    );
    // Nothing was listed under that root: an answer, not a failure.
    assert_conforms(
        "project-registry",
        "projectForgetResult",
        &ProjectForgetResult { forgotten: false },
    );

    assert_rejected("project-registry", "projectRegisterParams", &json!({}));
    assert_rejected(
        "project-registry",
        "projectRegisterParams",
        &json!({ "root": "" }),
    );
    assert_rejected(
        "project-registry",
        "projectForgetParams",
        &json!({ "root": "" }),
    );
    assert_rejected("project-registry", "projectForgetResult", &json!({}));
}

/// `projectInfo` is defined twice — the registry file cannot `$ref` across
/// files, since the harness grafts one document's `$defs` onto a synthetic
/// root. Copies drift unless something watches them, so this does.
#[test]
fn the_two_project_info_definitions_are_the_same_definition() {
    assert_eq!(
        schema_doc("project-list")["$defs"]["projectInfo"],
        schema_doc("project-registry")["$defs"]["projectInfo"],
        "project-list and project-registry describe the same project differently"
    );
}

#[test]
fn permission_conforms() {
    let kinds = [
        PermissionOptionKind::AllowOnce,
        PermissionOptionKind::AllowAlways,
        PermissionOptionKind::RejectOnce,
        PermissionOptionKind::RejectAlways,
    ];
    assert_conforms(
        "permission",
        "requestParams",
        &PermissionRequestParams {
            session_id: "sess-1".into(),
            tool_call: json!({
                "toolCallId": "call-1",
                "title": "Write proposal.md",
                "kind": "edit",
                "rawInput": {"path": "proposal.md"},
            }),
            options: kinds
                .into_iter()
                .enumerate()
                .map(|(i, kind)| PermissionOption {
                    option_id: format!("opt-{i}"),
                    name: "Allow".into(),
                    kind,
                })
                .collect(),
            request_id: None,
        },
    );
    // The push names its queue id (aprobador-en-el-cli design D4): additive, so
    // a push without it is the same bytes as before the field existed.
    let named = PermissionRequestParams {
        session_id: "sess-1".into(),
        tool_call: json!({ "toolCallId": "call-1" }),
        options: vec![PermissionOption {
            option_id: "allow".into(),
            name: "Allow".into(),
            kind: PermissionOptionKind::AllowOnce,
        }],
        request_id: Some("perm-7".into()),
    };
    assert_conforms("permission", "requestParams", &named);
    assert_eq!(serde_json::to_value(&named).unwrap()["requestId"], "perm-7");
    let bare = PermissionRequestParams {
        request_id: None,
        ..named
    };
    assert!(
        serde_json::to_value(&bare)
            .unwrap()
            .get("requestId")
            .is_none(),
        "absent leaves no key"
    );
    assert_conforms(
        "permission",
        "result",
        &PermissionRequestResult {
            outcome: PermissionOutcome::Selected {
                option_id: "opt-0".into(),
            },
        },
    );
    assert_conforms(
        "permission",
        "result",
        &PermissionRequestResult {
            outcome: PermissionOutcome::Cancelled,
        },
    );
    assert_conforms(
        "permission",
        "timeoutParams",
        &PermissionTimeoutParams {
            session_id: "sess-1".into(),
            tool_call_id: Some("call-1".into()),
        },
    );
    assert_conforms(
        "permission",
        "timeoutParams",
        &PermissionTimeoutParams {
            session_id: "sess-1".into(),
            tool_call_id: None,
        },
    );
}

#[test]
fn session_events_conform() {
    let events = [
        SessionEventKind::SessionStarted {
            resumed_from: Some("parent".into()),
            mode: None,
            session_id: "sess-1".into(),
            agent_command: vec!["mock-agent".into()],
            project_root: "C:\\repos\\fixture".into(),
            title: Some("Corregir el login del portal".into()),
            stretch: Stretch::continuing("grandparent", Continuity::Resumed, None),
        },
        // The same event without a title: what a dispatched lane writes, and
        // what every session recorded before titles existed looks like.
        SessionEventKind::SessionStarted {
            resumed_from: None,
            mode: None,
            session_id: "sess-2".into(),
            agent_command: vec!["mock-agent".into()],
            project_root: "C:\\repos\\fixture".into(),
            title: None,
            stretch: Stretch::default(),
        },
        SessionEventKind::PromptSent {
            text: "Complete the proposal".into(),
            instruction_id: None,
        },
        SessionEventKind::RefsExpanded {
            expansions: vec![RefExpansion {
                path: "src/lib.rs".into(),
                bytes: 512,
                not_found: false,
                truncated: false,
            }],
        },
        SessionEventKind::AgentUpdate {
            update: json!({
                "sessionUpdate": "agent_message_chunk",
                "content": {"type": "text", "text": "Working on it"},
            }),
        },
        SessionEventKind::PermissionRequested {
            request: json!({
                "sessionId": "sess-1",
                "toolCall": {"toolCallId": "call-1"},
                "options": [{"optionId": "opt-0", "name": "Allow", "kind": "allow_once"}],
            }),
        },
        SessionEventKind::PermissionDecided {
            mode: None,
            outcome: json!({"outcome": "selected", "optionId": "opt-0"}),
            decided_by: PermissionDecidedBy::Client,
            denied: Some(false),
            rule: None,
        },
        SessionEventKind::PermissionDecided {
            mode: None,
            outcome: json!({"outcome": "cancelled"}),
            decided_by: PermissionDecidedBy::DefaultDeny,
            denied: Some(true),
            rule: None,
        },
        // Selecting a REJECT option has the same shape as selecting an allow
        // one, which is exactly why the denial is recorded as a fact.
        SessionEventKind::PermissionDecided {
            mode: None,
            outcome: json!({"outcome": "selected", "optionId": "reject"}),
            decided_by: PermissionDecidedBy::Client,
            denied: Some(true),
            rule: None,
        },
        // A log written before the field omits it: unknown, never an approval.
        SessionEventKind::PermissionDecided {
            mode: None,
            outcome: json!({"outcome": "cancelled"}),
            decided_by: PermissionDecidedBy::Timeout,
            denied: None,
            rule: None,
        },
        // A rule-resolved decision carries the rule for provenance (audit).
        SessionEventKind::PermissionDecided {
            mode: None,
            outcome: json!({"outcome": "selected", "optionId": "allow"}),
            decided_by: PermissionDecidedBy::Rule,
            denied: Some(false),
            rule: Some(PermissionRule {
                effect: PermissionRuleEffect::Allow,
                tool: Some("edit".into()),
                exact: false,
                command_prefix: None,
                path_prefix: Some("/repo".into()),
                scope: PermissionRuleScope::Project,
            }),
        },
        SessionEventKind::PermissionRuleAdded {
            rule: PermissionRule {
                effect: PermissionRuleEffect::Allow,
                tool: Some("execute".into()),
                exact: false,
                command_prefix: Some("npm test".into()),
                path_prefix: None,
                scope: PermissionRuleScope::Session,
            },
            request_id: "perm-1".into(),
            file: None,
            saved: true,
        },
        SessionEventKind::PermissionRuleRemoved {
            rule: PermissionRule {
                effect: PermissionRuleEffect::Allow,
                tool: Some("execute".into()),
                exact: false,
                command_prefix: Some("npm test".into()),
                path_prefix: None,
                scope: PermissionRuleScope::Session,
            },
        },
        SessionEventKind::AutonomyChanged {
            from: None,
            to: Some(AutonomyMode::Semi),
            until: None,
            declared_by: None,
            cause: None,
            granted: None,
        },
        SessionEventKind::AutonomyChanged {
            from: Some(AutonomyMode::Semi),
            to: None,
            until: None,
            declared_by: None,
            cause: None,
            granted: None,
        },
        // Scenario: La entrada dice quién y hasta cuándo
        SessionEventKind::AutonomyChanged {
            from: Some(AutonomyMode::Semi),
            to: Some(AutonomyMode::Full),
            until: Some(AutonomyUntil::Turn),
            declared_by: Some("meltemi-desktop".into()),
            cause: None,
            granted: None,
        },
        // Scenario: La salida dice por qué y cuánto
        SessionEventKind::AutonomyChanged {
            from: Some(AutonomyMode::Full),
            to: Some(AutonomyMode::Semi),
            until: None,
            declared_by: None,
            cause: Some(AutonomyExit::TurnEnded),
            granted: Some(FullTally {
                governing: 1,
                commands: 2,
                network: 0,
                outside: 0,
                removals: 0,
                other: 3,
                governing_files: vec![".claude/settings.json".into()],
            }),
        },
        SessionEventKind::AutonomyChanged {
            from: Some(AutonomyMode::Full),
            to: None,
            until: None,
            declared_by: None,
            cause: Some(AutonomyExit::Resumed),
            granted: None,
        },
        SessionEventKind::LeadStarted {},
        SessionEventKind::LeadWorker {
            worker: serde_json::json!({"id":"1","task":"review","status":"completed","agent":"codex-cli"}),
        },
        SessionEventKind::LeadQuestion {
            question: "Which report should I review?".into(),
        },
        SessionEventKind::McpInjected {
            servers: vec!["fs".into(), "search".into()],
        },
        SessionEventKind::McpNotDelivered {
            reason: "the agent does not announce MCP support".into(),
        },
        SessionEventKind::CheckpointCreated {
            git_ref: "refs/meltemi/checkpoints/add-thing/1-1-claude".into(),
            change: "add-thing".into(),
            task: "1.1".into(),
            agent: "claude".into(),
        },
        SessionEventKind::CheckpointRestored {
            git_ref: "refs/meltemi/checkpoints/add-thing/1-1-claude".into(),
            change: "add-thing".into(),
            task: "1.1".into(),
            agent: "claude".into(),
            irreversible: vec!["ran command: npm publish".into()],
        },
        SessionEventKind::AgentResolved {
            model: Some("a-model-name".into()),
            effort: Some("high".into()),
            binary: "native-agent".into(),
            source: FleetResolutionSource::Profile,
            profile: Some("work".into()),
            agent_id: Some("claude-code".into()),
            level: 1,
        },
        // Usage counters an official structured output reported: only the
        // declared ones, and never any account identity.
        SessionEventKind::UsageReported {
            source: "usage".into(),
            model: Some("mock-1".into()),
            input_tokens: Some(120),
            output_tokens: Some(34),
            cached_input_tokens: None,
            reasoning_tokens: None,
            total_tokens: None,
        },
        SessionEventKind::UsageReported {
            source: "msg.info.total_token_usage".into(),
            model: None,
            input_tokens: Some(7),
            output_tokens: None,
            cached_input_tokens: Some(2),
            reasoning_tokens: Some(1),
            total_tokens: Some(10),
        },
        // What the agent confirmed when its announced options were set before
        // the first prompt (modelo-por-opcion-anunciada D3).
        SessionEventKind::LeversApplied {
            model: Some("slow".into()),
            effort: None,
        },
        SessionEventKind::LeversApplied {
            model: None,
            effort: Some("true".into()),
        },
        // A lever refused when the session opened, in each shape it takes.
        SessionEventKind::LeverRefused(LeverRefusal {
            lever: SessionLever::Model,
            requested: "claude-opus".into(),
            reason: LeverRefusalReason::NotAnnounced,
            values: Vec::new(),
            options: vec![AnnouncedOption {
                id: "verbosity".into(),
                name: "Verbosity".into(),
                category: Some("_output".into()),
            }],
            more: 0,
            left: None,
        }),
        SessionEventKind::LeverRefused(LeverRefusal {
            lever: SessionLever::Model,
            requested: "slow".into(),
            reason: LeverRefusalReason::NotConfirmed,
            values: Vec::new(),
            options: Vec::new(),
            more: 0,
            left: Some("fast".into()),
        }),
        SessionEventKind::LeverRefused(LeverRefusal {
            lever: SessionLever::Effort,
            requested: "high".into(),
            reason: LeverRefusalReason::NoAnswer,
            values: Vec::new(),
            options: Vec::new(),
            more: 0,
            left: None,
        }),
        // The same agent under no profile: the id is still recorded.
        SessionEventKind::AgentResolved {
            model: Some("a-model-name".into()),
            effort: Some("high".into()),
            binary: "native-agent".into(),
            source: FleetResolutionSource::Catalog,
            profile: None,
            agent_id: Some("claude-code".into()),
            level: 1,
        },
        // The agent's own session, on record when it opens
        // (conversacion-que-continua D1): one that loads and one that does not.
        SessionEventKind::AgentSessionOpened {
            agent_session_id: "0f3c2a9e-agent".into(),
            supports_load: true,
        },
        SessionEventKind::AgentSessionOpened {
            agent_session_id: "thread-7".into(),
            supports_load: false,
        },
        SessionEventKind::TaskStarted {
            change: "add-thing".into(),
            task: "1.1".into(),
            agent: "claude".into(),
        },
        SessionEventKind::TaskCommitted {
            change: "add-thing".into(),
            task: "1.1".into(),
            agent: "claude".into(),
            sha: "a".repeat(40),
            requirements: vec!["worktree-orchestration/managed-worktrees".into()],
        },
        SessionEventKind::TurnCompleted {
            stop_reason: TurnStatus::Completed,
        },
        SessionEventKind::TurnEmpty {
            stop_reason: TurnStatus::Completed,
        },
        SessionEventKind::InstructionQueued {
            instruction: "also add a dark theme".into(),
            id: None,
            handoff: None,
        },
        SessionEventKind::HumanEdit {
            file: "src/lib.rs".into(),
            session_id: Some("sess-1".into()),
        },
        SessionEventKind::HumanEdit {
            file: ".meltemi/specs/x/spec.md".into(),
            session_id: None,
        },
        SessionEventKind::SessionCancelled {},
        SessionEventKind::SessionEnded {
            reason: "shutdown".into(),
        },
        SessionEventKind::Error {
            kind: "agent_spawn_failed".into(),
            detail: "No such file or directory".into(),
            phase: None,
            cause: None,
        },
    ];
    for kind in events {
        assert_conforms("session-event", "sessionEvent", &event(kind));
    }
    assert_conforms(
        "session-event",
        "notificationParams",
        &SessionEventParams {
            session_id: "sess-1".into(),
            event: event(SessionEventKind::PromptSent {
                text: "hello".into(),
                instruction_id: None,
            }),
        },
    );
}

/// The events and fields of conversacion-que-continua, held to the discipline
/// every additive change of the log is held to: what is new conforms, what is
/// degenerate is refused, a log written before it is still read, and a reader
/// built before it is not broken by it.
mod conversacion_que_continua {
    use super::*;

    /// A line of a log, as a reader finds it.
    fn line(kind: &str, payload: Value) -> Value {
        json!({ "v": 1, "ts": TS, "type": kind, "payload": payload })
    }

    // Scenario: El índice reconstruido conserva el id del agente
    #[test]
    fn the_opening_of_the_agents_session_names_its_id_and_whether_it_loads() {
        let opened = event(SessionEventKind::AgentSessionOpened {
            agent_session_id: "agent-1".into(),
            supports_load: true,
        });
        assert_conforms("session-event", "sessionEvent", &opened);
        assert_eq!(
            serde_json::to_value(&opened).unwrap(),
            line(
                "agent_session_opened",
                json!({ "agentSessionId": "agent-1", "supportsLoad": true })
            ),
            "the id and the capability, and nothing an authentication would need"
        );
        // Both facts are the event: one without either is not one.
        assert_rejected(
            "session-event",
            "sessionEvent",
            &line("agent_session_opened", json!({ "supportsLoad": true })),
        );
        assert_rejected(
            "session-event",
            "sessionEvent",
            &line(
                "agent_session_opened",
                json!({ "agentSessionId": "agent-1" }),
            ),
        );
        assert_rejected(
            "session-event",
            "sessionEvent",
            &line(
                "agent_session_opened",
                json!({ "agentSessionId": "", "supportsLoad": true }),
            ),
        );
        // A reader meets a field a later daemon added to it, and reads the rest.
        let later: SessionEvent = serde_json::from_value(line(
            "agent_session_opened",
            json!({ "agentSessionId": "agent-1", "supportsLoad": false, "later": 1 }),
        ))
        .expect("an unknown field is ignored");
        assert_eq!(
            later,
            event(SessionEventKind::AgentSessionOpened {
                agent_session_id: "agent-1".into(),
                supports_load: false,
            })
        );
    }

    // Scenario: El prompt nombra su instrucción aunque el texto cambie
    #[test]
    fn an_accepted_instruction_has_an_id_and_its_prompt_names_it() {
        let queued = event(SessionEventKind::InstructionQueued {
            instruction: "read @notes.md".into(),
            id: Some("3f2a".into()),
            handoff: None,
        });
        assert_conforms("session-event", "sessionEvent", &queued);
        let sent = event(SessionEventKind::PromptSent {
            text: "read @notes.md\n\n<notes.md>\nremember the milk\n</notes.md>".into(),
            instruction_id: Some("3f2a".into()),
        });
        assert_conforms("session-event", "sessionEvent", &sent);
        assert_eq!(
            serde_json::to_value(&sent).unwrap()["payload"]["instructionId"],
            serde_json::to_value(&queued).unwrap()["payload"]["id"],
            "the pairing is by id: the texts differ by design"
        );

        // Omitted, both are byte for byte what they were before the fields.
        let unnamed = event(SessionEventKind::InstructionQueued {
            instruction: "also add a dark theme".into(),
            id: None,
            handoff: None,
        });
        assert_eq!(
            serde_json::to_value(&unnamed).unwrap(),
            line(
                "instruction_queued",
                json!({ "instruction": "also add a dark theme" })
            )
        );
        let flow = event(SessionEventKind::PromptSent {
            text: "Complete the proposal".into(),
            instruction_id: None,
        });
        assert_eq!(
            serde_json::to_value(&flow).unwrap(),
            line("prompt_sent", json!({ "text": "Complete the proposal" }))
        );
        // And a log written before them is read as it always was.
        let older: SessionEvent = serde_json::from_value(line(
            "instruction_queued",
            json!({ "instruction": "also add a dark theme" }),
        ))
        .expect("a queued instruction without an id");
        assert_eq!(older, unnamed);
        let older: SessionEvent = serde_json::from_value(line(
            "prompt_sent",
            json!({ "text": "Complete the proposal" }),
        ))
        .expect("a prompt without an instruction");
        assert_eq!(older, flow);

        // An id that names nothing is a broken record, not an unknown one.
        assert_rejected(
            "session-event",
            "sessionEvent",
            &line(
                "instruction_queued",
                json!({ "instruction": "x", "id": "" }),
            ),
        );
        assert_rejected(
            "session-event",
            "sessionEvent",
            &line("prompt_sent", json!({ "text": "x", "instructionId": "" })),
        );
    }

    /// A start event as a flow wrote it before conversations existed.
    fn started(stretch: Stretch) -> SessionEvent {
        event(SessionEventKind::SessionStarted {
            resumed_from: None,
            mode: None,
            session_id: "sess-1".into(),
            agent_command: vec!["mock-agent".into()],
            project_root: "/repo".into(),
            title: None,
            stretch,
        })
    }

    // Scenario: Tres tramos declaran una conversación
    // Scenario: Una cadena anterior al cambio es una conversación
    #[test]
    fn a_session_says_which_conversation_it_is_a_stretch_of() {
        // The first stretch names itself; the next ones name it and say how
        // they continue it, in each of the three ways there are.
        assert_conforms(
            "session-event",
            "sessionEvent",
            &started(Stretch::first("sess-1")),
        );
        for continuity in Continuity::ALL {
            let continued = started(Stretch::continuing("sess-0", continuity, None));
            assert_conforms("session-event", "sessionEvent", &continued);
            let payload = &serde_json::to_value(&continued).unwrap()["payload"];
            // Beside the other fields of the event, not nested under a name.
            assert_eq!(payload["conversationId"], "sess-0");
            assert_eq!(payload["continuity"], continuity.as_str());
            assert!(payload.get("stretch").is_none(), "{payload}");
        }
        // The schema's ways of continuing are the type's, one for one.
        let schema = schema_doc("session-event");
        let listed = schema["$defs"]["sessionEvent"]["oneOf"]
            .as_array()
            .unwrap()
            .iter()
            .find(|event| event["properties"]["type"]["const"] == "session_started")
            .expect("the start event")["properties"]["payload"]["properties"]["continuity"]["enum"]
            .clone();
        let known: Vec<Value> = Continuity::ALL
            .iter()
            .map(|continuity| json!(continuity.as_str()))
            .collect();
        assert_eq!(listed, Value::Array(known.clone()));
        assert_eq!(
            schema_doc("session-list")["$defs"]["sessionInfo"]["properties"]["continuity"]["enum"],
            Value::Array(known),
            "and the listing's are the same"
        );

        // Naming no conversation, the event is byte for byte what it was, and a
        // log written before conversations existed reads as naming none: its
        // conversation is then the root of its `resumedFrom` chain.
        let before = line(
            "session_started",
            json!({ "sessionId": "sess-1", "agentCommand": ["mock-agent"], "projectRoot": "/repo" }),
        );
        assert_eq!(
            serde_json::to_value(started(Stretch::default())).unwrap(),
            before
        );
        let older: SessionEvent = serde_json::from_value(before).expect("a start without one");
        assert_eq!(older, started(Stretch::default()));
        let chained: SessionEvent = serde_json::from_value(line(
            "session_started",
            json!({
                "sessionId": "sess-2", "resumedFrom": "sess-1",
                "agentCommand": ["mock-agent"], "projectRoot": "/repo"
            }),
        ))
        .expect("a resumed start without one");
        assert!(matches!(
            chained.kind,
            SessionEventKind::SessionStarted { stretch, .. } if stretch == Stretch::default()
        ));

        // A conversation with no name, or a way of continuing that is not one.
        for broken in [
            json!({ "conversationId": "" }),
            json!({ "continuity": "forked" }),
        ] {
            let mut instance = serde_json::to_value(started(Stretch::default())).unwrap();
            for (key, value) in broken.as_object().unwrap() {
                instance["payload"][key] = value.clone();
            }
            assert_rejected("session-event", "sessionEvent", &instance);
        }
    }

    // Scenario: El listado por sesión no cambia
    #[test]
    fn the_listing_by_session_names_each_sessions_conversation() {
        let stretch = SessionInfo {
            mode: None,
            model: None,
            effort: None,
            session_id: "sess-2".into(),
            agent_command: vec!["mock-agent".into()],
            project_root: "/repo".into(),
            state: SessionState::Ended,
            level: 1,
            final_status: Some(TurnStatus::Completed),
            started_at: TS.into(),
            ended_at: Some(TS.into()),
            resumable: true,
            agent_id: None,
            profile: None,
            profile_label: None,
            title: None,
            conversation_id: Some("sess-1".into()),
            continuity: Some(Continuity::Retried),
        };
        assert_conforms("session-list", "sessionInfo", &stretch);
        let encoded = serde_json::to_value(&stretch).unwrap();
        assert_eq!(encoded["conversationId"], "sess-1");
        assert_eq!(encoded["continuity"], "retried");

        // What a daemon built before the fields answers is still read, and an
        // entry that names neither is byte for byte what it was.
        let mut before = encoded.clone();
        before.as_object_mut().unwrap().remove("conversationId");
        before.as_object_mut().unwrap().remove("continuity");
        let older: SessionInfo = serde_json::from_value(before.clone()).expect("an older entry");
        assert_eq!(older.conversation_id, None);
        assert_eq!(older.continuity, None);
        assert_eq!(serde_json::to_value(&older).unwrap(), before);

        let mut unnamed = encoded;
        unnamed["conversationId"] = json!("");
        assert_rejected("session-list", "sessionInfo", &unnamed);
    }

    /// The enum a `$defs` entry of the conversation schema lists.
    fn listed(def: &str) -> Value {
        schema_doc("conversation")["$defs"][def]["enum"].clone()
    }

    fn names<T: Copy>(all: &[T], name: fn(T) -> &'static str) -> Value {
        Value::Array(all.iter().map(|value| json!(name(*value))).collect())
    }

    /// A conversation that is paused after a start that failed.
    fn paused() -> ConversationInfo {
        ConversationInfo {
            conversation_id: "sess-1".into(),
            project_root: "/repo".into(),
            title: Some("Corregir el login del portal".into()),
            agent_command: vec!["mock-agent".into()],
            agent_id: Some("claude-code".into()),
            profile: Some("work".into()),
            state: ConversationState::Paused,
            session_id: "sess-3".into(),
            stretches: 3,
            started_at: "2026-08-16T08:36:00Z".into(),
            last_activity_at: "2026-12-18T16:42:00Z".into(),
            mode: Some(AutonomyMode::Semi),
            model: Some("opus".into()),
            effort: Some("high".into()),
            pending_permissions: 0,
            pause: Some(ConversationPause {
                reason: PauseReason::StartFailed,
                since: "2026-12-18T16:42:00Z".into(),
                failed: true,
                phase: Some(FailurePhase::Open),
                cause: Some(FailureCause {
                    kind: Some("provider_refused_session".into()),
                    layer: Some("the official `claude` CLI".into()),
                    detail: "the CLI did not answer in 60 seconds".into(),
                    remedy: Some("Try again.".into()),
                }),
                continuation: Continuation::Resume,
                unsent: 1,
            }),
        }
    }

    // Scenario: Una conversación de tres tramos es una entrada
    // Scenario: La entrada en pausa dice qué hará escribir
    #[test]
    fn a_conversation_is_listed_with_its_state_its_pause_and_what_writing_will_do() {
        assert_conforms(
            "conversation",
            "listParams",
            &ConversationListParams::default(),
        );
        assert_conforms(
            "conversation",
            "listParams",
            &ConversationListParams {
                project_root: Some("/repo".into()),
                state: Some(ConversationState::Paused),
                limit: Some(20),
            },
        );

        let paused = paused();
        assert_conforms("conversation", "conversationInfo", &paused);
        // Every reason and every answer, in an entry that is otherwise whole.
        for reason in PauseReason::ALL {
            for continuation in Continuation::ALL {
                let mut entry = paused.clone();
                let pause = entry.pause.as_mut().unwrap();
                pause.reason = reason;
                pause.continuation = continuation;
                pause.failed = reason.is_failure();
                assert_conforms("conversation", "conversationInfo", &entry);
            }
        }
        // A pause that is not a failure names no phase and no cause, and still
        // says whether it failed and how many instructions did not leave.
        let idle = ConversationPause {
            reason: PauseReason::IdleTimeout,
            since: "2026-12-18T16:42:00Z".into(),
            failed: false,
            phase: None,
            cause: None,
            continuation: Continuation::Handoff,
            unsent: 0,
        };
        assert_conforms("conversation", "pause", &idle);
        assert_eq!(
            serde_json::to_value(&idle).unwrap(),
            json!({
                "reason": "idle_timeout", "since": "2026-12-18T16:42:00Z", "failed": false,
                "continuation": "handoff", "unsent": 0
            })
        );

        // A conversation with a live stretch, in each of its states: no pause.
        for state in ConversationState::ALL {
            if state == ConversationState::Paused {
                continue;
            }
            let live = ConversationInfo {
                state,
                pending_permissions: 2,
                pause: None,
                ..paused.clone()
            };
            assert_conforms("conversation", "conversationInfo", &live);
            assert!(serde_json::to_value(&live).unwrap().get("pause").is_none());
        }
        assert_conforms(
            "conversation",
            "listResult",
            &ConversationListResult {
                conversations: vec![paused.clone()],
            },
        );
        assert_conforms(
            "conversation",
            "listResult",
            &ConversationListResult::default(),
        );

        // The schema's words are the types', one for one.
        assert_eq!(
            listed("conversationState"),
            names(&ConversationState::ALL, ConversationState::as_str)
        );
        assert_eq!(
            listed("pauseReason"),
            names(&PauseReason::ALL, PauseReason::as_str)
        );
        assert_eq!(
            listed("continuation"),
            names(&Continuation::ALL, Continuation::as_str)
        );
        assert_eq!(
            listed("failurePhase"),
            names(&FailurePhase::ALL, FailurePhase::as_str)
        );
        // And the state of a conversation is the state of its stretch, with
        // the two endings of a session read as a pause.
        for state in ALL_SESSION_STATES {
            let conversation = ConversationState::of(state);
            if state.is_live() {
                assert_eq!(
                    serde_json::to_value(conversation).unwrap(),
                    serde_json::to_value(state).unwrap()
                );
            } else {
                assert_eq!(conversation, ConversationState::Paused, "{state:?}");
            }
        }

        // What is not a conversation: one without an id, with no stretch, in a
        // state or for a reason nobody defined.
        let whole = serde_json::to_value(&paused).unwrap();
        for (pointer, broken) in [
            ("/conversationId", json!("")),
            ("/stretches", json!(0)),
            ("/state", json!("ended")),
            ("/pause/reason", json!("finished")),
            ("/pause/continuation", json!("fork")),
            ("/pause/unsent", json!(-1)),
            ("/pause/phase", json!("stderr")),
        ] {
            let mut instance = whole.clone();
            *instance.pointer_mut(pointer).expect(pointer) = broken;
            assert_rejected("conversation", "conversationInfo", &instance);
        }
        let mut without_reason = whole.clone();
        without_reason["pause"]
            .as_object_mut()
            .unwrap()
            .remove("reason");
        assert_rejected("conversation", "conversationInfo", &without_reason);

        // A client reads an entry a later daemon added a field to.
        let mut later = whole;
        later["somethingNew"] = json!(1);
        later["pause"]["somethingNew"] = json!(1);
        let read: ConversationInfo = serde_json::from_value(later).expect("unknown fields");
        assert_eq!(read, paused);
    }

    // Scenario: El hilo se lee de principio a fin con sus tramos
    // Scenario: Seguir una conversación alcanza al tramo que venga
    #[test]
    fn a_thread_is_read_by_pages_and_followed_by_conversation() {
        assert_conforms(
            "conversation",
            "logParams",
            &ConversationLogParams {
                conversation_id: "sess-2".into(),
                project_root: Some("/repo".into()),
                offset: Some(40),
                limit: Some(20),
            },
        );
        let bare = ConversationLogParams {
            conversation_id: "sess-1".into(),
            project_root: None,
            offset: None,
            limit: None,
        };
        assert_conforms("conversation", "logParams", &bare);
        assert_eq!(
            serde_json::to_value(&bare).unwrap(),
            json!({ "conversationId": "sess-1" }),
            "no project is asked for: any stretch names the conversation"
        );
        let page = ConversationLogResult {
            conversation_id: "sess-1".into(),
            total: 42,
            offset: 40,
            lines: vec!["{\"v\":1}".into(), "{\"v\":1}".into()],
            stretches: vec![
                StretchStart {
                    session_id: "sess-1".into(),
                    offset: 0,
                    lines: 30,
                },
                StretchStart {
                    session_id: "sess-2".into(),
                    offset: 30,
                    lines: 12,
                },
            ],
        };
        assert_conforms("conversation", "logResult", &page);
        // A thread says where each of its stretches starts, on every page.
        let mut mapless = serde_json::to_value(&page).unwrap();
        mapless["stretches"] = json!([]);
        assert_rejected("conversation", "logResult", &mapless);
        assert_rejected(
            "conversation",
            "logParams",
            &json!({ "conversationId": "" }),
        );
        assert_rejected(
            "conversation",
            "logParams",
            &json!({ "projectRoot": "/repo" }),
        );

        for watch in [true, false] {
            assert_conforms(
                "conversation",
                "watchParams",
                &ConversationWatchParams {
                    conversation_id: "sess-1".into(),
                    project_root: None,
                    watch,
                },
            );
        }
        // Paused: there is no stretch to name. Alive: the one that is.
        let paused = ConversationWatchResult {
            conversation_id: "sess-1".into(),
            watching: true,
            session_id: None,
        };
        assert_conforms("conversation", "watchResult", &paused);
        assert!(
            serde_json::to_value(&paused)
                .unwrap()
                .get("sessionId")
                .is_none()
        );
        assert_conforms(
            "conversation",
            "watchResult",
            &ConversationWatchResult {
                session_id: Some("sess-3".into()),
                ..paused
            },
        );
        assert_rejected(
            "conversation",
            "watchParams",
            &json!({ "conversationId": "sess-1" }),
        );
    }

    // Scenario: Continuar desacoplado responde con el tramo
    // Scenario: Instrucción tras un arranque fallido lo reintenta
    #[test]
    fn directing_a_conversation_says_what_happened_and_in_which_conversation() {
        // Answered as soon as the new stretch exists: its id, the
        // conversation's, and no status, because the turn has not happened.
        let detached = SessionDirectResult {
            disposition: DirectDisposition::Resumed,
            session_id: "sess-3".into(),
            resumed_from: Some("sess-2".into()),
            queue_position: None,
            status: None,
            denied_permissions: 0,
            empty_turn: false,
            conversation_id: Some("sess-1".into()),
        };
        assert_conforms("session-direct", "result", &detached);
        let encoded = serde_json::to_value(&detached).unwrap();
        assert_eq!(encoded["conversationId"], "sess-1");
        assert!(encoded.get("status").is_none(), "{encoded}");

        // A retry is its own answer, never a resumption.
        let retried = SessionDirectResult {
            disposition: DirectDisposition::Retried,
            status: Some(TurnStatus::Completed),
            ..detached.clone()
        };
        assert_conforms("session-direct", "result", &retried);
        assert_eq!(
            serde_json::to_value(&retried).unwrap()["disposition"],
            "retried"
        );
        // Queued in the stretch somebody else opened: the same conversation.
        assert_conforms(
            "session-direct",
            "result",
            &SessionDirectResult {
                disposition: DirectDisposition::Queued,
                resumed_from: None,
                queue_position: Some(1),
                ..detached.clone()
            },
        );

        // Without the conversation, the answer is byte for byte what a daemon
        // built before the field sent, and that answer is still read.
        let before = json!({
            "disposition": "resumed", "sessionId": "sess-3", "resumedFrom": "sess-2",
            "deniedPermissions": 0
        });
        let older: SessionDirectResult = serde_json::from_value(before.clone()).expect("older");
        assert_eq!(older.conversation_id, None);
        assert_eq!(serde_json::to_value(&older).unwrap(), before);

        let mut unnamed = encoded.clone();
        unnamed["conversationId"] = json!("");
        assert_rejected("session-direct", "result", &unnamed);
        let mut unknown = encoded;
        unknown["disposition"] = json!("forked");
        assert_rejected("session-direct", "result", &unknown);
    }

    // Scenario: El modelo cambiado en vivo rige al retomar
    #[test]
    fn a_stretch_says_the_model_and_the_effort_it_starts_with() {
        let starts = started(
            Stretch::continuing("sess-0", Continuity::Resumed, Some(OpenedBy::Person))
                .starting_with(Some("opus".into()), Some("high".into())),
        );
        assert_conforms("session-event", "sessionEvent", &starts);
        let payload = &serde_json::to_value(&starts).unwrap()["payload"];
        assert_eq!(payload["model"], "opus");
        assert_eq!(payload["effort"], "high");
        // One without the other, and neither: a lever nobody chose is absent,
        // never empty.
        let only_model =
            started(Stretch::by_person("sess-1").starting_with(Some("opus".into()), None));
        assert_conforms("session-event", "sessionEvent", &only_model);
        assert!(
            serde_json::to_value(&only_model).unwrap()["payload"]
                .get("effort")
                .is_none()
        );
        let neither = serde_json::to_value(started(Stretch::by_person("sess-1"))).unwrap();
        assert!(neither["payload"].get("model").is_none(), "{neither}");
        for lever in ["model", "effort"] {
            let mut empty = serde_json::to_value(&starts).unwrap();
            empty["payload"][lever] = json!("");
            assert_rejected("session-event", "sessionEvent", &empty);
        }
        // A reader of a log from before the fields reads a start that names
        // neither.
        let older: SessionEvent = serde_json::from_value(line(
            "session_started",
            json!({ "sessionId": "sess-1", "agentCommand": ["mock-agent"], "projectRoot": "/repo" }),
        ))
        .expect("a start without levers");
        assert!(matches!(
            older.kind,
            SessionEventKind::SessionStarted { stretch, .. }
                if stretch.model.is_none() && stretch.effort.is_none()
        ));
    }

    // Scenario: Bajar la autonomía al retomar rige desde la primera petición
    // Scenario: El cambio al continuar queda en el registro
    #[test]
    fn the_autonomy_of_the_next_stretch_is_kept_named_or_named_none() {
        let direct = |mode: Option<Option<AutonomyMode>>| SessionDirectParams {
            session_id: "sess-1".into(),
            instruction: "carry on".into(),
            project_root: None,
            interrupt: false,
            detach: false,
            mode,
            handoff: None,
        };
        // Three things can be said, and they are three shapes on the wire.
        let kept = serde_json::to_value(direct(None)).unwrap();
        assert_eq!(
            kept,
            json!({ "sessionId": "sess-1", "instruction": "carry on" }),
            "not naming one sends what a caller sent before the field existed"
        );
        let rules_alone = serde_json::to_value(direct(Some(None))).unwrap();
        assert_eq!(rules_alone["mode"], Value::Null);
        assert!(rules_alone.as_object().unwrap().contains_key("mode"));
        for mode in AutonomyMode::BY_LIST {
            let named = direct(Some(Some(mode)));
            assert_conforms("session-direct", "params", &named);
            assert_eq!(serde_json::to_value(&named).unwrap()["mode"], mode.as_str());
        }
        assert_conforms("session-direct", "params", &direct(None));
        assert_conforms("session-direct", "params", &direct(Some(None)));

        // And each is read back as what it was.
        for said in [None, Some(None), Some(Some(AutonomyMode::Manual))] {
            let wire = serde_json::to_value(direct(said)).unwrap();
            let read: SessionDirectParams = serde_json::from_value(wire).expect("reads back");
            assert_eq!(read.mode, said);
        }

        // No conversation is continued in `full`, and a word that is no mode
        // is not degraded into one.
        for not_a_mode in [json!("full"), json!("yolo"), json!(true)] {
            let mut instance = kept.clone();
            instance["mode"] = not_a_mode;
            assert_rejected("session-direct", "params", &instance);
        }

        // The change is on the record with the client that asked for it.
        assert_conforms(
            "session-event",
            "sessionEvent",
            &event(SessionEventKind::AutonomyChanged {
                from: Some(AutonomyMode::Autonomous),
                to: Some(AutonomyMode::Manual),
                until: None,
                declared_by: Some("meltemi-desktop".into()),
                cause: None,
                granted: None,
            }),
        );
    }

    // Scenario: El informe se lee antes de enviar
    // Scenario: El informe editado es el que viaja
    // Scenario: Sin informe también se continúa
    #[test]
    fn the_handoff_report_is_read_sent_edited_or_left_out_and_is_on_the_record() {
        assert_conforms(
            "conversation",
            "handoffReportParams",
            &ConversationHandoffReportParams {
                conversation_id: "sess-2".into(),
                project_root: None,
            },
        );
        let read = ConversationHandoffReportResult {
            conversation_id: "sess-1".into(),
            report: "Handoff report.\nConversation sess-1: 2 stretch(es).".into(),
            lines: 2,
            omitted: 0,
        };
        assert_conforms("conversation", "handoffReportResult", &read);
        // A report says how many lines it has and how many it left out.
        for missing in ["report", "lines", "omitted"] {
            let mut instance = serde_json::to_value(&read).unwrap();
            instance.as_object_mut().unwrap().remove(missing);
            assert_rejected("conversation", "handoffReportResult", &instance);
        }

        let direct = |handoff: Option<&str>| SessionDirectParams {
            session_id: "sess-1".into(),
            instruction: "carry on".into(),
            project_root: None,
            interrupt: false,
            detach: false,
            mode: None,
            handoff: handoff.map(str::to_string),
        };
        // The person's text, an empty one that sends none, and none at all:
        // three things, and the last is what every caller sent before.
        assert_conforms(
            "session-direct",
            "params",
            &direct(Some("what I kept of it")),
        );
        assert_conforms("session-direct", "params", &direct(Some("")));
        assert_eq!(
            serde_json::to_value(direct(Some(""))).unwrap()["handoff"],
            "",
            "an empty report is said, not dropped: it asks for none to travel"
        );
        assert_eq!(
            serde_json::to_value(direct(None)).unwrap(),
            json!({ "sessionId": "sess-1", "instruction": "carry on" })
        );

        // What happened is said, and is never a resumption.
        let handed_off = SessionDirectResult {
            disposition: DirectDisposition::HandedOff,
            session_id: "sess-2".into(),
            resumed_from: Some("sess-1".into()),
            queue_position: None,
            status: Some(TurnStatus::Completed),
            denied_permissions: 0,
            empty_turn: false,
            conversation_id: Some("sess-1".into()),
        };
        assert_conforms("session-direct", "result", &handed_off);
        assert_eq!(
            serde_json::to_value(&handed_off).unwrap()["disposition"],
            "handed_off"
        );

        // The report that travelled is on the record with the instruction that
        // opened the stretch; an instruction with none is what it always was.
        let opening = event(SessionEventKind::InstructionQueued {
            instruction: "carry on".into(),
            id: Some("3f2a".into()),
            handoff: Some("Handoff report.".into()),
        });
        assert_conforms("session-event", "sessionEvent", &opening);
        assert_eq!(
            serde_json::to_value(&opening).unwrap()["payload"]["handoff"],
            "Handoff report."
        );
        let older: SessionEvent = serde_json::from_value(line(
            "instruction_queued",
            json!({ "instruction": "carry on", "id": "3f2a" }),
        ))
        .expect("an instruction with no report");
        assert!(matches!(
            older.kind,
            SessionEventKind::InstructionQueued { handoff: None, .. }
        ));
        assert_rejected(
            "session-event",
            "sessionEvent",
            &line(
                "instruction_queued",
                json!({ "instruction": "x", "handoff": "" }),
            ),
        );
    }

    #[test]
    fn a_session_says_who_opened_its_conversation() {
        let by_person = started(Stretch::by_person("sess-1"));
        assert_conforms("session-event", "sessionEvent", &by_person);
        assert_eq!(
            serde_json::to_value(&by_person).unwrap()["payload"]["openedBy"],
            "person"
        );
        let by_flow = started(Stretch::first("sess-1"));
        assert_conforms("session-event", "sessionEvent", &by_flow);
        assert_eq!(
            serde_json::to_value(&by_flow).unwrap()["payload"]["openedBy"],
            "flow"
        );
        // A stretch that continues carries over who opened the conversation.
        let continued = started(Stretch::continuing(
            "sess-0",
            Continuity::Retried,
            Some(OpenedBy::Person),
        ));
        assert_conforms("session-event", "sessionEvent", &continued);
        let mut nobody = serde_json::to_value(&by_person).unwrap();
        nobody["payload"]["openedBy"] = json!("agent");
        assert_rejected("session-event", "sessionEvent", &nobody);
    }

    // Scenario: La causa del adaptador llega entera
    // Scenario: Un agente sin causa estructurada conserva su mensaje
    // Scenario: El error dice en qué fase ocurrió
    #[test]
    fn an_error_says_its_phase_and_carries_its_cause() {
        let whole = FailureCause {
            kind: Some("provider_cli_not_launchable".into()),
            layer: Some("the official `claude` CLI".into()),
            detail: "the binary could not be launched".into(),
            remedy: Some("Install the provider CLI and sign in.".into()),
        };
        // Every phase, with the cause an adapter gives.
        for phase in FailurePhase::ALL {
            let failed = event(SessionEventKind::Error {
                kind: "agent_session_failed".into(),
                detail: "acp session failed".into(),
                phase: Some(phase),
                cause: Some(whole.clone()),
            });
            assert_conforms("session-event", "sessionEvent", &failed);
            assert_eq!(
                serde_json::to_value(&failed).unwrap()["payload"]["phase"],
                phase.as_str()
            );
        }
        // An agent that gave a message and nothing else: the detail alone.
        let plain = event(SessionEventKind::Error {
            kind: "agent_session_failed".into(),
            detail: "acp session failed".into(),
            phase: Some(FailurePhase::Turn),
            cause: Some(FailureCause {
                detail: "Internal error: the provider gave up".into(),
                ..FailureCause::default()
            }),
        });
        assert_conforms("session-event", "sessionEvent", &plain);
        assert_eq!(
            serde_json::to_value(&plain).unwrap()["payload"]["cause"],
            json!({ "detail": "Internal error: the provider gave up" }),
            "no class, layer or remedy is invented for it"
        );

        // Omitted, the event is byte for byte what it was before the fields,
        // and a log written before them is read as it always was.
        let bare = event(SessionEventKind::Error {
            kind: "agent_spawn_failed".into(),
            detail: "No such file or directory".into(),
            phase: None,
            cause: None,
        });
        let before = line(
            "error",
            json!({ "kind": "agent_spawn_failed", "detail": "No such file or directory" }),
        );
        assert_eq!(serde_json::to_value(&bare).unwrap(), before);
        let older: SessionEvent = serde_json::from_value(before).expect("an error without a phase");
        assert_eq!(older, bare);

        // A phase that is not one, and a cause that says nothing, are refused.
        let with = |phase: Value, cause: Value| {
            line(
                "error",
                json!({ "kind": "k", "detail": "d", "phase": phase, "cause": cause }),
            )
        };
        assert_rejected(
            "session-event",
            "sessionEvent",
            &with(json!("stderr"), json!({ "detail": "d" })),
        );
        assert_rejected(
            "session-event",
            "sessionEvent",
            &with(json!("turn"), json!({ "kind": "k" })),
        );
        assert_rejected(
            "session-event",
            "sessionEvent",
            &with(json!("turn"), json!({ "detail": "d", "kind": "" })),
        );
        // The schema's phases are the type's, one for one.
        let schema = schema_doc("session-event");
        let listed = schema["$defs"]["sessionEvent"]["oneOf"]
            .as_array()
            .unwrap()
            .iter()
            .find(|event| event["properties"]["type"]["const"] == "error")
            .expect("the error event")["properties"]["payload"]["properties"]["phase"]["enum"]
            .clone();
        let known: Vec<Value> = FailurePhase::ALL
            .iter()
            .map(|phase| json!(phase.as_str()))
            .collect();
        assert_eq!(listed, Value::Array(known));
    }

    // Scenario: El arranque falla y el mensaje consta
    // Scenario: Lo encolado al detener consta como no enviado
    #[test]
    fn what_was_accepted_and_never_sent_is_on_record_with_its_text_and_why() {
        let unsent = event(SessionEventKind::InstructionUnsent {
            instruction: "find out why the build is slow".into(),
            id: Some("3f2a".into()),
            reason: "error".into(),
        });
        assert_conforms("session-event", "sessionEvent", &unsent);
        assert_eq!(
            serde_json::to_value(&unsent).unwrap(),
            line(
                "instruction_unsent",
                json!({
                    "instruction": "find out why the build is slow",
                    "id": "3f2a",
                    "reason": "error"
                })
            )
        );
        // The text and the reason are the event.
        for broken in [
            json!({ "instruction": "x" }),
            json!({ "reason": "error" }),
            json!({ "instruction": "x", "reason": "" }),
            json!({ "instruction": "x", "reason": "error", "id": "" }),
        ] {
            assert_rejected(
                "session-event",
                "sessionEvent",
                &line("instruction_unsent", broken),
            );
        }
        // An empty instruction is still a text somebody sent.
        assert_conforms(
            "session-event",
            "sessionEvent",
            &event(SessionEventKind::InstructionUnsent {
                instruction: String::new(),
                id: None,
                reason: "lever_refused".into(),
            }),
        );
    }
}

/// The live-state notification (estado-en-vivo design D1).
#[test]
fn session_state_conforms() {
    // Every state, because the notification carries the enum and a state that
    // serialized to something the schema rejects would only surface against a
    // real daemon.
    for state in ALL_SESSION_STATES {
        assert_conforms(
            "session-state",
            "notificationParams",
            &SessionStateParams {
                session_id: "sess-1".into(),
                project_root: "/repo".into(),
                state,
                since: "2026-09-26T12:00:00Z".into(),
                pending_permissions: 0,
                mode: None,
            },
        );
    }

    // A session with people waiting on it, so the count is exercised as a
    // number and not only as its zero.
    assert_conforms(
        "session-state",
        "notificationParams",
        &SessionStateParams {
            session_id: "sess-2".into(),
            project_root: "/repo".into(),
            state: SessionState::WaitingPermission,
            since: "2026-09-26T12:00:05Z".into(),
            pending_permissions: 3,
            mode: None,
        },
    );

    // The mode is part of where a session stands, and it is always written:
    // `null` says "its rules alone", which is not the same as not saying.
    for mode in AutonomyMode::ALL.into_iter().map(Some).chain([None]) {
        let affirmed = SessionStateParams {
            session_id: "sess-3".into(),
            project_root: "/repo".into(),
            state: SessionState::Active,
            since: "2026-12-21T12:00:00Z".into(),
            pending_permissions: 0,
            mode,
        };
        assert_conforms("session-state", "notificationParams", &affirmed);
        assert_eq!(
            serde_json::to_value(&affirmed).expect("serializes")["mode"],
            mode.map_or(Value::Null, |mode| json!(mode.as_str())),
        );
    }
    // And a daemon from before the field existed is still read.
    let older: SessionStateParams = serde_json::from_value(json!({
        "sessionId": "sess-4", "projectRoot": "/repo", "state": "active",
        "since": "2026-12-21T12:00:00Z", "pendingPermissions": 0
    }))
    .expect("an affirmation without a mode");
    assert_eq!(older.mode, None);

    // What the notification must NEVER be: an affirmation without the instant
    // it started, which is the one field a clock cannot invent, and one whose
    // `since` is not a timestamp at all.
    assert_rejected(
        "session-state",
        "notificationParams",
        &serde_json::json!({
            "sessionId": "sess-1",
            "projectRoot": "/repo",
            "state": "active",
            "pendingPermissions": 0
        }),
    );
    assert_rejected(
        "session-state",
        "notificationParams",
        &serde_json::json!({
            "sessionId": "sess-1",
            "projectRoot": "/repo",
            "state": "active",
            "since": "yesterday",
            "pendingPermissions": 0
        }),
    );
    // And a state nobody declared: the enum is the contract, not a hint.
    assert_rejected(
        "session-state",
        "notificationParams",
        &serde_json::json!({
            "sessionId": "sess-1",
            "projectRoot": "/repo",
            "state": "working",
            "since": "2026-09-26T12:00:00Z",
            "pendingPermissions": 0
        }),
    );
}

/// Identity: the user's own mesh, read and never issued (identidad-propia D9).
#[test]
fn identity_conforms() {
    assert_conforms("identity", "statusParams", &IdentityStatusParams::default());
    assert_conforms("identity", "linkParams", &IdentityLinkParams::default());
    assert_conforms(
        "identity",
        "linkParams",
        &IdentityLinkParams {
            hostname: Some("mi-pc".into()),
        },
    );

    // The three refusals, each one an ANSWER rather than an error: a user who
    // never wanted identity is not in a broken state.
    for reason in [
        IdentityUnavailable::NotConfigured,
        IdentityUnavailable::ClientMissing,
        IdentityUnavailable::NotLinked,
    ] {
        assert_conforms(
            "identity",
            "statusResult",
            &IdentityStatusResult {
                available: false,
                reason: Some(reason),
                remedy: Some("add an [identity] table to your user configuration".into()),
                user: None,
                provider: None,
                this: None,
                machines: Vec::new(),
            },
        );
    }

    // And the answer when it is available, with presence on both sides.
    assert_conforms(
        "identity",
        "statusResult",
        &IdentityStatusResult {
            available: true,
            reason: None,
            remedy: None,
            user: Some("guillermo@askenaz.dev".into()),
            provider: Some("tailscale".into()),
            this: Some("mi-pc".into()),
            machines: vec![
                MeshMachine {
                    name: "mi-pc".into(),
                    presence: MeshPresence::Online,
                    system: Some("windows".into()),
                    last_seen: Some("2026-09-26T18:04:00Z".into()),
                    this_machine: true,
                },
                MeshMachine {
                    name: "el-portatil".into(),
                    presence: MeshPresence::Offline,
                    system: None,
                    last_seen: None,
                    this_machine: false,
                },
            ],
        },
    );

    assert_conforms(
        "identity",
        "linkResult",
        &IdentityLinkResult {
            command: "tailscale up --login-server https://headscale.askenaz.dev --hostname mi-pc"
                .into(),
            args: vec![
                "tailscale".into(),
                "up".into(),
                "--login-server".into(),
                "https://headscale.askenaz.dev".into(),
                "--hostname".into(),
                "mi-pc".into(),
            ],
            posix: "tailscale up --login-server https://headscale.askenaz.dev --hostname mi-pc"
                .into(),
            powershell:
                "tailscale up --login-server https://headscale.askenaz.dev --hostname mi-pc".into(),
            opens_browser: true,
            login_server: Some("https://headscale.askenaz.dev".into()),
        },
    );

    // What the contract must refuse. A presence nobody declared, because the set
    // is the contract and not a hint; and a gesture with no command at all,
    // because a surface would show an empty thing to copy.
    assert_rejected(
        "identity",
        "statusResult",
        &json!({
            "available": true,
            "machines": [{ "name": "mi-pc", "presence": "away", "thisMachine": true }]
        }),
    );
    assert_rejected(
        "identity",
        "linkResult",
        &json!({
            "command": "",
            "args": ["tailscale", "up"],
            "posix": "x",
            "powershell": "x",
            "opensBrowser": false
        }),
    );
    // A gesture with no argument vector, or one too short to be a program plus a
    // verb: `--exec` would have nothing to run, and guessing by re-splitting the
    // line is the bug the vector exists to prevent.
    assert_rejected(
        "identity",
        "linkResult",
        &json!({
            "command": "tailscale up",
            "posix": "tailscale up",
            "powershell": "tailscale up",
            "opensBrowser": true
        }),
    );
    assert_rejected(
        "identity",
        "linkResult",
        &json!({
            "command": "tailscale up",
            "args": ["tailscale"],
            "posix": "tailscale up",
            "powershell": "tailscale up",
            "opensBrowser": true
        }),
    );
    // A machine that does not say whether it is this one: the surfaces mark the
    // current machine, and a row that left it out would be marked as not-this by
    // omission.
    assert_rejected(
        "identity",
        "statusResult",
        &json!({
            "available": true,
            "machines": [{ "name": "mi-pc", "presence": "online" }]
        }),
    );
}

// Local usage accounting (analitica-consumo-local D5).
#[test]
fn analytics_usage_conforms() {
    assert_conforms("analytics", "params", &AnalyticsUsageParams::default());
    for grain in [
        UsageGranularity::Day,
        UsageGranularity::Week,
        UsageGranularity::Month,
        UsageGranularity::Total,
    ] {
        assert_conforms(
            "analytics",
            "params",
            &AnalyticsUsageParams {
                project_root: Some("C:\\repos\\fixture".into()),
                since: Some(TS.into()),
                until: Some("2026-08-11T12:00:00Z".into()),
                granularity: Some(grain),
                agent: Some("claude".into()),
                profile: Some("work".into()),
                limit: Some(500),
            },
        );
    }

    let activity = UsageActivity {
        sessions: 3,
        sessions_closed: 2,
        sessions_open: 1,
        active_seconds: 420,
        prompts: 9,
        turns_by_stop_reason: [("completed".to_string(), 2u32)].into_iter().collect(),
        permissions_requested: 4,
        permissions_approved: 3,
        permissions_denied: 1,
        permissions_expired: 0,
        human_edits: 2,
        commits: 1,
        checkpoints: 1,
        errors: 0,
        empty_turns: 0,
    };
    let coverage = UsageCoverage {
        measured_sessions: 1,
        unreported_sessions: 2,
        reasons: vec![UsageUnreportedReason {
            kind: UsageUnreportedKind::ProtocolCarriesNoUsage,
            sessions: 2,
        }],
    };
    assert_conforms("analytics", "activity", &activity);
    assert_conforms("analytics", "coverage", &coverage);
    // A session whose agent reported context and cost over ACP keeps its
    // tokens absent with a reason of its own (usage-desde-acp D5).
    assert_conforms(
        "analytics",
        "coverage",
        &UsageCoverage {
            measured_sessions: 0,
            unreported_sessions: 1,
            reasons: vec![UsageUnreportedReason {
                kind: UsageUnreportedKind::ProtocolCarriesContextNotConsumption,
                sessions: 1,
            }],
        },
    );

    // What the agents reported: the fullest context and the cost per
    // currency, each with its sessions (usage-desde-acp D4).
    let report = AgentReport {
        sessions: 2,
        context_used: Some(12267),
        context_size: Some(200_000),
        cost: vec![
            AgentReportCost {
                currency: "EUR".into(),
                amount: 0.125,
                sessions: 1,
            },
            AgentReportCost {
                currency: "USD".into(),
                amount: 0.375,
                sessions: 1,
            },
        ],
    };
    assert_conforms("analytics", "agentReport", &report);
    // Context without cost omits the cost entirely: never an empty list, never
    // a zero.
    assert_conforms(
        "analytics",
        "agentReport",
        &AgentReport {
            cost: vec![],
            ..report.clone()
        },
    );
    assert_rejected(
        "analytics",
        "agentReport",
        &json!({ "sessions": 1, "cost": [] }),
    );
    assert_rejected(
        "analytics",
        "agentReportCost",
        &json!({ "amount": 0.5, "sessions": 1 }),
    );
    let report_totals = AgentReportTotals {
        sessions: 2,
        cost: report.cost.clone(),
    };
    assert_conforms("analytics", "agentReportTotals", &report_totals);
    // A total is a sum: the context, a maximum, has no place in it.
    assert_rejected(
        "analytics",
        "agentReportTotals",
        &json!({ "sessions": 1, "contextUsed": 10 }),
    );

    // Measured counters: a declared subset only — absence stays absent.
    let tokens = UsageTokens {
        input: Some(1200),
        output: Some(340),
        ..UsageTokens::default()
    };
    assert_conforms("analytics", "tokens", &tokens);
    // An all-absent token object is NOT a valid measurement: the cell omits it.
    assert_rejected("analytics", "tokens", &json!({}));
    // A counter is never negative, and never a string.
    assert_rejected("analytics", "tokens", &json!({ "input": -1 }));

    let cell = UsageCell {
        project_key: "a1b2c3d4e5f60718".into(),
        project_root: "C:\\repos\\fixture".into(),
        agent: "claude".into(),
        agent_id: Some("claude-code".into()),
        profile: Some("work".into()),
        level: Some(3),
        period: "2026-07".into(),
        activity: activity.clone(),
        tokens: Some(tokens.clone()),
        coverage: coverage.clone(),
        agent_report: Some(report.clone()),
    };
    assert_conforms("analytics", "cell", &cell);
    // A cell with nothing measured omits tokens entirely (never zeros).
    assert_conforms(
        "analytics",
        "cell",
        &UsageCell {
            tokens: None,
            agent_id: None,
            profile: None,
            level: None,
            agent_report: None,
            ..cell.clone()
        },
    );

    assert_conforms(
        "analytics",
        "unattributed",
        &UsageUnattributed {
            project_key: "a1b2c3d4e5f60718".into(),
            project_root: "C:\\repos\\fixture".into(),
            period: "2026-07".into(),
            human_edits: 2,
        },
    );

    let result = AnalyticsUsageResult {
        cells: vec![cell],
        unattributed: vec![],
        totals: UsageTotals {
            cells: 1,
            activity,
            tokens: Some(tokens),
            coverage,
            agent_report: Some(report_totals),
        },
        truncated: false,
        disclosure: vec![
            UsageDisclosure::ActivityFromLocalRecords,
            UsageDisclosure::TokensOnlyWhenOfficialOutputReports,
            UsageDisclosure::NoQuotaBalanceOrBilling,
            UsageDisclosure::NothingIsEstimated,
            UsageDisclosure::NothingLeavesThisMachine,
            UsageDisclosure::AgentReportedContextAndCost,
        ],
    };
    assert_conforms("analytics", "result", &result);
    // An empty answer is valid and honest: zero cells, no fabricated rows.
    assert_conforms(
        "analytics",
        "result",
        &AnalyticsUsageResult {
            cells: vec![],
            unattributed: vec![],
            totals: UsageTotals::default(),
            truncated: false,
            disclosure: vec![UsageDisclosure::NothingLeavesThisMachine],
        },
    );
    // The disclosure never travels empty: the numbers always carry it.
    assert_rejected(
        "analytics",
        "result",
        &json!({
            "cells": [],
            "totals": { "cells": 0, "activity": {}, "coverage": {} },
            "truncated": false,
            "disclosure": []
        }),
    );
}

// The project registry catalog (multiproyecto-suscripciones D4).
#[test]
fn project_list_conforms() {
    assert_conforms("project-list", "params", &ProjectListParams::default());
    assert_conforms(
        "project-list",
        "params",
        &ProjectListParams {
            existing_only: Some(true),
        },
    );
    let project = ProjectInfo {
        rules_new: 0,
        rules_waiting: 0,
        project_key: "a1b2c3d4e5f60718".into(),
        root: "C:\\repos\\fixture".into(),
        exists: true,
        first_seen_at: TS.into(),
        last_seen_at: TS.into(),
        sessions_total: 7,
        active_sessions: 1,
        resumable_sessions: 2,
    };
    assert_conforms("project-list", "projectInfo", &project);
    // No live session is a fact, not an omission: the project is still listed.
    assert_conforms(
        "project-list",
        "projectInfo",
        &ProjectInfo {
            rules_new: 0,
            rules_waiting: 0,
            active_sessions: 0,
            ..project.clone()
        },
    );
    // A vanished root is reported honestly, never dropped.
    assert_conforms(
        "project-list",
        "projectInfo",
        &ProjectInfo {
            rules_new: 0,
            rules_waiting: 0,
            exists: false,
            ..project.clone()
        },
    );
    assert_conforms(
        "project-list",
        "result",
        &ProjectListResult {
            projects: vec![project],
        },
    );
    assert_conforms(
        "project-list",
        "result",
        &ProjectListResult { projects: vec![] },
    );
    assert_rejected(
        "project-list",
        "projectInfo",
        &json!({ "projectKey": "", "root": "/r", "exists": true }),
    );
}

// The additive two-layer detection fields (flota-deteccion-guia D3).
#[test]
fn fleet_layers_conform() {
    assert_conforms(
        "fleet",
        "fleetLayer",
        &FleetLayer {
            kind: FleetLayerKind::Adapter,
            bin: "codex-acp".into(),
            detected: false,
            binary_path: None,
            evidence_only: false,
            install: Some("cargo install codex-acp".into()),
            bundled: false,
            source: None,
        },
    );
    assert_conforms(
        "fleet",
        "fleetLayer",
        &FleetLayer {
            kind: FleetLayerKind::Cli,
            bin: "codex".into(),
            detected: true,
            binary_path: Some("C:/shims/codex.cmd".into()),
            evidence_only: true,
            install: None,
            bundled: false,
            source: Some(FleetLayerSource::CandidatePath),
        },
    );
    // A layer that travels in Meltemi's own installers: found beside the
    // daemon, declared bundled, and carrying no install command at all
    // (adaptadores-propios-acp design D8).
    assert_conforms(
        "fleet",
        "fleetLayer",
        &FleetLayer {
            kind: FleetLayerKind::Adapter,
            bin: "meltemi-codex-acp".into(),
            detected: true,
            binary_path: Some("/opt/meltemi/meltemi-codex-acp".into()),
            evidence_only: false,
            install: None,
            bundled: true,
            source: Some(FleetLayerSource::Bundled),
        },
    );
    for source in [
        FleetLayerSource::Path,
        FleetLayerSource::CandidatePath,
        FleetLayerSource::Bundled,
    ] {
        assert_conforms("fleet", "fleetLayerSource", &source);
    }
    assert_rejected("fleet", "fleetLayerSource", &json!("somewhere"));
    // The composed state and the legal status are closed enumerations.
    for state in [
        FleetInstallState::Ready,
        FleetInstallState::AdapterMissing,
        FleetInstallState::CliMissing,
        FleetInstallState::NotDetected,
        FleetInstallState::NotLaunchable,
    ] {
        assert_conforms("fleet", "fleetInstallState", &state);
    }
    for status in [
        FleetLegalStatus::Sanctioned,
        FleetLegalStatus::Tolerated,
        FleetLegalStatus::Grey,
    ] {
        assert_conforms("fleet", "fleetLegalStatus", &status);
    }
    assert_rejected("fleet", "fleetInstallState", &json!("maybe"));
    assert_rejected("fleet", "fleetLayerKind", &json!("headless"));
    // A full agent row carrying the additive fields still conforms.
    assert_conforms(
        "fleet",
        "fleetAgent",
        &json!({
            "id": "codex-cli",
            "displayName": "Codex CLI",
            "source": "registry",
            "integrationLevel": 2,
            "mcpSupport": false,
            "detected": false,
            "configured": false,
            "layers": [
                { "kind": "cli", "bin": "codex", "detected": true },
                { "kind": "adapter", "bin": "codex-acp", "detected": false }
            ],
            "installState": "adapter_missing",
            "remedy": "the ACP adapter is missing",
            "remedyCommand": "cargo install codex-acp",
            "legalStatus": "tolerated",
            "legalNote": "the adapter wraps the official app-server mode"
        }),
    );
}

#[test]
fn worktree_conforms() {
    assert_conforms(
        "worktree",
        "assignParams",
        &WorktreeAssignParams {
            project_root: "C:\\repos\\fixture".into(),
            tasks: vec![
                WorktreeTask {
                    change: "add-thing".into(),
                    task: "1.1".into(),
                    agents: vec!["claude".into(), "gemini".into()],
                    files: vec!["src/a.rs".into()],
                },
                WorktreeTask {
                    change: "add-thing".into(),
                    task: "1.2".into(),
                    agents: vec!["claude".into()],
                    files: vec![],
                },
            ],
        },
    );

    let racer = Worktree {
        change: "add-thing".into(),
        task: "1.1".into(),
        agent: "claude".into(),
        path: "C:\\repos\\fixture\\.meltemi\\worktrees\\add-thing\\1-1-claude".into(),
        branch: "meltemi/add-thing/1-1-claude".into(),
        base_rev: "a".repeat(40),
        competitor: true,
    };
    assert_conforms("worktree", "worktree", &racer);

    assert_conforms(
        "worktree",
        "assignResult",
        &WorktreeAssignResult {
            base_rev: "a".repeat(40),
            batches: vec![
                WorktreeBatch {
                    tasks: vec!["1.1".into()],
                    serialized_reason: None,
                },
                WorktreeBatch {
                    tasks: vec!["1.2".into()],
                    serialized_reason: Some("serialized: shares src/a.rs".into()),
                },
            ],
            worktrees: vec![racer.clone()],
        },
    );

    assert_conforms(
        "worktree",
        "listParams",
        &WorktreeListParams {
            project_root: "C:\\repos\\fixture".into(),
        },
    );
    assert_conforms(
        "worktree",
        "listResult",
        &WorktreeListResult {
            worktrees: vec![racer.clone()],
        },
    );
    assert_conforms("worktree", "listResult", &WorktreeListResult::default());

    assert_conforms(
        "worktree",
        "removeParams",
        &WorktreeRemoveParams {
            project_root: "C:\\repos\\fixture".into(),
            path: racer.path.clone(),
            force: true,
        },
    );
    assert_conforms(
        "worktree",
        "removeResult",
        &WorktreeRemoveResult { removed: true },
    );

    assert_conforms(
        "worktree",
        "diffParams",
        &WorktreeDiffParams {
            project_root: "C:\\repos\\fixture".into(),
            change: "add-thing".into(),
            task: "1.1".into(),
        },
    );
    assert_conforms(
        "worktree",
        "diffResult",
        &WorktreeDiffResult {
            base_rev: "a".repeat(40),
            competitors: vec![WorktreeCompetitorDiff {
                agent: "claude".into(),
                path: racer.path.clone(),
                changed_files: vec!["src/a.rs".into()],
                diff: "diff --git a/src/a.rs b/src/a.rs\n".into(),
                source: None,
                profile: None,
                level: None,
                session_id: None,
                committed: None,
                sha: None,
                base_rev: None,
            }],
        },
    );

    assert_conforms(
        "worktree",
        "mergeFileParams",
        &WorktreeMergeFileParams {
            project_root: "C:\\repos\\fixture".into(),
            target: racer.path.clone(),
            source: "C:\\repos\\fixture\\.meltemi\\worktrees\\add-thing\\1-1-gemini".into(),
            file: "src/a.rs".into(),
            confirm: true,
        },
    );
    assert_conforms(
        "worktree",
        "mergeFileResult",
        &WorktreeMergeFileResult { applied: true },
    );

    // A task with no agents is rejected (nobody to assign).
    assert_rejected(
        "worktree",
        "task",
        &json!({ "change": "c", "task": "1.1", "agents": [] }),
    );

    // Dispatch: the race primitive (flota-multiproveedor).
    assert_conforms(
        "worktree",
        "dispatchParams",
        &WorktreeDispatchParams {
            mode: Some(AutonomyMode::Semi),
            model: None,
            effort: None,
            project_root: "C:\\repos\\fixture".into(),
            change: "add-thing".into(),
            task: "1.1".into(),
            agent: "work".into(),
        },
    );
    assert_conforms(
        "worktree",
        "dispatchResult",
        &WorktreeDispatchResult {
            change: "add-thing".into(),
            task: "1.1".into(),
            agent: "work".into(),
            resolution: DispatchResolution {
                binary: "native-agent".into(),
                source: FleetResolutionSource::Profile,
                level: 1,
                profile: Some("work".into()),
            },
            worktree: "C:\\repos\\fixture\\.meltemi\\worktrees\\add-thing\\1-1-work".into(),
            committed: true,
            sha: Some("a".repeat(40)),
            changed_files: vec!["toggle.rs".into()],
            status: TurnStatus::Completed,
            task_ticked: false,
            session_id: Some("6f1f0a2e-2b0e-4a1c-9f4d-3b1c2d5e6f70".into()),
            empty_turn: false,
        },
    );
    // task_ticked MUST be false — a dispatch never marks the task.
    assert_rejected(
        "worktree",
        "dispatchResult",
        &json!({
            "change": "c", "task": "1.1", "agent": "a",
            "resolution": { "binary": "b", "source": "catalog", "level": 1 },
            "worktree": "/w", "committed": false, "changedFiles": [],
            "status": "completed", "taskTicked": true
        }),
    );

    // Apply-edit: the traceable human edit (gui-tauri-paridad D5).
    assert_conforms(
        "worktree",
        "applyEditParams",
        &WorktreeApplyEditParams {
            project_root: "C:\\repos\\fixture".into(),
            change: Some("add-thing".into()),
            task: Some("1.1".into()),
            agent: Some("work".into()),
            file: "src/lib.rs".into(),
            content: "pub fn edited() {}\n".into(),
            confirm: true,
        },
    );
    assert_conforms(
        "worktree",
        "applyEditParams",
        &WorktreeApplyEditParams {
            project_root: "/repo".into(),
            change: None,
            task: None,
            agent: None,
            file: ".meltemi/specs/x/spec.md".into(),
            content: String::new(),
            confirm: false,
        },
    );
    assert_conforms(
        "worktree",
        "applyEditResult",
        &WorktreeApplyEditResult {
            file: "src/lib.rs".into(),
            bytes_written: 19,
            tree_state: TreeEditState::TurnInFlight,
            logged_to: EditLogDestination::Session,
        },
    );
    // An empty file path is refused by the schema.
    assert_rejected(
        "worktree",
        "applyEditParams",
        &json!({ "projectRoot": "/repo", "file": "", "content": "x" }),
    );
}

/// The per-lane provenance of a race (tablero-de-carrera design D1), checked
/// three ways for every field it adds: present and conforming, omitted and
/// conforming, and — the one that matters to a client built before this change
/// — omitted producing the very bytes the previous shape produced.
// Scenario: Los campos aditivos no rompen al cliente anterior
#[test]
fn a_race_lane_declares_its_provenance_without_breaking_the_previous_shape() {
    let bare = WorktreeCompetitorDiff {
        agent: "claude".into(),
        path: "C:\\repos\\fixture\\.meltemi\\worktrees\\add-thing\\1-1-claude".into(),
        changed_files: vec!["src/a.rs".into()],
        diff: "diff --git a/src/a.rs b/src/a.rs\n".into(),
        source: None,
        profile: None,
        level: None,
        session_id: None,
        committed: None,
        sha: None,
        base_rev: None,
    };

    // Every field present: the lane states who ran it, under which
    // subscription, at which level, in which session, and how it ended.
    let full = WorktreeCompetitorDiff {
        source: Some(FleetResolutionSource::Profile),
        profile: Some("work".into()),
        level: Some(2),
        session_id: Some("6f1f0a2e-2b0e-4a1c-9f4d-3b1c2d5e6f70".into()),
        committed: Some(true),
        sha: Some("b".repeat(40)),
        base_rev: Some("a".repeat(40)),
        ..bare.clone()
    };
    assert_conforms("worktree", "competitorDiff", &full);

    // Every field omitted: still conforming, because none of them is required.
    assert_conforms("worktree", "competitorDiff", &bare);

    // And byte for byte what the shape produced before the fields existed.
    assert_eq!(
        serde_json::to_value(&bare).unwrap(),
        json!({
            "agent": "claude",
            "path": "C:\\repos\\fixture\\.meltemi\\worktrees\\add-thing\\1-1-claude",
            "changedFiles": ["src/a.rs"],
            "diff": "diff --git a/src/a.rs b/src/a.rs\n"
        }),
        "a lane with no dispatch on record serializes exactly as before"
    );

    // One field at a time, so a field that silently stopped being skipped
    // cannot hide behind the six that still are.
    for (name, lane) in [
        (
            "source",
            WorktreeCompetitorDiff {
                source: Some(FleetResolutionSource::Catalog),
                ..bare.clone()
            },
        ),
        (
            "profile",
            WorktreeCompetitorDiff {
                profile: Some("work".into()),
                ..bare.clone()
            },
        ),
        (
            "level",
            WorktreeCompetitorDiff {
                level: Some(1),
                ..bare.clone()
            },
        ),
        (
            "sessionId",
            WorktreeCompetitorDiff {
                session_id: Some("s-1".into()),
                ..bare.clone()
            },
        ),
        (
            "committed",
            WorktreeCompetitorDiff {
                committed: Some(false),
                ..bare.clone()
            },
        ),
        (
            "sha",
            WorktreeCompetitorDiff {
                sha: Some("c".repeat(40)),
                ..bare.clone()
            },
        ),
        (
            "baseRev",
            WorktreeCompetitorDiff {
                base_rev: Some("a".repeat(40)),
                ..bare.clone()
            },
        ),
    ] {
        assert_conforms("worktree", "competitorDiff", &lane);
        let value = serde_json::to_value(&lane).unwrap();
        assert!(
            value.get(name).is_some(),
            "`{name}` must reach the wire when it is known"
        );
        assert_eq!(
            value.as_object().unwrap().len(),
            5,
            "`{name}` alone is added; the other six stay omitted: {value}"
        );
    }

    // Degenerates are refused rather than shown as an empty provenance: an
    // empty profile or session id is not "unknown", it is a broken record.
    for degenerate in ["profile", "sessionId", "sha", "baseRev"] {
        let mut instance = serde_json::to_value(&bare).unwrap();
        instance[degenerate] = json!("");
        assert_rejected("worktree", "competitorDiff", &instance);
    }
    // The level is the integration level, so the range is the contract's.
    for out_of_range in [0, 5] {
        let mut instance = serde_json::to_value(&bare).unwrap();
        instance["level"] = json!(out_of_range);
        assert_rejected("worktree", "competitorDiff", &instance);
    }
}

/// The dispatch names the session it opened — the other half of the
/// correlation, for whoever dispatched rather than whoever polls the diff.
#[test]
fn a_dispatch_result_names_its_session_and_omits_it_compatibly() {
    let result = WorktreeDispatchResult {
        change: "add-thing".into(),
        task: "1.1".into(),
        agent: "work".into(),
        resolution: DispatchResolution {
            binary: "native-agent".into(),
            source: FleetResolutionSource::Catalog,
            level: 1,
            profile: None,
        },
        worktree: "C:\\repos\\fixture\\.meltemi\\worktrees\\add-thing\\1-1-work".into(),
        committed: false,
        sha: None,
        changed_files: Vec::new(),
        status: TurnStatus::Completed,
        task_ticked: false,
        session_id: None,
        empty_turn: false,
    };
    assert_conforms("worktree", "dispatchResult", &result);
    let before = serde_json::to_value(&result).unwrap();
    assert!(
        before.get("sessionId").is_none(),
        "omitted is omitted: {before}"
    );

    let named = WorktreeDispatchResult {
        session_id: Some("6f1f0a2e-2b0e-4a1c-9f4d-3b1c2d5e6f70".into()),
        ..result.clone()
    };
    assert_conforms("worktree", "dispatchResult", &named);
    let after = serde_json::to_value(&named).unwrap();
    assert_eq!(
        after.as_object().unwrap().len(),
        before.as_object().unwrap().len() + 1,
        "naming the session adds one key and disturbs nothing else"
    );

    // An empty session id names nothing and is refused as such.
    let mut degenerate = after.clone();
    degenerate["sessionId"] = json!("");
    assert_rejected("worktree", "dispatchResult", &degenerate);
}

#[test]
fn checkpoint_conforms() {
    let cp = Checkpoint {
        change: "add-thing".into(),
        task: "1.1".into(),
        agent: "claude".into(),
        git_ref: "refs/meltemi/checkpoints/add-thing/1-1-claude".into(),
        worktree: "C:\\repos\\fixture\\.meltemi\\worktrees\\add-thing\\1-1-claude".into(),
        created_at: TS.into(),
        irreversible: vec!["ran command: npm publish".into()],
    };
    assert_conforms("checkpoint", "checkpoint", &cp);

    assert_conforms(
        "checkpoint",
        "createParams",
        &CheckpointCreateParams {
            project_root: "C:\\repos\\fixture".into(),
            change: "add-thing".into(),
            task: "1.1".into(),
            agent: "claude".into(),
        },
    );
    assert_conforms(
        "checkpoint",
        "createResult",
        &CheckpointCreateResult {
            checkpoint: cp.clone(),
        },
    );

    assert_conforms(
        "checkpoint",
        "listParams",
        &CheckpointListParams {
            project_root: "C:\\repos\\fixture".into(),
            change: Some("add-thing".into()),
        },
    );
    assert_conforms(
        "checkpoint",
        "listResult",
        &CheckpointListResult {
            checkpoints: vec![cp.clone()],
        },
    );
    assert_conforms("checkpoint", "listResult", &CheckpointListResult::default());

    assert_conforms(
        "checkpoint",
        "revertParams",
        &CheckpointRevertParams {
            project_root: "C:\\repos\\fixture".into(),
            change: "add-thing".into(),
            task: "1.1".into(),
            agent: "claude".into(),
            confirm: true,
        },
    );
    // A clean reversion: complete, no irreversibles.
    assert_conforms(
        "checkpoint",
        "revertResult",
        &CheckpointRevertResult {
            reverted: true,
            scope: RevertScope {
                worktree_restored: true,
                complete: true,
                irreversible: vec![],
            },
        },
    );
    // A reversion with an irreversible operation is never complete.
    assert_conforms(
        "checkpoint",
        "revertResult",
        &CheckpointRevertResult {
            reverted: true,
            scope: RevertScope {
                worktree_restored: true,
                complete: false,
                irreversible: vec!["ran command: npm publish".into()],
            },
        },
    );

    assert_conforms(
        "checkpoint",
        "recordOpParams",
        &CheckpointRecordOpParams {
            project_root: "C:\\repos\\fixture".into(),
            change: "add-thing".into(),
            task: "1.1".into(),
            agent: "claude".into(),
            operation: "ran command: npm publish".into(),
        },
    );
    assert_conforms(
        "checkpoint",
        "recordOpResult",
        &CheckpointRecordOpResult { recorded: true },
    );

    // A ref outside the technical namespace is rejected (never a user branch).
    assert_rejected(
        "checkpoint",
        "checkpoint",
        &json!({
            "change": "c", "task": "1.1", "agent": "claude",
            "gitRef": "refs/heads/main", "worktree": "/w", "createdAt": TS,
        }),
    );
}

#[test]
fn commit_task_conforms() {
    assert_conforms(
        "commit",
        "params",
        &CommitTaskParams {
            project_root: "C:\\repos\\fixture".into(),
            change: "add-thing".into(),
            task: "2.1".into(),
            agent: "claude".into(),
            title: "Add the thing".into(),
            body: Some("Implements the thing because the spec asks for it.".into()),
            requirements: vec![TaskRequirement {
                capability: "git-per-task".into(),
                requirement: "Commit atómico por tarea completada".into(),
            }],
            declared_files: vec!["src/thing.rs".into()],
            confirm: true,
        },
    );
    // A preview with no body and no requirements is valid too.
    assert_conforms(
        "commit",
        "params",
        &CommitTaskParams {
            project_root: "C:\\repos\\fixture".into(),
            change: "add-thing".into(),
            task: "2.1".into(),
            agent: "claude".into(),
            title: "Add the thing".into(),
            body: None,
            requirements: vec![],
            declared_files: vec![],
            confirm: false,
        },
    );
    // An applied commit carries its sha.
    assert_conforms(
        "commit",
        "result",
        &CommitTaskResult {
            committed: true,
            message: "Add the thing\n\n(add-thing 2.1)\n\nMeltemi-Task: add-thing/2.1".into(),
            sha: Some("a".repeat(40)),
            changed_files: vec!["src/thing.rs".into()],
            deviations: vec![],
            tree_clean: true,
        },
    );
    // A preview declares no sha and reports predicted deviations.
    assert_conforms(
        "commit",
        "result",
        &CommitTaskResult {
            committed: false,
            message: "Add the thing\n\n(add-thing 2.1)\n\nMeltemi-Task: add-thing/2.1".into(),
            sha: None,
            changed_files: vec!["src/thing.rs".into(), "src/other.rs".into()],
            deviations: vec!["src/other.rs".into()],
            tree_clean: false,
        },
    );
}

#[test]
fn verify_archive_conforms() {
    assert_conforms(
        "verify-archive",
        "verifyParams",
        &SddVerifyParams {
            project_root: "C:\\repos\\fixture".into(),
            change: "add-thing".into(),
        },
    );
    assert_conforms(
        "verify-archive",
        "verifyResult",
        &SddVerifyResult {
            scenarios: vec![
                VerifyScenario {
                    capability: "verify-archive".into(),
                    requirement: "Archivado con fusión atómica".into(),
                    scenario: "Fusión total o nada".into(),
                    status: "linked".into(),
                    note: None,
                },
                VerifyScenario {
                    capability: "verify-archive".into(),
                    requirement: "Archivado con fusión atómica".into(),
                    scenario: "Histórico y proyección".into(),
                    status: "manual".into(),
                    note: Some("verified by hand on staging".into()),
                },
            ],
            verified: 2,
            total: 2,
            complete: true,
        },
    );
    assert_conforms(
        "verify-archive",
        "verifyResult",
        &SddVerifyResult::default(),
    );

    assert_conforms(
        "verify-archive",
        "verifyMarkParams",
        &SddVerifyMarkParams {
            project_root: "C:\\repos\\fixture".into(),
            change: "add-thing".into(),
            scenario: "Fusión total o nada".into(),
            note: "checked manually".into(),
        },
    );
    assert_conforms(
        "verify-archive",
        "verifyMarkResult",
        &SddVerifyMarkResult { marked: true },
    );

    assert_conforms(
        "verify-archive",
        "archiveParams",
        &SddArchiveParams {
            project_root: "C:\\repos\\fixture".into(),
            change: "add-thing".into(),
            confirm: true,
            exceptions: vec![ArchiveException {
                scenario: "Some edge case".into(),
                justification: "covered by manual QA, test pending".into(),
            }],
        },
    );
    assert_conforms(
        "verify-archive",
        "archiveResult",
        &SddArchiveResult {
            capabilities: vec!["verify-archive".into()],
            archived_to: "C:\\repos\\fixture\\.meltemi\\changes\\archive\\2026-07-18-add-thing"
                .into(),
            projection_regenerated: true,
            excepted: vec!["Some edge case".into()],
        },
    );

    // An unknown verification status is rejected.
    assert_rejected(
        "verify-archive",
        "verifyScenario",
        &json!({ "capability": "c", "requirement": "r", "scenario": "s", "status": "maybe" }),
    );
}

#[test]
fn implement_conforms() {
    assert_conforms(
        "implement",
        "params",
        &SddImplementParams {
            project_root: "C:\\repos\\fixture".into(),
            change: "add-thing".into(),
            agent: "claude".into(),
            plan_only: false,
            autonomous: true,
        },
    );
    assert_conforms(
        "implement",
        "result",
        &SddImplementResult {
            mode: "act".into(),
            autonomous: false,
            degraded: Some("no permission rules apply; running supervised".into()),
            tasks: vec![
                ImplementTask {
                    id: "1.1".into(),
                    description: "First task".into(),
                    status: "committed".into(),
                    sha: Some("a".repeat(40)),
                },
                ImplementTask {
                    id: "1.2".into(),
                    description: "Second".into(),
                    status: "already-done".into(),
                    sha: None,
                },
            ],
            committed: vec!["1.1".into()],
        },
    );

    // An unknown task status is rejected.
    assert_rejected(
        "implement",
        "task",
        &json!({ "id": "1.1", "description": "x", "status": "exploded" }),
    );
}

#[test]
fn navigation_conforms() {
    assert_conforms(
        "change",
        "listParams",
        &ChangeListParams {
            project_root: "C:\\repos\\fixture".into(),
            limit: Some(50),
        },
    );
    let info = ChangeInfo {
        name: "flota-multiproveedor".into(),
        archived: false,
        archived_at: None,
        artifacts: ChangeArtifacts {
            proposal: true,
            design: true,
            tasks: true,
            specs: true,
        },
        tasks_done: 3,
        tasks_total: 11,
        review_decided: 0,
        review_total: 4,
        verified: 0,
        verify_total: 8,
        gate_pending: false,
        gate_artifact: None,
    };
    assert_conforms("change", "changeInfo", &info);
    // An archived change carries its date.
    assert_conforms(
        "change",
        "changeInfo",
        &ChangeInfo {
            archived: true,
            archived_at: Some("2026-07-18".into()),
            ..info.clone()
        },
    );
    // A change whose authoring gate awaits names the artifact it is about.
    assert_conforms(
        "change",
        "changeInfo",
        &ChangeInfo {
            gate_pending: true,
            gate_artifact: Some("specs".into()),
            ..info.clone()
        },
    );
    assert_conforms(
        "change",
        "listResult",
        &ChangeListResult {
            changes: vec![info],
        },
    );
    assert_conforms("change", "listResult", &ChangeListResult::default());

    assert_conforms(
        "change",
        "showParams",
        &ChangeShowParams {
            project_root: "C:\\repos\\fixture".into(),
            change: "flota-multiproveedor".into(),
        },
    );
    assert_conforms(
        "change",
        "showResult",
        &ChangeShowResult {
            name: "flota-multiproveedor".into(),
            artifacts: vec![ChangeArtifact {
                name: "proposal".into(),
                content: "## Why\n...".into(),
            }],
            deltas: vec![ChangeDelta {
                capability: "fleet-catalog".into(),
                content: "## ADDED Requirements\n...".into(),
            }],
        },
    );

    assert_conforms(
        "spec",
        "listResult",
        &SpecListResult {
            specs: vec![SpecInfo {
                capability: "fleet-catalog".into(),
                requirements: 5,
                scenarios: 12,
            }],
        },
    );
    assert_conforms(
        "spec",
        "showResult",
        &SpecShowResult {
            capability: "fleet-catalog".into(),
            requirements: vec![SpecRequirement {
                name: "Resolución de agente por sesión".into(),
                description: "El daemon SHALL...".into(),
                scenarios: vec![SpecScenario {
                    name: "Sesión lanza el binario de su id".into(),
                    steps: vec![SpecStep {
                        marker: "when".into(),
                        text: "una sesión se lanza".into(),
                    }],
                }],
            }],
        },
    );
    // An unknown step marker is rejected.
    assert_rejected(
        "spec",
        "specStep",
        &json!({ "marker": "unless", "text": "x" }),
    );

    assert_conforms(
        "validate",
        "params",
        &SddValidateParams {
            project_root: "C:\\repos\\fixture".into(),
            change: Some("flota-multiproveedor".into()),
        },
    );
    assert_conforms(
        "validate",
        "result",
        &SddValidateResult {
            scope: "change".into(),
            target: Some("flota-multiproveedor".into()),
            clean: false,
            diagnostics: vec![ValidateDiagnostic {
                capability: "fleet-catalog".into(),
                location: "spec.md:12".into(),
                message: "modified requirement `X` does not exist".into(),
            }],
        },
    );
    assert_conforms(
        "validate",
        "result",
        &SddValidateResult {
            scope: "living-truth".into(),
            target: None,
            clean: true,
            diagnostics: vec![],
        },
    );
    // An unknown scope is rejected.
    assert_rejected(
        "validate",
        "result",
        &json!({ "scope": "everything", "clean": true, "diagnostics": [] }),
    );
}

#[test]
fn error_data_conforms() {
    assert_conforms(
        "error",
        "errorData",
        &ErrorData {
            kind: "agent_not_detected".into(),
            detail: "The agent `acme-agent` is not detected on this system.".into(),
            remedy: Some("Set agent.command in your meltemi config.".into()),
            candidates: None,
            lever_refused: None,
            subscription_refused: None,
        },
    );
    assert_conforms(
        "error",
        "errorData",
        &ErrorData {
            kind: "not_initialized".into(),
            detail: "Call initialize first.".into(),
            remedy: None,
            candidates: None,
            lever_refused: None,
            subscription_refused: None,
        },
    );
    // A lever refused when its session opened (2007) carries the record the
    // log keeps (modelo-por-opcion-anunciada D4).
    let refused = ErrorData {
        kind: "lever_refused".into(),
        detail: "the agent did not announce `ollama/qwen` for its model option".into(),
        remedy: Some("Ask for one of the announced models.".into()),
        candidates: None,
        lever_refused: Some(LeverRefusal {
            lever: SessionLever::Model,
            requested: "ollama/qwen".into(),
            reason: LeverRefusalReason::NotAValue,
            values: vec!["fast".into(), "slow".into()],
            options: Vec::new(),
            more: 315,
            left: None,
        }),
        subscription_refused: None,
    };
    assert_conforms("error", "errorData", &refused);
    let value = serde_json::to_value(&refused).unwrap();
    assert_eq!(value["leverRefused"]["reason"], "not_a_value");
    assert_eq!(value["leverRefused"]["more"], 315);
    assert!(
        value["leverRefused"].get("options").is_none(),
        "empty lists are omitted"
    );
}

/// A refusal to resolve an agent hands over the fleet instead of a sentence
/// (D7): 2000 and 2001 enriched, no new code.
#[test]
fn resolution_refusals_carry_the_fleet_candidates() {
    let states = [
        FleetInstallState::Ready,
        FleetInstallState::AdapterMissing,
        FleetInstallState::CliMissing,
        FleetInstallState::NotDetected,
        FleetInstallState::NotLaunchable,
    ];
    assert_conforms(
        "error",
        "errorData",
        &ErrorData {
            kind: "agent_command_not_configured".into(),
            detail: "No agent is configured for this project.".into(),
            remedy: Some("Pick one of the detected agents, or set agent.id.".into()),
            candidates: Some(
                states
                    .into_iter()
                    .map(|install_state| AgentCandidate {
                        id: "claude-code".into(),
                        detected: install_state == FleetInstallState::Ready,
                        install_state,
                        remedy: Some("Install the official CLI.".into()),
                        remedy_command: Some("npm i -g @anthropic-ai/claude-code".into()),
                    })
                    .collect(),
            ),
            lever_refused: None,
            subscription_refused: None,
        },
    );
    // A detected candidate needs no remedy at all.
    assert_conforms(
        "error",
        "errorData",
        &ErrorData {
            kind: "agent_not_detected".into(),
            detail: "The agent `acme-agent` is not detected on this system.".into(),
            remedy: Some("Choose a detected agent.".into()),
            candidates: Some(vec![AgentCandidate {
                id: "mock-agent".into(),
                detected: true,
                install_state: FleetInstallState::Ready,
                remedy: None,
                remedy_command: None,
            }]),
            lever_refused: None,
            subscription_refused: None,
        },
    );
    // The fleet was consulted and nothing was found: an answer, not an omission.
    assert_conforms(
        "error",
        "errorData",
        &ErrorData {
            kind: "agent_command_not_configured".into(),
            detail: "No agent is configured and none was detected.".into(),
            remedy: Some("Install one of the supported CLIs.".into()),
            candidates: Some(vec![]),
            lever_refused: None,
            subscription_refused: None,
        },
    );

    // A candidate nobody can act on: no state to show, no choice to offer.
    assert_rejected(
        "error",
        "agentCandidate",
        &json!({ "id": "claude-code", "detected": false }),
    );
    assert_rejected(
        "error",
        "agentCandidate",
        &json!({ "id": "", "detected": true, "installState": "ready" }),
    );
    assert_rejected(
        "error",
        "agentCandidate",
        &json!({ "id": "x", "detected": true, "installState": "probably" }),
    );
}

/// The candidate's install state is the fleet's install state, spelled twice
/// because the harness resolves no cross-file `$ref`. A candidate whose states
/// drifted from `fleet/list` would make the error and the Fleet view disagree,
/// which is exactly what D7 forbids.
#[test]
fn candidate_install_states_are_the_fleets_install_states() {
    assert_eq!(
        schema_doc("fleet")["$defs"]["fleetInstallState"]["enum"],
        schema_doc("error")["$defs"]["agentCandidate"]["properties"]["installState"]["enum"],
        "the error's install states and the fleet's have diverged"
    );
}

#[test]
fn error_codes_match_catalog() {
    let doc = schema_doc("error");
    let catalog: Vec<i64> = doc["$defs"]["errorCode"]["enum"]
        .as_array()
        .expect("errorCode enum")
        .iter()
        .map(|v| v.as_i64().expect("integer code"))
        .collect();
    let constants = [
        error_codes::PROTOCOL_VERSION_UNSUPPORTED,
        error_codes::NOT_INITIALIZED,
        error_codes::SHUTTING_DOWN,
        error_codes::AGENT_COMMAND_NOT_CONFIGURED,
        error_codes::AGENT_NOT_DETECTED,
        error_codes::AGENT_SPAWN_FAILED,
        error_codes::AGENT_HANDSHAKE_FAILED,
        error_codes::SESSION_NOT_FOUND,
        // 2005 was in the constants and NOT in the schema's catalogue: the two
        // had drifted, and this list is what noticed once 2006 joined it.
        error_codes::SUBSCRIPTION_REFUSED,
        error_codes::LEVER_NOT_SUPPORTED,
        error_codes::CONFIG_OPTION_NOT_ANNOUNCED,
        error_codes::CHANGE_ALREADY_EXISTS,
        error_codes::INVALID_IDEA,
        error_codes::PROJECT_ROOT_INVALID,
        error_codes::WORKTREE_UNAVAILABLE,
        error_codes::WORKTREE_REFUSED,
        error_codes::CHECKPOINT_NOT_FOUND,
        error_codes::GIT_COMMIT_FAILED,
        error_codes::VERIFY_INCOMPLETE,
        error_codes::SPEC_MERGE_CONFLICT,
        error_codes::ARTIFACT_NOT_FOUND,
        error_codes::USAGE_QUERY_INVALID,
        // 6xxx opens a domain: identity and mesh. A list somebody has to edit is
        // the point — it is what made 2005's drift visible.
        error_codes::IDENTITY_UNAVAILABLE,
        // 7xxx: what a person consents to about the rules a project brings.
        error_codes::PROJECT_RULES_CHANGED,
    ];
    let mut sorted = constants.to_vec();
    sorted.sort_unstable();
    assert_eq!(
        sorted, catalog,
        "error code constants and schema catalog diverged"
    );
}

/// Negative controls: prove the harness actually rejects non-conforming data.
#[test]
fn harness_rejects_invalid_instances() {
    // Missing required field.
    assert_rejected("initialize", "params", &json!({"protocolVersion": 1}));
    // Wrong name style for the change (must be kebab-case).
    assert_rejected(
        "propose",
        "result",
        &json!({
            "changeName": "Add Dark Mode",
            "proposalPath": "x",
            "status": "completed",
        }),
    );
    // Unknown turn status.
    assert_rejected(
        "propose",
        "result",
        &json!({
            "changeName": "add-dark-mode",
            "proposalPath": "x",
            "status": "exploded",
        }),
    );
    // Bad timestamp format (formats are asserted, not annotated).
    assert_rejected(
        "session-event",
        "sessionEvent",
        &json!({
            "v": 1,
            "ts": "yesterday at noon",
            "type": "prompt_sent",
            "payload": {"text": "hi"},
        }),
    );
    // Unknown session event type.
    assert_rejected(
        "session-event",
        "sessionEvent",
        &json!({
            "v": 1,
            "ts": TS,
            "type": "coffee_break",
            "payload": {},
        }),
    );
    // Permission outcome must carry optionId when selected.
    assert_rejected(
        "permission",
        "result",
        &json!({"outcome": {"outcome": "selected"}}),
    );
    // Integration levels live in 1..=4 (declared scale).
    assert_rejected(
        "fleet",
        "fleetAgent",
        &json!({
            "id": "x",
            "displayName": "X",
            "source": "registry",
            "integrationLevel": 5,
            "detected": false,
            "configured": false,
        }),
    );
    // Unknown catalog source.
    assert_rejected(
        "fleet",
        "fleetAgent",
        &json!({
            "id": "x",
            "displayName": "X",
            "source": "marketplace",
            "integrationLevel": 1,
            "detected": false,
            "configured": false,
        }),
    );
    // The registry version is mandatory.
    assert_rejected("fleet", "result", &json!({ "agents": [] }));
}

/// The catalog row's linkability datum (vincular-suscripciones D3): additive,
/// omissible, and byte-identical when omitted — the variable NAME only.
#[test]
fn a_fleet_row_may_declare_its_auth_context_variable() {
    let bare = FleetAgent {
        model: None,
        effort: None,
        id: "provider-a".into(),
        display_name: "Provider A".into(),
        source: FleetAgentSource::Registry,
        integration_level: 1,
        verified_level: None,
        verified_at: None,
        verified_version: None,
        mcp_support: false,
        detected: false,
        binary_path: None,
        configured: false,
        underlying_agent: None,
        layers: Vec::new(),
        install_state: None,
        remedy: None,
        remedy_command: None,
        legal_status: None,
        legal_note: None,
        auth_context_var: None,
        origin: None,
        context_vars: Vec::new(),
    };
    let declared = FleetAgent {
        model: None,
        effort: None,
        auth_context_var: Some("PROVIDER_CONTEXT_DIR".into()),
        ..bare.clone()
    };
    assert_conforms("fleet", "fleetAgent", &declared);
    assert_conforms("fleet", "fleetAgent", &bare);
    // Omitted serializes exactly as before the field existed.
    let value = serde_json::to_value(&bare).unwrap();
    assert!(
        value.get("authContextVar").is_none(),
        "omission must leave no key behind: {value:#}"
    );
    // An empty variable name is a broken record, not an unknown.
    let mut broken = serde_json::to_value(&declared).unwrap();
    broken["authContextVar"] = serde_json::json!("");
    assert_rejected("fleet", "fleetAgent", &broken);
}

/// The version a level was verified against (codex-al-dia design D11):
/// additive, omissible, and never empty.
#[test]
fn a_fleet_row_names_the_version_its_level_was_verified_against() {
    // Scenario: El catálogo nombra la versión medida
    let verified = FleetAgent {
        model: None,
        effort: None,
        id: "codex-cli".into(),
        display_name: "Codex CLI".into(),
        source: FleetAgentSource::Registry,
        integration_level: 2,
        verified_level: Some(2),
        verified_at: Some("2026-09-24T12:00:00Z".into()),
        verified_version: Some("0.156.1".into()),
        mcp_support: false,
        detected: true,
        binary_path: None,
        configured: false,
        underlying_agent: None,
        layers: Vec::new(),
        install_state: None,
        remedy: None,
        remedy_command: None,
        legal_status: None,
        legal_note: None,
        auth_context_var: None,
        origin: None,
        context_vars: Vec::new(),
    };
    assert_conforms("fleet", "fleetAgent", &verified);
    let value = serde_json::to_value(&verified).unwrap();
    assert_eq!(value["verifiedVersion"], "0.156.1");

    let unmeasured = FleetAgent {
        verified_version: None,
        ..verified.clone()
    };
    assert_conforms("fleet", "fleetAgent", &unmeasured);
    assert!(
        serde_json::to_value(&unmeasured)
            .unwrap()
            .get("verifiedVersion")
            .is_none(),
        "omission leaves no key behind"
    );
    let mut empty = value;
    empty["verifiedVersion"] = serde_json::json!("");
    assert_rejected("fleet", "fleetAgent", &empty);
}

/// The subscription link/unlink contract (vincular-suscripciones design D5):
/// the composed gesture travels whole, refusal shapes are the error contract's
/// concern, and the kebab name rule is the schema's own word.
#[test]
fn subscription_link_and_unlink_conform() {
    assert_conforms(
        "subscription",
        "linkParams",
        &SubscriptionLinkParams {
            agent: "provider-a".into(),
            name: Some("work".into()),
            ..Default::default()
        },
    );
    let gesture = LoginGesture {
        var: "PROVIDER_CONTEXT_DIR".into(),
        value: r"C:\Users\u\AppData\Roaming\meltemi\data\subscriptions\work".into(),
        hint: "provider login".into(),
        posix:
            "PROVIDER_CONTEXT_DIR=/home/u/.local/share/meltemi/subscriptions/work provider login"
                .into(),
        powershell: r#"$env:PROVIDER_CONTEXT_DIR = "C:\...\work"; provider login"#.into(),
    };
    assert_conforms(
        "subscription",
        "linkResult",
        &SubscriptionLinkResult {
            profile: "work".into(),
            agent: "provider-a".into(),
            gesture,
            label: None,
            reuses_context_dir: false,
            dry_run: false,
        },
    );
    assert_conforms(
        "subscription",
        "unlinkParams",
        &SubscriptionUnlinkParams {
            name: "work".into(),
        },
    );
    assert_conforms(
        "subscription",
        "unlinkResult",
        &SubscriptionUnlinkResult {
            profile: "work".into(),
            context_dir: r"C:\Users\u\AppData\Roaming\meltemi\data\subscriptions\work".into(),
        },
    );

    // The name is a directory-safe kebab component, by schema: no separators,
    // no uppercase, no spaces — the daemon refuses them before any directory
    // exists, and the schema says so first.
    for bad in ["Work", "wo rk", "wo/rk", r"wo\rk", "..", "-work", "work-"] {
        assert_rejected(
            "subscription",
            "linkParams",
            &serde_json::json!({ "agent": "provider-a", "name": bad }),
        );
    }
    // A gesture with an empty variable is a broken record, not an unknown.
    assert_rejected(
        "subscription",
        "linkResult",
        &serde_json::json!({
            "profile": "work",
            "agent": "provider-a",
            "gesture": { "var": "", "value": "x", "hint": "h", "posix": "p", "powershell": "w" }
        }),
    );
}

/// What `subscription/link` required and answered before free names
/// (vincular-suscripciones), frozen here: the older side of every case below.
fn link_contract_before_free_names(def: &str) -> jsonschema::Validator {
    let schema = json!({
        "$schema": "https://json-schema.org/draft/2020-12/schema",
        "$ref": format!("#/$defs/{def}"),
        "$defs": {
            "linkParams": {
                "type": "object",
                "required": ["agent", "name"],
                "properties": {
                    "agent": { "type": "string", "minLength": 1 },
                    "name": { "type": "string", "minLength": 1, "pattern": "^[a-z0-9]+(-[a-z0-9]+)*$" },
                    "contextVar": { "type": "string", "pattern": "^[A-Z][A-Z0-9_]{0,79}$" }
                }
            },
            "loginGesture": {
                "type": "object",
                "required": ["var", "value", "hint", "posix", "powershell"]
            },
            "linkResult": {
                "type": "object",
                "required": ["profile", "agent", "gesture"],
                "properties": {
                    "profile": { "type": "string", "minLength": 1 },
                    "agent": { "type": "string", "minLength": 1 },
                    "gesture": { "$ref": "#/$defs/loginGesture" }
                }
            }
        }
    });
    jsonschema::options()
        .build(&schema)
        .expect("the frozen contract compiles")
}

fn link_gesture() -> LoginGesture {
    LoginGesture {
        var: "PROVIDER_CONTEXT_DIR".into(),
        value: "/home/u/.local/share/meltemi/subscriptions/cuenta-del-trabajo".into(),
        hint: "provider login".into(),
        posix: "PROVIDER_CONTEXT_DIR='/home/u/ctx' provider login".into(),
        powershell: "$env:PROVIDER_CONTEXT_DIR = '/home/u/ctx'; provider login".into(),
    }
}

/// A configuration is linked by a free name, and the identifier is the daemon's
/// to derive (flota-en-arbol design D4). `name` is still the identifier, and it
/// is still accepted alone.
// Scenario: El contrato conserva sus nombres
#[test]
fn a_configuration_is_linked_by_a_free_name_or_by_its_identifier() {
    // The free name alone, as a new surface sends it.
    let by_label = SubscriptionLinkParams {
        agent: "provider-a".into(),
        label: Some("Cuenta del trabajo".into()),
        ..Default::default()
    };
    assert_conforms("subscription", "linkParams", &by_label);
    let wire = serde_json::to_value(&by_label).unwrap();
    assert!(
        wire.get("name").is_none() && wire.get("dryRun").is_none(),
        "what was not chosen is not sent: {wire}"
    );

    // The query that creates nothing, and the name with the identifier fixed.
    assert_conforms(
        "subscription",
        "linkParams",
        &SubscriptionLinkParams {
            dry_run: true,
            ..by_label.clone()
        },
    );
    assert_conforms(
        "subscription",
        "linkParams",
        &SubscriptionLinkParams {
            name: Some("trabajo".into()),
            ..by_label.clone()
        },
    );

    // Quotes, a backslash, accents and an emoji are a name; a line break, an
    // empty string and sixty-one characters are not.
    for label in [r#"El "equipo" de C:\trabajo"#, "Ñandú 2 🚀", "it's mine"] {
        assert_conforms(
            "subscription",
            "linkParams",
            &json!({ "agent": "provider-a", "label": label }),
        );
    }
    for bad in ["", "dos\nlíneas", "tab\tulado", &"x".repeat(61)] {
        assert_rejected(
            "subscription",
            "linkParams",
            &json!({ "agent": "provider-a", "label": bad }),
        );
    }
    assert_conforms(
        "subscription",
        "linkParams",
        &json!({ "agent": "provider-a", "label": "ñ".repeat(60) }),
    );
    // Neither a name nor an identifier is not a link.
    assert_rejected(
        "subscription",
        "linkParams",
        &json!({ "agent": "provider-a" }),
    );

    // The answer says the identifier, the name, and what it found.
    let answer = SubscriptionLinkResult {
        profile: "cuenta-del-trabajo".into(),
        agent: "provider-a".into(),
        gesture: link_gesture(),
        label: Some("Cuenta del trabajo".into()),
        reuses_context_dir: true,
        dry_run: true,
    };
    assert_conforms("subscription", "linkResult", &answer);
    let wire = serde_json::to_value(&answer).unwrap();
    assert_eq!(wire["reusesContextDir"], true);
    assert_eq!(wire["dryRun"], true);
    let created = SubscriptionLinkResult {
        reuses_context_dir: false,
        dry_run: false,
        ..answer
    };
    let wire = serde_json::to_value(&created).unwrap();
    assert!(
        wire.get("dryRun").is_none() && wire.get("reusesContextDir").is_none(),
        "a real link of a fresh directory says neither: {wire}"
    );
}

/// The two directions of an upgrade that does not happen everywhere at once.
// Scenario: Un cliente anterior sigue vinculando con el identificador
// Scenario: El contrato conserva sus nombres
#[test]
fn linking_holds_between_a_client_and_a_daemon_of_different_ages() {
    // An older client against this daemon: what it sends is still a link, and
    // it reads here as the identifier with no free name.
    let from_older = json!({ "agent": "provider-a", "name": "work" });
    assert!(link_contract_before_free_names("linkParams").is_valid(&from_older));
    assert_conforms("subscription", "linkParams", &from_older);
    let read: SubscriptionLinkParams = serde_json::from_value(from_older).unwrap();
    assert_eq!(read.name.as_deref(), Some("work"));
    assert_eq!(read.label, None);
    assert!(!read.dry_run, "an older client never asks without doing");

    // And what this daemon answers still has everything that client requires.
    let answer = serde_json::to_value(SubscriptionLinkResult {
        profile: "work".into(),
        agent: "provider-a".into(),
        gesture: link_gesture(),
        label: Some("work".into()),
        reuses_context_dir: true,
        dry_run: false,
    })
    .unwrap();
    assert!(
        link_contract_before_free_names("linkResult").is_valid(&answer),
        "the answer keeps profile, agent and gesture: {answer}"
    );

    // This client against an older daemon: its answer has no name of its own
    // and says nothing about the directory, and both read as their absence.
    let from_older_daemon = json!({
        "profile": "work",
        "agent": "provider-a",
        "gesture": serde_json::to_value(link_gesture()).unwrap(),
    });
    assert_conforms("subscription", "linkResult", &from_older_daemon);
    let read: SubscriptionLinkResult = serde_json::from_value(from_older_daemon).unwrap();
    assert_eq!(read.label, None);
    assert!(!read.reuses_context_dir && !read.dry_run);

    // A free name, or a query, sent to a daemon that knows neither carries no
    // `name`, so that daemon refuses the request instead of creating a link
    // nobody asked for: an older daemon would ignore `dryRun`.
    let query = serde_json::to_value(SubscriptionLinkParams {
        agent: "provider-a".into(),
        label: Some("Cuenta del trabajo".into()),
        dry_run: true,
        ..Default::default()
    })
    .unwrap();
    assert!(
        !link_contract_before_free_names("linkParams").is_valid(&query),
        "an older daemon does not take this for a link: {query}"
    );
}

/// Renaming changes the name a surface shows and nothing else (flota-en-arbol
/// design D4): the answer carries the identifier that was asked for.
// Scenario: Renombrar conserva el identificador y la carpeta
#[test]
fn subscription_rename_conforms() {
    assert_eq!(methods::SUBSCRIPTION_RENAME, "subscription/rename");
    assert_conforms(
        "subscription",
        "renameParams",
        &SubscriptionRenameParams {
            name: "trabajo".into(),
            label: "Cliente «A»".into(),
        },
    );
    assert_conforms(
        "subscription",
        "renameResult",
        &SubscriptionRenameResult {
            profile: "trabajo".into(),
            agent: "provider-a".into(),
            label: "Cliente «A»".into(),
        },
    );
    // The new name follows the rules of a free name, by schema.
    for bad in ["", "dos\nlíneas", &"x".repeat(61)] {
        assert_rejected(
            "subscription",
            "renameParams",
            &json!({ "name": "trabajo", "label": bad }),
        );
    }
    // Both halves are required: a rename without a name is not a rename.
    assert_rejected(
        "subscription",
        "renameParams",
        &json!({ "name": "trabajo" }),
    );
    assert_rejected(
        "subscription",
        "renameParams",
        &json!({ "label": "Cliente A" }),
    );
    assert_rejected(
        "subscription",
        "renameResult",
        &json!({ "profile": "trabajo", "agent": "provider-a" }),
    );
}

/// Every reason a subscription is refused for, with its word on the wire and
/// the field it is about. One case each (flota-en-arbol design D5).
const SUBSCRIPTION_REFUSALS: [(SubscriptionRefusalReason, &str, Option<&str>); 11] = [
    (
        SubscriptionRefusalReason::LabelEmpty,
        "label_empty",
        Some("label"),
    ),
    (
        SubscriptionRefusalReason::LabelTooLong,
        "label_too_long",
        Some("label"),
    ),
    (
        SubscriptionRefusalReason::LabelInvalid,
        "label_invalid",
        Some("label"),
    ),
    (
        SubscriptionRefusalReason::LabelTaken,
        "label_taken",
        Some("label"),
    ),
    (
        SubscriptionRefusalReason::NameInvalid,
        "name_invalid",
        Some("name"),
    ),
    (
        SubscriptionRefusalReason::NameTaken,
        "name_taken",
        Some("name"),
    ),
    (
        SubscriptionRefusalReason::ContextVarRequired,
        "context_var_required",
        Some("contextVar"),
    ),
    (
        SubscriptionRefusalReason::ContextVarInvalid,
        "context_var_invalid",
        Some("contextVar"),
    ),
    (
        SubscriptionRefusalReason::AgentUnknown,
        "agent_unknown",
        None,
    ),
    (SubscriptionRefusalReason::HandWritten, "hand_written", None),
    (SubscriptionRefusalReason::NotFound, "not_found", None),
];

/// What an error carried before the reason travelled as data, frozen: the
/// older side of the cases below.
fn error_data_before_reasons() -> jsonschema::Validator {
    let schema = json!({
        "$schema": "https://json-schema.org/draft/2020-12/schema",
        "type": "object",
        "required": ["kind", "detail"],
        "properties": {
            "kind": { "type": "string", "pattern": "^[a-z][a-z0-9_]*$" },
            "detail": { "type": "string" },
            "remedy": { "type": "string" }
        }
    });
    jsonschema::options()
        .build(&schema)
        .expect("the frozen contract compiles")
}

// Scenario: El nombre vacío nombra su campo
// Scenario: La prosa se conserva para quien no conoce el motivo
#[test]
fn a_subscription_refusal_says_its_reason_and_its_field_as_data() {
    for (reason, word, field) in SUBSCRIPTION_REFUSALS {
        let data = ErrorData {
            kind: "subscription_refused".into(),
            detail: format!("what went wrong ({word})"),
            remedy: Some("what to do instead".into()),
            candidates: None,
            lever_refused: None,
            subscription_refused: Some(reason.into()),
        };
        assert_conforms("error", "errorData", &data);
        let wire = serde_json::to_value(&data).unwrap();
        assert_eq!(wire["subscriptionRefused"]["reason"], word);
        match field {
            Some(name) => assert_eq!(wire["subscriptionRefused"]["field"], name, "{word}"),
            None => assert!(
                wire["subscriptionRefused"].get("field").is_none(),
                "{word} is about no field, and says none"
            ),
        }
        // The prose is still there, and it is all an older client needs.
        assert_eq!(wire["kind"], "subscription_refused");
        assert_eq!(wire["detail"], format!("what went wrong ({word})"));
        assert_eq!(wire["remedy"], "what to do instead");
        assert!(
            error_data_before_reasons().is_valid(&wire),
            "an older client still reads this error: {wire}"
        );
        // And it reads back as what was sent.
        let read: ErrorData = serde_json::from_value(wire).unwrap();
        assert_eq!(read.subscription_refused, Some(reason.into()));
    }

    // The list above is the schema's list: a reason added to one and not to
    // the other fails here, not in front of a person.
    let schema = schema_doc("error");
    let in_schema: Vec<&str> =
        schema["$defs"]["subscriptionRefusal"]["properties"]["reason"]["enum"]
            .as_array()
            .expect("the reasons are an enum")
            .iter()
            .map(|word| word.as_str().expect("a string"))
            .collect();
    let in_rust: Vec<&str> = SUBSCRIPTION_REFUSALS
        .iter()
        .map(|(_, word, _)| *word)
        .collect();
    assert_eq!(in_schema, in_rust);
    let description = schema["$defs"]["subscriptionRefusal"]["properties"]["reason"]["description"]
        .as_str()
        .unwrap();
    for word in &in_rust {
        assert!(
            description.contains(&format!("{word}:")),
            "the schema says what `{word}` means"
        );
    }

    // By schema, a reason is one of those and a refusal always has one.
    assert_rejected(
        "error",
        "errorData",
        &json!({ "kind": "subscription_refused", "detail": "d", "subscriptionRefused": { "reason": "because" } }),
    );
    assert_rejected(
        "error",
        "errorData",
        &json!({ "kind": "subscription_refused", "detail": "d", "subscriptionRefused": { "field": "label" } }),
    );
}

/// A client and a daemon of different ages, around a refusal.
// Scenario: La prosa se conserva para quien no conoce el motivo
#[test]
fn a_refusal_holds_between_a_client_and_a_daemon_of_different_ages() {
    // An older daemon sends the prose alone: it reads here with no reason, and
    // the surface shows the prose, which is what it did before.
    let from_older = json!({
        "kind": "subscription_refused",
        "detail": "`Not A Name` is not a valid link name",
        "remedy": "Use kebab-case: lowercase letters, digits and single hyphens."
    });
    assert_conforms("error", "errorData", &from_older);
    let read: ErrorData = serde_json::from_value(from_older).unwrap();
    assert_eq!(read.subscription_refused, None);
    assert!(read.remedy.is_some());

    // A newer daemon sends a reason, and a field, this build has never heard
    // of: the error still reads, with its prose, instead of failing whole.
    let from_newer = json!({
        "kind": "subscription_refused",
        "detail": "the key is not in the vault",
        "remedy": "Store it first.",
        "subscriptionRefused": { "reason": "key_missing", "field": "keyName" }
    });
    let read: ErrorData = serde_json::from_value(from_newer).unwrap();
    assert_eq!(read.detail, "the key is not in the vault");
    let refusal = read.subscription_refused.expect("the refusal is kept");
    assert_eq!(refusal.reason, SubscriptionRefusalReason::Unknown);
    assert_eq!(refusal.field, Some(SubscriptionRefusalField::Unknown));
    assert_eq!(refusal.reason.field(), None);

    // What this build does not know it never sends.
    assert!(serde_json::to_value(SubscriptionRefusalReason::Unknown).is_err());
    assert!(serde_json::to_value(SubscriptionRefusalField::Unknown).is_err());
}

/// A catalog row as `fleet/list` required it before a configuration said its
/// origin (flota-por-suscripcion), frozen: the older side of the cases below.
fn fleet_row_before_origins() -> jsonschema::Validator {
    let schema = json!({
        "$schema": "https://json-schema.org/draft/2020-12/schema",
        "type": "object",
        "required": ["id", "displayName", "source", "integrationLevel", "detected", "configured"],
        "properties": {
            "id": { "type": "string", "minLength": 1 },
            "displayName": { "type": "string", "minLength": 1 },
            "source": { "type": "string", "enum": ["registry", "custom", "profile"] },
            "integrationLevel": { "type": "integer", "minimum": 1, "maximum": 4 },
            "detected": { "type": "boolean" },
            "configured": { "type": "boolean" },
            "underlyingAgent": { "type": "string", "minLength": 1 }
        }
    });
    jsonschema::options()
        .build(&schema)
        .expect("the frozen contract compiles")
}

fn profile_row(origin: Option<FleetProfileOrigin>) -> FleetAgent {
    FleetAgent {
        id: "trabajo".into(),
        display_name: "Cuenta del trabajo".into(),
        source: FleetAgentSource::Profile,
        integration_level: 2,
        verified_level: None,
        verified_at: None,
        verified_version: None,
        mcp_support: true,
        detected: true,
        binary_path: None,
        configured: false,
        underlying_agent: Some("claude-code".into()),
        layers: Vec::new(),
        install_state: Some(FleetInstallState::Ready),
        remedy: None,
        remedy_command: None,
        legal_status: None,
        legal_note: None,
        auth_context_var: None,
        model: None,
        effort: None,
        context_vars: if origin.is_some() {
            vec!["CLAUDE_CONFIG_DIR".into()]
        } else {
            Vec::new()
        },
        origin,
    }
}

/// `fleet/list` says where each configuration was declared, and shows it by its
/// free name (flota-en-arbol design D8).
// Scenario: Una creada desde Meltemi se declara gestionada
// Scenario: La que declara un proyecto no se confunde con la del usuario
// Scenario: El contrato conserva sus nombres
#[test]
fn a_profile_row_declares_its_origin_and_an_older_client_still_reads_it() {
    for (origin, word) in [
        (FleetProfileOrigin::Managed, "managed"),
        (FleetProfileOrigin::User, "user"),
        (FleetProfileOrigin::Project, "project"),
    ] {
        let row = profile_row(Some(origin));
        assert_conforms("fleet", "fleetAgent", &row);
        let wire = serde_json::to_value(&row).unwrap();
        assert_eq!(wire["origin"], word);
        assert_eq!(wire["contextVars"], json!(["CLAUDE_CONFIG_DIR"]));
        // The identifier is still in `id` and the name in `displayName`: an
        // older client reads this row as it read every profile row.
        assert_eq!(wire["id"], "trabajo");
        assert_eq!(wire["displayName"], "Cuenta del trabajo");
        assert!(
            fleet_row_before_origins().is_valid(&wire),
            "an older client still reads this row: {wire}"
        );
    }
    // The three words are the schema's three.
    let schema = schema_doc("fleet");
    assert_eq!(
        schema["$defs"]["fleetProfileOrigin"]["enum"],
        json!(["managed", "user", "project"])
    );

    // A row from an older daemon says neither, and both read as their absence.
    let older = serde_json::to_value(profile_row(None)).unwrap();
    assert!(older.get("origin").is_none() && older.get("contextVars").is_none());
    assert_conforms("fleet", "fleetAgent", &older);
    let read: FleetAgent = serde_json::from_value(older).unwrap();
    assert_eq!(read.origin, None);
    assert!(read.context_vars.is_empty());

    // An origin a newer daemon learns does not break the whole catalog here.
    let mut newer = serde_json::to_value(profile_row(Some(FleetProfileOrigin::User))).unwrap();
    newer["origin"] = json!("team_vault");
    let read: FleetAgent = serde_json::from_value(newer.clone()).unwrap();
    assert_eq!(read.origin, Some(FleetProfileOrigin::Unknown));
    assert_eq!(read.display_name, "Cuenta del trabajo");
    assert!(serde_json::to_value(FleetProfileOrigin::Unknown).is_err());
    // By schema it is not an origin, and a variable has a name.
    assert_rejected("fleet", "fleetAgent", &newer);
    let mut nameless = serde_json::to_value(profile_row(Some(FleetProfileOrigin::User))).unwrap();
    nameless["contextVars"] = json!([""]);
    assert_rejected("fleet", "fleetAgent", &nameless);
}

/// A session carries the name its configuration goes by today, beside the
/// identifier it ran under (flota-en-arbol design D10).
// Scenario: La lista trae el nombre vigente
// Scenario: Una configuración que ya no existe deja el identificador
#[test]
fn a_session_carries_the_name_of_its_configuration() {
    let named = SessionInfo {
        mode: None,
        model: None,
        effort: None,
        session_id: "sess-1".into(),
        agent_command: vec!["mock-agent".into()],
        project_root: "C:\\repos\\fixture".into(),
        state: SessionState::Ended,
        level: 1,
        final_status: Some(TurnStatus::Completed),
        started_at: "2026-07-11T12:00:00Z".into(),
        ended_at: Some("2026-07-11T12:05:00Z".into()),
        resumable: false,
        agent_id: Some("claude-code".into()),
        profile: Some("trabajo".into()),
        profile_label: Some("Cliente A".into()),
        title: None,
        conversation_id: None,
        continuity: None,
    };
    assert_conforms("session-list", "sessionInfo", &named);
    let wire = serde_json::to_value(&named).unwrap();
    assert_eq!(wire["profile"], "trabajo");
    assert_eq!(wire["profileLabel"], "Cliente A");

    // The configuration is gone: the identifier stays and no name is sent.
    let gone = SessionInfo {
        profile_label: None,
        ..named.clone()
    };
    assert_conforms("session-list", "sessionInfo", &gone);
    let wire = serde_json::to_value(&gone).unwrap();
    assert_eq!(wire["profile"], "trabajo");
    assert!(
        wire.get("profileLabel").is_none(),
        "an absent name is omitted, never sent as null: {wire}"
    );
    // Which is byte for byte what an older daemon sends, and it reads here.
    let read: SessionInfo = serde_json::from_value(wire).unwrap();
    assert_eq!(read.profile_label, None);
    assert_eq!(read.profile.as_deref(), Some("trabajo"));
    // An empty name is a broken record, not an unknown.
    let mut empty = serde_json::to_value(&named).unwrap();
    empty["profileLabel"] = json!("");
    assert_rejected("session-list", "sessionInfo", &empty);
}

#[test]
fn change_workspace_conforms() {
    // The default ask: no branch, no unique — the shape every caller sends.
    let plain = ChangeWorkspaceParams {
        project_root: "C:/repos/fixture".into(),
        change: "rama-por-change".into(),
        branch: None,
        unique: false,
    };
    assert_conforms("workspace", "workspaceParams", &plain);
    let wire = serde_json::to_string(&plain).unwrap();
    assert!(
        !wire.contains("branch") && !wire.contains("unique"),
        "a caller that chooses nothing sends exactly the plain shape: {wire}"
    );

    // Naming the branch is consent (D4); present and conformant.
    assert_conforms(
        "workspace",
        "workspaceParams",
        &ChangeWorkspaceParams {
            branch: Some("hotfix-x".into()),
            ..plain.clone()
        },
    );
    // A unique workshop; also alone.
    assert_conforms(
        "workspace",
        "workspaceParams",
        &ChangeWorkspaceParams {
            unique: true,
            ..plain.clone()
        },
    );
    // Both at once means nothing, and the SCHEMA is what refuses it, so a
    // client in any language is refused the same way.
    assert_rejected(
        "workspace",
        "workspaceParams",
        &json!({
            "projectRoot": "C:/repos/fixture",
            "change": "rama-por-change",
            "branch": "hotfix-x",
            "unique": true,
        }),
    );

    assert_conforms(
        "workspace",
        "workspaceResult",
        &ChangeWorkspaceResult {
            change: "rama-por-change".into(),
            branch: "rama-por-change".into(),
            path: "C:/repos/fixture/.meltemi/worktrees/rama-por-change/workspace".into(),
            reencountered: false,
            base_branch: "main".into(),
        },
    );
}

#[test]
fn change_land_conforms() {
    // The preview: no confirm, no branch — the default shape.
    let preview = ChangeLandParams {
        project_root: "C:/repos/fixture".into(),
        change: "rama-por-change".into(),
        branch: None,
        confirm: false,
    };
    assert_conforms("workspace", "landParams", &preview);
    let wire = serde_json::to_string(&preview).unwrap();
    assert!(
        !wire.contains("confirm") && !wire.contains("branch"),
        "the preview sends exactly the plain shape: {wire}"
    );
    // Confirmed, on a named branch: both optionals present together are fine —
    // unlike workspace, land's options compose.
    assert_conforms(
        "workspace",
        "landParams",
        &ChangeLandParams {
            branch: Some("rama-por-change-3f2a".into()),
            confirm: true,
            ..preview.clone()
        },
    );

    // The preview result: commits and files, nothing landed, no merge sha.
    let previewed = ChangeLandResult {
        change: "rama-por-change".into(),
        branch: "rama-por-change".into(),
        base_branch: "main".into(),
        commits: vec![LandCommit {
            sha: "046b9d3".into(),
            title: "Plan the workshop Meltemi lacks".into(),
        }],
        files: vec![".meltemi/changes/rama-por-change/proposal.md".into()],
        landed: false,
        merge_sha: None,
    };
    assert_conforms("workspace", "landResult", &previewed);
    assert!(
        !serde_json::to_string(&previewed)
            .unwrap()
            .contains("mergeSha"),
        "a preview carries no merge commit"
    );
    // The landed result carries it.
    assert_conforms(
        "workspace",
        "landResult",
        &ChangeLandResult {
            landed: true,
            merge_sha: Some("a1b2c3d".into()),
            ..previewed
        },
    );
}

/// The rules a repository brings, and what a person does with them on this
/// machine (reglas-de-un-repositorio-ajeno D5, D6).
#[test]
fn the_rules_a_project_brings_conform() {
    let rule = |effect: PermissionRuleEffect, command: Option<&str>| PermissionRule {
        effect,
        tool: Some("execute".into()),
        exact: false,
        command_prefix: command.map(Into::into),
        path_prefix: None,
        scope: PermissionRuleScope::Project,
    };
    let npm = rule(PermissionRuleEffect::Allow, Some("npm test"));
    let every = rule(PermissionRuleEffect::Allow, None);
    let push = rule(PermissionRuleEffect::Deny, Some("git push"));
    assert_conforms(
        "permission",
        "projectRulesParams",
        &PermissionProjectRulesParams {
            project_root: "C:\\repos\\scheduled".into(),
        },
    );
    let listing = PermissionProjectRulesResult {
        project_root: "C:\\repos\\scheduled".into(),
        file: "C:\\repos\\scheduled\\.meltemi\\permissions.toml".into(),
        exists: true,
        rules: vec![
            ProjectRule {
                number: 1,
                rule: npm.clone(),
                state: ProjectRuleState::Waiting,
                broad: false,
                new: true,
                accepted_at: None,
            },
            ProjectRule {
                number: 2,
                rule: every.clone(),
                state: ProjectRuleState::Waiting,
                broad: true,
                new: false,
                accepted_at: None,
            },
            ProjectRule {
                number: 3,
                rule: push.clone(),
                state: ProjectRuleState::Restriction,
                broad: false,
                new: false,
                accepted_at: None,
            },
            ProjectRule {
                number: 4,
                rule: rule(PermissionRuleEffect::Allow, Some("cargo test")),
                state: ProjectRuleState::Accepted,
                broad: false,
                new: false,
                accepted_at: Some(TS.into()),
            },
        ],
        gone: vec![GoneRule {
            rule: rule(PermissionRuleEffect::Allow, Some("make")),
            accepted_at: TS.into(),
        }],
        fingerprint: "4f1c9a2e00c0ffee".into(),
        waiting: 2,
        new: 1,
        diagnostics: vec!["rule #5: unknown effect `maybe`; skipped".into()],
    };
    assert_conforms("permission", "projectRulesResult", &listing);
    let value = serde_json::to_value(&listing).unwrap();
    assert_eq!(value["rules"][0]["state"], "waiting");
    assert_eq!(value["rules"][1]["broad"], true);
    assert!(value["rules"][0].get("broad").is_none(), "absent means no");
    let empty = PermissionProjectRulesResult {
        exists: false,
        rules: vec![],
        gone: vec![],
        waiting: 0,
        new: 0,
        diagnostics: vec![],
        ..listing.clone()
    };
    assert_conforms("permission", "projectRulesResult", &empty);
    for action in [
        ProjectRulesAction::Accept,
        ProjectRulesAction::Leave,
        ProjectRulesAction::Withdraw,
    ] {
        assert_conforms(
            "permission",
            "acceptRulesParams",
            &PermissionAcceptRulesParams {
                project_root: "C:\\repos\\scheduled".into(),
                fingerprint: listing.fingerprint.clone(),
                action,
                rules: vec![npm.clone()],
            },
        );
    }
    assert_conforms(
        "permission",
        "acceptRulesParams",
        &PermissionAcceptRulesParams {
            project_root: "/repo".into(),
            fingerprint: "0123456789abcdef".into(),
            action: ProjectRulesAction::Accept,
            rules: vec![],
        },
    );
    assert_conforms(
        "permission",
        "acceptRulesResult",
        &PermissionAcceptRulesResult {
            listing: listing.clone(),
            accepted: vec![npm.clone()],
            left: vec![],
            withdrawn: vec![],
            sessions: 2,
            resolved: 1,
        },
    );
    // The fingerprint that no longer matches: refused with its own code, and
    // the refusal carries what to do.
    let changed = ErrorData {
        kind: "project_rules_changed".into(),
        detail: "the rules file says something else than the listing with that fingerprint".into(),
        remedy: Some("Read the rules again with permission/project-rules.".into()),
        candidates: None,
        lever_refused: None,
        subscription_refused: None,
    };
    assert_conforms("error", "errorData", &changed);
    let catalog = schema_doc("error");
    assert_eq!(
        catalog["$defs"]["errorCode"]["x-catalog"]["7000"]["kind"],
        "project_rules_changed"
    );
    assert_eq!(error_codes::PROJECT_RULES_CHANGED, 7000);
    // What is not the contract is refused.
    for bad in [
        json!({ "projectRoot": "/r", "fingerprint": "x", "action": "trust" }),
        json!({ "projectRoot": "/r", "action": "accept" }),
        json!({ "projectRoot": "", "fingerprint": "x", "action": "accept" }),
    ] {
        assert_rejected("permission", "acceptRulesParams", &bad);
    }
    let mut wrong = serde_json::to_value(&listing).unwrap();
    wrong["fingerprint"] = json!("4F1C");
    assert_rejected("permission", "projectRulesResult", &wrong);
    let mut wrong = serde_json::to_value(&listing).unwrap();
    wrong["rules"][0]["state"] = json!("trusted");
    assert_rejected("permission", "projectRulesResult", &wrong);

    // The waiting entry names the rule that would have granted it.
    let pending = PendingPermission {
        request_id: "perm-1".into(),
        session_id: "s-1".into(),
        tool: "execute".into(),
        summary: "npm test".into(),
        options: vec![PermissionOption {
            option_id: "allow".into(),
            name: "Allow".into(),
            kind: PermissionOptionKind::AllowOnce,
        }],
        command: Some("npm test".into()),
        waiting_rule: Some(npm.clone()),
        ..PendingPermission::default()
    };
    assert_conforms("permission", "pendingPermission", &pending);
    assert_eq!(
        serde_json::to_value(&pending).unwrap()["waitingRule"]["commandPrefix"],
        "npm test"
    );
    // What governs a session, with what waits apart.
    let governing = PermissionRulesResult {
        mode: None,
        until: None,
        returns_to: None,
        rules: vec![ReachingRule {
            rule: push.clone(),
            file: Some("/r/.meltemi/permissions.toml".into()),
        }],
        internal_tools: None,
        waiting: vec![ReachingRule {
            rule: npm.clone(),
            file: Some("/r/.meltemi/permissions.toml".into()),
        }],
    };
    assert_conforms("permission", "rulesResult", &governing);
    // The listing of projects says how many wait.
    let project = ProjectInfo {
        project_key: "a1b2c3d4e5f60718".into(),
        root: "/r".into(),
        exists: true,
        first_seen_at: TS.into(),
        last_seen_at: TS.into(),
        sessions_total: 0,
        active_sessions: 0,
        resumable_sessions: 0,
        rules_waiting: 3,
        rules_new: 3,
    };
    for file in ["project-list", "project-registry"] {
        assert_conforms(file, "projectInfo", &project);
    }
    let read: ProjectInfo = serde_json::from_value(json!({
        "projectKey": "k", "root": "/r", "exists": true, "firstSeenAt": TS,
        "lastSeenAt": TS, "sessionsTotal": 0, "resumableSessions": 0
    }))
    .expect("a daemon before the fields");
    assert_eq!((read.rules_waiting, read.rules_new), (0, 0));
    // And the log of each live session reached says it.
    for kind in [
        SessionEventKind::PermissionRulesAccepted {
            rules: vec![npm.clone()],
            file: "/r/.meltemi/permissions.toml".into(),
        },
        SessionEventKind::PermissionRulesWithdrawn {
            rules: vec![npm],
            file: "/r/.meltemi/permissions.toml".into(),
        },
    ] {
        assert_conforms("session-event", "sessionEvent", &event(kind));
    }
}
