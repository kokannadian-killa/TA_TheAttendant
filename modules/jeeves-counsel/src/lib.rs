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
//! Jeeves Counsel — The Contract Guardian
//!
//! Reads any contract (PDF, Word, scanned image) and flags risks,
//! missing protections, and unfair clauses against industry standards.
//!
//! Why local matters:
//! - Uploading an NDA to a cloud AI tells the OTHER COMPANY you used AI
//! - Uploading a lease to a cloud tool leaks your address, rent, landlord info
//! - Uploading an employment contract leaks your salary and role
//! - Jeeves Counsel processes everything locally. Zero leaks.
//!
//! Use cases:
//! - Freelancer reviewing client contracts before signing
//! - Renter checking lease for hidden fees and illegal clauses
//! - Small business owner reviewing vendor agreements
//! - Employee checking non-compete and IP clauses
//! - Homeowner reviewing contractor agreements
//! - Startup founder reviewing term sheets and SAFEs
//!
//! What it does:
//! - RED FLAG: "Clause 7.3: Non-compete is overly broad (covers entire state, 2 years). Unenforceable in CA but enforceable in TX. Risk: HIGH."
//! - MISSING PROTECTION: "This freelance contract lacks kill fees, late payment penalties, and IP transfer clauses. Here are standard additions."
//! - COMPARISON: "Similar contracts in your industry typically include X, Y, Z. This one is missing all three."
//! - NEGOTIATION SCRIPT: "Here's an email you can send to counter this clause, written in professional but firm language."
//! - PLAIN ENGLISH: Translates legalese into understandable terms
//! - SIGNATURE CHECK: Flags suspicious signature pages and blank fields
//!
//! Integration with T.A.:
//! - Jeeves Counsel appears as a "wise advisor" persona
//! - Voice: Measured, precise, cautious. "I must advise against this clause, sir."
//! - Avatar: Wears reading glasses, holds document, occasionally adjusts glasses while reading
//! - Uses T.A.'s voice to read flagged clauses aloud
//! - Uses T.A.'s memory to remember your industry and past contracts
//! - Uses T.A.'s mesh to share anonymized clause patterns (opt-in only)

use std::path::PathBuf;
use anyhow::Result;
use serde::{Deserialize, Serialize};
use tokio::sync::RwLock;
use std::sync::Arc;
use chrono::{DateTime, Utc};

pub mod document_parser;
pub mod risk_analyzer;
pub mod clause_library;
pub mod negotiation_engine;
pub mod plain_english;
pub mod contract_templates;
pub mod signature_checker;
pub mod industry_standards;
mod ta_module;

pub use contract_templates::SuggestedClause;
pub use ta_core::module::TAModule;

/// Jeeves Counsel — The wise legal advisor
///
/// Voice: Measured, precise, cautious. "I must advise against this clause, sir."
/// Avatar: Reading glasses, holding document, adjusts glasses while reading
/// Behavior: Never alarmist. Always offers alternatives. Cites specific risks.
pub struct JeevesCounsel {
    pub config: CounselConfig,
    pub parser: Arc<RwLock<document_parser::DocumentParser>>,
    pub analyzer: Arc<RwLock<risk_analyzer::RiskAnalyzer>>,
    pub library: Arc<RwLock<clause_library::ClauseLibrary>>,
    pub negotiator: Arc<RwLock<negotiation_engine::NegotiationEngine>>,
    pub translator: Arc<RwLock<plain_english::PlainEnglishTranslator>>,
    pub templates: Arc<RwLock<contract_templates::TemplateEngine>>,
    pub signature: Arc<RwLock<signature_checker::SignatureChecker>>,
    pub standards: Arc<RwLock<industry_standards::StandardDatabase>>,
    pub contract_history: Arc<RwLock<Vec<AnalyzedContract>>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CounselConfig {
    pub user_id: String,
    pub user_type: UserType,
    pub industry: String, // "freelance_design", "rental", "employment", "construction"
    pub experience_level: ExperienceLevel,
    pub risk_tolerance: RiskTolerance,
    pub jurisdiction: String, // "California", "New York", "Texas", "UK", "EU"
    pub preferred_language: String, // For translation
    pub auto_flag_on_open: bool, // Auto-analyze when document opened
    pub share_anonymized_patterns: bool, // Opt-in to improve clause library
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum UserType {
    Freelancer,
    Employee,
    Employer,
    Renter,
    Landlord,
    Homeowner,
    Contractor,
    BusinessOwner,
    StartupFounder,
    Investor,
    Attorney, // For quick first-pass review
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ExperienceLevel {
    Novice,      // First contract ever
    Intermediate, // Some experience
    Experienced,  // Knows the basics
    Expert,       // Lawyer or seasoned negotiator
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum RiskTolerance {
    Conservative, // Flag everything
    Moderate,     // Flag only significant risks
    Aggressive,   // Only flag deal-breakers
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AnalyzedContract {
    pub contract_id: String,
    pub file_name: String,
    pub contract_type: ContractType,
    pub analyzed_at: DateTime<Utc>,
    pub overall_risk: RiskLevel,
    pub flag_count: usize,
    pub flags: Vec<ContractFlag>,
    pub missing_clauses: Vec<MissingClause>,
    pub negotiation_points: Vec<NegotiationPoint>,
    pub summary: String,
    pub plain_english_version: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ContractType {
    EmploymentAgreement,
    FreelanceContract,
    NonDisclosureAgreement,
    NonCompeteAgreement,
    LeaseAgreement,
    ServiceAgreement,
    SalesContract,
    PartnershipAgreement,
    TermSheet,
    SAFE, // Simple Agreement for Future Equity
    ContractorAgreement,
    PurchaseAgreement,
    LicensingAgreement,
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum RiskLevel {
    Low,      // Standard contract, minor concerns
    Moderate, // Some risks, negotiate before signing
    High,     // Significant problems, lawyer recommended
    Critical, // Do not sign without major changes
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ContractFlag {
    pub flag_id: String,
    pub severity: FlagSeverity,
    pub clause_reference: String, // "Section 7.3", "Paragraph (b)"
    pub clause_text: String, // The actual text
    pub issue: String, // What's wrong
    pub explanation: String, // Why it's a problem
    pub legal_citation: Option<String>, // "California Labor Code § 2870"
    pub industry_standard: Option<String>, // "Standard in tech: 12-month non-compete"
    pub suggested_replacement: Option<String>, // Better language
    pub negotiation_script: Option<String>, // Email to send
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum FlagSeverity {
    Info,       // Unusual but not necessarily bad
    Warning,    // Potentially problematic
    HighRisk,   // Likely unfair or unenforceable
    DealBreaker, // Do not sign as-is
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MissingClause {
    pub clause_name: String,
    pub importance: FlagSeverity,
    pub explanation: String,
    pub standard_language: String, // Template to add
    pub why_it_matters: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NegotiationPoint {
    pub topic: String,
    pub current_language: String,
    pub desired_outcome: String,
    pub priority: NegotiationPriority,
    pub email_template: String,
    pub fallback_position: String, // If they say no
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum NegotiationPriority {
    MustHave,    // Non-negotiable
    ShouldHave,  // Important but flexible
    NiceToHave,  // Bonus if you get it
}

impl CounselConfig {
    pub fn default_for(user_id: impl Into<String>) -> Self {
        Self {
            user_id: user_id.into(),
            user_type: UserType::Freelancer,
            industry: "creative".to_string(),
            experience_level: ExperienceLevel::Intermediate,
            risk_tolerance: RiskTolerance::Moderate,
            jurisdiction: "California".to_string(),
            preferred_language: "en".to_string(),
            auto_flag_on_open: false,
            share_anonymized_patterns: false,
        }
    }
}

impl JeevesCounsel {
    pub async fn init(data_dir: PathBuf, config: CounselConfig) -> Result<Self> {
        tracing::info!("⚖️ Jeeves Counsel initializing for {:?} in {}",
            config.user_type, config.industry);

        let parser = Arc::new(RwLock::new(
            document_parser::DocumentParser::new().await?
        ));

        let analyzer = Arc::new(RwLock::new(
            risk_analyzer::RiskAnalyzer::new(&config.industry, &config.jurisdiction).await?
        ));

        let library = Arc::new(RwLock::new(
            clause_library::ClauseLibrary::load(data_dir.join("clauses")).await?
        ));

        let negotiator = Arc::new(RwLock::new(
            negotiation_engine::NegotiationEngine::new(&config.user_type).await?
        ));

        let translator = Arc::new(RwLock::new(
            plain_english::PlainEnglishTranslator::new().await?
        ));

        let templates = Arc::new(RwLock::new(
            contract_templates::TemplateEngine::new(data_dir.join("templates")).await?
        ));

        let signature = Arc::new(RwLock::new(
            signature_checker::SignatureChecker::new().await?
        ));

        let standards = Arc::new(RwLock::new(
            industry_standards::StandardDatabase::load(data_dir.join("standards")).await?
        ));

        Ok(Self {
            config,
            parser,
            analyzer,
            library,
            negotiator,
            translator,
            templates,
            signature,
            standards,
            contract_history: Arc::new(RwLock::new(Vec::new())),
        })
    }

    /// Voice/command entry: parse document and return formatted risk report.
    pub async fn review_contract(&self, file_path: PathBuf) -> Result<String> {
        let contract = self.analyze_contract(file_path).await?;
        Ok(self.format_risk_report(&contract))
    }

    /// Main analysis pipeline
    pub async fn analyze_contract(&self, file_path: PathBuf) -> Result<AnalyzedContract> {
        tracing::info!("⚖️ Analyzing contract: {}", file_path.display());

        let parser = self.parser.read().await;
        let parsed = parser.parse(&file_path).await?;
        drop(parser);

        let contract_type = self.detect_contract_type(&parsed).await?;

        let analyzer = self.analyzer.read().await;
        let mut flags = analyzer.analyze(&parsed, contract_type, &self.config).await?;
        drop(analyzer);

        let library = self.library.read().await;
        let missing = library
            .find_missing_clauses(&parsed, contract_type, &self.config)
            .await?;
        drop(library);

        let templates = self.templates.read().await;
        let suggestions = templates.suggest_missing_clauses(&missing, contract_type, &self.config.industry);
        drop(templates);
        if !suggestions.is_empty() {
            tracing::debug!("Generated {} missing-clause suggestions", suggestions.len());
        }

        let negotiator = self.negotiator.read().await;
        let negotiation_points = negotiator
            .generate_points(&flags, &missing, &self.config)
            .await?;
        drop(negotiator);

        let translator = self.translator.read().await;
        let plain_english = translator.translate(&parsed, &flags).await?;
        drop(translator);

        let signature = self.signature.read().await;
        let sig_issues = signature.check(&parsed).await?;
        drop(signature);

        for issue in sig_issues {
            flags.push(ContractFlag {
                flag_id: format!("sig-{}", uuid::Uuid::new_v4()),
                severity: issue.severity,
                clause_reference: issue
                    .page_number
                    .map(|p| format!("Page {p}"))
                    .unwrap_or_else(|| "Signature block".to_string()),
                clause_text: String::new(),
                issue: format!("Signature: {:?}", issue.issue_type),
                explanation: issue.description,
                legal_citation: None,
                industry_standard: None,
                suggested_replacement: None,
                negotiation_script: None,
            });
        }

        let overall_risk = self.calculate_overall_risk(&flags, &missing);

        let contract = AnalyzedContract {
            contract_id: uuid::Uuid::new_v4().to_string(),
            file_name: file_path
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .to_string(),
            contract_type,
            analyzed_at: Utc::now(),
            overall_risk,
            flag_count: flags.len(),
            flags,
            missing_clauses: missing,
            negotiation_points,
            summary: plain_english.summary.clone(),
            plain_english_version: plain_english.full_text,
        };

        self.contract_history.write().await.push(contract.clone());
        self.save_analysis(&contract).await?;

        tracing::info!(
            "⚖️ Analysis complete. {} flags. Overall risk: {:?}",
            contract.flag_count,
            contract.overall_risk
        );

        Ok(contract)
    }

    pub fn format_risk_report(&self, contract: &AnalyzedContract) -> String {
        let mut report = format!(
            "⚖️ Jeeves Counsel — Contract Review\n\
             File: {}\n\
             Type: {:?}\n\
             Overall risk: {:?}\n\
             Flags: {}\n\n\
             {}",
            contract.file_name,
            contract.contract_type,
            contract.overall_risk,
            contract.flag_count,
            contract.summary
        );

        if !contract.flags.is_empty() {
            report.push_str("\n\n— Flagged clauses —\n");
            for (i, flag) in contract.flags.iter().enumerate().take(10) {
                report.push_str(&format!(
                    "{}. [{:?}] {} — {}\n",
                    i + 1,
                    flag.severity,
                    flag.issue,
                    flag.explanation
                ));
            }
        }

        if !contract.missing_clauses.is_empty() {
            report.push_str("\n— Missing protections —\n");
            for mc in contract.missing_clauses.iter().take(5) {
                report.push_str(&format!("• {} ({})\n", mc.clause_name, format!("{:?}", mc.importance)));
            }
        }

        report.push_str(
            "\nIf you are unsure, consult a licensed attorney in your jurisdiction.",
        );
        report
    }

    /// Generate negotiation email for a specific flag
    pub async fn generate_negotiation_email(&self, contract_id: &str, flag_id: &str) -> Result<String> {
        let contract = self
            .contract_history
            .read()
            .await
            .iter()
            .find(|c| c.contract_id == contract_id)
            .cloned()
            .ok_or_else(|| anyhow::anyhow!("Contract not found"))?;

        let flag = contract.flags.iter()
            .find(|f| f.flag_id == flag_id)
            .ok_or_else(|| anyhow::anyhow!("Flag not found"))?;

        if let Some(script) = &flag.negotiation_script {
            return Ok(script.clone());
        }

        // Generate custom negotiation email
        let negotiator = self.negotiator.read().await;
        let email = negotiator.generate_email(flag, &self.config).await?;
        drop(negotiator);

        Ok(email)
    }

    /// Get a contract template with standard protections
    pub async fn get_template(&self, contract_type: ContractType) -> Result<ContractTemplate> {
        let templates = self.templates.read().await;
        let template = templates
            .get_template(contract_type, &self.config.industry)
            .await?;
        drop(templates);
        Ok(template)
    }

    /// Compare this contract to industry standard
    pub async fn compare_to_standard(&self, contract_id: &str) -> Result<ComparisonReport> {
        let contract = self
            .contract_history
            .read()
            .await
            .iter()
            .find(|c| c.contract_id == contract_id)
            .cloned()
            .ok_or_else(|| anyhow::anyhow!("Contract not found"))?;

        let standards = self.standards.read().await;
        let report = standards.compare(&contract).await?;
        drop(standards);

        Ok(report)
    }

    async fn detect_contract_type(&self, parsed: &ParsedDocument) -> Result<ContractType> {
        let text = parsed.full_text.to_lowercase();

        if text.contains("non-disclosure") || text.contains("confidentiality") {
            return Ok(ContractType::NonDisclosureAgreement);
        }
        if text.contains("non-compete") || text.contains("non-competition") {
            return Ok(ContractType::NonCompeteAgreement);
        }
        if text.contains("employment") || text.contains("at-will") {
            return Ok(ContractType::EmploymentAgreement);
        }
        if text.contains("independent contractor") || text.contains("freelance") || text.contains("services") {
            return Ok(ContractType::FreelanceContract);
        }
        if text.contains("lease") || text.contains("rent") || text.contains("landlord") {
            return Ok(ContractType::LeaseAgreement);
        }
        if text.contains("safe") || text.contains("simple agreement for future equity") {
            return Ok(ContractType::SAFE);
        }
        if text.contains("term sheet") {
            return Ok(ContractType::TermSheet);
        }
        if text.contains("purchase") || text.contains("sale") {
            return Ok(ContractType::SalesContract);
        }

        Ok(ContractType::Unknown)
    }

    fn calculate_overall_risk(&self, flags: &[ContractFlag], missing: &[MissingClause]) -> RiskLevel {
        let deal_breakers = flags.iter().filter(|f| f.severity == FlagSeverity::DealBreaker).count();
        let high_risks = flags.iter().filter(|f| f.severity == FlagSeverity::HighRisk).count();
        let critical_missing = missing.iter().filter(|m| m.importance == FlagSeverity::DealBreaker).count();

        if deal_breakers > 0 || critical_missing > 0 {
            return RiskLevel::Critical;
        }
        if high_risks >= 3 {
            return RiskLevel::High;
        }
        if high_risks > 0 || missing.len() > 3 {
            return RiskLevel::Moderate;
        }
        RiskLevel::Low
    }

    async fn save_analysis(&self, contract: &AnalyzedContract) -> Result<()> {
        let path = PathBuf::from(format!("{}/analyses/{}.json", std::env::temp_dir().display(), contract.contract_id));
        std::fs::create_dir_all(path.parent().unwrap())?;
        let json = serde_json::to_string_pretty(contract)?;
        tokio::fs::write(path, json).await?;
        Ok(())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ParsedDocument {
    pub file_name: String,
    pub full_text: String,
    pub pages: Vec<Page>,
    pub metadata: DocumentMetadata,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Page {
    pub page_number: u32,
    pub text: String,
    pub has_signature: bool,
    pub has_date_field: bool,
    pub is_blank: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DocumentMetadata {
    pub author: Option<String>,
    pub creation_date: Option<String>,
    pub modification_date: Option<String>,
    pub word_count: usize,
    pub page_count: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ContractTemplate {
    pub template_id: String,
    pub contract_type: ContractType,
    pub industry: String,
    pub jurisdiction: String,
    pub content: String,
    pub protections_included: Vec<String>,
    pub last_updated: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ComparisonReport {
    pub contract_id: String,
    pub standard_template: String,
    pub clauses_present: Vec<String>,
    pub clauses_missing: Vec<String>,
    pub clauses_worse_than_standard: Vec<String>,
    pub clauses_better_than_standard: Vec<String>,
    pub overall_assessment: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlainEnglishSummary {
    pub summary: String,
    pub full_text: String,
    pub key_points: Vec<String>,
    pub obligations: Vec<String>,
    pub rights: Vec<String>,
    pub risks: Vec<String>,
}
