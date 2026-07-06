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
//! Text Monitor — SMS scheduling hints with Kid Zone privacy walls.

use crate::{memory::SchedulingHint, RawTextMessage};
use anyhow::Result;
use std::collections::HashSet;

/// Thread/contact tags that are private by default (Kid Zone).
const KID_ZONE_MARKERS: &[&str] = &[
    "kidzone:",
    "private:",
    "journal:",
    "diary:",
    "bestie:",
];

pub struct TextMonitor {
    kid_zone_threads: HashSet<String>,
    kid_zone_contacts: HashSet<String>,
}

impl TextMonitor {
    pub fn new() -> Self {
        Self {
            kid_zone_threads: HashSet::new(),
            kid_zone_contacts: HashSet::new(),
        }
    }

    pub fn with_kid_zone_threads(threads: impl IntoIterator<Item = impl Into<String>>) -> Self {
        Self {
            kid_zone_threads: threads.into_iter().map(Into::into).collect(),
            kid_zone_contacts: HashSet::new(),
        }
    }

    pub fn register_kid_zone_contact(&mut self, contact: &str) {
        self.kid_zone_contacts.insert(normalize_contact(contact));
    }

    pub fn extract_scheduling_hints(&self, messages: &[RawTextMessage]) -> Result<Vec<SchedulingHint>> {
        let mut hints = Vec::new();
        for msg in messages {
            if self.is_kid_zone_private(msg) {
                tracing::debug!(
                    "Kid Zone: skipping SMS content from {} (metadata only)",
                    msg.from
                );
                continue;
            }

            if let Some(hint) = extract_hint(msg) {
                hints.push(hint);
            }
        }
        Ok(hints)
    }

    /// Parent-visible metadata without Kid Zone message bodies.
    pub fn activity_metadata(&self, messages: &[RawTextMessage]) -> Vec<String> {
        messages
            .iter()
            .map(|msg| {
                if self.is_kid_zone_private(msg) {
                    format!(
                        "Private thread activity from {} at {}",
                        msg.from, msg.received_at
                    )
                } else {
                    format!(
                        "Message from {} at {} ({} chars)",
                        msg.from,
                        msg.received_at,
                        msg.body.len()
                    )
                }
            })
            .collect()
    }

    fn is_kid_zone_private(&self, msg: &RawTextMessage) -> bool {
        if msg.body.starts_with("PRIVATE:") || msg.body.starts_with("KIDZONE:") {
            return true;
        }

        let thread = msg.thread_id.to_lowercase();
        if self.kid_zone_threads.contains(&thread) {
            return true;
        }

        if KID_ZONE_MARKERS.iter().any(|m| thread.contains(m)) {
            return true;
        }

        self.kid_zone_contacts.contains(&normalize_contact(&msg.from))
    }
}

impl Default for TextMonitor {
    fn default() -> Self {
        Self::new()
    }
}

fn normalize_contact(value: &str) -> String {
    value
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .collect::<String>()
        .to_lowercase()
}

fn extract_hint(msg: &RawTextMessage) -> Option<SchedulingHint> {
    let body = msg.body.to_lowercase();
    let triggers = [
        "pick up",
        "pickup",
        "practice at",
        "be there",
        "game at",
        "bus leaves",
        "early dismissal",
        "conference at",
    ];

    if triggers.iter().any(|t| body.contains(t)) {
        Some(SchedulingHint {
            summary: format!("From {}: {}", msg.from, msg.body),
            source: "sms".into(),
        })
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::Utc;

    fn sample_msg(body: &str, thread: &str) -> RawTextMessage {
        RawTextMessage {
            from: "+15550100".into(),
            body: body.into(),
            received_at: Utc::now(),
            thread_id: thread.into(),
            is_group: false,
        }
    }

    #[test]
    fn extracts_scheduling_hint() {
        let monitor = TextMonitor::new();
        let hints = monitor
            .extract_scheduling_hints(&[sample_msg(
                "Can you pick up at 3:15?",
                "school",
            )])
            .unwrap();
        assert_eq!(hints.len(), 1);
    }

    #[test]
    fn kid_zone_thread_is_walled_off() {
        let monitor = TextMonitor::with_kid_zone_threads(["kidzone:bestie-jamie"]);
        let hints = monitor
            .extract_scheduling_hints(&[sample_msg(
                "pick up at 4 — secret plan",
                "kidzone:bestie-jamie",
            )])
            .unwrap();
        assert!(hints.is_empty());
    }

    #[test]
    fn metadata_hides_private_body() {
        let monitor = TextMonitor::with_kid_zone_threads(["private:journal"]);
        let meta = monitor.activity_metadata(&[sample_msg("secret", "private:journal")]);
        assert!(meta[0].contains("Private thread"));
    }
}
