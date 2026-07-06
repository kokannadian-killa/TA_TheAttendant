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
//! Document Parser — Extract text from PDF, Word, and plain text/markdown contracts.
//!
//! All processing is local. No document content leaves the machine.

use anyhow::{Context as AnyhowContext, Result};
use regex::Regex;
use std::path::PathBuf;

use crate::{DocumentMetadata, Page, ParsedDocument};

pub struct DocumentParser;

impl DocumentParser {
    pub async fn new() -> Result<Self> {
        Ok(Self)
    }

    pub async fn parse(&self, file_path: &PathBuf) -> Result<ParsedDocument> {
        let extension = file_path
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("")
            .to_lowercase();

        let (text, pages) = match extension.as_str() {
            "pdf" => self.parse_pdf(file_path).await?,
            "docx" | "doc" => self.parse_word(file_path).await?,
            "txt" | "md" | "markdown" => self.parse_text(file_path).await?,
            "png" | "jpg" | "jpeg" | "tiff" | "tif" => self.parse_image(file_path).await?,
            _ => anyhow::bail!("Unsupported file format: {extension}"),
        };

        let metadata = DocumentMetadata {
            author: None,
            creation_date: None,
            modification_date: None,
            word_count: text.split_whitespace().count(),
            page_count: pages.len() as u32,
        };

        Ok(ParsedDocument {
            file_name: file_path
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .to_string(),
            full_text: text,
            pages,
            metadata,
        })
    }

    /// PDF stub: extract printable text from PDF byte streams (no external deps).
    async fn parse_pdf(&self, path: &PathBuf) -> Result<(String, Vec<Page>)> {
        let bytes = tokio::fs::read(path)
            .await
            .with_context(|| format!("Failed to read PDF: {}", path.display()))?;

        let text = extract_pdf_text_fallback(&bytes);
        if text.trim().is_empty() {
            anyhow::bail!(
                "Could not extract text from PDF. Scanned PDFs require OCR (not yet available)."
            );
        }

        let pages = split_into_pages(&text);
        Ok((text, pages))
    }

    async fn parse_word(&self, _path: &PathBuf) -> Result<(String, Vec<Page>)> {
        anyhow::bail!(
            "Word (.doc/.docx) parsing is not enabled. Export the contract as .txt, .md, or PDF."
        )
    }

    async fn parse_text(&self, path: &PathBuf) -> Result<(String, Vec<Page>)> {
        let raw = tokio::fs::read_to_string(path)
            .await
            .with_context(|| format!("Failed to read text file: {}", path.display()))?;

        let text = normalize_contract_text(&raw);
        let pages = split_into_pages(&text);
        Ok((text, pages))
    }

    async fn parse_image(&self, _path: &PathBuf) -> Result<(String, Vec<Page>)> {
        anyhow::bail!(
            "Image OCR is not available in this build. Export the contract as PDF or plain text."
        )
    }
}

/// Strip markdown front matter and normalize whitespace for contract analysis.
fn normalize_contract_text(raw: &str) -> String {
    let mut text = raw.replace('\r', "");
    if text.starts_with("---") {
        if let Some(end) = text[3..].find("\n---") {
            text = text[end + 7..].to_string();
        }
    }

    // Lightweight markdown cleanup — keep clause text readable
    let re_header = Regex::new(r"(?m)^#{1,6}\s+").unwrap();
    let re_bold = Regex::new(r"\*\*([^*]+)\*\*").unwrap();
    let re_italic = Regex::new(r"\*([^*]+)\*").unwrap();
    text = re_header.replace_all(&text, "").to_string();
    text = re_bold.replace_all(&text, "$1").to_string();
    text = re_italic.replace_all(&text, "$1").to_string();
    text.trim().to_string()
}

fn split_into_pages(text: &str) -> Vec<Page> {
    let chunks: Vec<&str> = if text.contains('\x0c') {
        text.split('\x0c').collect()
    } else if text.contains("\n---\n") && text.matches("\n---\n").count() >= 2 {
        text.split("\n---\n").collect()
    } else {
        vec![text]
    };

    chunks
        .iter()
        .enumerate()
        .map(|(idx, chunk)| {
            let page_text = chunk.trim().to_string();
            Page {
                page_number: (idx + 1) as u32,
                text: page_text.clone(),
                has_signature: detect_signature_page(&page_text),
                has_date_field: detect_date_field(&page_text),
                is_blank: page_text.is_empty(),
            }
        })
        .collect()
}

fn detect_signature_page(text: &str) -> bool {
    let lower = text.to_lowercase();
    lower.contains("signature")
        && (lower.contains("date") || lower.contains("print name") || lower.contains("signed"))
}

fn detect_date_field(text: &str) -> bool {
    let lower = text.to_lowercase();
    lower.contains("date:") || lower.contains("date __") || lower.contains("dated")
}

/// Best-effort PDF text extraction from literal strings and readable runs.
fn extract_pdf_text_fallback(bytes: &[u8]) -> String {
    let content = String::from_utf8_lossy(bytes);
    let mut parts = Vec::new();

    // PDF string literals: (Hello World)
    let paren_re = Regex::new(r"\(([^\\)]*(?:\\.[^\\)]*)*)\)").unwrap();
    for cap in paren_re.captures_iter(&content) {
        if let Some(m) = cap.get(1) {
            let s = decode_pdf_string(m.as_str());
            if s.len() > 2 && s.chars().any(|c| c.is_alphabetic()) {
                parts.push(s);
            }
        }
    }

    if parts.is_empty() {
        // Fallback: collect readable ASCII runs from the file
        let run_re = Regex::new(r"[A-Za-z0-9][A-Za-z0-9\s,.;:()'-]{20,}").unwrap();
        for m in run_re.find_iter(&content) {
            parts.push(m.as_str().trim().to_string());
        }
    }

    parts.join("\n")
}

fn decode_pdf_string(s: &str) -> String {
    s.replace("\\n", "\n")
        .replace("\\r", "\r")
        .replace("\\t", "\t")
        .replace("\\(", "(")
        .replace("\\)", ")")
        .replace("\\\\", "\\")
}