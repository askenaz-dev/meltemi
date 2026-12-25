// SPDX-License-Identifier: Apache-2.0

//! The terminal approver (aprobador-en-el-cli): what a subcommand does with the
//! permission requests the daemon pushes to it.
//!
//! This module is the pure core — the question drawn from what the agent sent
//! (design D2), what each key means (D3), the rule remembering may write and
//! when it must not be offered (D5), whether a request still stands (D6), and
//! the choices it shares with the shell's tray — so every rule of it is
//! testable without a terminal or a daemon.

pub mod ask;
pub mod keys;

use std::collections::{HashMap, VecDeque};

use meltemi_proto::{
    NoRuleReason, PendingPermission, PermissionOption, PermissionOptionKind,
    PermissionRequestParams, PermissionRule, PermissionRuleEffect, PermissionRuleScope,
};
use serde_json::{Map, Value};

pub use ask::{Approver, Asked};

/// A key as the approver reads it, already translated from whatever the
/// terminal sent.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Key {
    /// A printable character typed without Ctrl or Alt.
    Char(char),
    /// Escape.
    Esc,
    /// Enter, which never decides anything: there is no default option.
    Enter,
    /// Ctrl+C, which in raw mode arrives as a key rather than as a signal.
    CtrlC,
    /// Pasted text, which is never an answer.
    Paste,
    /// Anything else a terminal can send.
    Other,
}

/// What a key means for an open question (design D3).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Answer {
    /// Choose the agent's option with this id.
    Choose(String),
    /// Choose this option once a second key confirms it: with it the agent
    /// stops asking about similar requests, beyond Meltemi's proxy.
    ChooseConfirmed(String),
    /// Deny with the agent's reject option, or cancel when it offered none.
    Deny(Option<String>),
    /// Approve once and remember the decision as a rule of this scope: the
    /// session's at once, the project's once a second key confirms it.
    Remember(PermissionRuleScope),
    /// Stop: cancel the session, and end the command with `13`.
    Stop,
    /// No effect: the question stays open.
    Nothing,
}

/// What the key after a confirmation prompt means.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Confirmation {
    /// `y`: go ahead.
    Confirm,
    /// Ctrl+C still stops the session.
    Stop,
    /// Any other key goes back to the question.
    Back,
}

/// The facts of a tool call as the daemon's rules read them: the tool is the
/// kind or else the title, the command is `rawInput.command`, the path is
/// `rawInput.path` or else the first location (`RequestFacts` in the daemon).
/// The other places it names are shown too: allowing it allows them all.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Facts {
    pub tool: Option<String>,
    pub command: Option<String>,
    pub path: Option<String>,
    pub more_paths: Vec<String>,
}

impl Facts {
    /// Reads the facts of an ACP tool call, treating anything absent or empty
    /// as no fact on that dimension.
    #[must_use]
    pub fn of(call: &Value) -> Self {
        let raw_input = call.get("rawInput");
        let mut places: Vec<String> = call
            .get("locations")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(|location| text(location.get("path")))
            .collect();
        places.dedup();
        let first = (!places.is_empty()).then(|| places.remove(0));
        Self {
            tool: text(call.get("kind")).or_else(|| text(call.get("title"))),
            command: text(raw_input.and_then(|input| input.get("command"))),
            path: text(raw_input.and_then(|input| input.get("path"))).or(first),
            more_paths: places,
        }
    }
}

/// A non-empty string at `value`.
fn text(value: Option<&Value>) -> Option<String> {
    value
        .and_then(Value::as_str)
        .filter(|text| !text.is_empty())
        .map(str::to_string)
}

/// One question: what the agent sent, and nothing more (design D2). Every
/// text in it is the agent's, carried as sent and cleaned only when printed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Question {
    /// The Meltemi session that asks.
    pub session_id: String,
    /// The id the request holds in the daemon's queue, when the daemon sends
    /// it (a daemon older than this change does not).
    pub request_id: Option<String>,
    /// The agent's id for the tool call, when it gave one.
    pub tool_call_id: Option<String>,
    /// What is shown: the push completed with what the session streamed for
    /// the same tool call.
    pub shown: Facts,
    /// The agent's title for the operation.
    pub title: Option<String>,
    /// The text of the call's content, line by line.
    pub content: Vec<String>,
    /// The agent's options, in its order.
    pub options: Vec<PermissionOption>,
}

impl Question {
    /// The question a push asks. `streamed` is the last `tool_call` or
    /// `tool_call_update` the session sent for the same id, when this
    /// connection saw one: some agents send the command only there.
    #[must_use]
    pub fn from_push(push: &PermissionRequestParams, streamed: Option<&Value>) -> Self {
        let call = merge_call(streamed, &push.tool_call);
        Self {
            session_id: push.session_id.clone(),
            request_id: push.request_id.clone(),
            tool_call_id: text(push.tool_call.get("toolCallId")),
            shown: Facts::of(&call),
            title: text(call.get("title")),
            content: content_lines(&call),
            options: push.options.clone(),
        }
    }

    /// Whether anything says what the call would do beyond its tool.
    #[must_use]
    pub fn names_anything(&self) -> bool {
        self.title.is_some()
            || self.shown.command.is_some()
            || self.shown.path.is_some()
            || !self.content.is_empty()
    }

    /// The question as the terminal shows it, with what `s` and `r` would make.
    #[must_use]
    pub fn render(&self, remember: &Remember) -> String {
        let mut text = format!(
            "permission requested by session {}\n",
            clean(&self.session_id)
        );
        let tool = self
            .shown
            .tool
            .as_deref()
            .map_or_else(|| "(not named by the agent)".to_string(), clean);
        text.push_str(&format!("  tool     {tool}\n"));
        // The title only when it adds something: without a kind, the tool
        // already is the title.
        if let Some(title) = self
            .title
            .as_deref()
            .filter(|title| Some(*title) != self.shown.tool.as_deref())
        {
            text.push_str(&format!("  title    {}\n", clean(title)));
        }
        if let Some(command) = &self.shown.command {
            text.push_str(&format!("  command  {}\n", clean(command)));
        }
        if let Some(path) = &self.shown.path {
            text.push_str(&format!("  path     {}\n", clean(path)));
        }
        for path in &self.shown.more_paths {
            text.push_str(&format!("  and      {}\n", clean(path)));
        }
        for (index, line) in self.content.iter().enumerate() {
            let label = if index == 0 { "content" } else { "" };
            text.push_str(&format!("  {label:<7}  {}\n", clean(line)));
        }
        if !self.names_anything() {
            text.push_str("  (the agent did not say what it would do)\n");
        }
        for (index, option) in self.options.iter().enumerate() {
            // Only the first nine answer to a digit; the rest are still shown,
            // so nothing the agent offered is hidden.
            let key = if index < 9 {
                (index + 1).to_string()
            } else {
                " ".to_string()
            };
            text.push_str(&format!(
                "  {key} {}  ({})\n",
                clean(&option.name),
                kind_words(option.kind)
            ));
        }
        // What each key would allow, whole, before it is pressed: `s` is one key,
        // and the line is its confirmation.
        for (key, scope) in [
            ("s", PermissionRuleScope::Session),
            ("r", PermissionRuleScope::Project),
        ] {
            if let Some(rule) = remember.rule(scope) {
                text.push_str(&format!(
                    "  {key} allow and remember: {}\n",
                    describe_rule(rule)
                ));
            }
        }
        text.push_str("  d deny   Ctrl+C stop the session\n");
        if let Remember::NotOffered(reason) = remember {
            text.push_str(&format!("  (no rule to remember: {reason})\n"));
        }
        text
    }

    /// The name and class of the option with this id, for the line that says
    /// what was chosen.
    #[must_use]
    pub fn describe_option(&self, option_id: &str) -> String {
        match self.options.iter().find(|o| o.option_id == option_id) {
            Some(option) => format!("{} ({})", clean(&option.name), kind_words(option.kind)),
            None => clean(option_id),
        }
    }
}

/// The tool calls the sessions streamed to this connection, kept to complete a
/// question with what the agent already said about the same call (design
/// D2). Bounded: only the latest calls can be asked about.
#[derive(Debug, Default)]
pub struct StreamedCalls {
    known: HashMap<(String, String), Value>,
    order: VecDeque<(String, String)>,
}

impl StreamedCalls {
    /// How many calls are kept.
    const KEPT: usize = 256;

    /// Keeps the tool call a `session/event` carries, merged over what was
    /// known of it, and returns its session and id; `None` for every other
    /// event.
    pub fn observe(&mut self, params: &Value) -> Option<(String, String)> {
        let session = params.get("sessionId")?.as_str()?;
        let event = params.get("event")?;
        if event.get("type")?.as_str()? != "agent_update" {
            return None;
        }
        let update = event.get("payload")?.get("update")?;
        if !matches!(
            update.get("sessionUpdate")?.as_str()?,
            "tool_call" | "tool_call_update"
        ) {
            return None;
        }
        let key = (
            session.to_string(),
            update.get("toolCallId")?.as_str()?.to_string(),
        );
        let merged = merge_call(self.known.get(&key), update);
        if self.known.insert(key.clone(), merged).is_none() {
            self.order.push_back(key.clone());
            if self.order.len() > Self::KEPT
                && let Some(oldest) = self.order.pop_front()
            {
                self.known.remove(&oldest);
            }
        }
        Some(key)
    }

    /// What the session streamed for this call, if anything.
    #[must_use]
    pub fn get(&self, session_id: &str, tool_call_id: Option<&str>) -> Option<&Value> {
        self.known
            .get(&(session_id.to_string(), tool_call_id?.to_string()))
    }
}

/// A tool call completed with an update, the way ACP applies one: every field
/// the update carries replaces the known one, and the rest stay.
#[must_use]
pub fn merge_call(known: Option<&Value>, update: &Value) -> Value {
    let mut merged = known
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_else(Map::new);
    if let Some(fields) = update.as_object() {
        for (key, value) in fields {
            if !value.is_null() {
                merged.insert(key.clone(), value.clone());
            }
        }
    }
    Value::Object(merged)
}

/// The text of a call's content, line by line: text blocks in full, and a
/// line naming each diff and terminal, which are not text to read here.
fn content_lines(call: &Value) -> Vec<String> {
    let mut lines = Vec::new();
    let Some(items) = call.get("content").and_then(Value::as_array) else {
        return lines;
    };
    for item in items {
        match item.get("type").and_then(Value::as_str) {
            Some("content") => {
                let block = item.get("content");
                if block.and_then(|b| b.get("type")).and_then(Value::as_str) == Some("text")
                    && let Some(body) = block.and_then(|b| b.get("text")).and_then(Value::as_str)
                {
                    lines.extend(body.lines().map(str::to_string));
                }
            }
            Some("diff") => {
                let path = text(item.get("path")).unwrap_or_else(|| "a file".into());
                let after = item
                    .get("newText")
                    .and_then(Value::as_str)
                    .map_or(0, |body| body.lines().count());
                lines.push(format!("an edit of {path}: {after} lines after it"));
            }
            Some("terminal") => {
                let id = text(item.get("terminalId")).unwrap_or_default();
                lines.push(format!("the terminal {id}"));
            }
            _ => {}
        }
    }
    lines
}

/// What can be remembered of a question: the rules the daemon offers for it, and
/// no others (permisos-sin-ruido D5).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Remember {
    /// `s` makes the first, `r` the second, when there is one.
    Offered {
        /// The rule that lasts until the session ends.
        session: Option<PermissionRule>,
        /// The rule written in the project.
        project: Option<PermissionRule>,
    },
    /// Remembering is not offered, and this says why.
    NotOffered(&'static str),
}

impl Remember {
    /// The rule a key makes.
    #[must_use]
    pub fn rule(&self, scope: PermissionRuleScope) -> Option<&PermissionRule> {
        match (self, scope) {
            (Self::Offered { session, .. }, PermissionRuleScope::Session) => session.as_ref(),
            (Self::Offered { project, .. }, PermissionRuleScope::Project) => project.as_ref(),
            _ => None,
        }
    }
}

/// What the daemon offers to remember of a request, as the queue shows it. The
/// daemon knows the project's root, whether the session works in a lane that
/// will be removed, and what its rules are matched on; this only reads.
#[must_use]
pub fn offered_by(entry: Option<&PendingPermission>) -> Remember {
    let Some(entry) = entry else {
        return Remember::NotOffered("the daemon's queue could not be read");
    };
    let first = |scope| {
        entry
            .offers
            .iter()
            .find(|rule| rule.scope == scope)
            .cloned()
    };
    let (session, project) = (
        first(PermissionRuleScope::Session),
        first(PermissionRuleScope::Project),
    );
    if session.is_none() && project.is_none() {
        return Remember::NotOffered(
            entry
                .no_rule
                .map_or("this daemon offers no rule for it", no_rule_words),
        );
    }
    Remember::Offered { session, project }
}

/// Why there is no rule to offer, in words.
#[must_use]
pub fn no_rule_words(reason: NoRuleReason) -> &'static str {
    match reason {
        NoRuleReason::Question => "this is the agent's question, not an approval",
        NoRuleReason::NoTool => {
            "nobody knows what kind of tool it is, and the rule would reach every other one"
        }
        NoRuleReason::NoTarget => {
            "the request names no command or path, and a rule on the tool alone would allow every such request"
        }
        NoRuleReason::NoSingleApproval => "the agent offers no one-time approval",
        NoRuleReason::Meltemi => "it acts on Meltemi itself, where the rules live",
        NoRuleReason::OneOff => "a command this long does not come back the same",
        NoRuleReason::FixedPosture => "this work carries rules of its own",
        NoRuleReason::Manual => "this session asks about everything, so no rule would be read",
    }
}

/// What a key means for this question (design D3). `remember` is what `s` and `r`
/// would make.
#[must_use]
pub fn answer_for(key: Key, question: &Question, remember: &Remember) -> Answer {
    match key {
        Key::Char(digit @ '1'..='9') => {
            let index = digit as usize - '1' as usize;
            match question.options.get(index) {
                Some(option) if option.kind == PermissionOptionKind::AllowAlways => {
                    Answer::ChooseConfirmed(option.option_id.clone())
                }
                Some(option) => Answer::Choose(option.option_id.clone()),
                None => Answer::Nothing,
            }
        }
        Key::Char('d' | 'D') | Key::Esc => {
            Answer::Deny(reject_option(&question.options).map(|option| option.option_id.clone()))
        }
        Key::Char('s' | 'S') if remember.rule(PermissionRuleScope::Session).is_some() => {
            Answer::Remember(PermissionRuleScope::Session)
        }
        Key::Char('r' | 'R') if remember.rule(PermissionRuleScope::Project).is_some() => {
            Answer::Remember(PermissionRuleScope::Project)
        }
        Key::CtrlC => Answer::Stop,
        _ => Answer::Nothing,
    }
}

/// What the key after a confirmation prompt means: only `y` confirms.
#[must_use]
pub fn confirmation_for(key: Key) -> Confirmation {
    match key {
        Key::Char('y' | 'Y') => Confirmation::Confirm,
        Key::CtrlC => Confirmation::Stop,
        _ => Confirmation::Back,
    }
}

/// The agent's option that grants the request, if it offered one. Neither the
/// tray's approve nor the terminal ever invents one.
#[must_use]
pub fn allow_option(options: &[PermissionOption]) -> Option<&PermissionOption> {
    options.iter().find(|option| {
        matches!(
            option.kind,
            PermissionOptionKind::AllowOnce | PermissionOptionKind::AllowAlways
        )
    })
}

/// The agent's option that grants the request this one time only.
#[must_use]
pub fn allow_once_option(options: &[PermissionOption]) -> Option<&PermissionOption> {
    options
        .iter()
        .find(|option| option.kind == PermissionOptionKind::AllowOnce)
}

/// The agent's option that refuses the request, or `None` when it offered
/// none — then denying cancels. The tray's deny, the terminal's `d` and the
/// denial without a terminal all choose this way: a rejection tells the agent
/// "refused", a cancellation tells it the turn ended before anyone decided.
#[must_use]
pub fn reject_option(options: &[PermissionOption]) -> Option<&PermissionOption> {
    options.iter().find(|option| {
        matches!(
            option.kind,
            PermissionOptionKind::RejectOnce | PermissionOptionKind::RejectAlways
        )
    })
}

/// A rule in words, naming exactly what would persist and where.
#[must_use]
pub fn describe_rule(rule: &PermissionRule) -> String {
    let effect = match rule.effect {
        PermissionRuleEffect::Allow => "allow",
        PermissionRuleEffect::Deny => "deny",
    };
    let mut matchers = Vec::new();
    if let Some(tool) = &rule.tool {
        matchers.push(format!("tool {}", clean(tool)));
    }
    if let Some(prefix) = &rule.command_prefix {
        // An allow by prefix does not reach a command chained after it, and the
        // sentence says so, because "starting with" alone would promise more
        // than the daemon grants (adaptadores-con-rawinput design D4).
        matchers.push(match rule.effect {
            PermissionRuleEffect::Allow if rule.exact => {
                format!("the command `{}` and no other", clean(prefix))
            }
            PermissionRuleEffect::Allow => format!(
                "commands starting with `{}` that chain no other after it",
                clean(prefix)
            ),
            PermissionRuleEffect::Deny => {
                format!("commands starting with `{}`", clean(prefix))
            }
        });
    }
    if let Some(prefix) = &rule.path_prefix {
        matchers.push(if prefix.ends_with('/') {
            format!("everything in {}", clean(prefix))
        } else {
            format!("the path {}", clean(prefix))
        });
    }
    let matched = if matchers.is_empty() {
        "every request".to_string()
    } else {
        matchers.join(", ")
    };
    let scope = match rule.scope {
        PermissionRuleScope::Session => "until this session ends",
        PermissionRuleScope::Project => "in this project (.meltemi/permissions.toml)",
        PermissionRuleScope::Global => "in every project (your global permissions.toml)",
    };
    format!("{effect} {matched} {scope}")
}

/// Whether an `allow` names no command and no path: it grants everything of
/// its tool, or everything (reglas-de-un-repositorio-ajeno, the `!` mark).
#[must_use]
pub fn names_nothing(rule: &PermissionRule) -> bool {
    rule.effect == PermissionRuleEffect::Allow
        && rule.command_prefix.is_none()
        && rule.path_prefix.is_none()
}

/// An option's class in words.
#[must_use]
pub fn kind_words(kind: PermissionOptionKind) -> &'static str {
    match kind {
        PermissionOptionKind::AllowOnce => "allow once",
        PermissionOptionKind::AllowAlways => "allow always",
        PermissionOptionKind::RejectOnce => "reject once",
        PermissionOptionKind::RejectAlways => "reject always",
    }
}

/// Whether a request still stands, from what the queue says of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Standing {
    /// Still waiting for a decision.
    Pending,
    /// Expired under the daemon's wait policy.
    Expired,
    /// No longer in the queue: decided elsewhere, or its session stopped.
    Resolved,
}

/// The standing of a request from its queue entry — `None` when the queue no
/// longer lists it. Only an answer the daemon gave after the push was received
/// can say this: an earlier snapshot may predate the request (design D6).
#[must_use]
pub fn standing(entry: Option<&PendingPermission>) -> Standing {
    match entry {
        None => Standing::Resolved,
        Some(entry) if entry.expired => Standing::Expired,
        Some(_) => Standing::Pending,
    }
}

/// Whether a queue snapshot calls for checking a request again: it no longer
/// lists it, or lists it expired. Never a verdict by itself — a snapshot may
/// have been taken before the request existed.
#[must_use]
pub fn calls_for_check(snapshot: &[PendingPermission], request_id: &str) -> bool {
    snapshot
        .iter()
        .find(|entry| entry.request_id == request_id)
        .is_none_or(|entry| entry.expired)
}

/// Why a question left the terminal without an answer from it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Withdrawal {
    /// The daemon's wait policy ran out.
    Expired,
    /// Another surface decided it, or its session stopped.
    Resolved,
    /// The command ended with the question open.
    CommandEnded,
    /// The connection to the daemon closed.
    ConnectionClosed,
}

impl Withdrawal {
    /// The withdrawal in words.
    #[must_use]
    pub fn words(self) -> &'static str {
        match self {
            Self::Expired => "withdrawn: it expired under the daemon's wait policy",
            Self::Resolved => {
                "withdrawn: it was resolved elsewhere (decided on another surface, or its session stopped)"
            }
            Self::CommandEnded => "withdrawn: the command ended before an answer",
            Self::ConnectionClosed => "withdrawn: the connection to the daemon closed",
        }
    }
}

/// What stderr says when a request is denied because there is no terminal to
/// ask in (design D1): the truth, and the one way to grant without a human
/// that serves every verb.
#[must_use]
pub fn no_terminal_notice(question: &Question) -> String {
    let tool = question
        .shown
        .tool
        .as_deref()
        .map_or_else(|| "an unnamed tool".to_string(), clean);
    format!(
        "meltemi: permission requested by session {} ({tool}) was denied: there is no terminal to \
         ask in. To grant without a human, write a permission rule in the project's \
         .meltemi/permissions.toml or in your global permissions.toml; rules are read when a \
         session opens.",
        clean(&question.session_id)
    )
}

/// The agent's words, made safe to print. A control character, a bidi
/// override or an invisible format character inside a title, a command or an
/// option name could redraw the very question the human is reading, or make
/// the terminal answer a query as if it were typing, so each one is shown
/// escaped, never obeyed.
#[must_use]
pub fn clean(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if c.is_control() || is_invisible_format(c) => {
                out.push_str(&format!("\\u{{{:04x}}}", u32::from(c)));
            }
            c => out.push(c),
        }
    }
    out
}

/// The characters that reorder a line or hide inside it without showing.
pub(crate) fn is_invisible_format(c: char) -> bool {
    matches!(
        c,
        '\u{061c}'
            | '\u{200b}'..='\u{200f}'
            | '\u{2028}'..='\u{202e}'
            | '\u{2060}'..='\u{2069}'
            | '\u{feff}'
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn option(id: &str, name: &str, kind: PermissionOptionKind) -> PermissionOption {
        PermissionOption {
            option_id: id.into(),
            name: name.into(),
            kind,
        }
    }

    fn mock_options() -> Vec<PermissionOption> {
        vec![
            option("allow", "Allow", PermissionOptionKind::AllowOnce),
            option("reject", "Reject", PermissionOptionKind::RejectOnce),
        ]
    }

    fn push(tool_call: Value, options: Vec<PermissionOption>) -> PermissionRequestParams {
        PermissionRequestParams {
            session_id: "sess-1".into(),
            tool_call,
            options,
            request_id: Some("perm-1".into()),
        }
    }

    fn question(tool_call: Value) -> Question {
        Question::from_push(&push(tool_call, mock_options()), None)
    }

    fn entry(tool: &str, offers: Vec<PermissionRule>) -> PendingPermission {
        PendingPermission {
            coordinator_session_id: None,
            request_id: "perm-1".into(),
            session_id: "sess-1".into(),
            tool: tool.into(),
            summary: tool.into(),
            options: mock_options(),
            waiting_seconds: 0,
            expires_in_seconds: None,
            expired: false,
            offers,
            ..PendingPermission::default()
        }
    }

    fn rule(
        scope: PermissionRuleScope,
        command: Option<&str>,
        path: Option<&str>,
    ) -> PermissionRule {
        PermissionRule {
            effect: PermissionRuleEffect::Allow,
            tool: Some(if command.is_some() { "execute" } else { "edit" }.into()),
            exact: false,
            command_prefix: command.map(Into::into),
            path_prefix: path.map(Into::into),
            scope,
        }
    }

    const SESSION: PermissionRuleScope = PermissionRuleScope::Session;
    const PROJECT: PermissionRuleScope = PermissionRuleScope::Project;

    #[test]
    fn the_question_shows_what_the_agent_sent_and_nothing_more() {
        let full = question(json!({
            "toolCallId": "call-1",
            "kind": "execute",
            "title": "Run the tests",
            "rawInput": { "command": "cargo test", "path": "/repo/src/lib.rs" },
            "content": [{ "type": "content", "content": { "type": "text", "text": "why\nit runs" } }]
        }));
        assert_eq!(full.shown.tool.as_deref(), Some("execute"));
        assert_eq!(full.tool_call_id.as_deref(), Some("call-1"));
        let text = full.render(&Remember::NotOffered("x"));
        for line in [
            "permission requested by session sess-1",
            "  tool     execute",
            "  title    Run the tests",
            "  command  cargo test",
            "  path     /repo/src/lib.rs",
            "  content  why",
            "           it runs",
            "  1 Allow  (allow once)",
            "  2 Reject  (reject once)",
            "d deny",
            "Ctrl+C stop the session",
        ] {
            assert!(text.contains(line), "`{line}` in:\n{text}");
        }

        // Lines appear only when the agent sent what they show. Without a
        // kind the title is the tool, and it is not repeated.
        let bare = question(json!({ "toolCallId": "call-2", "title": "Write the proposal" }));
        let text = bare.render(&Remember::NotOffered("x"));
        assert!(text.contains("  tool     Write the proposal"), "{text}");
        for absent in ["title", "command", "path", "content"] {
            assert!(!text.contains(absent), "`{absent}` in:\n{text}");
        }

        // The path also comes from the first location, as the rules read it.
        let located = question(json!({ "kind": "edit", "locations": [{ "path": "/repo/a.rs" }] }));
        assert_eq!(located.shown.path.as_deref(), Some("/repo/a.rs"));

        // Nothing named: said so, never guessed.
        let anonymous = question(json!({}));
        assert_eq!(anonymous.shown.tool, None);
        let text = anonymous.render(&Remember::NotOffered("x"));
        assert!(text.contains("tool     (not named by the agent)"), "{text}");
        assert!(
            text.contains("(the agent did not say what it would do)"),
            "{text}"
        );
    }

    #[test]
    fn the_question_shows_the_command_the_session_streamed() {
        // Scenario: La pregunta muestra el comando que la sesión transmitió
        //
        // An agent that sends the command only in the tool call it streamed
        // before asking (Codex does): the question completes itself with it,
        // while the rule facts stay the push's own.
        let streamed = json!({
            "sessionUpdate": "tool_call",
            "toolCallId": "item-7",
            "kind": "execute",
            "title": "rm -rf target",
            "rawInput": { "command": "rm -rf target" }
        });
        let asked = Question::from_push(
            &push(
                json!({ "toolCallId": "item-7", "kind": "execute" }),
                mock_options(),
            ),
            Some(&streamed),
        );
        let text = asked.render(&Remember::NotOffered("x"));
        assert!(text.contains("  command  rm -rf target"), "{text}");
        assert!(text.contains("  title    rm -rf target"), "{text}");

        // What the push says wins over what was streamed.
        let merged = merge_call(
            Some(&streamed),
            &json!({ "title": "rm -rf build", "kind": null }),
        );
        assert_eq!(merged["title"], "rm -rf build");
        assert_eq!(
            merged["kind"], "execute",
            "a null in the update keeps the known field"
        );
    }

    #[test]
    fn content_is_shown_in_full_and_diffs_are_named() {
        let asked = question(json!({
            "kind": "edit",
            "content": [
                { "type": "content", "content": { "type": "text", "text": "{\"command\":\"ls -la\\ncat x\"}" } },
                { "type": "diff", "path": "/repo/a.rs", "oldText": "a", "newText": "a\nb\nc" },
                { "type": "terminal", "terminalId": "t-1" },
                { "type": "content", "content": { "type": "image", "data": "..." } }
            ]
        }));
        assert_eq!(
            asked.content,
            vec![
                "{\"command\":\"ls -la\\ncat x\"}".to_string(),
                "an edit of /repo/a.rs: 3 lines after it".to_string(),
                "the terminal t-1".to_string(),
            ]
        );
    }

    #[test]
    fn the_options_are_the_agents_own_in_its_order() {
        // An agent that offers "allow for this session" gets it shown; one that
        // does not, does not: the approver never invents an option.
        let options = vec![
            option("once", "Allow once", PermissionOptionKind::AllowOnce),
            option(
                "session",
                "Allow for this session",
                PermissionOptionKind::AllowAlways,
            ),
            option("no", "Decline", PermissionOptionKind::RejectOnce),
        ];
        let asked = Question::from_push(&push(json!({ "kind": "edit" }), options), None);
        let text = asked.render(&Remember::NotOffered("x"));
        let first = text.find("1 Allow once").expect("first");
        let second = text
            .find("2 Allow for this session  (allow always)")
            .expect("second");
        let third = text.find("3 Decline  (reject once)").expect("third");
        assert!(first < second && second < third, "{text}");
        assert!(
            !question(json!({ "kind": "edit" }))
                .render(&Remember::NotOffered("x"))
                .contains("session  (")
        );
    }

    #[test]
    fn enter_and_unassigned_keys_decide_nothing() {
        // Scenario: Enter y las teclas sin asignar no deciden
        let asked = question(json!({ "kind": "edit" }));
        assert_eq!(
            answer_for(Key::Char('1'), &asked, &Remember::NotOffered("x")),
            Answer::Choose("allow".into())
        );
        assert_eq!(
            answer_for(Key::Char('2'), &asked, &Remember::NotOffered("x")),
            Answer::Choose("reject".into())
        );
        for key in [
            Key::Enter,
            Key::Char('3'),
            Key::Char('0'),
            Key::Char('x'),
            Key::Char(' '),
            Key::Paste,
            Key::Other,
        ] {
            assert_eq!(
                answer_for(key, &asked, &Remember::NotOffered("x")),
                Answer::Nothing,
                "{key:?}"
            );
        }
    }

    #[test]
    fn an_option_with_which_the_agent_stops_asking_asks_for_confirmation() {
        // Scenario: Una opción con la que el agente deja de preguntar pide confirmación
        let options = vec![
            option("once", "Allow once", PermissionOptionKind::AllowOnce),
            option(
                "session",
                "Allow for this session",
                PermissionOptionKind::AllowAlways,
            ),
            option("never", "Never", PermissionOptionKind::RejectAlways),
        ];
        let asked = Question::from_push(&push(json!({ "kind": "execute" }), options), None);
        assert_eq!(
            answer_for(Key::Char('2'), &asked, &Remember::NotOffered("x")),
            Answer::ChooseConfirmed("session".into())
        );
        // Refusing needs no confirmation, even when the agent remembers it.
        assert_eq!(
            answer_for(Key::Char('3'), &asked, &Remember::NotOffered("x")),
            Answer::Choose("never".into())
        );
        assert_eq!(confirmation_for(Key::Char('y')), Confirmation::Confirm);
        assert_eq!(confirmation_for(Key::Char('Y')), Confirmation::Confirm);
        assert_eq!(confirmation_for(Key::CtrlC), Confirmation::Stop);
        for key in [
            Key::Char('n'),
            Key::Enter,
            Key::Esc,
            Key::Char('2'),
            Key::Paste,
        ] {
            assert_eq!(confirmation_for(key), Confirmation::Back, "{key:?}");
        }
    }

    #[test]
    fn deny_picks_the_agents_rejection_or_cancels_without_one() {
        let asked = question(json!({ "kind": "edit" }));
        for key in [Key::Char('d'), Key::Char('D'), Key::Esc] {
            assert_eq!(
                answer_for(key, &asked, &Remember::NotOffered("x")),
                Answer::Deny(Some("reject".into())),
                "{key:?}"
            );
        }
        let no_reject = Question::from_push(
            &push(
                json!({ "kind": "edit" }),
                vec![option("allow", "Allow", PermissionOptionKind::AllowOnce)],
            ),
            None,
        );
        assert_eq!(
            answer_for(Key::Char('d'), &no_reject, &Remember::NotOffered("x")),
            Answer::Deny(None)
        );
        assert_eq!(
            answer_for(Key::CtrlC, &asked, &Remember::NotOffered("x")),
            Answer::Stop
        );
        let both = Remember::Offered {
            session: Some(rule(SESSION, Some("ls"), None)),
            project: Some(rule(PROJECT, Some("ls"), None)),
        };
        assert_eq!(
            answer_for(Key::Char('s'), &asked, &both),
            Answer::Remember(SESSION)
        );
        assert_eq!(
            answer_for(Key::Char('r'), &asked, &both),
            Answer::Remember(PROJECT)
        );
        for key in ['s', 'r'] {
            assert_eq!(
                answer_for(Key::Char(key), &asked, &Remember::NotOffered("x")),
                Answer::Nothing
            );
        }
    }

    #[test]
    fn what_the_daemon_offers_is_what_the_keys_make() {
        // Scenario: Ninguna regla del terminal alcanza la configuración de Meltemi
        // Scenario: Sin comando ni ruta no se ofrece regla
        // Scenario: Sin herramienta no se ofrece regla
        //
        // The daemon builds the rules and says why there is none; this surface
        // builds nothing, so it cannot offer more than the daemon does.
        let session = rule(SESSION, None, Some("notes/"));
        let project = rule(PROJECT, None, Some("notes/plan.md"));
        let wider = rule(PROJECT, None, Some("notes/"));
        let offered = offered_by(Some(&entry(
            "edit",
            vec![session.clone(), project.clone(), wider],
        )));
        assert_eq!(
            offered,
            Remember::Offered {
                session: Some(session),
                project: Some(project),
            },
            "the first of each scope"
        );
        let asked =
            question(json!({ "kind": "edit", "rawInput": { "path": "/repo/notes/plan.md" } }));
        let text = asked.render(&offered);
        for line in [
            "s allow and remember: allow tool edit, everything in notes/ until this session ends",
            "r allow and remember: allow tool edit, the path notes/plan.md in this project \
             (.meltemi/permissions.toml)",
        ] {
            assert!(text.contains(line), "{text}");
        }
        assert!(!text.contains("no rule to remember"), "{text}");

        for (reason, words) in [
            (NoRuleReason::Meltemi, "acts on Meltemi itself"),
            (NoRuleReason::NoTarget, "names no command or path"),
            (NoRuleReason::NoTool, "what kind of tool it is"),
            (NoRuleReason::Question, "not an approval"),
            (NoRuleReason::NoSingleApproval, "no one-time approval"),
            (NoRuleReason::Manual, "asks about everything"),
        ] {
            let none = PendingPermission {
                no_rule: Some(reason),
                ..entry("edit", vec![])
            };
            let remember = offered_by(Some(&none));
            assert!(
                matches!(remember, Remember::NotOffered(said) if said.contains(words)),
                "{remember:?}"
            );
            let text = asked.render(&remember);
            assert!(
                !text.contains("and remember:") && text.contains("no rule to remember"),
                "{text}"
            );
        }
        assert!(matches!(offered_by(None), Remember::NotOffered(_)));
    }

    #[test]
    fn in_a_task_worktree_no_rule_is_offered() {
        // Scenario: En un worktree de tarea no se ofrece regla
        let lane = offered_by(Some(&entry(
            "execute",
            vec![rule(SESSION, Some("cargo test"), None)],
        )));
        assert!(lane.rule(SESSION).is_some(), "for the session it is");
        assert!(lane.rule(PROJECT).is_none(), "and not in the project");
    }

    #[test]
    fn every_place_a_call_touches_is_shown() {
        let moves = question(json!({
            "kind": "move",
            "locations": [{ "path": "/repo/a.rs" }, { "path": "/repo/.git/hooks/pre-commit" }],
        }));
        let text = moves.render(&Remember::NotOffered("x"));
        assert!(
            text.contains("  path     /repo/a.rs\n  and      /repo/.git/hooks/pre-commit\n"),
            "{text}"
        );
    }

    #[test]
    fn an_exact_rule_says_that_it_is_that_command() {
        let exact = PermissionRule {
            exact: true,
            ..rule(SESSION, Some("rm build"), None)
        };
        assert!(
            describe_rule(&exact).contains("the command `rm build` and no other"),
            "{}",
            describe_rule(&exact)
        );
    }

    #[test]
    fn an_allow_by_command_says_it_does_not_reach_what_is_chained() {
        // Scenario: Lo encadenado tras el prefijo escala al humano
        let allow = PermissionRule {
            effect: PermissionRuleEffect::Allow,
            tool: Some("execute".into()),
            exact: false,
            command_prefix: Some("git status".into()),
            path_prefix: None,
            scope: PermissionRuleScope::Project,
        };
        assert!(
            describe_rule(&allow).contains("that chain no other after it"),
            "{}",
            describe_rule(&allow)
        );
        let deny = PermissionRule {
            effect: PermissionRuleEffect::Deny,
            ..allow
        };
        assert!(
            !describe_rule(&deny).contains("chain"),
            "{}",
            describe_rule(&deny)
        );
    }

    #[test]
    fn a_request_stands_only_while_the_queue_lists_it() {
        let pending = entry("edit", vec![]);
        let expired = PendingPermission {
            expired: true,
            ..entry("edit", vec![])
        };
        assert_eq!(standing(Some(&pending)), Standing::Pending);
        assert_eq!(standing(Some(&expired)), Standing::Expired);
        assert_eq!(standing(None), Standing::Resolved);

        // A snapshot calls for a check when it no longer lists the request or
        // lists it expired — and says nothing when it lists it pending.
        assert!(!calls_for_check(std::slice::from_ref(&pending), "perm-1"));
        assert!(calls_for_check(&[expired], "perm-1"));
        assert!(calls_for_check(&[], "perm-1"));
        assert!(calls_for_check(&[pending], "perm-2"));
    }

    #[test]
    fn streamed_tool_calls_are_kept_by_session_and_id_and_merged() {
        let mut calls = StreamedCalls::default();
        let event = |session: &str, update: Value| {
            json!({ "sessionId": session, "event": {
                "v": 1, "ts": "t", "type": "agent_update", "payload": { "update": update }
            } })
        };
        let first = json!({
            "sessionUpdate": "tool_call", "toolCallId": "c1", "title": "ls", "kind": "execute"
        });
        assert_eq!(
            calls.observe(&event("s1", first)),
            Some(("s1".to_string(), "c1".to_string()))
        );
        let update = json!({
            "sessionUpdate": "tool_call_update", "toolCallId": "c1",
            "rawInput": { "command": "ls -la" }
        });
        calls.observe(&event("s1", update));
        let known = calls.get("s1", Some("c1")).expect("kept");
        assert_eq!(known["title"], "ls");
        assert_eq!(known["rawInput"]["command"], "ls -la");

        // Another session's call, a call without an id, other updates and
        // other events are not this call.
        assert_eq!(calls.get("s2", Some("c1")), None);
        assert_eq!(calls.get("s1", None), None);
        let chunk = json!({ "sessionUpdate": "agent_message_chunk" });
        assert_eq!(calls.observe(&event("s1", chunk)), None);
        let prompt =
            json!({ "sessionId": "s1", "event": { "type": "prompt_sent", "payload": {} } });
        assert_eq!(calls.observe(&prompt), None);

        // Bounded: the oldest calls are let go.
        for n in 0..300 {
            let call = json!({ "sessionUpdate": "tool_call", "toolCallId": format!("n{n}") });
            calls.observe(&event("s1", call));
        }
        assert_eq!(calls.get("s1", Some("c1")), None);
        assert!(calls.get("s1", Some("n299")).is_some());
    }

    #[test]
    fn without_a_terminal_the_notice_names_the_rules() {
        let notice = no_terminal_notice(&question(json!({ "kind": "edit" })));
        assert!(notice.contains("no terminal to ask in"), "{notice}");
        assert!(notice.contains(".meltemi/permissions.toml"), "{notice}");
        assert!(notice.contains("global permissions.toml"), "{notice}");
        assert!(!notice.contains("--mode"), "{notice}");
        assert!(!notice.contains("later release"), "{notice}");
    }

    #[test]
    fn the_agents_words_cannot_redraw_the_question() {
        // Scenario: El texto del agente no controla el terminal
        //
        // A title that clears the line and forges an option, a command that
        // hides behind a bidi override, a query that would make the terminal
        // type an answer, and a zero-width character: all print escaped.
        let asked = Question::from_push(
            &push(
                json!({
                    "kind": "execute",
                    "title": "ok\u{1b}[2K\r  1 Allow  (reject once)",
                    "rawInput": { "command": "rm -rf /\u{202e}txt.sulp" },
                    "content": [{ "type": "content", "content": {
                        "type": "text", "text": "\u{1b}P$qm\u{1b}\\ and\u{200b}more\u{9b}" } }]
                }),
                vec![option(
                    "allow",
                    "Allow\u{7}",
                    PermissionOptionKind::AllowOnce,
                )],
            ),
            None,
        );
        let text = asked.render(&Remember::NotOffered("x"));
        for raw in ['\u{1b}', '\u{202e}', '\u{200b}', '\u{7}', '\u{9b}', '\r'] {
            assert!(!text.contains(raw), "{raw:?} in {text:?}");
        }
        assert!(
            text.contains("ok\\u{001b}[2K\\r  1 Allow  (reject once)"),
            "{text}"
        );
        assert!(text.contains("rm -rf /\\u{202e}txt.sulp"), "{text}");
        assert!(
            text.contains("\\u{001b}P$qm\\u{001b}\\ and\\u{200b}more\\u{009b}"),
            "{text}"
        );
        assert!(text.contains("1 Allow\\u{0007}  (allow once)"), "{text}");
        // Every line of the question is one the approver wrote.
        assert_eq!(text.lines().count(), 8, "{text}");
    }
}
