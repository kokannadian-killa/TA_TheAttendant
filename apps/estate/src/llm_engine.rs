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
//! Estate LLM engine — implements `ta_core::llm::LlmBackend`.
//!
//! Feature `llm-llama` enables real GGUF via llama.cpp (Estate-only).
//! Default build uses mock inference so CI and dev machines stay lightweight.

use anyhow::Result;
use async_trait::async_trait;
use std::fs::OpenOptions;
use std::io::Write;
use std::path::PathBuf;

#[cfg(feature = "llm-llama")]
use anyhow::Context;
#[cfg(feature = "llm-llama")]
use std::path::Path;
use std::sync::{Arc, Mutex, OnceLock, RwLock};
use ta_core::llm::LlmBackend;

/// Minimum context window per `.cursorrules` (4096 tokens).
#[cfg(feature = "llm-llama")]
pub const MIN_CONTEXT_TOKENS: u32 = 4096;

/// Preferred GGUF quantization tag.
pub const PREFERRED_QUANT: &str = "Q4_K_M";

/// Max tokens to generate per completion.
#[cfg(feature = "llm-llama")]
const MAX_GENERATION_TOKENS: usize = 512;

const B1_DEBUG_LOG: &str =
    "/home/ko/Projects/T.A./ta-the-attendant/.cursor/debug-b38a7b.log";

static B1_LOG_MUTEX: OnceLock<Mutex<()>> = OnceLock::new();

fn b1_agent_log(hypothesis_id: &str, location: &str, message: &str, data: serde_json::Value) {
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
    let _guard = B1_LOG_MUTEX.get_or_init(|| Mutex::new(())).lock().unwrap();
    if let Ok(mut file) = OpenOptions::new()
        .create(true)
        .append(true)
        .open(B1_DEBUG_LOG)
    {
        let _ = writeln!(file, "{payload}");
    }
    // #endregion
}

pub struct LlmEngine {
    models_dir: PathBuf,
    model_name: Arc<str>,
    /// Engine initialized and ready to serve (mock or real).
    loaded: RwLock<bool>,
    /// True when a GGUF model is loaded with `llm-llama` feature.
    real_model: RwLock<bool>,
    #[cfg(feature = "llm-llama")]
    llama: RwLock<Option<Arc<LlamaRuntime>>>,
}

#[cfg(feature = "llm-llama")]
struct LlamaRuntime {
    backend: llama_cpp_2::llama_backend::LlamaBackend,
    model: llama_cpp_2::model::LlamaModel,
}

impl LlmEngine {
    pub async fn new(models_dir: PathBuf) -> Result<Self> {
        tokio::fs::create_dir_all(&models_dir).await?;
        let mut engine = Self {
            models_dir,
            model_name: Arc::from("mock-estate-7b"),
            loaded: RwLock::new(false),
            real_model: RwLock::new(false),
            #[cfg(feature = "llm-llama")]
            llama: RwLock::new(None),
        };
        engine.try_load_gguf().await?;
        // #region agent log
        b1_agent_log(
            "H1",
            "llm_engine.rs:new",
            "engine initialized",
            serde_json::json!({
                "models_dir": engine.models_dir.display().to_string(),
                "llm_llama_feature": cfg!(feature = "llm-llama"),
                "model_name": engine.model_name.as_ref(),
                "loaded": engine.is_loaded(),
                "uses_real_inference": engine.uses_real_inference(),
            }),
        );
        // #endregion
        Ok(engine)
    }

    /// Returns true when inference uses a loaded GGUF model (not mock).
    pub fn uses_real_inference(&self) -> bool {
        *self.real_model.read().unwrap()
    }

    async fn try_load_gguf(&mut self) -> Result<()> {
        let gguf_path = self.find_gguf_model().await?;
        // #region agent log
        b1_agent_log(
            "H2",
            "llm_engine.rs:try_load_gguf",
            "gguf discovery result",
            serde_json::json!({
                "models_dir": self.models_dir.display().to_string(),
                "gguf_found": gguf_path.as_ref().map(|p| p.display().to_string()),
                "llm_llama_feature": cfg!(feature = "llm-llama"),
            }),
        );
        // #endregion

        let Some(path) = gguf_path else {
            tracing::info!(
                "LLM: no GGUF in {} — using mock inference",
                self.models_dir.display()
            );
            *self.loaded.write().unwrap() = true;
            return Ok(());
        };

        #[cfg(feature = "llm-llama")]
        {
            tracing::info!("LLM: loading GGUF model at {}", path.display());
            let load_result = tokio::task::spawn_blocking({
                let path = path.clone();
                move || LlamaRuntime::load(&path)
            })
            .await
            .context("llama load task");
            // #region agent log
            b1_agent_log(
                "H3",
                "llm_engine.rs:try_load_gguf",
                "gguf load attempt finished",
                serde_json::json!({
                    "path": path.display().to_string(),
                    "spawn_ok": load_result.is_ok(),
                    "load_ok": load_result.as_ref().ok().and_then(|r| r.as_ref().ok()).is_some(),
                    "load_err": load_result
                        .as_ref()
                        .err()
                        .map(|e| e.to_string())
                        .or_else(|| {
                            load_result
                                .as_ref()
                                .ok()
                                .and_then(|r| r.as_ref().err().map(|e| e.to_string()))
                        }),
                }),
            );
            // #endregion
            match load_result? {
                Ok(runtime) => {
                    self.model_name = Arc::from(
                        path.file_name()
                            .and_then(|n| n.to_str())
                            .unwrap_or("gguf"),
                    );
                    *self.llama.write().unwrap() = Some(Arc::new(runtime));
                    *self.real_model.write().unwrap() = true;
                    *self.loaded.write().unwrap() = true;
                    tracing::info!("LLM: GGUF model ready ({})", self.model_name);
                    return Ok(());
                }
                Err(e) => {
                    tracing::warn!(
                        "LLM: failed to load GGUF at {} ({e:#}) — falling back to mock",
                        path.display()
                    );
                }
            }
        }

        #[cfg(not(feature = "llm-llama"))]
        {
            // #region agent log
            b1_agent_log(
                "H1",
                "llm_engine.rs:try_load_gguf",
                "gguf present but llm-llama feature disabled",
                serde_json::json!({ "path": path.display().to_string() }),
            );
            // #endregion
            tracing::warn!(
                "GGUF model found at {} but llm-llama feature disabled — using mock inference",
                path.display()
            );
        }

        *self.loaded.write().unwrap() = true;
        Ok(())
    }

    async fn find_gguf_model(&self) -> Result<Option<PathBuf>> {
        let mut all = Vec::new();
        let mut entries = tokio::fs::read_dir(&self.models_dir).await?;
        while let Some(entry) = entries.next_entry().await? {
            let path = entry.path();
            if path.extension().and_then(|e| e.to_str()) == Some("gguf") {
                all.push(path);
            }
        }

        // Prefer Q4_K_M quantization per `.cursorrules`.
        if let Some(path) = all.iter().find(|p| {
            p.file_name()
                .and_then(|n| n.to_str())
                .map(|s| s.contains(PREFERRED_QUANT))
                .unwrap_or(false)
        }) {
            return Ok(Some(path.clone()));
        }

        Ok(all.into_iter().next())
    }

    fn mock_complete(&self, system: &str, user: &str) -> String {
        let model = self.model_name.as_ref();
        format!(
            "[{model}] {system}\n\nUser: {user}\n\n\
             (Estate mock inference — enable `llm-llama` feature for real GGUF)"
        )
    }
}

#[async_trait]
impl LlmBackend for LlmEngine {
    async fn complete(&self, system: &str, user: &str) -> Result<String> {
        #[cfg(feature = "llm-llama")]
        if *self.real_model.read().unwrap() {
            let runtime = self.llama.read().unwrap().clone();
            if let Some(runtime) = runtime {
                let reply = llama_complete(&runtime, system, user).await?;
                // #region agent log
                b1_agent_log(
                    "H4",
                    "llm_engine.rs:complete",
                    "real gguf inference path",
                    serde_json::json!({
                        "uses_real_inference": true,
                        "reply_len": reply.len(),
                        "reply_has_mock_marker": reply.contains("mock inference"),
                    }),
                );
                // #endregion
                return Ok(reply);
            }
        }

        let reply = self.mock_complete(system, user);
        // #region agent log
        b1_agent_log(
            "H4",
            "llm_engine.rs:complete",
            "mock inference path",
            serde_json::json!({
                "uses_real_inference": self.uses_real_inference(),
                "llm_llama_feature": cfg!(feature = "llm-llama"),
                "reply_has_mock_marker": reply.contains("mock inference"),
            }),
        );
        // #endregion
        Ok(reply)
    }

    fn model_name(&self) -> &str {
        &self.model_name
    }

    fn is_loaded(&self) -> bool {
        *self.loaded.read().unwrap()
    }
}

#[cfg(feature = "llm-llama")]
impl LlamaRuntime {
    fn load(path: &Path) -> Result<Self> {
        use llama_cpp_2::llama_backend::LlamaBackend;
        use llama_cpp_2::model::LlamaModel;

        let backend = LlamaBackend::init().context("init llama backend")?;
        let model = LlamaModel::load_from_file(&backend, path, &Default::default())
            .with_context(|| format!("load GGUF {}", path.display()))?;
        Ok(Self {
            backend,
            model,
        })
    }
}

#[cfg(feature = "llm-llama")]
async fn llama_complete(runtime: &Arc<LlamaRuntime>, system: &str, user: &str) -> Result<String> {
    let runtime = Arc::clone(runtime);
    let system = system.to_string();
    let user = user.to_string();
    tokio::task::spawn_blocking(move || llama_complete_sync(&runtime, &system, &user))
        .await
        .context("llama inference task")?
}

#[cfg(feature = "llm-llama")]
fn llama_complete_sync(runtime: &LlamaRuntime, system: &str, user: &str) -> Result<String> {
    use llama_cpp_2::context::params::LlamaContextParams;
    use llama_cpp_2::llama_batch::LlamaBatch;
    use llama_cpp_2::model::{AddBos, LlamaChatMessage};
    use llama_cpp_2::sampling::LlamaSampler;
    use std::num::NonZeroU32;

    let ctx_tokens = NonZeroU32::new(MIN_CONTEXT_TOKENS.max(runtime.model.n_ctx_train()));
    let ctx_params = LlamaContextParams::default().with_n_ctx(ctx_tokens);
    let mut ctx = runtime
        .model
        .new_context(&runtime.backend, ctx_params)
        .context("create llama context")?;

    let template = runtime
        .model
        .chat_template(None)
        .context("read model chat template")?;
    let messages = [
        LlamaChatMessage::new("system".to_string(), system.to_string())
            .context("build system chat message")?,
        LlamaChatMessage::new("user".to_string(), user.to_string())
            .context("build user chat message")?,
    ];
    let prompt = runtime
        .model
        .apply_chat_template(&template, &messages, true)
        .context("apply chat template")?;

    let tokens = runtime
        .model
        .str_to_token(&prompt, AddBos::Always)
        .context("tokenize prompt")?;

    let n_ctx = ctx.n_ctx() as usize;
    if tokens.len() >= n_ctx {
        anyhow::bail!(
            "prompt uses {} tokens but context is {n_ctx} (min {MIN_CONTEXT_TOKENS})",
            tokens.len()
        );
    }

    let mut batch = LlamaBatch::new(tokens.len().max(512), 1);
    let last_index = tokens.len().saturating_sub(1);
    for (i, token) in tokens.iter().enumerate() {
        batch
            .add(*token, i as i32, &[0], i == last_index)
            .context("add prompt token to batch")?;
    }
    ctx.decode(&mut batch).context("decode prompt")?;

    let mut sampler = LlamaSampler::chain_simple([
        LlamaSampler::temp(0.7),
        LlamaSampler::top_k(40),
        LlamaSampler::top_p(0.9, 1),
        LlamaSampler::dist(0),
    ]);

    let mut generated = Vec::new();
    let mut n_cur = tokens.len();

    for _ in 0..MAX_GENERATION_TOKENS {
        let token = sampler.sample(&ctx, (batch.n_tokens() - 1).max(0));
        if runtime.model.is_eog_token(token) {
            break;
        }
        sampler.accept(token);
        generated.push(token);

        batch.clear();
        batch
            .add(token, n_cur as i32, &[0], true)
            .context("add generated token to batch")?;
        n_cur += 1;
        ctx.decode(&mut batch).context("decode generated token")?;
    }

    let mut decoder = encoding_rs::UTF_8.new_decoder();
    let mut output = String::new();
    for token in &generated {
        let piece = runtime
            .model
            .token_to_piece(*token, &mut decoder, false, None)
            .map_err(|e| anyhow::anyhow!("decode output token: {e:?}"))?;
        output.push_str(&piece);
    }
    Ok(output)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[tokio::test]
    async fn mock_engine_completes() {
        let dir = tempdir().unwrap();
        let engine = LlmEngine::new(dir.path().to_path_buf()).await.unwrap();
        let reply = engine.complete("You are Sable.", "Hello").await.unwrap();
        assert!(reply.contains("Hello"));
        assert!(engine.is_loaded());
        assert!(!engine.uses_real_inference());
        assert!(reply.contains("mock inference"));
    }

    #[tokio::test]
    async fn mock_fallback_when_gguf_present_without_feature() {
        let dir = tempdir().unwrap();
        let model_path = dir.path().join("tinyllama-Q4_K_M.gguf");
        tokio::fs::write(&model_path, b"not-a-real-gguf").await.unwrap();

        let engine = LlmEngine::new(dir.path().to_path_buf()).await.unwrap();
        let reply = engine.complete("sys", "hi").await.unwrap();

        #[cfg(not(feature = "llm-llama"))]
        {
            assert!(reply.contains("mock inference"));
            assert!(!engine.uses_real_inference());
        }

        #[cfg(feature = "llm-llama")]
        {
            // Invalid GGUF bytes — load fails, mock fallback.
            assert!(!engine.uses_real_inference());
            assert!(reply.contains("mock inference"));
        }
    }
}
