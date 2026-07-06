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
//! Plain English Translator — Summarizes flagged clauses in understandable language.

use anyhow::Result;

use crate::{ContractFlag, FlagSeverity, ParsedDocument, PlainEnglishSummary};

pub struct PlainEnglishTranslator;

impl PlainEnglishTranslator {
    pub async fn new() -> Result<Self> {
        Ok(Self)
    }

    pub async fn translate(
        &self,
        parsed: &ParsedDocument,
        flags: &[ContractFlag],
    ) -> Result<PlainEnglishSummary> {
        let summary = self.generate_summary(parsed, flags).await?;
        let full = self.translate_full_text(parsed).await?;
        let obligations = self.extract_obligations(parsed).await?;
        let rights = self.extract_rights(parsed).await?;
        let risks = self.summarize_flagged_clauses(flags).await?;

        Ok(PlainEnglishSummary {
            summary,
            full_text: full,
            key_points: self.extract_key_points(parsed, flags).await?,
            obligations,
            rights,
            risks,
        })
    }

    async fn generate_summary(
        &self,
        parsed: &ParsedDocument,
        flags: &[ContractFlag],
    ) -> Result<String> {
        let deal_breakers = flags
            .iter()
            .filter(|f| f.severity == FlagSeverity::DealBreaker)
            .count();
        let high_risks = flags
            .iter()
            .filter(|f| f.severity == FlagSeverity::HighRisk)
            .count();

        let risk_summary = if deal_breakers > 0 {
            format!(
                "I must advise caution, sir: {deal_breakers} deal-breaker issue(s) require amendment before signing."
            )
        } else if high_risks > 0 {
            format!(
                "There are {high_risks} significant risk(s) worth negotiating before you sign."
            )
        } else if flags.is_empty() {
            "No major red flags detected, though a licensed attorney should still review.".to_string()
        } else {
            "Minor concerns only — review flagged items before signing.".to_string()
        };

        let flagged_summary = if flags.is_empty() {
            String::new()
        } else {
            format!(
                " Flagged: {}.",
                flags
                    .iter()
                    .take(3)
                    .map(|f| f.issue.as_str())
                    .collect::<Vec<_>>()
                    .join("; ")
            )
        };

        Ok(format!(
            "This is a {}-page {}. {}{}",
            parsed.metadata.page_count.max(1),
            self.guess_contract_type(parsed),
            risk_summary,
            flagged_summary
        ))
    }

    /// Plain-English summaries of each flagged clause.
    async fn summarize_flagged_clauses(&self, flags: &[ContractFlag]) -> Result<Vec<String>> {
        Ok(flags
            .iter()
            .map(|f| {
                let severity = match f.severity {
                    FlagSeverity::DealBreaker => "CRITICAL",
                    FlagSeverity::HighRisk => "HIGH",
                    FlagSeverity::Warning => "WARNING",
                    FlagSeverity::Info => "INFO",
                };
                if f.clause_text.is_empty() {
                    format!("[{severity}] {} — {}", f.issue, f.explanation)
                } else {
                    format!(
                        "[{severity}] {} — {} Excerpt: \"{}\"",
                        f.issue,
                        f.explanation,
                        truncate(&f.clause_text, 120)
                    )
                }
            })
            .collect())
    }

    async fn translate_full_text(&self, parsed: &ParsedDocument) -> Result<String> {
        let mut plain = parsed.full_text.clone();

        let replacements = [
            ("party of the first part", "you"),
            ("party of the second part", "the other party"),
            ("hereinafter referred to as", "called"),
            (
                "indemnify and hold harmless",
                "pay for their legal costs if they get sued because of",
            ),
            ("in perpetuity", "forever"),
            (
                "sole discretion",
                "complete control, without needing your approval",
            ),
            ("reasonable efforts", "trying, but not guaranteeing"),
            ("best efforts", "trying very hard, but still not guaranteeing"),
            (
                "time is of the essence",
                "deadlines are strict and late delivery is a breach",
            ),
            (
                "force majeure",
                "emergencies beyond anyone's control (disasters, wars, etc.)",
            ),
            ("whereas", "given that"),
            ("notwithstanding", "despite"),
        ];

        for (from, to) in replacements {
            plain = plain.replace(from, to);
        }

        Ok(plain)
    }

    async fn extract_key_points(
        &self,
        parsed: &ParsedDocument,
        flags: &[ContractFlag],
    ) -> Result<Vec<String>> {
        let mut points = Vec::new();
        let text = parsed.full_text.to_lowercase();

        if text.contains("payment") || text.contains("fee") {
            points.push("Payment terms are defined.".to_string());
        }
        if text.contains("terminate") || text.contains("cancellation") {
            points.push("Termination/cancellation rules apply.".to_string());
        }
        if text.contains("intellectual property") || text.contains(" ip ") {
            points.push("Intellectual property ownership is addressed.".to_string());
        }
        if text.contains("confidential") || text.contains("nda") {
            points.push("Confidentiality obligations apply.".to_string());
        }
        if !flags.is_empty() {
            points.push(format!("{} clause(s) flagged for review.", flags.len()));
        }

        Ok(points)
    }

    async fn extract_obligations(&self, parsed: &ParsedDocument) -> Result<Vec<String>> {
        let mut obligations = Vec::new();
        let text = parsed.full_text.to_lowercase();

        if text.contains("shall deliver") || text.contains("will provide") {
            obligations.push("You must deliver the work described.".to_string());
        }
        if text.contains("maintain confidentiality") || text.contains("keep confidential") {
            obligations.push("You must keep their information confidential.".to_string());
        }
        if text.contains("indemnify") {
            obligations
                .push("You may have to cover their legal costs in some situations.".to_string());
        }

        Ok(obligations)
    }

    async fn extract_rights(&self, parsed: &ParsedDocument) -> Result<Vec<String>> {
        let mut rights = Vec::new();
        let text = parsed.full_text.to_lowercase();

        if text.contains("shall pay") || text.contains("payment") {
            rights.push("They must pay you as agreed.".to_string());
        }
        if text.contains("warrant") || text.contains("guarantee") {
            rights.push("They provide certain warranties or guarantees.".to_string());
        }

        Ok(rights)
    }

    fn guess_contract_type(&self, parsed: &ParsedDocument) -> String {
        let text = parsed.full_text.to_lowercase();
        if text.contains("employment") {
            return "employment agreement".to_string();
        }
        if text.contains("freelance") || text.contains("independent contractor") {
            return "freelance contract".to_string();
        }
        if text.contains("lease") || text.contains("rent") {
            return "lease agreement".to_string();
        }
        if text.contains("non-disclosure") || text.contains("confidentiality") {
            return "NDA".to_string();
        }
        "contract".to_string()
    }
}

fn truncate(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        return s.to_string();
    }
    format!("{}…", s.chars().take(max).collect::<String>())
}
