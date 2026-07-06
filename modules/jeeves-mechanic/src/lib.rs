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
//! Jeeves Mechanic — The Tradesman's Brain

use std::path::PathBuf;
use std::sync::Arc;

use anyhow::Result;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use tokio::sync::RwLock;

pub mod manual_library;
pub mod visual_diagnosis;
pub mod parts_lookup;
pub mod wiring_diagrams;
pub mod obd2_integration;
pub mod time_tracking;
pub mod invoice_generator;
pub mod customer_history;
pub mod tool_inventory;
pub mod safety_alerts;
pub mod voice_interface;
mod ta_module;

pub use ta_core::module::TAModule;
pub use ta_module::JeevesMechanicHandle;

/// Jeeves Mechanic — The gruff but brilliant shop foreman
pub struct JeevesMechanic {
    pub config: MechanicConfig,
    pub manuals: Arc<RwLock<manual_library::ManualLibrary>>,
    pub visual: Arc<RwLock<visual_diagnosis::VisualDiagnostician>>,
    pub parts: Arc<RwLock<parts_lookup::PartsEngine>>,
    pub wiring: Arc<RwLock<wiring_diagrams::WiringEngine>>,
    pub obd2: Arc<RwLock<obd2_integration::OBD2Interface>>,
    pub time_tracker: Arc<RwLock<time_tracking::JobTracker>>,
    pub invoices: Arc<RwLock<invoice_generator::InvoiceEngine>>,
    pub customers: Arc<RwLock<customer_history::CustomerDatabase>>,
    pub tools: Arc<RwLock<tool_inventory::ToolTracker>>,
    pub safety: Arc<RwLock<safety_alerts::SafetyEngine>>,
    pub voice: Arc<RwLock<voice_interface::ShopVoiceInterface>>,
    pub current_job: Arc<RwLock<Option<ActiveJob>>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MechanicConfig {
    pub shop_name: String,
    pub mechanic_name: String,
    pub specialty: Vec<TradeSpecialty>,
    pub hourly_rate: f32,
    pub labor_guide_source: LaborGuideSource,
    pub parts_suppliers: Vec<PartsSupplier>,
    pub obd2_adapter: Option<String>,
    pub voice_wake_word: String,
    pub noise_filter_enabled: bool,
    pub metric_preferred: bool,
}

impl Default for MechanicConfig {
    fn default() -> Self {
        Self {
            shop_name: "Main Street Garage".to_string(),
            mechanic_name: "Jeeves".to_string(),
            specialty: vec![TradeSpecialty::AutoMechanic],
            hourly_rate: 95.0,
            labor_guide_source: LaborGuideSource::Hybrid,
            parts_suppliers: vec![PartsSupplier {
                name: "NAPA".to_string(),
                supplier_type: SupplierType::Aftermarket,
                account_number: None,
                discount_percentage: 10.0,
                local_branch_phone: None,
                preferred: true,
            }],
            obd2_adapter: None,
            voice_wake_word: "Hey Jeeves".to_string(),
            noise_filter_enabled: true,
            metric_preferred: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum TradeSpecialty {
    AutoMechanic,
    DieselMechanic,
    HVAC,
    Electrician,
    Plumber,
    Motorcycle,
    Marine,
    SmallEngine,
    Industrial,
    Custom { name: String },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum LaborGuideSource {
    Chilton,
    Mitchell1,
    Motor,
    RealTime,
    Hybrid,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PartsSupplier {
    pub name: String,
    pub supplier_type: SupplierType,
    pub account_number: Option<String>,
    pub discount_percentage: f32,
    pub local_branch_phone: Option<String>,
    pub preferred: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SupplierType {
    Dealer,
    Aftermarket,
    Wholesale,
    Salvage,
    Online,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ActiveJob {
    pub job_id: String,
    pub customer_name: String,
    pub vehicle_or_equipment: EquipmentInfo,
    pub complaint: String,
    pub started_at: DateTime<Utc>,
    pub estimated_hours: f32,
    pub tasks: Vec<JobTask>,
    pub parts_used: Vec<PartUsed>,
    pub status: JobStatus,
    pub notes: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EquipmentInfo {
    pub year: u32,
    pub make: String,
    pub model: String,
    pub engine: Option<String>,
    pub vin: Option<String>,
    pub mileage: Option<u32>,
    pub equipment_type: EquipmentType,
}

impl Default for EquipmentInfo {
    fn default() -> Self {
        Self {
            year: 0,
            make: "Unknown".to_string(),
            model: "Unknown".to_string(),
            engine: None,
            vin: None,
            mileage: None,
            equipment_type: EquipmentType::Vehicle,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum EquipmentType {
    Vehicle,
    HVACUnit,
    ElectricalPanel,
    PlumbingSystem,
    Motorcycle,
    Boat,
    SmallEngine,
    IndustrialMachine,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct JobTask {
    pub task_name: String,
    pub labor_hours: f32,
    pub completed: bool,
    pub torque_specs: Vec<TorqueSpec>,
    pub special_tools: Vec<String>,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TorqueSpec {
    pub fastener_description: String,
    pub torque_value: f32,
    pub unit: TorqueUnit,
    pub sequence: Option<String>,
    pub thread_locker: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TorqueUnit {
    FtLbs,
    InLbs,
    Nm,
    KgM,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PartUsed {
    pub part_number: String,
    pub description: String,
    pub supplier: String,
    pub quantity: u32,
    pub unit_cost: f32,
    pub list_price: f32,
    pub is_customer_supplied: bool,
    pub warranty_years: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum JobStatus {
    Diagnosing,
    WaitingForParts,
    InProgress,
    QualityCheck,
    Complete,
    CustomerPickup,
}

impl JeevesMechanic {
    pub async fn init(data_dir: PathBuf, config: MechanicConfig) -> Result<Self> {
        tracing::info!(
            "Jeeves Mechanic initializing for {} at {}",
            config.mechanic_name,
            config.shop_name
        );

        let manuals = Arc::new(RwLock::new(
            manual_library::ManualLibrary::load(data_dir.join("manuals")).await?,
        ));
        let visual = Arc::new(RwLock::new(
            visual_diagnosis::VisualDiagnostician::new(data_dir.join("visual")).await?,
        ));
        let parts = Arc::new(RwLock::new(
            parts_lookup::PartsEngine::new(data_dir.join("parts"), &config.parts_suppliers).await?,
        ));
        let wiring = Arc::new(RwLock::new(
            wiring_diagrams::WiringEngine::new(data_dir.join("wiring")).await?,
        ));
        let obd2 = Arc::new(RwLock::new(
            obd2_integration::OBD2Interface::new(config.obd2_adapter.clone()).await?,
        ));
        let time_tracker = Arc::new(RwLock::new(
            time_tracking::JobTracker::new(data_dir.join("jobs")).await?,
        ));
        let invoices = Arc::new(RwLock::new(
            invoice_generator::InvoiceEngine::new(data_dir.join("invoices"), config.hourly_rate)
                .await?,
        ));
        let customers = Arc::new(RwLock::new(
            customer_history::CustomerDatabase::new(data_dir.join("customers")).await?,
        ));
        let tools = Arc::new(RwLock::new(
            tool_inventory::ToolTracker::new(data_dir.join("tools")).await?,
        ));
        let safety = Arc::new(RwLock::new(
            safety_alerts::SafetyEngine::new(data_dir.join("safety")).await?,
        ));
        let voice = Arc::new(RwLock::new(
            voice_interface::ShopVoiceInterface::new(
                data_dir.join("voice"),
                &config.voice_wake_word,
                config.noise_filter_enabled,
            )
            .await?,
        ));

        Ok(Self {
            config,
            manuals,
            visual,
            parts,
            wiring,
            obd2,
            time_tracker,
            invoices,
            customers,
            tools,
            safety,
            voice,
            current_job: Arc::new(RwLock::new(None)),
        })
    }

    pub fn as_handle(&self) -> JeevesMechanicHandle {
        JeevesMechanicHandle {
            config: self.config.clone(),
            manuals: self.manuals.clone(),
            visual: self.visual.clone(),
            parts: self.parts.clone(),
            wiring: self.wiring.clone(),
            obd2: self.obd2.clone(),
            time_tracker: self.time_tracker.clone(),
            invoices: self.invoices.clone(),
            customers: self.customers.clone(),
            tools: self.tools.clone(),
            safety: self.safety.clone(),
            voice: self.voice.clone(),
            current_job: self.current_job.clone(),
        }
    }

    /// Main voice command handler
    pub async fn handle_voice_command(&self, command: &str) -> Result<MechanicResponse> {
        let mut handle = self.as_handle();
        handle.handle_voice_command(command).await
    }
}

/// Parse queries like "torque spec for 2019 F-150 head bolts".
pub fn parse_torque_query(text: &str) -> Option<(u32, String, String, String)> {
    let lower = text.to_lowercase();
    let after_for = lower
        .split("for")
        .nth(1)
        .or_else(|| lower.split("torque").nth(1))?
        .trim();

    let words: Vec<&str> = after_for.split_whitespace().collect();
    if words.len() < 2 {
        return None;
    }

    let year = words[0].parse::<u32>().ok()?;
    let vehicle_token = words[1];

    let make = normalize_make(vehicle_token);
    let (model, component_start) = match vehicle_token.to_lowercase().as_str() {
        "f-150" | "f150" => ("F-150".to_string(), 2),
        "camry" => ("Camry".to_string(), 2),
        "accord" => ("Accord".to_string(), 2),
        _ if words.len() > 2 => (title_case(words[2]), 3),
        _ => (vehicle_token.to_string(), 2),
    };

    let component = if words.len() > component_start {
        words[component_start..].join(" ")
    } else {
        "fastener".to_string()
    };

    Some((year, make, model, component))
}

fn title_case(s: &str) -> String {
    let mut chars = s.chars();
    match chars.next() {
        None => String::new(),
        Some(c) => c.to_uppercase().collect::<String>() + chars.as_str(),
    }
}

fn normalize_make(word: &str) -> String {
    match word.to_lowercase().as_str() {
        "f-150" | "f150" => "Ford".to_string(),
        "camry" => "Toyota".to_string(),
        "accord" => "Honda".to_string(),
        other => {
            let mut s = other.to_string();
            if let Some(c) = s.get_mut(0..1) {
                c.make_ascii_uppercase();
            }
            s
        }
    }
}

pub fn torque_unit_label(unit: TorqueUnit) -> &'static str {
    match unit {
        TorqueUnit::FtLbs => "ft-lbs",
        TorqueUnit::InLbs => "in-lbs",
        TorqueUnit::Nm => "Nm",
        TorqueUnit::KgM => "kg-m",
    }
}

#[derive(Debug, Clone)]
pub enum VoiceIntent {
    StartJob {
        customer: String,
        vehicle: EquipmentInfo,
        complaint: String,
    },
    TorqueSpec {
        year: u32,
        make: String,
        model: String,
        component: String,
    },
    PartLookup { description: String },
    VisualDiagnosis { component: String },
    WiringDiagram { circuit: String },
    OBD2Read,
    TimeCheck,
    CustomerHistory { name: String },
    ToolLocation { tool_name: String },
    SafetyCheck { procedure: String },
    CompleteJob,
    GeneralQuestion { question: String },
}

#[derive(Debug, Clone)]
pub enum MechanicResponse {
    VoiceOnly { voice: String },
    VoiceAndVisual {
        voice: String,
        visual: Option<MechanicVisual>,
        data: Option<serde_json::Value>,
    },
    VisualOnly { visual: MechanicVisual },
    RequiresConfirmation { voice: String, action: String },
}

#[derive(Debug, Clone)]
pub enum MechanicVisual {
    JobCard { job: ActiveJob },
    TorqueSpec { spec: TorqueSpec },
    PartsList { parts: Vec<PartInfo> },
    DiagnosisOverlay { image: Vec<u8> },
    WiringDiagram { diagram: wiring_diagrams::WiringDiagram },
    OBD2Codes { codes: Vec<OBD2Code> },
    CustomerHistory { history: CustomerHistory },
    SafetyAlert { alert: SafetyAlert },
    InvoicePreview { invoice: Invoice },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PartInfo {
    pub part_number: String,
    pub description: String,
    pub list_price: f32,
    pub preferred_supplier: String,
    pub in_stock: bool,
    pub alternate_parts: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OBD2Code {
    pub code: String,
    pub description: String,
    pub severity: CodeSeverity,
    pub probable_causes: Vec<String>,
    pub suggested_fixes: Vec<String>,
    pub labor_hours: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CodeSeverity {
    Info,
    Warning,
    Critical,
    Safety,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CustomerHistory {
    pub customer_name: String,
    pub visit_count: u32,
    pub last_visit_date: String,
    pub common_issues: Vec<String>,
    pub total_spent: f32,
    pub vehicles_serviced: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SafetyAlert {
    pub hazard: String,
    pub required_ppe: Vec<String>,
    pub procedure: String,
    pub first_aid: Option<String>,
    pub severity: SafetySeverity,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SafetySeverity {
    Caution,
    Warning,
    Danger,
    Critical,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Invoice {
    pub invoice_number: String,
    pub customer_name: String,
    pub vehicle: String,
    pub labor_hours: f32,
    pub labor_rate: f32,
    pub labor_total: f32,
    pub parts: Vec<PartLineItem>,
    pub parts_total: f32,
    pub tax: f32,
    pub total: f32,
    pub date: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PartLineItem {
    pub part_number: String,
    pub description: String,
    pub quantity: u32,
    pub unit_price: f32,
    pub line_total: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct JobTimeSummary {
    pub total_hours: f32,
    pub tasks: Vec<TaskTime>,
    pub efficiency_rating: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TaskTime {
    pub task_name: String,
    pub actual_hours: f32,
    pub guide_hours: f32,
    pub variance: f32,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_torque_query_f150() {
        let (year, make, model, component) =
            parse_torque_query("Jeeves, torque spec for 2019 F-150 head bolts").unwrap();
        assert_eq!(year, 2019);
        assert_eq!(make, "Ford");
        assert_eq!(model, "F-150");
        assert!(component.contains("head"));
    }

    #[test]
    fn parse_torque_query_camry() {
        let (year, make, model, component) =
            parse_torque_query("torque spec for 2015 camry brake caliper").unwrap();
        assert_eq!(year, 2015);
        assert_eq!(make, "Toyota");
        assert_eq!(model, "Camry");
        assert!(component.contains("brake"));
    }
}
