// SPDX-License-Identifier: Apache-2.0

//! The mode that stops asking, in words (modo-sin-preguntas D3, D4, D7, D8).
//!
//! The daemon decides every call and counts what the mode granted; nothing
//! here decides anything. This is what a person reads: the warning before the
//! mode is put in force, until when it lasts, and the account when it ends.
//! The shell and the scriptable CLI say all three from here, with the
//! sentences of the desktop, so the same stretch never reads two ways.
//!
//! What the agent wrote — the files an account names — is escaped before it
//! reaches a terminal ([`clean`]).

use meltemi_client::rpc::Peer;
use meltemi_proto::{
    AutonomyExit, AutonomyMode, AutonomyUntil, CheckpointListParams, CheckpointListResult,
    FullTally, PermissionRuleEffect, ReachingRule, methods,
};
use serde::Deserialize;
use serde_json::Value;

use crate::approver::clean;
use crate::shell::messages::{Lang, Msg, text};
use crate::shell::pulse::epoch_secs;
use crate::shell::render::mode_label;

/// The change a free session's restore point is filed under, with the
/// session's own id as its task: how the daemon names it, and how the desktop
/// finds it. Asking the same question in the same place is what keeps the two
/// warnings from disagreeing.
const FREE_CHANGE: &str = "free";

/// Whether a session has a restore point, as far as this surface could read.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum RestorePoint {
    /// Taken at this instant (RFC 3339, UTC, as the daemon wrote it).
    At(String),
    /// It has none: what the agent deletes stays deleted.
    None,
    /// Nobody could say. The warning leaves the line out rather than guess.
    #[default]
    Unknown,
}

/// The two facts of the warning that have to be read from the daemon: what
/// stays the same, for one session, while the mode is in force.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Facts {
    /// How many written `deny` rules reach the session; `None` when the rules
    /// could not be read.
    pub denies: Option<usize>,
    /// Its restore point.
    pub restore: RestorePoint,
}

/// How many of the rules that reach a session deny: the net a person keeps
/// under the mode.
#[must_use]
pub fn denies_in(rules: &[ReachingRule]) -> usize {
    rules
        .iter()
        .filter(|one| one.rule.effect == PermissionRuleEffect::Deny)
        .count()
}

/// Reads the restore point of a session from the project's own record
/// (`checkpoint/list`). A session that continues a conversation takes none,
/// and neither does one in a folder without history: both read as
/// [`RestorePoint::None`], which is what the daemon will act on.
pub async fn restore_point(peer: &Peer, project_root: &str, session_id: &str) -> RestorePoint {
    let params = CheckpointListParams {
        project_root: project_root.to_string(),
        change: Some(FREE_CHANGE.to_string()),
    };
    let Ok(value) = peer.request(methods::CHECKPOINT_LIST, &params).await else {
        return RestorePoint::Unknown;
    };
    let Ok(listed) = serde_json::from_value::<CheckpointListResult>(value) else {
        return RestorePoint::Unknown;
    };
    listed
        .checkpoints
        .into_iter()
        .find(|one| one.task == session_id)
        .map_or(RestorePoint::None, |one| RestorePoint::At(one.created_at))
}

/// The moment of a restore point as a person reads it: the hour, and the day
/// too when it is older than a day or the present is not known.
///
/// In UTC, and saying so: the daemon writes UTC and this binary carries no
/// time zone to turn it into the wall clock's. A moment it cannot read is
/// shown as it was written.
fn moment(at: &str, now: Option<i64>, lang: Lang) -> String {
    let Some(taken) = epoch_secs(at) else {
        return clean(at);
    };
    // `epoch_secs` held the instant to its shape, so these are its digits.
    let (day, hour) = (&at[..10], format!("{} UTC", &at[11..16]));
    match now {
        Some(now) if now - taken < 86_400 => hour,
        _ => text(Msg::FullAskRestoreDay, lang)
            .replace("{hour}", &hour)
            .replace("{day}", day),
    }
}

/// What stays the same while the mode is in force, line by line and in the
/// order the desktop says it (design "Pantallas"). The restore point is left
/// out when nobody could read it.
#[must_use]
pub fn stays(facts: &Facts, now: Option<i64>, lang: Lang) -> Vec<String> {
    let denies = match facts.denies {
        None => text(Msg::FullAskDenies, lang).to_string(),
        Some(0) => text(Msg::FullAskDeniesNone, lang).to_string(),
        Some(1) => text(Msg::FullAskDeniesOne, lang).to_string(),
        Some(many) => text(Msg::FullAskDeniesMany, lang).replace("{n}", &many.to_string()),
    };
    let restore = match &facts.restore {
        RestorePoint::At(at) => {
            Some(text(Msg::FullAskRestoreAt, lang).replace("{time}", &moment(at, now, lang)))
        }
        RestorePoint::None => Some(text(Msg::FullAskRestoreNone, lang).to_string()),
        RestorePoint::Unknown => None,
    };
    let mut lines = vec![
        denies,
        text(Msg::FullAskRules, lang).to_string(),
        text(Msg::FullAskLog, lang).to_string(),
    ];
    lines.extend(restore);
    lines.push(text(Msg::FullAskQuestions, lang).to_string());
    lines.push(text(Msg::FullAskWindow, lang).to_string());
    lines
}

/// The reach beside the mode's name: "este turno", "the whole session".
#[must_use]
pub fn reach(until: AutonomyUntil, lang: Lang) -> &'static str {
    match until {
        AutonomyUntil::Turn => text(Msg::FullReachTurn, lang),
        AutonomyUntil::Session => text(Msg::FullReachSession, lang),
    }
}

/// The reach as a choice a person makes: "Hasta que termine este turno".
#[must_use]
pub fn until_choice(until: AutonomyUntil, lang: Lang) -> &'static str {
    match until {
        AutonomyUntil::Turn => text(Msg::FullUntilTurn, lang),
        AutonomyUntil::Session => text(Msg::FullUntilSession, lang),
    }
}

/// The reach as the scriptable CLI says it after a mode's name: "until this
/// turn ends", "for the whole session".
#[must_use]
pub fn cli_reach(until: AutonomyUntil) -> &'static str {
    match until {
        AutonomyUntil::Turn => "until this turn ends",
        AutonomyUntil::Session => "for the whole session",
    }
}

/// The warning as the scriptable CLI prints it before it asks: the sentences
/// of every other surface, in the language the CLI speaks, and the reach that
/// was written on the command line.
#[must_use]
pub fn cli_warning(facts: &Facts, until: AutonomyUntil, now: Option<i64>) -> String {
    let lang = Lang::En;
    let mut lines = vec![
        text(Msg::FullAskTitle, lang).to_string(),
        format!("  {}", text(Msg::FullAskBody, lang)),
        format!("{}:", text(Msg::FullAskSame, lang)),
    ];
    lines.extend(
        stays(facts, now, lang)
            .into_iter()
            .map(|line| format!("  - {line}")),
    );
    let other = match until {
        AutonomyUntil::Turn => "`--until session` asks for the whole session",
        AutonomyUntil::Session => "`--until turn` asks for this turn alone",
    };
    lines.push(format!(
        "{}: {} ({other})",
        text(Msg::FullAskUntil, lang),
        until_choice(until, lang).to_lowercase()
    ));
    lines.join("\n")
}

/// The kinds of an account in the order a person reads them, each with the
/// count the daemon gave it and its singular and plural.
fn kinds(tally: &FullTally) -> [(u32, Msg, Msg); 6] {
    [
        (
            tally.commands,
            Msg::FullKindCommandsOne,
            Msg::FullKindCommandsMany,
        ),
        (
            tally.network,
            Msg::FullKindNetworkOne,
            Msg::FullKindNetworkMany,
        ),
        (
            tally.outside,
            Msg::FullKindOutsideOne,
            Msg::FullKindOutsideMany,
        ),
        (
            tally.governing,
            Msg::FullKindGoverningOne,
            Msg::FullKindGoverningMany,
        ),
        (
            tally.removals,
            Msg::FullKindRemovalsOne,
            Msg::FullKindRemovalsMany,
        ),
        (tally.other, Msg::FullKindOtherOne, Msg::FullKindOtherMany),
    ]
}

/// A list as the language joins it: "a, b y c", "a, b, and c".
fn listed(parts: &[String], lang: Lang) -> String {
    let and = text(Msg::ListAnd, lang);
    match parts {
        [] => String::new(),
        [one] => one.clone(),
        [one, two] => format!("{one} {and} {two}"),
        [rest @ .., last] => {
            // English writes a comma before the last one; Spanish does not.
            let comma = if lang == Lang::En { "," } else { "" };
            format!("{}{comma} {and} {last}", rest.join(", "))
        }
    }
}

/// The account of a stretch in one sentence: how many calls the mode granted
/// and of what kind. Only the kinds that were used are named, and the files
/// that govern the agent are named one by one beside their count: they are
/// what a person looks at after a stretch (design D8).
#[must_use]
pub fn account(tally: &FullTally, lang: Lang) -> String {
    let total = tally.total();
    if total == 0 {
        return text(Msg::FullGrantedNone, lang).to_string();
    }
    let governing = Msg::FullKindGoverningOne;
    let used: Vec<String> = kinds(tally)
        .into_iter()
        .filter(|(count, ..)| *count > 0)
        .map(|(count, one, many)| {
            let mut words = if count == 1 {
                text(one, lang).to_string()
            } else {
                text(many, lang).replace("{n}", &count.to_string())
            };
            if one == governing && !tally.governing_files.is_empty() {
                let names: Vec<String> = tally.governing_files.iter().map(|f| clean(f)).collect();
                words.push_str(&format!(" ({})", names.join(", ")));
            }
            words
        })
        .collect();
    let sentence = if total == 1 {
        Msg::FullGrantedOne
    } else {
        Msg::FullGrantedMany
    };
    // The count goes in first: what follows carries text the agent wrote, and
    // nothing of it is read as a placeholder.
    text(sentence, lang)
        .replace("{n}", &total.to_string())
        .replace("{kinds}", &listed(&used, lang))
}

/// A change of autonomy, as a session's log records it (`autonomy_changed`).
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Change {
    /// The mode that was in force; absent when the rules decided alone.
    #[serde(default)]
    pub from: Option<AutonomyMode>,
    /// The mode now in force; absent when the rules decide alone.
    #[serde(default)]
    pub to: Option<AutonomyMode>,
    /// Until when it lasts, when `to` is the mode that stops asking.
    #[serde(default)]
    pub until: Option<AutonomyUntil>,
    /// Why the session left that mode, when it did.
    #[serde(default)]
    pub cause: Option<AutonomyExit>,
    /// What the mode granted while it lasted.
    #[serde(default)]
    pub granted: Option<FullTally>,
}

impl Change {
    /// Reads the payload of an `autonomy_changed` event. `None` for one this
    /// client cannot read — a mode or a cause it does not know — which is then
    /// shown as the event it is, never in words made up for it.
    #[must_use]
    pub fn of(payload: &Value) -> Option<Self> {
        serde_json::from_value(payload.clone()).ok()
    }

    /// Whether the session enters the mode, or takes another reach in it.
    #[must_use]
    pub fn enters(&self) -> bool {
        self.to == Some(AutonomyMode::Full)
    }

    /// Whether the session leaves the mode: the end of a stretch, or a
    /// conversation continued without it. Either way it is the line a person
    /// must not miss, wherever in the shell they are when it arrives.
    #[must_use]
    pub fn leaves(&self) -> bool {
        self.from == Some(AutonomyMode::Full) && !self.enters()
    }
}

/// What a change of autonomy says in the conversation: entering the mode with
/// its reach, leaving it with the cause in words and the account, a
/// conversation that was continued without it, or the mode now in force.
#[must_use]
pub fn change_line(change: &Change, lang: Lang) -> String {
    let named = |template: Msg| {
        let (_, name) = mode_label(change.to, lang);
        text(template, lang).replace("{mode}", name)
    };
    if change.cause == Some(AutonomyExit::Resumed) {
        return named(Msg::FullResumed);
    }
    if change.enters() {
        let entered = match change.until {
            Some(AutonomyUntil::Turn) => Msg::FullEnteredTurn,
            // A stretch nobody put an end to lasts as long as its session.
            Some(AutonomyUntil::Session) | None => Msg::FullEnteredSession,
        };
        return text(entered, lang).to_string();
    }
    if change.leaves() {
        let why = match change.cause {
            Some(AutonomyExit::TurnEnded) => text(Msg::FullLeftTurn, lang).to_string(),
            Some(AutonomyExit::SessionEnded) => text(Msg::FullLeftSession, lang).to_string(),
            Some(AutonomyExit::Person | AutonomyExit::Resumed) | None => named(Msg::FullLeftPerson),
        };
        return match &change.granted {
            Some(tally) => format!("{why} {}", account(tally, lang)),
            None => why,
        };
    }
    named(Msg::AutonomyNow)
}

#[cfg(test)]
mod tests {
    use super::*;
    use meltemi_proto::{PermissionRule, PermissionRuleScope};
    use serde_json::json;

    fn tally(value: Value) -> FullTally {
        serde_json::from_value(value).expect("an account as the daemon writes it")
    }

    fn rule(effect: PermissionRuleEffect) -> ReachingRule {
        ReachingRule {
            rule: PermissionRule {
                effect,
                tool: Some("execute".into()),
                command_prefix: Some("git push".into()),
                exact: false,
                path_prefix: None,
                scope: PermissionRuleScope::Project,
            },
            file: Some("/repo/.meltemi/permissions.toml".into()),
        }
    }

    // Scenario: El recuento llega al terminar el turno
    #[test]
    fn the_account_names_how_many_calls_and_only_the_kinds_that_were_used() {
        let granted = tally(json!({
            "governing": 3, "commands": 9, "network": 0, "outside": 2, "removals": 0,
            "other": 0,
        }));
        assert_eq!(
            account(&granted, Lang::Es),
            "Concedió 14 llamadas: 9 comandos, 2 fuera del proyecto y 3 archivos que cambian lo \
             que el agente puede hacer."
        );
        assert_eq!(
            account(&granted, Lang::En),
            "It granted 14 calls: 9 commands, 2 outside the project, and 3 files that change \
             what the agent may do."
        );

        // One call of one kind is said in the singular, and two are joined by
        // the word alone.
        let one = tally(json!({
            "governing": 0, "commands": 1, "network": 0, "outside": 0, "removals": 0, "other": 0,
        }));
        assert_eq!(account(&one, Lang::Es), "Concedió 1 llamada: 1 comando.");
        let two = tally(json!({
            "governing": 0, "commands": 1, "network": 2, "outside": 0, "removals": 1, "other": 4,
        }));
        assert_eq!(
            account(&two, Lang::En),
            "It granted 8 calls: 1 command, 2 calls to the network, 1 deletion or move, and 4 \
             more."
        );
        let pair = tally(json!({
            "governing": 0, "commands": 2, "network": 0, "outside": 0, "removals": 0, "other": 1,
        }));
        assert_eq!(
            account(&pair, Lang::Es),
            "Concedió 3 llamadas: 2 comandos y 1 más."
        );

        // A stretch that granted nothing says so, in a sentence of its own.
        assert_eq!(
            account(&FullTally::default(), Lang::Es),
            "No concedió ninguna llamada."
        );
        assert_eq!(
            account(&FullTally::default(), Lang::En),
            "It granted no call."
        );
    }

    #[test]
    fn the_account_names_the_files_that_govern_and_escapes_what_the_agent_wrote() {
        let granted = tally(json!({
            "governing": 2, "commands": 1, "network": 0, "outside": 0, "removals": 0, "other": 0,
            "governingFiles": [".claude/agents/reviewer.md", ".git/hooks/pre-\u{1b}[2Jcommit"],
        }));
        let said = account(&granted, Lang::Es);
        assert!(
            said.contains(
                "2 archivos que cambian lo que el agente puede hacer \
                 (.claude/agents/reviewer.md, .git/hooks/pre-\\u{001b}[2Jcommit)"
            ),
            "{said}"
        );
        assert!(
            !said.contains('\u{1b}'),
            "nothing the terminal obeys: {said:?}"
        );

        // A file whose name looks like a placeholder is a name, not one.
        let odd = tally(json!({
            "governing": 1, "commands": 0, "network": 0, "outside": 0, "removals": 0, "other": 0,
            "governingFiles": ["{n}/{kinds}.md"],
        }));
        assert_eq!(
            account(&odd, Lang::En),
            "It granted 1 call: 1 file that changes what the agent may do ({n}/{kinds}.md)."
        );
    }

    // Scenario: El recuento llega al terminar el turno
    #[test]
    fn leaving_the_mode_says_why_in_words_and_what_it_granted() {
        let left = |cause: &str, to: Value| {
            Change::of(&json!({
                "from": "full", "to": to, "cause": cause,
                "granted": {
                    "governing": 0, "commands": 2, "network": 1, "outside": 0, "removals": 0,
                    "other": 0,
                },
            }))
            .expect("a change as the daemon writes it")
        };
        let turn = left("turn_ended", json!("semi"));
        assert!(turn.leaves() && !turn.enters());
        assert_eq!(
            change_line(&turn, Lang::Es),
            "Sin preguntas terminó con el turno. Concedió 3 llamadas: 2 comandos y 1 salida a \
             la red."
        );
        assert_eq!(
            change_line(&turn, Lang::En),
            "No questions ended with the turn. It granted 3 calls: 2 commands and 1 call to the \
             network."
        );
        assert_eq!(
            change_line(&left("person", json!("semi")), Lang::Es),
            "Saliste de sin preguntas. Ahora: «edita sola». Concedió 3 llamadas: 2 comandos y 1 \
             salida a la red."
        );
        // Back to the rules alone is a mode with a name too.
        assert_eq!(
            change_line(&left("person", Value::Null), Lang::En),
            "You left no questions. Now: \"by your rules\". It granted 3 calls: 2 commands and \
             1 call to the network."
        );
        assert!(
            change_line(&left("session_ended", Value::Null), Lang::Es)
                .starts_with("Sin preguntas terminó con la sesión. Concedió 3 llamadas")
        );
    }

    #[test]
    fn a_conversation_continued_without_the_mode_says_which_one_it_is_in_now() {
        let resumed = Change::of(&json!({ "from": "full", "to": "semi", "cause": "resumed" }))
            .expect("a change");
        assert!(resumed.leaves(), "it is a line nobody should miss");
        assert_eq!(
            change_line(&resumed, Lang::Es),
            "Esta conversación corría sin preguntas. Ahora está en «edita sola»."
        );
        assert_eq!(
            change_line(&resumed, Lang::En),
            "This conversation ran with no questions. It is now in \"edits alone\"."
        );
    }

    #[test]
    fn entering_says_the_reach_and_any_other_change_names_the_mode() {
        let entered = |until: &str| {
            Change::of(&json!({ "to": "full", "until": until, "declaredBy": "meltemi" }))
                .expect("a change")
        };
        assert!(entered("turn").enters() && !entered("turn").leaves());
        assert_eq!(
            change_line(&entered("turn"), Lang::Es),
            "Sin preguntas hasta que termine este turno."
        );
        assert_eq!(
            change_line(&entered("session"), Lang::En),
            "No questions for the whole session."
        );
        // Asked for again with another reach: the same stretch, not an exit.
        let again = Change::of(&json!({ "from": "full", "to": "full", "until": "session" }))
            .expect("a change");
        assert!(again.enters() && !again.leaves());

        let plain = Change::of(&json!({ "from": "manual", "to": "autonomous" })).expect("a change");
        assert_eq!(change_line(&plain, Lang::Es), "autonomía: autónoma");
        assert_eq!(change_line(&plain, Lang::En), "autonomy: autonomous");

        // A mode this client does not know is not put into words.
        assert_eq!(Change::of(&json!({ "to": "unheard_of" })), None);
    }

    #[test]
    fn the_warning_says_what_stays_the_same_and_leaves_out_what_nobody_read() {
        let now = epoch_secs("2026-12-21T11:00:00Z");
        let known = Facts {
            denies: Some(2),
            restore: RestorePoint::At("2026-12-21T10:42:07Z".into()),
        };
        assert_eq!(
            stays(&known, now, Lang::Es),
            vec![
                "Lo que denegaste por escrito sigue denegado (2 reglas).",
                "Las reglas y la configuración de Meltemi siguen pidiéndote permiso.",
                "Cada llamada queda en el registro de la sesión.",
                "Punto de restauración de las 10:42 UTC: deshace lo que cambie dentro del \
                 proyecto, no lo que salga de él.",
                "Si el agente te pregunta algo, te seguirá esperando.",
                "Sigue concediendo aunque cierres la ventana.",
            ]
        );

        // No deny rule and no restore point are said, each in its own words.
        let bare = Facts {
            denies: Some(0),
            restore: RestorePoint::None,
        };
        let said = stays(&bare, now, Lang::En);
        assert_eq!(said[0], "You have no deny rules.");
        assert_eq!(
            said[3],
            "This session has no restore point. What the agent deletes cannot be undone from \
             Meltemi."
        );
        assert_eq!(
            stays(
                &Facts {
                    denies: Some(1),
                    ..bare.clone()
                },
                now,
                Lang::En
            )[0],
            "What you denied in writing stays denied (1 rule)."
        );

        // What could not be read is not guessed: the deny line stays true
        // without a count, and the restore point is not mentioned at all.
        let unread = stays(&Facts::default(), now, Lang::Es);
        assert_eq!(unread[0], "Lo que denegaste por escrito sigue denegado.");
        assert_eq!(unread.len(), 5);
        assert!(
            !unread.iter().any(|line| line.contains("restauración")),
            "{unread:?}"
        );
    }

    #[test]
    fn an_older_restore_point_says_its_day_too() {
        let at = "2026-12-19T23:05:00Z";
        assert_eq!(
            moment(at, epoch_secs("2026-12-19T23:30:00Z"), Lang::Es),
            "23:05 UTC"
        );
        assert_eq!(
            moment(at, epoch_secs("2026-12-21T11:00:00Z"), Lang::Es),
            "23:05 UTC del 2026-12-19"
        );
        assert_eq!(moment(at, None, Lang::En), "23:05 UTC on 2026-12-19");
        assert_eq!(
            stays(
                &Facts {
                    denies: None,
                    restore: RestorePoint::At(at.into())
                },
                None,
                Lang::Es
            )[3],
            "Punto de restauración de las 23:05 UTC del 2026-12-19: deshace lo que cambie \
             dentro del proyecto, no lo que salga de él."
        );
        // An instant nobody can read is shown as written, and cleaned.
        assert_eq!(
            moment("yesterday\u{7}", None, Lang::En),
            "yesterday\\u{0007}"
        );
    }

    #[test]
    fn only_the_rules_that_deny_are_counted() {
        let rules = [
            rule(PermissionRuleEffect::Allow),
            rule(PermissionRuleEffect::Deny),
            rule(PermissionRuleEffect::Deny),
        ];
        assert_eq!(denies_in(&rules), 2);
        assert_eq!(denies_in(&[]), 0);
    }

    #[test]
    fn the_cli_warning_carries_the_same_sentences_and_the_reach_that_was_written() {
        let facts = Facts {
            denies: Some(2),
            restore: RestorePoint::None,
        };
        let said = cli_warning(&facts, AutonomyUntil::Turn, None);
        for line in [
            "Work with no questions",
            "The agent will run commands, use the network and change files inside and outside \
             this project without asking you.",
            "What stays the same:",
            "  - What you denied in writing stays denied (2 rules).",
            "  - Every call stays in the session's log.",
            "  - This session has no restore point.",
            "  - If the agent asks you something, it will still wait for you.",
            "  - It keeps granting if you close the window.",
            "Until when: until this turn ends (`--until session` asks for the whole session)",
        ] {
            assert!(said.contains(line), "`{line}` in:\n{said}");
        }
        let whole = cli_warning(&facts, AutonomyUntil::Session, None);
        assert!(
            whole.contains("Until when: the whole session (`--until turn`"),
            "{whole}"
        );
        assert_eq!(cli_reach(AutonomyUntil::Turn), "until this turn ends");
        assert_eq!(cli_reach(AutonomyUntil::Session), "for the whole session");
    }
}
