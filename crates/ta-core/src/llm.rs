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
//! LLM backend trait — Estate implements; CoreBrain delegates inference here.

use anyhow::Result;
use async_trait::async_trait;

/// Local GGUF inference backend (llama.cpp in Estate hub).
#[async_trait]
pub trait LlmBackend: Send + Sync {
    async fn complete(&self, system: &str, user: &str) -> Result<String>;

    async fn complete_streaming(
        &self,
        system: &str,
        user: &str,
        _on_token: Box<dyn Fn(&str) + Send>,
    ) -> Result<String> {
        self.complete(system, user).await
    }

    fn model_name(&self) -> &str;
    fn is_loaded(&self) -> bool;
}

/// Mock LLM for desktop dev and tests when Estate engine is unavailable.
pub struct MockLlmBackend {
    attendant_name: String,
}

impl MockLlmBackend {
    pub fn new(attendant_name: impl Into<String>) -> Self {
        Self {
            attendant_name: attendant_name.into(),
        }
    }
}

#[async_trait]
impl LlmBackend for MockLlmBackend {
    async fn complete(&self, system: &str, user: &str) -> Result<String> {
        let _ = system;
        Ok(format!(
            "({}) I heard you say: \"{}\". Running locally with mock inference.",
            self.attendant_name, user
        ))
    }

    fn model_name(&self) -> &str {
        "mock-local"
    }

    fn is_loaded(&self) -> bool {
        true
    }
}
