// SPDX-License-Identifier: Apache-2.0

//! The conversation in the terminal's words (conversacion-que-continua D3, D5,
//! D7, Pantallas): why it is paused, what writing will do, how a stretch
//! continued, a failure said by its class and its phase, an instruction that
//! did not go out, and the day of an instant. The same words the desktop says,
//! in Spanish and English, for the shell and for the scriptable CLI (which
//! speaks English). Pure functions of what they are handed.

use std::collections::HashMap;

use meltemi_proto::{
    Continuation, Continuity, ConversationInfo, ConversationPause, FailurePhase, PauseReason,
    SessionInfo,
};

use crate::shell::messages::Lang;

/// One row per conversation (D2, D10): its live stretch, else the one the daemon
/// names as current, else its latest; with the pause the daemon declared for a
/// conversation with no process, by the id of the row that stands for it. A
/// daemon that knows no conversations leaves one row per session.
#[must_use]
pub fn one_per_conversation(
    sessions: Vec<SessionInfo>,
    conversations: &[ConversationInfo],
) -> (Vec<SessionInfo>, HashMap<String, ConversationPause>) {
    let declared: HashMap<&str, &ConversationInfo> = conversations
        .iter()
        .map(|info| (info.conversation_id.as_str(), info))
        .collect();
    let conversation_of = |info: &SessionInfo| {
        info.conversation_id
            .clone()
            .unwrap_or(info.session_id.clone())
    };
    let mut chosen: HashMap<String, usize> = HashMap::new();
    for (index, info) in sessions.iter().enumerate() {
        let conversation = conversation_of(info);
        let current = declared
            .get(conversation.as_str())
            .map(|c| c.session_id.as_str());
        let better = match chosen.get(&conversation) {
            None => true,
            Some(&held) => {
                let held = &sessions[held];
                let rank = |candidate: &SessionInfo| {
                    (
                        candidate.state.is_live(),
                        Some(candidate.session_id.as_str()) == current,
                        candidate.started_at.clone(),
                    )
                };
                rank(info) > rank(held)
            }
        };
        if better {
            chosen.insert(conversation, index);
        }
    }
    let keep: std::collections::HashSet<usize> = chosen.values().copied().collect();
    let mut pauses = HashMap::new();
    let rows = sessions
        .into_iter()
        .enumerate()
        .filter(|(index, _)| keep.contains(index))
        .map(|(_, info)| {
            if let Some(conversation) = declared.get(conversation_of(&info).as_str())
                && let Some(pause) = &conversation.pause
                && !info.state.is_live()
            {
                pauses.insert(info.session_id.clone(), pause.clone());
            }
            info
        })
        .collect();
    (rows, pauses)
}

/// What writing into a paused conversation will do, before anything is sent.
#[must_use]
pub fn continuation_words(continuation: Continuation, lang: Lang) -> &'static str {
    match (continuation, lang) {
        (Continuation::Resume, Lang::Es) => "Enter retoma la conversación donde quedó",
        (Continuation::Resume, Lang::En) => "Enter resumes the conversation where it was left",
        (Continuation::Retry, Lang::Es) => "Enter lo intenta de nuevo",
        (Continuation::Retry, Lang::En) => "Enter tries again",
        (Continuation::Handoff, Lang::Es) => {
            "Enter continúa con un informe: el agente empieza de nuevo"
        }
        (Continuation::Handoff, Lang::En) => "Enter continues with a report: the agent starts anew",
        (Continuation::None, Lang::Es) => "Se continúa desde su flujo del método",
        (Continuation::None, Lang::En) => "It is continued from its method flow",
    }
}

/// The short verb of the footer: «Enter retoma · i informe · d detalle».
#[must_use]
pub fn continuation_verb(continuation: Continuation, lang: Lang) -> &'static str {
    match (continuation, lang) {
        (Continuation::Resume, Lang::Es) => "Enter retoma",
        (Continuation::Resume, Lang::En) => "Enter resumes",
        (Continuation::Retry, Lang::Es) => "Enter reintenta",
        (Continuation::Retry, Lang::En) => "Enter tries again",
        (Continuation::Handoff, Lang::Es) => "Enter continúa con un informe",
        (Continuation::Handoff, Lang::En) => "Enter continues with a report",
        (Continuation::None, Lang::Es) => "se continúa desde su flujo",
        (Continuation::None, Lang::En) => "continued from its flow",
    }
}

/// Why a conversation is paused, in words. A crash that took a turn with it
/// says so; a wait measured in the log says how long.
#[must_use]
pub fn reason_words(
    reason: PauseReason,
    lost_turn: bool,
    idle_minutes: Option<i64>,
    lang: Lang,
) -> String {
    let es = lang == Lang::Es;
    match reason {
        PauseReason::IdleTimeout => match idle_minutes {
            Some(minutes) if minutes > 0 => {
                if es {
                    format!("{minutes} min sin actividad")
                } else {
                    format!("{minutes} min without activity")
                }
            }
            _ => pick(es, "sin actividad", "no activity"),
        },
        PauseReason::NoClient => pick(
            es,
            "no había ninguna ventana de Meltemi conectada",
            "no Meltemi window was connected",
        ),
        PauseReason::IdleCap => pick(
            es,
            "otras conversaciones esperaban y esta era la más antigua",
            "other conversations were waiting and this one was the oldest",
        ),
        PauseReason::User => pick(es, "la pausaste tú", "you paused it"),
        PauseReason::DaemonStopped => pick(es, "Meltemi se cerró", "Meltemi was closed"),
        PauseReason::DaemonCrashed if lost_turn => pick(
            es,
            "Meltemi se cerró sin avisar: el turno en curso se perdió",
            "Meltemi closed without warning: the turn in flight was lost",
        ),
        PauseReason::DaemonCrashed => pick(
            es,
            "Meltemi se cerró sin avisar",
            "Meltemi closed without warning",
        ),
        PauseReason::TurnDone => pick(
            es,
            "terminó el turno que se pidió",
            "the turn that was asked for ended",
        ),
        PauseReason::StartFailed => pick(es, "el agente no arrancó", "the agent did not start"),
        PauseReason::TurnFailed => pick(es, "el turno falló", "the turn failed"),
        PauseReason::ProcessExited => pick(
            es,
            "el proceso del agente se cerró",
            "the agent's process ended",
        ),
    }
}

fn pick(es: bool, spanish: &str, english: &str) -> String {
    (if es { spanish } else { english }).to_string()
}

/// How a stretch continued the one before it.
#[must_use]
pub fn continuity_words(continuity: Continuity, lang: Lang) -> &'static str {
    match (continuity, lang) {
        (Continuity::Resumed, Lang::Es) => "retomada",
        (Continuity::Resumed, Lang::En) => "resumed",
        (Continuity::Retried, Lang::Es) => "se intentó de nuevo",
        (Continuity::Retried, Lang::En) => "started again",
        (Continuity::HandedOff, Lang::Es) => "continuó con un informe: el agente empezó de nuevo",
        (Continuity::HandedOff, Lang::En) => "continued with a report: the agent started anew",
    }
}

/// The pause a stretch's ending leaves, read as the daemon reads it
/// (`conversation.rs`, `reason_of`).
#[must_use]
pub fn reason_of_ending(
    reason: Option<&str>,
    phase: Option<FailurePhase>,
    prompts: u32,
) -> PauseReason {
    match reason {
        Some("idle_timeout") => PauseReason::IdleTimeout,
        Some("no_client") => PauseReason::NoClient,
        Some("idle_cap") => PauseReason::IdleCap,
        Some("user") => PauseReason::User,
        Some("daemon_stopped") => PauseReason::DaemonStopped,
        Some("lever_refused") => PauseReason::StartFailed,
        Some("error") => match phase {
            Some(FailurePhase::Launch | FailurePhase::Handshake | FailurePhase::Open) => {
                PauseReason::StartFailed
            }
            Some(FailurePhase::Turn) => PauseReason::TurnFailed,
            Some(FailurePhase::Exit) => PauseReason::ProcessExited,
            None if prompts == 0 => PauseReason::StartFailed,
            None => PauseReason::TurnFailed,
        },
        _ => PauseReason::TurnDone,
    }
}

/// The sentence of a failure: by the agent's class first, by where it happened
/// otherwise; `None` when neither says it (a record from before the cause).
#[must_use]
pub fn failure_sentence(
    kind: Option<&str>,
    phase: Option<FailurePhase>,
    lang: Lang,
) -> Option<&'static str> {
    let class = match kind {
        Some("provider_cli_not_launchable" | "agent_not_found") => Some(0),
        Some("provider_surface_not_signed_in") => Some(1),
        Some(kind) if kind.starts_with("provider_version_") => Some(2),
        Some(
            "provider_handshake_failed"
            | "provider_refused_session"
            | "provider_thread_refused"
            | "provider_gate_refused",
        ) => Some(3),
        Some("model_not_found" | "provider_option_incompatible" | "lever_refused") => Some(4),
        Some("provider_gone") => Some(5),
        Some("provider_turn_failed") => Some(6),
        _ => None,
    }
    .or(match phase {
        Some(FailurePhase::Launch) => Some(0),
        Some(FailurePhase::Handshake | FailurePhase::Open) => Some(3),
        Some(FailurePhase::Turn) => Some(6),
        Some(FailurePhase::Exit) => Some(5),
        None => None,
    })?;
    let (es, en) = [
        ("No se pudo ejecutar el CLI", "The CLI could not be run"),
        ("Falta iniciar sesión en el CLI", "The CLI is not signed in"),
        (
            "La versión del CLI no es compatible",
            "The CLI version is not supported",
        ),
        (
            "No se pudo abrir la sesión con el CLI",
            "The session with the CLI could not be opened",
        ),
        (
            "El CLI rechazó el modelo o el esfuerzo",
            "The CLI refused the model or the effort",
        ),
        (
            "El proceso del agente se cerró",
            "The agent's process ended",
        ),
        ("El turno falló", "The turn failed"),
    ][class];
    Some(if lang == Lang::Es { es } else { en })
}

/// A failure in one line: «{agente} no arrancó. {frase}.» for a start, and
/// «{agente}: {frase}.» otherwise; a record from before the cause says that
/// it failed, and its detail is a key away.
#[must_use]
pub fn failure_line(
    agent: &str,
    kind: Option<&str>,
    phase: Option<FailurePhase>,
    lang: Lang,
) -> String {
    let start = matches!(
        phase,
        Some(FailurePhase::Launch | FailurePhase::Handshake | FailurePhase::Open)
    );
    match failure_sentence(kind, phase, lang) {
        Some(sentence) if start => match lang {
            Lang::Es => format!("{agent} no arrancó. {sentence}."),
            Lang::En => format!("{agent} did not start. {sentence}."),
        },
        Some(sentence) => format!("{agent}: {}.", lower_first(sentence)),
        None => match lang {
            Lang::Es => format!("{agent}: falló."),
            Lang::En => format!("{agent}: it failed."),
        },
    }
}

fn lower_first(sentence: &str) -> String {
    let mut chars = sentence.chars();
    chars.next().map_or_else(String::new, |first| {
        first.to_lowercase().collect::<String>() + chars.as_str()
    })
}

/// The agent, when the line has no name for it.
#[must_use]
pub fn agent_word(lang: Lang) -> &'static str {
    match lang {
        Lang::Es => "El agente",
        Lang::En => "The agent",
    }
}

/// The title of the reading window of the hand-off report.
#[must_use]
pub fn report_title(lang: Lang) -> &'static str {
    match lang {
        Lang::Es => "Informe",
        Lang::En => "Report",
    }
}

/// What the report is, said above it: read here, never edited (P5, D9).
#[must_use]
pub fn report_lead(lang: Lang) -> &'static str {
    match lang {
        Lang::Es => {
            "Lo compuso Meltemi con hechos del registro. Enter con un informe lo envía; Esc cierra."
        }
        Lang::En => {
            "Meltemi composed it from facts of the record. Enter with a report sends it; Esc closes."
        }
    }
}

/// The title of the reading window of a failure.
#[must_use]
pub fn failure_title(lang: Lang) -> &'static str {
    match lang {
        Lang::Es => "Lo que dijo el agente",
        Lang::En => "What the agent said",
    }
}

/// What the footer says over a paused conversation, before anything is
/// pressed: «Enter retoma · i informe · d detalle», with only the keys that
/// do something here, and `r` while an instruction can be sent again.
#[must_use]
pub fn pause_hint(pause: &ConversationPause, resend: bool, lang: Lang) -> String {
    let mut keys = vec![continuation_verb(pause.continuation, lang).to_string()];
    if pause.continuation == Continuation::Handoff {
        keys.push(pick(lang == Lang::Es, "i informe", "i report"));
    }
    if pause.failed && pause.cause.is_some() {
        keys.push(pick(lang == Lang::Es, "d detalle", "d detail"));
    }
    if resend {
        keys.push(pick(lang == Lang::Es, "r reenvía", "r sends again"));
    }
    keys.join(" · ")
}

/// The agent's text of a failure, whole and as it came, for its window.
#[must_use]
pub fn cause_text(cause: &meltemi_proto::FailureCause, lang: Lang) -> String {
    let es = lang == Lang::Es;
    let mut text = format!("{}\n", agent_text_heading(lang));
    for (label, value) in [
        (pick(es, "Clase", "Class"), cause.kind.as_deref()),
        (pick(es, "Capa", "Layer"), cause.layer.as_deref()),
        (pick(es, "Detalle", "Detail"), Some(cause.detail.as_str())),
        (pick(es, "Remedio", "Remedy"), cause.remedy.as_deref()),
    ] {
        if let Some(value) = value.filter(|value| !value.is_empty()) {
            text.push_str(&format!("\n{label}: {}", crate::approver::clean(value)));
        }
    }
    text
}

/// The heading of the agent's own text, shown as it came.
#[must_use]
pub fn agent_text_heading(lang: Lang) -> &'static str {
    match lang {
        Lang::Es => "Texto del agente, sin traducir",
        Lang::En => "The agent's text, untranslated",
    }
}

/// An instruction accepted and never sent, with why.
#[must_use]
pub fn unsent_words(reason: PauseReason, lang: Lang) -> String {
    let why = reason_words(reason, false, None, lang);
    match lang {
        Lang::Es => format!("no enviada: {why}"),
        Lang::En => format!("not sent: {why}"),
    }
}

/// The state word and glyph of a paused conversation: `‖` / `=` «en pausa»,
/// and a failed one wears the failure's row, `▲` / `!` «falló» (P6).
#[must_use]
pub fn pause_mark(failed: bool, unicode: bool, lang: Lang) -> (&'static str, &'static str) {
    let glyph = match (failed, unicode) {
        (false, true) => "‖",
        (false, false) => "=",
        (true, true) => "▲",
        (true, false) => "!",
    };
    let word = match (failed, lang) {
        (false, Lang::Es) => "en pausa",
        (false, Lang::En) => "paused",
        (true, Lang::Es) => "falló",
        (true, Lang::En) => "failed",
    };
    (glyph, word)
}

const MONTHS_ES: [&str; 12] = [
    "ene", "feb", "mar", "abr", "may", "jun", "jul", "ago", "sept", "oct", "nov", "dic",
];
const MONTHS_EN: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];

/// An instant of a conversation as a person says it (1.6): the time alone when
/// it is today, the day and the month when it is this year, and the year too
/// otherwise. The daemon writes UTC and the terminal has no time zone of its
/// own to read without a dependency, so the instant is said in UTC and says
/// so. `None` for what is not an instant.
#[must_use]
pub fn day_time(ts: &str, now: i64, lang: Lang) -> Option<String> {
    let secs = crate::shell::pulse::epoch_secs(ts)?;
    let (year, month, day) = civil(secs.div_euclid(86_400));
    let (today_year, today_month, today_day) = civil(now.div_euclid(86_400));
    let minutes = secs.rem_euclid(86_400) / 60;
    let clock = format!("{:02}:{:02} UTC", minutes / 60, minutes % 60);
    if (year, month, day) == (today_year, today_month, today_day) {
        return Some(clock);
    }
    let index = usize::try_from(month - 1).ok()?;
    let date = match lang {
        Lang::Es if year == today_year => format!("{day} {}", MONTHS_ES[index]),
        Lang::Es => format!("{day} {} {year}", MONTHS_ES[index]),
        Lang::En if year == today_year => format!("{} {day}", MONTHS_EN[index]),
        Lang::En => format!("{} {day}, {year}", MONTHS_EN[index]),
    };
    Some(format!("{date}, {clock}"))
}

/// The civil date of a day count since 1970-01-01 (Howard Hinnant's algorithm).
fn civil(days: i64) -> (i64, i64, i64) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    (year, month, day)
}

/// How a stretch continued a pause: when, how, and with what model and effort.
#[derive(Debug, Clone, Copy)]
pub struct Continued<'a> {
    pub at: &'a str,
    pub continuity: Option<Continuity>,
    pub model: Option<&'a str>,
    pub effort: Option<&'a str>,
}

/// What the thread knows of one pause.
#[derive(Debug, Clone, Copy)]
pub struct PauseFacts<'a> {
    pub since: &'a str,
    pub reason: PauseReason,
    pub lost_turn: bool,
    pub idle_minutes: Option<i64>,
    pub continued: Option<Continued<'a>>,
}

/// The pause line of the thread: since when, why, and how it continued.
#[must_use]
pub fn pause_line(pause: &PauseFacts<'_>, now: i64, unicode: bool, lang: Lang) -> String {
    let PauseFacts {
        since,
        reason,
        lost_turn,
        idle_minutes,
        continued,
    } = pause;
    let (since, reason, lost_turn, idle_minutes) = (*since, *reason, *lost_turn, *idle_minutes);
    let failed = reason.is_failure() || lost_turn;
    let (glyph, _) = pause_mark(failed, unicode, lang);
    let when = day_time(since, now, lang).unwrap_or_else(|| since.to_string());
    let mut parts = vec![match lang {
        Lang::Es => format!("{glyph} En pausa desde {when}"),
        Lang::En => format!("{glyph} Paused since {when}"),
    }];
    parts.push(reason_words(reason, lost_turn, idle_minutes, lang));
    if let Some(Continued {
        at,
        continuity,
        model,
        effort,
    }) = continued
    {
        let when = day_time(at, now, lang).unwrap_or_else(|| at.to_string());
        let how = continuity_words(continuity.unwrap_or(Continuity::Resumed), lang);
        parts.push(format!("{how} {when}"));
        let levers: Vec<String> = [
            model.map(str::to_string),
            effort.map(|effort| match lang {
                Lang::Es => format!("esfuerzo {effort}"),
                Lang::En => format!("{effort} effort"),
            }),
        ]
        .into_iter()
        .flatten()
        .collect();
        if !levers.is_empty() {
            parts.push(levers.join(", "));
        }
    }
    parts.join(" · ")
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: i64 = 1_798_131_600; // 2026-12-24T17:00:00Z

    // Scenario: Una conversación en pausa se lista con su glifo
    #[test]
    fn a_pause_is_its_glyph_its_ascii_twin_and_its_word() {
        assert_eq!(pause_mark(false, true, Lang::Es), ("‖", "en pausa"));
        assert_eq!(pause_mark(false, false, Lang::Es), ("=", "en pausa"));
        assert_eq!(pause_mark(false, true, Lang::En), ("‖", "paused"));
        assert_eq!(pause_mark(true, true, Lang::Es), ("▲", "falló"));
        assert_eq!(pause_mark(true, false, Lang::En), ("!", "failed"));
    }

    #[test]
    fn the_day_of_an_instant_is_said_in_both_languages() {
        assert_eq!(
            day_time("2026-12-24T08:36:00Z", NOW, Lang::Es).unwrap(),
            "08:36 UTC"
        );
        assert_eq!(
            day_time("2026-08-16T08:36:00Z", NOW, Lang::Es).unwrap(),
            "16 ago, 08:36 UTC"
        );
        assert_eq!(
            day_time("2026-08-16T08:36:00Z", NOW, Lang::En).unwrap(),
            "Aug 16, 08:36 UTC"
        );
        assert_eq!(
            day_time("2025-08-16T08:36:00Z", NOW, Lang::Es).unwrap(),
            "16 ago 2025, 08:36 UTC"
        );
        assert_eq!(
            day_time("2025-08-16T08:36:00Z", NOW, Lang::En).unwrap(),
            "Aug 16, 2025, 08:36 UTC"
        );
        assert_eq!(day_time("not an instant", NOW, Lang::Es), None);
    }

    // Scenario: El fallo se lee con palabras en el terminal
    #[test]
    fn a_failure_is_said_by_its_class_then_by_its_phase() {
        assert_eq!(
            failure_line(
                "Claude Code",
                Some("provider_handshake_failed"),
                Some(FailurePhase::Handshake),
                Lang::Es
            ),
            "Claude Code no arrancó. No se pudo abrir la sesión con el CLI."
        );
        assert_eq!(
            failure_line("Codex", Some("mystery"), Some(FailurePhase::Turn), Lang::En),
            "Codex: the turn failed."
        );
        assert_eq!(failure_line("Codex", None, None, Lang::Es), "Codex: falló.");
        assert_eq!(
            failure_sentence(Some("provider_version_skew"), None, Lang::Es),
            Some("La versión del CLI no es compatible")
        );
    }

    #[test]
    fn an_ending_is_read_the_way_the_daemon_reads_it() {
        assert_eq!(
            reason_of_ending(Some("completed"), None, 1),
            PauseReason::TurnDone
        );
        assert_eq!(reason_of_ending(Some("user"), None, 1), PauseReason::User);
        assert_eq!(
            reason_of_ending(Some("error"), Some(FailurePhase::Open), 0),
            PauseReason::StartFailed
        );
        assert_eq!(
            reason_of_ending(Some("error"), None, 2),
            PauseReason::TurnFailed
        );
    }

    // Scenario: El drill-in muestra los tramos en un hilo
    #[test]
    fn the_pause_line_says_since_when_why_and_how_it_continued() {
        let line = pause_line(
            &PauseFacts {
                since: "2026-12-18T16:42:00Z",
                reason: PauseReason::IdleTimeout,
                lost_turn: false,
                idle_minutes: Some(15),
                continued: Some(Continued {
                    at: "2026-12-19T09:10:00Z",
                    continuity: Some(Continuity::Resumed),
                    model: Some("opus"),
                    effort: Some("alto"),
                }),
            },
            NOW,
            true,
            Lang::Es,
        );
        assert_eq!(
            line,
            "‖ En pausa desde 18 dic, 16:42 UTC · 15 min sin actividad · retomada 19 dic, 09:10 UTC · opus, esfuerzo alto"
        );
        let ascii = pause_line(
            &PauseFacts {
                since: "2026-12-24T10:00:00Z",
                reason: PauseReason::User,
                lost_turn: false,
                idle_minutes: None,
                continued: None,
            },
            NOW,
            false,
            Lang::En,
        );
        assert_eq!(ascii, "= Paused since 10:00 UTC · you paused it");
    }

    #[test]
    fn what_enter_will_do_is_said_for_every_continuation() {
        for continuation in Continuation::ALL {
            assert!(!continuation_words(continuation, Lang::Es).is_empty());
            assert!(!continuation_verb(continuation, Lang::En).is_empty());
        }
        assert_eq!(
            continuation_words(Continuation::Handoff, Lang::Es),
            "Enter continúa con un informe: el agente empieza de nuevo"
        );
        assert_eq!(
            unsent_words(PauseReason::StartFailed, Lang::Es),
            "no enviada: el agente no arrancó"
        );
    }
}
