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
//! Tool Inventory — Track where every tool is

use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;

pub struct ToolTracker {
    data_dir: PathBuf,
    tools: HashMap<String, ToolRecord>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolRecord {
    pub tool_id: String,
    pub name: String,
    pub brand: String,
    pub model_number: String,
    pub category: ToolCategory,
    pub location: String,
    pub checked_out_by: Option<String>,
    pub checked_out_at: Option<chrono::DateTime<chrono::Utc>>,
    pub purchase_date: Option<String>,
    pub purchase_price: Option<f32>,
    pub warranty_expires: Option<String>,
    pub last_calibration: Option<String>,
    pub calibration_due: Option<String>,
    pub condition: ToolCondition,
    pub serial_number: Option<String>,
    pub barcode: Option<String>,
    pub photo_path: Option<PathBuf>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ToolCategory {
    HandTool,
    PowerTool,
    Diagnostic,
    Lifting,
    Specialty,
    Measuring,
    Cleaning,
    Safety,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ToolCondition {
    New,
    Good,
    Fair,
    NeedsRepair,
    Missing,
}

#[derive(Debug, Clone)]
pub struct ToolLocation {
    pub tool_name: String,
    pub location: String,
    pub last_seen: String,
    pub checked_out_by: Option<String>,
}

impl ToolTracker {
    pub async fn new(data_dir: PathBuf) -> Result<Self> {
        std::fs::create_dir_all(&data_dir)?;
        let path = data_dir.join("tools.json");
        let mut tools: HashMap<String, ToolRecord> = if path.exists() {
            let json = tokio::fs::read_to_string(&path).await?;
            serde_json::from_str(&json)?
        } else {
            HashMap::new()
        };

        if tools.is_empty() {
            tools = Self::seed_tools();
        }

        let tracker = Self { data_dir, tools };
        tracker.persist().await?;
        Ok(tracker)
    }

    fn seed_tools() -> HashMap<String, ToolRecord> {
        let tools = [
            ToolRecord {
                tool_id: "tool-10mm-socket".to_string(),
                name: "10mm deep socket".to_string(),
                brand: "Snap-on".to_string(),
                model_number: "FMD10".to_string(),
                category: ToolCategory::HandTool,
                location: "Bay 2 toolbox, top drawer".to_string(),
                checked_out_by: None,
                checked_out_at: None,
                purchase_date: Some("2022-03-15".to_string()),
                purchase_price: Some(24.99),
                warranty_expires: None,
                last_calibration: None,
                calibration_due: None,
                condition: ToolCondition::Good,
                serial_number: None,
                barcode: Some("TOOL-10MM-001".to_string()),
                photo_path: None,
            },
            ToolRecord {
                tool_id: "tool-torque-wrench".to_string(),
                name: "1/2 inch torque wrench".to_string(),
                brand: "CDI".to_string(),
                model_number: "2503MFRPH".to_string(),
                category: ToolCategory::Measuring,
                location: "Bay 1 calibration cabinet".to_string(),
                checked_out_by: None,
                checked_out_at: None,
                purchase_date: Some("2021-08-01".to_string()),
                purchase_price: Some(349.00),
                warranty_expires: None,
                last_calibration: Some("2025-09-01".to_string()),
                calibration_due: Some("2026-09-01".to_string()),
                condition: ToolCondition::Good,
                serial_number: Some("CDI-88201".to_string()),
                barcode: Some("TOOL-TQ-001".to_string()),
                photo_path: None,
            },
            ToolRecord {
                tool_id: "tool-obd2".to_string(),
                name: "OBD2 scan tool".to_string(),
                brand: "Autel".to_string(),
                model_number: "MK808".to_string(),
                category: ToolCategory::Diagnostic,
                location: "Diagnostic cart, shelf 2".to_string(),
                checked_out_by: Some("Dave".to_string()),
                checked_out_at: Some(chrono::Utc::now() - chrono::Duration::hours(2)),
                purchase_date: Some("2023-01-10".to_string()),
                purchase_price: Some(479.00),
                warranty_expires: Some("2026-01-10".to_string()),
                last_calibration: None,
                calibration_due: None,
                condition: ToolCondition::Good,
                serial_number: Some("AUTEL-44291".to_string()),
                barcode: Some("TOOL-OBD-001".to_string()),
                photo_path: None,
            },
        ];

        tools
            .into_iter()
            .map(|t| (t.tool_id.clone(), t))
            .collect()
    }

    async fn persist(&self) -> Result<()> {
        let path = self.data_dir.join("tools.json");
        let json = serde_json::to_string_pretty(&self.tools)?;
        tokio::fs::write(path, json).await?;
        Ok(())
    }

    pub async fn find_tool(&self, name: &str) -> Result<Option<ToolLocation>> {
        let name_lower = name.to_lowercase();
        for tool in self.tools.values() {
            if tool.name.to_lowercase().contains(&name_lower)
                || name_lower.contains(&tool.name.to_lowercase())
            {
                return Ok(Some(ToolLocation {
                    tool_name: tool.name.clone(),
                    location: tool.location.clone(),
                    last_seen: tool
                        .checked_out_at
                        .map(|d| d.format("%Y-%m-%d %H:%M").to_string())
                        .unwrap_or_else(|| "On shelf".to_string()),
                    checked_out_by: tool.checked_out_by.clone(),
                }));
            }
        }
        Ok(None)
    }

    pub async fn check_out(&mut self, tool_id: &str, mechanic: String) -> Result<()> {
        let tool = self
            .tools
            .get_mut(tool_id)
            .with_context(|| format!("tool not found: {tool_id}"))?;
        if tool.checked_out_by.is_some() {
            bail!(
                "{} is already checked out by {}",
                tool.name,
                tool.checked_out_by.as_deref().unwrap_or("someone")
            );
        }
        tool.checked_out_by = Some(mechanic);
        tool.checked_out_at = Some(chrono::Utc::now());
        self.persist().await
    }

    pub async fn check_in(&mut self, tool_id: &str) -> Result<()> {
        let tool = self
            .tools
            .get_mut(tool_id)
            .with_context(|| format!("tool not found: {tool_id}"))?;
        tool.checked_out_by = None;
        tool.checked_out_at = None;
        self.persist().await
    }

    pub async fn get_overdue_tools(&self) -> Result<Vec<ToolRecord>> {
        let now = chrono::Utc::now();
        Ok(self
            .tools
            .values()
            .filter(|t| {
                if let Some(checked_out) = t.checked_out_at {
                    (now - checked_out).num_days() > 7
                } else {
                    false
                }
            })
            .cloned()
            .collect())
    }

    pub async fn get_calibration_due(&self) -> Result<Vec<ToolRecord>> {
        let today = chrono::Utc::now().format("%Y-%m-%d").to_string();
        Ok(self
            .tools
            .values()
            .filter(|t| {
                t.calibration_due
                    .as_ref()
                    .is_some_and(|due| due <= &today)
            })
            .cloned()
            .collect())
    }
}
