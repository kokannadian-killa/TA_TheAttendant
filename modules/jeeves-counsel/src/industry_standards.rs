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
//! Industry Standards — SQLite-backed norms for contract comparison.

use anyhow::Result;
use rusqlite::{params, Connection};
use std::path::PathBuf;
use std::sync::Mutex;

use crate::{AnalyzedContract, ComparisonReport, ContractType};

pub struct StandardDatabase {
    db: Mutex<Connection>,
}

#[derive(Debug, Clone)]
struct IndustryStandard {
    #[allow(dead_code)]
    industry: String,
    #[allow(dead_code)]
    contract_type: String,
    metric: String,
    typical_value: String,
    keywords_present: Vec<String>,
    keywords_missing: Vec<String>,
}

impl StandardDatabase {
    pub async fn load(data_dir: PathBuf) -> Result<Self> {
        std::fs::create_dir_all(&data_dir)?;
        let db_path = data_dir.join("standards.db");
        let db = Connection::open(&db_path)?;

        db.execute_batch(
            "CREATE TABLE IF NOT EXISTS industry_standards (
                id TEXT PRIMARY KEY,
                industry TEXT NOT NULL,
                contract_type TEXT NOT NULL,
                metric TEXT NOT NULL,
                typical_value TEXT NOT NULL,
                range_min TEXT NOT NULL,
                range_max TEXT NOT NULL,
                keywords_present TEXT NOT NULL,
                keywords_missing TEXT NOT NULL,
                sample_size INTEGER NOT NULL
            );",
        )?;

        let count: i64 =
            db.query_row("SELECT COUNT(*) FROM industry_standards", [], |row| row.get(0))?;

        if count == 0 {
            seed_standards(&db)?;
        }

        Ok(Self {
            db: Mutex::new(db),
        })
    }

    pub async fn compare(&self, contract: &AnalyzedContract) -> Result<ComparisonReport> {
        let contract_type = format!("{:?}", contract.contract_type);
        let db = self.db.lock().map_err(|e| anyhow::anyhow!("standards db lock: {e}"))?;
        let mut stmt = db.prepare(
            "SELECT industry, contract_type, metric, typical_value, keywords_present, keywords_missing
             FROM industry_standards
             WHERE contract_type = ?1 OR contract_type = 'general'",
        )?;

        let text = contract.plain_english_version.to_lowercase();
        let mut present = Vec::new();
        let mut missing = Vec::new();
        let mut worse = Vec::new();
        let better = Vec::new();

        let rows = stmt.query_map(params![contract_type], |row| {
            Ok(IndustryStandard {
                industry: row.get(0)?,
                contract_type: row.get(1)?,
                metric: row.get(2)?,
                typical_value: row.get(3)?,
                keywords_present: row
                    .get::<_, String>(4)?
                    .split(',')
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(String::from)
                    .collect(),
                keywords_missing: row
                    .get::<_, String>(5)?
                    .split(',')
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(String::from)
                    .collect(),
            })
        })?;

        for standard in rows.flatten() {
            let has_keywords = standard
                .keywords_present
                .iter()
                .any(|k| text.contains(k) || contract.summary.to_lowercase().contains(k));

            if has_keywords {
                present.push(format!("{}: meets typical ({})", standard.metric, standard.typical_value));
            } else if standard
                .keywords_missing
                .iter()
                .any(|k| text.contains(k))
            {
                worse.push(format!(
                    "{}: below standard (typical: {})",
                    standard.metric, standard.typical_value
                ));
            } else {
                missing.push(format!(
                    "{}: not found (industry typical: {})",
                    standard.metric, standard.typical_value
                ));
            }
        }

        for flag in &contract.flags {
            worse.push(format!("{}: worse than standard", flag.issue));
        }
        for mc in &contract.missing_clauses {
            if !missing.iter().any(|m| m.contains(&mc.clause_name)) {
                missing.push(mc.clause_name.clone());
            }
        }

        let assessment = if worse.len() > 3 {
            "Significantly below industry standard — do not sign without major changes.".to_string()
        } else if !worse.is_empty() || missing.len() > 2 {
            "Some gaps vs. industry norms — negotiate before signing.".to_string()
        } else if present.is_empty() {
            "Insufficient data to compare; review flagged items manually.".to_string()
        } else {
            "Generally aligned with industry standards.".to_string()
        };

        Ok(ComparisonReport {
            contract_id: contract.contract_id.clone(),
            standard_template: standard_template_name(contract.contract_type),
            clauses_present: present,
            clauses_missing: missing,
            clauses_worse_than_standard: worse,
            clauses_better_than_standard: better,
            overall_assessment: assessment,
        })
    }

    pub async fn add_anonymized_data(&mut self, contract: &AnalyzedContract) -> Result<()> {
        // Store only metrics — never contract text
        let metric = match contract.contract_type {
            ContractType::FreelanceContract => "freelance_review",
            ContractType::EmploymentAgreement => "employment_review",
            ContractType::LeaseAgreement => "lease_review",
            _ => "general_review",
        };

        self.db
            .lock()
            .map_err(|e| anyhow::anyhow!("standards db lock: {e}"))?
            .execute(
            "INSERT OR IGNORE INTO industry_standards
             (id, industry, contract_type, metric, typical_value, range_min, range_max,
              keywords_present, keywords_missing, sample_size)
             VALUES (?1, 'anonymized', ?2, ?3, ?4, ?4, ?4, '', '', 1)",
            params![
                format!("anon-{}", contract.contract_id),
                format!("{:?}", contract.contract_type),
                metric,
                format!("{:?}", contract.overall_risk),
            ],
        )?;

        Ok(())
    }
}

fn standard_template_name(contract_type: ContractType) -> String {
    format!("{contract_type:?}_standard")
}

fn seed_standards(db: &Connection) -> Result<()> {
    let rows = [
        (
            "tech_freelance_payment",
            "technology",
            "FreelanceContract",
            "payment_terms",
            "Net 15",
            "Net 10",
            "Net 30",
            "net 15,late fee,payment due",
            "net 60,net 90",
            1000,
        ),
        (
            "tech_freelance_noncompete",
            "technology",
            "FreelanceContract",
            "non_compete",
            "None for contractors",
            "0 months",
            "6 months",
            "",
            "non-compete,non-competition",
            1000,
        ),
        (
            "design_freelance_revisions",
            "design",
            "FreelanceContract",
            "included_revisions",
            "3 rounds",
            "2 rounds",
            "5 rounds",
            "revision,rounds of revision",
            "",
            500,
        ),
        (
            "freelance_liability_cap",
            "general",
            "FreelanceContract",
            "liability_cap",
            "Capped at fees paid",
            "fees paid",
            "2x fees",
            "limitation of liability,shall not exceed",
            "unlimited liability",
            800,
        ),
        (
            "employment_notice",
            "general",
            "EmploymentAgreement",
            "notice_period",
            "2 weeks",
            "2 weeks",
            "3 months",
            "notice,two weeks",
            "",
            2000,
        ),
        (
            "lease_repairs",
            "rental",
            "LeaseAgreement",
            "landlord_repairs",
            "Landlord maintains HVAC/plumbing",
            "major systems",
            "all repairs",
            "landlord shall repair,maintenance",
            "as-is,as is",
            600,
        ),
    ];

    for (id, industry, ctype, metric, typical, min, max, present, missing, sample) in rows {
        db.execute(
            "INSERT OR REPLACE INTO industry_standards
             (id, industry, contract_type, metric, typical_value, range_min, range_max,
              keywords_present, keywords_missing, sample_size)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
            params![id, industry, ctype, metric, typical, min, max, present, missing, sample],
        )?;
    }

    Ok(())
}
