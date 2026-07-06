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
//! Email Parser — user-configured IMAP fetch + logistics extraction.

use crate::{memory::SchedulingHint, RawEmail};
use anyhow::{bail, Context as AnyhowContext, Result};
use chrono::Utc;
use serde::Deserialize;
use std::collections::HashMap;
use std::io::{Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::path::Path;
use std::time::Duration;

const IMAP_TAG: &str = "TA1";

/// IMAP transport — plain TCP or TLS when `email-imap-tls` is enabled.
pub(crate) enum ImapStream {
    Plain(TcpStream),
    #[cfg(feature = "email-imap-tls")]
    Tls(native_tls::TlsStream<TcpStream>),
}

impl Read for ImapStream {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        match self {
            ImapStream::Plain(s) => s.read(buf),
            #[cfg(feature = "email-imap-tls")]
            ImapStream::Tls(s) => s.read(buf),
        }
    }
}

impl Write for ImapStream {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        match self {
            ImapStream::Plain(s) => s.write(buf),
            #[cfg(feature = "email-imap-tls")]
            ImapStream::Tls(s) => s.write(buf),
        }
    }

    fn flush(&mut self) -> std::io::Result<()> {
        match self {
            ImapStream::Plain(s) => s.flush(),
            #[cfg(feature = "email-imap-tls")]
            ImapStream::Tls(s) => s.flush(),
        }
    }
}

impl ImapStream {
    fn set_read_timeout(&self, dur: Option<Duration>) -> std::io::Result<()> {
        match self {
            ImapStream::Plain(s) => s.set_read_timeout(dur),
            #[cfg(feature = "email-imap-tls")]
            ImapStream::Tls(s) => s.get_ref().set_read_timeout(dur),
        }
    }

    fn set_write_timeout(&self, dur: Option<Duration>) -> std::io::Result<()> {
        match self {
            ImapStream::Plain(s) => s.set_write_timeout(dur),
            #[cfg(feature = "email-imap-tls")]
            ImapStream::Tls(s) => s.get_ref().set_write_timeout(dur),
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct ImapAccountConfig {
    pub host: String,
    pub port: u16,
    pub username: String,
    /// Environment variable name holding the password (never stored on disk).
    pub password_env: String,
    pub mailbox: Option<String>,
    pub use_tls: Option<bool>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct EmailConfig {
    #[serde(flatten)]
    pub accounts: HashMap<String, ImapAccountConfig>,
}

pub struct LogisticsParser {
    config: Option<EmailConfig>,
}

impl LogisticsParser {
    pub fn new() -> Self {
        Self { config: None }
    }

    pub fn with_config(config: EmailConfig) -> Self {
        Self {
            config: Some(config),
        }
    }

    pub async fn load_config(path: &Path) -> Result<EmailConfig> {
        let text = tokio::fs::read_to_string(path)
            .await
            .with_context(|| format!("read email config {:?}", path))?;
        let config: EmailConfig = toml::from_str(&text).context("parse email config TOML")?;
        Ok(config)
    }

    pub fn from_default_config() -> Result<Self> {
        let path = dirs::home_dir()
            .map(|h| h.join(".ta/email.toml"))
            .ok_or_else(|| anyhow::anyhow!("no home directory"))?;
        if path.exists() {
            // Blocking parse is fine for init; fetch is async.
            let text = std::fs::read_to_string(&path)?;
            let config: EmailConfig = toml::from_str(&text)?;
            Ok(Self::with_config(config))
        } else {
            Ok(Self::new())
        }
    }

    /// Fetch unseen messages from all configured IMAP accounts (user-configured only).
    pub async fn fetch_unseen(&self) -> Result<Vec<RawEmail>> {
        let Some(config) = &self.config else {
            return Ok(Vec::new());
        };

        let mut all = Vec::new();
        for (account_name, account) in &config.accounts {
            match self.fetch_account(account_name, account).await {
                Ok(mut emails) => all.append(&mut emails),
                Err(err) => {
                    tracing::warn!("IMAP fetch failed for account {account_name}: {err}");
                }
            }
        }
        Ok(all)
    }

    async fn fetch_account(
        &self,
        account_name: &str,
        account: &ImapAccountConfig,
    ) -> Result<Vec<RawEmail>> {
        let account = account.clone();
        let account_name = account_name.to_string();
        tokio::task::spawn_blocking(move || fetch_account_sync(&account_name, &account))
            .await
            .context("imap blocking task")?
    }

    pub fn extract_events(&self, emails: &[RawEmail]) -> Result<Vec<SchedulingHint>> {
        let mut events = Vec::new();
        for email in emails {
            if let Some(hint) = extract_logistics_hint(email) {
                events.push(hint);
            }
        }
        Ok(events)
    }
}

impl Default for LogisticsParser {
    fn default() -> Self {
        Self::new()
    }
}

fn fetch_account_sync(account_name: &str, account: &ImapAccountConfig) -> Result<Vec<RawEmail>> {
    let password = std::env::var(&account.password_env).with_context(|| {
        format!(
            "IMAP password env `{}` not set for account {}",
            account.password_env, account_name
        )
    })?;

    let mut stream = connect_imap(account).context("connect IMAP")?;
    stream
        .set_read_timeout(Some(Duration::from_secs(20)))
        .context("set IMAP read timeout")?;
    stream
        .set_write_timeout(Some(Duration::from_secs(20)))
        .context("set IMAP write timeout")?;

    let greeting = read_line(&mut stream)?;
    if !greeting.starts_with("* OK") {
        bail!("unexpected IMAP greeting: {greeting}");
    }

    imap_cmd(&mut stream, "CAPABILITY")?;
    imap_cmd(
        &mut stream,
        &format!(
            "LOGIN {} {}",
            quote_astring(&account.username),
            quote_astring(&password)
        ),
    )?;

    let mailbox = account.mailbox.as_deref().unwrap_or("INBOX");
    imap_cmd(&mut stream, &format!("SELECT {mailbox}"))?;

    let fetch_resp = imap_cmd(&mut stream, "UID SEARCH UNSEEN")?;
    let uids = parse_uid_list(&fetch_resp);
    let mut emails = Vec::new();

    for uid in uids.into_iter().take(25) {
        let resp = imap_cmd(
            &mut stream,
            &format!("UID FETCH {uid} (BODY.PEEK[HEADER.FIELDS (FROM SUBJECT DATE)] BODY.PEEK[TEXT])"),
        )?;
        if let Some(parsed) = parse_fetch_response(&resp, account_name) {
            emails.push(parsed);
        }
    }

    let _ = imap_cmd(&mut stream, "LOGOUT");
    Ok(emails)
}

/// Whether this account should use TLS (port 993 or explicit `use_tls=true`).
pub fn should_use_tls(account: &ImapAccountConfig) -> bool {
    account.use_tls.unwrap_or(account.port == 993)
}

/// Connect to IMAP — TLS when `email-imap-tls` feature is on and account requires it.
pub(crate) fn connect_imap(account: &ImapAccountConfig) -> Result<ImapStream> {
    let addr = format!("{}:{}", account.host, account.port);
    let socket_addr = addr
        .to_socket_addrs()
        .context("resolve IMAP address")?
        .next()
        .ok_or_else(|| anyhow::anyhow!("no IMAP address resolved"))?;

    let tcp = TcpStream::connect_timeout(&socket_addr, Duration::from_secs(15))
        .context("connect IMAP TCP")?;

    if should_use_tls(account) {
        #[cfg(feature = "email-imap-tls")]
        {
            let connector = native_tls::TlsConnector::builder()
                .build()
                .context("build native-tls connector")?;
            let tls = connector
                .connect(&account.host, tcp)
                .context("IMAP TLS handshake")?;
            return Ok(ImapStream::Tls(tls));
        }
        #[cfg(not(feature = "email-imap-tls"))]
        tracing::warn!(
            "account {} requests TLS but `email-imap-tls` feature is disabled; using plain TCP",
            account.host
        );
    }

    Ok(ImapStream::Plain(tcp))
}

fn imap_cmd(stream: &mut (impl Read + Write), command: &str) -> Result<String> {
    let line = format!("{IMAP_TAG} {command}\r\n");
    stream
        .write_all(line.as_bytes())
        .context("write IMAP command")?;

    let mut buf = String::new();
    loop {
        let chunk = read_line(stream)?;
        buf.push_str(&chunk);
        if chunk.starts_with(IMAP_TAG) {
            if chunk.contains(" OK") {
                break;
            }
            if chunk.contains(" NO ") || chunk.contains(" BAD ") {
                bail!("IMAP error: {chunk}");
            }
        }
    }
    Ok(buf)
}

fn read_line(stream: &mut impl Read) -> Result<String> {
    let mut byte = [0u8; 1];
    let mut line = Vec::new();
    loop {
        stream.read_exact(&mut byte).context("read IMAP response")?;
        line.push(byte[0]);
        if line.len() >= 2 && line[line.len() - 2] == b'\r' && line[line.len() - 1] == b'\n' {
            break;
        }
        if line.len() > 65536 {
            bail!("IMAP line too long");
        }
    }
    Ok(String::from_utf8_lossy(&line).trim_end().to_string())
}

fn quote_astring(value: &str) -> String {
    let escaped = value.replace('\\', "\\\\").replace('"', "\\\"");
    format!("\"{escaped}\"")
}

fn parse_uid_list(response: &str) -> Vec<u32> {
    for line in response.lines() {
        if line.contains(" SEARCH ") {
            return line
                .split(" SEARCH ")
                .nth(1)
                .unwrap_or("")
                .split_whitespace()
                .filter_map(|s| s.parse().ok())
                .collect();
        }
    }
    Vec::new()
}

fn parse_fetch_response(response: &str, account: &str) -> Option<RawEmail> {
    let mut from = "unknown".to_string();
    let mut subject = "(no subject)".to_string();
    let mut body = String::new();

    for line in response.lines() {
        let lower = line.to_lowercase();
        if lower.starts_with("from:") {
            from = line.splitn(2, ':').nth(1).unwrap_or("").trim().to_string();
        } else if lower.starts_with("subject:") {
            subject = line.splitn(2, ':').nth(1).unwrap_or("").trim().to_string();
        } else if !line.starts_with(IMAP_TAG)
            && !line.starts_with('*')
            && !line.starts_with(')')
            && !line.is_empty()
        {
            body.push_str(line);
            body.push('\n');
        }
    }

    if body.trim().is_empty() && subject == "(no subject)" {
        return None;
    }

    Some(RawEmail {
        from,
        subject: subject.clone(),
        body_text: if body.trim().is_empty() {
            subject
        } else {
            body
        },
        received_at: Utc::now(),
        account: account.to_string(),
    })
}

fn extract_logistics_hint(email: &RawEmail) -> Option<SchedulingHint> {
    let combined = format!("{} {}", email.subject, email.body_text).to_lowercase();
    let keywords = [
        "schedule",
        "appointment",
        "pickup",
        "pick up",
        "practice",
        "game at",
        "due date",
        "permission slip",
        "conference",
        "meeting at",
    ];

    if keywords.iter().any(|k| combined.contains(k)) {
        Some(SchedulingHint {
            summary: format!("From {}: {}", email.from, email.subject),
            source: format!("email:{}", email.account),
        })
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extract_events_finds_logistics() {
        let parser = LogisticsParser::new();
        let emails = vec![RawEmail {
            from: "school@example.com".into(),
            subject: "Soccer practice moved".into(),
            body_text: "Practice at 4pm Tuesday.".into(),
            received_at: Utc::now(),
            account: "personal".into(),
        }];
        let events = parser.extract_events(&emails).unwrap();
        assert_eq!(events.len(), 1);
        assert!(events[0].summary.contains("Soccer"));
    }

    #[test]
    fn extract_events_ignores_non_logistics() {
        let parser = LogisticsParser::new();
        let emails = vec![RawEmail {
            from: "news@example.com".into(),
            subject: "Weekly newsletter".into(),
            body_text: "Top stories this week.".into(),
            received_at: Utc::now(),
            account: "personal".into(),
        }];
        let events = parser.extract_events(&emails).unwrap();
        assert!(events.is_empty());
    }

    #[test]
    fn parse_uid_list_works() {
        let uids = parse_uid_list("* SEARCH 1 2 5\r\nTA1 OK Done\r\n");
        assert_eq!(uids, vec![1, 2, 5]);
    }

    #[test]
    fn should_use_tls_defaults_to_port_993() {
        let account = ImapAccountConfig {
            host: "imap.example.com".into(),
            port: 993,
            username: "user".into(),
            password_env: "IMAP_PASS".into(),
            mailbox: None,
            use_tls: None,
        };
        assert!(should_use_tls(&account));
    }

    #[test]
    fn should_use_tls_respects_explicit_false() {
        let account = ImapAccountConfig {
            host: "imap.example.com".into(),
            port: 993,
            username: "user".into(),
            password_env: "IMAP_PASS".into(),
            mailbox: None,
            use_tls: Some(false),
        };
        assert!(!should_use_tls(&account));
    }

    #[test]
    fn should_use_tls_plain_port_143() {
        let account = ImapAccountConfig {
            host: "imap.example.com".into(),
            port: 143,
            username: "user".into(),
            password_env: "IMAP_PASS".into(),
            mailbox: None,
            use_tls: None,
        };
        assert!(!should_use_tls(&account));
    }
}
