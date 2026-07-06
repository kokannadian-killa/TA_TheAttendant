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
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::Arc;
use serde::Serialize;
use tauri::{Manager, State};
use ta_core::{
    base_treaty::TreatyLedger, cover_agent::PendingCoverReply, email_batch, jeeves_module_catalog,
    jeeves_sku_for_module, spawn_mesh_core_bridge, Attendant, Context, DeviceType, FamilyRole,
    MockLlmBackend, RawTextMessage, UserEvent,
};
use ta_payment::{ProductType, SecureLicenseManager, SecureLicenseManagerApi};
use tokio::sync::RwLock;

use ta_mesh::{CrewVisit, MeshBackend, PairingSession, SyncPayload};
use x25519_dalek::PublicKey;

mod config;
mod dev_voice;
mod estate_llm;
mod jeeves_loader;
mod purchase_mode;

#[cfg(test)]
mod cp01_smoke;

#[cfg(test)]
mod cp03_smoke;

#[cfg(test)]
mod cp04_smoke;

use config::{load_family_members, load_identity, load_llm_config, mesh_role_label, write_member_id, FamilyMemberConfig, LlmMode};

struct AppState {
    attendant: Arc<Attendant>,
    licenses: Arc<dyn SecureLicenseManagerApi>,
    mesh: Arc<ta_mesh::HouseholdMesh>,
    llm_mode: LlmMode,
    estate_ws_url: Option<String>,
    /// User-enabled modules (runtime toggle; full registration is host-specific).
    active_modules: HashSet<String>,
    /// Estate-side PAKE session for the QR shown in PairingPanel.
    active_pairing: Option<PairingSession>,
}

#[derive(Clone, Serialize)]
struct CoverPendingRecord {
    id: String,
    to: String,
    thread_id: String,
    draft: String,
    queued_at: u64,
}

#[derive(Clone, Serialize)]
struct CrewVisitRecord {
    from_family: String,
    from_user: String,
    message: String,
    direction: String,
    timestamp: u64,
}

#[derive(Serialize)]
struct PairingQrResponse {
    payload_json: String,
    qr_svg: String,
    expires_at: u64,
}

#[derive(Serialize)]
struct PairingCompleteResponse {
    device_id: String,
    device_pubkey_b64: String,
    message: String,
}

#[derive(Serialize)]
struct ChatResponse {
    text: String,
    emotion: String,
    audio_b64: String,
    avatar_packet: serde_json::Value,
    /// Viseme timeline for lip sync during TTS playback (30 fps).
    lip_sync_frames: Option<serde_json::Value>,
    /// Quest completion / streak update from this response (evening debrief, etc.).
    gamification_update: Option<serde_json::Value>,
    /// Current Base Points snapshot after the event.
    gamification: serde_json::Value,
}

fn default_data_dir() -> PathBuf {
    if let Ok(override_dir) = std::env::var("TA_DEVICE_DATA_DIR") {
        let trimmed = override_dir.trim();
        if !trimmed.is_empty() {
            return PathBuf::from(trimmed);
        }
    }
    dirs::home_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join(".ta")
        .join("devices")
        .join("desktop-default")
}

fn main() {
    tauri::Builder::default()
        .setup(|app| {
            let state = tauri::async_runtime::block_on(init_state())
                .expect("failed to initialize T.A. state");
            app.manage(Arc::new(RwLock::new(state)));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            greet,
            get_attendant_status,
            send_text_query,
            send_voice_query,
            voice_ptt_begin,
            voice_ptt_end,
            get_voice_pipeline_status,
            get_avatar_packet,
            trigger_morning_brief,
            trigger_evening_debrief,
            release_the_hounds,
            trigger_red_button,
            get_base_points,
            change_avatar_skin,
            set_avatar_listening,
            get_store_catalog,
            get_licensed_skus,
            purchase_product,
            list_modules,
            get_module_status,
            activate_module,
            get_pairing_qr,
            complete_pairing,
            accept_pairing,
            send_crew_visit,
            list_crew_visits,
            sync_calendar_event,
            get_chat_history,
            get_purchase_mode,
            run_integrity_check,
            get_platform_purchase_stub_message,
            get_base_treaty,
            accept_base_treaty,
            get_gamification_leaderboard,
            fetch_email_batch,
            get_cover_agent_pending,
            approve_cover_reply,
            dismiss_cover_reply,
            complete_quest,
            get_family_role,
            get_device_profile,
            list_family_members,
            switch_family_member,
        ])
        .run(tauri::generate_context!())
        .expect("error while running T.A. application");
}

fn default_license_dir() -> PathBuf {
    if let Ok(override_dir) = std::env::var("TA_LICENSE_DIR") {
        let trimmed = override_dir.trim();
        if !trimmed.is_empty() {
            return PathBuf::from(trimmed);
        }
    }
    dirs::home_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join(".ta")
}

async fn init_state() -> anyhow::Result<AppState> {
    let data_dir = default_data_dir();
    tokio::fs::create_dir_all(&data_dir).await?;

    let license_dir = default_license_dir();
    tokio::fs::create_dir_all(&license_dir).await?;

    let license_manager = SecureLicenseManager::init(license_dir.clone()).await?;
    let licenses: Arc<dyn SecureLicenseManagerApi> = Arc::new(license_manager);

    let estate_id = std::fs::read_to_string(
        dirs::home_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join(".ta/estate/estate_id"),
    )
    .unwrap_or_else(|_| uuid::Uuid::new_v4().to_string());

    let identity = load_identity(&data_dir, &estate_id);

    let mesh = ta_mesh::HouseholdMesh::init_with_role(
        estate_id.clone(),
        "Desktop",
        mesh_role_label(&identity.role),
    )
    .await?;

    let llm_cfg = load_llm_config(&data_dir);
    let llm: Arc<dyn ta_core::LlmBackend> = match llm_cfg.mode {
        LlmMode::Local => Arc::new(MockLlmBackend::new(identity.attendant_name.clone())),
        LlmMode::Estate => Arc::new(estate_llm::EstateWebSocketLlmBackend::new(
            llm_cfg.estate_ws_url.clone(),
            identity.id.clone(),
        )),
    };
    let estate_ws_url = match llm_cfg.mode {
        LlmMode::Estate => Some(llm_cfg.estate_ws_url),
        LlmMode::Local => None,
    };
    let llm_mode = llm_cfg.mode;
    let mesh_backend: Arc<dyn ta_mesh::MeshBackend> = mesh.clone();

    let licensed_skus: Vec<String> = licenses
        .get_licensed_products()
        .await?
        .into_iter()
        .map(|l| l.sku)
        .collect();

    let attendant = build_attendant_for_identity(
        identity,
        &data_dir,
        llm,
        mesh_backend,
        &licensed_skus,
    )
    .await
    .map_err(|e| anyhow::anyhow!(e))?;

    let tamper_db = license_dir.join("licenses.db");
    tokio::spawn(async move {
        let policy = ta_payment::tamper_policy::TamperPolicy::new();
        loop {
            tokio::time::sleep(std::time::Duration::from_secs(300)).await;
            if let Err(err) = policy.run_and_enforce(&tamper_db).await {
                tracing::warn!("tamper policy: {err}");
            }
        }
    });

    let attendant = Arc::new(attendant);

    spawn_mesh_core_bridge(mesh.clone(), attendant.clone());

    Ok(AppState {
        attendant,
        licenses,
        mesh,
        llm_mode,
        estate_ws_url,
        active_modules: HashSet::new(),
        active_pairing: None,
    })
}

type SharedState = Arc<RwLock<AppState>>;

fn now_context() -> Context {
    Context {
        device_type: DeviceType::Desktop,
        location: None,
        time_of_day: chrono::Local::now().time(),
        is_parent_nearby: true,
    }
}

async fn gamification_snapshot(attendant: &Attendant) -> serde_json::Value {
    let game = attendant.gamification.read().await;
    serde_json::json!({
        "points": game.base_points,
        "streak_days": game.streak_days,
        "quests": serde_json::to_value(game.active_quests()).unwrap_or(serde_json::json!([])),
    })
}

async fn response_to_chat(
    resp: ta_core::TAResponse,
    attendant: &Attendant,
) -> Result<ChatResponse, String> {
    use base64::{engine::general_purpose::STANDARD, Engine};
    use ta_core::TAResponse;

    let gamification = gamification_snapshot(attendant).await;

    match resp {
        TAResponse::Full {
            text,
            audio,
            avatar_state,
            emotion,
            gamification_update,
            ..
        } => {
            let avatar_packet = attendant.avatar_packet().await;
            let lip_sync_frames = serde_json::to_value(&avatar_state).ok();
            Ok(ChatResponse {
                text,
                emotion: format!("{:?}", emotion),
                audio_b64: STANDARD.encode(&audio),
                avatar_packet,
                lip_sync_frames,
                gamification_update: gamification_update
                    .map(|g| serde_json::to_value(g).unwrap_or(serde_json::Value::Null)),
                gamification,
            })
        }
        TAResponse::Brief { text } => Ok(ChatResponse {
            text,
            emotion: "Neutral".into(),
            audio_b64: String::new(),
            avatar_packet: attendant.avatar_packet().await,
            lip_sync_frames: None,
            gamification_update: None,
            gamification,
        }),
        TAResponse::UrgentAlert { title, body, .. } => Ok(ChatResponse {
            text: format!("{title}: {body}"),
            emotion: "Urgent".into(),
            audio_b64: String::new(),
            avatar_packet: attendant.avatar_packet().await,
            lip_sync_frames: None,
            gamification_update: None,
            gamification,
        }),
        TAResponse::Ack => Ok(ChatResponse {
            text: "Acknowledged.".into(),
            emotion: "Neutral".into(),
            audio_b64: String::new(),
            avatar_packet: attendant.avatar_packet().await,
            lip_sync_frames: None,
            gamification_update: None,
            gamification,
        }),
    }
}

#[tauri::command]
fn greet(name: &str) -> String {
    format!("Good day, {}! T.A. is at your service.", name)
}

#[tauri::command]
async fn get_attendant_status(state: State<'_, SharedState>) -> Result<String, String> {
    let guard = state.read().await;
    let llm_line = match guard.llm_mode {
        LlmMode::Local => "LLM: local (mock)".into(),
        LlmMode::Estate => format!(
            "LLM: estate ({})",
            guard.estate_ws_url.as_deref().unwrap_or("ws://127.0.0.1:8473/ws")
        ),
    };
    let voice_line = dev_voice::status_line();
    Ok(format!(
        "T.A. {} is online. {}. {}. Mesh peers: {}. Zero-server mode active.",
        guard.attendant.identity.attendant_name,
        llm_line,
        voice_line,
        guard.mesh.peer_count()
    ))
}

#[tauri::command]
async fn send_text_query(text: String, state: State<'_, SharedState>) -> Result<ChatResponse, String> {
    let guard = state.read().await;
    let resp = guard
        .attendant
        .handle_event(UserEvent::TextQuery {
            text,
            context: now_context(),
        })
        .await
        .map_err(|e| e.to_string())?;
    response_to_chat(resp, &guard.attendant).await
}

#[tauri::command]
async fn send_voice_query(
    audio_b64: String,
    state: State<'_, SharedState>,
) -> Result<ChatResponse, String> {
    use base64::{engine::general_purpose::STANDARD, Engine};
    let audio = STANDARD
        .decode(audio_b64)
        .map_err(|e| format!("invalid audio: {e}"))?;
    let guard = state.read().await;
    let resp = guard
        .attendant
        .handle_event(UserEvent::VoiceQuery {
            audio,
            context: now_context(),
        })
        .await
        .map_err(|e| e.to_string())?;
    response_to_chat(resp, &guard.attendant).await
}

/// Push-to-talk: start native mic capture (cpal → whisper path).
#[tauri::command]
async fn voice_ptt_begin(state: State<'_, SharedState>) -> Result<(), String> {
    let guard = state.read().await;
    {
        let mut voice = guard.attendant.voice.write().await;
        voice
            .start_mic_capture()
            .map_err(|e| format!("mic start failed: {e}"))?;
    }
    let mut avatar = guard.attendant.avatar.write().await;
    avatar.set_listening_state();
    Ok(())
}

/// Push-to-talk: stop mic, transcribe via whisper, Piper TTS + visemes, return chat response.
#[tauri::command]
async fn voice_ptt_end(state: State<'_, SharedState>) -> Result<ChatResponse, String> {
    let guard = state.read().await;
    let (pcm, sample_rate) = {
        let mut voice = guard.attendant.voice.write().await;
        voice.stop_mic_capture()
    };
    if pcm.is_empty() {
        return Err("No audio captured — hold Space longer or check mic permissions.".into());
    }
    let text = {
        let voice = guard.attendant.voice.read().await;
        voice
            .transcribe_pcm(pcm, sample_rate)
            .await
            .map_err(|e| format!("transcription failed: {e}"))?
    };
    if text.trim().is_empty() {
        return Err("Could not understand speech — try again.".into());
    }
    let resp = guard
        .attendant
        .handle_event(UserEvent::TextQuery {
            text,
            context: now_context(),
        })
        .await
        .map_err(|e| e.to_string())?;
    response_to_chat(resp, &guard.attendant).await
}

#[derive(Serialize)]
struct VoicePipelineStatus {
    voice_native_build: bool,
    dev_voice: bool,
    whisper_model: bool,
    piper_model: bool,
    whisper_loaded: bool,
    piper_loaded: bool,
}

#[tauri::command]
async fn get_voice_pipeline_status(state: State<'_, SharedState>) -> Result<VoicePipelineStatus, String> {
    let guard = state.read().await;
    let voice = guard.attendant.voice.read().await;
    Ok(VoicePipelineStatus {
        voice_native_build: dev_voice::voice_native_compiled(),
        dev_voice: dev_voice::dev_voice_enabled(),
        whisper_model: voice.stt_model_path.exists(),
        piper_model: voice.tts_model_path.exists(),
        whisper_loaded: voice.native_stt_loaded(),
        piper_loaded: voice.native_tts_loaded(),
    })
}

#[tauri::command]
async fn get_avatar_packet(state: State<'_, SharedState>) -> Result<serde_json::Value, String> {
    let guard = state.read().await;
    Ok(guard.attendant.avatar_packet().await)
}

#[tauri::command]
async fn trigger_morning_brief(state: State<'_, SharedState>) -> Result<ChatResponse, String> {
    let guard = state.read().await;
    let resp = guard
        .attendant
        .handle_event(UserEvent::MorningBrief)
        .await
        .map_err(|e| e.to_string())?;
    response_to_chat(resp, &guard.attendant).await
}

#[tauri::command]
async fn trigger_evening_debrief(state: State<'_, SharedState>) -> Result<ChatResponse, String> {
    let guard = state.read().await;
    let resp = guard
        .attendant
        .handle_event(UserEvent::EveningDebrief)
        .await
        .map_err(|e| e.to_string())?;
    response_to_chat(resp, &guard.attendant).await
}

#[tauri::command]
async fn release_the_hounds(message: String, state: State<'_, SharedState>) -> Result<String, String> {
    let guard = state.read().await;
    guard
        .mesh
        .broadcast(ta_mesh::SyncPayload::ReleaseTheHounds {
            message,
            urgency: "normal".into(),
        })
        .await
        .map_err(|e| e.to_string())?;
    Ok("Release the Hounds broadcast sent to family mesh.".into())
}

#[tauri::command]
async fn trigger_red_button(
    lat: Option<f64>,
    lng: Option<f64>,
    state: State<'_, SharedState>,
) -> Result<String, String> {
    let location = match (lat, lng) {
        (Some(lat), Some(lng)) => Some(ta_core::GeoLocation {
            lat,
            lng,
            accuracy: 10.0,
        }),
        _ => None,
    };
    let guard = state.read().await;
    let resp = guard
        .attendant
        .handle_event(UserEvent::RedButton { location })
        .await
        .map_err(|e| e.to_string())?;
    match resp {
        ta_core::TAResponse::UrgentAlert { title, body, .. } => Ok(format!("{title}: {body}")),
        other => Ok(format!("{other:?}")),
    }
}

#[tauri::command]
async fn get_base_points(state: State<'_, SharedState>) -> Result<serde_json::Value, String> {
    let guard = state.read().await;
    let game = guard.attendant.gamification.read().await;
    Ok(serde_json::json!({
        "points": game.base_points,
        "streaks": { "daily": game.streak_days },
        "quests": game.active_quests(),
        "leaderboard": game.leaderboard_snapshot()
    }))
}

async fn save_treaty_ledger(attendant: &Attendant, data_dir: &PathBuf) -> Result<(), String> {
    let path = data_dir.join("treaty_accepted.json");
    let names = attendant.treaty_ledger.read().await.accepted_names();
    let json = serde_json::to_string_pretty(&names).map_err(|e| e.to_string())?;
    tokio::fs::write(path, json)
        .await
        .map_err(|e| e.to_string())
}

fn cover_pending_to_record(reply: &PendingCoverReply) -> CoverPendingRecord {
    CoverPendingRecord {
        id: reply.id.to_string(),
        to: reply.to.clone(),
        thread_id: reply.thread_id.clone(),
        draft: reply.draft.clone(),
        queued_at: reply.queued_at.timestamp_millis() as u64,
    }
}

#[tauri::command]
async fn get_family_role(state: State<'_, SharedState>) -> Result<String, String> {
    let guard = state.read().await;
    Ok(format!("{:?}", guard.attendant.identity.role))
}

#[tauri::command]
async fn get_device_profile(state: State<'_, SharedState>) -> Result<serde_json::Value, String> {
    let guard = state.read().await;
    let id = &guard.attendant.identity;
    Ok(serde_json::json!({
        "member_id": id.id,
        "name": id.name,
        "attendant_name": id.attendant_name,
        "role": format!("{:?}", id.role),
        "avatar_skin": id.avatar_skin,
        "llm_mode": format!("{:?}", guard.llm_mode),
        "dev_voice_env": dev_voice::dev_voice_enabled(),
        "voice_native": dev_voice::voice_native_compiled(),
    }))
}

async fn seed_teen_cover_demo(attendant: &Attendant) {
    if attendant.identity.role != FamilyRole::Teen {
        return;
    }
    if let Some(ref cover) = attendant.cover_agent {
        if cover.list_pending().await.is_empty() {
            cover
                .queue_draft(
                    &RawTextMessage {
                        from: "+15550199".into(),
                        body: "where are you?".into(),
                        received_at: chrono::Utc::now(),
                        thread_id: "dm-bestie".into(),
                        is_group: false,
                    },
                    "Hey — tied up right now (casual and brief). I'll hit you back soon. (re: where are you?)".into(),
                )
                .await;
        }
    }
}

async fn build_attendant_for_identity(
    identity: ta_core::Identity,
    data_dir: &PathBuf,
    llm: Arc<dyn ta_core::LlmBackend>,
    mesh_backend: Arc<dyn ta_mesh::MeshBackend>,
    licensed_skus: &[String],
) -> Result<Attendant, String> {
    let attendant = Attendant::new(identity, data_dir.clone())
        .await
        .map_err(|e| e.to_string())?
        .with_llm_backend(llm)
        .with_mesh_backend(mesh_backend);
    attendant
        .modules
        .write()
        .await
        .set_licensed_skus(licensed_skus.to_vec());
    attendant.set_licensed_skus(licensed_skus.to_vec()).await;
    seed_teen_cover_demo(&attendant).await;
    Ok(attendant)
}

#[tauri::command]
async fn list_family_members() -> Result<Vec<FamilyMemberConfig>, String> {
    Ok(load_family_members())
}

#[tauri::command]
async fn switch_family_member(
    member_id: String,
    state: State<'_, SharedState>,
) -> Result<serde_json::Value, String> {
    let member_id = member_id.trim().to_string();
    if member_id.is_empty() {
        return Err("member_id cannot be empty".into());
    }

    let roster = load_family_members();
    let member = roster
        .iter()
        .find(|m| m.id == member_id)
        .ok_or_else(|| format!("Unknown member_id: {member_id}"))?;

    let data_dir = default_data_dir();
    write_member_id(&data_dir, &member_id).map_err(|e| e.to_string())?;

    let estate_id = std::fs::read_to_string(
        dirs::home_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join(".ta/estate/estate_id"),
    )
    .unwrap_or_else(|_| uuid::Uuid::new_v4().to_string());

    let identity = load_identity(&data_dir, &estate_id);
    if identity.id != member_id {
        return Err(format!("Failed to load identity for {member_id}"));
    }

    let mut guard = state.write().await;
    let data_dir = default_data_dir();
    let llm: Arc<dyn ta_core::LlmBackend> = match guard.llm_mode {
        LlmMode::Local => Arc::new(MockLlmBackend::new(identity.attendant_name.clone())),
        LlmMode::Estate => Arc::new(estate_llm::EstateWebSocketLlmBackend::new(
            guard
                .estate_ws_url
                .clone()
                .unwrap_or_else(config::default_estate_ws_url),
            identity.id.clone(),
        )),
    };
    let licensed_skus: Vec<String> = guard
        .licenses
        .get_licensed_products()
        .await
        .map_err(|e| e.to_string())?
        .into_iter()
        .map(|l| l.sku)
        .collect();
    let mesh_backend: Arc<dyn ta_mesh::MeshBackend> = guard.mesh.clone();
    let new_attendant = build_attendant_for_identity(
        identity.clone(),
        &data_dir,
        llm,
        mesh_backend,
        &licensed_skus,
    )
    .await?;
    guard.attendant = Arc::new(new_attendant);
    spawn_mesh_core_bridge(guard.mesh.clone(), guard.attendant.clone());

    Ok(serde_json::json!({
        "member_id": identity.id,
        "name": identity.name,
        "attendant_name": identity.attendant_name,
        "role": format!("{:?}", identity.role),
        "message": format!("Switched to {} ({}) — Family/Cover tabs update live.", member.name, member.role),
    }))
}

#[tauri::command]
async fn get_base_treaty(state: State<'_, SharedState>) -> Result<serde_json::Value, String> {
    let guard = state.read().await;
    let name = guard.attendant.identity.name.clone();
    let treaty = guard.attendant.treaty_ledger.read().await;
    Ok(serde_json::json!({
        "text": treaty.document(),
        "accepted": treaty.is_accepted(&name),
        "accepted_by": treaty.accepted_names(),
        "user_name": name,
    }))
}

#[tauri::command]
async fn accept_base_treaty(state: State<'_, SharedState>) -> Result<serde_json::Value, String> {
    let guard = state.read().await;
    let name = guard.attendant.identity.name.clone();
    let user_id = guard.attendant.identity.id.clone();
    {
        let mut treaty = guard.attendant.treaty_ledger.write().await;
        treaty.accept(&name).map_err(|e| e.to_string())?;
    }
    save_treaty_ledger(&guard.attendant, &default_data_dir()).await?;
    let payload = TreatyLedger::mesh_acceptance_payload(&user_id, &name);
    guard
        .mesh
        .broadcast(payload)
        .await
        .map_err(|e| e.to_string())?;
    let accepted_by = guard.attendant.treaty_ledger.read().await.accepted_names();
    Ok(serde_json::json!({
        "accepted": true,
        "accepted_by": accepted_by,
    }))
}

#[tauri::command]
async fn get_gamification_leaderboard(
    state: State<'_, SharedState>,
) -> Result<serde_json::Value, String> {
    let guard = state.read().await;
    let game = guard.attendant.gamification.read().await;
    Ok(serde_json::json!({
        "points": game.base_points,
        "streak_days": game.streak_days,
        "quests": game.active_quests(),
        "leaderboard": game.leaderboard_snapshot(),
        "crew_battle": game.crew_battle_score(),
    }))
}

#[tauri::command]
async fn fetch_email_batch(state: State<'_, SharedState>) -> Result<serde_json::Value, String> {
    let batch = email_batch::run_imap_batch()
        .await
        .map_err(|e| e.to_string())?;

    if batch.emails.is_empty() {
        return Ok(serde_json::json!({
            "email_count": 0,
            "event_count": batch.events.len(),
            "summary": "No new emails. Configure ~/.ta/email.toml for IMAP fetch.",
            "events": batch.events.iter().map(|e| serde_json::json!({
                "summary": e.summary,
                "source": e.source,
            })).collect::<Vec<_>>(),
            "subjects": Vec::<String>::new(),
        }));
    }

    let guard = state.read().await;
    let resp = guard
        .attendant
        .handle_event(UserEvent::EmailBatch(batch.emails.clone()))
        .await
        .map_err(|e| e.to_string())?;

    let summary = match resp {
        ta_core::TAResponse::Brief { text } => text,
        other => format!("Processed {} emails: {other:?}", batch.emails.len()),
    };

    Ok(serde_json::json!({
        "email_count": batch.emails.len(),
        "event_count": batch.events.len(),
        "summary": summary,
        "events": batch.events.iter().map(|e| serde_json::json!({
            "summary": e.summary,
            "source": e.source,
        })).collect::<Vec<_>>(),
        "subjects": batch.emails.iter().map(|e| &e.subject).collect::<Vec<_>>(),
    }))
}

#[tauri::command]
async fn get_cover_agent_pending(
    state: State<'_, SharedState>,
) -> Result<Vec<CoverPendingRecord>, String> {
    let guard = state.read().await;
    let Some(cover) = guard.attendant.cover_agent.as_ref() else {
        return Ok(Vec::new());
    };
    Ok(cover
        .list_pending()
        .await
        .iter()
        .map(cover_pending_to_record)
        .collect())
}

#[tauri::command]
async fn approve_cover_reply(id: String, state: State<'_, SharedState>) -> Result<String, String> {
    let guard = state.read().await;
    let cover = guard
        .attendant
        .cover_agent
        .as_ref()
        .ok_or_else(|| "Cover Agent is only available for teen accounts.".to_string())?;
    let uuid =
        uuid::Uuid::parse_str(&id).map_err(|e| format!("Invalid cover reply id: {e}"))?;
    let reply = cover
        .list_pending()
        .await
        .into_iter()
        .find(|p| p.id == uuid)
        .ok_or_else(|| format!("Pending cover reply not found: {id}"))?;
    cover.approve_and_send(uuid).await.map_err(|e| e.to_string())?;
    Ok(format!("Approved and sent reply to {}.", reply.to))
}

#[tauri::command]
async fn dismiss_cover_reply(id: String, state: State<'_, SharedState>) -> Result<String, String> {
    let guard = state.read().await;
    let cover = guard
        .attendant
        .cover_agent
        .as_ref()
        .ok_or_else(|| "Cover Agent is only available for teen accounts.".to_string())?;
    let uuid =
        uuid::Uuid::parse_str(&id).map_err(|e| format!("Invalid cover reply id: {e}"))?;
    cover.dismiss(uuid).await.map_err(|e| e.to_string())?;
    Ok("Cover reply dismissed.".into())
}

#[tauri::command]
async fn complete_quest(
    quest_id: String,
    state: State<'_, SharedState>,
) -> Result<ChatResponse, String> {
    let guard = state.read().await;
    let resp = guard
        .attendant
        .handle_event(UserEvent::CompleteQuest { quest_id })
        .await
        .map_err(|e| e.to_string())?;
    response_to_chat(resp, &guard.attendant).await
}

const FAMILY_BUNDLE_SKU: &str = "BUNDLE-FAMILY-001";

async fn refresh_licensed_skus(state: &mut AppState) -> Result<(), String> {
    let skus: Vec<String> = state
        .licenses
        .get_licensed_products()
        .await
        .map_err(|e| e.to_string())?
        .into_iter()
        .map(|l| l.sku)
        .collect();
    state
        .attendant
        .modules
        .write()
        .await
        .set_licensed_skus(skus.clone());
    state.attendant.set_licensed_skus(skus).await;
    Ok(())
}

/// Map store SKU to avatar skin folder id (e.g. SKIN-CYBERPUNK-001 → cyberpunk).
pub(crate) fn skin_id_for_sku(sku: &str) -> Option<String> {
    for product in ta_payment::store_catalog::get_all_products() {
        if product.product_type != ProductType::AvatarSkin || product.sku != sku {
            continue;
        }
        let slug = product
            .sku
            .strip_prefix("SKIN-")
            .and_then(|rest| rest.rsplit_once('-'))
            .map(|(name, _)| name.to_lowercase())
            .unwrap_or_else(|| {
                product
                    .name
                    .to_lowercase()
                    .split_whitespace()
                    .next()
                    .unwrap_or("skin")
                    .to_string()
            });
        return Some(slug);
    }
    None
}

pub(crate) fn is_free_avatar_skin(skin_id: &str) -> bool {
    skin_id == "default" || skin_id.ends_with("_default")
}

/// Map a skin folder/id or store SKU to the catalog AvatarSkin SKU.
pub(crate) fn avatar_skin_sku_for_id(skin_id: &str) -> Option<String> {
    let id_lower = skin_id.to_lowercase();
    for product in ta_payment::store_catalog::get_all_products() {
        if product.product_type != ProductType::AvatarSkin {
            continue;
        }
        if product.sku.eq_ignore_ascii_case(skin_id) {
            return Some(product.sku.clone());
        }
        let slug = product
            .sku
            .strip_prefix("SKIN-")
            .and_then(|rest| rest.rsplit_once('-'))
            .map(|(name, _)| name.to_lowercase())
            .unwrap_or_else(|| product.sku.to_lowercase());
        if id_lower == slug
            || id_lower.contains(&slug)
            || id_lower.replace('_', "-") == slug.replace('_', "-")
        {
            return Some(product.sku.clone());
        }
        let name_slug = product
            .name
            .to_lowercase()
            .split_whitespace()
            .next()
            .unwrap_or("")
            .to_string();
        if !name_slug.is_empty() && id_lower.contains(&name_slug) {
            return Some(product.sku.clone());
        }
    }
    None
}

pub(crate) async fn is_avatar_skin_licensed(
    licenses: &dyn SecureLicenseManagerApi,
    skin_id: &str,
) -> Result<bool, String> {
    if is_free_avatar_skin(skin_id) {
        return Ok(true);
    }

    if let Some(sku) = avatar_skin_sku_for_id(skin_id) {
        if licenses.is_licensed(&sku).await.map_err(|e| e.to_string())? {
            return Ok(true);
        }
        if licenses
            .is_licensed(FAMILY_BUNDLE_SKU)
            .await
            .map_err(|e| e.to_string())?
        {
            return Ok(true);
        }
        return Ok(false);
    }

    // Unknown premium skin id — require a direct license on the id itself.
    licenses
        .is_licensed(skin_id)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn change_avatar_skin(skin_id: String, state: State<'_, SharedState>) -> Result<String, String> {
    let guard = state.read().await;
    if !is_avatar_skin_licensed(guard.licenses.as_ref(), &skin_id).await? {
        let sku_hint = avatar_skin_sku_for_id(&skin_id)
            .map(|s| format!(" (SKU: {s})"))
            .unwrap_or_default();
        return Err(format!(
            "Skin '{skin_id}' requires a store license{sku_hint}. Visit the Store tab."
        ));
    }
    let mut avatar = guard.attendant.avatar.write().await;
    avatar.change_skin(&skin_id);
    Ok(format!("Avatar skin changed to: {skin_id}"))
}

#[tauri::command]
async fn set_avatar_listening(
    listening: bool,
    state: State<'_, SharedState>,
) -> Result<(), String> {
    let guard = state.read().await;
    let mut avatar = guard.attendant.avatar.write().await;
    if listening {
        avatar.set_listening_state();
    } else if !avatar.is_speaking {
        avatar.is_listening = false;
    }
    Ok(())
}

#[tauri::command]
async fn get_store_catalog(state: State<'_, SharedState>) -> Result<Vec<serde_json::Value>, String> {
    let guard = state.read().await;
    Ok(guard
        .licenses
        .get_store_catalog()
        .into_iter()
        .map(product_to_json)
        .collect())
}

#[tauri::command]
async fn get_licensed_skus(state: State<'_, SharedState>) -> Result<Vec<String>, String> {
    let guard = state.read().await;
    Ok(guard
        .licenses
        .get_licensed_products()
        .await
        .map_err(|e| e.to_string())?
        .into_iter()
        .map(|l| l.sku)
        .collect())
}

#[tauri::command]
async fn purchase_product(sku: String, state: State<'_, SharedState>) -> Result<serde_json::Value, String> {
    let mut guard = state.write().await;
    let receipt = guard
        .licenses
        .purchase(&sku)
        .await
        .map_err(|e| purchase_mode::friendly_purchase_error(&e.to_string(), &sku))?;
    let license = guard
        .licenses
        .redeem_receipt(receipt)
        .await
        .map_err(|e| purchase_mode::friendly_purchase_error(&e.to_string(), &sku))?;
    refresh_licensed_skus(&mut guard).await?;
    let skin_id = skin_id_for_sku(&sku);
    Ok(serde_json::json!({
        "message": format!(
            "Licensed {} ({}) — bound to this device.",
            license.product_name, license.sku
        ),
        "sku": license.sku,
        "skin_id": skin_id,
    }))
}

async fn licensed_skus_for_state(state: &AppState) -> Result<HashSet<String>, String> {
    Ok(state
        .licenses
        .get_licensed_products()
        .await
        .map_err(|e| e.to_string())?
        .into_iter()
        .map(|l| l.sku)
        .collect())
}

async fn build_module_catalog(state: &AppState) -> Result<Vec<serde_json::Value>, String> {
    let licensed_skus = licensed_skus_for_state(state).await?;
    let registered: std::collections::HashMap<String, _> = state
        .attendant
        .modules
        .read()
        .await
        .list()
        .into_iter()
        .map(|m| (m.id.clone(), m))
        .collect();

    let products: std::collections::HashMap<String, ta_payment::Product> =
        ta_payment::store_catalog::get_all_products()
        .into_iter()
        .map(|p| (p.sku.clone(), p))
        .collect();

    Ok(jeeves_module_catalog()
        .iter()
        .map(|desc| {
            let reg = registered.get(desc.id);
            let product = products.get(desc.sku);
            let licensed = licensed_skus.contains(desc.sku)
                || reg.as_ref().is_some_and(|m| m.licensed);
            let registered_runtime = reg.is_some();
            let active = registered_runtime
                || (licensed && state.active_modules.contains(desc.id));
            let voice_trigger = reg
                .and_then(|m| m.voice_triggers.first().map(|t| t.phrase.clone()))
                .unwrap_or_else(|| jeeves_loader::default_voice_trigger(desc.id).to_string());
            serde_json::json!({
                "id": desc.id,
                "sku": desc.sku,
                "name": reg.map(|m| m.name.as_str()).unwrap_or(desc.name),
                "icon": desc.icon,
                "description": product.map(|p| p.description.as_str()).unwrap_or(""),
                "price_usd": product.map(|p| p.price_usd).unwrap_or(0),
                "voice_trigger": voice_trigger,
                "licensed": licensed,
                "active": active && licensed,
                "registered": registered_runtime,
            })
        })
        .collect())
}

#[tauri::command]
async fn list_modules(state: State<'_, SharedState>) -> Result<Vec<serde_json::Value>, String> {
    let guard = state.read().await;
    build_module_catalog(&guard).await
}

#[tauri::command]
async fn get_module_status(
    module_id: String,
    state: State<'_, SharedState>,
) -> Result<serde_json::Value, String> {
    let guard = state.read().await;
    build_module_catalog(&guard)
        .await?
        .into_iter()
        .find(|m| m.get("id").and_then(|v| v.as_str()) == Some(module_id.as_str()))
        .ok_or_else(|| format!("Unknown module: {module_id}"))
}

#[tauri::command]
async fn activate_module(
    module_id: String,
    active: bool,
    state: State<'_, SharedState>,
) -> Result<String, String> {
    let sku = jeeves_sku_for_module(&module_id).ok_or_else(|| format!("Unknown module: {module_id}"))?;
    let mut guard = state.write().await;

    if active {
        let licensed = licensed_skus_for_state(&guard).await?;
        if !licensed.contains(sku) {
            return Err(format!("Module '{module_id}' is not licensed (SKU: {sku})"));
        }
        if let Some(product) = ta_payment::store_catalog::get_all_products()
            .into_iter()
            .find(|p| p.sku == sku)
        {
            for dep in &product.dependencies {
                if !licensed.contains(dep) {
                    return Err(format!(
                        "Module '{module_id}' requires dependency '{dep}' (not licensed)"
                    ));
                }
            }
        }
        let data_dir = default_data_dir().join("modules").join(&module_id);
        let module = jeeves_loader::load_module(&module_id, data_dir, &licensed)
            .await
            .map_err(|e| format!("Failed to load module: {e}"))?;
        guard.attendant.modules.write().await.register(module);
        guard.active_modules.insert(module_id.clone());
        // #region agent log
        ta_core::debug_log::agent_debug_log(
            "H2",
            "main.rs:activate_module",
            "module_registered",
            serde_json::json!({ "module_id": module_id, "active": true }),
            "post-fix",
        );
        // #endregion
    } else {
        guard.attendant.modules.write().await.unregister(&module_id);
        guard.active_modules.remove(&module_id);
        // #region agent log
        ta_core::debug_log::agent_debug_log(
            "H2",
            "main.rs:activate_module",
            "module_unregistered",
            serde_json::json!({ "module_id": module_id, "active": false }),
            "post-fix",
        );
        // #endregion
    }

    Ok(format!(
        "Module '{module_id}' {}",
        if active { "activated" } else { "deactivated" }
    ))
}

#[tauri::command]
async fn get_pairing_qr(state: State<'_, SharedState>) -> Result<PairingQrResponse, String> {
    let mut guard = state.write().await;
    let session = guard.mesh.begin_pairing().map_err(|e| e.to_string())?;
    let payload_json = session.qr_json().map_err(|e| e.to_string())?;
    let expires_at = session.payload.expires_at;
    let qr_svg = render_pairing_qr_svg(&payload_json).map_err(|e| e.to_string())?;
    guard.active_pairing = Some(session);
    Ok(PairingQrResponse {
        payload_json,
        qr_svg,
        expires_at,
    })
}

#[tauri::command]
async fn complete_pairing(
    qr_json: String,
    state: State<'_, SharedState>,
) -> Result<PairingCompleteResponse, String> {
    let guard = state.write().await;
    let device_id = guard.attendant.identity.id.clone();
    let device_secret = PairingSession::device_ephemeral();
    let device_public = PublicKey::from(&device_secret);

    let completion = PairingSession::complete_from_qr(&qr_json, &device_id, device_secret)
        .map_err(|e| e.to_string())?;
    guard.mesh.set_session_key(completion.session_key);

    let device_pubkey_b64 =
        base64::Engine::encode(&base64::engine::general_purpose::STANDARD, device_public.as_bytes());

    Ok(PairingCompleteResponse {
        device_id,
        device_pubkey_b64,
        message: "PAKE session key derived on this device. Share the device pubkey with the host to finalize.".into(),
    })
}

#[tauri::command]
async fn accept_pairing(
    device_pubkey_b64: String,
    device_id: String,
    state: State<'_, SharedState>,
) -> Result<String, String> {
    let mut guard = state.write().await;
    let session = guard
        .active_pairing
        .take()
        .ok_or_else(|| "No active pairing session — refresh the QR first.".to_string())?;

    let pubkey_bytes = base64::Engine::decode(
        &base64::engine::general_purpose::STANDARD,
        device_pubkey_b64.trim(),
    )
    .map_err(|e| format!("Invalid device pubkey base64: {e}"))?;

    let session_key = session
        .accept_device(&pubkey_bytes, &device_id)
        .map_err(|e| e.to_string())?;
    guard.mesh.set_session_key(session_key);

    Ok(format!("Device '{device_id}' paired. Mesh session key installed on host."))
}

#[tauri::command]
async fn send_crew_visit(
    to_family: String,
    message: String,
    state: State<'_, SharedState>,
) -> Result<String, String> {
    let guard = state.read().await;
    let from_user = guard.attendant.identity.name.clone();
    let from_family = guard.attendant.identity.estate_id.clone();

    guard
        .mesh
        .broadcast(SyncPayload::CrewVisit(CrewVisit {
            from_family: from_family.clone(),
            from_user: from_user.clone(),
            message: message.clone(),
        }))
        .await
        .map_err(|e| e.to_string())?;

    Ok(format!("Crew Visit sent to family '{to_family}' (mesh broadcast)."))
}

#[tauri::command]
async fn list_crew_visits(state: State<'_, SharedState>) -> Result<Vec<CrewVisitRecord>, String> {
    let guard = state.read().await;
    let visits = guard
        .attendant
        .crew_ledger
        .list_visits()
        .map_err(|e| e.to_string())?;
    Ok(visits
        .into_iter()
        .map(|v| CrewVisitRecord {
            from_family: v.from_family,
            from_user: v.from_user,
            message: v.message,
            direction: "incoming".into(),
            timestamp: v.received_at.timestamp_millis() as u64,
        })
        .collect())
}

fn render_pairing_qr_svg(payload_json: &str) -> anyhow::Result<String> {
    use qrcode::render::svg;
    let code = qrcode::QrCode::new(payload_json.as_bytes())?;
    Ok(code
        .render::<svg::Color>()
        .min_dimensions(200, 200)
        .dark_color(svg::Color("#0a0a0f"))
        .light_color(svg::Color("#e8e8f0"))
        .build())
}

#[tauri::command]
async fn sync_calendar_event(
    event_id: String,
    title: String,
    start_ms: i64,
    state: State<'_, SharedState>,
) -> Result<String, String> {
    let guard = state.read().await;
    guard
        .mesh
        .sync_calendar_event(&event_id, &title, start_ms)
        .await
        .map_err(|e| e.to_string())?;
    guard
        .attendant
        .record_calendar_hint(&event_id, &title)
        .await
        .map_err(|e| e.to_string())?;
    Ok(format!("Calendar event '{title}' synced via CRDT."))
}

fn product_to_json(p: ta_payment::Product) -> serde_json::Value {
    let skin_id = if p.product_type == ProductType::AvatarSkin {
        skin_id_for_sku(&p.sku)
    } else {
        None
    };
    serde_json::json!({
        "sku": p.sku,
        "product_type": format!("{:?}", p.product_type),
        "name": p.name,
        "description": p.description,
        "price_usd": p.price_usd,
        "icon": p.icon_url.unwrap_or_else(|| "🛒".into()),
        "skin_id": skin_id,
    })
}

#[derive(Serialize)]
struct IntegrityCheckResponse {
    ok: bool,
    message: String,
}

#[tauri::command]
fn get_purchase_mode() -> purchase_mode::PurchaseMode {
    purchase_mode::get_purchase_mode()
}

#[tauri::command]
fn run_integrity_check() -> IntegrityCheckResponse {
    match ta_payment::run_integrity_checks() {
        Ok(()) => IntegrityCheckResponse {
            ok: true,
            message: "All integrity checks passed.".into(),
        },
        Err(e) => IntegrityCheckResponse {
            ok: false,
            message: e.to_string(),
        },
    }
}

#[tauri::command]
fn get_platform_purchase_stub_message(sku: String) -> String {
    purchase_mode::platform_purchase_stub_message(&sku)
}

/// Parse persisted memory rows into ChatPanel message objects (oldest first, newest last).
pub(crate) fn parse_chat_history_from_memories(memories: &[String]) -> Vec<serde_json::Value> {
    let mut messages = Vec::new();
    // recall_for_query returns newest-first; chat UI expects chronological order.
    for entry in memories.iter().rev() {
        for line in entry.lines() {
            if let Some(text) = line.strip_prefix("User: ") {
                messages.push(serde_json::json!({ "from": "user", "text": text }));
            } else if let Some(text) = line.strip_prefix("Assistant: ") {
                messages.push(serde_json::json!({ "from": "ta", "text": text }));
            }
        }
    }
    messages
}

#[tauri::command]
async fn get_chat_history(state: State<'_, SharedState>) -> Result<Vec<serde_json::Value>, String> {
    let guard = state.read().await;
    let memories = guard
        .attendant
        .memory
        .read()
        .await
        .recall_for_query("User Assistant", 40)
        .await
        .map_err(|e| e.to_string())?;

    Ok(parse_chat_history_from_memories(&memories))
}
