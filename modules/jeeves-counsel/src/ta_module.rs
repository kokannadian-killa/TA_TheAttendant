// The Attendant: Sovereign Edition (BASE)
// Copyright (c) 2026 Kaine Mathew Couture
// All rights reserved.
//
// Sovereign AI Technologies Inc. is a planned business name.
// All intellectual property rights are currently held by the author.
// Upon formal incorporation, rights will be assigned to the corporate entity.
//
// This file is part of the open core of BASE and is licensed under the MIT License.
// See LICENSE in the project root for full terms.
//
use anyhow::Result;
use async_trait::async_trait;
use std::path::PathBuf;
use ta_core::{Context, ModuleAction, TAModule, TAResponse, UserEvent, VoiceTrigger};

use crate::JeevesCounsel;

#[async_trait]
impl TAModule for JeevesCounsel {
    fn id(&self) -> &str {
        "jeeves-counsel"
    }

    fn name(&self) -> &str {
        "Jeeves Counsel"
    }

    fn is_licensed(&self) -> bool {
        true
    }

    async fn handle_event(&self, event: &UserEvent) -> Result<Option<TAResponse>> {
        match event {
            UserEvent::TextQuery { text, context } => {
                if is_review_trigger(text) {
                    let path = extract_contract_path(text, context)?;
                    let report = self.review_contract(path).await?;
                    return Ok(Some(TAResponse::Brief { text: report }));
                }
            }
            UserEvent::ModuleCommand { module_id, payload } if module_id == self.id() => {
                if let Some(path_str) = payload.get("file_path").and_then(|v| v.as_str()) {
                    let path = PathBuf::from(path_str);
                    let report = self.review_contract(path).await?;
                    return Ok(Some(TAResponse::Brief { text: report }));
                }
            }
            _ => {}
        }
        Ok(None)
    }

    async fn daily_tick(&self) -> Result<Vec<ModuleAction>> {
        Ok(vec![])
    }

    fn voice_triggers(&self) -> Vec<VoiceTrigger> {
        vec![VoiceTrigger::new("Jeeves, review this contract")
            .with_description("Parse and analyze a contract locally for risks and missing clauses")]
    }
}

fn is_review_trigger(text: &str) -> bool {
    let lower = text.to_lowercase();
    lower.contains("review this contract") || lower.contains("review the contract")
}

fn extract_contract_path(text: &str, context: &Context) -> Result<PathBuf> {
    if let Some(path) = extract_path_from_text(text) {
        return Ok(path);
    }

    if let Some(location) = &context.location {
        let candidate = PathBuf::from(location);
        if candidate.is_file() {
            return Ok(candidate);
        }
    }

    anyhow::bail!(
        "No contract file found. Say \"Jeeves, review this contract at /path/to/file.txt\" \
         or send a ModuleCommand with file_path."
    )
}

fn extract_path_from_text(text: &str) -> Option<PathBuf> {
    // Absolute path after "at "
    if let Some(idx) = text.to_lowercase().find(" at ") {
        let rest = text[idx + 4..].trim().trim_matches('"').trim_matches('\'');
        if !rest.is_empty() {
            let path = PathBuf::from(rest.split_whitespace().next()?);
            if path.is_file() {
                return Some(path);
            }
        }
    }

    // Any absolute path token in the utterance
    for token in text.split_whitespace() {
        let clean = token.trim_matches(|c| c == '"' || c == '\'' || c == ',' || c == '.');
        if clean.starts_with('/') {
            let path = PathBuf::from(clean);
            if path.is_file() {
                return Some(path);
            }
        }
    }

    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_review_trigger() {
        assert!(is_review_trigger("Jeeves, review this contract at /tmp/x.txt"));
        assert!(!is_review_trigger("what is the weather"));
    }
}
