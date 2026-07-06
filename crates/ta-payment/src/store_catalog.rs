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
//! Store Catalog - Local product catalog with pricing
//!
//! All products are defined locally. No server fetch required.
//! Prices are displayed in local currency via platform APIs.

use anyhow::{bail, Result};

use crate::platform_purchase;
use crate::{Product, ProductType, StoreReceipt};

pub fn get_all_products() -> Vec<Product> {
    vec![
        Product {
            sku: "PERSONALITY-SABLE-PRO".to_string(),
            product_type: ProductType::PersonalityPack,
            name: "Sable Pro".to_string(),
            description: "Advanced parental Attendant with financial tracking, tax logging, and estate management features.".to_string(),
            price_usd: 999,
            icon_url: Some("assets/personalities/sable_pro.png".to_string()),
            dependencies: vec![],
            is_consumable: false,
        },
        Product {
            sku: "PERSONALITY-VEX-PRO".to_string(),
            product_type: ProductType::PersonalityPack,
            name: "Vex Pro".to_string(),
            description: "Advanced teen Attendant with enhanced Cover Agent, study mode, and college application tracking.".to_string(),
            price_usd: 999,
            icon_url: Some("assets/personalities/vex_pro.png".to_string()),
            dependencies: vec![],
            is_consumable: false,
        },
        Product {
            sku: "PERSONALITY-SPARK-PRO".to_string(),
            product_type: ProductType::PersonalityPack,
            name: "Spark Pro".to_string(),
            description: "Advanced child Attendant with homework helper, reading coach, and advanced gamification.".to_string(),
            price_usd: 999,
            icon_url: Some("assets/personalities/spark_pro.png".to_string()),
            dependencies: vec![],
            is_consumable: false,
        },
        Product {
            sku: "SKIN-CYBERPUNK-001".to_string(),
            product_type: ProductType::AvatarSkin,
            name: "Neon Cyberpunk".to_string(),
            description: "Holographic cyberpunk outfit with animated neon accents.".to_string(),
            price_usd: 499,
            icon_url: Some("assets/skins/cyberpunk.png".to_string()),
            dependencies: vec![],
            is_consumable: false,
        },
        Product {
            sku: "SKIN-WIZARD-001".to_string(),
            product_type: ProductType::AvatarSkin,
            name: "Arcane Wizard".to_string(),
            description: "Mystical robes with particle effects and spell-casting animations.".to_string(),
            price_usd: 499,
            icon_url: Some("assets/skins/wizard.png".to_string()),
            dependencies: vec![],
            is_consumable: false,
        },
        Product {
            sku: "SKIN-SPACE-001".to_string(),
            product_type: ProductType::AvatarSkin,
            name: "Astronaut Suit".to_string(),
            description: "NASA-inspired spacesuit with zero-gravity idle animation.".to_string(),
            price_usd: 399,
            icon_url: Some("assets/skins/astronaut.png".to_string()),
            dependencies: vec![],
            is_consumable: false,
        },
        Product {
            sku: "SKIN-MILITARY-001".to_string(),
            product_type: ProductType::AvatarSkin,
            name: "Tactical Commander".to_string(),
            description: "Military uniform with tactical headset for the Morning SitRep.".to_string(),
            price_usd: 399,
            icon_url: Some("assets/skins/military.png".to_string()),
            dependencies: vec![],
            is_consumable: false,
        },
        Product {
            sku: "VOICE-BRITISH-001".to_string(),
            product_type: ProductType::VoicePack,
            name: "British Butler".to_string(),
            description: "Refined British accent. 'Very good, sir. Right away, sir.'".to_string(),
            price_usd: 599,
            icon_url: Some("assets/voices/british.png".to_string()),
            dependencies: vec![],
            is_consumable: false,
        },
        Product {
            sku: "VOICE-ROBOT-001".to_string(),
            product_type: ProductType::VoicePack,
            name: "Cybernetic".to_string(),
            description: "Synthesized robotic voice with subtle glitch effects.".to_string(),
            price_usd: 499,
            icon_url: Some("assets/voices/robot.png".to_string()),
            dependencies: vec![],
            is_consumable: false,
        },
        Product {
            sku: "BUNDLE-FAMILY-001".to_string(),
            product_type: ProductType::FamilyBundle,
            name: "Family Complete".to_string(),
            description: "All 4 Pro personalities + 5 skins + 2 voice packs. Save 40%.".to_string(),
            price_usd: 2499,
            icon_url: Some("assets/bundles/family.png".to_string()),
            dependencies: vec![],
            is_consumable: false,
        },
        Product {
            sku: "HARDWARE-BASESTATION-001".to_string(),
            product_type: ProductType::BaseStationHardware,
            name: "T.A. Base Station".to_string(),
            description: "Physical kitchen orb with always-visible avatar, gesture control, and premium speaker.".to_string(),
            price_usd: 7999,
            icon_url: Some("assets/hardware/basestation.png".to_string()),
            dependencies: vec![],
            is_consumable: false,
        },
        Product {
            sku: "MODULE-SMARTHOME-001".to_string(),
            product_type: ProductType::SmartHomeModule,
            name: "Smart Home Integration".to_string(),
            description: "Connect T.A. to Philips Hue, Nest, and local Zigbee devices.".to_string(),
            price_usd: 1499,
            icon_url: Some("assets/modules/smarthome.png".to_string()),
            dependencies: vec![],
            is_consumable: false,
        },
        Product {
            sku: "MODULE-JEEVES-EXECUTOR".to_string(),
            product_type: ProductType::JeevesModule,
            name: "Jeeves Executor".to_string(),
            description: "Digital estate planning, dead man's switch, and crypto inheritance.".to_string(),
            price_usd: 2999,
            icon_url: Some("assets/modules/jeeves-executor.png".to_string()),
            dependencies: vec![],
            is_consumable: false,
        },
        Product {
            sku: "MODULE-JEEVES-FOCUS".to_string(),
            product_type: ProductType::JeevesModule,
            name: "Jeeves Focus".to_string(),
            description: "Cognitive OS layer — distraction blocking, flow detection, and recovery.".to_string(),
            price_usd: 1999,
            icon_url: Some("assets/modules/jeeves-focus.png".to_string()),
            dependencies: vec![],
            is_consumable: false,
        },
        Product {
            sku: "MODULE-JEEVES-SILO".to_string(),
            product_type: ProductType::JeevesModule,
            name: "Jeeves Silo".to_string(),
            description: "Air-gapped P2P workspace with encrypted mesh and guest rooms.".to_string(),
            price_usd: 2499,
            icon_url: Some("assets/modules/jeeves-silo.png".to_string()),
            dependencies: vec!["HARDWARE-BASESTATION-001".to_string()],
            is_consumable: false,
        },
        Product {
            sku: "MODULE-JEEVES-MECHANIC".to_string(),
            product_type: ProductType::JeevesModule,
            name: "Jeeves Mechanic".to_string(),
            description: "Tradesman voice assistant — torque specs, OBD2, parts lookup.".to_string(),
            price_usd: 2499,
            icon_url: Some("assets/modules/jeeves-mechanic.png".to_string()),
            dependencies: vec![],
            is_consumable: false,
        },
        Product {
            sku: "MODULE-JEEVES-COUNSEL".to_string(),
            product_type: ProductType::JeevesModule,
            name: "Jeeves Counsel".to_string(),
            description: "Contract review, risk analysis, and plain-English clause summaries.".to_string(),
            price_usd: 2499,
            icon_url: Some("assets/modules/jeeves-counsel.png".to_string()),
            dependencies: vec![],
            is_consumable: false,
        },
        Product {
            sku: "MODULE-JEEVES-HEARTH".to_string(),
            product_type: ProductType::JeevesModule,
            name: "Jeeves Hearth".to_string(),
            description: "Family time capsule — interviews, photo albums, and life story export.".to_string(),
            price_usd: 1999,
            icon_url: Some("assets/modules/jeeves-hearth.png".to_string()),
            dependencies: vec![],
            is_consumable: false,
        },
    ]
}

/// Required SKUs before a product can be licensed (e.g. Silo → Base Station).
pub fn dependencies_for_sku(sku: &str) -> Vec<String> {
    get_all_products()
        .into_iter()
        .find(|p| p.sku == sku)
        .map(|p| p.dependencies)
        .unwrap_or_default()
}

/// All SKUs required to unlock a Jeeves module (module SKU + catalog dependencies).
pub fn required_skus_for_jeeves_module(module_id: &str) -> Vec<String> {
    sku_from_module_id(module_id)
        .map(|sku| {
            let mut required = vec![sku.to_string()];
            required.extend(dependencies_for_sku(sku));
            required
        })
        .unwrap_or_default()
}

/// Map a store SKU to its Jeeves module id (e.g. `jeeves-executor`).
pub fn module_id_from_sku(sku: &str) -> Option<&'static str> {
    match sku {
        "MODULE-JEEVES-EXECUTOR" => Some("jeeves-executor"),
        "MODULE-JEEVES-FOCUS" => Some("jeeves-focus"),
        "MODULE-JEEVES-SILO" => Some("jeeves-silo"),
        "MODULE-JEEVES-MECHANIC" => Some("jeeves-mechanic"),
        "MODULE-JEEVES-COUNSEL" => Some("jeeves-counsel"),
        "MODULE-JEEVES-HEARTH" => Some("jeeves-hearth"),
        _ => None,
    }
}

/// Map a Jeeves module id back to its store SKU.
pub fn sku_from_module_id(module_id: &str) -> Option<&'static str> {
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

/// All Jeeves module SKUs in the store catalog.
pub fn jeeves_module_skus() -> &'static [&'static str] {
    &[
        "MODULE-JEEVES-FOCUS",
        "MODULE-JEEVES-EXECUTOR",
        "MODULE-JEEVES-SILO",
        "MODULE-JEEVES-MECHANIC",
        "MODULE-JEEVES-COUNSEL",
        "MODULE-JEEVES-HEARTH",
    ]
}

pub async fn initiate_purchase(sku: &str) -> Result<StoreReceipt> {
    if get_all_products().iter().all(|p| p.sku != sku) {
        bail!("unknown SKU: {sku}");
    }

    platform_purchase::initiate_platform_purchase(sku).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn silo_sku_lists_base_station_dependency() {
        let deps = dependencies_for_sku("MODULE-JEEVES-SILO");
        assert!(deps.contains(&"HARDWARE-BASESTATION-001".to_string()));
        let required = required_skus_for_jeeves_module("jeeves-silo");
        assert!(required.contains(&"MODULE-JEEVES-SILO".to_string()));
        assert!(required.contains(&"HARDWARE-BASESTATION-001".to_string()));
    }

    #[tokio::test]
    async fn dev_purchase_produces_valid_receipt() {
        let _guard = crate::test_env::lock();
        std::env::set_var("TA_DEV_PURCHASES", "1");
        let receipt = initiate_purchase("SKIN-CYBERPUNK-001").await.unwrap();
        assert_eq!(receipt.sku, "SKIN-CYBERPUNK-001");
        std::env::remove_var("TA_DEV_PURCHASES");
    }
}
