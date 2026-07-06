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
//! Event types — canonical contract for all agents.
//! Source of truth: `crates/ta-core/src/lib.rs`

// Re-export from ta-core (documentation mirror; implement in ta-core only).

pub use ta_core::{
    CallEvent, Context, DeviceType, FamilyRole, GeoLocation, Identity, RawEmail, RawTextMessage,
    RedButtonAlert, TAResponse, Urgency, UserEvent,
};

/// All agents MUST use `UserEvent` and `TAResponse` from ta-core.
/// Do not define parallel event enums in app crates.
