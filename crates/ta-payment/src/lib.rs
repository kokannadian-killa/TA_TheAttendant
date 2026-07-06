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
//! T.A. Payment System - Secure, Zero-Server Licensing
//! 
//! Architecture: Hardware-bound + Cryptographically Signed + Local-only
//! 
//! NO server validation. NO cloud callbacks. NO subscription processing.
//! 
//! How it works:
//! 1. User purchases a digital good (skin, voice, personality) via app store
//! 2. App store delivers a signed receipt (Apple/Google/AppImage) 
//! 3. T.A. validates the receipt cryptographically using embedded public keys
//! 4. License is bound to hardware fingerprint (CPU serial + mobo + disk UUID)
//! 5. License stored in SQLCipher with AES-256 encryption
//! 6. Offline forever - no phoning home to validate
//! 
//! Security layers:
//! - Layer 1: Receipt signature verification (Ed25519)
//! - Layer 2: Hardware fingerprint binding (prevents license sharing)
//! - Layer 3: Encrypted local storage (SQLCipher)
//! - Layer 4: Memory-only key derivation (keys never written to disk plaintext)
//! - Layer 5: Anti-tamper checks (detect debuggers, emulators, modified binaries)

use std::path::PathBuf;
use anyhow::Result;
use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use ed25519_dalek::VerifyingKey;

pub mod receipt_validator;
pub mod license_manager;
pub mod hardware_binding;
pub mod store_catalog;
pub mod anti_tamper;
pub mod platform_purchase;
pub mod license_gates;
pub mod tamper_policy;

#[cfg(test)]
pub(crate) mod test_env {
    use std::sync::{Mutex, MutexGuard};

    static ENV_LOCK: Mutex<()> = Mutex::new(());

    /// Serializes env-var mutations across all ta-payment tests.
    pub fn lock() -> MutexGuard<'static, ()> {
        ENV_LOCK.lock().unwrap_or_else(|p| p.into_inner())
    }
}

include!(concat!(env!("OUT_DIR"), "/vendor_key.rs"));

/// Master public key embedded in binary for receipt verification (hex-encoded Ed25519).
pub const VENDOR_PUBLIC_KEY: &str = VENDOR_PUBLIC_KEY_HEX;

/// Types of purchasable goods
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub enum ProductType {
    /// Attendant personality pack (Sable Premium, Vex Pro, etc.)
    PersonalityPack,
    /// Avatar cosmetic skin (Cyberpunk, Wizard, Space Suit)
    AvatarSkin,
    /// Voice model pack (Celebrity impression, regional accent)
    VoicePack,
    /// Estate hardware upgrade (faster inference)
    EstateUpgrade,
    /// Family bundle (4 attendants + estate)
    FamilyBundle,
    /// Base Station physical device
    BaseStationHardware,
    /// Smart home integration module
    SmartHomeModule,
    /// Jeeves extension module (Executor, Focus, Silo, etc.)
    JeevesModule,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Product {
    pub sku: String,                    // e.g., "SKIN-CYBERPUNK-001"
    pub product_type: ProductType,
    pub name: String,
    pub description: String,
    pub price_usd: u32,               // Cents, e.g., 499 = $4.99
    pub icon_url: Option<String>,     // Local asset path
    pub dependencies: Vec<String>,      // Required SKUs (e.g., base game)
    pub is_consumable: bool,          // false = permanent license
}

/// A validated, hardware-bound license
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct License {
    pub sku: String,
    pub product_name: String,
    pub hardware_fingerprint: String,
    pub issued_at: chrono::DateTime<chrono::Utc>,
    pub expires_at: Option<chrono::DateTime<chrono::Utc>>, // None = perpetual
    pub receipt_signature: String,    // Base64-encoded Ed25519 signature
    pub license_signature: String,    // Secondary signature binding to hardware
    pub transaction_id: String,       // Unique per purchase
}

/// Receipt from app store (Apple/Google/AppImage)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StoreReceipt {
    pub store_type: StoreType,
    pub transaction_id: String,
    pub sku: String,
    pub purchase_date: chrono::DateTime<chrono::Utc>,
    pub receipt_data: String,         // Base64-encoded signed blob
    pub signature: String,            // Store's signature
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum StoreType {
    AppleAppStore,
    GooglePlayStore,
    DirectDownload,    // AppImage, .exe, .dmg with embedded license
    EstateBundle,      // Physical device comes pre-licensed
}

/// Hardware fingerprint for license binding
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HardwareFingerprint {
    pub cpu_serial_hash: String,      // Hashed CPU serial
    pub motherboard_hash: String,     // Hashed motherboard ID
    pub disk_uuid_hash: String,       // Hashed boot disk UUID
    pub mac_hash: String,             // Hashed primary MAC address
    pub combined_hash: String,        // SHA-256 of all above
}

/// Public API surface for apps (Desktop Tauri, Mobile Capacitor).
/// Contract: `docs/contracts/payment.rs`
#[async_trait]
pub trait SecureLicenseManagerApi: Send + Sync {
    async fn redeem_receipt(&self, receipt: StoreReceipt) -> Result<License>;
    async fn is_licensed(&self, sku: &str) -> Result<bool>;
    async fn get_licensed_products(&self) -> Result<Vec<License>>;
    fn get_store_catalog(&self) -> Vec<Product>;
    async fn purchase(&self, sku: &str) -> Result<StoreReceipt>;
}

/// Secure license manager - the main API
pub struct SecureLicenseManager {
    db_path: PathBuf,
    hw_fingerprint: HardwareFingerprint,
    vendor_pubkey: VerifyingKey,
}

impl SecureLicenseManager {
    pub async fn init(data_dir: PathBuf) -> Result<Self> {
        let hw = hardware_binding::generate_fingerprint()?;
        let db_path = data_dir.join("licenses.db");

        // Initialize encrypted database
        license_manager::init_license_db(&db_path).await?;

        // Load vendor public key from embedded constant
        let vendor_pubkey = receipt_validator::load_vendor_pubkey()?;

        tracing::info!("🔐 T.A. Payment System initialized. Hardware fingerprint: {}", hw.combined_hash);

        Ok(Self {
            db_path,
            hw_fingerprint: hw,
            vendor_pubkey,
        })
    }

    /// Validate a store receipt and create a hardware-bound license
    pub async fn redeem_receipt(&self, receipt: StoreReceipt) -> Result<License> {
        // Step 1: Verify receipt signature against vendor public key
        receipt_validator::verify_receipt(&receipt, &self.vendor_pubkey)?;

        // Step 2: Check if this transaction was already redeemed (anti-replay)
        if license_manager::is_transaction_redeemed(&self.db_path, &receipt.transaction_id).await? {
            anyhow::bail!("Transaction {} already redeemed", receipt.transaction_id);
        }

        // Step 3: Generate hardware-bound license
        let license = license_manager::create_license(
            &receipt,
            &self.hw_fingerprint,
            &self.vendor_pubkey,
        ).await?;

        // Step 4: Store in encrypted database
        license_manager::store_license(&self.db_path, &license).await?;

        tracing::info!("✅ License redeemed for {}. Bound to hardware: {}", 
            license.sku, license.hardware_fingerprint);

        Ok(license)
    }

    /// Check if a product is licensed on THIS device
    pub async fn is_licensed(&self, sku: &str) -> Result<bool> {
        let license = license_manager::get_license(&self.db_path, sku).await?;

        if let Some(lic) = license {
            // Verify hardware binding hasn't changed
            if lic.hardware_fingerprint != self.hw_fingerprint.combined_hash {
                tracing::warn!("License {} hardware mismatch! Possible tampering or device transfer.", sku);
                return Ok(false);
            }

            // Check expiration
            if let Some(expires) = lic.expires_at {
                if chrono::Utc::now() > expires {
                    tracing::info!("License {} expired on {}", sku, expires);
                    return Ok(false);
                }
            }

            // Verify license signature
            license_manager::verify_license_signature(&lic, &self.vendor_pubkey)?;

            return Ok(true);
        }

        Ok(false)
    }

    /// Get all licensed products
    pub async fn get_licensed_products(&self) -> Result<Vec<License>> {
        license_manager::get_all_licenses(&self.db_path).await
    }

    /// Get available products from local catalog
    pub fn get_store_catalog(&self) -> Vec<Product> {
        store_catalog::get_all_products()
    }

    /// Initiate purchase flow (platform-specific)
    pub async fn purchase(&self, sku: &str) -> Result<StoreReceipt> {
        // This triggers the native platform purchase dialog
        // Apple: StoreKit, Google: Billing Library, Desktop: Stripe/PayPal embedded
        store_catalog::initiate_purchase(sku).await
    }
}

#[async_trait]
impl SecureLicenseManagerApi for SecureLicenseManager {
    async fn redeem_receipt(&self, receipt: StoreReceipt) -> Result<License> {
        self.redeem_receipt(receipt).await
    }

    async fn is_licensed(&self, sku: &str) -> Result<bool> {
        self.is_licensed(sku).await
    }

    async fn get_licensed_products(&self) -> Result<Vec<License>> {
        self.get_licensed_products().await
    }

    fn get_store_catalog(&self) -> Vec<Product> {
        self.get_store_catalog()
    }

    async fn purchase(&self, sku: &str) -> Result<StoreReceipt> {
        self.purchase(sku).await
    }
}

/// Anti-tamper checks - run periodically
pub fn run_integrity_checks() -> Result<()> {
    anti_tamper::check_debugger_attached()?;
    anti_tamper::check_binary_integrity()?;
    anti_tamper::check_emulator()?;
    anti_tamper::check_root_jailbreak()?;
    Ok(())
}

#[cfg(test)]
mod integration_tests {
    use super::*;
    use crate::receipt_validator::build_dev_receipt;
    use tempfile::tempdir;

    #[tokio::test]
    async fn redeem_receipt_and_check_license() {
        let dir = tempdir().unwrap();
        let manager = SecureLicenseManager::init(dir.path().to_path_buf())
            .await
            .unwrap();

        let receipt = build_dev_receipt("SKIN-CYBERPUNK-001", "tx-integration-1").unwrap();
        let license = manager.redeem_receipt(receipt).await.unwrap();
        assert_eq!(license.sku, "SKIN-CYBERPUNK-001");
        assert!(manager.is_licensed("SKIN-CYBERPUNK-001").await.unwrap());
    }

    #[tokio::test]
    async fn redeem_rejects_tampered_receipt() {
        let dir = tempdir().unwrap();
        let manager = SecureLicenseManager::init(dir.path().to_path_buf())
            .await
            .unwrap();

        let mut receipt = build_dev_receipt("SKIN-CYBERPUNK-001", "tx-tamper-mgr").unwrap();
        receipt.sku = "SKIN-WIZARD-001".into();
        let err = manager.redeem_receipt(receipt).await.unwrap_err();
        let msg = err.to_string().to_lowercase();
        assert!(
            msg.contains("signature")
                || msg.contains("verify")
                || msg.contains("verification")
                || msg.contains("ed25519"),
            "unexpected error: {err}"
        );
    }

    #[tokio::test]
    async fn anti_replay_rejects_duplicate_transaction() {
        let dir = tempdir().unwrap();
        let manager = SecureLicenseManager::init(dir.path().to_path_buf())
            .await
            .unwrap();

        let receipt = build_dev_receipt("SKIN-WIZARD-001", "tx-replay-1").unwrap();
        manager.redeem_receipt(receipt.clone()).await.unwrap();
        let err = manager.redeem_receipt(receipt).await.unwrap_err();
        assert!(err.to_string().contains("already redeemed"));
    }
}
