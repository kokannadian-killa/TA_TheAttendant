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
    /// Complete a chat turn with system + user prompts.
    async fn complete(&self, system: &str, user: &str) -> Result<String>;

    /// Optional streaming hook for Gate 2+ desktop WebSocket.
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

/// Estate agent owns the sole production implementation (`apps/estate/src/llm_engine.rs`).
/// CoreBrain calls this via dependency injection — never embeds llama.cpp directly.
