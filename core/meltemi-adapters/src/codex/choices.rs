// SPDX-License-Identifier: Apache-2.0

//! Per-thread overrides. The CLI owns the catalogue and the thread defaults.
use agent_client_protocol::schema::v1::{
    SessionConfigKind, SessionConfigOption, SessionConfigOptionCategory, SessionConfigOptionValue,
    SessionConfigSelect, SessionConfigSelectOption, SetSessionConfigOptionRequest,
};
use serde::Deserialize;
use serde_json::Value;

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Model {
    model: String,
    display_name: String,
    #[serde(default)]
    hidden: bool,
    default_reasoning_effort: String,
    supported_reasoning_efforts: Vec<Level>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Level {
    reasoning_effort: String,
}

impl Model {
    fn supports(&self, effort: &str) -> bool {
        self.supported_reasoning_efforts
            .iter()
            .any(|l| l.reasoning_effort == effort)
    }
}

#[derive(Debug)]
pub(super) struct Choices {
    catalog: Vec<Model>,
    current: Option<String>,
    initial_effort: Option<String>,
    model_override: Option<String>,
    effort_override: Option<String>,
}

impl Choices {
    pub(super) fn new(
        current: Option<String>,
        initial_effort: Option<String>,
        effort_override: Option<String>,
    ) -> Self {
        Self {
            catalog: Vec::new(),
            current,
            initial_effort,
            model_override: None,
            effort_override,
        }
    }

    pub(super) fn discover(&mut self, answer: &Value) {
        let Some(rows) = answer["data"].as_array() else {
            return;
        };
        for row in rows.iter().take(100) {
            if let Ok(model) = serde_json::from_value::<Model>(row.clone())
                && !model.hidden
                && !model.model.is_empty()
                && !self.catalog.iter().any(|m| m.model == model.model)
            {
                self.catalog.push(model);
            }
        }
    }

    // An external model or an incomplete catalogue cannot disprove a choice.
    pub(super) fn incompatible_effort(&self) -> bool {
        self.selected().is_some_and(|model| {
            !model.supported_reasoning_efforts.is_empty()
                && self
                    .effort_override
                    .as_deref()
                    .is_some_and(|e| !model.supports(e))
        })
    }

    fn selected(&self) -> Option<&Model> {
        let id = self.model_override.as_ref().or(self.current.as_ref())?;
        self.catalog.iter().find(|m| &m.model == id)
    }

    pub(super) fn overrides(&self) -> (Option<String>, Option<String>) {
        (self.model_override.clone(), self.effort_override.clone())
    }

    pub(super) fn options(&self) -> Vec<SessionConfigOption> {
        let Some(current) = self.model_override.as_ref().or(self.current.as_ref()) else {
            return Vec::new();
        };
        if self.catalog.is_empty() {
            return Vec::new();
        }
        let mut models: Vec<_> = self
            .catalog
            .iter()
            .map(|m| SessionConfigSelectOption::new(m.model.clone(), m.display_name.clone()))
            .collect();
        // A configured model may be active without being offered for new turns.
        if self.selected().is_none() {
            models.insert(
                0,
                SessionConfigSelectOption::new(current.clone(), current.clone()),
            );
        }
        let mut result = vec![
            SessionConfigOption::new(
                "model",
                "Model",
                SessionConfigKind::Select(SessionConfigSelect::new(current.clone(), models)),
            )
            .category(SessionConfigOptionCategory::Model),
        ];
        let Some(model) = self.selected() else {
            return result;
        };
        let effort = self
            .effort_override
            .as_ref()
            .or(self.initial_effort.as_ref())
            .unwrap_or(&model.default_reasoning_effort);
        if model.supports(effort) {
            let levels: Vec<_> = model
                .supported_reasoning_efforts
                .iter()
                .map(|l| {
                    SessionConfigSelectOption::new(
                        l.reasoning_effort.clone(),
                        l.reasoning_effort.clone(),
                    )
                })
                .collect();
            result.push(
                SessionConfigOption::new(
                    "effort",
                    "Effort",
                    SessionConfigKind::Select(SessionConfigSelect::new(effort.clone(), levels)),
                )
                .category(SessionConfigOptionCategory::ThoughtLevel),
            );
        }
        result
    }

    pub(super) fn apply(
        &mut self,
        request: &SetSessionConfigOptionRequest,
    ) -> Option<Vec<SessionConfigOption>> {
        let SessionConfigOptionValue::ValueId { value } = &request.value else {
            return None;
        };
        let value = value.0.as_ref();
        let current = self.model_override.as_ref().or(self.current.as_ref())?;
        match request.config_id.0.as_ref() {
            "model" if current == value => (),
            "model" => {
                let next = self.catalog.iter().find(|m| m.model == value)?;
                let effort = self
                    .effort_override
                    .as_ref()
                    .or(self.initial_effort.as_ref())
                    .filter(|e| next.supports(e))
                    .unwrap_or(&next.default_reasoning_effort);
                if !next.supports(effort) {
                    return None;
                }
                self.effort_override = Some(effort.clone());
                self.model_override = Some(value.to_owned());
            }
            "effort" if self.selected()?.supports(value) => {
                self.effort_override = Some(value.to_owned())
            }
            _ => return None,
        }
        Some(self.options())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn model_change_restricts_effort_and_preserves_the_thread_defaults_until_selected() {
        let mut choices = Choices::new(Some("a".into()), Some("high".into()), None);
        assert!(choices.options().is_empty());
        choices.discover(&json!({"data":[
            {"model":"a","displayName":"A","supportedReasoningEfforts":[{"reasoningEffort":"high"}],"defaultReasoningEffort":"high"},
            {"model":"b","displayName":"B","supportedReasoningEfforts":[{"reasoningEffort":"low"},{"reasoningEffort":"medium"}],"defaultReasoningEffort":"low"}
        ]}));
        assert_eq!(choices.options().len(), 2);
        choices.effort_override = Some("low".into());
        assert!(choices.incompatible_effort());
        choices.current = Some("private-default".into());
        assert!(!choices.incompatible_effort());
        choices.effort_override = None;
        assert_eq!(choices.options().len(), 1);
        assert_eq!(choices.overrides(), (None, None));
        let select = |id: &str, value: &str| {
            serde_json::from_value(json!({"sessionId":"s","configId":id,"value":value})).unwrap()
        };
        assert!(choices.apply(&select("model", "b")).is_some());
        assert!(choices.apply(&select("effort", "high")).is_none());
        assert_eq!(choices.overrides(), (Some("b".into()), Some("low".into())));
        assert!(choices.apply(&select("effort", "medium")).is_some());
        assert_eq!(choices.overrides().1.as_deref(), Some("medium"));
    }
}
