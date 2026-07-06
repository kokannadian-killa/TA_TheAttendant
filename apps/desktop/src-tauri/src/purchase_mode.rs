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
//! Purchase mode detection and platform stub messages for the Store UI.

use serde::Serialize;

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct PurchaseMode {
    pub dev_purchases: bool,
    pub platform: String,
}

/// True when `TA_DEV_PURCHASES=1` (signed dev receipts on desktop).
pub fn dev_purchases_enabled() -> bool {
    std::env::var("TA_DEV_PURCHASES").ok().as_deref() == Some("1")
}

/// Runtime platform id for the Store / Security panels.
pub fn current_platform() -> &'static str {
    #[cfg(target_os = "linux")]
    {
        return "linux";
    }
    #[cfg(target_os = "windows")]
    {
        return "windows";
    }
    #[cfg(target_os = "macos")]
    {
        return "macos";
    }
    #[cfg(target_os = "android")]
    {
        return "android";
    }
    #[cfg(target_os = "ios")]
    {
        return "ios";
    }
    #[cfg(not(any(
        target_os = "linux",
        target_os = "windows",
        target_os = "macos",
        target_os = "android",
        target_os = "ios"
    )))]
    {
        "unknown"
    }
}

pub fn get_purchase_mode() -> PurchaseMode {
    PurchaseMode {
        dev_purchases: dev_purchases_enabled(),
        platform: current_platform().to_string(),
    }
}

/// User-facing message when platform purchase SDKs are not yet linked (Gate 5).
/// Mirrors `ta_payment::platform_purchase` routing without invoking async purchase flows.
pub fn platform_purchase_stub_message(sku: &str) -> String {
    if dev_purchases_enabled() {
        return format!(
            "Dev purchases are enabled. Use Purchase to redeem {sku} with a signed dev receipt."
        );
    }

    #[cfg(target_os = "android")]
    {
        return format!(
            "Google Play Billing is not linked yet. Purchases will open in the Play Store in a future update (SKU: {sku})."
        );
    }

    #[cfg(any(target_os = "ios", target_os = "macos"))]
    {
        #[cfg(target_os = "macos")]
        let store = "App Store / StoreKit";
        #[cfg(target_os = "ios")]
        let store = "App Store";
        return format!(
            "{store} checkout is not linked yet. Purchases will use native in-app billing in a future update (SKU: {sku})."
        );
    }

    #[cfg(all(
        not(target_os = "android"),
        not(any(target_os = "ios", target_os = "macos"))
    ))]
    {
        return format!(
            "Stripe checkout is not linked yet. Desktop purchases will use Stripe Elements in a future update (SKU: {sku})."
        );
    }
}

/// Normalize a raw purchase error into a friendlier Store message when possible.
pub fn friendly_purchase_error(raw: &str, sku: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return platform_purchase_stub_message(sku);
    }

    if trimmed.contains("not linked")
        || trimmed.contains("unavailable on this platform")
        || trimmed.contains("unknown SKU")
    {
        return platform_purchase_stub_message(sku);
    }

    trimmed.to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn purchase_mode_includes_platform() {
        let mode = get_purchase_mode();
        assert!(!mode.platform.is_empty());
    }

    #[test]
    fn dev_purchases_respects_env() {
        let prior = std::env::var("TA_DEV_PURCHASES").ok();
        std::env::set_var("TA_DEV_PURCHASES", "1");
        assert!(dev_purchases_enabled());
        assert!(get_purchase_mode().dev_purchases);

        std::env::remove_var("TA_DEV_PURCHASES");
        assert!(!dev_purchases_enabled());

        if let Some(v) = prior {
            std::env::set_var("TA_DEV_PURCHASES", v);
        }
    }

    #[test]
    fn stub_message_mentions_sku() {
        let sku = "SKIN-CYBERPUNK-001";
        let msg = platform_purchase_stub_message(sku);
        assert!(msg.contains(sku));
    }

    #[test]
    fn friendly_error_maps_stub_phrases() {
        let sku = "MODULE-JEEVES-FOCUS";
        let friendly = friendly_purchase_error(
            "Stripe Elements not linked — embed Tauri webview checkout in Gate 5",
            sku,
        );
        assert!(friendly.contains(sku));
        assert!(!friendly.contains("Gate 5"));
    }
}
