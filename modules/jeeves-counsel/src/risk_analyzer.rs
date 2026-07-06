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
//! Risk Analyzer — Identifies dangerous and unfair contract clauses via local pattern matching.

use anyhow::Result;
use regex::Regex;
use std::collections::{HashMap, HashSet};
use uuid::Uuid;

use crate::{ContractFlag, ContractType, CounselConfig, FlagSeverity, ParsedDocument};

pub struct RiskAnalyzer {
    #[allow(dead_code)]
    industry: String,
    #[allow(dead_code)]
    jurisdiction: String,
    patterns: HashMap<String, RiskPattern>,
    compiled: HashMap<String, Vec<Regex>>,
}

#[derive(Debug, Clone)]
struct RiskPattern {
    pattern_name: String,
    regex_patterns: Vec<String>,
    risk_description: String,
    severity: FlagSeverity,
    jurisdictions_where_unenforceable: Vec<String>,
    standard_alternative: String,
    negotiation_script: String,
}

impl RiskAnalyzer {
    pub async fn new(industry: &str, jurisdiction: &str) -> Result<Self> {
        let patterns = build_risk_patterns();
        let mut compiled = HashMap::new();
        for (id, pattern) in &patterns {
            let regs: Result<Vec<Regex>, _> = pattern
                .regex_patterns
                .iter()
                .map(|p| Regex::new(&format!("(?is){p}")))
                .collect();
            compiled.insert(id.clone(), regs?);
        }

        Ok(Self {
            industry: industry.to_string(),
            jurisdiction: jurisdiction.to_string(),
            patterns,
            compiled,
        })
    }

    pub async fn analyze(
        &self,
        parsed: &ParsedDocument,
        contract_type: ContractType,
        config: &CounselConfig,
    ) -> Result<Vec<ContractFlag>> {
        let mut flags = Vec::new();
        let mut seen = HashSet::new();
        let text = &parsed.full_text;

        for (pattern_id, pattern) in &self.patterns {
            if seen.contains(pattern_id) {
                continue;
            }

            let Some(regexes) = self.compiled.get(pattern_id) else {
                continue;
            };

            for regex in regexes {
                if let Some(mat) = regex.find(text) {
                    seen.insert(pattern_id.clone());
                    let clause_text = extract_clause_context(text, mat.start(), mat.end());

                    flags.push(ContractFlag {
                        flag_id: format!("{pattern_id}-{}", Uuid::new_v4()),
                        severity: pattern.severity,
                        clause_reference: find_clause_reference(parsed, mat.start()),
                        clause_text,
                        issue: pattern.pattern_name.clone(),
                        explanation: pattern.risk_description.clone(),
                        legal_citation: Self::get_legal_citation(
                            &pattern.jurisdictions_where_unenforceable,
                            &config.jurisdiction,
                        ),
                        industry_standard: Some(pattern.standard_alternative.clone()),
                        suggested_replacement: Some(pattern.standard_alternative.clone()),
                        negotiation_script: Some(pattern.negotiation_script.clone()),
                    });
                    break;
                }
            }
        }

        match contract_type {
            ContractType::EmploymentAgreement => {
                flags.extend(self.analyze_employment_contract(parsed).await?);
            }
            ContractType::FreelanceContract | ContractType::ServiceAgreement => {
                flags.extend(self.analyze_freelance_contract(parsed).await?);
            }
            ContractType::LeaseAgreement => {
                flags.extend(self.analyze_lease(parsed).await?);
            }
            _ => {}
        }

        Ok(filter_by_tolerance(flags, config))
    }

    fn get_legal_citation(jurisdictions: &[String], user_jurisdiction: &str) -> Option<String> {
        if jurisdictions
            .iter()
            .any(|j| j.eq_ignore_ascii_case(user_jurisdiction))
        {
            Some(format!("Likely unenforceable in {user_jurisdiction}"))
        } else {
            None
        }
    }

    async fn analyze_employment_contract(&self, parsed: &ParsedDocument) -> Result<Vec<ContractFlag>> {
        let mut flags = Vec::new();
        let text = parsed.full_text.to_lowercase();

        if text.contains("at-will") && !text.contains("severance") {
            flags.push(make_flag(
                "employment_no_severance",
                FlagSeverity::Warning,
                "At-Will Without Severance",
                "Employment is at-will with no severance provision if terminated without cause.",
                parsed,
                0,
            ));
        }

        Ok(flags)
    }

    async fn analyze_freelance_contract(&self, parsed: &ParsedDocument) -> Result<Vec<ContractFlag>> {
        let mut flags = Vec::new();
        let text = parsed.full_text.to_lowercase();

        if !text.contains("kill fee")
            && !text.contains("cancellation fee")
            && text.contains("terminat")
        {
            flags.push(make_flag(
                "freelance_no_kill_fee",
                FlagSeverity::Warning,
                "No Kill Fee on Termination",
                "Client may terminate without compensating you for work already performed.",
                parsed,
                0,
            ));
        }

        Ok(flags)
    }

    async fn analyze_lease(&self, parsed: &ParsedDocument) -> Result<Vec<ContractFlag>> {
        let mut flags = Vec::new();
        let text = parsed.full_text.to_lowercase();

        if text.contains("as-is") || text.contains("as is") {
            flags.push(make_flag(
                "lease_as_is",
                FlagSeverity::HighRisk,
                "As-Is Property Clause",
                "Landlord disclaims responsibility for property condition — you may inherit hidden repair costs.",
                parsed,
                0,
            ));
        }

        Ok(flags)
    }
}

fn build_risk_patterns() -> HashMap<String, RiskPattern> {
    let mut patterns = HashMap::new();

    patterns.insert(
        "broad_non_compete".into(),
        RiskPattern {
            pattern_name: "Overly Broad Non-Compete".into(),
            regex_patterns: vec![
                r"non[- ]?compete[^\n.]{0,120}(?:state|country|worldwide|nationwide)".into(),
                r"non[- ]?competition[^\n.]{0,80}(?:two|2|three|3|five|5)\s*(?:year|yr)".into(),
            ],
            risk_description: "Non-compete covers an unreasonably large area or duration.".into(),
            severity: FlagSeverity::HighRisk,
            jurisdictions_where_unenforceable: vec![
                "California".into(),
                "North Dakota".into(),
                "Oklahoma".into(),
            ],
            standard_alternative: "Limit non-compete to 12 months and the metro area where the employer operates.".into(),
            negotiation_script: "Would you consider limiting the non-compete to 12 months and our specific metro area?".into(),
        },
    );

    patterns.insert(
        "ip_grab".into(),
        RiskPattern {
            pattern_name: "Overly Broad IP Assignment".into(),
            regex_patterns: vec![
                r"all\s+work\s+product".into(),
                r"assigns?\s+all\s+rights[^\n.]{0,60}perpetuity".into(),
                r"work\s+for\s+hire[^\n.]{0,80}(?:all|any)\s+(?:inventions|creations)".into(),
            ],
            risk_description: "Contract claims ownership of all work product, including personal projects.".into(),
            severity: FlagSeverity::DealBreaker,
            jurisdictions_where_unenforceable: vec!["California".into()],
            standard_alternative: "IP assignment limited to deliverables created and paid for under this agreement.".into(),
            negotiation_script: "I can assign IP for project deliverables, but not for personal work or pre-existing IP.".into(),
        },
    );

    patterns.insert(
        "net_30_trap".into(),
        RiskPattern {
            pattern_name: "Extended Payment Terms (Net 30+)".into(),
            regex_patterns: vec![
                r"net\s*(?:30|45|60|90)".into(),
                r"payment[^\n.]{0,40}(?:30|60|90)\s*days".into(),
            ],
            risk_description: "Payment terms of Net 30 or longer with no stated late penalty.".into(),
            severity: FlagSeverity::Warning,
            jurisdictions_where_unenforceable: vec![],
            standard_alternative: "Net 15 with 1.5% monthly late fee after 15 days past due.".into(),
            negotiation_script: "Could we use Net 15, or add a late fee if payment exceeds 30 days?".into(),
        },
    );

    patterns.insert(
        "unlimited_liability".into(),
        RiskPattern {
            pattern_name: "Unlimited Liability".into(),
            regex_patterns: vec![
                r"unlimited\s+liability".into(),
                r"liable\s+for\s+all\s+damages".into(),
                r"no\s+limit(?:ation)?[^\n.]{0,30}liability".into(),
            ],
            risk_description: "You may face unlimited liability exposure.".into(),
            severity: FlagSeverity::DealBreaker,
            jurisdictions_where_unenforceable: vec![],
            standard_alternative: "Mutual liability cap equal to fees paid or insurance limits.".into(),
            negotiation_script: "Liability should be mutual and capped at contract value or insurance coverage.".into(),
        },
    );

    patterns.insert(
        "auto_renewal".into(),
        RiskPattern {
            pattern_name: "Auto-Renewal Trap".into(),
            regex_patterns: vec![
                r"automatically\s+renew".into(),
                r"auto[- ]?renew".into(),
                r"renew(?:s|al)?[^\n.]{0,60}unless[^\n.]{0,40}(?:30|60|90)\s*day".into(),
            ],
            risk_description: "Contract auto-renews unless you give advance notice — easy to miss.".into(),
            severity: FlagSeverity::Warning,
            jurisdictions_where_unenforceable: vec!["New York".into()],
            standard_alternative: "Fixed term with explicit written renewal required.".into(),
            negotiation_script: "Can we replace auto-renewal with a fixed term and explicit renewal?".into(),
        },
    );

    patterns.insert(
        "indemnification".into(),
        RiskPattern {
            pattern_name: "One-Sided Indemnification".into(),
            regex_patterns: vec![
                r"(?:contractor|consultant|vendor|tenant)[^\n.]{0,80}indemnif[^\n.]{0,80}(?:company|client|landlord|employer)".into(),
                r"indemnif[^\n.]{0,60}hold\s+harmless[^\n.]{0,60}(?:sole|only)\s+(?:contractor|consultant|vendor)".into(),
            ],
            risk_description: "You must indemnify the other party without reciprocal protection.".into(),
            severity: FlagSeverity::HighRisk,
            jurisdictions_where_unenforceable: vec!["California".into()],
            standard_alternative: "Mutual indemnification limited to each party's own negligence.".into(),
            negotiation_script: "Please make indemnification mutual and limited to each party's own fault.".into(),
        },
    );

    patterns.insert(
        "mandatory_arbitration".into(),
        RiskPattern {
            pattern_name: "Mandatory Arbitration".into(),
            regex_patterns: vec![
                r"binding\s+arbitration".into(),
                r"disputes?\s+(?:shall|will|must)\s+be\s+(?:resolved|settled)\s+by\s+arbitration".into(),
            ],
            risk_description: "Disputes must go to arbitration — you waive your right to a jury trial.".into(),
            severity: FlagSeverity::Warning,
            jurisdictions_where_unenforceable: vec![],
            standard_alternative: "Allow either party to choose court or mutually agreed arbitration.".into(),
            negotiation_script: "I'd prefer mutual agreement on dispute resolution rather than mandatory arbitration.".into(),
        },
    );

    patterns.insert(
        "unilateral_termination".into(),
        RiskPattern {
            pattern_name: "Unilateral Termination Rights".into(),
            regex_patterns: vec![
                r"(?:company|client|landlord|employer)[^\n.]{0,60}may\s+terminate[^\n.]{0,40}without\s+cause".into(),
                r"terminate[^\n.]{0,40}at\s+(?:its|their)\s+sole\s+discretion".into(),
            ],
            risk_description: "The other party can terminate without cause while you may not have equal rights.".into(),
            severity: FlagSeverity::HighRisk,
            jurisdictions_where_unenforceable: vec![],
            standard_alternative: "Mutual termination for cause, with notice period and kill fee for early exit.".into(),
            negotiation_script: "Can we add mutual termination rights with reasonable notice and compensation for work done?".into(),
        },
    );

    patterns.insert(
        "liability_cap_missing".into(),
        RiskPattern {
            pattern_name: "No Liability Cap for Your Obligations".into(),
            regex_patterns: vec![
                r"(?:contractor|consultant|vendor)[^\n.]{0,100}liab(?:le|ility)[^\n.]{0,40}(?:without\s+limit|unlimited|all\s+damages)".into(),
            ],
            risk_description: "Your liability appears uncapped while standard contracts limit exposure.".into(),
            severity: FlagSeverity::HighRisk,
            jurisdictions_where_unenforceable: vec![],
            standard_alternative: "Cap liability at total fees paid under the agreement.".into(),
            negotiation_script: "Please add a liability cap equal to the contract value.".into(),
        },
    );

    patterns.insert(
        "waiver_jury_trial".into(),
        RiskPattern {
            pattern_name: "Jury Trial Waiver".into(),
            regex_patterns: vec![
                r"waiv(?:e|es|ing)[^\n.]{0,40}(?:right\s+to\s+)?(?:jury|jury\s+trial)".into(),
            ],
            risk_description: "You waive the right to a jury trial in disputes.".into(),
            severity: FlagSeverity::Warning,
            jurisdictions_where_unenforceable: vec![],
            standard_alternative: "Preserve jury trial rights or require mutual written waiver.".into(),
            negotiation_script: "I'd like to preserve standard court remedies unless we both agree otherwise.".into(),
        },
    );

    patterns.insert(
        "perpetual_confidentiality".into(),
        RiskPattern {
            pattern_name: "Perpetual Confidentiality".into(),
            regex_patterns: vec![
                r"confidential[^\n.]{0,60}(?:in\s+perpetuity|perpetual|forever|indefinite)".into(),
                r"non[- ]?disclosure[^\n.]{0,60}(?:in\s+perpetuity|perpetual|forever)".into(),
            ],
            risk_description: "Confidentiality obligations never expire — unusually broad.".into(),
            severity: FlagSeverity::Warning,
            jurisdictions_where_unenforceable: vec![],
            standard_alternative: "Confidentiality for 3–5 years, excluding public information.".into(),
            negotiation_script: "Can we limit confidentiality to 3–5 years for non-trade-secret information?".into(),
        },
    );

    patterns.insert(
        "assignment_without_consent".into(),
        RiskPattern {
            pattern_name: "Assignment Without Your Consent".into(),
            regex_patterns: vec![
                r"(?:company|client|landlord)[^\n.]{0,60}assign[^\n.]{0,40}without[^\n.]{0,30}consent".into(),
                r"assign(?:able|ment)[^\n.]{0,40}(?:freely|without\s+(?:prior\s+)?consent)".into(),
            ],
            risk_description: "The other party can assign the contract without your approval.".into(),
            severity: FlagSeverity::Warning,
            jurisdictions_where_unenforceable: vec![],
            standard_alternative: "Neither party may assign without prior written consent.".into(),
            negotiation_script: "Please require mutual consent before either party assigns this agreement.".into(),
        },
    );

    patterns.insert(
        "exclusive_remedies".into(),
        RiskPattern {
            pattern_name: "Exclusive Remedies Clause".into(),
            regex_patterns: vec![
                r"sole\s+(?:and\s+exclusive\s+)?remedy".into(),
                r"exclusive\s+remed(?:y|ies)".into(),
            ],
            risk_description: "Your remedies are limited to those listed — you may not sue for full damages.".into(),
            severity: FlagSeverity::Warning,
            jurisdictions_where_unenforceable: vec![],
            standard_alternative: "Remedies are cumulative and do not limit legal rights where prohibited by law.".into(),
            negotiation_script: "Can we clarify that listed remedies don't waive other rights available under law?".into(),
        },
    );

    patterns.insert(
        "liquidated_damages".into(),
        RiskPattern {
            pattern_name: "Liquidated Damages".into(),
            regex_patterns: vec![
                r"liquidated\s+damages".into(),
                r"(?:penalty|penalties)[^\n.]{0,40}(?:per\s+day|daily|each\s+occurrence)".into(),
            ],
            risk_description: "Preset damage amounts may exceed actual harm and be hard to negotiate down.".into(),
            severity: FlagSeverity::HighRisk,
            jurisdictions_where_unenforceable: vec![],
            standard_alternative: "Damages limited to actual proven losses with reasonable cap.".into(),
            negotiation_script: "Liquidated damages should reflect a reasonable estimate of actual harm, with a cap.".into(),
        },
    );

    patterns
}

fn extract_clause_context(text: &str, start: usize, end: usize) -> String {
    let window = 200;
    let from = start.saturating_sub(window);
    let to = (end + window).min(text.len());
    let snippet = &text[from..to];

    snippet
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .take(5)
        .collect::<Vec<_>>()
        .join(" ")
}

fn find_clause_reference(parsed: &ParsedDocument, byte_offset: usize) -> String {
    let prefix = &parsed.full_text[..byte_offset.min(parsed.full_text.len())];
    if let Some(section) = Regex::new(r"(?im)(?:section|article|clause)\s+[\d.]+")
        .ok()
        .and_then(|re| re.captures_iter(prefix).last())
    {
        return section.get(0).unwrap().as_str().trim().to_string();
    }

    let mut chars_seen = 0usize;
    for page in &parsed.pages {
        chars_seen += page.text.len() + 1;
        if byte_offset <= chars_seen {
            return format!("Page {}", page.page_number);
        }
    }

    "Unknown location".to_string()
}

fn make_flag(
    id: &str,
    severity: FlagSeverity,
    issue: &str,
    explanation: &str,
    parsed: &ParsedDocument,
    offset: usize,
) -> ContractFlag {
    ContractFlag {
        flag_id: format!("{id}-{}", Uuid::new_v4()),
        severity,
        clause_reference: find_clause_reference(parsed, offset),
        clause_text: String::new(),
        issue: issue.to_string(),
        explanation: explanation.to_string(),
        legal_citation: None,
        industry_standard: None,
        suggested_replacement: None,
        negotiation_script: None,
    }
}

fn filter_by_tolerance(flags: Vec<ContractFlag>, config: &CounselConfig) -> Vec<ContractFlag> {
    match config.risk_tolerance {
        crate::RiskTolerance::Conservative => flags,
        crate::RiskTolerance::Moderate => flags
            .into_iter()
            .filter(|f| f.severity != FlagSeverity::Info)
            .collect(),
        crate::RiskTolerance::Aggressive => flags
            .into_iter()
            .filter(|f| {
                matches!(
                    f.severity,
                    FlagSeverity::HighRisk | FlagSeverity::DealBreaker
                )
            })
            .collect(),
    }
}
