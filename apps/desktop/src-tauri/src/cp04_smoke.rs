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
//! Headless CP-04 smoke — chat history, store skin mapping, purchase dev mode.
//!
//! Live store flow (requires `TA_DEV_PURCHASES=1`):
//!   TA_DEV_PURCHASES=1 cargo test -p ta-desktop cp04_live -- --nocapture

#[cfg(test)]
mod tests {
    use super::super::purchase_mode::dev_purchases_enabled;
    use super::super::{
        avatar_skin_sku_for_id, init_state, is_avatar_skin_licensed, is_free_avatar_skin,
        now_context, parse_chat_history_from_memories, response_to_chat, skin_id_for_sku,
    };
    use std::path::PathBuf;
    use std::sync::{Arc, Mutex};
    use ta_core::{TAResponse, UserEvent};
    use ta_payment::{ProductType, SecureLicenseManager, SecureLicenseManagerApi};

    /// Serializes env-based init — parallel cp04 tests clobber `TA_DEVICE_DATA_DIR`.
    static ISOLATED_INIT: Mutex<()> = Mutex::new(());

    fn isolated_data_dir() -> PathBuf {
        let base = std::env::var("TMPDIR")
            .map(PathBuf::from)
            .unwrap_or_else(|_| std::env::temp_dir());
        base.join(format!("ta-desktop-cp04-{}", uuid::Uuid::new_v4()))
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

    #[test]
    fn cp04_skin_id_for_cyberpunk_sku() {
        let skin = skin_id_for_sku("SKIN-CYBERPUNK-001").expect("catalog skin");
        assert_eq!(skin, "cyberpunk");
    }

    #[test]
    fn cp04_avatar_skin_sku_resolves_slug() {
        let sku = avatar_skin_sku_for_id("cyberpunk").expect("SKU for slug");
        assert_eq!(sku, "SKIN-CYBERPUNK-001");
    }

    #[test]
    fn cp04_default_skin_is_free() {
        assert!(is_free_avatar_skin("default"));
        assert!(is_free_avatar_skin("sable_default"));
        assert!(!is_free_avatar_skin("cyberpunk"));
    }

    #[test]
    fn cp04_chat_history_parses_memory_lines() {
        // recall_for_query returns newest interaction first; parser yields chronological chat order.
        let memories = vec![
            "User: What is on my calendar?\nAssistant: Three events today.".into(),
            "User: Good morning\nAssistant: Brief ready.".into(),
        ];
        let messages = parse_chat_history_from_memories(&memories);
        assert_eq!(messages.len(), 4);
        assert_eq!(messages[0]["from"], "user");
        assert_eq!(messages[0]["text"], "Good morning");
        assert_eq!(messages[1]["from"], "ta");
        assert_eq!(messages[1]["text"], "Brief ready.");
        assert_eq!(messages[2]["from"], "user");
        assert_eq!(messages[2]["text"], "What is on my calendar?");
        assert_eq!(messages[3]["from"], "ta");
        assert_eq!(messages[3]["text"], "Three events today.");
    }

    #[tokio::test]
    async fn cp04_live_purchase_unlocks_skin() {
        if std::env::var("CP04_LIVE").ok().as_deref() != Some("1") {
            return;
        }
        if !dev_purchases_enabled() {
            panic!("CP04_LIVE requires TA_DEV_PURCHASES=1");
        }

        let license_dir = std::env::temp_dir().join(format!(
            "ta-desktop-cp04-{}",
            uuid::Uuid::new_v4()
        ));
        std::fs::create_dir_all(&license_dir).expect("temp license dir");

        let manager = SecureLicenseManager::init(license_dir.clone())
            .await
            .expect("init license manager");
        let licenses: Arc<dyn SecureLicenseManagerApi> = Arc::new(manager);

        let sku = "SKIN-CYBERPUNK-001";
        assert!(
            !is_avatar_skin_licensed(licenses.as_ref(), "cyberpunk")
                .await
                .expect("license check"),
            "skin should be locked before purchase"
        );

        let receipt = licenses.purchase(sku).await.expect("dev purchase");
        licenses.redeem_receipt(receipt).await.expect("redeem receipt");

        assert!(
            is_avatar_skin_licensed(licenses.as_ref(), "cyberpunk")
                .await
                .expect("license check after purchase"),
            "skin should unlock after dev purchase"
        );

        let skin_id = skin_id_for_sku(sku).expect("skin id from sku");
        assert_eq!(skin_id, "cyberpunk");

        let _ = std::fs::remove_dir_all(&license_dir);
    }

    #[test]
    fn cp04_store_catalog_includes_avatar_skins() {
        let skins: Vec<_> = ta_payment::store_catalog::get_all_products()
            .into_iter()
            .filter(|p| p.product_type == ProductType::AvatarSkin)
            .collect();
        assert!(!skins.is_empty(), "store catalog should list avatar skins");
        assert!(
            skins.iter().any(|p| p.sku == "SKIN-CYBERPUNK-001"),
            "cyberpunk skin SKU missing from catalog"
        );
    }

    #[tokio::test]
    async fn cp04_morning_brief_includes_gamification() {
        let state = init_state_isolated().await;
        let resp = state
            .attendant
            .handle_event(UserEvent::MorningBrief)
            .await
            .expect("morning brief");
        assert!(!matches!(resp, TAResponse::Ack), "brief should not be Ack");

        let chat = response_to_chat(resp, &state.attendant)
            .await
            .expect("chat response");
        assert!(!chat.text.is_empty(), "brief text should not be empty");
        assert!(
            chat.gamification.get("points").is_some(),
            "brief response should include gamification snapshot"
        );
    }

    #[tokio::test]
    async fn cp04_evening_debrief_includes_gamification() {
        let state = init_state_isolated().await;
        let resp = state
            .attendant
            .handle_event(UserEvent::EveningDebrief)
            .await
            .expect("evening debrief");
        let chat = response_to_chat(resp, &state.attendant)
            .await
            .expect("chat response");
        assert!(!chat.text.is_empty());
        assert!(chat.gamification.get("points").is_some());
    }

    #[tokio::test]
    async fn cp04_text_query_persists_to_chat_history() {
        let state = init_state_isolated().await;
        state
            .attendant
            .handle_event(UserEvent::TextQuery {
                text: "CP-04 persistence check".into(),
                context: now_context(),
            })
            .await
            .expect("text query");

        let memories = state
            .attendant
            .memory
            .read()
            .await
            .recall_for_query("User Assistant", 40)
            .await
            .expect("recall memory");
        let messages = parse_chat_history_from_memories(&memories);
        assert!(
            messages
                .iter()
                .any(|m| m.get("text").and_then(|t| t.as_str()) == Some("CP-04 persistence check")),
            "user message should appear in parsed chat history"
        );
    }
}
