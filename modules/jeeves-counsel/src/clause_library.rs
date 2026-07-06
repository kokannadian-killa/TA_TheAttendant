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
//! Clause Library — SQLite database of standard protective clauses by industry.

use anyhow::Result;
use rusqlite::{params, Connection};
use std::path::PathBuf;
use std::sync::Mutex;

use crate::{ContractType, CounselConfig, FlagSeverity, MissingClause, ParsedDocument};

pub struct ClauseLibrary {
    db: Mutex<Connection>,
}

impl ClauseLibrary {
    pub async fn load(data_dir: PathBuf) -> Result<Self> {
        std::fs::create_dir_all(&data_dir)?;
        let db_path = data_dir.join("clauses.db");
        let db = Connection::open(&db_path)?;

        db.execute_batch(
            "CREATE TABLE IF NOT EXISTS standard_clauses (
                id TEXT PRIMARY KEY,
                clause_name TEXT NOT NULL,
                contract_types TEXT NOT NULL,
                industries TEXT NOT NULL,
                importance TEXT NOT NULL,
                standard_language TEXT NOT NULL,
                explanation TEXT NOT NULL,
                why_it_matters TEXT NOT NULL,
                keywords TEXT NOT NULL
            );",
        )?;

        let count: i64 =
            db.query_row("SELECT COUNT(*) FROM standard_clauses", [], |row| row.get(0))?;

        if count == 0 {
            seed_clauses(&db)?;
        }

        Ok(Self {
            db: Mutex::new(db),
        })
    }

    pub async fn find_missing_clauses(
        &self,
        parsed: &ParsedDocument,
        contract_type: ContractType,
        config: &CounselConfig,
    ) -> Result<Vec<MissingClause>> {
        let contract_type_str = format!("{contract_type:?}");
        let db = self.db.lock().map_err(|e| anyhow::anyhow!("clause db lock: {e}"))?;
        let mut stmt = db.prepare(
            "SELECT clause_name, importance, standard_language, explanation, why_it_matters, keywords
             FROM standard_clauses
             WHERE contract_types LIKE ?1
                OR contract_types LIKE '%Unknown%'",
        )?;

        let text = parsed.full_text.to_lowercase();
        let mut missing = Vec::new();

        let rows = stmt.query_map(params![format!("%{contract_type_str}%")], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, String>(3)?,
                row.get::<_, String>(4)?,
                row.get::<_, String>(5)?,
            ))
        })?;

        for row in rows {
            let (name, importance, language, explanation, why, keywords) = row?;
            if !clause_applies_to_industry(&name, config) {
                continue;
            }
            if detect_clause_presence(&text, &keywords) {
                continue;
            }
            missing.push(MissingClause {
                clause_name: name,
                importance: parse_severity(&importance),
                explanation,
                standard_language: language,
                why_it_matters: why,
            });
        }

        Ok(filter_missing_by_tolerance(missing, config))
    }
}

fn clause_applies_to_industry(_name: &str, _config: &CounselConfig) -> bool {
    // All seeded clauses include "all" industry; future rows can filter here.
    true
}

fn parse_severity(s: &str) -> FlagSeverity {
    match s {
        "DealBreaker" => FlagSeverity::DealBreaker,
        "HighRisk" => FlagSeverity::HighRisk,
        "Warning" => FlagSeverity::Warning,
        _ => FlagSeverity::Info,
    }
}

fn detect_clause_presence(text: &str, keywords_csv: &str) -> bool {
    keywords_csv
        .split(',')
        .map(str::trim)
        .filter(|k| !k.is_empty())
        .any(|keyword| text.contains(keyword))
}

fn filter_missing_by_tolerance(
    missing: Vec<MissingClause>,
    config: &CounselConfig,
) -> Vec<MissingClause> {
    match config.risk_tolerance {
        crate::RiskTolerance::Conservative => missing,
        crate::RiskTolerance::Moderate => missing
            .into_iter()
            .filter(|m| m.importance != FlagSeverity::Info)
            .collect(),
        crate::RiskTolerance::Aggressive => missing
            .into_iter()
            .filter(|m| {
                matches!(
                    m.importance,
                    FlagSeverity::HighRisk | FlagSeverity::DealBreaker
                )
            })
            .collect(),
    }
}

fn seed_clauses(db: &Connection) -> Result<()> {
    let clauses = [
        (
            "payment_terms",
            "Payment Terms and Late Fees",
            "FreelanceContract,ServiceAgreement",
            "all,creative,consulting",
            "HighRisk",
            "Payment is due within 15 days of invoice date. A late fee of 1.5% per month applies to balances over 30 days past due.",
            "Defines when payment is due and consequences of late payment.",
            "Without late fees, clients have no incentive to pay on time.",
            "late fee,net 15,payment due,invoice",
        ),
        (
            "kill_fee",
            "Kill Fee / Cancellation Fee",
            "FreelanceContract,ServiceAgreement",
            "all,creative,consulting",
            "HighRisk",
            "If Client terminates after work has begun, Client shall pay a kill fee equal to 50% of the total project fee plus costs incurred to date.",
            "Protects against mid-project cancellation without compensation.",
            "Without a kill fee, a client can cancel after most work is done and pay little or nothing.",
            "kill fee,cancellation fee,terminate,termination fee",
        ),
        (
            "ip_ownership",
            "Intellectual Property Ownership",
            "FreelanceContract,EmploymentAgreement,ServiceAgreement",
            "all,technology,creative",
            "DealBreaker",
            "Contractor retains pre-existing IP. Client receives ownership of final deliverables upon full payment only.",
            "Clarifies who owns deliverables vs. tools and side projects.",
            "Broad IP clauses can claim your entire portfolio and personal projects.",
            "intellectual property,ip ownership,work for hire,pre-existing",
        ),
        (
            "scope_of_work",
            "Clear Scope of Work",
            "FreelanceContract,ServiceAgreement",
            "all",
            "Warning",
            "Scope is limited to deliverables in Exhibit A. Out-of-scope work requires a written change order.",
            "Prevents unpaid scope creep.",
            "Vague scope leads to unpaid overtime and disputes.",
            "scope of work,exhibit a,change order,deliverables",
        ),
        (
            "warranty",
            "Limited Warranty",
            "FreelanceContract,SalesContract,ServiceAgreement",
            "all",
            "Warning",
            "Deliverables will conform to specifications for 30 days. Sole remedy is correction of non-conforming work.",
            "Limits liability to fixing mistakes.",
            "Without limits, clients can demand refunds months later for unrelated issues.",
            "warranty,warrants,conform to specifications",
        ),
        (
            "liability_cap",
            "Limitation of Liability",
            "FreelanceContract,ServiceAgreement,SalesContract",
            "all,technology,consulting",
            "HighRisk",
            "Total liability shall not exceed fees paid under this agreement. No indirect or consequential damages.",
            "Caps exposure at contract value.",
            "Uncapped liability can exceed years of revenue from a single claim.",
            "limitation of liability,liability shall not exceed,consequential damages",
        ),
        (
            "confidentiality_term",
            "Confidentiality Term Limit",
            "NonDisclosureAgreement,FreelanceContract,EmploymentAgreement",
            "all,technology",
            "Warning",
            "Confidentiality obligations expire after 3 years except for trade secrets.",
            "Prevents perpetual gag obligations.",
            "Perpetual NDAs can restrict you indefinitely after the relationship ends.",
            "confidentiality,non-disclosure,nda,trade secret",
        ),
        (
            "dispute_resolution",
            "Balanced Dispute Resolution",
            "FreelanceContract,ServiceAgreement,LeaseAgreement",
            "all",
            "Warning",
            "Disputes resolved in courts of [Jurisdiction] or by mutually agreed arbitration.",
            "Preserves access to courts unless both parties agree otherwise.",
            "Mandatory arbitration and jury waivers favor the drafting party.",
            "dispute resolution,governing law,jurisdiction,arbitration",
        ),
    ];

    for (id, name, types, industries, importance, language, explanation, why, keywords) in clauses {
        db.execute(
            "INSERT OR REPLACE INTO standard_clauses
             (id, clause_name, contract_types, industries, importance, standard_language, explanation, why_it_matters, keywords)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
            params![
                id, name, types, industries, importance, language, explanation, why, keywords
            ],
        )?;
    }

    Ok(())
}
