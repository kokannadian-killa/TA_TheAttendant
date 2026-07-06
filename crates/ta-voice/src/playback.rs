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
//! Audio playback on a background thread (rodio).

use anyhow::{Context, Result};
use parking_lot::Mutex;
use rodio::{Decoder, OutputStream, Sink};
use std::io::Cursor;
use std::sync::Arc;
use std::thread::{self, JoinHandle};
use std::time::Duration;
use tracing::{debug, warn};

/// Headless CI / broken ALSA can block forever on rodio's default output open.
const PLAYBACK_THREAD_JOIN_TIMEOUT: Duration = Duration::from_secs(2);

enum PlaybackCmd {
    Play(Vec<u8>),
    Stop,
    Shutdown,
}

/// Queues WAV/PCM audio for playback on a dedicated rodio thread.
pub struct AudioPlayer {
    tx: Option<std::sync::mpsc::Sender<PlaybackCmd>>,
    handle: Option<JoinHandle<()>>,
}

impl AudioPlayer {
    pub fn new() -> Result<Self> {
        let (tx, rx) = std::sync::mpsc::channel::<PlaybackCmd>();
        let sink: Arc<Mutex<Option<Sink>>> = Arc::new(Mutex::new(None));

        let handle = thread::Builder::new()
            .name("ta-voice-playback".into())
            .spawn({
                let sink = Arc::clone(&sink);
                move || {
                    if let Err(e) = run_playback_loop(rx, sink) {
                        warn!("playback thread exited: {e:#}");
                    }
                }
            })
            .context("spawn playback thread")?;

        Ok(Self {
            tx: Some(tx),
            handle: Some(handle),
        })
    }

    pub fn play(&self, audio: Vec<u8>) -> Result<()> {
        let tx = self.tx.as_ref().context("playback thread not running")?;
        tx.send(PlaybackCmd::Play(audio))
            .context("send playback command")?;
        Ok(())
    }

    pub fn stop(&self) {
        if let Some(tx) = &self.tx {
            let _ = tx.send(PlaybackCmd::Stop);
        }
    }
}

impl Drop for AudioPlayer {
    fn drop(&mut self) {
        if let Some(tx) = self.tx.take() {
            let _ = tx.send(PlaybackCmd::Shutdown);
        }
        if let Some(handle) = self.handle.take() {
            let deadline = std::time::Instant::now() + PLAYBACK_THREAD_JOIN_TIMEOUT;
            while !handle.is_finished() && std::time::Instant::now() < deadline {
                thread::sleep(Duration::from_millis(10));
            }
            if handle.is_finished() {
                let _ = handle.join();
            } else {
                warn!("playback thread did not exit within {:?}; detaching", PLAYBACK_THREAD_JOIN_TIMEOUT);
            }
        }
    }
}

fn try_default_output_stream() -> Result<(OutputStream, rodio::OutputStreamHandle)> {
  // OutputStream is not Send on ALSA/JACK; open on this (playback) thread only.
  // Headless CI: set TA_VOICE_SKIP_PLAYBACK=1 to skip rodio init entirely.
  if std::env::var_os("TA_VOICE_SKIP_PLAYBACK").is_some() {
    anyhow::bail!("TA_VOICE_SKIP_PLAYBACK set — skipping audio output");
  }
  OutputStream::try_default().map_err(Into::into)
}

fn run_playback_loop(
    rx: std::sync::mpsc::Receiver<PlaybackCmd>,
    sink_slot: Arc<Mutex<Option<Sink>>>,
) -> Result<()> {
    let (_stream, stream_handle) = match try_default_output_stream() {
        Ok(stream) => stream,
        Err(e) => {
            warn!("{e:#}");
            return Ok(());
        }
    };

    for cmd in rx {
        match cmd {
            PlaybackCmd::Play(bytes) => {
                let cursor = Cursor::new(bytes);
                match Decoder::new(cursor) {
                    Ok(source) => {
                        let sink = Sink::try_new(&stream_handle).context("create rodio sink")?;
                        sink.append(source);
                        *sink_slot.lock() = Some(sink);
                        debug!("playback started");
                    }
                    Err(e) => warn!("decode audio failed: {e}"),
                }
            }
            PlaybackCmd::Stop => {
                if let Some(s) = sink_slot.lock().take() {
                    s.stop();
                }
            }
            PlaybackCmd::Shutdown => break,
        }
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn player_thread_starts() {
        // OutputStream may fail on headless CI
        if let Ok(player) = AudioPlayer::new() {
            player.stop();
        }
    }
}
