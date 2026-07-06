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
//! Crypto Inheritance — Secure transfer of digital assets
//!
//! Provides a Shamir-style secret splitting API. The current implementation uses
//! XOR-based n-of-n reconstruction as a local-first placeholder until full SSS
//! is integrated. Shares are encrypted with AES-256-GCM via `ta-crypto`.

use anyhow::{Context, Result};
use rand::RngCore;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;
use ta_crypto::{decrypt_aes_gcm, encrypt_aes_gcm};

pub struct CryptoEstate {
    data_dir: PathBuf,
    plans: HashMap<String, InheritancePlan>,
    master_key: Option<Vec<u8>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InheritancePlan {
    pub plan_id: String,
    pub wallet_name: String,
    pub blockchain: String,
    pub total_value_estimate: String,
    pub split_type: SplitType,
    pub heir_shares: Vec<HeirCryptoShare>,
    pub timelock: Option<chrono::DateTime<chrono::Utc>>,
    pub requires_multi_sig: bool,
    pub required_signatures: u32,
    pub transfer_instructions: String,
    pub tax_notes: String,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum SplitType {
    SingleHeir { heir_id: String },
    EqualSplit,
    PercentageSplit,
    Shamir3Of5,
    Shamir2Of3,
    CustomShamir { threshold: u32, total_shares: u32 },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HeirCryptoShare {
    pub heir_id: String,
    pub share_index: u32,
    pub encrypted_share: String,
    pub percentage: Option<f32>,
    pub delivery_method: ShareDeliveryMethod,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum ShareDeliveryMethod {
    Immediate,
    Timelock { release_date: chrono::DateTime<chrono::Utc> },
    AfterHeirVerification,
    AfterProbateComplete,
    PhysicalDeadDrop { location_hint: String },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SecretShare {
    pub index: u32,
    pub data: Vec<u8>,
}

#[derive(Serialize, Deserialize)]
struct CryptoStore {
    plans: HashMap<String, InheritancePlan>,
}

#[derive(Debug, Clone)]
pub struct CryptoTransferResult {
    pub plan_id: String,
    pub shares_delivered: usize,
    pub status: TransferStatus,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransferStatus {
    Pending,
    Delivered,
    Claimed,
    Failed,
}

/// Split a secret into `total_shares` XOR shares. When `threshold < total_shares`,
/// a warning is logged because full Shamir threshold math is not yet implemented.
pub fn split_secret(secret: &[u8], threshold: u32, total_shares: u32) -> Result<Vec<SecretShare>> {
    if threshold == 0 || total_shares == 0 || threshold > total_shares {
        anyhow::bail!("invalid Shamir parameters: {threshold}-of-{total_shares}");
    }
    if threshold < total_shares {
        tracing::warn!(
            "Shamir threshold {threshold}-of-{total_shares} uses XOR placeholder (n-of-n recovery)"
        );
    }

    let mut rng = rand::thread_rng();
    let mut shares: Vec<Vec<u8>> = (0..total_shares.saturating_sub(1))
        .map(|_| {
            let mut share = vec![0u8; secret.len()];
            rng.fill_bytes(&mut share);
            share
        })
        .collect();

    let mut last = secret.to_vec();
    for share in &shares {
        for (i, byte) in share.iter().enumerate() {
            last[i] ^= byte;
        }
    }
    shares.push(last);

    Ok(shares
        .into_iter()
        .enumerate()
        .map(|(i, data)| SecretShare {
            index: (i + 1) as u32,
            data,
        })
        .collect())
}

/// Reconstruct a secret from XOR shares. All shares are required in the placeholder scheme.
pub fn combine_shares(shares: &[SecretShare]) -> Result<Vec<u8>> {
    if shares.is_empty() {
        anyhow::bail!("no shares provided");
    }
    let len = shares[0].data.len();
    if shares.iter().any(|s| s.data.len() != len) {
        anyhow::bail!("share length mismatch");
    }

    let mut secret = vec![0u8; len];
    for share in shares {
        for (i, byte) in share.data.iter().enumerate() {
            secret[i] ^= byte;
        }
    }
    Ok(secret)
}

/// Encrypt a share for storage or delivery to a specific heir.
pub fn encrypt_share(share: &SecretShare, key: &[u8]) -> Result<String> {
    let payload = serde_json::to_vec(share).context("serialize share")?;
    let encrypted = encrypt_aes_gcm(&payload, key).context("encrypt share")?;
    Ok(hex::encode(encrypted))
}

/// Decrypt a share previously encrypted with [`encrypt_share`].
pub fn decrypt_share(encrypted_hex: &str, key: &[u8]) -> Result<SecretShare> {
    let ciphertext = hex::decode(encrypted_hex).context("decode share ciphertext")?;
    let plaintext = decrypt_aes_gcm(&ciphertext, key).context("decrypt share")?;
    serde_json::from_slice(&plaintext).context("parse share")
}

impl CryptoEstate {
    pub async fn new(data_dir: PathBuf) -> Result<Self> {
        std::fs::create_dir_all(&data_dir)?;
        let store_path = data_dir.join("plans.json");
        let plans = if store_path.exists() {
            let raw = std::fs::read_to_string(&store_path).context("read crypto store")?;
            let store: CryptoStore = serde_json::from_str(&raw).context("parse crypto store")?;
            store.plans
        } else {
            HashMap::new()
        };

        Ok(Self {
            data_dir,
            plans,
            master_key: None,
        })
    }

    pub fn set_master_key(&mut self, key: Vec<u8>) {
        self.master_key = Some(key);
    }

    fn persist(&self) -> Result<()> {
        let store = CryptoStore {
            plans: self.plans.clone(),
        };
        let path = self.data_dir.join("plans.json");
        let json = serde_json::to_string_pretty(&store).context("serialize crypto plans")?;
        std::fs::write(path, json).context("write crypto store")?;
        Ok(())
    }

    pub async fn add_plan(&mut self, plan: InheritancePlan) -> Result<()> {
        self.plans.insert(plan.plan_id.clone(), plan);
        self.persist()
    }

    pub async fn create_shamir_plan(
        &mut self,
        mut plan: InheritancePlan,
        secret: &[u8],
        heir_ids: &[String],
        threshold: u32,
        total_shares: u32,
    ) -> Result<()> {
        let key = self
            .master_key
            .as_ref()
            .ok_or_else(|| anyhow::anyhow!("crypto estate master key not set"))?;

        let shares = split_secret(secret, threshold, total_shares)?;
        plan.heir_shares.clear();
        for share in shares {
            let heir_id = heir_ids
                .get(share.index as usize - 1)
                .cloned()
                .unwrap_or_else(|| format!("heir-{}", share.index));

            plan.heir_shares.push(HeirCryptoShare {
                heir_id,
                share_index: share.index,
                encrypted_share: encrypt_share(&share, key)?,
                percentage: None,
                delivery_method: ShareDeliveryMethod::Immediate,
            });
        }

        self.plans.insert(plan.plan_id.clone(), plan);
        self.persist()
    }

    pub fn has_pending_transfers(&self) -> bool {
        self.plans.values().any(|plan| !plan.heir_shares.is_empty())
    }

    pub async fn execute_plan(&self, plan_id: &str) -> Result<CryptoTransferResult> {
        let plan = self
            .plans
            .get(plan_id)
            .ok_or_else(|| anyhow::anyhow!("Plan not found"))?;

        if let Some(timelock) = plan.timelock {
            if chrono::Utc::now() < timelock {
                anyhow::bail!("Timelock not yet reached. Release scheduled for {timelock}");
            }
        }

        for share in &plan.heir_shares {
            self.deliver_share(share).await?;
        }

        Ok(CryptoTransferResult {
            plan_id: plan_id.to_string(),
            shares_delivered: plan.heir_shares.len(),
            status: TransferStatus::Delivered,
        })
    }

    async fn deliver_share(&self, share: &HeirCryptoShare) -> Result<()> {
        match &share.delivery_method {
            ShareDeliveryMethod::Immediate => {
                tracing::info!(
                    "Delivering crypto share {} to heir {}",
                    share.share_index,
                    share.heir_id
                );
            }
            ShareDeliveryMethod::Timelock { release_date } => {
                if chrono::Utc::now() >= *release_date {
                    tracing::info!(
                        "Timelock expired. Delivering share {} to heir {}",
                        share.share_index,
                        share.heir_id
                    );
                }
            }
            ShareDeliveryMethod::AfterHeirVerification => {
                tracing::info!(
                    "Share {} queued for heir {} pending identity verification",
                    share.share_index,
                    share.heir_id
                );
            }
            ShareDeliveryMethod::AfterProbateComplete => {
                tracing::info!(
                    "Share {} held for probate before delivery to heir {}",
                    share.share_index,
                    share.heir_id
                );
            }
            ShareDeliveryMethod::PhysicalDeadDrop { location_hint } => {
                tracing::info!(
                    "Share {} prepared for physical dead drop (hint: {})",
                    share.share_index,
                    location_hint
                );
            }
        }
        Ok(())
    }
}
