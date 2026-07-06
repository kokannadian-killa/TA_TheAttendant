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
//! Feature-level license gates mapped to store catalog SKUs.

use anyhow::Result;

use crate::store_catalog;
use crate::SecureLicenseManager;

/// Licensed product families exposed to apps and Jeeves module registry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LicenseFeature {
    PersonalityPack { sku: String },
    VoicePack { sku: String },
    SmartHomeModule,
    JeevesModule { module_id: String },
}

impl LicenseFeature {
    /// Resolve the store SKU(s) that unlock this feature.
    pub fn required_skus(&self) -> Vec<String> {
        match self {
            LicenseFeature::PersonalityPack { sku } => vec![sku.clone()],
            LicenseFeature::VoicePack { sku } => vec![sku.clone()],
            LicenseFeature::SmartHomeModule => vec!["MODULE-SMARTHOME-001".to_string()],
            LicenseFeature::JeevesModule { module_id } => {
                store_catalog::required_skus_for_jeeves_module(module_id)
            }
        }
    }
}

/// Returns true when every SKU required by `feature` is licensed on this device.
pub async fn is_feature_licensed(
    manager: &SecureLicenseManager,
    feature: &LicenseFeature,
) -> Result<bool> {
    let skus = feature.required_skus();
    if skus.is_empty() {
        return Ok(false);
    }

    for sku in skus {
        if !manager.is_licensed(&sku).await? {
            return Ok(false);
        }
    }

    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::receipt_validator::build_dev_receipt;
    use tempfile::tempdir;

    #[tokio::test]
    async fn personality_pack_gate_requires_sku_license() {
        let dir = tempdir().unwrap();
        let manager = SecureLicenseManager::init(dir.path().to_path_buf())
            .await
            .unwrap();

        let feature = LicenseFeature::PersonalityPack {
            sku: "PERSONALITY-SABLE-PRO".to_string(),
        };
        assert!(!is_feature_licensed(&manager, &feature).await.unwrap());

        let receipt = build_dev_receipt("PERSONALITY-SABLE-PRO", "tx-sable-gate").unwrap();
        manager.redeem_receipt(receipt).await.unwrap();
        assert!(is_feature_licensed(&manager, &feature).await.unwrap());
    }

    #[tokio::test]
    async fn voice_pack_gate_requires_sku_license() {
        let dir = tempdir().unwrap();
        let manager = SecureLicenseManager::init(dir.path().to_path_buf())
            .await
            .unwrap();

        let feature = LicenseFeature::VoicePack {
            sku: "VOICE-BRITISH-001".to_string(),
        };
        assert!(!is_feature_licensed(&manager, &feature).await.unwrap());

        let receipt = build_dev_receipt("VOICE-BRITISH-001", "tx-voice-gate").unwrap();
        manager.redeem_receipt(receipt).await.unwrap();
        assert!(is_feature_licensed(&manager, &feature).await.unwrap());
    }

    #[tokio::test]
    async fn smart_home_gate_requires_module_sku() {
        let dir = tempdir().unwrap();
        let manager = SecureLicenseManager::init(dir.path().to_path_buf())
            .await
            .unwrap();

        let feature = LicenseFeature::SmartHomeModule;
        assert!(!is_feature_licensed(&manager, &feature).await.unwrap());

        let receipt = build_dev_receipt("MODULE-SMARTHOME-001", "tx-smarthome-gate").unwrap();
        manager.redeem_receipt(receipt).await.unwrap();
        assert!(is_feature_licensed(&manager, &feature).await.unwrap());
    }

    #[tokio::test]
    async fn jeeves_silo_requires_base_station_hardware() {
        let dir = tempdir().unwrap();
        let manager = SecureLicenseManager::init(dir.path().to_path_buf())
            .await
            .unwrap();

        let feature = LicenseFeature::JeevesModule {
            module_id: "jeeves-silo".to_string(),
        };
        assert!(!is_feature_licensed(&manager, &feature).await.unwrap());

        let silo_receipt = build_dev_receipt("MODULE-JEEVES-SILO", "tx-silo-only").unwrap();
        manager.redeem_receipt(silo_receipt).await.unwrap();
        assert!(!is_feature_licensed(&manager, &feature).await.unwrap());

        let base_receipt =
            build_dev_receipt("HARDWARE-BASESTATION-001", "tx-base-station").unwrap();
        manager.redeem_receipt(base_receipt).await.unwrap();
        assert!(is_feature_licensed(&manager, &feature).await.unwrap());
    }

    #[tokio::test]
    async fn jeeves_module_gate_maps_module_id_to_sku() {
        let dir = tempdir().unwrap();
        let manager = SecureLicenseManager::init(dir.path().to_path_buf())
            .await
            .unwrap();

        let feature = LicenseFeature::JeevesModule {
            module_id: "jeeves-executor".to_string(),
        };
        assert!(!is_feature_licensed(&manager, &feature).await.unwrap());

        let receipt = build_dev_receipt("MODULE-JEEVES-EXECUTOR", "tx-jeeves-gate").unwrap();
        manager.redeem_receipt(receipt).await.unwrap();
        assert!(is_feature_licensed(&manager, &feature).await.unwrap());
    }

    #[tokio::test]
    async fn unknown_jeeves_module_id_is_not_licensed() {
        let dir = tempdir().unwrap();
        let manager = SecureLicenseManager::init(dir.path().to_path_buf())
            .await
            .unwrap();

        let feature = LicenseFeature::JeevesModule {
            module_id: "jeeves-unknown".to_string(),
        };
        assert!(!is_feature_licensed(&manager, &feature).await.unwrap());
    }
}
