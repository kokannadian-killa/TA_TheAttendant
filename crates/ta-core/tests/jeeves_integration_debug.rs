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
//! Reproduces Jeeves voice routing without Tauri (debug session 4e7b16).

use std::path::PathBuf;
use std::sync::Arc;

use async_trait::async_trait;
use ta_core::{
    debug_log, Attendant, Context, DeviceType, FamilyRole, Identity, MockLlmBackend, TAModule,
    TAResponse, UserEvent, VoiceTrigger,
};

struct MockFocusModule;

#[async_trait]
impl TAModule for MockFocusModule {
    fn id(&self) -> &str {
        "jeeves-focus"
    }
    fn name(&self) -> &str {
        "Mock Focus"
    }
    fn is_licensed(&self) -> bool {
        true
    }
    async fn handle_event(&self, event: &UserEvent) -> anyhow::Result<Option<TAResponse>> {
        if let UserEvent::TextQuery { .. } = event {
            return Ok(Some(TAResponse::Brief {
                text: "MOCK_FOCUS_ACTIVATED".into(),
            }));
        }
        Ok(None)
    }
    async fn daily_tick(&self) -> anyhow::Result<Vec<ta_core::ModuleAction>> {
        Ok(vec![])
    }
    fn voice_triggers(&self) -> Vec<VoiceTrigger> {
        vec![VoiceTrigger::new("Jeeves, focus mode")]
    }
}

async fn make_attendant() -> Attendant {
    let tmp = std::env::temp_dir().join(format!("ta-debug-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&tmp).unwrap();
    let identity = Identity {
        id: "debug".into(),
        name: "Tester".into(),
        attendant_name: "Sable".into(),
        role: FamilyRole::Parent,
        estate_id: "estate-debug".into(),
        avatar_skin: "default".into(),
    };
    Attendant::new(identity, PathBuf::from(&tmp))
        .await
        .unwrap()
        .with_llm_backend(Arc::new(MockLlmBackend::new("Sable")))
}

#[tokio::test]
async fn debug_jeeves_empty_registry_falls_back_to_llm() {
    let attendant = make_attendant().await;
    debug_log::agent_debug_log(
        "H1",
        "jeeves_integration_debug.rs:empty_registry",
        "test_start",
        serde_json::json!({
            "registry_empty": attendant.modules.read().await.is_empty(),
            "licensed_skus_set": false,
        }),
        "pre-fix",
    );

    let ctx = Context {
        device_type: DeviceType::Desktop,
        location: None,
        time_of_day: chrono::Local::now().time(),
        is_parent_nearby: true,
    };

    let resp = attendant
        .handle_event(UserEvent::TextQuery {
            text: "Jeeves, focus mode".into(),
            context: ctx,
        })
        .await
        .unwrap();

    let brief = match resp {
        TAResponse::Brief { text } => text,
        other => format!("unexpected_response:{other:?}"),
    };

    debug_log::agent_debug_log(
        "H3",
        "jeeves_integration_debug.rs:empty_registry",
        "test_result",
        serde_json::json!({
            "response_preview": brief.chars().take(120).collect::<String>(),
            "used_mock_focus": brief.contains("MOCK_FOCUS"),
        }),
        "pre-fix",
    );

    assert!(
        !brief.contains("MOCK_FOCUS"),
        "empty registry should not route to module"
    );
}

#[tokio::test]
async fn debug_jeeves_registered_module_handles_voice() {
    let attendant = make_attendant().await;
    attendant
        .modules
        .write()
        .await
        .set_licensed_skus(["MODULE-JEEVES-FOCUS"]);
    attendant
        .modules
        .write()
        .await
        .register(Arc::new(MockFocusModule));

    debug_log::agent_debug_log(
        "H2",
        "jeeves_integration_debug.rs:registered",
        "test_start",
        serde_json::json!({
            "registry_empty": attendant.modules.read().await.is_empty(),
        }),
        "pre-fix",
    );

    let ctx = Context {
        device_type: DeviceType::Desktop,
        location: None,
        time_of_day: chrono::Local::now().time(),
        is_parent_nearby: true,
    };

    let resp = attendant
        .handle_event(UserEvent::TextQuery {
            text: "Jeeves, focus mode".into(),
            context: ctx,
        })
        .await
        .unwrap();

    let brief = match resp {
        TAResponse::Brief { text } => text,
        other => panic!("unexpected: {other:?}"),
    };

    debug_log::agent_debug_log(
        "H5",
        "jeeves_integration_debug.rs:registered",
        "test_result",
        serde_json::json!({ "response": brief }),
        "pre-fix",
    );

    assert_eq!(brief, "MOCK_FOCUS_ACTIVATED");
}
