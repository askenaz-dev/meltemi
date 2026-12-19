// SPDX-License-Identifier: Apache-2.0

//! One call is asked about once (permisos-sin-ruido D1).
//!
//! The CLI has two ways to ask and uses both for some calls. The gate
//! ([`super::gate`]) runs before every tool; and for a path the CLI itself
//! protects — `.claude/`, `.git/` — a yes from the gate is not enough for it, so
//! it consults the prompt tool ([`super::shim`]) about the very same call. Both
//! arrive here, and relaying both puts the same question to a person twice, the
//! second the instant they answered the first.
//!
//! So what the gate was allowed is kept for the rest of the turn, and the prompt
//! tool gets that same answer, once. The match is exact — the call's id, the
//! tool and the arguments — because the person decided what they were shown and
//! nothing else. Anything short of it is asked.

use serde_json::Value;

use super::rendezvous::{Ask, Via};

/// The calls the gate was allowed in this turn and nobody has asked about again.
#[derive(Debug, Default)]
pub struct Settled(Vec<Allowed>);

#[derive(Debug)]
struct Allowed {
    tool_use_id: String,
    tool: String,
    input: Value,
    payload: Value,
}

impl Settled {
    /// Keeps what was answered, when it is an answer the prompt tool may ask
    /// for again: an allowance, given to the gate, about a call with a name. A
    /// refusal is never asked about again, because the call does not run.
    pub fn keep(&mut self, ask: &Ask, payload: &Value) {
        let Some(tool_use_id) = ask.tool_use_id.clone() else {
            return;
        };
        if ask.via == Via::Gate && payload["behavior"] == "allow" {
            self.0.push(Allowed {
                tool_use_id,
                tool: ask.tool.clone(),
                input: ask.input.clone(),
                payload: payload.clone(),
            });
        }
    }

    /// The answer this question already has, taken: it is good once.
    pub fn take(&mut self, ask: &Ask) -> Option<Value> {
        if ask.via != Via::Prompt {
            return None;
        }
        let at = self.0.iter().position(|allowed| {
            Some(&allowed.tool_use_id) == ask.tool_use_id.as_ref()
                && allowed.tool == ask.tool
                // The arguments as they were, or as the answer completed them:
                // the gate hands a question's answer back inside its input.
                && (allowed.input == ask.input || allowed.payload["updatedInput"] == ask.input)
        })?;
        Some(self.0.remove(at).payload)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn ask(via: Via, id: Option<&str>, tool: &str, input: Value) -> Ask {
        Ask::about(via, tool, id, None, input)
    }

    fn allowed() -> Value {
        json!({"behavior": "allow", "updatedInput": {"file_path": "/repo/.claude/a.md"}})
    }

    #[test]
    fn the_second_question_about_a_call_has_the_answer_of_the_first() {
        // Scenario: Una ruta protegida por el CLI no pregunta dos veces
        let input = json!({"file_path": "/repo/.claude/a.md"});
        let mut settled = Settled::default();
        settled.keep(
            &ask(Via::Gate, Some("t1"), "Write", input.clone()),
            &allowed(),
        );
        assert_eq!(
            settled.take(&ask(Via::Prompt, Some("t1"), "Write", input.clone())),
            Some(allowed())
        );
        // Scenario: Una decisión no vale para la llamada siguiente
        assert_eq!(
            settled.take(&ask(Via::Prompt, Some("t1"), "Write", input)),
            None,
            "an answer is good once"
        );
    }

    #[test]
    fn anything_that_differs_is_asked() {
        // Scenario: Otros argumentos vuelven a preguntar
        let input = json!({"file_path": "/repo/.claude/a.md"});
        let mut settled = Settled::default();
        settled.keep(
            &ask(Via::Gate, Some("t1"), "Write", input.clone()),
            &allowed(),
        );
        for other in [
            ask(Via::Prompt, Some("t2"), "Write", input.clone()),
            ask(Via::Prompt, None, "Write", input.clone()),
            ask(Via::Prompt, Some("t1"), "Edit", input.clone()),
            ask(
                Via::Prompt,
                Some("t1"),
                "Write",
                json!({"file_path": "/repo/.claude/b.md"}),
            ),
            // The gate itself always asks: it runs in front of every call.
            ask(Via::Gate, Some("t1"), "Write", input.clone()),
        ] {
            assert_eq!(settled.take(&other), None, "{other:?}");
        }
        assert!(
            settled
                .take(&ask(Via::Prompt, Some("t1"), "Write", input))
                .is_some(),
            "and none of them spent the answer"
        );
    }

    #[test]
    fn a_refusal_and_an_unnamed_call_leave_nothing_to_repeat() {
        let input = json!({"command": "rm -rf /"});
        let mut settled = Settled::default();
        settled.keep(
            &ask(Via::Gate, Some("t1"), "Bash", input.clone()),
            &json!({"behavior": "deny"}),
        );
        settled.keep(&ask(Via::Gate, None, "Bash", input.clone()), &allowed());
        settled.keep(
            &ask(Via::Prompt, Some("t2"), "Bash", input.clone()),
            &allowed(),
        );
        for id in [Some("t1"), Some("t2"), None] {
            assert_eq!(
                settled.take(&ask(Via::Prompt, id, "Bash", input.clone())),
                None
            );
        }
    }
}
