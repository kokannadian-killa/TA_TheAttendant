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
//! Load Jeeves extension crates into the runtime `ModuleRegistry`.

use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::Arc;

use anyhow::{anyhow, Result};
use chrono::Utc;
use ta_core::TAModule;
use ta_jeeves_counsel::{CounselConfig, JeevesCounsel};
use ta_jeeves_executor::{ActivationMode, ExecutorConfig, JeevesExecutor};
use ta_jeeves_focus::{FocusConfig, JeevesFocus};
use ta_jeeves_hearth::{default_hearth_config, JeevesHearth};
use ta_jeeves_mechanic::{JeevesMechanic, MechanicConfig};
use ta_jeeves_silo::{JeevesSilo, SiloConfig, BASE_STATION_SKU};

/// Initialize a licensed Jeeves module for runtime registration.
pub async fn load_module(
    module_id: &str,
    data_dir: PathBuf,
    licensed_skus: &HashSet<String>,
) -> Result<Arc<dyn TAModule>> {
    tokio::fs::create_dir_all(&data_dir)
        .await
        .map_err(|e| anyhow!("create module data dir: {e}"))?;

    match module_id {
        "jeeves-executor" => {
            let config = ExecutorConfig {
                owner_name: "Principal".into(),
                owner_id: "desktop-default".into(),
                created_at: Utc::now(),
                last_check_in: Utc::now(),
                check_in_interval_days: 30,
                grace_period_days: 7,
                trigger_conditions: vec![],
                activation_mode: ActivationMode::Automatic,
            };
            let m = JeevesExecutor::init(data_dir, config).await?;
            Ok(Arc::new(m))
        }
        "jeeves-focus" => {
            let m = JeevesFocus::init(data_dir, FocusConfig::default()).await?;
            Ok(Arc::new(m))
        }
        "jeeves-silo" => {
            let base_station_licensed = licensed_skus.contains(BASE_STATION_SKU);
            let config = SiloConfig::bootstrap_default(&data_dir);
            let m = JeevesSilo::init(data_dir, config, base_station_licensed).await?;
            Ok(Arc::new(m))
        }
        "jeeves-mechanic" => {
            let m = JeevesMechanic::init(data_dir, MechanicConfig::default()).await?;
            Ok(Arc::new(m))
        }
        "jeeves-counsel" => {
            let m = JeevesCounsel::init(data_dir, CounselConfig::default_for("desktop-default")).await?;
            Ok(Arc::new(m))
        }
        "jeeves-hearth" => {
            let config = default_hearth_config("Family", "desktop-default");
            let m = JeevesHearth::init(data_dir, config).await?;
            Ok(Arc::new(m))
        }
        other => Err(anyhow!("Unknown Jeeves module: {other}")),
    }
}

pub fn default_voice_trigger(module_id: &str) -> &'static str {
    match module_id {
        "jeeves-executor" => "Jeeves, check in",
        "jeeves-focus" => "Jeeves, focus mode",
        "jeeves-silo" => "Jeeves, open the silo",
        "jeeves-mechanic" => "Jeeves, torque spec for",
        "jeeves-counsel" => "Jeeves, review this contract",
        "jeeves-hearth" => "Jeeves, start family interview",
        _ => "",
    }
}
