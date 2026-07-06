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
//! Feature license checks shared across personality, voice, and smart home.

use std::collections::HashSet;

/// SKU for the licensed Smart Home integration module.
pub const SMART_HOME_SKU: &str = "MODULE-SMARTHOME-001";

/// Returns true when `sku` is present in the licensed set (or dev bypass is on).
pub fn is_sku_licensed(licensed: &HashSet<String>, sku: &str) -> bool {
    if std::env::var("TA_DEV_PURCHASES").ok().as_deref() == Some("1") {
        return true;
    }
    licensed.contains(sku)
}

/// Premium personality pack SKU for an attendant (e.g. Spark → PERSONALITY-SPARK-PRO).
pub fn personality_pack_sku(attendant_name: &str) -> String {
    format!(
        "PERSONALITY-{}-PRO",
        attendant_name.to_ascii_uppercase()
    )
}

/// Premium voice pack SKU for an attendant (e.g. Spark → VOICE-SPARK-PREMIUM).
pub fn voice_pack_sku(attendant_name: &str) -> String {
    format!(
        "VOICE-{}-PREMIUM",
        attendant_name.to_ascii_uppercase()
    )
}
