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
//! P2P Video Calls — WebRTC stub interface.
//!
//! Full WebRTC integration is deferred: the `webrtc` crate pulls a heavy native
//! dependency tree. Signaling, media, recording, and transcription hooks are
//! defined here so the Silo can reserve rooms and audit calls today.

use std::collections::HashMap;
use std::path::PathBuf;

use anyhow::Result;
use async_trait::async_trait;
use serde::{Deserialize, Serialize};

/// WebRTC session contract — implement when enabling the `webrtc` dependency.
#[async_trait]
pub trait WebRtcSession: Send + Sync {
    async fn connect_peer(&mut self, participant_id: &str) -> Result<()>;
    async fn disconnect_peer(&mut self, participant_id: &str) -> Result<()>;
    async fn start_local_capture(&mut self) -> Result<()>;
    async fn stop_local_capture(&mut self) -> Result<()>;
}

/// Placeholder session until WebRTC is wired up.
pub struct StubWebRtcSession {
    room_id: String,
    connected: Vec<String>,
}

impl StubWebRtcSession {
    pub fn new(room_id: impl Into<String>) -> Self {
        Self {
            room_id: room_id.into(),
            connected: Vec::new(),
        }
    }
}

#[async_trait]
impl WebRtcSession for StubWebRtcSession {
    async fn connect_peer(&mut self, participant_id: &str) -> Result<()> {
        tracing::debug!(
            room_id = %self.room_id,
            participant = participant_id,
            "TODO: establish WebRTC peer connection over silo mesh data channel"
        );
        self.connected.push(participant_id.to_string());
        Ok(())
    }

    async fn disconnect_peer(&mut self, participant_id: &str) -> Result<()> {
        self.connected.retain(|p| p != participant_id);
        Ok(())
    }

    async fn start_local_capture(&mut self) -> Result<()> {
        tracing::debug!(
            room_id = %self.room_id,
            "TODO: attach local camera/microphone via webrtc crate"
        );
        Ok(())
    }

    async fn stop_local_capture(&mut self) -> Result<()> {
        Ok(())
    }
}

pub struct VideoEngine {
    active_rooms: HashMap<String, CallRoom>,
    sessions: HashMap<String, StubWebRtcSession>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CallRoom {
    pub id: String,
    pub participants: Vec<String>,
    pub started_at: chrono::DateTime<chrono::Utc>,
    pub screen_sharing: Option<String>,
    pub is_recorded: bool,
    pub recording_path: Option<PathBuf>,
    pub is_transcribed: bool,
    pub transcription_path: Option<PathBuf>,
    pub encryption_verified: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Participant {
    pub user_id: String,
    pub display_name: String,
    pub video_enabled: bool,
    pub audio_enabled: bool,
    pub screen_sharing: bool,
    pub connection_quality: ConnectionQuality,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ConnectionQuality {
    Excellent,
    Good,
    Fair,
    Poor,
    Disconnected,
}

impl VideoEngine {
    pub async fn new() -> Result<Self> {
        Ok(Self {
            active_rooms: HashMap::new(),
            sessions: HashMap::new(),
        })
    }

    pub async fn create_room(&mut self, room_id: String, participants: Vec<String>) -> Result<CallRoom> {
        let room = CallRoom {
            id: room_id.clone(),
            participants: participants.clone(),
            started_at: chrono::Utc::now(),
            screen_sharing: None,
            is_recorded: false,
            recording_path: None,
            is_transcribed: false,
            transcription_path: None,
            encryption_verified: true,
        };

        let mut session = StubWebRtcSession::new(&room_id);
        for participant in &participants {
            session.connect_peer(participant).await?;
        }
        session.start_local_capture().await?;

        self.sessions.insert(room_id.clone(), session);
        self.active_rooms.insert(room_id.clone(), room.clone());
        Ok(room)
    }

    pub async fn start_recording(&mut self, room_id: &str) -> Result<()> {
        let room = self
            .active_rooms
            .get_mut(room_id)
            .ok_or_else(|| anyhow::anyhow!("Room not found"))?;

        room.is_recorded = true;
        room.recording_path = Some(PathBuf::from(format!(
            "/tmp/silo-recording-{room_id}.webm"
        )));
        tracing::debug!(
            room_id,
            "TODO: record WebRTC composite stream to local file via webrtc crate"
        );
        Ok(())
    }

    pub async fn start_transcription(&mut self, room_id: &str) -> Result<()> {
        let room = self
            .active_rooms
            .get_mut(room_id)
            .ok_or_else(|| anyhow::anyhow!("Room not found"))?;

        room.is_transcribed = true;
        room.transcription_path = Some(PathBuf::from(format!(
            "/tmp/silo-transcript-{room_id}.txt"
        )));
        tracing::debug!(
            room_id,
            "TODO: pipe local audio to whisper.cpp for on-device transcription"
        );
        Ok(())
    }

    pub async fn end_call(&mut self, room_id: &str) -> Result<CallSummary> {
        if let Some(session) = self.sessions.remove(room_id) {
            for participant in &session.connected {
                let _ = participant;
            }
        }

        let room = self
            .active_rooms
            .remove(room_id)
            .ok_or_else(|| anyhow::anyhow!("Room not found"))?;

        let duration = chrono::Utc::now() - room.started_at;

        Ok(CallSummary {
            room_id: room.id,
            duration,
            participants: room.participants.len(),
            was_recorded: room.is_recorded,
            recording_path: room.recording_path,
            transcription_path: room.transcription_path,
        })
    }
}

#[derive(Debug, Clone)]
pub struct CallSummary {
    pub room_id: String,
    pub duration: chrono::Duration,
    pub participants: usize,
    pub was_recorded: bool,
    pub recording_path: Option<PathBuf>,
    pub transcription_path: Option<PathBuf>,
}
