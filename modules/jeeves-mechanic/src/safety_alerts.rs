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
//! Safety Alerts — Refrigerant, chemical, and hazardous procedure lookup

use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;

pub struct SafetyEngine {
    #[allow(dead_code)]
    data_dir: PathBuf,
    procedures: HashMap<String, SafetyProcedure>,
    recalls: HashMap<String, Vec<RecallNotice>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SafetyProcedure {
    pub procedure_name: String,
    pub hazards: Vec<String>,
    pub required_ppe: Vec<String>,
    pub steps: Vec<String>,
    pub first_aid: String,
    pub emergency_contact: String,
    pub severity: crate::SafetySeverity,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RecallNotice {
    pub recall_id: String,
    pub component: String,
    pub description: String,
    pub danger: String,
    pub remedy: String,
    pub affected_vins: Vec<String>,
}

impl SafetyEngine {
    pub async fn new(data_dir: PathBuf) -> Result<Self> {
        std::fs::create_dir_all(&data_dir)?;
        let mut procedures = HashMap::new();

        procedures.insert(
            "airbag replacement".to_string(),
            SafetyProcedure {
                procedure_name: "Airbag Replacement".to_string(),
                hazards: vec![
                    "Accidental deployment can cause serious injury".to_string(),
                    "Capacitor retains charge for 30 minutes after battery disconnect".to_string(),
                ],
                required_ppe: vec![
                    "Safety glasses".to_string(),
                    "Insulated gloves".to_string(),
                ],
                steps: vec![
                    "Disconnect battery and wait 30 minutes".to_string(),
                    "Handle airbag module with cover facing away".to_string(),
                    "Never use multimeter on airbag circuit".to_string(),
                ],
                first_aid: "If deployment occurs: seek immediate medical attention for burns and impact injuries.".to_string(),
                emergency_contact: "911".to_string(),
                severity: crate::SafetySeverity::Danger,
            },
        );

        procedures.insert(
            "ac service".to_string(),
            SafetyProcedure {
                procedure_name: "A/C Refrigerant Service".to_string(),
                hazards: vec![
                    "Refrigerant can cause frostbite on contact".to_string(),
                    "Inhalation hazard in enclosed spaces".to_string(),
                    "High pressure can cause hose rupture".to_string(),
                ],
                required_ppe: vec![
                    "Safety glasses".to_string(),
                    "Nitrile gloves".to_string(),
                    "Ventilated area".to_string(),
                ],
                steps: vec![
                    "Recover refrigerant with approved equipment".to_string(),
                    "Never vent to atmosphere".to_string(),
                    "Use manifold gauge set correctly".to_string(),
                ],
                first_aid: "If contact: flush with water for 15 minutes. If inhaled: move to fresh air.".to_string(),
                emergency_contact: "Poison Control: 1-800-222-1222".to_string(),
                severity: crate::SafetySeverity::Warning,
            },
        );

        procedures.insert(
            "refrigerant".to_string(),
            SafetyProcedure {
                procedure_name: "Refrigerant Handling (R-134a / R-1234yf)".to_string(),
                hazards: vec![
                    "Asphyxiation risk in enclosed spaces".to_string(),
                    "Liquid refrigerant causes frostbite".to_string(),
                    "EPA Section 608 certification required".to_string(),
                ],
                required_ppe: vec![
                    "Safety glasses".to_string(),
                    "Insulated gloves".to_string(),
                    "Ventilation or exhaust fan".to_string(),
                ],
                steps: vec![
                    "Verify recovery machine is EPA compliant".to_string(),
                    "Never mix refrigerant types".to_string(),
                    "Weigh refrigerant charged and recovered".to_string(),
                ],
                first_aid: "Skin contact: warm water soak. Inhalation: fresh air immediately.".to_string(),
                emergency_contact: "Poison Control: 1-800-222-1222".to_string(),
                severity: crate::SafetySeverity::Warning,
            },
        );

        procedures.insert(
            "brake cleaner".to_string(),
            SafetyProcedure {
                procedure_name: "Brake Cleaner / Solvent Use".to_string(),
                hazards: vec![
                    "Highly flammable aerosol".to_string(),
                    "Vapor accumulation in pits and enclosed bays".to_string(),
                    "Skin and eye irritant".to_string(),
                ],
                required_ppe: vec![
                    "Safety glasses".to_string(),
                    "Nitrile gloves".to_string(),
                    "Ventilation".to_string(),
                ],
                steps: vec![
                    "No open flames or sparks in work area".to_string(),
                    "Allow vapors to dissipate before welding nearby".to_string(),
                    "Dispose of rags in sealed metal container".to_string(),
                ],
                first_aid: "Eye contact: flush 15 minutes. Inhalation: move to fresh air.".to_string(),
                emergency_contact: "Poison Control: 1-800-222-1222".to_string(),
                severity: crate::SafetySeverity::Caution,
            },
        );

        procedures.insert(
            "hybrid battery".to_string(),
            SafetyProcedure {
                procedure_name: "Hybrid/EV High Voltage Battery Service".to_string(),
                hazards: vec![
                    "Lethal voltage present (up to 650V DC)".to_string(),
                    "Capacitors retain charge after disconnect".to_string(),
                    "Thermal runaway risk if damaged".to_string(),
                ],
                required_ppe: vec![
                    "Class 0 insulated gloves rated 1000V".to_string(),
                    "Face shield".to_string(),
                    "Arc flash suit".to_string(),
                    "HV safety training certificate".to_string(),
                ],
                steps: vec![
                    "Disable high voltage system per manufacturer procedure".to_string(),
                    "Verify zero voltage with CAT III multimeter".to_string(),
                    "Use insulated tools only".to_string(),
                    "Never work alone".to_string(),
                ],
                first_aid: "If electrocution: DO NOT TOUCH victim until power is confirmed off. Call 911.".to_string(),
                emergency_contact: "911".to_string(),
                severity: crate::SafetySeverity::Critical,
            },
        );

        Ok(Self {
            data_dir,
            procedures,
            recalls: HashMap::new(),
        })
    }

    pub async fn check_procedure(&self, procedure: &str) -> Result<Option<crate::SafetyAlert>> {
        let key = procedure.to_lowercase();

        for (proc_name, proc) in &self.procedures {
            if key.contains(proc_name) || proc_name.contains(&key) {
                return Ok(Some(crate::SafetyAlert {
                    hazard: proc.hazards.join(". "),
                    required_ppe: proc.required_ppe.clone(),
                    procedure: proc.steps.join(". "),
                    first_aid: Some(proc.first_aid.clone()),
                    severity: proc.severity,
                }));
            }
        }

        Ok(None)
    }

    pub async fn check_recalls(&self, vin: &str) -> Result<Vec<RecallNotice>> {
        Ok(self.recalls.get(vin).cloned().unwrap_or_default())
    }

    pub async fn add_recall(&mut self, notice: RecallNotice) -> Result<()> {
        for vin in &notice.affected_vins {
            self.recalls
                .entry(vin.clone())
                .or_insert_with(Vec::new)
                .push(notice.clone());
        }
        Ok(())
    }
}
