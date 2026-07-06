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
//! Headless CP-03 smoke — avatar render packets, atlas path, lip-sync during TTS.
//!
//! User gate (visual lip sync in running app):
//!   TA_DEV_PURCHASES=1 TA_DEV_VOICE=1 python3 scripts/build-ta.py --dev

#[cfg(test)]
mod tests {
    use super::super::{init_state, now_context, response_to_chat};
    use std::path::PathBuf;
    use std::sync::Mutex;
    use ta_core::{TAResponse, UserEvent};

    static ISOLATED_INIT: Mutex<()> = Mutex::new(());

    fn isolated_data_dir() -> PathBuf {
        let base = std::env::var("TMPDIR")
            .map(PathBuf::from)
            .unwrap_or_else(|_| std::env::temp_dir());
        base.join(format!("ta-desktop-cp03-{}", uuid::Uuid::new_v4()))
    }

    async fn init_state_isolated() -> super::super::AppState {
        let _guard = ISOLATED_INIT
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let dir = isolated_data_dir();
        std::fs::create_dir_all(&dir).expect("isolated data dir");
        let license_dir = dir.join("licenses");
        std::fs::create_dir_all(&license_dir).expect("isolated license dir");
        std::env::set_var("TA_DEVICE_DATA_DIR", dir.to_string_lossy().as_ref());
        std::env::set_var("TA_LICENSE_DIR", license_dir.to_string_lossy().as_ref());
        init_state().await.expect("init desktop state")
    }

    #[tokio::test]
    async fn cp03_avatar_packet_includes_atlas_path() {
        let state = init_state_isolated().await;
        let packet = state.attendant.avatar_packet().await;
        let atlas_path = packet
            .get("atlas")
            .and_then(|a| a.get("path"))
            .and_then(|p| p.as_str())
            .unwrap_or("");
        assert!(
            !atlas_path.is_empty(),
            "expected bootstrapped atlas.path in avatar packet"
        );
        assert!(
            std::path::Path::new(atlas_path).exists(),
            "atlas.path should exist on disk: {atlas_path}"
        );
    }

    #[tokio::test]
    async fn cp03_text_query_avatar_speaking_with_lip_sync() {
        let state = init_state_isolated().await;
        let resp = state
            .attendant
            .handle_event(UserEvent::TextQuery {
                text: "CP-03 lip sync check".into(),
                context: now_context(),
            })
            .await
            .expect("text query");

        let chat = response_to_chat(resp, &state.attendant)
            .await
            .expect("chat response");

        assert!(!chat.audio_b64.is_empty(), "TTS audio should be present");
        let packet = &chat.avatar_packet;
        assert_eq!(
            packet.get("state").and_then(|s| s.as_str()),
            Some("speaking"),
            "avatar should be in speaking state after TTS"
        );
        let mouth_open = packet
            .get("mouth")
            .and_then(|m| m.get("openness"))
            .and_then(|o| o.as_f64())
            .unwrap_or(0.0);
        assert!(
            mouth_open > 0.0 || packet.get("lip_sync").is_some(),
            "speaking packet should include viseme-driven mouth or lip_sync"
        );
    }

    #[tokio::test]
    async fn cp03_get_avatar_packet_schema() {
        let state = init_state_isolated().await;
        let packet = state.attendant.avatar_packet().await;
        assert!(packet.get("rig").is_some(), "rig section required");
        assert!(packet.get("atlas").is_some(), "atlas section required");
        assert!(
            packet.get("mouth").is_some(),
            "mouth section required for lip sync"
        );
    }

    #[tokio::test]
    async fn cp03_voice_query_returns_full_response() {
        let state = init_state_isolated().await;
        // Mock STT accepts any non-empty PCM; empty vec still exercises the path.
        let mock_pcm = vec![0u8; 3200];
        let resp = state
            .attendant
            .handle_event(UserEvent::VoiceQuery {
                audio: mock_pcm,
                context: now_context(),
            })
            .await
            .expect("voice query");

        assert!(
            !matches!(resp, TAResponse::Ack),
            "voice query should produce a spoken response"
        );
    }
}
