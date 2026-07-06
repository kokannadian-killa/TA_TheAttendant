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
//! Headless CP-01 smoke — desktop Attendant via Estate WebSocket brain.
//!
//! Run with estate serving real GGUF:
//!   CP01_LIVE=1 TA_LLM_MODE=estate cargo test -p ta-desktop cp01_live -- --nocapture

#[cfg(test)]
mod tests {
    use super::super::config::{load_llm_config, LlmMode};
    use super::super::{default_data_dir, init_state, now_context, response_to_chat};
    use ta_core::{TAResponse, UserEvent};

    fn live_enabled() -> bool {
        std::env::var("CP01_LIVE").ok().as_deref() == Some("1")
    }

    #[test]
    fn cp01_estate_mode_from_env() {
        let prior = std::env::var("TA_LLM_MODE").ok();
        std::env::set_var("TA_LLM_MODE", "estate");

        let dir = default_data_dir();
        let cfg = load_llm_config(&dir);
        assert_eq!(cfg.mode, LlmMode::Estate);
        assert!(cfg.estate_ws_url.contains("8473"));

        std::env::remove_var("TA_LLM_MODE");
        if let Some(v) = prior {
            std::env::set_var("TA_LLM_MODE", v);
        }
    }

    #[tokio::test]
    async fn cp01_live_desktop_estate_brain_and_memory() {
        if !live_enabled() {
            return;
        }

        std::env::set_var("TA_LLM_MODE", "estate");
        let ws_url = std::env::var("TA_ESTATE_WS_URL")
            .unwrap_or_else(|_| "ws://127.0.0.1:8473/ws".into());
        std::env::set_var("TA_ESTATE_WS_URL", &ws_url);

        let state = init_state().await.expect("init desktop state");
        let memory_path = default_data_dir().join("memory.db");

        let resp = state
            .attendant
            .handle_event(UserEvent::TextQuery {
                text: "Hello CP-01".into(),
                context: now_context(),
            })
            .await
            .expect("text query via estate brain");

        assert!(
            !matches!(resp, TAResponse::Ack),
            "unexpected Ack for text query"
        );

        let chat = response_to_chat(resp, &state.attendant)
            .await
            .expect("chat response");

        assert!(
            !chat.text.contains("mock inference"),
            "expected non-mock estate reply, got: {}",
            chat.text
        );
        assert!(
            !chat.text.contains("Running locally with mock inference"),
            "desktop still on local mock backend: {}",
            chat.text
        );
        assert!(!chat.text.is_empty(), "empty estate reply");

        assert!(
            memory_path.exists(),
            "memory.db missing at {}",
            memory_path.display()
        );
        assert!(
            std::fs::metadata(&memory_path)
                .map(|m| m.len() > 4096)
                .unwrap_or(false),
            "memory.db too small — expected persisted interaction at {}",
            memory_path.display()
        );
    }
}
