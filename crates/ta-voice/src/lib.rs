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
//! T.A. Voice Pipeline — STT + TTS + lip sync visemes.
//!
//! STT: whisper.cpp tiny (~39 MB) on-device.
//! TTS: Piper neural voices (~50–100 MB per Attendant).
//! Lip sync: phoneme → viseme mapping at 30 fps (`VisemeFrame::duration_ms ≈ 33.33`).
//!
//! Without the `voice-whisper` feature (default), or when model files are missing,
//! the pipeline uses deterministic mock STT/TTS so the rest of the stack can compile
//! and run in CI. Mock and native paths both emit 30 fps viseme frames for CP-03 lip sync.
//!
//! ## Dev profile (`TA_DEV_VOICE=1`)
//!
//! Enable native voice in the desktop app and dev build script:
//!
//! ```bash
//! export TA_DEV_VOICE=1
//! python3 scripts/build-ta.py --dev
//! ```
//!
//! Test this crate with whisper + Piper directly (requires models under `models/` and
//! `espeak-ng` on PATH):
//!
//! ```bash
//! cargo test -p ta-voice --features voice-whisper
//! ```
//!
//! See [ROADMAP.md CP-02](../../ROADMAP.md#cp-02--voice-round-trip) and
//! [models/whisper/README.md](../../models/whisper/README.md),
//! [models/piper/README.md](../../models/piper/README.md).

mod audio_decode;
mod capture;
mod mock;
mod phoneme;
mod playback;
mod viseme;

#[cfg(feature = "voice-whisper")]
mod whisper_backend;

#[cfg(feature = "voice-whisper")]
mod piper_backend;

pub use capture::MicCapture;
pub use playback::AudioPlayer;
pub use viseme::{PhonemeToVisemeMap, Viseme, VisemeFrame};

use anyhow::Result;
use async_trait::async_trait;
use std::fs::OpenOptions;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use std::collections::HashSet;
use tracing::info;

/// Contract from `docs/contracts/voice.rs`.
#[async_trait]
pub trait VoiceBackend: Send + Sync {
    async fn transcribe(&self, audio: &[u8]) -> Result<String>;
    async fn synthesize(&self, text: &str) -> Result<(Vec<u8>, Vec<VisemeFrame>)>;
    fn map_phonemes_to_visemes(&self, phonemes: &[(String, f32, f32)]) -> Vec<VisemeFrame>;
}

const CP02_DEBUG_LOG: &str =
    "/home/ko/Projects/T.A./ta-the-attendant/.cursor/debug-b38a7b.log";

static CP02_LOG_MUTEX: OnceLock<Mutex<()>> = OnceLock::new();

fn cp02_agent_log(hypothesis_id: &str, location: &str, message: &str, data: serde_json::Value) {
    // #region agent log
    let payload = serde_json::json!({
        "sessionId": "b38a7b",
        "runId": "pre-fix",
        "hypothesisId": hypothesis_id,
        "location": location,
        "message": message,
        "data": data,
        "timestamp": std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_millis() as u64)
            .unwrap_or(0),
    });
    let _guard = CP02_LOG_MUTEX.get_or_init(|| Mutex::new(())).lock().unwrap();
    if let Ok(mut file) = OpenOptions::new()
        .create(true)
        .append(true)
        .open(CP02_DEBUG_LOG)
    {
        let _ = writeln!(file, "{payload}");
    }
    // #endregion
}

pub struct VoicePipeline {
    pub data_dir: PathBuf,
    pub attendant_name: String,
    pub stt_model_path: PathBuf,
    pub tts_model_path: PathBuf,
    pub phoneme_map: PhonemeToVisemeMap,
    pub mic: MicCapture,
    player: parking_lot::Mutex<Option<AudioPlayer>>,
    licensed_skus: parking_lot::RwLock<HashSet<String>>,
    #[cfg(feature = "voice-whisper")]
    whisper: whisper_backend::WhisperBackend,
    #[cfg(feature = "voice-whisper")]
    piper: piper_backend::PiperBackend,
}

impl VoicePipeline {
    pub async fn init(data_dir: PathBuf, attendant_name: &str) -> Result<Self> {
        std::fs::create_dir_all(&data_dir)?;

        let stt_model_path = resolve_stt_model(&data_dir);
        let tts_model_path = resolve_tts_model(&data_dir, attendant_name);

        info!(
            attendant = attendant_name,
            stt = %stt_model_path.display(),
            tts = %tts_model_path.display(),
            whisper_feature = cfg!(feature = "voice-whisper"),
            "voice pipeline init"
        );

        #[cfg(feature = "voice-whisper")]
        let whisper = whisper_backend::WhisperBackend::try_load(&stt_model_path);
        #[cfg(feature = "voice-whisper")]
        let piper = piper_backend::PiperBackend::try_load(&tts_model_path);

        #[cfg(feature = "voice-whisper")]
        let (whisper_loaded, piper_loaded) = (whisper.is_loaded(), piper.is_loaded());
        #[cfg(not(feature = "voice-whisper"))]
        let (whisper_loaded, piper_loaded) = (false, false);

        // #region agent log
        cp02_agent_log(
            "V1",
            "lib.rs:init",
            "voice pipeline init",
            serde_json::json!({
                "attendant": attendant_name,
                "whisper_feature": cfg!(feature = "voice-whisper"),
                "stt_path": stt_model_path.display().to_string(),
                "stt_exists": stt_model_path.exists(),
                "tts_path": tts_model_path.display().to_string(),
                "tts_exists": tts_model_path.exists(),
                "whisper_loaded": whisper_loaded,
                "piper_loaded": piper_loaded,
            }),
        );
        // #endregion

        Ok(Self {
            data_dir: data_dir.clone(),
            attendant_name: attendant_name.to_string(),
            stt_model_path: stt_model_path.clone(),
            tts_model_path,
            phoneme_map: PhonemeToVisemeMap::default(),
            mic: MicCapture::new(),
            player: parking_lot::Mutex::new(None),
            licensed_skus: parking_lot::RwLock::new(HashSet::new()),
            #[cfg(feature = "voice-whisper")]
            whisper,
            #[cfg(feature = "voice-whisper")]
            piper,
        })
    }

    pub fn set_licensed_skus(&self, skus: Vec<String>) {
        *self.licensed_skus.write() = skus.into_iter().collect();
    }

    /// Whether the premium TTS model for this Attendant is licensed on this device.
    pub fn is_premium_voice_licensed(&self) -> bool {
        self.has_premium_voice_license()
    }

    fn has_premium_voice_license(&self) -> bool {
        if std::env::var("TA_DEV_PURCHASES").ok().as_deref() == Some("1") {
            return true;
        }
        let sku = format!(
            "VOICE-{}-PREMIUM",
            self.attendant_name.to_ascii_uppercase()
        );
        self.licensed_skus.read().contains(&sku)
    }

    fn effective_tts_path(&self) -> PathBuf {
        let premium = self
            .data_dir
            .join(format!("models/piper-{}.onnx", self.attendant_name.to_ascii_lowercase()));
        let premium_alt = self.data_dir.join(format!(
            "models/piper-{}-premium.onnx",
            self.attendant_name.to_ascii_lowercase()
        ));
        if (premium_alt.exists() || premium.file_name().map(|n| n.to_string_lossy().contains("premium")).unwrap_or(false))
            && !self.has_premium_voice_license()
        {
            tracing::info!(
                attendant = %self.attendant_name,
                "premium voice pack not licensed — using standard TTS model"
            );
            return resolve_tts_model(&self.data_dir, &self.attendant_name);
        }
        self.tts_model_path.clone()
    }

    pub fn start_listening(&mut self) -> Result<()> {
        self.mic.start()
    }

    pub fn stop_listening(&mut self) -> Vec<u8> {
        self.mic.stop().0
    }

    pub fn play_audio(&self, audio: Vec<u8>) -> Result<()> {
        let mut slot = self.player.lock();
        if slot.is_none() {
            *slot = AudioPlayer::new().ok();
        }
        if let Some(player) = slot.as_ref() {
            player.play(audio)?;
        }
        Ok(())
    }

    pub fn is_running(&self) -> bool {
        self.mic.is_running()
    }

    /// Start native microphone capture (cpal) for push-to-talk.
    pub fn start_mic_capture(&mut self) -> Result<()> {
        self.mic.start()
    }

    /// Stop capture and return PCM16 + sample rate for whisper.
    pub fn stop_mic_capture(&mut self) -> (Vec<u8>, u32) {
        self.mic.stop()
    }

    pub async fn transcribe_pcm(&self, pcm: Vec<u8>, sample_rate: u32) -> Result<String> {
        let normalized = audio_decode::normalize_for_whisper(&pcm, Some(sample_rate))?;
        self.transcribe(&normalized).await
    }

    pub async fn transcribe(&self, audio: &[u8]) -> Result<String> {
        let normalized = audio_decode::normalize_for_whisper(audio, None)?;
        #[cfg(feature = "voice-whisper")]
        {
            if self.stt_model_path.exists() && self.whisper.is_loaded() {
                let text = self.whisper.transcribe(&normalized)?;
                // #region agent log
                cp02_agent_log(
                    "V4",
                    "lib.rs:transcribe",
                    "native whisper path",
                    serde_json::json!({
                        "audio_len": audio.len(),
                        "text_has_mock_marker": text.contains("mock"),
                    }),
                );
                // #endregion
                return Ok(text);
            }
        }
        let text = mock::mock_transcribe(&normalized)?;
        // #region agent log
        cp02_agent_log(
            "V4",
            "lib.rs:transcribe",
            "mock stt path",
            serde_json::json!({
                "whisper_feature": cfg!(feature = "voice-whisper"),
                "stt_exists": self.stt_model_path.exists(),
                "text_has_mock_marker": text.contains("mock"),
            }),
        );
        // #endregion
        Ok(text)
    }

    pub async fn synthesize(&self, text: &str) -> Result<(Vec<u8>, Vec<VisemeFrame>)> {
        let _tts_path = self.effective_tts_path();
        #[cfg(feature = "voice-whisper")]
        {
            if _tts_path.exists() && self.piper.is_loaded() {
                let (audio, visemes) = self.piper.synthesize(text, &self.phoneme_map);
                // #region agent log
                cp02_agent_log(
                    "V4",
                    "lib.rs:synthesize",
                    "native piper path",
                    serde_json::json!({
                        "audio_len": audio.len(),
                        "viseme_count": visemes.len(),
                    }),
                );
                // #endregion
                return Ok((audio, visemes));
            }
        }
        let result = mock::mock_synthesize(text, &self.phoneme_map);
        // #region agent log
        cp02_agent_log(
            "V4",
            "lib.rs:synthesize",
            "mock tts path",
            serde_json::json!({
                "whisper_feature": cfg!(feature = "voice-whisper"),
                "tts_exists": self.tts_model_path.exists(),
                "native_tts_loaded": self.native_tts_loaded(),
            }),
        );
        // #endregion
        Ok(result)
    }

    pub fn map_phonemes_to_visemes(&self, phonemes: &[(String, f32, f32)]) -> Vec<VisemeFrame> {
        self.phoneme_map.map_phonemes(phonemes)
    }

    pub fn models_present(&self) -> bool {
        self.stt_model_path.exists() && self.tts_model_path.exists()
    }

    /// True when Piper ONNX model loaded successfully (`voice-whisper` feature).
    pub fn native_tts_loaded(&self) -> bool {
        #[cfg(feature = "voice-whisper")]
        {
            self.piper.is_loaded()
        }
        #[cfg(not(feature = "voice-whisper"))]
        {
            false
        }
    }

    /// True when whisper.cpp model loaded (`voice-whisper` feature).
    pub fn native_stt_loaded(&self) -> bool {
        #[cfg(feature = "voice-whisper")]
        {
            self.whisper.is_loaded()
        }
        #[cfg(not(feature = "voice-whisper"))]
        {
            false
        }
    }

    /// Full voice round-trip: transcribe PCM audio, then synthesize the transcript.
    pub async fn round_trip(&self, audio: &[u8]) -> Result<(String, Vec<u8>, Vec<VisemeFrame>)> {
        let text = self.transcribe(audio).await?;
        let (out_audio, visemes) = self.synthesize(&text).await?;
        Ok((text, out_audio, visemes))
    }
}

#[async_trait]
impl VoiceBackend for VoicePipeline {
    async fn transcribe(&self, audio: &[u8]) -> Result<String> {
        VoicePipeline::transcribe(self, audio).await
    }

    async fn synthesize(&self, text: &str) -> Result<(Vec<u8>, Vec<VisemeFrame>)> {
        VoicePipeline::synthesize(self, text).await
    }

    fn map_phonemes_to_visemes(&self, phonemes: &[(String, f32, f32)]) -> Vec<VisemeFrame> {
        VoicePipeline::map_phonemes_to_visemes(self, phonemes)
    }
}

fn resolve_stt_model(data_dir: &Path) -> PathBuf {
    let candidates = [
        data_dir.join("models/ggml-tiny.bin"),
        repo_model_path("models/whisper/ggml-tiny.bin"),
        PathBuf::from("models/whisper/ggml-tiny.bin"),
    ];
    candidates
        .into_iter()
        .find(|p| p.exists())
        .unwrap_or_else(|| data_dir.join("models/ggml-tiny.bin"))
}

fn resolve_tts_model(data_dir: &Path, attendant_name: &str) -> PathBuf {
    let slug = attendant_name.to_ascii_lowercase();
    let candidates = [
        data_dir.join(format!("models/piper-{slug}.onnx")),
        repo_model_path(&format!("models/piper/piper-{slug}.onnx")),
        PathBuf::from(format!("models/piper/piper-{slug}.onnx")),
        repo_model_path("models/piper/en_US-lessac-medium.onnx"),
    ];
    candidates
        .into_iter()
        .find(|p| p.exists())
        .unwrap_or_else(|| data_dir.join(format!("models/piper-{slug}.onnx")))
}

fn repo_model_path(relative: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(relative)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::env;

    fn temp_voice_dir() -> PathBuf {
        let dir = env::temp_dir().join(format!("ta-voice-test-{}", uuid_simple()));
        let _ = std::fs::create_dir_all(&dir);
        dir
    }

    fn uuid_simple() -> u64 {
        use std::time::{SystemTime, UNIX_EPOCH};
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos() as u64
    }

    #[tokio::test]
    async fn init_creates_data_dir() {
        let dir = temp_voice_dir();
        let pipeline = VoicePipeline::init(dir.clone(), "Sable").await.unwrap();
        assert_eq!(pipeline.attendant_name, "Sable");
        assert!(dir.exists());
    }

    #[tokio::test]
    async fn mock_transcribe_empty_audio() {
        let dir = temp_voice_dir();
        let pipeline = VoicePipeline::init(dir, "Spark").await.unwrap();
        let text = pipeline.transcribe(&[]).await.unwrap();
        assert!(text.is_empty());
    }

    #[tokio::test]
    async fn mock_transcribe_with_energy() {
        let dir = temp_voice_dir();
        let pipeline = VoicePipeline::init(dir, "Vex").await.unwrap();
        let audio: Vec<u8> = (0..512).map(|i| (i % 256) as u8).collect();
        let text = pipeline.transcribe(&audio).await.unwrap();
        assert!(text.contains("mock"));
    }

    #[tokio::test]
    async fn synthesize_returns_wav_and_visemes() {
        let dir = temp_voice_dir();
        let pipeline = VoicePipeline::init(dir, "Griff").await.unwrap();
        let (audio, visemes) = pipeline.synthesize("Good morning").await.unwrap();
        assert!(audio.starts_with(b"RIFF"));
        assert!(!visemes.is_empty());
    }

    #[test]
    fn map_phonemes_to_visemes_contract() {
        let dir = temp_voice_dir();
        let rt = tokio::runtime::Runtime::new().unwrap();
        let pipeline = rt.block_on(VoicePipeline::init(dir, "Sable")).unwrap();
        let frames = pipeline.map_phonemes_to_visemes(&[
            ("AE".into(), 0.0, 100.0),
            ("T".into(), 100.0, 80.0),
        ]);
        assert!(frames.len() >= 2);
    }

    #[tokio::test]
    async fn voice_backend_trait_object_safe() {
        let dir = temp_voice_dir();
        let pipeline = VoicePipeline::init(dir, "Sable").await.unwrap();
        let backend: &dyn VoiceBackend = &pipeline;
        let audio: Vec<u8> = (0..256).map(|i| (i % 256) as u8).collect();
        let text = backend.transcribe(&audio).await.unwrap();
        assert!(text.contains("mock"));
    }

    #[test]
    fn init_resolves_model_paths() {
        let dir = temp_voice_dir();
        let rt = tokio::runtime::Runtime::new().unwrap();
        let pipeline = rt.block_on(VoicePipeline::init(dir, "Sable")).unwrap();
        assert!(
            pipeline
                .stt_model_path
                .to_string_lossy()
                .contains("ggml-tiny")
        );
        assert!(
            pipeline
                .tts_model_path
                .to_string_lossy()
                .contains("piper-sable")
        );
    }

    #[test]
    fn premium_voice_gate_requires_sku_license() {
        let prior_dev = std::env::var("TA_DEV_PURCHASES").ok();
        std::env::remove_var("TA_DEV_PURCHASES");

        let dir = temp_voice_dir();
        let rt = tokio::runtime::Runtime::new().unwrap();
        let pipeline = rt.block_on(VoicePipeline::init(dir, "Spark")).unwrap();

        assert!(!pipeline.is_premium_voice_licensed());
        pipeline.set_licensed_skus(vec!["VOICE-SPARK-PREMIUM".into()]);
        assert!(pipeline.is_premium_voice_licensed());

        if let Some(v) = prior_dev {
            std::env::set_var("TA_DEV_PURCHASES", v);
        } else {
            std::env::remove_var("TA_DEV_PURCHASES");
        }
    }

    #[test]
    fn resolves_per_attendant_piper_models() {
        let dir = temp_voice_dir();
        let rt = tokio::runtime::Runtime::new().unwrap();
        for name in ["Sable", "Spark", "Vex", "Griff"] {
            let pipeline = rt.block_on(VoicePipeline::init(dir.clone(), name)).unwrap();
            let slug = name.to_ascii_lowercase();
            assert!(
                pipeline
                    .tts_model_path
                    .to_string_lossy()
                    .contains(&format!("piper-{slug}"))
                    || pipeline
                        .tts_model_path
                        .to_string_lossy()
                        .contains("lessac")
            );
        }
    }

    #[tokio::test]
    async fn round_trip_mock_path() {
        let dir = temp_voice_dir();
        let pipeline = VoicePipeline::init(dir, "Spark").await.unwrap();
        let audio: Vec<u8> = (0..1024).map(|i| ((i * 7) % 256) as u8).collect();
        let (text, out_audio, visemes) = pipeline.round_trip(&audio).await.unwrap();
        assert!(text.contains("mock"));
        assert!(out_audio.starts_with(b"RIFF"));
        assert!(!visemes.is_empty());
        assert_visemes_30fps(&visemes);
    }

    #[cfg(feature = "voice-whisper")]
    #[tokio::test]
    async fn synthesize_with_piper_when_models_present() {
        let dir = temp_voice_dir();
        let pipeline = VoicePipeline::init(dir, "Sable").await.unwrap();
        if !pipeline.models_present() || !pipeline.native_tts_loaded() {
            return;
        }

        let (audio, visemes) = pipeline.synthesize("Hello from T.A.").await.unwrap();
        assert!(audio.starts_with(b"RIFF"));
        // Real Piper WAV is much larger than the short mock tone.
        assert!(
            audio.len() > 8_000,
            "expected non-mock Piper audio, got {} bytes",
            audio.len()
        );
        assert!(!visemes.is_empty());
        assert_visemes_30fps(&visemes);
    }

    #[cfg(feature = "voice-whisper")]
    #[tokio::test]
    async fn round_trip_with_models_when_present() {
        let dir = temp_voice_dir();
        let pipeline = VoicePipeline::init(dir, "Griff").await.unwrap();
        if !pipeline.models_present() {
            return;
        }

        // Synthesize first to get plausible PCM for playback-oriented round-trip.
        let phrase = "Good morning";
        let (synth_wav, _) = pipeline.synthesize(phrase).await.unwrap();
        let pcm = wav_data_chunk(&synth_wav);
        let (text, out_audio, visemes) = pipeline.round_trip(&pcm).await.unwrap();
        assert!(out_audio.starts_with(b"RIFF"));
        assert!(!visemes.is_empty());
        assert_visemes_30fps(&visemes);
        // Transcript may be empty on synthetic PCM; synthesis must still succeed.
        let _ = text;
    }

    fn assert_visemes_30fps(visemes: &[VisemeFrame]) {
        let frame_ms = 1000.0 / 30.0;
        for frame in visemes {
            assert!(
                (frame.duration_ms - frame_ms).abs() <= 0.01 || frame.duration_ms < frame_ms,
                "viseme frame duration {} ms (expected ~{frame_ms} ms)",
                frame.duration_ms
            );
        }
    }

    #[cfg(feature = "voice-whisper")]
    fn wav_data_chunk(wav: &[u8]) -> Vec<u8> {
        if wav.len() < 44 {
            return Vec::new();
        }
        wav[44..].to_vec()
    }
}
