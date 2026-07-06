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
//! Negotiation Engine — Generates professional counter-proposals
//!
//! Creates email templates and talking points for contract negotiations.
//! Tone adapts to user's experience level and relationship with counterparty.

use anyhow::Result;
use crate::{ContractFlag, MissingClause, CounselConfig, UserType};

pub struct NegotiationEngine {
    #[allow(dead_code)]
    user_type: UserType,
}

impl NegotiationEngine {
    pub async fn new(user_type: &UserType) -> Result<Self> {
        Ok(Self {
            user_type: *user_type,
        })
    }

    pub async fn generate_points(&self, flags: &[ContractFlag], missing: &[MissingClause], config: &CounselConfig) -> Result<Vec<crate::NegotiationPoint>> {
        let mut points = Vec::new();

        // Generate points from flags
        for flag in flags {
            if let Some(script) = &flag.negotiation_script {
                points.push(crate::NegotiationPoint {
                    topic: flag.issue.clone(),
                    current_language: flag.clause_text.clone(),
                    desired_outcome: flag.suggested_replacement.clone().unwrap_or_default(),
                    priority: self.map_severity_to_priority(flag.severity),
                    email_template: self.format_email(script, config),
                    fallback_position: "If they refuse, ask for a mutual cap instead of unilateral.".to_string(),
                });
            }
        }

        // Generate points from missing clauses
        for missing in missing {
            points.push(crate::NegotiationPoint {
                topic: format!("Missing: {}", missing.clause_name),
                current_language: "[Not present in contract]".to_string(),
                desired_outcome: missing.standard_language.clone(),
                priority: self.map_severity_to_priority(missing.importance),
                email_template: self.format_email(&format!(
                    "I noticed the contract doesn't include {}. This is standard in our industry and protects both parties. Could we add the following language: {}",
                    missing.clause_name, missing.standard_language
                ), config),
                fallback_position: "If they refuse, at least get it in writing via email.".to_string(),
            });
        }

        // Sort by priority
        points.sort_by(|a, b| {
            let a_val = match a.priority { crate::NegotiationPriority::MustHave => 0, crate::NegotiationPriority::ShouldHave => 1, crate::NegotiationPriority::NiceToHave => 2 };
            let b_val = match b.priority { crate::NegotiationPriority::MustHave => 0, crate::NegotiationPriority::ShouldHave => 1, crate::NegotiationPriority::NiceToHave => 2 };
            a_val.cmp(&b_val)
        });

        Ok(points)
    }

    pub async fn generate_email(&self, flag: &ContractFlag, config: &CounselConfig) -> Result<String> {
        let tone = match config.experience_level {
            crate::ExperienceLevel::Novice => "I am new to contract negotiations, so I appreciate your patience as I work through this.",
            crate::ExperienceLevel::Intermediate => "I want to make sure we have a fair agreement that works for both of us.",
            crate::ExperienceLevel::Experienced => "I've reviewed the contract and have a few items I'd like to discuss before signing.",
            crate::ExperienceLevel::Expert => "There are several provisions that require amendment before I can execute this agreement.",
        };

        let template = format!(r#"Subject: Re: Contract — A few items to discuss

Hi [Name],

Thank you for sending over the contract. I've reviewed it carefully and {}.

Regarding the {} clause: {}

{}

I value our working relationship and want to make sure we start off on the right foot with a clear, fair agreement.

Best regards,
{}
"#, tone, flag.issue, flag.clause_text, flag.negotiation_script.clone().unwrap_or_default(), config.user_id);

        Ok(template)
    }

    fn format_email(&self, script: &str, config: &CounselConfig) -> String {
        // Add professional framing based on user type
        match config.user_type {
            UserType::Freelancer => format!("As a freelancer, cash flow and IP protection are critical to my business. {}", script),
            UserType::Employee => format!("I am excited about this opportunity. However, I want to ensure the terms are fair for both parties. {}", script),
            UserType::Renter => format!("I am interested in the property, but I have some concerns about the lease terms. {}", script),
            _ => script.to_string(),
        }
    }

    fn map_severity_to_priority(&self, severity: crate::FlagSeverity) -> crate::NegotiationPriority {
        match severity {
            crate::FlagSeverity::DealBreaker => crate::NegotiationPriority::MustHave,
            crate::FlagSeverity::HighRisk => crate::NegotiationPriority::ShouldHave,
            crate::FlagSeverity::Warning => crate::NegotiationPriority::ShouldHave,
            crate::FlagSeverity::Info => crate::NegotiationPriority::NiceToHave,
        }
    }
}
