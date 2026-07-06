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
use anyhow::Result;
use async_trait::async_trait;
use ta_core::{ModuleAction, TAModule, TAResponse, UserEvent, VoiceTrigger};

use crate::{parse_torque_query, torque_unit_label, JeevesMechanic};

#[async_trait]
impl TAModule for JeevesMechanic {
    fn id(&self) -> &str {
        "jeeves-mechanic"
    }

    fn name(&self) -> &str {
        "Jeeves Mechanic"
    }

    fn is_licensed(&self) -> bool {
        true
    }

    async fn handle_event(&self, event: &UserEvent) -> Result<Option<TAResponse>> {
        match event {
            UserEvent::TextQuery { text, .. } => self.handle_text_query(text).await,
            UserEvent::VoiceQuery { audio, .. } => self.handle_voice_query(audio).await,
            UserEvent::ModuleCommand { module_id, payload } if module_id == self.id() => {
                self.handle_module_command(payload).await
            }
            _ => Ok(None),
        }
    }

    async fn daily_tick(&self) -> Result<Vec<ModuleAction>> {
        let overdue = self.tools.read().await.get_overdue_tools().await?;
        if overdue.is_empty() {
            return Ok(vec![]);
        }
        Ok(vec![ModuleAction::new(
            self.id(),
            "tool_overdue_reminder",
            serde_json::json!({
                "count": overdue.len(),
                "tools": overdue.iter().map(|t| &t.name).collect::<Vec<_>>(),
            }),
        )])
    }

    fn voice_triggers(&self) -> Vec<VoiceTrigger> {
        vec![
            VoiceTrigger::new("Jeeves, torque spec for")
                .with_description("Look up fastener torque from local manual library"),
            VoiceTrigger::new("Jeeves, start job"),
            VoiceTrigger::new("Jeeves, read codes"),
            VoiceTrigger::new("Jeeves, where is"),
            VoiceTrigger::new("Jeeves, safety check"),
        ]
    }
}

impl JeevesMechanic {
    async fn handle_text_query(&self, text: &str) -> Result<Option<TAResponse>> {
        let lower = text.to_lowercase();
        if lower.contains("torque") {
            return self.respond_torque_query(text).await;
        }

        let mut mechanic = self.clone_for_command();
        let response = mechanic.handle_voice_command(text).await?;
        Ok(Some(mechanic_response_to_ta(response)))
    }

    async fn handle_voice_query(&self, audio: &[u8]) -> Result<Option<TAResponse>> {
        let voice = self.voice.read().await;
        let text = voice.transcribe_command(audio).await?;
        drop(voice);

        if text.is_empty() {
            return Ok(None);
        }

        self.handle_text_query(&text).await
    }

    async fn handle_module_command(&self, payload: &serde_json::Value) -> Result<Option<TAResponse>> {
        let action = payload
            .get("action")
            .and_then(|v| v.as_str())
            .unwrap_or("");

        match action {
            "torque_spec" => {
                let year = payload.get("year").and_then(|v| v.as_u64()).unwrap_or(0) as u32;
                let make = payload
                    .get("make")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string();
                let model = payload
                    .get("model")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string();
                let component = payload
                    .get("component")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string();
                self.respond_torque_spec(year, make, model, &component)
                    .await
            }
            "customer_lookup" => {
                let query = payload
                    .get("query")
                    .and_then(|v| v.as_str())
                    .unwrap_or("");
                let customers = self.customers.read().await;
                let history = if query.len() >= 5
                    && query.chars().all(|c| c.is_ascii_alphanumeric())
                {
                    customers.lookup_by_plate(query).await?
                } else {
                    customers.get_history(query).await?
                };
                drop(customers);
                Ok(history.map(|h| {
                    TAResponse::Brief {
                        text: format!(
                            "{} — {} visits, last {}. Issues: {}",
                            h.customer_name,
                            h.visit_count,
                            h.last_visit_date,
                            h.common_issues.join(", ")
                        ),
                    }
                }))
            }
            _ => {
                let command = payload
                    .get("command")
                    .and_then(|v| v.as_str())
                    .unwrap_or("");
                if command.is_empty() {
                    return Ok(None);
                }
                let mut mechanic = self.clone_for_command();
                let response = mechanic.handle_voice_command(command).await?;
                Ok(Some(mechanic_response_to_ta(response)))
            }
        }
    }

    async fn respond_torque_query(&self, text: &str) -> Result<Option<TAResponse>> {
        if let Some((year, make, model, component)) = parse_torque_query(text) {
            return self
                .respond_torque_spec(year, make, model, &component)
                .await;
        }
        Ok(Some(TAResponse::Brief {
            text: "Tell me the year, make, model, and fastener. Example: torque spec for 2019 F-150 head bolts.".to_string(),
        }))
    }

    async fn respond_torque_spec(
        &self,
        year: u32,
        make: String,
        model: String,
        component: &str,
    ) -> Result<Option<TAResponse>> {
        let manuals = self.manuals.read().await;
        let spec = manuals
            .find_torque_spec(year, &make, &model, component)
            .await?;
        drop(manuals);

        if let Some(s) = spec {
            let voice = format!(
                "{} {} {} {}: Torque to {} {}. {}",
                year,
                make,
                model,
                component,
                s.torque_value,
                torque_unit_label(s.unit),
                s.sequence.clone().unwrap_or_default()
            );
            Ok(Some(TAResponse::Brief { text: voice }))
        } else {
            Ok(Some(TAResponse::Brief {
                text: format!(
                    "No torque spec in my library for {} {} {} {}. Check the service manual.",
                    year, make, model, component
                ),
            }))
        }
    }

    fn clone_for_command(&self) -> JeevesMechanicHandle {
        self.as_handle()
    }
}

/// Interior-mutable handle for voice command dispatch from `&self` TAModule methods.
pub struct JeevesMechanicHandle {
    pub config: crate::MechanicConfig,
    pub manuals: std::sync::Arc<tokio::sync::RwLock<crate::manual_library::ManualLibrary>>,
    pub visual: std::sync::Arc<tokio::sync::RwLock<crate::visual_diagnosis::VisualDiagnostician>>,
    pub parts: std::sync::Arc<tokio::sync::RwLock<crate::parts_lookup::PartsEngine>>,
    pub wiring: std::sync::Arc<tokio::sync::RwLock<crate::wiring_diagrams::WiringEngine>>,
    pub obd2: std::sync::Arc<tokio::sync::RwLock<crate::obd2_integration::OBD2Interface>>,
    pub time_tracker: std::sync::Arc<tokio::sync::RwLock<crate::time_tracking::JobTracker>>,
    pub invoices: std::sync::Arc<tokio::sync::RwLock<crate::invoice_generator::InvoiceEngine>>,
    pub customers: std::sync::Arc<tokio::sync::RwLock<crate::customer_history::CustomerDatabase>>,
    pub tools: std::sync::Arc<tokio::sync::RwLock<crate::tool_inventory::ToolTracker>>,
    pub safety: std::sync::Arc<tokio::sync::RwLock<crate::safety_alerts::SafetyEngine>>,
    pub voice: std::sync::Arc<tokio::sync::RwLock<crate::voice_interface::ShopVoiceInterface>>,
    pub current_job: std::sync::Arc<tokio::sync::RwLock<Option<crate::ActiveJob>>>,
}

impl JeevesMechanicHandle {
    pub async fn handle_voice_command(
        &mut self,
        command: &str,
    ) -> Result<crate::MechanicResponse> {
        let intent = parse_voice_intent(command);

        match intent {
            VoiceIntent::StartJob {
                customer,
                vehicle,
                complaint,
            } => self.start_job(customer, vehicle, complaint).await,
            VoiceIntent::TorqueSpec {
                year,
                make,
                model,
                component,
            } => {
                self.get_torque_spec(year, make, model, &component)
                    .await
            }
            VoiceIntent::PartLookup { description } => self.lookup_part(&description).await,
            VoiceIntent::VisualDiagnosis { component } => {
                self.diagnose_visually(&component).await
            }
            VoiceIntent::WiringDiagram { circuit } => self.show_wiring_diagram(&circuit).await,
            VoiceIntent::OBD2Read => self.read_obd2_codes().await,
            VoiceIntent::TimeCheck => self.check_job_time().await,
            VoiceIntent::CustomerHistory { name } => self.lookup_customer_history(&name).await,
            VoiceIntent::ToolLocation { tool_name } => self.find_tool(&tool_name).await,
            VoiceIntent::SafetyCheck { procedure } => self.check_safety(&procedure).await,
            VoiceIntent::CompleteJob => self.complete_current_job().await,
            VoiceIntent::GeneralQuestion { question } => {
                self.answer_general_question(&question).await
            }
        }
    }

    async fn start_job(
        &mut self,
        customer: String,
        vehicle: crate::EquipmentInfo,
        complaint: String,
    ) -> Result<crate::MechanicResponse> {
        let job = crate::ActiveJob {
            job_id: uuid::Uuid::new_v4().to_string(),
            customer_name: customer.clone(),
            vehicle_or_equipment: vehicle.clone(),
            complaint: complaint.clone(),
            started_at: chrono::Utc::now(),
            estimated_hours: 0.0,
            tasks: vec![],
            parts_used: vec![],
            status: crate::JobStatus::Diagnosing,
            notes: vec![],
        };

        *self.current_job.write().await = Some(job.clone());

        let mut tracker = self.time_tracker.write().await;
        tracker.start_job(&job).await?;
        drop(tracker);

        let customers = self.customers.read().await;
        let history = customers.get_history(&customer).await?;
        drop(customers);

        let history_note = if let Some(h) = history {
            format!(
                " Customer history: {} previous visits. Last visit: {}.",
                h.visit_count, h.last_visit_date
            )
        } else {
            " New customer.".to_string()
        };

        Ok(crate::MechanicResponse::VoiceAndVisual {
            voice: format!(
                "Job started for {}. {} {} {}. Complaint: {}.{}",
                customer, vehicle.year, vehicle.make, vehicle.model, complaint, history_note
            ),
            visual: Some(crate::MechanicVisual::JobCard { job }),
            data: None,
        })
    }

    async fn get_torque_spec(
        &self,
        year: u32,
        make: String,
        model: String,
        component: &str,
    ) -> Result<crate::MechanicResponse> {
        let manuals = self.manuals.read().await;
        let spec = manuals
            .find_torque_spec(year, &make, &model, component)
            .await?;
        drop(manuals);

        if let Some(s) = spec {
            Ok(crate::MechanicResponse::VoiceAndVisual {
                voice: format!(
                    "{} {} {} {}: Torque to {} {}. {}",
                    year,
                    make,
                    model,
                    component,
                    s.torque_value,
                    torque_unit_label(s.unit),
                    s.sequence.clone().unwrap_or_default()
                ),
                visual: Some(crate::MechanicVisual::TorqueSpec { spec: s }),
                data: None,
            })
        } else {
            Ok(crate::MechanicResponse::VoiceOnly {
                voice: format!(
                    "I don't have the torque spec for that {} {} {} {} in my library.",
                    year, make, model, component
                ),
            })
        }
    }

    async fn lookup_part(&self, description: &str) -> Result<crate::MechanicResponse> {
        let parts = self.parts.read().await;
        let results = parts.search(description).await?;
        drop(parts);

        if results.is_empty() {
            return Ok(crate::MechanicResponse::VoiceOnly {
                voice: "No parts found matching that description.".to_string(),
            });
        }

        let top = &results[0];
        Ok(crate::MechanicResponse::VoiceAndVisual {
            voice: format!(
                "Best match: {}. Part number {}. List price ${:.2}. Available from {}.",
                top.description, top.part_number, top.list_price, top.preferred_supplier
            ),
            visual: Some(crate::MechanicVisual::PartsList { parts: results }),
            data: None,
        })
    }

    async fn diagnose_visually(&self, component: &str) -> Result<crate::MechanicResponse> {
        let mut visual = self.visual.write().await;
        let diagnosis = visual.analyze_component(component).await?;
        drop(visual);

        Ok(crate::MechanicResponse::VoiceAndVisual {
            voice: diagnosis.description,
            visual: Some(crate::MechanicVisual::DiagnosisOverlay {
                image: diagnosis.annotated_image,
            }),
            data: None,
        })
    }

    async fn show_wiring_diagram(&self, circuit: &str) -> Result<crate::MechanicResponse> {
        let wiring = self.wiring.read().await;
        let diagram = wiring.find_circuit(circuit).await?;
        drop(wiring);

        Ok(crate::MechanicResponse::VoiceAndVisual {
            voice: format!(
                "Showing {} wiring diagram. Trace the {} wire from {} to {}.",
                circuit, diagram.wire_color, diagram.source, diagram.destination
            ),
            visual: Some(crate::MechanicVisual::WiringDiagram { diagram }),
            data: None,
        })
    }

    async fn read_obd2_codes(&self) -> Result<crate::MechanicResponse> {
        let mut obd2 = self.obd2.write().await;
        let codes = obd2.read_codes().await?;
        drop(obd2);

        if codes.is_empty() {
            return Ok(crate::MechanicResponse::VoiceOnly {
                voice: "No codes present. System is clean.".to_string(),
            });
        }

        let code_descriptions: Vec<String> = codes
            .iter()
            .map(|c| format!("{}: {}", c.code, c.description))
            .collect();

        Ok(crate::MechanicResponse::VoiceAndVisual {
            voice: format!(
                "Found {} codes. {}",
                codes.len(),
                code_descriptions.join(". ")
            ),
            visual: Some(crate::MechanicVisual::OBD2Codes { codes }),
            data: None,
        })
    }

    async fn check_job_time(&self) -> Result<crate::MechanicResponse> {
        let job = self.current_job.read().await;
        if let Some(ref job) = *job {
            let elapsed = chrono::Utc::now() - job.started_at;
            let hours = elapsed.num_minutes() as f32 / 60.0;
            Ok(crate::MechanicResponse::VoiceOnly {
                voice: format!(
                    "Current job for {} has been running for {:.1} hours.",
                    job.customer_name, hours
                ),
            })
        } else {
            Ok(crate::MechanicResponse::VoiceOnly {
                voice: r#"No active job. Say "start job" to begin."#.to_string(),
            })
        }
    }

    async fn lookup_customer_history(&self, name: &str) -> Result<crate::MechanicResponse> {
        let customers = self.customers.read().await;
        let history = if name.len() >= 5 && name.chars().all(|c| c.is_ascii_alphanumeric()) {
            customers.lookup_by_plate(name).await?
        } else {
            customers.get_history(name).await?
        };
        drop(customers);

        if let Some(h) = history {
            Ok(crate::MechanicResponse::VoiceAndVisual {
                voice: format!(
                    "{} has been here {} times. Last visit: {}. Common issues: {}.",
                    h.customer_name,
                    h.visit_count,
                    h.last_visit_date,
                    h.common_issues.join(", ")
                ),
                visual: Some(crate::MechanicVisual::CustomerHistory { history: h }),
                data: None,
            })
        } else {
            Ok(crate::MechanicResponse::VoiceOnly {
                voice: format!("No history found for {name}. New customer."),
            })
        }
    }

    async fn find_tool(&self, tool_name: &str) -> Result<crate::MechanicResponse> {
        let tools = self.tools.read().await;
        let location = tools.find_tool(tool_name).await?;
        drop(tools);

        if let Some(loc) = location {
            Ok(crate::MechanicResponse::VoiceOnly {
                voice: format!(
                    "{} is in {}. Last seen: {}. Checked out by: {}.",
                    loc.tool_name,
                    loc.location,
                    loc.last_seen,
                    loc.checked_out_by.unwrap_or_else(|| "Nobody".to_string())
                ),
            })
        } else {
            Ok(crate::MechanicResponse::VoiceOnly {
                voice: format!("{tool_name} not found in inventory."),
            })
        }
    }

    async fn check_safety(&self, procedure: &str) -> Result<crate::MechanicResponse> {
        let safety = self.safety.read().await;
        let alert = safety.check_procedure(procedure).await?;
        drop(safety);

        if let Some(a) = alert {
            Ok(crate::MechanicResponse::VoiceAndVisual {
                voice: format!(
                    "SAFETY ALERT: {}. Required PPE: {}. Procedure: {}",
                    a.hazard,
                    a.required_ppe.join(", "),
                    a.procedure
                ),
                visual: Some(crate::MechanicVisual::SafetyAlert { alert: a }),
                data: None,
            })
        } else {
            Ok(crate::MechanicResponse::VoiceOnly {
                voice: "No special safety requirements. Use standard shop safety.".to_string(),
            })
        }
    }

    async fn complete_current_job(&mut self) -> Result<crate::MechanicResponse> {
        let job = self.current_job.write().await.take();
        if let Some(job) = job {
            let mut tracker = self.time_tracker.write().await;
            let summary = tracker.complete_job(&job.job_id).await?;
            drop(tracker);

            let mut invoices = self.invoices.write().await;
            let invoice = invoices.generate_invoice(&job, &summary).await?;
            drop(invoices);

            let mut customers = self.customers.write().await;
            customers.add_visit(&job, invoice.total).await?;
            drop(customers);

            Ok(crate::MechanicResponse::VoiceAndVisual {
                voice: format!(
                    "Job complete for {}. Total time: {:.1} hours. Invoice {} for ${:.2}.",
                    job.customer_name, summary.total_hours, invoice.invoice_number, invoice.total
                ),
                visual: Some(crate::MechanicVisual::InvoicePreview { invoice }),
                data: None,
            })
        } else {
            Ok(crate::MechanicResponse::VoiceOnly {
                voice: "No active job to complete.".to_string(),
            })
        }
    }

    async fn answer_general_question(&self, question: &str) -> Result<crate::MechanicResponse> {
        let manuals = self.manuals.read().await;
        let procedures = manuals.search_procedures(question).await?;
        drop(manuals);

        if let Some(proc) = procedures.first() {
            Ok(crate::MechanicResponse::VoiceOnly {
                voice: format!("{}: {}", proc.title, proc.snippet),
            })
        } else {
            Ok(crate::MechanicResponse::VoiceOnly {
                voice: format!("You asked: {question}. I'll look that up in my manuals."),
            })
        }
    }
}

use crate::VoiceIntent;

fn parse_voice_intent(command: &str) -> VoiceIntent {
    let lower = command.to_lowercase();

    if lower.contains("start job") || lower.contains("new job") {
        return VoiceIntent::StartJob {
            customer: "Unknown".to_string(),
            vehicle: crate::EquipmentInfo::default(),
            complaint: "Unknown".to_string(),
        };
    }

    if lower.contains("torque") {
        if let Some((year, make, model, component)) = parse_torque_query(command) {
            return VoiceIntent::TorqueSpec {
                year,
                make,
                model,
                component,
            };
        }
        return VoiceIntent::TorqueSpec {
            year: 0,
            make: "Unknown".to_string(),
            model: "Unknown".to_string(),
            component: "unknown".to_string(),
        };
    }

    if lower.contains("part") || lower.contains("need a") {
        return VoiceIntent::PartLookup {
            description: command.to_string(),
        };
    }

    if lower.contains("wiring") || lower.contains("diagram") {
        return VoiceIntent::WiringDiagram {
            circuit: command.to_string(),
        };
    }

    if lower.contains("code") || lower.contains("check engine") || lower.contains("obd") {
        return VoiceIntent::OBD2Read;
    }

    if lower.contains("time") || lower.contains("how long") {
        return VoiceIntent::TimeCheck;
    }

    if lower.contains("history") || lower.contains("been here before") || lower.contains("plate") {
        let name = extract_after_keywords(command, &["history for", "customer", "plate"]);
        return VoiceIntent::CustomerHistory { name };
    }

    if lower.contains("tool") || lower.contains("where is") || lower.contains("where's") {
        let tool_name = extract_after_keywords(command, &["where is", "where's", "find"]);
        return VoiceIntent::ToolLocation { tool_name };
    }

    if lower.contains("safety") || lower.contains("dangerous") || lower.contains("hazard") {
        return VoiceIntent::SafetyCheck {
            procedure: command.to_string(),
        };
    }

    if lower.contains("done") || lower.contains("complete") || lower.contains("finish") {
        return VoiceIntent::CompleteJob;
    }

    VoiceIntent::GeneralQuestion {
        question: command.to_string(),
    }
}

fn extract_after_keywords(text: &str, keywords: &[&str]) -> String {
    let lower = text.to_lowercase();
    for kw in keywords {
        if let Some(pos) = lower.find(kw) {
            let rest = text[pos + kw.len()..].trim();
            if !rest.is_empty() {
                return rest.to_string();
            }
        }
    }
    "Unknown".to_string()
}

fn mechanic_response_to_ta(response: crate::MechanicResponse) -> TAResponse {
    match response {
        crate::MechanicResponse::VoiceOnly { voice } => TAResponse::Brief { text: voice },
        crate::MechanicResponse::VoiceAndVisual { voice, .. } => TAResponse::Brief { text: voice },
        crate::MechanicResponse::VisualOnly { .. } => {
            TAResponse::Brief { text: "See display.".to_string() }
        }
        crate::MechanicResponse::RequiresConfirmation { voice, .. } => {
            TAResponse::Brief { text: voice }
        }
    }
}
