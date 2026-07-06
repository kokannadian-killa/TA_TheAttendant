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
//! Jeeves — The Digital Executor
//!
//! A T.A. module that acts as your digital estate planner and executor.

use std::path::PathBuf;
use std::sync::Arc;

use anyhow::{Context, Result};
use chrono::{DateTime, Duration, Utc};
use serde::{Deserialize, Serialize};
use tokio::sync::RwLock;

pub mod vault;
pub mod inventory;
pub mod dead_mans_switch;
pub mod heir_manager;
pub mod final_messages;
pub mod crypto_inheritance;
pub mod account_closure;
pub mod declutter;
pub mod legal_docs;
pub mod trigger_conditions;
mod ta_module;

pub use ta_core::module::TAModule;

/// Jeeves — The Digital Executor persona
pub struct JeevesExecutor {
    data_dir: PathBuf,
    pub config: Arc<RwLock<ExecutorConfig>>,
    pub vault: Arc<RwLock<vault::ExecutorVault>>,
    pub inventory: Arc<RwLock<inventory::DigitalInventory>>,
    pub heirs: Arc<RwLock<heir_manager::HeirRegistry>>,
    pub switch: Arc<RwLock<dead_mans_switch::DeadMansSwitch>>,
    pub messages: Arc<RwLock<final_messages::MessageQueue>>,
    pub crypto: Arc<RwLock<crypto_inheritance::CryptoEstate>>,
    pub status: Arc<RwLock<ExecutorStatus>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExecutorConfig {
    pub owner_name: String,
    pub owner_id: String,
    pub created_at: DateTime<Utc>,
    pub last_check_in: DateTime<Utc>,
    pub check_in_interval_days: u32,
    pub grace_period_days: u32,
    pub trigger_conditions: Vec<TriggerCondition>,
    pub activation_mode: ActivationMode,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum ActivationMode {
    Automatic,
    ManualTrigger,
    DualKey,
    LegalOrder,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum TriggerCondition {
    NoCheckIn { days: u32 },
    ManualActivation { trigger_code: String },
    LegalOrder { court_hash: String, jurisdiction: String },
    MedicalEvent { provider_signature: String },
    DateReached { date: DateTime<Utc> },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ExecutorStatus {
    Dormant,
    Warning,
    Activated,
    Completed,
    Suspended,
}

impl JeevesExecutor {
    pub async fn init(data_dir: PathBuf, config: ExecutorConfig) -> Result<Self> {
        std::fs::create_dir_all(&data_dir).context("create jeeves data directory")?;

        let config = Self::load_or_save_config(&data_dir, config).await?;

        tracing::info!(
            "Jeeves — The Digital Executor initializing for {}",
            config.owner_name
        );

        let vault_path = data_dir.join("jeeves-vault.enc");
        let vault = Arc::new(RwLock::new(
            vault::ExecutorVault::open(vault_path, &config.owner_id).await?,
        ));

        let inventory = Arc::new(RwLock::new(
            inventory::DigitalInventory::scan_and_create(data_dir.join("inventory")).await?,
        ));

        let heirs = Arc::new(RwLock::new(
            heir_manager::HeirRegistry::new(data_dir.join("heirs.json")).await?,
        ));

        let switch = Arc::new(RwLock::new(dead_mans_switch::DeadMansSwitch::new(
            config.check_in_interval_days,
            config.grace_period_days,
        )));

        let messages = Arc::new(RwLock::new(
            final_messages::MessageQueue::new(data_dir.join("messages")).await?,
        ));

        let crypto = Arc::new(RwLock::new(
            crypto_inheritance::CryptoEstate::new(data_dir.join("crypto")).await?,
        ));

        Ok(Self {
            data_dir,
            config: Arc::new(RwLock::new(config)),
            vault,
            inventory,
            heirs,
            switch,
            messages,
            crypto,
            status: Arc::new(RwLock::new(ExecutorStatus::Dormant)),
        })
    }

    async fn load_or_save_config(data_dir: &PathBuf, config: ExecutorConfig) -> Result<ExecutorConfig> {
        let path = data_dir.join("config.json");
        if path.exists() {
            let raw = std::fs::read_to_string(&path).context("read jeeves config")?;
            return serde_json::from_str(&raw).context("parse jeeves config");
        }
        let json = serde_json::to_string_pretty(&config).context("serialize jeeves config")?;
        std::fs::write(&path, json).context("write jeeves config")?;
        Ok(config)
    }

    async fn persist_config(&self) -> Result<()> {
        let config = self.config.read().await;
        let path = self.data_dir.join("config.json");
        let json = serde_json::to_string_pretty(&*config).context("serialize jeeves config")?;
        std::fs::write(path, json).context("write jeeves config")?;
        Ok(())
    }

    /// Main heartbeat — call this daily via T.A.'s scheduler
    pub async fn daily_check(&self) -> Result<JeevesAction> {
        let status = *self.status.read().await;
        match status {
            ExecutorStatus::Dormant => {
                let last_check_in = self.config.read().await.last_check_in;
                let switch = self.switch.read().await;
                let switch_status = switch.check_status(last_check_in);
                drop(switch);

                match switch_status {
                    dead_mans_switch::SwitchStatus::Ok => Ok(JeevesAction::Nothing),
                    dead_mans_switch::SwitchStatus::Warning { days_missed } => {
                        *self.status.write().await = ExecutorStatus::Warning;
                        tracing::warn!(
                            "Jeeves: Owner has not checked in for {days_missed} days. Grace period active."
                        );
                        Ok(JeevesAction::SendWarningToHeirs { days_missed })
                    }
                    dead_mans_switch::SwitchStatus::Triggered => self.activate().await,
                }
            }
            ExecutorStatus::Warning => {
                let last_check_in = self.config.read().await.last_check_in;
                let switch = self.switch.read().await;
                if switch.is_grace_period_expired(last_check_in) {
                    drop(switch);
                    return self.activate().await;
                }
                Ok(JeevesAction::Nothing)
            }
            ExecutorStatus::Activated => self.execute_next_task().await,
            _ => Ok(JeevesAction::Nothing),
        }
    }

    /// Owner checks in — resets the dead man's switch
    pub async fn check_in(&self) -> Result<()> {
        {
            let mut config = self.config.write().await;
            config.last_check_in = Utc::now();
        }
        *self.status.write().await = ExecutorStatus::Dormant;

        let mut switch = self.switch.write().await;
        switch.reset();
        drop(switch);

        self.persist_config().await?;

        let owner_name = self.config.read().await.owner_name.clone();
        tracing::info!("Jeeves: Owner {owner_name} has checked in. Dead man's switch reset.");
        Ok(())
    }

    async fn activate(&self) -> Result<JeevesAction> {
        *self.status.write().await = ExecutorStatus::Activated;
        let owner_name = self.config.read().await.owner_name.clone();
        tracing::info!("Jeeves ACTIVATED. Executing digital estate for {owner_name}.");

        {
            let mut vault = self.vault.write().await;
            vault.unlock().await?;
        }

        let heir_list = self.heirs.read().await.get_all_heirs();

        Ok(JeevesAction::BeginEstateExecution {
            heir_count: heir_list.len(),
            tasks_pending: self.count_pending_tasks().await?,
        })
    }

    async fn execute_next_task(&self) -> Result<JeevesAction> {
        if self.messages.read().await.has_pending() {
            return Ok(JeevesAction::ExecuteTask {
                task: EstateTask::DeliverFinalMessages,
            });
        }

        if self.crypto.read().await.has_pending_transfers() {
            return Ok(JeevesAction::ExecuteTask {
                task: EstateTask::TransferCryptoAssets,
            });
        }

        *self.status.write().await = ExecutorStatus::Completed;
        Ok(JeevesAction::EstateExecutionComplete)
    }

    async fn count_pending_tasks(&self) -> Result<usize> {
        let mut count = 0;

        if self.messages.read().await.has_pending() {
            count += 1;
        }
        if self.crypto.read().await.has_pending_transfers() {
            count += 1;
        }
        if self.inventory.read().await.has_accounts_to_close() {
            count += 1;
        }

        Ok(count)
    }

    pub async fn queue_final_message(&self, message: final_messages::FinalMessage) -> Result<()> {
        self.messages.write().await.queue(message).await
    }

    pub async fn add_crypto_estate(&self, plan: crypto_inheritance::InheritancePlan) -> Result<()> {
        self.crypto.write().await.add_plan(plan).await
    }

    pub async fn register_heir(&self, heir: heir_manager::Heir) -> Result<()> {
        self.heirs.write().await.register(heir).await
    }

    pub async fn generate_legal_report(&self) -> Result<legal_docs::EstateReport> {
        let config = self.config.read().await.clone();
        let inventory = self.inventory.read().await;
        let heirs = self.heirs.read().await;
        let vault = self.vault.read().await;

        legal_docs::EstateReport::generate(&config, &inventory, &heirs, &vault).await
    }

    pub fn switch_status(&self) -> dead_mans_switch::SwitchStatus {
        let config = self.config.try_read();
        let switch = self.switch.try_read();
        match (config, switch) {
            (Ok(config), Ok(switch)) => switch.check_status(config.last_check_in),
            _ => dead_mans_switch::SwitchStatus::Ok,
        }
    }
}

/// Actions Jeeves can request from T.A.
#[derive(Debug, Clone)]
pub enum JeevesAction {
    Nothing,
    SendWarningToHeirs { days_missed: u32 },
    BeginEstateExecution { heir_count: usize, tasks_pending: usize },
    ExecuteTask { task: EstateTask },
    EstateExecutionComplete,
    RequireManualConfirmation { reason: String },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum EstateTask {
    DeliverFinalMessages,
    TransferCryptoAssets,
    CloseAccounts,
    DeclutterDigitalLife,
    GenerateLegalDocuments,
    NotifyAuthorities,
    ActivateHeirAccess,
}

/// A final message to be delivered upon Jeeves activation
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FinalMessage {
    pub id: String,
    pub message_type: MessageType,
    pub recipients: Vec<String>,
    pub subject: Option<String>,
    pub body: String,
    pub attachments: Vec<PathBuf>,
    pub delivery_method: DeliveryMethod,
    pub scheduled_delay: Option<Duration>,
    pub conditions: Vec<DeliveryCondition>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum MessageType {
    TextLetter,
    VideoRecording,
    AudioMessage,
    EncryptedFilePackage,
    SocialMediaPost,
    EmailSeries,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum DeliveryMethod {
    Email,
    TAMesh,
    PhysicalMail,
    SocialMediaAPI,
    Blockchain,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum DeliveryCondition {
    AfterDate(DateTime<Utc>),
    AfterHeirConfirmation { heir_id: String },
    AfterLegalVerification,
    AfterSpecificEvent { event: String },
}
