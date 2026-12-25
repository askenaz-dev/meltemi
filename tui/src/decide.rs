// SPDX-License-Identifier: Apache-2.0

//! Deciding a waiting permission request from any shell (verbos-del-agent-boss):
//! which of the agent's options `approve` and `deny` choose, the refusals that
//! name the agent's options instead of guessing, and the listing of what waits.
//!
//! Pure, so every rule is testable without a daemon. The daemon does not check
//! that a decided option is one the agent offered — the trays never send any
//! other, because they only draw those — so this module is where a typed id is
//! held to the agent's list (design D2).

use meltemi_proto::{
    InternalTools, PendingPermission, PermissionDecideResult, PermissionOption,
    PermissionOptionKind, PermissionRule, PermissionRuleScope, PermissionRulesResult,
};
use serde_json::{Value, json};

use crate::approver::{Remember, clean, describe_rule, kind_words, offered_by, reject_option};

/// Which way a decision goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    Approve,
    Deny,
}

impl Verdict {
    /// The verb that says it.
    #[must_use]
    pub fn verb(self) -> &'static str {
        match self {
            Self::Approve => "approve",
            Self::Deny => "deny",
        }
    }

    /// Whether an option of this class can say this verdict: an approval
    /// approves, a rejection denies, and neither says the other.
    fn admits(self, kind: PermissionOptionKind) -> bool {
        let approves = matches!(
            kind,
            PermissionOptionKind::AllowOnce | PermissionOptionKind::AllowAlways
        );
        match self {
            Self::Approve => approves,
            Self::Deny => !approves,
        }
    }

    /// The class of option this verdict takes, in words.
    fn class_words(self) -> &'static str {
        match self {
            Self::Approve => "an approval",
            Self::Deny => "a rejection",
        }
    }
}

/// What a verb decides with.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Choice {
    /// One of the options the agent offered for the request.
    Option(PermissionOption),
    /// No option: the request is cancelled. Only denying chooses this, and
    /// only when the agent offered no rejection — exactly what denying does in
    /// the tray and in the terminal.
    Cancel,
}

impl Choice {
    /// The option id that travels in `permission/decide`; `None` cancels.
    #[must_use]
    pub fn option_id(&self) -> Option<&str> {
        match self {
            Self::Option(option) => Some(option.option_id.as_str()),
            Self::Cancel => None,
        }
    }
}

/// Why a verb decided nothing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refusal {
    /// `--option` named an id the agent did not offer for this request.
    NotOffered { option: String },
    /// `--option` named an option of the other class.
    WrongClass {
        option: String,
        kind: PermissionOptionKind,
    },
    /// `approve` without `--option`, and the agent offered no single one-time
    /// approval: none at all, or several to choose between.
    NoSingleApproval { count: usize },
}

/// The option a verdict decides with, from what the agent offered for this
/// request and what the command line named.
///
/// Without `--option`: approving takes the one-time approval when the agent
/// offered exactly one — with several, picking the first would be a guess, and
/// a permanent approval is never taken by default —; denying takes the agent's
/// rejection, the same one the tray and the terminal take, or cancels when it
/// offered none. With `--option`: the named option, if the agent offered it for
/// this request and it says this verdict.
///
/// # Errors
///
/// A [`Refusal`] when the command line does not say enough to decide without
/// guessing, or names what the agent did not offer.
pub fn choose(
    verdict: Verdict,
    options: &[PermissionOption],
    named: Option<&str>,
) -> Result<Choice, Refusal> {
    if let Some(named) = named {
        let Some(option) = options.iter().find(|option| option.option_id == named) else {
            return Err(Refusal::NotOffered {
                option: named.to_string(),
            });
        };
        if !verdict.admits(option.kind) {
            return Err(Refusal::WrongClass {
                option: named.to_string(),
                kind: option.kind,
            });
        }
        return Ok(Choice::Option(option.clone()));
    }
    match verdict {
        Verdict::Approve => {
            let mut once = options
                .iter()
                .filter(|option| option.kind == PermissionOptionKind::AllowOnce);
            match (once.next(), once.next()) {
                (Some(only), None) => Ok(Choice::Option(only.clone())),
                _ => Err(Refusal::NoSingleApproval {
                    count: options
                        .iter()
                        .filter(|option| option.kind == PermissionOptionKind::AllowOnce)
                        .count(),
                }),
            }
        }
        Verdict::Deny => {
            Ok(reject_option(options)
                .map_or(Choice::Cancel, |option| Choice::Option(option.clone())))
        }
    }
}

/// The rule `--remember` makes: the first the daemon offers of that scope.
///
/// # Errors
///
/// Why there is none, in words, when the daemon offers none.
pub fn rule_to_make(
    entry: &PendingPermission,
    scope: PermissionRuleScope,
) -> Result<PermissionRule, String> {
    let offered = offered_by(Some(entry));
    if let Some(rule) = offered.rule(scope) {
        return Ok(rule.clone());
    }
    let why = match offered {
        Remember::NotOffered(reason) => reason,
        Remember::Offered { .. } => {
            "this session works in a task lane, where a rule of the project would be removed \
             with it; `--remember session` keeps it until the session ends"
        }
    };
    Err(format!(
        "no rule can be made from {}: {why} — nothing was decided",
        clean(&entry.request_id)
    ))
}

/// What became of the rule a decision made, in words.
#[must_use]
pub fn made_line(rule: &PermissionRule, answer: &PermissionDecideResult) -> String {
    let rule = describe_rule(rule);
    match (answer.rule_saved, &answer.rule_file) {
        (Some(false), Some(file)) => format!(
            "the rule governs the live sessions, but it could not be written to {}: {rule}",
            clean(file)
        ),
        // Written, and not accepted on this machine: it governs now, and the
        // next session asks for it (reglas-de-un-repositorio-ajeno D4).
        (_, Some(file)) if answer.rule_accepted == Some(false) => format!(
            "remembered: {rule} · written to {}, but not accepted on this machine: the next \
             session will ask for it (meltemi projects accept)",
            clean(file)
        ),
        (_, Some(file)) => format!("remembered: {rule} · written to {}", clean(file)),
        _ => format!("remembered: {rule}"),
    }
}

/// What a session does with the agent's internal tools, as its last line: that
/// they pass, or that they ask and why (herramientas-internas-del-agente,
/// Pantallas). The reason is in the words a person would look up: the mode, the
/// key of the configuration, or who pilots the agent.
#[must_use]
///
/// `None` for an answer this client does not know: a later daemon's reason is
/// not guessed at, and nothing is printed for it.
pub fn internal_tools_line(does: InternalTools) -> Option<&'static str> {
    Some(match does {
        InternalTools::Pass => "internal tools of the agent pass without asking",
        InternalTools::AskManual => "internal tools of the agent ask (manual)",
        InternalTools::AskConfig => "internal tools of the agent ask (internal-tools = \"ask\")",
        InternalTools::AskAgent => {
            "internal tools of the agent ask (no adapter of Meltemi's own pilots this agent)"
        }
        InternalTools::Deny => {
            "internal tools of the agent are denied (what governs this session refuses them)"
        }
        InternalTools::Unknown => return None,
    })
}

/// What governs a live session: its autonomy, each rule with the number
/// `forget` takes and where it is written, and what it does with the agent's
/// internal tools when the daemon says.
#[must_use]
pub fn render_rules(read: &PermissionRulesResult) -> String {
    let mut out = governing_lines(read);
    // A daemon that does not say is not made to say it: absent is not "pass".
    if let Some(line) = read.internal_tools.and_then(internal_tools_line) {
        out.push('\n');
        out.push_str(line);
    }
    if let Some(line) = waiting_line(read) {
        out.push('\n');
        out.push_str(&line);
    }
    out
}

/// How many rules of the project wait for acceptance on this machine, apart
/// from what governs (reglas-de-un-repositorio-ajeno D6).
fn waiting_line(read: &PermissionRulesResult) -> Option<String> {
    let count = read.waiting.len();
    (count > 0).then(|| {
        format!(
            "{count} rule{} of the project wait{} for your acceptance and govern nothing here: \
             meltemi projects rules",
            if count == 1 { "" } else { "s" },
            if count == 1 { "s" } else { "" }
        )
    })
}

/// The autonomy and the rules, as they were said before internal tools were.
fn governing_lines(read: &PermissionRulesResult) -> String {
    let mode = read.mode.map_or("rules", |mode| mode.as_str());
    // While `full` is in force, until when it lasts and what it goes back to:
    // it is the one mode that ends on its own (modo-sin-preguntas D4, D7).
    let mode = match read.until {
        Some(until) => format!(
            "{mode} {}, then back to {}",
            crate::full::cli_reach(until),
            read.returns_to.map_or("rules", |mode| mode.as_str())
        ),
        None => mode.to_string(),
    };
    if read.rules.is_empty() {
        return format!("autonomy: {mode} · no rule reaches this session");
    }
    let mut lines = vec![format!(
        "autonomy: {mode} · {} rule{}",
        read.rules.len(),
        if read.rules.len() == 1 { "" } else { "s" }
    )];
    for (at, one) in read.rules.iter().enumerate() {
        let place = one
            .file
            .as_deref()
            .map_or_else(String::new, |file| format!(" · {}", clean(file)));
        lines.push(format!("  {}  {}{place}", at + 1, describe_rule(&one.rule)));
    }
    if read.rules.iter().any(|one| one.file.is_none()) {
        lines.push("take one of the session back: meltemi forget <session> <number>".into());
    }
    lines.join("\n")
}

/// The agent's options in words, each with the id `--option` takes.
#[must_use]
pub fn option_list(options: &[PermissionOption]) -> String {
    if options.is_empty() {
        return "the agent offered none".to_string();
    }
    options
        .iter()
        .map(|option| {
            format!(
                "`{}` {} ({})",
                clean(&option.option_id),
                clean(&option.name),
                kind_words(option.kind)
            )
        })
        .collect::<Vec<_>>()
        .join(" · ")
}

/// A refusal in words: what the command line lacked, and the agent's options.
#[must_use]
pub fn refusal_message(
    verdict: Verdict,
    request: &str,
    options: &[PermissionOption],
    refusal: &Refusal,
) -> String {
    let request = clean(request);
    let listed = option_list(options);
    match refusal {
        Refusal::NotOffered { option } => format!(
            "the agent offered no option `{}` for {request}; its options: {listed} — nothing was \
             decided",
            clean(option)
        ),
        Refusal::WrongClass { option, kind } => {
            let other = match verdict {
                Verdict::Approve => Verdict::Deny,
                Verdict::Deny => Verdict::Approve,
            };
            format!(
                "`{}` is {} ({}), not {}: `meltemi {} {request} --option {}` decides with it — \
                 nothing was decided",
                clean(option),
                other.class_words(),
                kind_words(*kind),
                verdict.class_words(),
                other.verb(),
                clean(option)
            )
        }
        Refusal::NoSingleApproval { count: 0 } => format!(
            "the agent offered no one-time approval for {request}; name one of its options with \
             `--option` (naming it is consent): {listed} — nothing was decided"
        ),
        Refusal::NoSingleApproval { count } => format!(
            "the agent offered {count} one-time approvals for {request}, and choosing one for you \
             would be a guess; name it with `--option`: {listed} — nothing was decided"
        ),
    }
}

/// Why a decision was not applied: the request no longer waits.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NotWaiting {
    /// The queue does not list it.
    Absent,
    /// The queue lists it as expired.
    Expired,
    /// It was waiting when read, and the daemon answered that another decision
    /// resolved it first.
    LostRace,
}

/// A decision that was not applied, in words.
#[must_use]
pub fn not_waiting_message(request: &str, why: NotWaiting) -> String {
    let request = clean(request);
    match why {
        NotWaiting::Absent => format!(
            "{request} is not waiting for a decision: it was decided on another surface, its \
             session stopped, or no such request exists — nothing was decided (`meltemi \
             permissions` lists what waits)"
        ),
        NotWaiting::Expired => format!(
            "{request} is not waiting for a decision: it expired under the daemon's wait policy — \
             nothing was decided"
        ),
        NotWaiting::LostRace => format!(
            "{request} was resolved elsewhere a moment before this decision reached it: the first \
             decision wins, and this one was not applied"
        ),
    }
}

/// What a decision that was applied says, in words.
#[must_use]
pub fn decided_line(verdict: Verdict, entry: &PendingPermission, choice: &Choice) -> String {
    let request = clean(&entry.request_id);
    let session = clean(&entry.session_id);
    let done = match verdict {
        Verdict::Approve => "approved",
        Verdict::Deny => "denied",
    };
    match choice {
        Choice::Option(option) => format!(
            "{done} {request} with `{}` — {} ({}) · session {session}",
            clean(&option.option_id),
            clean(&option.name),
            kind_words(option.kind)
        ),
        Choice::Cancel => format!(
            "{done} {request}: the agent offered no rejection, so it was cancelled · session \
             {session}"
        ),
    }
}

/// What a decision that was applied says, as data.
#[must_use]
pub fn decided_value(verdict: Verdict, entry: &PendingPermission, choice: &Choice) -> Value {
    let kind = match choice {
        Choice::Option(option) => serde_json::to_value(option.kind).unwrap_or(Value::Null),
        Choice::Cancel => Value::Null,
    };
    json!({
        "requestId": entry.request_id,
        "sessionId": entry.session_id,
        "decision": verdict.verb(),
        "optionId": choice.option_id(),
        "optionKind": kind,
        "status": "applied",
    })
}

/// How long something has waited, in the words a column can hold.
fn span(seconds: u64) -> String {
    match seconds {
        0..60 => format!("{seconds}s"),
        60..3600 => format!("{}m{:02}s", seconds / 60, seconds % 60),
        _ => format!("{}h{:02}m", seconds / 3600, (seconds % 3600) / 60),
    }
}

/// When a request stops waiting, in words.
fn expiry(entry: &PendingPermission) -> String {
    if entry.expired {
        return "expired".to_string();
    }
    match entry.expires_in_seconds {
        Some(seconds) if seconds > 0 => format!("expires in {}", span(seconds.unsigned_abs())),
        Some(_) => "expiring".to_string(),
        None => "no deadline".to_string(),
    }
}

/// The listing of what waits (design D10): the totals first, the columns as
/// wide as their content, the agent's options under each request with the id
/// `--option` takes, and every word of the agent's escaped.
#[must_use]
pub fn render_pending(pending: &[PendingPermission]) -> String {
    use std::fmt::Write;
    let expired = pending.iter().filter(|entry| entry.expired).count();
    let waiting = pending.len() - expired;
    if pending.is_empty() {
        return "nothing is waiting for a decision".to_string();
    }
    let mut out = format!("{waiting} waiting for a decision");
    if expired > 0 {
        let _ = write!(
            out,
            " · {expired} expired (no longer decidable; shown until the daemon prunes them)"
        );
    }

    let rows: Vec<[String; 6]> = pending
        .iter()
        .map(|entry| {
            [
                clean(&entry.request_id),
                format!("waited {}", span(entry.waiting_seconds)),
                expiry(entry),
                clean(&entry.session_id),
                clean(&entry.tool),
                clean(&entry.summary),
            ]
        })
        .collect();
    // Every column but the last is as wide as its widest cell; the title is
    // last and never padded, because trailing spaces are noise.
    let mut widths = [0usize; 5];
    for row in &rows {
        for (width, cell) in widths.iter_mut().zip(row.iter()) {
            *width = (*width).max(cell.chars().count());
        }
    }
    for (row, entry) in rows.iter().zip(pending) {
        let _ = write!(out, "\n  ");
        for (cell, width) in row.iter().take(5).zip(widths) {
            let _ = write!(out, "{cell:<width$}  ");
        }
        let _ = write!(out, "{}", row[5]);
        // On a line of its own, where no word of the agent's can stand: the
        // title above is the agent's to write.
        if entry.internal {
            let _ = write!(
                out,
                "\n      internal tool: it only organises the agent's own work"
            );
        }
        if let Some(what) = entry.command.as_ref().or(entry.path.as_ref()) {
            let _ = write!(out, "\n      would touch: {}", clean(what));
        }
        for path in &entry.more_paths {
            let _ = write!(out, "\n                   {}", clean(path));
        }
        let _ = write!(out, "\n      options: {}", option_list(&entry.options));
        if let Remember::Offered { session, project } = offered_by(Some(entry)) {
            for (name, rule) in [("session", session), ("project", project)] {
                if let Some(rule) = rule {
                    let _ = write!(out, "\n      --remember {name}: {}", describe_rule(&rule));
                }
            }
        }
    }
    if waiting > 0 {
        let _ = write!(
            out,
            "\ndecide one: meltemi approve <request> [--remember session|project] | meltemi deny \
             <request> [--option <option-id>]\nthe full request (command, paths) is in its session's record: meltemi \
             log <session>"
        );
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn option(id: &str, name: &str, kind: PermissionOptionKind) -> PermissionOption {
        PermissionOption {
            option_id: id.into(),
            name: name.into(),
            kind,
        }
    }

    fn usual() -> Vec<PermissionOption> {
        vec![
            option("allow", "Allow", PermissionOptionKind::AllowOnce),
            option("reject", "Reject", PermissionOptionKind::RejectOnce),
        ]
    }

    fn entry(request: &str, title: &str, options: Vec<PermissionOption>) -> PendingPermission {
        PendingPermission {
            coordinator_session_id: None,
            request_id: request.into(),
            session_id: "0b7c2f1e-sess".into(),
            tool: "execute".into(),
            summary: title.into(),
            options,
            waiting_seconds: 123,
            expires_in_seconds: None,
            expired: false,
            ..PendingPermission::default()
        }
    }

    #[test]
    fn approving_takes_the_single_one_time_approval_and_denying_the_rejection() {
        assert_eq!(
            choose(Verdict::Approve, &usual(), None),
            Ok(Choice::Option(usual()[0].clone()))
        );
        assert_eq!(
            choose(Verdict::Deny, &usual(), None),
            Ok(Choice::Option(usual()[1].clone()))
        );
        // Without a rejection, denying cancels — as in the tray and the
        // terminal.
        let only_allow = vec![option("allow", "Allow", PermissionOptionKind::AllowOnce)];
        assert_eq!(choose(Verdict::Deny, &only_allow, None), Ok(Choice::Cancel));
        assert_eq!(Choice::Cancel.option_id(), None);
    }

    #[test]
    fn a_permanent_approval_is_never_taken_by_default() {
        let always = vec![
            option("always", "Always allow", PermissionOptionKind::AllowAlways),
            option("reject", "Reject", PermissionOptionKind::RejectOnce),
        ];
        assert_eq!(
            choose(Verdict::Approve, &always, None),
            Err(Refusal::NoSingleApproval { count: 0 })
        );
        // Naming it is consent.
        assert_eq!(
            choose(Verdict::Approve, &always, Some("always")),
            Ok(Choice::Option(always[0].clone()))
        );
        let said = refusal_message(
            Verdict::Approve,
            "perm-2",
            &always,
            &Refusal::NoSingleApproval { count: 0 },
        );
        assert!(said.contains("no one-time approval for perm-2"), "{said}");
        assert!(
            said.contains("`always` Always allow (allow always)"),
            "{said}"
        );
        assert!(said.contains("nothing was decided"), "{said}");
    }

    #[test]
    fn several_approvals_demand_that_one_be_named() {
        // Scenario: Varias aprobaciones exigen nombrar una
        let two = vec![
            option("option-0", "Rewrite it", PermissionOptionKind::AllowOnce),
            option("option-1", "Patch it", PermissionOptionKind::AllowOnce),
        ];
        let refused = choose(Verdict::Approve, &two, None);
        assert_eq!(refused, Err(Refusal::NoSingleApproval { count: 2 }));
        let said = refusal_message(Verdict::Approve, "perm-5", &two, &refused.unwrap_err());
        assert!(said.contains("2 one-time approvals"), "{said}");
        assert!(said.contains("would be a guess"), "{said}");
        assert!(
            said.contains("`option-0` Rewrite it (allow once)"),
            "{said}"
        );
        assert!(said.contains("`option-1` Patch it (allow once)"), "{said}");
        // Named, either one decides.
        assert_eq!(
            choose(Verdict::Approve, &two, Some("option-1")),
            Ok(Choice::Option(two[1].clone()))
        );
    }

    #[test]
    fn an_option_the_agent_did_not_offer_or_of_the_other_class_is_refused() {
        assert_eq!(
            choose(Verdict::Approve, &usual(), Some("allow_always")),
            Err(Refusal::NotOffered {
                option: "allow_always".into()
            })
        );
        // Ids are the agent's, compared exactly.
        assert!(choose(Verdict::Approve, &usual(), Some("Allow")).is_err());
        let wrong = choose(Verdict::Approve, &usual(), Some("reject"));
        assert_eq!(
            wrong,
            Err(Refusal::WrongClass {
                option: "reject".into(),
                kind: PermissionOptionKind::RejectOnce,
            })
        );
        let said = refusal_message(Verdict::Approve, "perm-1", &usual(), &wrong.unwrap_err());
        assert!(
            said.contains("`reject` is a rejection (reject once), not an approval"),
            "{said}"
        );
        assert!(
            said.contains("`meltemi deny perm-1 --option reject`"),
            "{said}"
        );
        assert_eq!(
            choose(Verdict::Deny, &usual(), Some("allow")),
            Err(Refusal::WrongClass {
                option: "allow".into(),
                kind: PermissionOptionKind::AllowOnce,
            })
        );
    }

    #[test]
    fn the_listing_opens_with_its_totals_and_aligns_by_content() {
        let mut long = entry("perm-12", "Run cargo test", usual());
        long.tool = "a-much-longer-tool".into();
        let mut old = entry("perm-3", "Edit notes/plan.md", usual());
        old.expired = true;
        old.waiting_seconds = 7;
        let listing = render_pending(&[entry("perm-4", "Read the tree", usual()), long, old]);
        let lines: Vec<&str> = listing.lines().collect();
        assert_eq!(
            lines[0],
            "2 waiting for a decision · 1 expired (no longer decidable; shown until the daemon \
             prunes them)"
        );
        // The titles start in one column whatever the tool's length.
        let rows: Vec<&&str> = lines
            .iter()
            .filter(|line| line.starts_with("  perm"))
            .collect();
        assert_eq!(rows.len(), 3, "{listing}");
        let column = |row: &str, title: &str| row.find(title).expect("the title is shown");
        assert_eq!(
            column(rows[0], "Read the tree"),
            column(rows[1], "Run cargo test")
        );
        assert_eq!(
            column(rows[1], "Run cargo test"),
            column(rows[2], "Edit notes/plan.md")
        );
        assert!(rows[0].contains("waited 2m03s"), "{listing}");
        assert!(rows[0].contains("no deadline"), "{listing}");
        assert!(rows[2].contains("expired"), "{listing}");
        assert!(
            listing.contains("options: `allow` Allow (allow once) · `reject` Reject (reject once)"),
            "{listing}"
        );
        assert!(listing.contains("meltemi log <session>"), "{listing}");
        assert_eq!(render_pending(&[]), "nothing is waiting for a decision");
    }

    fn rule(scope: PermissionRuleScope) -> PermissionRule {
        PermissionRule {
            effect: meltemi_proto::PermissionRuleEffect::Allow,
            tool: Some("execute".into()),
            exact: false,
            command_prefix: Some("cargo test".into()),
            path_prefix: None,
            scope,
        }
    }

    #[test]
    fn remembering_makes_the_offered_rule_or_says_why_there_is_none() {
        // Scenario: Recordar sin propuesta no decide
        let mut offering = entry("perm-1", "Run cargo test", usual());
        offering.command = Some("cargo test".into());
        offering.offers = vec![rule(PermissionRuleScope::Session)];
        assert_eq!(
            rule_to_make(&offering, PermissionRuleScope::Session),
            Ok(rule(PermissionRuleScope::Session))
        );
        let lane = rule_to_make(&offering, PermissionRuleScope::Project).unwrap_err();
        assert!(lane.contains("task lane") && lane.contains("nothing was decided"));
        let mut none = entry("perm-2", "Ask", usual());
        none.no_rule = Some(meltemi_proto::NoRuleReason::NoTarget);
        let why = rule_to_make(&none, PermissionRuleScope::Session).unwrap_err();
        assert!(why.contains("names no command or path"), "{why}");

        let listing = render_pending(&[offering]);
        assert!(listing.contains("would touch: cargo test"), "{listing}");
        assert!(
            listing.contains("--remember session: allow tool execute, commands starting with"),
            "{listing}"
        );
    }

    #[test]
    fn the_rule_that_was_made_says_where_it_is_and_whether_it_was_kept() {
        let answer = |saved, file: Option<&str>| PermissionDecideResult {
            status: meltemi_proto::PermissionDecideStatus::Applied,
            rule_saved: Some(saved),
            rule_file: file.map(Into::into),
            rule_accepted: None,
        };
        let project = rule(PermissionRuleScope::Project);
        assert!(made_line(&project, &answer(true, Some("p.toml"))).contains("written to p.toml"));
        assert!(
            made_line(&project, &answer(false, Some("p.toml"))).contains("could not be written")
        );
        let session = made_line(&rule(PermissionRuleScope::Session), &answer(true, None));
        assert!(session.ends_with("until this session ends"), "{session}");
        let unaccepted = PermissionDecideResult {
            rule_accepted: Some(false),
            ..answer(true, Some("p.toml"))
        };
        let said = made_line(&project, &unaccepted);
        assert!(said.contains("not accepted on this machine"), "{said}");
    }

    #[test]
    fn the_rules_say_until_when_full_lasts_and_what_it_goes_back_to() {
        // Scenario: full dice su alcance
        use meltemi_proto::{AutonomyMode, AutonomyUntil};
        let governing = |until, returns_to| PermissionRulesResult {
            waiting: vec![],
            mode: Some(AutonomyMode::Full),
            until: Some(until),
            returns_to,
            rules: vec![],
            internal_tools: None,
        };
        assert_eq!(
            render_rules(&governing(AutonomyUntil::Turn, Some(AutonomyMode::Semi))),
            "autonomy: full until this turn ends, then back to semi · no rule reaches this \
             session"
        );
        // Back to the rules alone has a name too.
        assert_eq!(
            render_rules(&governing(AutonomyUntil::Session, None)),
            "autonomy: full for the whole session, then back to rules · no rule reaches this \
             session"
        );
    }

    // Scenario: rules dice que las internas pasan
    // Scenario: rules dice por qué preguntan
    // Scenario: rules dice que un flujo que deniega todo las deniega
    // Scenario: Una razón que la CLI no conoce no rompe rules
    #[test]
    fn the_rules_say_whether_the_agents_internal_tools_pass_or_ask_and_why() {
        use meltemi_proto::AutonomyMode;
        let governing = |mode, does| PermissionRulesResult {
            waiting: vec![],
            mode,
            until: None,
            returns_to: None,
            rules: vec![meltemi_proto::ReachingRule {
                rule: rule(PermissionRuleScope::Session),
                file: None,
            }],
            internal_tools: does,
        };
        let last = |read: &PermissionRulesResult| {
            render_rules(read)
                .lines()
                .last()
                .expect("a line")
                .to_string()
        };

        // A session with no mode: they pass, and it is the last line.
        let passing = governing(None, Some(InternalTools::Pass));
        let said = render_rules(&passing);
        let lines: Vec<&str> = said.lines().collect();
        assert_eq!(lines[0], "autonomy: rules · 1 rule");
        assert!(lines[1].starts_with("  1  allow"), "{said}");
        assert_eq!(
            lines.last(),
            Some(&"internal tools of the agent pass without asking"),
            "{said}"
        );
        // A session that asks about everything: they ask, and it is the mode.
        assert_eq!(
            last(&governing(
                Some(AutonomyMode::Manual),
                Some(InternalTools::AskManual)
            )),
            "internal tools of the agent ask (manual)"
        );
        // The switch, by the key a person would look for in their files.
        assert_eq!(
            last(&governing(None, Some(InternalTools::AskConfig))),
            "internal tools of the agent ask (internal-tools = \"ask\")"
        );
        // And an agent nobody vouches for.
        assert_eq!(
            last(&governing(None, Some(InternalTools::AskAgent))),
            "internal tools of the agent ask (no adapter of Meltemi's own pilots this agent)"
        );
        // With no rule at all the line is still there, under the first.
        let bare = PermissionRulesResult {
            waiting: vec![],
            rules: vec![],
            ..passing.clone()
        };
        assert_eq!(
            render_rules(&bare),
            "autonomy: rules · no rule reaches this session\ninternal tools of the agent pass \
             without asking"
        );

        // A flow that refuses everything, or a rule that refuses these.
        assert_eq!(
            last(&governing(None, Some(InternalTools::Deny))),
            "internal tools of the agent are denied (what governs this session refuses them)"
        );
        // A reason this client does not know yet: nothing is printed for it,
        // and the rest of the answer is read.
        let later: PermissionRulesResult = serde_json::from_value(serde_json::json!({
            "mode": "manual", "rules": [], "internalTools": "ask_policy"
        }))
        .expect("an answer with a reason of a later daemon");
        assert_eq!(later.internal_tools, Some(InternalTools::Unknown));
        assert_eq!(
            render_rules(&later),
            "autonomy: manual · no rule reaches this session"
        );

        // A daemon that does not say is not made to say it: nothing is printed,
        // least of all that they pass.
        let older = governing(None, None);
        assert!(
            !render_rules(&older).contains("internal tools"),
            "{}",
            render_rules(&older)
        );
    }

    // Scenario: permissions marca la herramienta interna
    #[test]
    fn the_listing_marks_the_request_the_daemon_declares_internal() {
        let mut internal = entry("perm-1", "ToolSearch", usual());
        internal.tool = "other".into();
        internal.internal = true;
        // One that says of itself what only the daemon may say of it.
        let mut posing = entry("perm-2", "internal tool: it only organises", usual());
        posing.tool = "internal".into();
        let listing = render_pending(&[internal.clone(), posing]);
        let lines: Vec<&str> = listing.lines().collect();
        let row = lines
            .iter()
            .position(|line| line.starts_with("  perm-1"))
            .expect("the request");
        assert_eq!(
            lines[row + 1],
            "      internal tool: it only organises the agent's own work",
            "{listing}"
        );
        assert!(lines[row + 2].starts_with("      options:"), "{listing}");
        assert_eq!(
            lines
                .iter()
                .filter(|line| line.starts_with("      internal tool"))
                .count(),
            1,
            "the mark is a line of its own, and only the daemon's word puts it there:\n{listing}"
        );
        // As a field for a script: the entry as the daemon gave it.
        let wire = serde_json::to_value(&internal).expect("serializes");
        assert_eq!(wire["internal"], true);
    }

    #[test]
    fn the_rules_are_numbered_and_say_where_they_are_written() {
        let read = PermissionRulesResult {
            waiting: vec![],
            until: None,
            returns_to: None,
            mode: None,
            rules: vec![
                meltemi_proto::ReachingRule {
                    rule: rule(PermissionRuleScope::Session),
                    file: None,
                },
                meltemi_proto::ReachingRule {
                    rule: rule(PermissionRuleScope::Global),
                    file: Some("/home/u/permissions.toml".into()),
                },
            ],
            internal_tools: None,
        };
        let said = render_rules(&read);
        let lines: Vec<&str> = said.lines().collect();
        assert_eq!(lines[0], "autonomy: rules · 2 rules");
        assert!(lines[1].starts_with("  1  allow") && lines[1].ends_with("session ends"));
        assert!(lines[2].starts_with("  2  allow") && lines[2].ends_with("permissions.toml"));
        assert!(lines[3].contains("meltemi forget"), "{said}");
        let none = PermissionRulesResult {
            waiting: vec![],
            until: None,
            returns_to: None,
            mode: Some(meltemi_proto::AutonomyMode::Semi),
            rules: vec![],
            internal_tools: None,
        };
        assert_eq!(
            render_rules(&none),
            "autonomy: semi · no rule reaches this session"
        );
    }

    #[test]
    fn the_listing_escapes_what_the_agent_wrote() {
        // Scenario: El listado escapa el texto del agente
        let mut hostile = entry(
            "perm-9",
            "Run \u{1b}[2J rm -rf \u{202e}txt.exe",
            vec![option(
                "allow\u{7}",
                "Allow\u{1b}]0;owned\u{7}",
                PermissionOptionKind::AllowOnce,
            )],
        );
        hostile.tool = "exec\u{200b}ute".into();
        let listing = render_pending(&[hostile]);
        assert!(
            !listing.contains('\u{1b}')
                && !listing.contains('\u{7}')
                && !listing.contains('\u{202e}')
                && !listing.contains('\u{200b}'),
            "no character the terminal would obey: {listing:?}"
        );
        assert!(
            listing.contains("Run \\u{001b}[2J rm -rf \\u{202e}txt.exe"),
            "{listing}"
        );
        assert!(listing.contains("exec\\u{200b}ute"), "{listing}");
        assert!(listing.contains("`allow\\u{0007}`"), "{listing}");
    }

    #[test]
    fn the_decision_names_the_option_or_says_it_cancelled() {
        let approved = entry("perm-1", "t", usual());
        let choice = choose(Verdict::Approve, &usual(), None).unwrap();
        assert_eq!(
            decided_line(Verdict::Approve, &approved, &choice),
            "approved perm-1 with `allow` — Allow (allow once) · session 0b7c2f1e-sess"
        );
        let value = decided_value(Verdict::Approve, &approved, &choice);
        assert_eq!(value["optionId"], "allow");
        assert_eq!(value["optionKind"], "allow_once");
        assert_eq!(value["decision"], "approve");
        assert_eq!(value["status"], "applied");

        let cancelled = decided_line(Verdict::Deny, &approved, &Choice::Cancel);
        assert!(cancelled.contains("offered no rejection, so it was cancelled"));
        let value = decided_value(Verdict::Deny, &approved, &Choice::Cancel);
        assert_eq!(value["optionId"], Value::Null);
        assert_eq!(value["decision"], "deny");
    }

    #[test]
    fn a_decision_not_applied_says_why() {
        assert!(not_waiting_message("perm-1", NotWaiting::Absent).contains("nothing was decided"));
        assert!(not_waiting_message("perm-1", NotWaiting::Expired).contains("expired"));
        assert!(
            not_waiting_message("perm-1", NotWaiting::LostRace).contains("the first decision wins")
        );
        // An id is echoed escaped: it came from the command line, and it is
        // printed back to a terminal.
        assert!(!not_waiting_message("perm\u{1b}[2J", NotWaiting::Absent).contains('\u{1b}'));
    }
}
