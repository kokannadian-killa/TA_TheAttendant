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
//! T.A. the Attendant - Core Brain
//! 
//! The central intelligence of T.A. Handles:
//! - Personality Engine (Sable, Spark, Vex, Griff)
//! - Memory Ledger (vector search, preferences, inside jokes, history)
//! - Scheduler (CRDT family calendar, conflict detection, auto-scheduling)
//! - Email Parser (IMAP logistics extraction)
//! - Text Monitor (SMS scheduling hints, privacy-respecting)
//! - Call Monitor (known contact detection, voicemail transcription)
//! - Morning Brief & Evening Debrief generation
//! - Kid Gamification (Base Points, streaks, quests, leaderboards)
//! - Cover Agent (teen auto-responses)
//! - Red Button (panic mode)
//! - Smart Home orchestration

use std::collections::HashSet;
use std::path::PathBuf;
use anyhow::Result;
use serde::{Deserialize, Serialize};
use tokio::sync::RwLock;
use std::sync::Arc;

pub mod personality;
pub mod license;
pub mod memory;
pub mod scheduler;
pub mod email_parser;
pub mod email_batch;
pub mod text_monitor;
pub mod text_batch;
pub mod base_treaty;
pub mod call_monitor;
pub mod gamification;
pub mod cover_agent;
pub mod smart_home;
pub mod brief_engine;
pub mod estate;
pub mod module;
pub mod llm;
pub mod debug_log;
pub mod crew_visits;
pub mod mesh_hooks;

pub use crew_visits::CrewVisitLedger;
pub use llm::{LlmBackend, MockLlmBackend};
pub use mesh_hooks::{
    handle_sync_payload, handle_sync_payload_with_treaty, ingest_sync_message,
    ingest_treaty_mesh_payload, spawn_mesh_core_bridge,
};

pub use module::{jeeves_activation_block_reason, jeeves_module_catalog, jeeves_module_dependencies, jeeves_sku_for_module, BASE_STATION_SKU, JeevesModuleDescriptor, ModuleAction, ModuleInfo, ModuleRegistry, TAModule, VoiceTrigger};

/// T.A. - The Attendant. One per family member.
pub struct Attendant {
    pub identity: Identity,
    pub personality: personality::PersonalityEngine,
    pub memory: Arc<RwLock<memory::MemoryLedger>>,
    pub scheduler: scheduler::Scheduler,
    pub crew_ledger: crew_visits::CrewVisitLedger,
    pub gamification: Arc<RwLock<gamification::GamificationEngine>>,
    pub voice: Arc<RwLock<ta_voice::VoicePipeline>>,
    pub avatar: Arc<RwLock<ta_avatar::AvatarState>>,
    pub cover_agent: Option<cover_agent::CoverAgent>, // Only for Teens
    pub treaty_ledger: Arc<RwLock<base_treaty::TreatyLedger>>,
    pub modules: Arc<RwLock<module::ModuleRegistry>>,
    voice_dir: PathBuf,
    llm_backend: Option<Arc<dyn LlmBackend>>,
    mesh_backend: Option<Arc<dyn ta_mesh::MeshBackend>>,
    licensed_skus: Arc<RwLock<HashSet<String>>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Identity {
    pub id: String,           // UUID v4
    pub name: String,         // User's preferred name
    pub attendant_name: String, // "Sable", "Spark", "Vex", "Griff"
    pub role: FamilyRole,
    pub estate_id: String,
    pub avatar_skin: String,  // Current cosmetic skin
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub enum FamilyRole {
    Child,
    Teen,
    Parent,
    Elder,
    Guest,
}

impl Attendant {
    pub async fn new(identity: Identity, data_dir: PathBuf) -> Result<Self> {
        tracing::info!("🎩 Spawning T.A. '{}' for {} ({:?})", 
            identity.attendant_name, identity.name, identity.role);

        let memory = Arc::new(RwLock::new(
            memory::MemoryLedger::open(data_dir.join("memory.db")).await?
        ));

        let personality = personality::PersonalityEngine::load(
            &identity.role,
            &identity.attendant_name,
            data_dir.join("personality"),
            None,
        ).await?;

        let scheduler = scheduler::Scheduler::new(memory.clone()).await?;

        let gamification = Arc::new(RwLock::new(
            gamification::GamificationEngine::new(&identity.role).await?
        ));

        let voice_dir = data_dir.join("voice");
        let voice = Arc::new(RwLock::new(
            ta_voice::VoicePipeline::init(
                voice_dir.clone(),
                &identity.attendant_name
            ).await?
        ));

        let avatar = Arc::new(RwLock::new(
            ta_avatar::AvatarState::new(family_role_to_avatar_hint(&identity.role), &identity.attendant_name)
        ));

        let cover_agent = match identity.role {
            FamilyRole::Teen => Some(cover_agent::CoverAgent::new(memory.clone())),
            _ => None,
        };

        let modules = Arc::new(RwLock::new(module::ModuleRegistry::new()));

        let mut treaty_ledger = base_treaty::TreatyLedger::new();
        let treaty_path = data_dir.join("treaty_accepted.json");
        if let Ok(text) = tokio::fs::read_to_string(&treaty_path).await {
            if let Ok(names) = serde_json::from_str::<Vec<String>>(&text) {
                for name in names {
                    let _ = treaty_ledger.accept(&name);
                }
            }
        }

        Ok(Self {
            identity,
            personality,
            memory,
            scheduler,
            crew_ledger: crew_visits::CrewVisitLedger::new(),
            gamification,
            voice,
            avatar,
            cover_agent,
            treaty_ledger: Arc::new(RwLock::new(treaty_ledger)),
            modules,
            voice_dir,
            llm_backend: None,
            mesh_backend: None,
            licensed_skus: Arc::new(RwLock::new(HashSet::new())),
        })
    }

    /// Sync licensed SKUs from the payment layer (personality/voice/smart-home gates).
    pub async fn set_licensed_skus(&self, skus: impl IntoIterator<Item = impl Into<String>>) {
        let sku_vec: Vec<String> = skus.into_iter().map(|s| s.into()).collect();
        let sku_set: HashSet<String> = sku_vec.iter().cloned().collect();
        {
            let mut guard = self.licensed_skus.write().await;
            *guard = sku_set;
        }
        self.modules.write().await.set_licensed_skus(sku_vec.clone());
        self.voice.read().await.set_licensed_skus(sku_vec);
    }

    pub async fn is_sku_licensed(&self, sku: &str) -> bool {
        let licensed = self.licensed_skus.read().await;
        license::is_sku_licensed(&licensed, sku)
    }

    pub fn with_llm_backend(mut self, backend: Arc<dyn LlmBackend>) -> Self {
        self.llm_backend = Some(backend);
        self
    }

    pub fn with_mesh_backend(mut self, backend: Arc<dyn ta_mesh::MeshBackend>) -> Self {
        self.mesh_backend = Some(backend);
        self
    }

    /// Route a decoded mesh `SyncPayload` into scheduler + crew visit ledger + treaty ledger.
    pub async fn ingest_mesh_payload(&self, payload: ta_mesh::SyncPayload) -> Result<()> {
        let mut treaty = self.treaty_ledger.write().await;
        mesh_hooks::handle_sync_payload_with_treaty(
            &self.scheduler,
            &self.crew_ledger,
            Some(&mut *treaty),
            payload,
        )
        .await
    }

    /// Apply an inbound wire message on the mesh layer and route payload into core.
    pub async fn ingest_mesh_message(
        &self,
        mesh: &ta_mesh::HouseholdMesh,
        msg: ta_mesh::SyncMessage,
    ) -> Result<()> {
        let payload = msg.payload.clone();
        mesh.ingest_sync_message(msg).await?;
        self.ingest_mesh_payload(payload).await
    }

    /// Record a calendar event locally (briefs/scheduler) after mesh CRDT broadcast.
    pub async fn record_calendar_hint(&self, event_id: &str, title: &str) -> Result<()> {
        let hint = memory::SchedulingHint {
            summary: title.to_string(),
            source: format!("calendar:{event_id}"),
        };
        self.scheduler.auto_schedule(&hint).await
    }

    /// Latest avatar render packet for UI polling (30fps target).
    pub async fn avatar_packet(&self) -> serde_json::Value {
        let mut avatar = self.avatar.write().await;
        avatar.update(1.0 / 30.0);
        avatar.to_render_packet()
    }

    /// Main event handler - routes all incoming events
    pub async fn handle_event(&self, event: UserEvent) -> Result<TAResponse> {
        match event {
            UserEvent::ModuleCommand { module_id, payload } => {
                match self
                    .modules
                    .read()
                    .await
                    .handle_module_command(&module_id, payload)
                    .await
                {
                    Ok(Some(response)) => Ok(response),
                    Ok(None) => Ok(TAResponse::Ack),
                    Err(err) => Ok(TAResponse::Brief {
                        text: err.to_string(),
                    }),
                }
            }
            UserEvent::VoiceQuery { audio, context } => {
                self.handle_voice_query(audio, context).await
            }
            UserEvent::TextQuery { text, context } => {
                self.handle_text_query_with_modules(text, context).await
            }
            UserEvent::ScheduleUpdate { delta } => {
                self.scheduler.apply_crdt_delta(delta).await?;
                Ok(TAResponse::Ack)
            }
            UserEvent::EmailBatch(emails) => {
                self.process_emails(emails).await
            }
            UserEvent::TextBatch(messages) => {
                self.process_texts(messages).await
            }
            UserEvent::CallEvent(call) => {
                self.process_call(call).await
            }
            UserEvent::MorningBrief => {
                self.generate_morning_brief().await
            }
            UserEvent::EveningDebrief => {
                self.generate_evening_debrief().await
            }
            UserEvent::RedButton { location } => {
                self.trigger_red_button(location).await
            }
            UserEvent::CompleteQuest { quest_id } => {
                self.complete_quest(quest_id).await
            }
            UserEvent::SmartHomeCommand { device, action } => {
                self.smart_home_command(device, action).await
            }
        }
    }

    async fn handle_text_query(&self, text: String, ctx: Context) -> Result<TAResponse> {
        // 1. Load relevant memory (preferences, past convos, inside jokes)
        let memory = self.memory.read().await;
        let relevant = memory.recall_for_query(&text, 5).await?;
        let preferences = memory.get_preferences().await?;
        drop(memory);

        // 2. Build personality-aware system prompt
        let system_prompt = self.personality.build_system_prompt(&relevant, &preferences);

        // 3. Run local LLM inference (zero-server)
        let llm_response = self.run_llm_inference(&system_prompt, &text).await?;

        // 4. Update memory with this interaction
        let mut memory = self.memory.write().await;
        memory.store_interaction(&text, &llm_response, &ctx).await?;
        drop(memory);

        // 5. Generate voice + avatar visemes
        let voice = self.voice.read().await;
        let (audio_bytes, visemes) = voice.synthesize(&llm_response).await?;
        drop(voice);

        // 6. Update avatar state
        let mut avatar = self.avatar.write().await;
        avatar.set_speaking_state(&visemes);
        avatar.set_emotion(self.personality.detect_emotion(&llm_response));
        drop(avatar);

        // 7. Check for gamification triggers
        if let FamilyRole::Child | FamilyRole::Teen = self.identity.role {
            let mut game = self.gamification.write().await;
            game.record_interaction(&text).await?;
            drop(game);
        }

        let emotion = self.personality.detect_emotion(&llm_response);

        Ok(TAResponse::Full {
            text: llm_response,
            audio: audio_bytes,
            avatar_state: visemes,
            emotion,
            gamification_update: None, // populated if quest completed
        })
    }

    async fn run_llm_inference(&self, system: &str, user: &str) -> Result<String> {
        if let Some(llm) = &self.llm_backend {
            return llm.complete(system, user).await;
        }
        Ok(format!(
            "({}) I heard you say: \"{}\". Full local inference arrives with the Estate LLM engine.",
            self.identity.attendant_name, user
        ))
    }

    async fn handle_voice_query(&self, audio: Vec<u8>, ctx: Context) -> Result<TAResponse> {
        let voice = self.voice.read().await;
        let text = voice.transcribe(&audio).await?;
        drop(voice);
        self.handle_text_query_with_modules(text, ctx).await
    }

    async fn handle_text_query_with_modules(
        &self,
        text: String,
        ctx: Context,
    ) -> Result<TAResponse> {
        let matched = self.modules.read().await.match_voice_trigger(&text);
        // #region agent log
        debug_log::agent_debug_log(
            "H1",
            "lib.rs:handle_text_query_with_modules",
            "voice_route",
            serde_json::json!({
                "matched_module": matched.as_ref().map(|m| m.id().to_string()),
                "text_preview": text.chars().take(80).collect::<String>(),
            }),
            "pre-fix",
        );
        // #endregion
        if let Some(module) = matched {
            let event = UserEvent::TextQuery {
                text: text.clone(),
                context: ctx.clone(),
            };
            if let Some(response) = module.handle_event(&event).await? {
                // #region agent log
                debug_log::agent_debug_log(
                    "H5",
                    "lib.rs:handle_text_query_with_modules",
                    "module_response",
                    serde_json::json!({ "module_id": module.id() }),
                    "pre-fix",
                );
                // #endregion
                return Ok(response);
            }
        }
        // #region agent log
        debug_log::agent_debug_log(
            "H3",
            "lib.rs:handle_text_query_with_modules",
            "fallback_llm",
            serde_json::json!({}),
            "pre-fix",
        );
        // #endregion
        self.handle_text_query(text, ctx).await
    }

    async fn process_emails(&self, emails: Vec<RawEmail>) -> Result<TAResponse> {
        let parser = email_parser::LogisticsParser::new();
        let result =
            email_batch::apply_email_batch(&self.memory, &self.scheduler, &parser, &emails).await?;
        Ok(TAResponse::Brief {
            text: result.summary,
        })
    }

    async fn process_texts(&self, messages: Vec<RawTextMessage>) -> Result<TAResponse> {
        let cover = self.cover_agent.as_ref();
        let result =
            text_batch::apply_text_batch(&self.memory, &self.scheduler, cover, &messages).await?;
        Ok(TAResponse::Brief {
            text: result.summary,
        })
    }

    async fn process_call(&self, call: CallEvent) -> Result<TAResponse> {
        let monitor = call_monitor::CallMonitor::new()
            .with_voice_dir(self.voice_dir.clone());

        if monitor.is_known_contact(&call.number)? {
            if call.missed {
                // Transcribe voicemail locally via whisper.cpp
                let transcription = monitor.transcribe_voicemail(&call.voicemail_path).await?;

                let mut memory = self.memory.write().await;
                memory.store_call_transcription(&call, &transcription).await?;
                drop(memory);

                // Urgency detection
                let urgency = monitor.detect_urgency(&transcription)?;

                return Ok(TAResponse::UrgentAlert {
                    title: format!("Missed call from {}", call.contact_name.unwrap_or_else(|| call.number.clone())),
                    body: transcription,
                    urgency,
                    suggested_action: Some("Call back immediately".into()),
                });
            }
        }

        Ok(TAResponse::Ack)
    }

    async fn generate_morning_brief(&self) -> Result<TAResponse> {
        let brief = brief_engine::MorningBrief::generate(
            &*self.memory.read().await,
            &self.scheduler,
            &self.identity,
        ).await?;

        let voice = self.voice.read().await;
        let (audio, visemes) = voice.synthesize(&brief.to_speech()).await?;
        drop(voice);

        let mut avatar = self.avatar.write().await;
        avatar.set_speaking_state(&visemes);
        avatar.set_emotion(ta_avatar::Emotion::Neutral);
        drop(avatar);

        Ok(TAResponse::Full {
            text: brief.to_speech(),
            audio,
            avatar_state: visemes,
            emotion: ta_avatar::Emotion::Neutral,
            gamification_update: None,
        })
    }

    async fn generate_evening_debrief(&self) -> Result<TAResponse> {
        let debrief = brief_engine::EveningDebrief::generate(
            &*self.memory.read().await,
            &self.scheduler,
            &*self.gamification.read().await,
        ).await?;

        let voice = self.voice.read().await;
        let (audio, visemes) = voice.synthesize(&debrief.to_speech()).await?;
        drop(voice);

        Ok(TAResponse::Full {
            text: debrief.to_speech(),
            audio,
            avatar_state: visemes,
            emotion: ta_avatar::Emotion::Sleepy,
            gamification_update: debrief.streak_updates,
        })
    }

    async fn trigger_red_button(&self, location: Option<GeoLocation>) -> Result<TAResponse> {
        let alert = RedButtonAlert {
            from_user: self.identity.id.clone(),
            from_name: self.identity.name.clone(),
            location: location.clone(),
            timestamp: chrono::Utc::now(),
        };

        if let Some(mesh) = &self.mesh_backend {
            let mesh_alert = ta_mesh::RedButtonAlert {
                from_user: alert.from_user.clone(),
                from_name: alert.from_name.clone(),
                location: location.map(|l| ta_mesh::GeoLocation {
                    lat: l.lat,
                    lng: l.lng,
                    accuracy: l.accuracy,
                }),
                timestamp: alert.timestamp.timestamp() as u64,
            };
            mesh.trigger_red_button(mesh_alert).await?;
        }

        Ok(TAResponse::UrgentAlert {
            title: format!("🚨 RED BUTTON ACTIVATED by {}", self.identity.name),
            body: "Emergency alert sent to all family members.".into(),
            urgency: Urgency::Critical,
            suggested_action: None,
        })
    }

    async fn complete_quest(&self, quest_id: String) -> Result<TAResponse> {
        let mut game = self.gamification.write().await;
        let result = game.complete_quest(&quest_id).await?;
        drop(game);

        let voice = self.voice.read().await;
        let celebration = format!("Quest complete! +{} Base Points! {}", 
            result.points_earned, result.celebration_line);
        let (audio, visemes) = voice.synthesize(&celebration).await?;
        drop(voice);

        Ok(TAResponse::Full {
            text: celebration,
            audio,
            avatar_state: visemes,
            emotion: ta_avatar::Emotion::Celebratory,
            gamification_update: Some(result),
        })
    }

    async fn smart_home_command(&self, device: String, action: String) -> Result<TAResponse> {
        if !self.is_sku_licensed(license::SMART_HOME_SKU).await {
            return Ok(TAResponse::Brief {
                text: format!(
                    "Smart Home commands require license {} (purchase in Store).",
                    license::SMART_HOME_SKU
                ),
            });
        }

        let home = smart_home::SmartHomeController::new();
        home.execute(&device, &action).await?;

        Ok(TAResponse::Brief {
            text: format!("Executed: {} → {}", device, action),
        })
    }
}

// ============== EVENT TYPES ==============

#[derive(Debug, Clone)]
pub enum UserEvent {
    VoiceQuery { audio: Vec<u8>, context: Context },
    TextQuery { text: String, context: Context },
    ScheduleUpdate { delta: Vec<u8> }, // CRDT binary blob
    EmailBatch(Vec<RawEmail>),
    TextBatch(Vec<RawTextMessage>),
    CallEvent(CallEvent),
    MorningBrief,
    EveningDebrief,
    RedButton { location: Option<GeoLocation> },
    CompleteQuest { quest_id: String },
    SmartHomeCommand { device: String, action: String },
    ModuleCommand {
        module_id: String,
        payload: serde_json::Value,
    },
}

#[derive(Debug, Clone)]
pub struct Context {
    pub device_type: DeviceType,
    pub location: Option<String>,
    pub time_of_day: chrono::NaiveTime,
    pub is_parent_nearby: bool, // For kid privacy logic
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum DeviceType {
    Phone,
    Tablet,
    Desktop,
    EstateHub,
    Wearable,
    BaseStation,
}

// ============== RESPONSE TYPES ==============

#[derive(Debug, Clone)]
pub enum TAResponse {
    Ack,
    Brief { text: String },
    Full {
        text: String,
        audio: Vec<u8>,
        avatar_state: Vec<ta_voice::VisemeFrame>,
        emotion: ta_avatar::Emotion,
        gamification_update: Option<gamification::QuestResult>,
    },
    UrgentAlert {
        title: String,
        body: String,
        urgency: Urgency,
        suggested_action: Option<String>,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub enum Urgency {
    Low,
    Medium,
    High,
    Critical,
}

// ============== DATA TYPES ==============

#[derive(Debug, Clone)]
pub struct RawEmail {
    pub from: String,
    pub subject: String,
    pub body_text: String,
    pub received_at: chrono::DateTime<chrono::Utc>,
    pub account: String, // Which email account this came from
}

#[derive(Debug, Clone)]
pub struct RawTextMessage {
    pub from: String,
    pub body: String,
    pub received_at: chrono::DateTime<chrono::Utc>,
    pub thread_id: String,
    pub is_group: bool,
}

#[derive(Debug, Clone)]
pub struct CallEvent {
    pub number: String,
    pub contact_name: Option<String>,
    pub missed: bool,
    pub voicemail_path: Option<PathBuf>,
    pub timestamp: chrono::DateTime<chrono::Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GeoLocation {
    pub lat: f64,
    pub lng: f64,
    pub accuracy: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RedButtonAlert {
    pub from_user: String,
    pub from_name: String,
    pub location: Option<GeoLocation>,
    pub timestamp: chrono::DateTime<chrono::Utc>,
}

fn family_role_to_avatar_hint(role: &FamilyRole) -> ta_avatar::AvatarRoleHint {
    match role {
        FamilyRole::Child => ta_avatar::AvatarRoleHint::Child,
        FamilyRole::Teen => ta_avatar::AvatarRoleHint::Teen,
        FamilyRole::Parent => ta_avatar::AvatarRoleHint::Parent,
        FamilyRole::Elder => ta_avatar::AvatarRoleHint::Elder,
        FamilyRole::Guest => ta_avatar::AvatarRoleHint::Guest,
    }
}
