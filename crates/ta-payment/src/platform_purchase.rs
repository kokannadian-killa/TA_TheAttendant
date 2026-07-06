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
//! Platform purchase interfaces — StoreKit, Google Play Billing, Stripe Elements.
//!
//! Gate 1 stubs return structured errors on native targets and a signed dev receipt
//! on desktop/dev builds for integration testing.

use anyhow::{bail, Result};
use base64::Engine;

use crate::receipt_validator;
use crate::{StoreReceipt, StoreType};

/// Apple StoreKit 2 purchase flow (iOS / macOS).
#[cfg(any(target_os = "ios", target_os = "macos"))]
pub async fn purchase_storekit(sku: &str) -> Result<StoreReceipt> {
    let _ = sku;
    bail!(
        "StoreKit purchase not linked — wire Capacitor/StoreKit bridge in Gate 5 (sku={sku})"
    )
}

#[cfg(not(any(target_os = "ios", target_os = "macos")))]
pub async fn purchase_storekit(sku: &str) -> Result<StoreReceipt> {
    let _ = sku;
    bail!("StoreKit unavailable on this platform")
}

/// Google Play Billing Library purchase flow (Android).
#[cfg(target_os = "android")]
pub async fn purchase_google_play(sku: &str) -> Result<StoreReceipt> {
    let _ = sku;
    bail!(
        "Google Play Billing not linked — wire Capacitor Billing bridge in Gate 5 (sku={sku})"
    )
}

#[cfg(not(target_os = "android"))]
pub async fn purchase_google_play(sku: &str) -> Result<StoreReceipt> {
    let _ = sku;
    bail!("Google Play Billing unavailable on this platform")
}

/// Stripe Elements / Checkout for desktop direct download.
pub async fn purchase_stripe_elements(sku: &str) -> Result<StoreReceipt> {
    let _ = sku;
    bail!(
        "Stripe Elements not linked — embed Tauri webview checkout in Gate 5 (sku={sku})"
    )
}

/// Platform purchase backend id for UI routing (StorePanel / SecurityPanel).
pub fn platform_purchase_backend() -> &'static str {
    #[cfg(target_os = "android")]
    {
        return "google_play";
    }
    #[cfg(any(target_os = "ios", target_os = "macos"))]
    {
        return "storekit";
    }
    #[cfg(all(
        not(target_os = "android"),
        not(any(target_os = "ios", target_os = "macos"))
    ))]
    {
        "stripe_elements"
    }
}

/// Returns true when native billing SDK should be invoked (production path).
pub fn native_purchase_available() -> bool {
    std::env::var("TA_DEV_PURCHASES").ok().as_deref() != Some("1")
        && std::env::var("TA_PLATFORM_PURCHASE_MOCK").ok().as_deref() != Some("1")
}

/// Route purchase to the correct platform backend.
pub async fn initiate_platform_purchase(sku: &str) -> Result<StoreReceipt> {
    // Test hook: simulate native receipt without SDK (CI / integration tests).
    if std::env::var("TA_PLATFORM_PURCHASE_MOCK").ok().as_deref() == Some("1") {
        return Ok(stub_receipt(sku));
    }

    #[cfg(target_os = "android")]
    {
        return purchase_google_play(sku).await;
    }

    #[cfg(any(target_os = "ios", target_os = "macos"))]
    {
        return purchase_storekit(sku).await;
    }

    #[cfg(all(not(target_os = "android"), not(any(target_os = "ios", target_os = "macos"))))]
    {
        // Desktop Linux/Windows: prefer Stripe; fall back to dev-signed direct receipt.
        if std::env::var("TA_DEV_PURCHASES").ok().as_deref() == Some("1") {
            return purchase_dev_direct(sku).await;
        }
        purchase_stripe_elements(sku).await
    }
}

/// Dev-only direct download receipt signed with embedded vendor dev key.
pub async fn purchase_dev_direct(sku: &str) -> Result<StoreReceipt> {
    let tx = format!("dev-{}", uuid::Uuid::new_v4());
    receipt_validator::build_dev_receipt(sku, &tx)
}

/// User-facing message for purchase UI when native billing is not linked.
///
/// When `TA_DEV_PURCHASES=1`, returns a dev-mode hint. Otherwise returns a
/// platform-specific stub string for Gate 5 SDK wiring.
pub fn platform_purchase_message(sku: &str) -> String {
    if std::env::var("TA_DEV_PURCHASES").ok().as_deref() == Some("1") {
        return format!(
            "Dev purchase mode: {sku} will redeem a signed local receipt (TA_DEV_PURCHASES=1)."
        );
    }

    #[cfg(target_os = "android")]
    {
        return format!(
            "Google Play purchase for {sku} is not available yet. Billing Library integration ships in Gate 5."
        );
    }

    #[cfg(any(target_os = "ios", target_os = "macos"))]
    {
        return format!(
            "App Store purchase for {sku} is not available yet. StoreKit integration ships in Gate 5."
        );
    }

    #[cfg(all(
        not(target_os = "android"),
        not(any(target_os = "ios", target_os = "macos"))
    ))]
    {
        format!(
            "Desktop checkout for {sku} is not available yet. Stripe Elements integration ships in Gate 5."
        )
    }
}

/// Placeholder receipt for UI wiring before platform SDKs are linked.
pub fn stub_receipt(sku: &str) -> StoreReceipt {
    StoreReceipt {
        store_type: StoreType::DirectDownload,
        transaction_id: format!("stub-{}", uuid::Uuid::new_v4()),
        sku: sku.to_string(),
        purchase_date: chrono::Utc::now(),
        receipt_data: "stub".into(),
        signature: base64::engine::general_purpose::STANDARD.encode([0u8; 64]),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn platform_message_dev_mode() {
        let _guard = crate::test_env::lock();
        std::env::set_var("TA_DEV_PURCHASES", "1");
        let msg = platform_purchase_message("SKIN-CYBERPUNK-001");
        assert!(msg.contains("Dev purchase mode"));
        assert!(msg.contains("SKIN-CYBERPUNK-001"));
        std::env::remove_var("TA_DEV_PURCHASES");
    }

    #[test]
    fn platform_message_prod_stub() {
        let _guard = crate::test_env::lock();
        std::env::remove_var("TA_DEV_PURCHASES");
        let msg = platform_purchase_message("MODULE-JEEVES-FOCUS");
        assert!(msg.contains("MODULE-JEEVES-FOCUS"));
        assert!(!msg.contains("TA_DEV_PURCHASES"));
        #[cfg(all(
            not(target_os = "android"),
            not(any(target_os = "ios", target_os = "macos"))
        ))]
        assert!(msg.contains("Gate 5"));
    }

    #[test]
    fn platform_backend_id_is_non_empty() {
        assert!(!platform_purchase_backend().is_empty());
    }

    #[tokio::test]
    async fn mock_purchase_returns_stub_receipt() {
        let _guard = crate::test_env::lock();
        std::env::set_var("TA_PLATFORM_PURCHASE_MOCK", "1");
        let receipt = initiate_platform_purchase("SKIN-CYBERPUNK-001").await.unwrap();
        assert_eq!(receipt.sku, "SKIN-CYBERPUNK-001");
        assert!(receipt.transaction_id.starts_with("stub-"));
        std::env::remove_var("TA_PLATFORM_PURCHASE_MOCK");
    }
}
