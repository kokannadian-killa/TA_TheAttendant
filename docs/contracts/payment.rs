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
//! Payment / licensing contract — CryptoPayment agent implements.

use anyhow::Result;
use async_trait::async_trait;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub enum ProductType {
    PersonalityPack,
    AvatarSkin,
    VoicePack,
    EstateUpgrade,
    FamilyBundle,
    BaseStationHardware,
    SmartHomeModule,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Product {
    pub sku: String,
    pub product_type: ProductType,
    pub name: String,
    pub description: String,
    pub price_usd: u32,
    pub icon_url: Option<String>,
    pub dependencies: Vec<String>,
    pub is_consumable: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum StoreType {
    AppleAppStore,
    GooglePlayStore,
    DirectDownload,
    EstateBundle,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StoreReceipt {
    pub store_type: StoreType,
    pub transaction_id: String,
    pub sku: String,
    pub purchase_date: DateTime<Utc>,
    pub receipt_data: String,
    pub signature: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct License {
    pub sku: String,
    pub product_name: String,
    pub hardware_fingerprint: String,
    pub issued_at: DateTime<Utc>,
    pub expires_at: Option<DateTime<Utc>>,
    pub receipt_signature: String,
    pub license_signature: String,
    pub transaction_id: String,
}

/// Public API surface for apps (Desktop Tauri, Mobile Capacitor).
#[async_trait]
pub trait SecureLicenseManagerApi: Send + Sync {
    async fn redeem_receipt(&self, receipt: StoreReceipt) -> Result<License>;
    async fn is_licensed(&self, sku: &str) -> Result<bool>;
    async fn get_licensed_products(&self) -> Result<Vec<License>>;
    fn get_store_catalog(&self) -> Vec<Product>;
    async fn purchase(&self, sku: &str) -> Result<StoreReceipt>;
}

/// Production impl: `crates/ta-payment/src/lib.rs` (`SecureLicenseManager`).
/// Crypto: Ed25519 verify, hardware binding, SQLCipher storage.
