// SPDX-License-Identifier: Apache-2.0

//! The single glyph table with an ASCII twin for every symbol (design D4).
//!
//! The invariant "ningún glifo Unicode sin gemelo ASCII" is enforced by the
//! `every_glyph_has_an_ascii_twin` test: adding a symbol without a twin fails
//! the build. The spinner is the one symbol that is a cycle rather than a
//! form: it lives in `pulse.rs` with an ASCII twin cycle of its own, pinned by
//! `the_ascii_spinner_turns_its_own_cycle` (senales-de-vida D5).

use crate::shell::present::Presentation;

/// A symbol with a Unicode form and its ASCII twin. Meaning must never depend on
/// which form is shown, nor on color.
#[derive(Debug, Clone, Copy)]
pub struct Glyph {
    pub unicode: &'static str,
    pub ascii: &'static str,
}

impl Glyph {
    /// The text to render given the presentation policy.
    #[must_use]
    pub fn text(&self, present: &Presentation) -> &'static str {
        if present.unicode {
            self.unicode
        } else {
            self.ascii
        }
    }
}

/// Focus marker, shown next to the focused element (never color alone).
pub const FOCUS: Glyph = Glyph {
    unicode: "▸",
    ascii: ">",
};
/// Selection gutter marker.
pub const SELECT: Glyph = Glyph {
    unicode: "›",
    ascii: ">",
};
/// Pending-permission badge, always paired with a count and a word.
pub const PERMISSION: Glyph = Glyph {
    unicode: "!",
    ascii: "!",
};
/// Daemon reachable / connected; also a detected fleet entry.
pub const OK: Glyph = Glyph {
    unicode: "●",
    ascii: "*",
};
/// A fleet entry not detected on this system (hollow twin of [`OK`]).
pub const ABSENT: Glyph = Glyph {
    unicode: "○",
    ascii: "o",
};
/// A machine of the user's mesh that is reachable right now.
///
/// Its own entry rather than a reuse of [`OK`]: that one means "the daemon
/// answers" and "this agent is installed", and presence is a third thing said
/// about a fourth kind of subject. Same shape on purpose — the vocabulary of
/// filled-is-here and hollow-is-not is already learned — but a separate name, so
/// the design system can list presence as its own pair and neither meaning drifts
/// when the other changes (identidad-propia design D6).
pub const ONLINE: Glyph = Glyph {
    unicode: "●",
    ascii: "*",
};
/// A machine of the user's mesh that the mesh cannot reach now.
pub const OFFLINE: Glyph = Glyph {
    unicode: "○",
    ascii: "o",
};
/// Daemon unreachable / error.
pub const ERROR: Glyph = Glyph {
    unicode: "✕",
    ascii: "x",
};
/// Transient / connecting.
pub const PENDING: Glyph = Glyph {
    unicode: "…",
    ascii: "...",
};
/// Session state: starting.
pub const STARTING: Glyph = Glyph {
    unicode: "◔",
    ascii: "~",
};
/// Session state: active.
pub const ACTIVE: Glyph = Glyph {
    unicode: "▶",
    ascii: ">",
};
/// Session state: waiting on a permission.
pub const WAITING: Glyph = Glyph {
    unicode: "‖",
    ascii: "!",
};
/// Session state: alive, between turns, waiting for the next instruction.
///
/// Deliberately NOT the working glyph and not the permission glyph: this session
/// is neither running nor blocking on the user. A caret is what a prompt looks
/// like when it is your turn to type (sesion-que-espera).
pub const IDLE: Glyph = Glyph {
    unicode: "❯",
    ascii: ">",
};
/// Session state: ended.
pub const ENDED: Glyph = Glyph {
    unicode: "✓",
    ascii: "x",
};
/// A conversation with no process: paused, never ended
/// (conversacion-que-continua D3, P6).
pub const PAUSED: Glyph = Glyph {
    unicode: "‖",
    ascii: "=",
};
/// A pause that is a failure wears the failure's row.
pub const FAILED: Glyph = Glyph {
    unicode: "▲",
    ascii: "!",
};

/// Group header of a list grouped by project (multiproyecto-suscripciones D7).
pub const GROUP: Glyph = Glyph {
    unicode: "▾",
    ascii: "-",
};

/// A session running in the mode that stops asking (modo-sin-preguntas D7).
///
/// A symbol of its own, shared with no state and no other mode: this is the
/// one a person has to find at a glance in a header and in a list. Always
/// beside its word, like every other symbol here.
pub const FULL: Glyph = Glyph {
    unicode: "△",
    ascii: "/!\\",
};

/// Something the person has and has to fix: a fleet entry whose CLI is there
/// and whose adapter is not, or that cannot be launched. The shape the design
/// system gives to an error, with the ASCII twin it gives it.
pub const ATTENTION: Glyph = Glyph {
    unicode: "▲",
    ascii: "!",
};
/// A branch of a tree drawn in text: a row that has sisters after it
/// (flota-en-arbol design D9).
pub const BRANCH: Glyph = Glyph {
    unicode: "├",
    ascii: "|-",
};
/// The last branch of its node.
pub const BRANCH_END: Glyph = Glyph {
    unicode: "└",
    ascii: "`-",
};
/// A tool of the agent's own, which only organises its work: beside a request
/// that waits for being one, and beside the line that says one passed without
/// asking (herramientas-internas-del-agente, Pantallas). Always with its word.
pub const INTERNAL: Glyph = Glyph {
    unicode: "◇",
    ascii: "<>",
};

/// A rule of a project's file that waits for acceptance on this machine and
/// governs nothing (reglas-de-un-repositorio-ajeno, design "TUI"). Always with
/// its word.
pub const RULE_WAITING: Glyph = Glyph {
    unicode: "○",
    ascii: "o",
};

/// A rule of a project's file a person accepted on this machine.
pub const RULE_ACCEPTED: Glyph = Glyph {
    unicode: "✓",
    ascii: "v",
};

/// A `deny` of a project's file: it governs always.
pub const RULE_DENIES: Glyph = Glyph {
    unicode: "✕",
    ascii: "x",
};

/// A rule that names no command and no path. Always with its sentence.
pub const RULE_BROAD: Glyph = Glyph {
    unicode: "!",
    ascii: "!",
};

/// Every glyph in the table, for the twin-invariant test and audits.
pub const ALL: &[Glyph] = &[
    FOCUS, SELECT, PERMISSION, OK, ABSENT, ERROR, PENDING, STARTING, ACTIVE, WAITING, IDLE, ENDED,
    GROUP, FULL, ATTENTION, BRANCH, BRANCH_END, INTERNAL, PAUSED, FAILED,
];

/// The glyphs of the rules a project brings, held to the same invariant as
/// [`ALL`] (reglas-de-un-repositorio-ajeno).
pub const RULE_GLYPHS: &[Glyph] = &[RULE_WAITING, RULE_ACCEPTED, RULE_DENIES, RULE_BROAD];

/// A text of the agent's, drawn without a symbol that is the surface's to
/// draw: each occurrence is shown escaped, the way the approver shows what
/// would redraw the line. Nothing is taken out of it, and it cannot be read as
/// the mark.
#[must_use]
pub fn without(text: &str, symbol: &str) -> String {
    let mut parts = symbol.chars();
    let Some(first) = parts.next() else {
        return text.to_string();
    };
    let escaped = format!("\\u{{{:x}}}{}", u32::from(first), parts.as_str());
    text.replace(symbol, &escaped)
}

/// What is said beside [`INTERNAL`], so the symbol never stands alone.
#[must_use]
pub fn internal_word(lang: crate::shell::messages::Lang) -> &'static str {
    match lang {
        crate::shell::messages::Lang::Es => "herramienta interna",
        crate::shell::messages::Lang::En => "internal tool",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shell::present::{Presentation, PresentationEnv};

    #[test]
    fn every_glyph_has_an_ascii_twin() {
        // Invariante verificable: ningún glifo Unicode sin gemelo ASCII.
        for g in ALL.iter().chain(RULE_GLYPHS) {
            assert!(
                !g.ascii.is_empty(),
                "glyph {:?} has an empty ASCII twin",
                g.unicode
            );
            assert!(
                g.ascii.is_ascii(),
                "the ASCII twin of {:?} is not ASCII: {:?}",
                g.unicode,
                g.ascii
            );
        }
    }

    #[test]
    fn no_questions_has_a_symbol_of_its_own_and_its_twin() {
        // Scenario: La cabecera lo dice sin color
        assert_eq!((FULL.unicode, FULL.ascii), ("△", r"/!\"));
        assert!(
            ALL.iter().any(|glyph| glyph.unicode == FULL.unicode),
            "it is in the table the twin invariant walks"
        );
        // Shared with nothing: neither form is another symbol's.
        let same = |form: fn(&Glyph) -> &'static str| {
            ALL.iter()
                .filter(|glyph| form(glyph) == form(&FULL))
                .count()
        };
        assert_eq!(same(|glyph| glyph.unicode), 1);
        assert_eq!(same(|glyph| glyph.ascii), 1);
    }

    #[test]
    fn an_internal_tool_has_a_symbol_with_its_twin_and_a_word() {
        // Scenario: La bandeja marca la herramienta interna que espera
        // Scenario: La conversación del terminal dice la procedencia interna
        assert_eq!((INTERNAL.unicode, INTERNAL.ascii), ("◇", "<>"));
        assert!(
            ALL.iter().any(|glyph| glyph.unicode == INTERNAL.unicode),
            "it is in the table the twin invariant walks"
        );
        // Neither form is the mark of the mode that stops asking, which a
        // reader must never take for anything else.
        assert_ne!(INTERNAL.unicode, FULL.unicode);
        assert_ne!(INTERNAL.ascii, FULL.ascii);
        use crate::shell::messages::Lang;
        assert_eq!(internal_word(Lang::Es), "herramienta interna");
        assert_eq!(internal_word(Lang::En), "internal tool");
    }

    #[test]
    fn a_text_is_drawn_without_a_symbol_and_loses_nothing() {
        assert_eq!(without("ToolSearch", "◇"), "ToolSearch");
        assert_eq!(
            without("ToolSearch  ◇ internal tool", "◇"),
            "ToolSearch  \\u{25c7} internal tool"
        );
        assert_eq!(without("a <> b <> c", "<>"), "a \\u{3c}> b \\u{3c}> c");
        // Escaping it does not make another one.
        assert!(!without("<<>>", "<>").contains("<>"));
        assert!(!without("◇◇", "◇").contains('◇'));
    }

    #[test]
    fn ascii_presentation_uses_the_twin() {
        let ascii = Presentation::resolve(&PresentationEnv {
            ascii_flag: true,
            ..Default::default()
        });
        assert_eq!(FOCUS.text(&ascii), ">");
        let unicode = Presentation::resolve(&PresentationEnv {
            lang: Some("en_US.UTF-8".into()),
            ..Default::default()
        });
        assert_eq!(FOCUS.text(&unicode), "▸");
    }
}
