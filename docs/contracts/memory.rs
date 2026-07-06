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
//! Memory ledger trait — CoreBrain implements; apps query via Attendant.

use anyhow::Result;
use async_trait::async_trait;

use crate::events::{CallEvent, Context};

/// Scheduling hint extracted from email/SMS (shared shape).
#[derive(Debug, Clone)]
pub struct SchedulingHint {
    pub summary: String,
    pub source: String,
}

/// Memory storage and recall contract.
#[async_trait]
pub trait MemoryLedger: Send + Sync {
    async fn recall_for_query(&self, query: &str, limit: usize) -> Result<Vec<String>>;
    async fn get_preferences(&self) -> Result<Vec<String>>;
    async fn store_interaction(&mut self, user: &str, assistant: &str, ctx: &Context) -> Result<()>;
    async fn store_scheduling_hint(&mut self, hint: &SchedulingHint) -> Result<()>;
    async fn store_call_transcription(&mut self, call: &CallEvent, transcription: &str) -> Result<()>;

    /// Firing Protocol: user-requested forget.
    async fn forget(&mut self, query: &str) -> Result<u32>;
}

/// Gate 0 stub lives in `crates/ta-core/src/memory.rs`.
/// CoreBrain replaces with SQLite + FTS5, optional vector recall later.
