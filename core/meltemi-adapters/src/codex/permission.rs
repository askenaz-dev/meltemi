// SPDX-License-Identifier: Apache-2.0

//! Relaying the server's approvals to the permission proxy
//! (adaptadores-propios-acp task 2.4).
//!
//! When the piloted CLI asks to run a command or change files, the adapter has
//! exactly one job: turn that question into `session/request_permission` and
//! hand back whatever the proxy decides. It never decides. It has no rules, no
//! memory of past answers and no opinion — the decision belongs to the proxy
//! meltemid already runs, with the same tray, the same rules and the same log
//! every other agent's requests go through, and the daemon gains no transport
//! whatsoever from this (design D5, mirrored here for the server dialect).
//!
//! Two consequences are written down rather than discovered:
//!
//! - **No decision means no.** A proxy that cannot be reached, an outcome this
//!   adapter does not recognise, an option id that is not one of the three it
//!   offered: all of them are a refusal. The failure mode of a permission relay
//!   must be denial, never a shrug that reads as consent.
//! - **Only what the provider can honour is offered.** The provider's decisions
//!   are accept, accept for this session, decline and cancel. There is no
//!   "reject always", so none is offered: an option that could not be kept
//!   would be a promise made to the human in somebody else's name.

use agent_client_protocol::schema::v1::{
    ContentBlock, PermissionOption, PermissionOptionKind, RequestPermissionRequest, SessionId,
    TextContent, ToolCall, ToolCallContent, ToolCallLocation, ToolCallStatus, ToolCallUpdate,
    ToolCallUpdateFields, ToolKind,
};

use serde_json::json;

use super::mapping;
use super::wire::{self, ApprovalDecision};

/// Allow this one operation.
pub const ALLOW_ONCE: &str = "allow-once";
/// Allow it, and stop asking for the rest of this session.
pub const ALLOW_SESSION: &str = "allow-session";
/// Refuse it.
pub const REJECT: &str = "reject";

/// What came back from the proxy.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Decision {
    /// The proxy chose one of the offered options.
    Selected(String),
    /// The turn is being cancelled; the question no longer stands.
    Cancelled,
    /// No decision could be obtained at all.
    Unavailable,
}

/// Whether a request from the server is one this adapter knows how to relay.
#[must_use]
pub fn is_approval(method: &str) -> bool {
    matches!(
        method,
        wire::COMMAND_EXECUTION_APPROVAL | wire::FILE_CHANGE_APPROVAL
    )
}

/// What an approval really grants, when it is more — or other — than the item
/// it is about (codex-al-dia design D7): its title, a line that says it, its
/// kind, and the path it reaches.
struct Grant {
    title: String,
    says: String,
    kind: ToolKind,
    location: Option<String>,
}

/// What an approval grants beyond the item, if anything.
///
/// A network access is not a command: it is shown by host and protocol, under
/// the kind the proxy's rules read as network. Input to a terminal already
/// running is not a new command either. And a file change that also asks for a
/// root to write under for the rest of the session shows that root, as the
/// path the rules match.
fn grant(method: &str, params: &wire::ApprovalParams) -> Option<Grant> {
    if method == wire::COMMAND_EXECUTION_APPROVAL {
        if let Some(network) = &params.network_approval_context {
            return Some(Grant {
                title: format!("Connect to `{}` over {}", network.host, network.protocol),
                says: format!(
                    "A network access, not a new command: allowing it lets the command reach `{}` \
                     over {}.",
                    network.host, network.protocol
                ),
                kind: ToolKind::Fetch,
                location: None,
            });
        }
        if params.kind.as_deref() == Some(wire::COMMAND_KIND_WRITE_STDIN) {
            return Some(Grant {
                title: "Write input to a terminal that is already running".to_string(),
                says: "This sends input to a command already running; it does not start a new one."
                    .to_string(),
                kind: ToolKind::Execute,
                location: None,
            });
        }
    }
    if method == wire::FILE_CHANGE_APPROVAL
        && let Some(root) = params.grant_root.as_ref().filter(|root| !root.is_empty())
    {
        return Some(Grant {
            title: format!("Change files, and write under `{root}` for the rest of the session"),
            says: format!(
                "Allowing it also lets Codex write anywhere under `{root}` for the rest of this \
                 session, not only this change."
            ),
            // More than an edit: no mode grants it, whatever the folder.
            kind: ToolKind::Other,
            location: Some(root.clone()),
        });
    }
    None
}

/// The tool an approval is about, for an approval whose item the session never
/// saw announced — a network access has none of its own. Shown before the
/// question, so the question is asked against something the human can see.
#[must_use]
pub fn announcement(method: &str, params: &wire::ApprovalParams) -> ToolCall {
    let (title, kind, locations) = match grant(method, params) {
        Some(grant) => (
            grant.title,
            grant.kind,
            grant
                .location
                .map(ToolCallLocation::new)
                .into_iter()
                .collect(),
        ),
        None if method == wire::COMMAND_EXECUTION_APPROVAL => {
            ("A command".to_string(), ToolKind::Execute, Vec::new())
        }
        None => ("A file change".to_string(), ToolKind::Edit, Vec::new()),
    };
    ToolCall::new(params.item_id.clone(), title)
        .kind(kind)
        .status(ToolCallStatus::Pending)
        .locations(locations)
}

/// The permission request the proxy will decide.
///
/// It is addressed to the **same tool call id** the item was streamed under, so
/// a client shows the question against the command or the diff it already
/// displayed instead of against an anonymous prompt. The provider's reason,
/// when it gives one, travels as the content of that update: at the moment of
/// deciding, the reason is the thing the human needs. When the approval grants
/// more or other than the item — a network access, input to a running
/// terminal, a root to write under for the session — the title, the content,
/// the kind and the location say what is really granted, so the human and the
/// rules decide on that.
///
/// The approval names its item and repeats nothing of it, so what the item was
/// — its title, its command, its files — comes from `item`, as the
/// session was shown it, and travels as `rawInput` and `locations` where the
/// proxy's rules read them (adaptadores-con-rawinput design D2). Only when the
/// approval grants what the item is: a network access, input to a running
/// terminal or a root for the rest of the session is something else, and
/// lending it the item's command would let a rule about the command allow that
/// (design D3).
#[must_use]
pub fn request_for(
    session_id: &SessionId,
    method: &str,
    params: &wire::ApprovalParams,
    item: Option<&mapping::ItemFacts>,
) -> RequestPermissionRequest {
    let grant = grant(method, params);
    let kind = match &grant {
        Some(grant) => grant.kind,
        None if method == wire::COMMAND_EXECUTION_APPROVAL => ToolKind::Execute,
        None => ToolKind::Edit,
    };
    let mut fields = ToolCallUpdateFields::new()
        .kind(kind)
        .status(ToolCallStatus::Pending);
    let mut content: Vec<ToolCallContent> = Vec::new();
    if let Some(reason) = params.reason.as_ref().filter(|reason| !reason.is_empty()) {
        content.push(ContentBlock::Text(TextContent::new(reason)).into());
    }
    if let Some(grant) = grant {
        content.push(ContentBlock::Text(TextContent::new(grant.says)).into());
        fields = fields.title(grant.title);
        if let Some(root) = grant.location {
            fields = fields.locations(vec![ToolCallLocation::new(root)]);
        }
    } else if let Some(item) = item {
        fields = fields.title(item.title.clone());
        if method == wire::COMMAND_EXECUTION_APPROVAL
            && let Some(command) = &item.command
        {
            fields = fields.raw_input(json!({ "command": command }));
        }
        if method == wire::FILE_CHANGE_APPROVAL && !item.paths.is_empty() {
            fields = fields
                .kind(item.kind.unwrap_or(ToolKind::Other))
                .raw_input(json!({ "paths": item.paths }))
                .locations(
                    item.paths
                        .iter()
                        .map(ToolCallLocation::new)
                        .collect::<Vec<_>>(),
                );
            if let [path] = item.paths.as_slice() {
                fields = fields.raw_input(json!({ "path": path }));
            }
        }
    }
    if !content.is_empty() {
        fields = fields.content(content);
    }
    RequestPermissionRequest::new(
        session_id.clone(),
        ToolCallUpdate::new(params.item_id.clone(), fields),
        vec![
            PermissionOption::new(ALLOW_ONCE, "Allow once", PermissionOptionKind::AllowOnce),
            PermissionOption::new(
                ALLOW_SESSION,
                "Allow for this session",
                // The provider remembers for the session and no longer; the
                // label says so, because "always" would promise more than the
                // CLI can keep.
                PermissionOptionKind::AllowAlways,
            ),
            PermissionOption::new(REJECT, "Reject", PermissionOptionKind::RejectOnce),
        ],
    )
}

/// The tools of this CLI the adapter declares internal: none
/// (herramientas-internas-del-agente D6).
///
/// This adapter relays two approvals, of a command and of a change of files,
/// and neither is a tool that only organises the CLI's own work. Whatever else
/// the CLI does on its own never reaches the proxy as a request, so there is
/// nothing to mark. A name enters here only with its measure against the real
/// CLI, as the other adapter's did.
pub const INTERNAL_TOOLS: &[&str] = &[];

/// The answer the provider gets, from the decision the proxy made.
#[must_use]
pub fn decide(decision: &Decision) -> ApprovalDecision {
    match decision {
        Decision::Selected(option) if option == ALLOW_ONCE => ApprovalDecision::Accept,
        Decision::Selected(option) if option == ALLOW_SESSION => ApprovalDecision::AcceptForSession,
        Decision::Cancelled => ApprovalDecision::Cancel,
        // `REJECT`, an option id nobody offered, and no decision at all: the
        // same answer. Anything else would let a gap in the chain read as
        // consent.
        Decision::Selected(_) | Decision::Unavailable => ApprovalDecision::Decline,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use agent_client_protocol::schema::v1::PermissionOptionId;

    fn params() -> wire::ApprovalParams {
        wire::ApprovalParams {
            thread_id: "thread-1".into(),
            turn_id: "turn-1".into(),
            item_id: "item-2".into(),
            reason: Some("it wants to write outside the worktree".into()),
            ..wire::ApprovalParams::default()
        }
    }

    /// The text the request shows, all of it.
    fn shown(request: &RequestPermissionRequest) -> String {
        let fields = &request.tool_call.fields;
        let mut text = fields.title.clone().unwrap_or_default();
        for block in fields.content.iter().flatten() {
            if let ToolCallContent::Content(content) = block
                && let ContentBlock::Text(said) = &content.content
            {
                text.push('\n');
                text.push_str(&said.text);
            }
        }
        text
    }

    #[test]
    fn a_network_approval_shows_where_it_connects() {
        // Scenario: Una aprobación de red muestra a qué se conecta
        let network = wire::ApprovalParams {
            item_id: "net-1".into(),
            network_approval_context: Some(wire::NetworkApprovalContext {
                host: "registry.npmjs.org".into(),
                protocol: "https".into(),
            }),
            ..params()
        };
        let request = request_for(
            &SessionId::new("s-1"),
            wire::COMMAND_EXECUTION_APPROVAL,
            &network,
            Some(&cargo_item()),
        );
        // Scenario: Lo que concede otra cosa no hereda el comando
        assert!(
            request.tool_call.fields.raw_input.is_none(),
            "a grant that is not the command does not carry the command"
        );
        let text = shown(&request);
        assert!(
            text.contains("registry.npmjs.org") && text.contains("https"),
            "host and protocol: {text}"
        );
        assert_eq!(
            request.tool_call.fields.kind,
            Some(ToolKind::Fetch),
            "under the kind the proxy's rules read as network, not as a command"
        );
        assert!(
            text.contains("outside the worktree"),
            "and the reason still: {text}"
        );

        // Its item was never announced, so it is shown before it is asked.
        let tool = announcement(wire::COMMAND_EXECUTION_APPROVAL, &network);
        assert_eq!(tool.tool_call_id.0.as_ref(), "net-1");
        assert!(tool.title.contains("registry.npmjs.org"));
        assert_eq!(tool.kind, ToolKind::Fetch);
    }

    #[test]
    fn a_write_to_a_running_terminal_is_not_shown_as_a_new_command() {
        // Scenario: Una escritura en una terminal se distingue de un comando
        let stdin = wire::ApprovalParams {
            kind: Some(wire::COMMAND_KIND_WRITE_STDIN.into()),
            ..params()
        };
        let request = request_for(
            &SessionId::new("s-1"),
            wire::COMMAND_EXECUTION_APPROVAL,
            &stdin,
            Some(&cargo_item()),
        );
        // Scenario: Lo que concede otra cosa no hereda el comando
        assert!(
            request.tool_call.fields.raw_input.is_none(),
            "a grant that is not the command does not carry the command"
        );
        let text = shown(&request);
        assert!(
            text.contains("already running") && text.contains("does not start a new one"),
            "{text}"
        );
        // A plain command keeps the item's own title.
        let command = wire::ApprovalParams {
            kind: Some("command".into()),
            ..params()
        };
        let request = request_for(
            &SessionId::new("s-1"),
            wire::COMMAND_EXECUTION_APPROVAL,
            &command,
            None,
        );
        assert_eq!(request.tool_call.fields.title, None);
        assert_eq!(request.tool_call.fields.kind, Some(ToolKind::Execute));
    }

    #[test]
    fn a_root_to_write_under_for_the_session_is_shown() {
        // Scenario: Una raíz de escritura para toda la sesión se muestra
        let rooted = wire::ApprovalParams {
            grant_root: Some("/home/dev/elsewhere".into()),
            ..params()
        };
        let request = request_for(
            &SessionId::new("s-1"),
            wire::FILE_CHANGE_APPROVAL,
            &rooted,
            None,
        );
        let text = shown(&request);
        assert!(
            text.contains("/home/dev/elsewhere") && text.contains("rest of this session"),
            "the root and the scope: {text}"
        );
        let locations = request
            .tool_call
            .fields
            .locations
            .clone()
            .unwrap_or_default();
        assert_eq!(
            locations.first().map(|location| location.path.clone()),
            Some(std::path::PathBuf::from("/home/dev/elsewhere")),
            "as the path the rules match"
        );
    }

    #[test]
    fn the_question_reaches_the_proxy_against_the_item_it_is_about() {
        // Scenario: Aprobación del servidor decidida por el proxy
        let request = request_for(
            &SessionId::new("s-1"),
            wire::FILE_CHANGE_APPROVAL,
            &params(),
            None,
        );
        assert_eq!(request.session_id.0.as_ref(), "s-1");
        assert_eq!(
            request.tool_call.tool_call_id.0.as_ref(),
            "item-2",
            "the same id the item was streamed under, so the human sees what it is about"
        );
        assert_eq!(request.tool_call.fields.kind, Some(ToolKind::Edit));
        assert_eq!(
            request.tool_call.fields.status,
            Some(ToolCallStatus::Pending)
        );
        assert!(
            request.tool_call.fields.content.is_some(),
            "and the provider's reason travels with it"
        );

        let offered: Vec<&str> = request
            .options
            .iter()
            .map(|option| option.option_id.0.as_ref())
            .collect();
        assert_eq!(offered, vec![ALLOW_ONCE, ALLOW_SESSION, REJECT]);

        let command = request_for(
            &SessionId::new("s-1"),
            wire::COMMAND_EXECUTION_APPROVAL,
            &params(),
            None,
        );
        assert_eq!(command.tool_call.fields.kind, Some(ToolKind::Execute));
    }

    #[test]
    fn no_decision_is_a_refusal_and_never_a_shrug() {
        // Scenario: Aprobación del servidor decidida por el proxy
        //
        // Every way the chain can break ends in the same place. This is the one
        // rule of a permission relay that must never have an exception.
        assert_eq!(
            decide(&Decision::Selected(ALLOW_ONCE.into())),
            ApprovalDecision::Accept
        );
        assert_eq!(
            decide(&Decision::Selected(ALLOW_SESSION.into())),
            ApprovalDecision::AcceptForSession
        );
        assert_eq!(
            decide(&Decision::Selected(REJECT.into())),
            ApprovalDecision::Decline
        );
        assert_eq!(
            decide(&Decision::Selected("something-nobody-offered".into())),
            ApprovalDecision::Decline,
            "an option id this adapter never offered decides nothing"
        );
        assert_eq!(
            decide(&Decision::Unavailable),
            ApprovalDecision::Decline,
            "and neither does a proxy that could not be reached"
        );
        assert_eq!(
            decide(&Decision::Cancelled),
            ApprovalDecision::Cancel,
            "a cancelled turn withdraws the question instead of answering it"
        );
    }

    #[test]
    fn only_the_requests_this_adapter_can_relay_are_treated_as_approvals() {
        assert!(is_approval(wire::COMMAND_EXECUTION_APPROVAL));
        assert!(is_approval(wire::FILE_CHANGE_APPROVAL));
        assert!(!is_approval("thread/somethingElse"));
    }

    #[test]
    fn the_offered_options_are_the_ones_the_provider_can_honour() {
        // The provider has no "reject always", so none is offered: an option
        // that could not be kept would be a promise made in somebody else's
        // name.
        let request = request_for(
            &SessionId::new("s"),
            wire::FILE_CHANGE_APPROVAL,
            &params(),
            None,
        );
        assert!(
            !request
                .options
                .iter()
                .any(|option| option.kind == PermissionOptionKind::RejectAlways)
        );
        for option in &request.options {
            let id: &PermissionOptionId = &option.option_id;
            assert_ne!(
                decide(&Decision::Selected(id.0.as_ref().to_string())),
                ApprovalDecision::Cancel,
                "every offered option maps to a decision the provider accepts"
            );
        }
    }

    fn cargo_item() -> mapping::ItemFacts {
        mapping::ItemFacts {
            title: "cargo test".to_string(),
            command: Some("cargo test".to_string()),
            ..mapping::ItemFacts::default()
        }
    }

    /// Whether anything in a value is named `internal`, at any depth.
    fn names_the_mark(value: &serde_json::Value) -> bool {
        match value {
            serde_json::Value::Object(fields) => fields
                .iter()
                .any(|(name, value)| name == "internal" || names_the_mark(value)),
            serde_json::Value::Array(items) => items.iter().any(names_the_mark),
            _ => false,
        }
    }

    #[test]
    fn this_adapter_declares_no_tool_internal() {
        // The list is empty, and no request it builds carries the mark: not
        // for a command, a change of files or any of the grants, with or
        // without the item they are about, whatever the item is titled.
        assert!(INTERNAL_TOOLS.is_empty());
        let titled = |title: &str| mapping::ItemFacts {
            title: title.to_string(),
            command: Some(title.to_string()),
            paths: vec!["/repo/src/a.rs".to_string()],
            kind: Some(ToolKind::Edit),
        };
        let items = [
            None,
            Some(cargo_item()),
            Some(titled("ToolSearch")),
            Some(titled("EnterPlanMode")),
            Some(titled("internal")),
        ];
        let mut built = 0;
        for (method, answer) in super::super::requests::POLICY {
            if *answer != super::super::requests::Answer::Relay {
                continue;
            }
            for item in &items {
                let request = request_for(&SessionId::new("s-1"), method, &params(), item.as_ref());
                assert_eq!(request.tool_call.meta, None, "{method}: {item:?}");
                // On the wire the call carries no extension data at all, and
                // nothing in the request is named like the mark: an item that
                // is titled like it is still only a title.
                let wire = serde_json::to_value(&request).expect("serialise");
                assert!(wire["toolCall"].get("_meta").is_none(), "{method}: {wire}");
                assert!(!names_the_mark(&wire), "{method}: {wire}");
                built += 1;
            }
        }
        assert_eq!(
            built,
            2 * items.len(),
            "both approvals it relays, and no other"
        );
        // Nor does the source say the mark anywhere.
        for source in [
            include_str!("permission.rs"),
            include_str!("mapping.rs"),
            include_str!("mod.rs"),
        ] {
            let shipped = source.split("#[cfg(test)]").next().unwrap_or_default();
            assert!(!shipped.contains("\"internal\""));
        }
        let relay = include_str!("permission.rs");
        let shipped = relay.split("#[cfg(test)]").next().unwrap_or_default();
        assert!(
            !shipped.contains(".meta("),
            "no request this adapter relays carries extension data"
        );
    }

    #[test]
    fn a_command_approval_carries_the_items_command() {
        // Scenario: La aprobación de un comando lleva el comando del ítem
        let request = request_for(
            &SessionId::new("s-1"),
            wire::COMMAND_EXECUTION_APPROVAL,
            &params(),
            Some(&cargo_item()),
        );
        assert_eq!(
            request.tool_call.fields.title.as_deref(),
            Some("cargo test")
        );
        let wire = serde_json::to_value(&request.tool_call).expect("serialise");
        assert_eq!(
            wire["rawInput"]["command"], "cargo test",
            "where the proxy reads the command"
        );
        assert_eq!(wire["kind"], "execute");
    }

    #[test]
    fn a_change_carries_every_file_it_touches() {
        // Scenario: Un cambio de varios archivos lleva todas sus rutas
        let request = |paths: &[&str]| {
            let item = mapping::ItemFacts {
                title: "/repo/src/a.rs and 1 more".to_string(),
                paths: paths.iter().map(ToString::to_string).collect(),
                kind: Some(ToolKind::Edit),
                ..mapping::ItemFacts::default()
            };
            let request = request_for(
                &SessionId::new("s-1"),
                wire::FILE_CHANGE_APPROVAL,
                &params(),
                Some(&item),
            );
            serde_json::to_value(&request.tool_call).expect("serialise")
        };
        let one = request(&["/repo/src/a.rs"]);
        assert_eq!(one["rawInput"], json!({ "path": "/repo/src/a.rs" }));
        assert_eq!(one["locations"], json!([{ "path": "/repo/src/a.rs" }]));

        let several = request(&["/repo/src/a.rs", "/etc/hosts"]);
        assert_eq!(
            several["locations"],
            json!([{ "path": "/repo/src/a.rs" }, { "path": "/etc/hosts" }]),
            "the proxy grants all of them or none"
        );
        assert_eq!(
            several["rawInput"],
            json!({ "paths": ["/repo/src/a.rs", "/etc/hosts"] })
        );
    }

    #[test]
    fn a_command_does_not_lend_itself_to_a_file_change_nor_the_reverse() {
        // An approval of one method borrows only the facts that method is
        // about: a command item never gives a change a path, nor a change a
        // command.
        let change = request_for(
            &SessionId::new("s-1"),
            wire::FILE_CHANGE_APPROVAL,
            &params(),
            Some(&cargo_item()),
        );
        assert!(change.tool_call.fields.raw_input.is_none());
    }

    #[test]
    fn what_a_change_does_to_its_file_reaches_the_proxy() {
        // Scenario: Un cambio que mueve o borra dice lo que hace
        let asked = |changes: serde_json::Value| {
            let mut mapper = mapping::Mapper::new();
            mapper.map(
                wire::ITEM_STARTED,
                &json!({"threadId": "t", "turnId": "u", "item": {
                    "type": "fileChange", "id": "i", "status": "inProgress",
                    "changes": changes
                }}),
            );
            let request = request_for(
                &SessionId::new("s-1"),
                wire::FILE_CHANGE_APPROVAL,
                &params(),
                mapper.facts_of("i"),
            );
            let wire = serde_json::to_value(&request.tool_call).expect("serialise");
            let places: Vec<String> = wire["locations"]
                .as_array()
                .expect("places")
                .iter()
                .map(|place| place["path"].as_str().expect("a path").to_string())
                .collect();
            (wire["kind"].as_str().map(str::to_string), places)
        };
        let both = ["/repo/a.rs", "/repo/.git/hooks/pre-commit"];
        for (kind, says, places) in [
            (json!({"type": "add"}), Some("edit"), &both[..1]),
            (json!({"type": "update"}), Some("edit"), &both[..1]),
            (
                json!({"type": "update", "move_path": null}),
                Some("edit"),
                &both[..1],
            ),
            (
                json!({"type": "update", "move_path": both[1]}),
                Some("move"),
                &both[..],
            ),
            (json!({"type": "delete"}), Some("delete"), &both[..1]),
            // One nobody knows is not shown as the edit it may not be. `other`
            // is the protocol's own silence.
            (json!({"type": "chmod"}), None, &both[..1]),
        ] {
            let change = json!({"path": both[0], "kind": kind, "diff": "@@\n-x\n+y\n"});
            let (said, named) = asked(json!([change]));
            assert_eq!(
                said.as_deref().filter(|said| *said != "other"),
                says,
                "{kind}"
            );
            assert_eq!(named, places, "{kind}");
        }
        // Several are one thing when they all are, and nobody's word when not.
        let change =
            |path: &str, kind: &str| json!({"path": path, "kind": {"type": kind}, "diff": ""});
        let (said, named) = asked(json!([change("/a", "add"), change("/b", "update")]));
        assert_eq!((said.as_deref(), named.len()), (Some("edit"), 2));
        let (said, _) = asked(json!([change("/a", "update"), change("/b", "delete")]));
        assert!(said.is_none_or(|said| said == "other"));
    }

    #[test]
    fn a_root_for_the_rest_of_the_session_is_not_an_edit() {
        let mut params = params();
        params.grant_root = Some("/repo/src".to_string());
        let request = request_for(
            &SessionId::new("s-1"),
            wire::FILE_CHANGE_APPROVAL,
            &params,
            None,
        );
        assert_eq!(request.tool_call.fields.kind, Some(ToolKind::Other));
    }
}
