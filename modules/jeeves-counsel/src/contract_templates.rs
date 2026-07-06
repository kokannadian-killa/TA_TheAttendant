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
//! Contract Templates — Pre-built fair contracts and missing-clause suggestions.

use anyhow::Result;
use std::collections::HashMap;
use std::path::PathBuf;

use crate::{ContractTemplate, ContractType, MissingClause};

pub struct TemplateEngine {
    templates: HashMap<String, ContractTemplate>,
}

#[derive(Debug, Clone)]
pub struct SuggestedClause {
    pub clause_name: String,
    pub suggested_language: String,
    pub source_template: String,
    pub rationale: String,
}

impl TemplateEngine {
    pub async fn new(_data_dir: PathBuf) -> Result<Self> {
        let mut templates = HashMap::new();

        templates.insert(
            "freelance_design".into(),
            ContractTemplate {
                template_id: "freelance_design".into(),
                contract_type: ContractType::FreelanceContract,
                industry: "creative".into(),
                jurisdiction: "general".into(),
                content: Self::freelance_design_template(),
                protections_included: vec![
                    "Payment terms (Net 15, late fees)".into(),
                    "Kill fee (50% if canceled mid-project)".into(),
                    "IP ownership (pre-existing work retained)".into(),
                    "Limited warranty (30 days)".into(),
                    "Liability cap (contract value)".into(),
                    "Clear scope of work (Exhibit A)".into(),
                ],
                last_updated: chrono::Utc::now(),
            },
        );

        templates.insert(
            "consulting".into(),
            ContractTemplate {
                template_id: "consulting".into(),
                contract_type: ContractType::ServiceAgreement,
                industry: "consulting".into(),
                jurisdiction: "general".into(),
                content: Self::consulting_template(),
                protections_included: vec![
                    "Net 15 payment terms".into(),
                    "Expense reimbursement".into(),
                    "IP ownership (methods excluded)".into(),
                    "Mutual NDA".into(),
                    "30-day termination notice".into(),
                    "Liability cap".into(),
                ],
                last_updated: chrono::Utc::now(),
            },
        );

        templates.insert(
            "lease_checklist".into(),
            ContractTemplate {
                template_id: "lease_checklist".into(),
                contract_type: ContractType::LeaseAgreement,
                industry: "rental".into(),
                jurisdiction: "general".into(),
                content: Self::lease_checklist(),
                protections_included: vec![
                    "Security deposit limits".into(),
                    "Landlord repair obligations".into(),
                    "Entry notice (24–48 hours)".into(),
                    "Early termination conditions".into(),
                ],
                last_updated: chrono::Utc::now(),
            },
        );

        Ok(Self { templates })
    }

    pub async fn get_template(
        &self,
        contract_type: ContractType,
        industry: &str,
    ) -> Result<ContractTemplate> {
        for template in self.templates.values() {
            if template.contract_type == contract_type && template.industry == industry {
                return Ok(template.clone());
            }
        }

        for template in self.templates.values() {
            if template.contract_type == contract_type {
                return Ok(template.clone());
            }
        }

        self.templates
            .get("freelance_design")
            .cloned()
            .ok_or_else(|| anyhow::anyhow!("No template found for {contract_type:?} in {industry}"))
    }

    /// Generate suggested language for clauses missing from a reviewed contract.
    pub fn suggest_missing_clauses(
        &self,
        missing: &[MissingClause],
        contract_type: ContractType,
        industry: &str,
    ) -> Vec<SuggestedClause> {
        let template_id = self
            .templates
            .values()
            .find(|t| t.contract_type == contract_type && (t.industry == industry || industry == "all"))
            .or_else(|| {
                self.templates
                    .values()
                    .find(|t| t.contract_type == contract_type)
            })
            .map(|t| t.template_id.clone())
            .unwrap_or_else(|| "freelance_design".to_string());

        missing
            .iter()
            .map(|m| SuggestedClause {
                clause_name: m.clause_name.clone(),
                suggested_language: m.standard_language.clone(),
                source_template: template_id.clone(),
                rationale: m.why_it_matters.clone(),
            })
            .collect()
    }

    fn freelance_design_template() -> String {
        r#"FREELANCE DESIGN AGREEMENT

1. SERVICES — Contractor provides design services per Exhibit A (Scope of Work).
2. PAYMENT — Net 15; 1.5% monthly late fee after 30 days past due.
3. KILL FEE — 50% of project fee plus costs incurred if Client terminates mid-project.
4. INTELLECTUAL PROPERTY — Contractor retains pre-existing IP; Client owns final deliverables upon full payment.
5. WARRANTY — 30-day conformance warranty; remedy is correction only.
6. LIMITATION OF LIABILITY — Capped at total fees paid; no consequential damages.
7. INDEPENDENT CONTRACTOR — Not an employee relationship.
"#
        .to_string()
    }

    fn consulting_template() -> String {
        r#"CONSULTING AGREEMENT

1. SERVICES — Professional consulting per Exhibit A.
2. COMPENSATION — Hourly rate; Net 15 payment terms.
3. EXPENSES — Reimbursed with prior approval and receipts.
4. INTELLECTUAL PROPERTY — Consultant retains methods/tools; Client licenses deliverables.
5. CONFIDENTIALITY — Mutual NDA obligations.
6. TERMINATION — Either party, 30 days written notice; payment for work completed.
7. LIMITATION OF LIABILITY — Capped at fees paid under this agreement.
"#
        .to_string()
    }

    fn lease_checklist() -> String {
        r#"LEASE REVIEW CHECKLIST

☐ Rent amount, due date, and late fee limits
☐ Security deposit return conditions
☐ Landlord repair obligations (HVAC, plumbing, structural)
☐ 24–48 hour entry notice requirement
☐ Early termination and notice to vacate
☐ RED FLAGS: auto-renewal, as-is clause, vague extra charges
"#
        .to_string()
    }
}
