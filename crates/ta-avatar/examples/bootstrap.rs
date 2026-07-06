// The Attendant: Sovereign Edition (BASE)
// Copyright (c) 2026 Kaine Mathew Couture
// All rights reserved.
//
// Sovereign AI Technologies Inc. is a planned business name.
// All intellectual property rights are currently held by the author.
// Upon formal incorporation, rights will be assigned to the corporate entity.
//
// PROPRIETARY AND CONFIDENTIAL
// This file is NOT open source. Licensed under LICENSE-PROPRIETARY.md.
// Unauthorized copying, distribution, modification, or use is strictly prohibited.
// For licensing inquiries: [YOUR EMAIL]
//
//
//! Install bundled default avatar skins to `~/.ta/avatars/`.
//!
//! ```bash
//! cargo run -p ta-avatar --example bootstrap
//! python3 scripts/bootstrap-avatars.py
//! ```

fn main() -> anyhow::Result<()> {
    let packs = ta_avatar::SkinLoader::bootstrap_defaults(None)?;
    for pack in &packs {
        println!(
            "Installed {} -> {}",
            pack.skin_id,
            pack.atlas_path.display()
        );
    }
    Ok(())
}
