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
//! Signature Checker — Detects blank signature blocks and incomplete signature pages.

use anyhow::Result;
use regex::Regex;

use crate::{FlagSeverity, ParsedDocument};

pub struct SignatureChecker;

impl SignatureChecker {
    pub async fn new() -> Result<Self> {
        Ok(Self)
    }

    pub async fn check(&self, parsed: &ParsedDocument) -> Result<Vec<SignatureIssue>> {
        let mut issues = Vec::new();

        for page in &parsed.pages {
            if !page.has_signature && !page.text.to_lowercase().contains("signature") {
                continue;
            }

            let blank_sig = Regex::new(r"(?i)(?:signature|signed)[^\n]{0,40}_{3,}")?;
            if blank_sig.is_match(&page.text) {
                issues.push(SignatureIssue {
                    issue_type: SignatureIssueType::BlankSignatureLine,
                    description: "Blank signature line detected — do not sign until terms are final."
                        .to_string(),
                    severity: FlagSeverity::HighRisk,
                    page_number: Some(page.page_number),
                });
            }

            let blank_date = Regex::new(r"(?i)date\s*:?\s*_{3,}|date\s*\[\s*\]")?;
            if blank_date.is_match(&page.text) || (page.has_date_field && !has_filled_date(&page.text))
            {
                issues.push(SignatureIssue {
                    issue_type: SignatureIssueType::BlankDateField,
                    description: "Date field appears blank — fill in the date when signing.".to_string(),
                    severity: FlagSeverity::Warning,
                    page_number: Some(page.page_number),
                });
            }

            let initials = Regex::new(r"(?i)initial(?:s)?\s*:?\s*_{3,}")?;
            if initials.is_match(&page.text) {
                issues.push(SignatureIssue {
                    issue_type: SignatureIssueType::MissingInitials,
                    description: "Initials line is blank — initial each page or section as required."
                        .to_string(),
                    severity: FlagSeverity::Warning,
                    page_number: Some(page.page_number),
                });
            }

            if page.is_blank {
                issues.push(SignatureIssue {
                    issue_type: SignatureIssueType::SignaturePageMismatch,
                    description: "Signature page appears blank — verify it matches the contract body."
                        .to_string(),
                    severity: FlagSeverity::HighRisk,
                    page_number: Some(page.page_number),
                });
            }
        }

        let lower = parsed.full_text.to_lowercase();
        if lower.contains("witness") && lower.contains("____") {
            issues.push(SignatureIssue {
                issue_type: SignatureIssueType::MissingWitnessSignature,
                description: "Witness signature line appears unfilled.".to_string(),
                severity: FlagSeverity::Warning,
                page_number: None,
            });
        }

        if lower.contains("notary") && lower.contains("____") {
            issues.push(SignatureIssue {
                issue_type: SignatureIssueType::NotaryRequiredButMissing,
                description: "Notary block appears incomplete.".to_string(),
                severity: FlagSeverity::Warning,
                page_number: None,
            });
        }

        Ok(issues)
    }
}

fn has_filled_date(text: &str) -> bool {
    let re = Regex::new(r"(?i)date\s*:?\s*\d{1,2}[/\-]\d{1,2}[/\-]\d{2,4}").unwrap();
    re.is_match(text)
}

#[derive(Debug, Clone)]
pub struct SignatureIssue {
    pub issue_type: SignatureIssueType,
    pub description: String,
    pub severity: FlagSeverity,
    pub page_number: Option<u32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SignatureIssueType {
    BlankSignatureLine,
    BlankDateField,
    PreSignedDocument,
    MissingInitials,
    PageAddedAfterAgreement,
    SignaturePageMismatch,
    MissingWitnessSignature,
    NotaryRequiredButMissing,
}
