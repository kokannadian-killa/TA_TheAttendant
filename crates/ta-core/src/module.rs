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
//! Jeeves and third-party plugin module infrastructure.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use anyhow::{bail, Result};
use async_trait::async_trait;
use serde::{Deserialize, Serialize};

use crate::{TAResponse, UserEvent};

/// A voice phrase that activates a module.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VoiceTrigger {
    pub phrase: String,
    pub description: Option<String>,
}

impl VoiceTrigger {
    pub fn new(phrase: impl Into<String>) -> Self {
        Self {
            phrase: phrase.into(),
            description: None,
        }
    }

    pub fn with_description(mut self, description: impl Into<String>) -> Self {
        self.description = Some(description.into());
        self
    }
}

/// Actions emitted by modules during scheduled ticks or event handling.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModuleAction {
    pub action_type: String,
    pub module_id: String,
    pub payload: serde_json::Value,
}

impl ModuleAction {
    pub fn new(
        module_id: impl Into<String>,
        action_type: impl Into<String>,
        payload: serde_json::Value,
    ) -> Self {
        Self {
            action_type: action_type.into(),
            module_id: module_id.into(),
            payload,
        }
    }
}

/// Plugin interface for T.A. extension modules (e.g. Jeeves addons).
#[async_trait]
pub trait TAModule: Send + Sync {
    fn id(&self) -> &str;
    fn name(&self) -> &str;
    fn is_licensed(&self) -> bool;
    async fn handle_event(&self, event: &UserEvent) -> Result<Option<TAResponse>>;
    async fn daily_tick(&self) -> Result<Vec<ModuleAction>>;
    fn voice_triggers(&self) -> Vec<VoiceTrigger>;
}

/// Summary of a registered module for UI and diagnostics.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModuleInfo {
    pub id: String,
    pub name: String,
    pub licensed: bool,
    pub voice_triggers: Vec<VoiceTrigger>,
}

/// Base Station hardware SKU required before Jeeves Silo can activate.
pub const BASE_STATION_SKU: &str = "HARDWARE-BASESTATION-001";

/// Extra licensed SKUs required to activate a Jeeves module (mirrors store catalog dependencies).
pub fn jeeves_module_dependencies(module_id: &str) -> &'static [&'static str] {
    match module_id {
        "jeeves-silo" => &[BASE_STATION_SKU],
        _ => &[],
    }
}

/// Returns an error message when activation prerequisites are not met.
pub fn jeeves_activation_block_reason(
    module_id: &str,
    licensed_skus: &HashSet<String>,
) -> Option<String> {
    if let Some(sku) = jeeves_sku_for_module(module_id) {
        if !licensed_skus.is_empty() && !licensed_skus.contains(sku) {
            return Some(format!(
                "Module '{module_id}' is not licensed (SKU: {sku})"
            ));
        }
    }
    for dep in jeeves_module_dependencies(module_id) {
        if !licensed_skus.is_empty() && !licensed_skus.contains(*dep) {
            return Some(format!(
                "Module '{module_id}' requires licensed hardware: {dep}"
            ));
        }
    }
    None
}

/// Case-insensitive substring match without allocating a lowercased haystack.
fn contains_ignore_ascii_case(haystack: &str, needle: &str) -> bool {
    if needle.is_empty() {
        return true;
    }
    let needle = needle.as_bytes();
    haystack
        .as_bytes()
        .windows(needle.len())
        .any(|window| window.eq_ignore_ascii_case(needle))
}

/// Map a Jeeves module id to its store SKU (mirrors ta-payment::store_catalog).
pub fn jeeves_sku_for_module(module_id: &str) -> Option<&'static str> {
    match module_id {
        "jeeves-executor" => Some("MODULE-JEEVES-EXECUTOR"),
        "jeeves-focus" => Some("MODULE-JEEVES-FOCUS"),
        "jeeves-silo" => Some("MODULE-JEEVES-SILO"),
        "jeeves-mechanic" => Some("MODULE-JEEVES-MECHANIC"),
        "jeeves-counsel" => Some("MODULE-JEEVES-COUNSEL"),
        "jeeves-hearth" => Some("MODULE-JEEVES-HEARTH"),
        _ => None,
    }
}


/// Canonical catalog entry for Jeeves modules (store + desktop UI).
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub struct JeevesModuleDescriptor {
    pub id: &'static str,
    pub sku: &'static str,
    pub name: &'static str,
    pub icon: &'static str,
}

const JEEVES_MODULE_CATALOG: &[JeevesModuleDescriptor] = &[
    JeevesModuleDescriptor {
        id: "jeeves-executor",
        sku: "MODULE-JEEVES-EXECUTOR",
        name: "Jeeves Executor",
        icon: "📜",
    },
    JeevesModuleDescriptor {
        id: "jeeves-focus",
        sku: "MODULE-JEEVES-FOCUS",
        name: "Jeeves Focus",
        icon: "🎯",
    },
    JeevesModuleDescriptor {
        id: "jeeves-silo",
        sku: "MODULE-JEEVES-SILO",
        name: "Jeeves Silo",
        icon: "🛡️",
    },
    JeevesModuleDescriptor {
        id: "jeeves-mechanic",
        sku: "MODULE-JEEVES-MECHANIC",
        name: "Jeeves Mechanic",
        icon: "🔧",
    },
    JeevesModuleDescriptor {
        id: "jeeves-counsel",
        sku: "MODULE-JEEVES-COUNSEL",
        name: "Jeeves Counsel",
        icon: "⚖️",
    },
    JeevesModuleDescriptor {
        id: "jeeves-hearth",
        sku: "MODULE-JEEVES-HEARTH",
        name: "Jeeves Hearth",
        icon: "🏠",
    },
];

/// All six Jeeves modules with stable ids, SKUs, and display metadata.
pub fn jeeves_module_catalog() -> &'static [JeevesModuleDescriptor] {
    JEEVES_MODULE_CATALOG
}

/// Registry of loaded extension modules, with license gating and event delegation.
#[derive(Default)]
pub struct ModuleRegistry {
    modules: HashMap<String, RegisteredModule>,
    licensed_skus: HashSet<String>,
}

struct RegisteredModule {
    module: Arc<dyn TAModule>,
    /// Pre-lowercased voice trigger phrases (computed once at register).
    triggers_lower: Vec<String>,
}

impl ModuleRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    /// Sync licensed SKUs from the payment layer (call after license DB load).
    pub fn set_licensed_skus(&mut self, skus: impl IntoIterator<Item = impl Into<String>>) {
        self.licensed_skus = skus.into_iter().map(|s| s.into()).collect();
    }

    pub fn is_sku_licensed(&self, sku: &str) -> bool {
        self.licensed_skus.contains(sku)
    }

    fn dependencies_satisfied(&self, module_id: &str) -> bool {
        jeeves_module_dependencies(module_id)
            .iter()
            .all(|dep| self.licensed_skus.contains(*dep))
    }

    fn is_effectively_licensed(&self, module: &dyn TAModule) -> bool {
        if !module.is_licensed() {
            return false;
        }
        let id = module.id();
        if let Some(sku) = jeeves_sku_for_module(id) {
            if !self.licensed_skus.is_empty()
                && (!self.licensed_skus.contains(sku) || !self.dependencies_satisfied(id))
            {
                return false;
            }
        }
        true
    }

    pub fn register(&mut self, module: Arc<dyn TAModule>) {
        let id = module.id().to_string();
        if let Some(sku) = jeeves_sku_for_module(&id) {
            if !self.licensed_skus.is_empty()
                && (!self.licensed_skus.contains(sku) || !self.dependencies_satisfied(&id))
            {
                tracing::debug!("Skipping unlicensed Jeeves module: {id} ({sku})");
                // #region agent log
                crate::debug_log::agent_debug_log(
                    "H2",
                    "module.rs:register",
                    "register_skipped_unlicensed",
                    serde_json::json!({ "module_id": id, "sku": sku }),
                    "pre-fix",
                );
                // #endregion
                return;
            }
        }
        // #region agent log
        crate::debug_log::agent_debug_log(
            "H1",
            "module.rs:register",
            "register_ok",
            serde_json::json!({ "module_id": id, "registry_size_after": self.modules.len() + 1 }),
            "pre-fix",
        );
        // #endregion
        self.modules.insert(
            id,
            RegisteredModule {
                triggers_lower: module
                    .voice_triggers()
                    .into_iter()
                    .map(|t| t.phrase.to_lowercase())
                    .collect(),
                module,
            },
        );
    }

    pub fn unregister(&mut self, module_id: &str) -> bool {
        self.modules.remove(module_id).is_some()
    }

    pub fn get(&self, module_id: &str) -> Option<Arc<dyn TAModule>> {
        self.modules.get(module_id).map(|e| e.module.clone())
    }

    pub fn list(&self) -> Vec<ModuleInfo> {
        self.modules
            .values()
            .map(|entry| ModuleInfo {
                id: entry.module.id().to_string(),
                name: entry.module.name().to_string(),
                licensed: self.is_effectively_licensed(entry.module.as_ref()),
                voice_triggers: entry.module.voice_triggers(),
            })
            .collect()
    }

    pub fn is_empty(&self) -> bool {
        self.modules.is_empty()
    }

    /// Find a licensed module whose voice trigger matches the query text.
    pub fn match_voice_trigger(&self, text: &str) -> Option<Arc<dyn TAModule>> {
        for entry in self.modules.values() {
            if !self.is_effectively_licensed(entry.module.as_ref()) {
                continue;
            }
            for trigger in &entry.triggers_lower {
                if contains_ignore_ascii_case(text, trigger) {
                    return Some(entry.module.clone());
                }
            }
        }
        None
    }

    /// Route a module command to the target module.
    pub async fn handle_module_command(
        &self,
        module_id: &str,
        payload: serde_json::Value,
    ) -> Result<Option<TAResponse>> {
        let module = self
            .get(module_id)
            .ok_or_else(|| anyhow::anyhow!("Unknown module: {}", module_id))?;

        if !self.is_effectively_licensed(module.as_ref()) {
            bail!("Module '{}' is not licensed", module_id);
        }

        let event = UserEvent::ModuleCommand {
            module_id: module_id.to_string(),
            payload,
        };
        module.handle_event(&event).await
    }

    /// Delegate an event to all licensed modules; returns the first non-None response.
    pub async fn delegate_event(&self, event: &UserEvent) -> Result<Option<TAResponse>> {
        for entry in self.modules.values() {
            if !self.is_effectively_licensed(entry.module.as_ref()) {
                continue;
            }
            if let Some(response) = entry.module.handle_event(event).await? {
                return Ok(Some(response));
            }
        }
        Ok(None)
    }

    /// Run `daily_tick` on all licensed modules.
    pub async fn daily_tick_all(&self) -> Result<Vec<ModuleAction>> {
        let mut actions = Vec::new();
        for entry in self.modules.values() {
            if !self.is_effectively_licensed(entry.module.as_ref()) {
                continue;
            }
            actions.extend(entry.module.daily_tick().await?);
        }
        Ok(actions)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use async_trait::async_trait;
    use std::sync::Arc;

    struct StubModule {
        id: &'static str,
    }

    #[async_trait]
    impl TAModule for StubModule {
        fn id(&self) -> &str {
            self.id
        }
        fn name(&self) -> &str {
            "Stub"
        }
        fn is_licensed(&self) -> bool {
            true
        }
        async fn handle_event(&self, _: &UserEvent) -> Result<Option<TAResponse>> {
            Ok(None)
        }
        async fn daily_tick(&self) -> Result<Vec<ModuleAction>> {
            Ok(vec![])
        }
        fn voice_triggers(&self) -> Vec<VoiceTrigger> {
            vec![VoiceTrigger::new("stub trigger")]
        }
    }

    #[test]
    fn jeeves_catalog_lists_all_six_modules() {
        let catalog = jeeves_module_catalog();
        assert_eq!(catalog.len(), 6);
        for entry in catalog {
            assert_eq!(jeeves_sku_for_module(entry.id), Some(entry.sku));
        }
    }

    #[test]
    fn silo_requires_base_station_sku() {
        let deps = jeeves_module_dependencies("jeeves-silo");
        assert_eq!(deps, &[BASE_STATION_SKU]);
    }

    #[test]
    fn silo_blocked_without_base_station_license() {
        let mut registry = ModuleRegistry::new();
        registry.set_licensed_skus(["MODULE-JEEVES-SILO"]);
        registry.register(Arc::new(StubModule { id: "jeeves-silo" }));
        assert!(registry.is_empty());
    }

    #[test]
    fn silo_registers_with_base_station_and_module_sku() {
        let mut registry = ModuleRegistry::new();
        registry.set_licensed_skus(["MODULE-JEEVES-SILO", BASE_STATION_SKU]);
        registry.register(Arc::new(StubModule { id: "jeeves-silo" }));
        assert_eq!(registry.list().len(), 1);
    }

    #[test]
    fn match_voice_trigger_is_case_insensitive() {
        let mut registry = ModuleRegistry::new();
        registry.set_licensed_skus(["MODULE-JEEVES-FOCUS"]);
        registry.register(Arc::new(StubModule { id: "jeeves-focus" }));
        assert!(registry.match_voice_trigger("please STUB TRIGGER now").is_some());
        assert!(registry.match_voice_trigger("no match here").is_none());
    }

    #[test]
    fn activation_block_reason_for_silo_without_hardware() {
        let licensed: HashSet<String> = ["MODULE-JEEVES-SILO"].into_iter().map(String::from).collect();
        let reason = jeeves_activation_block_reason("jeeves-silo", &licensed);
        assert!(reason.is_some());
        assert!(reason.unwrap().contains(BASE_STATION_SKU));
    }
}

