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
//! T.A. Estate - The Home Hub Daemon

mod config;
mod llm_engine;
mod mdns_http;
mod mesh_hub;
mod state;

use std::net::SocketAddr;
use std::sync::Arc;
use anyhow::Result;
use axum::extract::ws::{Message, WebSocket};
use axum::extract::{Query, State, WebSocketUpgrade};
use axum::response::{Html, Json, Redirect, Response};
use axum::routing::get;
use axum::Router;
use tower_http::services::ServeDir;
use clap::Parser;
use futures_util::{SinkExt, StreamExt};
use serde::Deserialize;
use mesh_hub::{assert_faraday_isolation, resolve_bind_addr, EstateMeshHub};
use state::EstateState;
use ta_core::{Context, DeviceType, LlmBackend, UserEvent};
use tracing::info;

#[derive(Parser, Debug)]
#[command(name = "ta-estate")]
#[command(about = "T.A. the Attendant - Local AI Home Hub")]
struct Args {
    #[arg(short, long, default_value = "~/.ta/estate")]
    data_dir: String,

    #[arg(short, long, default_value = "0.0.0.0:8473")]
    bind: SocketAddr,

    #[arg(long, default_value = "false")]
    daemon: bool,

    #[arg(long)]
    estate_id: Option<String>,

    #[arg(long, default_value = "false")]
    faraday_test: bool,
}

#[derive(Debug, Deserialize)]
struct UserQuery {
    user_id: String,
}

#[tokio::main]
async fn main() -> Result<()> {
    tracing_subscriber::fmt::init();
    let args = Args::parse();
    let data_dir = shellexpand::full(&args.data_dir)?.into_owned();
    std::fs::create_dir_all(&data_dir)?;

    info!("╔══════════════════════════════════════════════════╗");
    info!("║  T.A. THE ATTENDANT - ESTATE HOME HUB           ║");
    info!("║  Zero Servers. Zero Cloud. Your Home, Your AI.  ║");
    info!("╚══════════════════════════════════════════════════╝");
    info!("Data directory: {}", data_dir);

    if args.faraday_test {
        info!("🛡️ FARADAY MODE: WAN disabled — loopback bind + local mesh only.");
    }

    let bind = resolve_bind_addr(args.bind, args.faraday_test);
    if args.faraday_test && bind != args.bind {
        info!(
            "Faraday: admin API bound to {} (requested {} — WAN not exposed)",
            bind, args.bind
        );
    }
    info!("Web panel: http://{}", bind);

    let estate_id = load_or_create_estate_id(&data_dir, args.estate_id)?;

    let mesh = EstateMeshHub::init(estate_id.clone(), args.faraday_test).await?;
    if args.faraday_test {
        assert_faraday_isolation(bind, &mesh);
        info!(
            "Faraday verified: loopback bind, peer_count={}, local_peer={}",
            mesh.peer_count(),
            mesh.local_peer_id()
        );
    }

    let llm = Arc::new(
        llm_engine::LlmEngine::new(std::path::PathBuf::from(&data_dir).join("models")).await?,
    );
    info!("🧠 LLM engine: {} (loaded={})", llm.model_name(), llm.is_loaded());
    // #region agent log
    {
        use std::fs::OpenOptions;
        use std::io::Write;
        let payload = serde_json::json!({
            "sessionId": "b38a7b",
            "runId": "pre-fix",
            "hypothesisId": "H5",
            "location": "main.rs:startup",
            "message": "estate hub llm startup state",
            "data": {
                "data_dir": data_dir,
                "models_dir": format!("{}/models", data_dir),
                "model_name": llm.model_name(),
                "loaded": llm.is_loaded(),
                "uses_real_inference": llm.uses_real_inference(),
                "llm_llama_feature": cfg!(feature = "llm-llama"),
            },
            "timestamp": std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_millis() as u64)
                .unwrap_or(0),
        });
        if let Ok(mut file) = OpenOptions::new()
            .create(true)
            .append(true)
            .open("/home/ko/Projects/T.A./ta-the-attendant/.cursor/debug-b38a7b.log")
        {
            let _ = writeln!(file, "{payload}");
        }
    }
    // #endregion

    let hub = EstateState::new(
        estate_id.clone(),
        std::path::PathBuf::from(&data_dir),
        mesh,
        args.faraday_test,
        llm.clone(),
        llm.uses_real_inference(),
    )
    .await?;

    for member in hub.configured_family() {
        info!(
            "👤 Family member: {} → {} ({})",
            member.name, member.attendant, member.role
        );
    }

    let static_root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("static");
    let pwa_dir = static_root.join("app");
    let siri_dir = static_root.join("siri");
    if !pwa_dir.exists() {
        tracing::warn!(
            "PWA static dir missing: {} — run `python3 scripts/build-ta.py --estate` to bundle mobile dist",
            pwa_dir.display()
        );
    }

    let app = Router::new()
        .route("/", get(serve_admin_panel))
        .route("/pair", get(serve_pair_page))
        .route("/app", get(|| async { Redirect::permanent("/app/") }))
        .route("/siri", get(|| async { Redirect::permanent("/siri/install.html") }))
        .nest_service(
            "/app",
            ServeDir::new(&pwa_dir).append_index_html_on_directories(true),
        )
        .nest_service("/siri", ServeDir::new(&siri_dir))
        .route("/api/status", get(api_status))
        .route("/api/mesh/peers", get(api_mesh_peers))
        .route("/api/attendants", get(api_attendants))
        .route("/api/brief/morning", get(api_morning_brief))
        .route("/api/brief/evening", get(api_evening_brief))
        .route("/api/models", get(api_models))
        .route("/api/pairing/qr", get(api_pairing_qr))
        .route("/ws", get(websocket_handler))
        .with_state(hub);

    if !args.faraday_test {
        if let Err(e) = mdns_http::HttpMdnsAdvertiser::start(bind.port()) {
            tracing::warn!("HTTP mDNS registration failed: {e}");
        }
    }

    let listener = tokio::net::TcpListener::bind(bind).await?;
    info!("🏠 Estate hub online at http://{}", bind);
    info!("📱 Pair new devices: http://{}/pair", bind);
    info!("📲 AURA PWA (iOS Add to Home Screen): http://{}/app/", bind);
    info!("🎙️ Siri shortcut install: http://{}/siri/install.html", bind);

    axum::serve(listener, app).await?;
    Ok(())
}

fn load_or_create_estate_id(data_dir: &str, override_id: Option<String>) -> Result<String> {
    let id_path = std::path::Path::new(data_dir).join("estate_id");
    if let Some(id) = override_id {
        std::fs::write(&id_path, &id)?;
        return Ok(id);
    }
    if id_path.exists() {
        return Ok(std::fs::read_to_string(&id_path)?.trim().to_string());
    }
    let id = uuid::Uuid::new_v4().to_string();
    std::fs::write(&id_path, &id)?;
    info!("🏠 Generated new estate ID: {}", id);
    Ok(id)
}

async fn serve_admin_panel() -> Html<String> {
    Html(
        r#"<!DOCTYPE html>
<html>
<head><title>T.A. Estate - Admin</title></head>
<body style="font-family:system-ui;background:#0a0a0f;color:#e0e0e0;padding:2rem;">
<h1>🏠 T.A. Estate is Online</h1>
<p>Zero-server household AI hub.</p>
<p>Status: <span id="status">Loading...</span></p>
<p>Peers: <span id="peers">—</span></p>
<p>Models: <span id="models">—</span></p>
<p><a href="/pair" style="color:#00ff88">Pair a new device →</a></p>
<p><a href="/app/" style="color:#00ff88">Open AURA mobile PWA →</a></p>
<p><a href="/siri/install.html" style="color:#00ff88">Install Siri shortcut (ask AURA) →</a></p>
<script>
Promise.all([
  fetch('/api/status').then(r=>r.json()),
  fetch('/api/mesh/peers').then(r=>r.json()),
  fetch('/api/models').then(r=>r.json()),
]).then(([s,p,m])=>{
  document.getElementById('status').textContent = s.status + ' (v' + s.version + ')';
  document.getElementById('peers').textContent = p.peer_count + ' connected' + (p.faraday_mode ? ' (faraday)' : '');
  document.getElementById('models').textContent = m.llm_model;
});
</script>
</body>
</html>"#
            .to_string(),
    )
}

async fn serve_pair_page() -> Html<String> {
    Html(
        r#"<!DOCTYPE html>
<html>
<head><title>Pair Device - T.A. Estate</title></head>
<body style="font-family:system-ui;background:#0a0a0f;color:#e0e0e0;padding:2rem;text-align:center;">
<h1>📱 Pair New Device</h1>
<p>Scan this QR code from the T.A. desktop or mobile app.</p>
<pre id="qr" style="background:#1a1a2e;padding:1rem;border-radius:8px;display:inline-block;"></pre>
<script>
fetch('/api/pairing/qr').then(r=>r.json()).then(d=>{
  document.getElementById('qr').textContent = JSON.stringify(d, null, 2);
});
</script>
</body>
</html>"#
            .to_string(),
    )
}

async fn api_status() -> Json<serde_json::Value> {
    Json(serde_json::json!({
        "status": "online",
        "product": "T.A. the Attendant",
        "version": env!("CARGO_PKG_VERSION"),
        "serverless": true,
        "faraday_capable": true,
        "timestamp": chrono::Utc::now().to_rfc3339()
    }))
}

async fn api_mesh_peers(State(hub): State<Arc<EstateState>>) -> Json<serde_json::Value> {
    let peer_count = if hub.faraday_test {
        0
    } else {
        hub.mesh.peer_count()
    };
    Json(serde_json::json!({
        "peers": hub.mesh.peers_json(),
        "peer_count": peer_count,
        "mesh_active": !hub.faraday_test,
        "faraday_mode": hub.faraday_test,
        "local_peer_id": hub.mesh.local_peer_id(),
     }))
}

async fn api_attendants(State(hub): State<Arc<EstateState>>) -> Json<serde_json::Value> {
    Json(serde_json::json!({
        "attendants": hub.list_attendants().await,
        "count": hub.configured_family().len(),
    }))
}

async fn api_morning_brief(
    State(hub): State<Arc<EstateState>>,
    Query(query): Query<UserQuery>,
) -> Json<serde_json::Value> {
    match run_brief(&hub, &query.user_id, UserEvent::MorningBrief).await {
        Ok(response) => Json(response),
        Err(error) => Json(serde_json::json!({ "error": error.to_string() })),
    }
}

async fn api_evening_brief(
    State(hub): State<Arc<EstateState>>,
    Query(query): Query<UserQuery>,
) -> Json<serde_json::Value> {
    match run_brief(&hub, &query.user_id, UserEvent::EveningDebrief).await {
        Ok(response) => Json(response),
        Err(error) => Json(serde_json::json!({ "error": error.to_string() })),
    }
}

async fn api_models(State(hub): State<Arc<EstateState>>) -> Json<serde_json::Value> {
    Json(serde_json::json!({
        "llm_model": hub.llm.model_name(),
        "llm_loaded": hub.llm.is_loaded(),
        "uses_real_inference": hub.uses_real_inference(),
        "voice_models": ["piper-mock"],
        "avatar_skins": ["default"]
    }))
}

async fn api_pairing_qr(State(hub): State<Arc<EstateState>>) -> Json<serde_json::Value> {
    let session = hub.mesh.begin_pairing().unwrap_or_else(|e| {
        tracing::warn!("pairing session error: {e}");
        ta_mesh::PairingSession::begin(&hub.estate_id).unwrap()
    });
    Json(serde_json::json!({
        "estate_id": hub.estate_id,
        "pairing": session.qr_json().unwrap_or_default(),
        "expires_in_secs": 300
    }))
}

async fn websocket_handler(
    ws: WebSocketUpgrade,
    State(hub): State<Arc<EstateState>>,
) -> Response {
    ws.on_upgrade(move |socket| handle_socket(socket, hub))
}

async fn handle_socket(socket: WebSocket, hub: Arc<EstateState>) {
    let (mut sender, mut receiver) = socket.split();

    while let Some(Ok(msg)) = receiver.next().await {
        let Message::Text(text) = msg else { continue };

        let reply = match handle_ws_message(&hub, &text).await {
            Ok(r) => r,
            Err(e) => serde_json::json!({ "error": e.to_string() }),
        };

        if sender
            .send(Message::Text(reply.to_string()))
            .await
            .is_err()
        {
            break;
        }
    }
}

async fn handle_ws_message(hub: &Arc<EstateState>, text: &str) -> Result<serde_json::Value> {
    let req: serde_json::Value = serde_json::from_str(text)?;
    let user_id = req
        .get("user_id")
        .and_then(|v| v.as_str())
        .unwrap_or("default");

    if let Some(msg_type) = req.get("type").and_then(|v| v.as_str()) {
        match msg_type {
            "morning_brief" => {
                return run_brief(hub, user_id, UserEvent::MorningBrief).await;
            }
            "evening_debrief" | "evening_brief" => {
                return run_brief(hub, user_id, UserEvent::EveningDebrief).await;
            }
            "text" => {
                if let Some(query) = req.get("text").and_then(|v| v.as_str()) {
                    return run_text_query(hub, user_id, query).await;
                }
            }
            _ => {}
        }
    }

    if let Some(query) = req.get("text").and_then(|v| v.as_str()) {
        return run_text_query(hub, user_id, query).await;
    }

    Ok(serde_json::json!({ "error": "unknown message format" }))
}

async fn run_text_query(
    hub: &Arc<EstateState>,
    user_id: &str,
    query: &str,
) -> Result<serde_json::Value> {
    let attendant = hub.attendant_for_user(user_id).await?;
    let ctx = Context {
        device_type: DeviceType::EstateHub,
        location: None,
        time_of_day: chrono::Local::now().time(),
        is_parent_nearby: true,
    };
    let event = UserEvent::TextQuery {
        text: query.to_string(),
        context: ctx,
    };
    Ok(ta_response_to_json(attendant.handle_event(event).await?))
}

async fn run_brief(
    hub: &Arc<EstateState>,
    user_id: &str,
    event: UserEvent,
) -> Result<serde_json::Value> {
    let attendant = hub.attendant_for_user(user_id).await?;
    Ok(ta_response_to_json(attendant.handle_event(event).await?))
}

fn ta_response_to_json(response: ta_core::TAResponse) -> serde_json::Value {
    use ta_core::TAResponse;
    match response {
        TAResponse::Ack => serde_json::json!({ "type": "ack" }),
        TAResponse::Brief { text } => serde_json::json!({ "type": "brief", "text": text }),
        TAResponse::Full {
            text,
            audio,
            avatar_state,
            emotion,
            gamification_update,
        } => serde_json::json!({
            "type": "full",
            "text": text,
            "audio_b64": base64_encode(&audio),
            "viseme_count": avatar_state.len(),
            "emotion": format!("{:?}", emotion),
            "gamification_update": gamification_update,
        }),
        TAResponse::UrgentAlert {
            title,
            body,
            urgency,
            suggested_action,
        } => serde_json::json!({
            "type": "urgent",
            "title": title,
            "body": body,
            "urgency": format!("{:?}", urgency),
            "suggested_action": suggested_action,
        }),
    }
}

fn base64_encode(data: &[u8]) -> String {
    use std::fmt::Write;
    let mut out = String::new();
    for byte in data {
        write!(out, "{:02x}", byte).ok();
    }
    if out.is_empty() && !data.is_empty() {
        return String::from_utf8_lossy(data).to_string();
    }
    out
}
