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
//! Digital Inventory — Auto-discovery of accounts and assets
//!
//! Scans the owner's PC to build a catalog of local digital footprint.
//! All scanning is LOCAL. No data leaves the machine.

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use uuid::Uuid;

pub struct DigitalInventory {
    data_dir: PathBuf,
    accounts: HashMap<String, DiscoveredAccount>,
    scan_timestamp: Option<chrono::DateTime<chrono::Utc>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiscoveredAccount {
    pub account_id: String,
    pub service_name: String,
    pub service_category: ServiceCategory,
    pub username: Option<String>,
    pub email: Option<String>,
    pub has_password_saved: bool,
    pub has_2fa: bool,
    pub estimated_value: Option<String>,
    pub closure_difficulty: ClosureDifficulty,
    pub notes: String,
    pub discovered_from: DiscoverySource,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ServiceCategory {
    Email,
    SocialMedia,
    Financial,
    Shopping,
    Streaming,
    Gaming,
    CloudStorage,
    Productivity,
    Development,
    Cryptocurrency,
    Other,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ClosureDifficulty {
    Easy,
    Medium,
    Hard,
    Impossible,
    Unknown,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum DiscoverySource {
    BrowserPasswordManager,
    BrowserCookies,
    LocalAppData,
    Registry,
    FileSystemScan,
    UserInput,
}

#[derive(Serialize, Deserialize)]
struct InventoryStore {
    accounts: HashMap<String, DiscoveredAccount>,
    scan_timestamp: Option<chrono::DateTime<chrono::Utc>>,
}

fn home_dir() -> Option<PathBuf> {
    std::env::var_os("HOME").map(PathBuf::from)
}

fn path_exists(path: &Path) -> bool {
    path.exists()
}

impl DigitalInventory {
    pub async fn scan_and_create(data_dir: PathBuf) -> Result<Self> {
        std::fs::create_dir_all(&data_dir)?;

        let store_path = data_dir.join("accounts.json");
        let mut inventory = if store_path.exists() {
            let raw = std::fs::read_to_string(&store_path).context("read inventory store")?;
            let store: InventoryStore =
                serde_json::from_str(&raw).context("parse inventory store")?;
            Self {
                data_dir,
                accounts: store.accounts,
                scan_timestamp: store.scan_timestamp,
            }
        } else {
            Self {
                data_dir,
                accounts: HashMap::new(),
                scan_timestamp: None,
            }
        };

        inventory.scan().await?;
        Ok(inventory)
    }

    fn persist(&self) -> Result<()> {
        let store = InventoryStore {
            accounts: self.accounts.clone(),
            scan_timestamp: self.scan_timestamp,
        };
        let path = self.data_dir.join("accounts.json");
        let json = serde_json::to_string_pretty(&store).context("serialize inventory")?;
        std::fs::write(path, json).context("write inventory store")?;
        Ok(())
    }

    fn insert_discovery(
        &mut self,
        service_name: impl Into<String>,
        category: ServiceCategory,
        source: DiscoverySource,
        notes: impl Into<String>,
        closure: ClosureDifficulty,
        has_password: bool,
    ) {
        let service_name = service_name.into();
        let account_id = format!("{}-{}", service_name.to_lowercase().replace(' ', "-"), Uuid::new_v4());
        let account = DiscoveredAccount {
            account_id,
            service_name,
            service_category: category,
            username: None,
            email: None,
            has_password_saved: has_password,
            has_2fa: false,
            estimated_value: None,
            closure_difficulty: closure,
            notes: notes.into(),
            discovered_from: source,
        };
        self.accounts.insert(account.account_id.clone(), account);
    }

    pub async fn scan(&mut self) -> Result<()> {
        tracing::info!("Jeeves scanning for digital accounts (local only)");

        self.scan_browser_passwords().await?;
        self.scan_crypto_wallets().await?;
        self.scan_cloud_storage().await?;
        self.scan_email_clients().await?;
        self.scan_gaming_platforms().await?;

        self.scan_timestamp = Some(chrono::Utc::now());
        self.persist()?;

        tracing::info!("Jeeves discovered {} accounts", self.accounts.len());
        Ok(())
    }

    async fn scan_browser_passwords(&mut self) -> Result<()> {
        let Some(home) = home_dir() else {
            return Ok(());
        };

        let probes = [
            (
                home.join(".config/google-chrome/Default/Login Data"),
                "Google Chrome",
            ),
            (
                home.join(".config/chromium/Default/Login Data"),
                "Chromium",
            ),
            (
                home.join(".config/microsoft-edge/Default/Login Data"),
                "Microsoft Edge",
            ),
            (
                home.join(".mozilla/firefox/profiles.ini"),
                "Mozilla Firefox",
            ),
        ];

        for (path, name) in probes {
            if path_exists(&path) {
                self.insert_discovery(
                    name,
                    ServiceCategory::Other,
                    DiscoverySource::BrowserPasswordManager,
                    format!("Detected password store at {}", path.display()),
                    ClosureDifficulty::Medium,
                    true,
                );
            }
        }
        Ok(())
    }

    async fn scan_crypto_wallets(&mut self) -> Result<()> {
        let Some(home) = home_dir() else {
            return Ok(());
        };

        let probes = [
            (
                home.join(".electrum/wallets"),
                "Electrum",
                ServiceCategory::Cryptocurrency,
            ),
            (
                home.join(".exodus"),
                "Exodus",
                ServiceCategory::Cryptocurrency,
            ),
            (
                home.join(".config/ledger live"),
                "Ledger Live",
                ServiceCategory::Cryptocurrency,
            ),
            (
                home.join(".ethereum/keystore"),
                "Ethereum Keystore",
                ServiceCategory::Cryptocurrency,
            ),
            (
                home.join(".bitcoin"),
                "Bitcoin Core",
                ServiceCategory::Cryptocurrency,
            ),
        ];

        for (path, name, category) in probes {
            if path_exists(&path) {
                self.insert_discovery(
                    name,
                    category,
                    DiscoverySource::LocalAppData,
                    format!("Wallet data directory at {}", path.display()),
                    ClosureDifficulty::Hard,
                    false,
                );
            }
        }

        let metamask_hint = home.join(
            ".config/google-chrome/Default/Local Extension Settings/nkbihfbeogaeaoehlefnkodbefgpgknn",
        );
        if path_exists(&metamask_hint) {
            self.insert_discovery(
                "MetaMask",
                ServiceCategory::Cryptocurrency,
                DiscoverySource::BrowserPasswordManager,
                format!("Browser extension data at {}", metamask_hint.display()),
                ClosureDifficulty::Hard,
                true,
            );
        }
        Ok(())
    }

    async fn scan_cloud_storage(&mut self) -> Result<()> {
        let Some(home) = home_dir() else {
            return Ok(());
        };

        let probes = [
            (home.join("Dropbox"), "Dropbox"),
            (home.join("Google Drive"), "Google Drive"),
            (home.join("OneDrive"), "OneDrive"),
            (home.join(".config/Nextcloud"), "Nextcloud"),
        ];

        for (path, name) in probes {
            if path_exists(&path) {
                self.insert_discovery(
                    name,
                    ServiceCategory::CloudStorage,
                    DiscoverySource::FileSystemScan,
                    format!("Sync folder at {}", path.display()),
                    ClosureDifficulty::Medium,
                    false,
                );
            }
        }
        Ok(())
    }

    async fn scan_email_clients(&mut self) -> Result<()> {
        let Some(home) = home_dir() else {
            return Ok(());
        };

        let probes = [
            (home.join(".thunderbird"), "Mozilla Thunderbird"),
            (
                home.join(".local/share/accounts"),
                "GNOME Online Accounts",
            ),
            (home.join(".config/evolution"), "Evolution"),
        ];

        for (path, name) in probes {
            if path_exists(&path) {
                self.insert_discovery(
                    name,
                    ServiceCategory::Email,
                    DiscoverySource::LocalAppData,
                    format!("Email client data at {}", path.display()),
                    ClosureDifficulty::Medium,
                    false,
                );
            }
        }
        Ok(())
    }

    async fn scan_gaming_platforms(&mut self) -> Result<()> {
        let Some(home) = home_dir() else {
            return Ok(());
        };

        let probes = [
            (home.join(".steam"), "Steam"),
            (home.join(".local/share/Steam"), "Steam"),
            (
                home.join(".config/Epic/EpicGamesLauncher"),
                "Epic Games",
            ),
            (home.join(".local/share/lutris"), "Lutris"),
            (home.join("Games"), "Games Library"),
        ];

        for (path, name) in probes {
            if path_exists(&path) {
                self.insert_discovery(
                    name,
                    ServiceCategory::Gaming,
                    DiscoverySource::FileSystemScan,
                    format!("Gaming platform data at {}", path.display()),
                    ClosureDifficulty::Medium,
                    false,
                );
            }
        }
        Ok(())
    }

    pub fn account_count(&self) -> usize {
        self.accounts.len()
    }

    pub fn has_accounts_to_close(&self) -> bool {
        self.accounts
            .values()
            .any(|a| a.closure_difficulty != ClosureDifficulty::Impossible)
    }

    pub fn get_accounts_by_category(&self, category: ServiceCategory) -> Vec<DiscoveredAccount> {
        self.accounts
            .values()
            .filter(|a| a.service_category == category)
            .cloned()
            .collect()
    }

    pub fn export_to_csv(&self, path: PathBuf) -> Result<()> {
        let mut lines = vec![
            "account_id,service_name,category,has_password,closure_difficulty,notes".to_string(),
        ];
        for account in self.accounts.values() {
            lines.push(format!(
                "{},{},{:?},{},{:?},\"{}\"",
                account.account_id,
                account.service_name,
                account.service_category,
                account.has_password_saved,
                account.closure_difficulty,
                account.notes.replace('"', "'"),
            ));
        }
        std::fs::write(path, lines.join("\n")).context("write inventory csv")?;
        Ok(())
    }
}
