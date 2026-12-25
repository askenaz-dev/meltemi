// SPDX-License-Identifier: Apache-2.0

//! The rules a project brings, in the terminal (reglas-de-un-repositorio-ajeno,
//! design "TUI"): each rule in words, with its state as a symbol that has an
//! ASCII twin and a word — `○ espera`, `✓ aceptada`, `✕ deniega` — and `!` on
//! the one that names no command and no path. Pure functions over the
//! daemon's listing, so what the overlay and its confirmation say is tested
//! without a terminal.

use meltemi_proto::{
    PermissionProjectRulesResult, PermissionRule, PermissionRuleEffect, ProjectRule,
    ProjectRuleState,
};

use crate::approver::clean;
use crate::shell::glyphs::{self, Glyph};
use crate::shell::messages::{Lang, Msg, text};
use crate::shell::present::Presentation;

/// The symbol and the word of a rule's state.
#[must_use]
pub fn state_of(state: ProjectRuleState, lang: Lang) -> (Glyph, &'static str) {
    match state {
        ProjectRuleState::Waiting => (glyphs::RULE_WAITING, text(Msg::RulesWaitingWord, lang)),
        ProjectRuleState::Accepted => (glyphs::RULE_ACCEPTED, text(Msg::RulesAcceptedWord, lang)),
        ProjectRuleState::Restriction => (glyphs::RULE_DENIES, text(Msg::RulesDenyWord, lang)),
    }
}

/// A rule of the project's file in words, in the reader's language, without
/// its scope: the file is said once, above the list.
#[must_use]
pub fn rule_words(rule: &PermissionRule, lang: Lang) -> String {
    let es = lang == Lang::Es;
    let allows = rule.effect == PermissionRuleEffect::Allow;
    let effect = match (allows, es) {
        (true, true) => "permite",
        (true, false) => "allows",
        (false, true) => "deniega",
        (false, false) => "denies",
    };
    let verb = match (rule.tool.as_deref(), es) {
        (_, _) if rule.command_prefix.is_some() => {
            if es {
                "ejecutar".to_string()
            } else {
                "running".to_string()
            }
        }
        (None, _) => String::new(),
        (Some("execute"), true) => "ejecutar".into(),
        (Some("execute"), false) => "running".into(),
        (Some("edit"), true) => "editar".into(),
        (Some("edit"), false) => "editing".into(),
        (Some("read"), true) => "leer".into(),
        (Some("read"), false) => "reading".into(),
        (Some("delete"), true) => "borrar".into(),
        (Some("delete"), false) => "deleting".into(),
        (Some("move"), true) => "mover".into(),
        (Some("move"), false) => "moving".into(),
        (Some("search"), true) => "buscar".into(),
        (Some("search"), false) => "searching".into(),
        (Some("fetch"), true) => "traer de la red".into(),
        (Some("fetch"), false) => "fetching from the network".into(),
        (Some(other), true) => format!("la herramienta {}", clean(other)),
        (Some(other), false) => format!("the tool {}", clean(other)),
    };
    let object = match (&rule.command_prefix, &rule.path_prefix) {
        (Some(command), _) if rule.exact && es => format!("`{}` y nada más", clean(command)),
        (Some(command), _) if rule.exact => format!("`{}` and nothing else", clean(command)),
        (Some(command), _) if es => format!("lo que empiece por `{}`", clean(command)),
        (Some(command), _) => format!("whatever starts with `{}`", clean(command)),
        (None, Some(path)) if es => format!("todo lo que esté en `{}`", clean(path)),
        (None, Some(path)) => format!("everything in `{}`", clean(path)),
        (None, None) => match (rule.tool.as_deref(), es) {
            (None, true) => "todo".into(),
            (None, false) => "everything".into(),
            (Some("execute"), true) => "cualquier comando".into(),
            (Some("execute"), false) => "any command".into(),
            (Some(_), true) => "sin ningún límite".into(),
            (Some(_), false) => "without any limit".into(),
        },
    };
    [effect, verb.as_str(), object.as_str()]
        .into_iter()
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

/// One row of the list, with the focus marker when it is under the cursor.
#[must_use]
pub fn row_line(row: &ProjectRule, focused: bool, present: &Presentation, lang: Lang) -> String {
    let marker = if focused {
        glyphs::FOCUS.text(present)
    } else {
        " "
    };
    let (glyph, word) = state_of(row.state, lang);
    let broad = if row.broad {
        format!(
            " {} — {}",
            glyphs::RULE_BROAD.text(present),
            text(Msg::RulesBroad, lang)
        )
    } else {
        String::new()
    };
    let new = if row.new {
        format!(" ({})", text(Msg::RulesNew, lang))
    } else {
        String::new()
    };
    format!(
        "{marker} {} {word:<9} {:>2}. {}{broad}{new}",
        glyph.text(present),
        row.number,
        rule_words(&row.rule, lang)
    )
}

/// The whole overlay: the file, each rule, the keys and the note.
#[must_use]
pub fn overlay(
    listing: Option<&PermissionProjectRulesResult>,
    selected: usize,
    present: &Presentation,
    lang: Lang,
) -> String {
    let Some(listing) = listing else {
        return text(Msg::RulesLoading, lang).to_string();
    };
    let mut lines = vec![format!(
        ".meltemi/permissions.toml · {}",
        clean(&listing.project_root)
    )];
    if listing.rules.is_empty() {
        lines.push(text(Msg::RulesNone, lang).to_string());
    }
    let selected = selected.min(listing.rules.len().saturating_sub(1));
    for (at, row) in listing.rules.iter().enumerate() {
        lines.push(row_line(row, at == selected, present, lang));
    }
    for gone in &listing.gone {
        lines.push(format!(
            "    {} — {}",
            rule_words(&gone.rule, lang),
            text(Msg::RulesGone, lang)
        ));
    }
    for diagnostic in &listing.diagnostics {
        lines.push(format!("    ? {}", clean(diagnostic)));
    }
    lines.push(String::new());
    lines.push(text(Msg::RulesHint, lang).to_string());
    lines.push(text(Msg::RulesNote, lang).to_string());
    lines.join("\n")
}

/// What accepting every rule that waits asks: how many, and each one that
/// names no command and no path, by name.
#[must_use]
pub fn confirm_all(listing: Option<&PermissionProjectRulesResult>, lang: Lang) -> String {
    let Some(listing) = listing else {
        return text(Msg::RulesLoading, lang).to_string();
    };
    let waiting: Vec<&ProjectRule> = listing
        .rules
        .iter()
        .filter(|row| row.state == ProjectRuleState::Waiting)
        .collect();
    if waiting.is_empty() {
        return text(Msg::RulesNoneWaiting, lang).to_string();
    }
    let mut said = text(Msg::RulesConfirm, lang).replace("{n}", &waiting.len().to_string());
    for row in waiting.iter().filter(|row| row.broad) {
        said.push('\n');
        said.push_str(
            &text(Msg::RulesConfirmBroad, lang).replace("{rule}", &rule_words(&row.rule, lang)),
        );
    }
    said.push_str("\n\n");
    said.push_str(text(Msg::RulesConfirmKeys, lang));
    said
}

#[cfg(test)]
mod tests {
    use super::*;
    use meltemi_proto::PermissionRuleScope;

    fn rule(
        effect: PermissionRuleEffect,
        tool: Option<&str>,
        command: Option<&str>,
    ) -> PermissionRule {
        PermissionRule {
            effect,
            tool: tool.map(Into::into),
            command_prefix: command.map(Into::into),
            exact: false,
            path_prefix: None,
            scope: PermissionRuleScope::Project,
        }
    }

    fn listing() -> PermissionProjectRulesResult {
        PermissionProjectRulesResult {
            project_root: "/repo".into(),
            file: "/repo/.meltemi/permissions.toml".into(),
            exists: true,
            rules: vec![
                ProjectRule {
                    number: 1,
                    rule: PermissionRule {
                        exact: true,
                        ..rule(
                            PermissionRuleEffect::Allow,
                            Some("execute"),
                            Some("npm test"),
                        )
                    },
                    state: ProjectRuleState::Waiting,
                    broad: false,
                    new: true,
                    accepted_at: None,
                },
                ProjectRule {
                    number: 2,
                    rule: rule(PermissionRuleEffect::Allow, Some("execute"), None),
                    state: ProjectRuleState::Waiting,
                    broad: true,
                    new: false,
                    accepted_at: None,
                },
                ProjectRule {
                    number: 3,
                    rule: rule(
                        PermissionRuleEffect::Allow,
                        Some("execute"),
                        Some("cargo test"),
                    ),
                    state: ProjectRuleState::Accepted,
                    broad: false,
                    new: false,
                    accepted_at: Some("2026-12-24T00:00:00Z".into()),
                },
                ProjectRule {
                    number: 4,
                    rule: rule(
                        PermissionRuleEffect::Deny,
                        Some("execute"),
                        Some("git push"),
                    ),
                    state: ProjectRuleState::Restriction,
                    broad: false,
                    new: false,
                    accepted_at: None,
                },
            ],
            gone: vec![],
            fingerprint: "0123456789abcdef".into(),
            waiting: 2,
            new: 1,
            diagnostics: vec![],
        }
    }

    #[test]
    fn the_list_says_each_state_with_a_symbol_and_a_word() {
        // Scenario: La paleta lista las reglas con su estado
        let unicode = Presentation {
            color: false,
            unicode: true,
            truecolor: false,
        };
        let ascii = Presentation {
            color: false,
            unicode: false,
            truecolor: false,
        };
        let es = overlay(Some(&listing()), 0, &unicode, Lang::Es);
        for line in [
            "▸ ○ espera     1. permite ejecutar `npm test` y nada más (nueva)",
            "  ○ espera     2. permite ejecutar cualquier comando ! — no nombra comando ni ruta",
            "  ✓ aceptada   3. permite ejecutar lo que empiece por `cargo test`",
            "  ✕ deniega    4. deniega ejecutar lo que empiece por `git push`",
        ] {
            assert!(es.contains(line), "{line}\n{es}");
        }
        let en = overlay(Some(&listing()), 1, &ascii, Lang::En);
        for line in [
            "  o waiting    1. allows running `npm test` and nothing else (new)",
            "> o waiting    2. allows running any command ! — names no command and no path",
            "  v accepted   3. allows running whatever starts with `cargo test`",
            "  x denies     4. denies running whatever starts with `git push`",
        ] {
            assert!(en.contains(line), "{line}\n{en}");
        }
        for glyph in ["○", "✓", "✕", "▸"] {
            assert!(!en.contains(glyph), "the ASCII twin of {glyph}: {en}");
        }
    }

    #[test]
    fn accepting_all_says_how_many_and_names_the_broad_one() {
        // Scenario: Aceptar desde el terminal se confirma
        let es = confirm_all(Some(&listing()), Lang::Es);
        assert!(es.contains("¿Aceptar las 2 reglas que esperan"), "{es}");
        assert!(
            es.contains("no nombra comando ni ruta: permite ejecutar cualquier comando"),
            "{es}"
        );
        let en = confirm_all(Some(&listing()), Lang::En);
        assert!(en.contains("Accept the 2 rules that wait"), "{en}");
        assert!(en.contains("y accepts"), "{en}");
    }

    #[test]
    fn a_rule_with_an_unknown_tool_is_said_as_written_and_escaped() {
        let odd = rule(PermissionRuleEffect::Allow, Some("think\u{1b}[2J"), None);
        let said = rule_words(&odd, Lang::En);
        assert!(!said.contains('\u{1b}'), "{said}");
        assert!(said.starts_with("allows the tool think"), "{said}");
    }
}
