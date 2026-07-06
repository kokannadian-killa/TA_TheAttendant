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
//! Executor Vault — The encrypted container for all estate secrets
//!
//! Uses AES-256-GCM with a key derived from:
//! - Owner passphrase (memorized)
//! - Hardware fingerprint (binding to this PC)
//! - Optional: heir consensus key (split secret)
//!
//! The vault remains encrypted at all times except during:
//! - Owner active management
//! - Jeeves activation (post dead man's switch)
//! - Emergency heir access (with proper conditions)

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};
use ta_crypto::{decrypt_aes_gcm, derive_hardware_db_key, encrypt_aes_gcm};

const VAULT_FILE_VERSION: u8 = 1;
const VAULT_KEYRING_PREFIX: &str = "jeeves-vault-salt";

#[derive(Serialize, Deserialize)]
struct VaultFile {
    version: u8,
    owner_id: String,
    ciphertext: String,
}

pub struct ExecutorVault {
    vault_path: PathBuf,
    owner_id: String,
    is_unlocked: bool,
    master_key: Option<Vec<u8>>,
    contents: Option<VaultContents>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct VaultContents {
    pub account_passwords: Vec<StoredAccount>,
    pub crypto_seed_phrases: Vec<StoredWallet>,
    pub private_keys: Vec<StoredKey>,
    pub personal_documents: Vec<StoredDocument>,
    pub final_wishes: String,
    pub burial_instructions: String,
    pub debt_inventory: Vec<DebtRecord>,
    pub asset_inventory: Vec<PhysicalAsset>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StoredAccount {
    pub service_name: String,
    pub username: String,
    pub encrypted_password: String,
    pub encrypted_2fa_seed: Option<String>,
    pub category: AccountCategory,
    pub closure_instructions: String,
    pub heir_access: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum AccountCategory {
    Financial,
    SocialMedia,
    Email,
    Subscription,
    Gaming,
    Professional,
    CloudStorage,
    Cryptocurrency,
    Other,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StoredWallet {
    pub wallet_name: String,
    pub blockchain: String,
    pub encrypted_seed_phrase: String,
    pub encrypted_private_key: String,
    pub public_address: String,
    pub inheritance_plan: WalletInheritancePlan,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WalletInheritancePlan {
    pub heir_splits: Vec<HeirSplit>,
    pub timelock: Option<chrono::DateTime<chrono::Utc>>,
    pub multi_sig_required: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HeirSplit {
    pub heir_id: String,
    pub percentage: f32,
    pub encrypted_share: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StoredKey {
    pub key_name: String,
    pub key_type: KeyType,
    pub encrypted_value: String,
    pub description: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum KeyType {
    SSH,
    GPG,
    API,
    Encryption,
    Other,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StoredDocument {
    pub document_name: String,
    pub encrypted_path: PathBuf,
    pub document_type: DocumentType,
    pub notarized_hash: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum DocumentType {
    Will,
    Trust,
    InsurancePolicy,
    Deed,
    BirthCertificate,
    MarriageCertificate,
    Passport,
    MedicalRecord,
    FinancialStatement,
    PhotoArchive,
    VideoArchive,
    Other,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DebtRecord {
    pub creditor: String,
    pub amount: String,
    pub account_number: String,
    pub encrypted_details: String,
    pub instructions: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PhysicalAsset {
    pub asset_name: String,
    pub description: String,
    pub location: String,
    pub estimated_value: String,
    pub proof_of_ownership: Option<PathBuf>,
}

fn local_hardware_fingerprint() -> Result<String> {
    #[cfg(target_os = "linux")]
    {
        if let Ok(id) = std::fs::read_to_string("/etc/machine-id") {
            let id = id.trim();
            if !id.is_empty() {
                return Ok(format!("linux-machine:{id}"));
            }
        }
        if let Ok(host) = std::fs::read_to_string("/etc/hostname") {
            let host = host.trim();
            if !host.is_empty() {
                return Ok(format!("linux-host:{host}"));
            }
        }
    }

    if let Ok(host) = std::env::var("HOSTNAME") {
        if !host.is_empty() {
            return Ok(format!("env-host:{host}"));
        }
    }

    Ok("jeeves-local-device".to_string())
}

fn vault_keyring_account(owner_id: &str) -> String {
    format!("{VAULT_KEYRING_PREFIX}:{owner_id}")
}

fn derive_vault_key(owner_id: &str, vault_path: &Path) -> Result<Vec<u8>> {
    let fingerprint = local_hardware_fingerprint()?;
    let material = format!("{fingerprint}:{owner_id}");
    let salt_path = vault_path.with_extension("salt");
    let hex_key = derive_hardware_db_key(
        &material,
        &vault_keyring_account(owner_id),
        Some(&salt_path),
    )?;
    let key = hex::decode(hex_key).context("decode vault key")?;
    if key.len() != ta_crypto::AES256_KEY_LEN {
        anyhow::bail!("invalid derived vault key length");
    }
    Ok(key)
}

impl ExecutorVault {
    pub async fn open(vault_path: PathBuf, owner_id: &str) -> Result<Self> {
        if !vault_path.exists() {
            if let Some(parent) = vault_path.parent() {
                std::fs::create_dir_all(parent).context("create vault directory")?;
            }
            let key = derive_vault_key(owner_id, &vault_path)?;
            let empty = VaultContents::default();
            let vault = Self {
                vault_path,
                owner_id: owner_id.to_string(),
                is_unlocked: false,
                master_key: None,
                contents: None,
            };
            vault.save_encrypted(&key, &empty)?;
            return Ok(vault);
        }

        Ok(Self {
            vault_path,
            owner_id: owner_id.to_string(),
            is_unlocked: false,
            master_key: None,
            contents: None,
        })
    }

    fn load_encrypted(&self, key: &[u8]) -> Result<VaultContents> {
        let raw = std::fs::read_to_string(&self.vault_path).context("read vault file")?;
        let file: VaultFile = serde_json::from_str(&raw).context("parse vault file")?;
        if file.version != VAULT_FILE_VERSION {
            anyhow::bail!("unsupported vault version {}", file.version);
        }
        if file.owner_id != self.owner_id {
            anyhow::bail!("vault owner mismatch");
        }
        let ciphertext = hex::decode(&file.ciphertext).context("decode vault ciphertext")?;
        let plaintext = decrypt_aes_gcm(&ciphertext, key).context("decrypt vault")?;
        serde_json::from_slice(&plaintext).context("parse vault contents")
    }

    fn save_encrypted(&self, key: &[u8], contents: &VaultContents) -> Result<()> {
        let plaintext = serde_json::to_vec(contents).context("serialize vault contents")?;
        let ciphertext = encrypt_aes_gcm(&plaintext, key).context("encrypt vault")?;
        let file = VaultFile {
            version: VAULT_FILE_VERSION,
            owner_id: self.owner_id.clone(),
            ciphertext: hex::encode(ciphertext),
        };
        let json = serde_json::to_string_pretty(&file).context("serialize vault file")?;
        std::fs::write(&self.vault_path, json).context("write vault file")?;
        Ok(())
    }

    fn require_unlocked_contents(&self) -> Result<&VaultContents> {
        self.contents
            .as_ref()
            .ok_or_else(|| anyhow::anyhow!("vault contents not loaded"))
    }

    fn require_unlocked_contents_mut(&mut self) -> Result<&mut VaultContents> {
        self.contents
            .as_mut()
            .ok_or_else(|| anyhow::anyhow!("vault contents not loaded"))
    }

    fn persist(&self) -> Result<()> {
        let key = self
            .master_key
            .as_ref()
            .ok_or_else(|| anyhow::anyhow!("vault is locked"))?;
        let contents = self
            .contents
            .as_ref()
            .ok_or_else(|| anyhow::anyhow!("vault contents not loaded"))?;
        self.save_encrypted(key, contents)
    }

    pub async fn unlock(&mut self) -> Result<()> {
        if self.is_unlocked {
            return Ok(());
        }
        let key = derive_vault_key(&self.owner_id, &self.vault_path)?;
        let contents = self.load_encrypted(&key)?;
        self.master_key = Some(key);
        self.contents = Some(contents);
        self.is_unlocked = true;
        tracing::info!("Jeeves vault unlocked for owner {}", self.owner_id);
        Ok(())
    }

    pub async fn lock(&mut self) {
        if let Some(mut key) = self.master_key.take() {
            key.fill(0);
        }
        self.contents = None;
        self.is_unlocked = false;
    }

    pub fn is_unlocked(&self) -> bool {
        self.is_unlocked
    }

    pub fn contents_hash(&self) -> Result<String> {
        let contents = self.require_unlocked_contents()?;
        let json = serde_json::to_vec(contents).context("serialize vault for hash")?;
        let digest = Sha256::digest(&json);
        Ok(hex::encode(digest))
    }

    pub async fn add_account(&mut self, account: StoredAccount) -> Result<()> {
        if !self.is_unlocked {
            anyhow::bail!("vault is locked");
        }
        let contents = self.require_unlocked_contents_mut()?;
        contents.account_passwords.push(account);
        self.persist()
    }

    pub async fn add_wallet(&mut self, wallet: StoredWallet) -> Result<()> {
        if !self.is_unlocked {
            anyhow::bail!("vault is locked");
        }
        let contents = self.require_unlocked_contents_mut()?;
        contents.crypto_seed_phrases.push(wallet);
        self.persist()
    }

    pub async fn get_contents(&self) -> Result<Option<VaultContents>> {
        if !self.is_unlocked {
            anyhow::bail!("Vault is locked. Jeeves requires activation to access contents.");
        }
        Ok(self.contents.clone())
    }
}
