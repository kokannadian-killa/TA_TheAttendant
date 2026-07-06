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
//! OBD2 Integration — Serial port stub with mock code reader for development

use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Connection mode for OBD2 adapter.
#[derive(Debug, Clone)]
pub enum Obd2Mode {
    /// Mock reader for offline dev — returns seeded DTCs without hardware.
    Mock,
    /// Serial port stub — logs connection attempt, uses mock data.
    SerialStub { port: String },
}

pub struct OBD2Interface {
    #[allow(dead_code)]
    adapter_name: Option<String>,
    connected: bool,
    mode: Obd2Mode,
    mock_active_codes: Vec<String>,
    code_database: HashMap<String, crate::OBD2Code>,
}

impl OBD2Interface {
    pub async fn new(adapter_name: Option<String>) -> Result<Self> {
        let mut code_database = HashMap::new();

        code_database.insert(
            "P0300".to_string(),
            crate::OBD2Code {
                code: "P0300".to_string(),
                description: "Random/Multiple Cylinder Misfire Detected".to_string(),
                severity: crate::CodeSeverity::Warning,
                probable_causes: vec![
                    "Worn spark plugs".to_string(),
                    "Faulty ignition coil".to_string(),
                    "Vacuum leak".to_string(),
                    "Low fuel pressure".to_string(),
                ],
                suggested_fixes: vec![
                    "Replace spark plugs and inspect coils".to_string(),
                    "Check for vacuum leaks with smoke test".to_string(),
                ],
                labor_hours: 1.5,
            },
        );

        code_database.insert(
            "P0420".to_string(),
            crate::OBD2Code {
                code: "P0420".to_string(),
                description: "Catalyst System Efficiency Below Threshold (Bank 1)".to_string(),
                severity: crate::CodeSeverity::Warning,
                probable_causes: vec![
                    "Failed catalytic converter".to_string(),
                    "Oxygen sensor failure".to_string(),
                    "Exhaust leak".to_string(),
                ],
                suggested_fixes: vec![
                    "Replace catalytic converter".to_string(),
                    "Verify with exhaust backpressure test".to_string(),
                ],
                labor_hours: 3.0,
            },
        );

        code_database.insert(
            "P0171".to_string(),
            crate::OBD2Code {
                code: "P0171".to_string(),
                description: "System Too Lean (Bank 1)".to_string(),
                severity: crate::CodeSeverity::Warning,
                probable_causes: vec![
                    "Vacuum leak".to_string(),
                    "Dirty MAF sensor".to_string(),
                    "Weak fuel pump".to_string(),
                ],
                suggested_fixes: vec![
                    "Smoke test intake for vacuum leaks".to_string(),
                    "Clean or replace MAF sensor".to_string(),
                ],
                labor_hours: 2.0,
            },
        );

        let mode = match adapter_name.as_deref() {
            Some(port) if port.starts_with("/dev/") || port.starts_with("COM") => {
                Obd2Mode::SerialStub {
                    port: port.to_string(),
                }
            }
            _ => Obd2Mode::Mock,
        };

        Ok(Self {
            adapter_name,
            connected: false,
            mode,
            mock_active_codes: vec!["P0300".to_string()],
            code_database,
        })
    }

    pub async fn connect(&mut self) -> Result<()> {
        match &self.mode {
            Obd2Mode::Mock => {
                tracing::info!("OBD2 mock reader connected (no hardware)");
            }
            Obd2Mode::SerialStub { port } => {
                // Real serialport integration would open the port here.
                // For dev, we stub ELM327 handshake and use mock codes.
                tracing::info!(
                    port = %port,
                    "OBD2 serial stub: simulating ELM327 handshake (ATZ, ATE0, 0100)"
                );
            }
        }
        self.connected = true;
        Ok(())
    }

    pub async fn read_codes(&mut self) -> Result<Vec<crate::OBD2Code>> {
        if !self.connected {
            self.connect().await?;
        }

        let codes: Vec<crate::OBD2Code> = self
            .mock_active_codes
            .iter()
            .filter_map(|c| self.code_database.get(c).cloned())
            .collect();

        tracing::debug!(count = codes.len(), "OBD2 read stored DTCs (mode 03)");
        Ok(codes)
    }

    pub async fn clear_codes(&mut self) -> Result<()> {
        if !self.connected {
            self.connect().await?;
        }
        self.mock_active_codes.clear();
        tracing::info!("OBD2 cleared DTCs (mode 04 stub)");
        Ok(())
    }

    pub async fn read_live_data(&mut self, pid: u8) -> Result<String> {
        if !self.connected {
            self.connect().await?;
        }
        let value = match pid {
            0x0C => "1850 RPM",
            0x05 => "192 °F coolant",
            0x0D => "0 mph",
            0x11 => "18% throttle",
            _ => "N/A",
        };
        Ok(format!("PID 0x{pid:02X}: {value}"))
    }

    pub async fn monitor_mode_6(&mut self) -> Result<Vec<TestResult>> {
        Ok(vec![TestResult {
            test_id: "O2S11".to_string(),
            test_name: "O2 Sensor Bank 1 Sensor 1".to_string(),
            min_value: 0.1,
            max_value: 0.9,
            current_value: 0.45,
            passed: true,
        }])
    }

    pub fn is_connected(&self) -> bool {
        self.connected
    }

    pub fn connection_mode(&self) -> &Obd2Mode {
        &self.mode
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TestResult {
    pub test_id: String,
    pub test_name: String,
    pub min_value: f32,
    pub max_value: f32,
    pub current_value: f32,
    pub passed: bool,
}
