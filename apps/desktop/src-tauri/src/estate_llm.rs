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
//! Estate hub WebSocket client implementing `ta_core::LlmBackend`.

use anyhow::{Context, Result};
use async_trait::async_trait;
use futures_util::{SinkExt, StreamExt};
use tokio_tungstenite::connect_async;
use tokio_tungstenite::tungstenite::Message;

pub struct EstateWebSocketLlmBackend {
    ws_url: String,
    user_id: String,
}

impl EstateWebSocketLlmBackend {
    pub fn new(ws_url: impl Into<String>, user_id: impl Into<String>) -> Self {
        Self {
            ws_url: ws_url.into(),
            user_id: user_id.into(),
        }
    }

    /// Estate family config uses member ids (`sable`, `spark`, …); desktop device id is aliased.
    fn estate_user_id(&self) -> &str {
        match self.user_id.as_str() {
            "desktop-default" => "default",
            other => other,
        }
    }
}

#[async_trait]
impl ta_core::LlmBackend for EstateWebSocketLlmBackend {
    async fn complete(&self, _system: &str, user: &str) -> Result<String> {
        let (ws_stream, _) = connect_async(&self.ws_url)
            .await
            .with_context(|| format!("connect to estate websocket at {}", self.ws_url))?;

        let (mut write, mut read) = ws_stream.split();

        let payload = serde_json::json!({
            "type": "text",
            "text": user,
            "user_id": self.estate_user_id(),
        });

        write
            .send(Message::Text(payload.to_string()))
            .await
            .context("send text query to estate")?;

        while let Some(msg) = read.next().await {
            let msg = msg.context("estate websocket read")?;
            if let Message::Text(text) = msg {
                return parse_estate_response(&text);
            }
        }

        anyhow::bail!("estate websocket closed without a reply")
    }

    fn model_name(&self) -> &str {
        "estate-remote"
    }

    fn is_loaded(&self) -> bool {
        true
    }
}

fn parse_estate_response(text: &str) -> Result<String> {
    let v: serde_json::Value =
        serde_json::from_str(text).context("parse estate websocket JSON")?;

    if let Some(err) = v.get("error").and_then(|e| e.as_str()) {
        anyhow::bail!("estate error: {err}");
    }

    match v.get("type").and_then(|t| t.as_str()) {
        Some("full") | Some("brief") => v
            .get("text")
            .and_then(|t| t.as_str())
            .map(|s| s.to_string())
            .ok_or_else(|| anyhow::anyhow!("estate response missing text field")),
        Some("urgent") => {
            let title = v.get("title").and_then(|t| t.as_str()).unwrap_or("Alert");
            let body = v.get("body").and_then(|t| t.as_str()).unwrap_or("");
            Ok(format!("{title}: {body}"))
        }
        Some("ack") => Ok("Acknowledged.".into()),
        _ => {
            if let Some(t) = v.get("text").and_then(|t| t.as_str()) {
                return Ok(t.to_string());
            }
            anyhow::bail!("unexpected estate response: {text}")
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_desktop_device_id_to_estate_default() {
        let backend = EstateWebSocketLlmBackend::new("ws://127.0.0.1:8473/ws", "desktop-default");
        assert_eq!(backend.estate_user_id(), "default");
    }

    #[test]
    fn parses_full_response() {
        let text = parse_estate_response(r#"{"type":"full","text":"Hello from estate"}"#).unwrap();
        assert_eq!(text, "Hello from estate");
    }

    #[test]
    fn parses_error_response() {
        let err = parse_estate_response(r#"{"error":"model not loaded"}"#).unwrap_err();
        assert!(err.to_string().contains("model not loaded"));
    }
}
