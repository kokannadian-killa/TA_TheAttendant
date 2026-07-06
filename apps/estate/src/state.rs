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
//! Shared Estate hub state — attendants, mesh, LLM pool.

use crate::config::{load_family_members, FamilyMemberConfig};
use anyhow::{anyhow, Result};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use ta_core::{spawn_mesh_core_bridge, Attendant, FamilyRole, Identity, LlmBackend};
use crate::mesh_hub::EstateMeshHub;
use tokio::sync::RwLock;

pub struct EstateState {
    pub estate_id: String,
    pub data_dir: PathBuf,
    pub mesh: Arc<EstateMeshHub>,
    pub faraday_test: bool,
    pub llm: Arc<dyn LlmBackend>,
    uses_real_inference: bool,
    family_members: Vec<FamilyMemberConfig>,
    attendants: RwLock<HashMap<String, Arc<Attendant>>>,
}

impl EstateState {
    pub async fn new(
        estate_id: String,
        data_dir: PathBuf,
        mesh: Arc<EstateMeshHub>,
        faraday_test: bool,
        llm: Arc<dyn LlmBackend>,
        uses_real_inference: bool,
    ) -> Result<Arc<Self>> {
        let family_members = load_family_members(&data_dir)?;
        let state = Arc::new(Self {
            estate_id,
            data_dir,
            mesh,
            faraday_test,
            llm,
            uses_real_inference,
            family_members,
            attendants: RwLock::new(HashMap::new()),
        });
        state.spawn_configured_family().await?;
        state.spawn_mesh_bridge().await;
        Ok(state)
    }

    async fn spawn_mesh_bridge(self: &Arc<Self>) {
        let Some(mesh) = self.mesh.as_household_mesh() else {
            return;
        };
        if let Some(attendant) = self.parent_attendant().await {
            spawn_mesh_core_bridge(mesh, attendant);
        } else {
            tracing::warn!("mesh bridge: no parent attendant spawned");
        }
    }

    async fn parent_attendant(&self) -> Option<Arc<Attendant>> {
        let guard = self.attendants.read().await;
        guard
            .values()
            .find(|a| a.identity.role == FamilyRole::Parent)
            .cloned()
            .or_else(|| guard.values().next().cloned())
    }

    pub fn configured_family(&self) -> &[FamilyMemberConfig] {
        &self.family_members
    }

    pub fn uses_real_inference(&self) -> bool {
        self.uses_real_inference
    }

    async fn spawn_configured_family(&self) -> Result<()> {
        for member in self.family_members.clone() {
            self.spawn_member(&member).await?;
        }
        Ok(())
    }

    pub async fn spawn_member(&self, member: &FamilyMemberConfig) -> Result<Arc<Attendant>> {
        self.get_or_spawn(
            &member.id,
            &member.name,
            &member.attendant,
            member.family_role(),
            &member.avatar_skin,
        )
        .await
    }

    pub fn resolve_member(&self, user_id: &str) -> Result<&FamilyMemberConfig> {
        if user_id == "default" {
            return self
                .family_members
                .first()
                .ok_or_else(|| anyhow!("no family members configured"));
        }
        self.family_members
            .iter()
            .find(|m| m.id == user_id)
            .ok_or_else(|| anyhow!("unknown user_id: {user_id}"))
    }

    pub async fn attendant_for_user(&self, user_id: &str) -> Result<Arc<Attendant>> {
        let member = self.resolve_member(user_id)?.clone();
        self.spawn_member(&member).await
    }

    pub async fn get_or_spawn(
        &self,
        user_id: &str,
        name: &str,
        attendant_name: &str,
        role: FamilyRole,
        avatar_skin: &str,
    ) -> Result<Arc<Attendant>> {
        {
            let guard = self.attendants.read().await;
            if let Some(a) = guard.get(user_id) {
                return Ok(a.clone());
            }
        }

        let device_dir = self.data_dir.join("devices").join(user_id);
        tokio::fs::create_dir_all(&device_dir).await?;

        let identity = Identity {
            id: user_id.to_string(),
            name: name.to_string(),
            attendant_name: attendant_name.to_string(),
            role,
            estate_id: self.estate_id.clone(),
            avatar_skin: avatar_skin.to_string(),
        };

        let mesh_backend = self.mesh.as_mesh_backend();
        let attendant = Arc::new(
            Attendant::new(identity, device_dir)
                .await?
                .with_llm_backend(self.llm.clone())
                .with_mesh_backend(mesh_backend),
        );

        self.attendants
            .write()
            .await
            .insert(user_id.to_string(), attendant.clone());
        Ok(attendant)
    }

    pub async fn list_attendants(&self) -> Vec<serde_json::Value> {
        self.family_members
            .iter()
            .map(|member| {
                let spawned = self
                    .attendants
                    .try_read()
                    .ok()
                    .and_then(|guard| guard.get(&member.id).cloned());
                serde_json::json!({
                    "user_id": member.id,
                    "name": member.name,
                    "attendant_name": member.attendant,
                    "role": format!("{:?}", member.family_role()),
                    "avatar_skin": member.avatar_skin,
                    "spawned": spawned.is_some(),
                })
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ta_core::MockLlmBackend;

    fn test_data_dir() -> PathBuf {
        tempfile::tempdir().unwrap().keep()
    }

    #[tokio::test]
    async fn spawns_all_default_family_members() {
        let data_dir = test_data_dir();
        let mesh = crate::mesh_hub::EstateMeshHub::init("estate-test".into(), false)
            .await
            .unwrap();
        let llm: Arc<dyn LlmBackend> = Arc::new(MockLlmBackend::new("Sable"));

        let hub = EstateState::new(
            "estate-test".into(),
            data_dir.clone(),
            mesh,
            false,
            llm,
            false,
        )
        .await
        .unwrap();

        let list = hub.list_attendants().await;
        assert_eq!(list.len(), 4);
        assert_eq!(list[0]["attendant_name"], "Sable");
        assert_eq!(list[1]["attendant_name"], "Spark");
        assert_eq!(list[2]["attendant_name"], "Vex");
        assert_eq!(list[3]["attendant_name"], "Griff");
        assert!(list.iter().all(|entry| entry["spawned"] == true));

        let spark = hub.attendant_for_user("spark").await.unwrap();
        assert_eq!(spark.identity.attendant_name, "Spark");
        assert_eq!(spark.identity.role, FamilyRole::Child);
    }

    #[tokio::test]
    async fn resolve_member_maps_legacy_default_to_first() {
        let data_dir = test_data_dir();
        let mesh = crate::mesh_hub::EstateMeshHub::init("estate-test".into(), false)
            .await
            .unwrap();
        let llm: Arc<dyn LlmBackend> = Arc::new(MockLlmBackend::new("Sable"));
        let hub = EstateState::new("estate-test".into(), data_dir, mesh, false, llm, false)
            .await
            .unwrap();

        let member = hub.resolve_member("default").unwrap();
        assert_eq!(member.attendant, "Sable");
    }
}
