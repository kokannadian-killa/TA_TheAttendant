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
use std::path::Path;
use std::process::Command;

/// Placeholder committed for `cargo check` when npm is absent.
fn dist_is_placeholder(dist_index: &Path) -> bool {
    std::fs::read_to_string(dist_index)
        .map(|html| html.contains("<body>T.A.</body>") || !html.contains("/assets/"))
        .unwrap_or(true)
}

fn npm_available() -> bool {
    Command::new("npm")
        .arg("--version")
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
}

fn try_npm_build(desktop_dir: &Path) {
    if !npm_available() {
        println!(
            "cargo:warning=apps/desktop/dist is a placeholder — install Node/npm and run \
             `npm install && npm run build` in apps/desktop (or `python3 scripts/build-ta.py --desktop`)"
        );
        return;
    }

    let status = Command::new("npm")
        .args(["run", "build"])
        .current_dir(desktop_dir)
        .status();

    match status {
        Ok(s) if s.success() => {
            println!("cargo:warning=Built desktop frontend via npm run build");
        }
        Ok(s) => {
            println!(
                "cargo:warning=npm run build failed (exit {:?}); using existing dist/",
                s.code()
            );
        }
        Err(e) => {
            println!("cargo:warning=Could not run npm run build: {e}");
        }
    }
}

fn main() {
    let manifest_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    let desktop_dir = manifest_dir.parent().expect("desktop app dir");
    let dist_index = desktop_dir.join("dist/index.html");

    if !dist_index.exists() || dist_is_placeholder(&dist_index) {
        if desktop_dir.join("node_modules").exists() {
            try_npm_build(desktop_dir);
        } else {
            println!(
                "cargo:warning=apps/desktop/dist missing or placeholder — run \
                 `npm install && npm run build` in apps/desktop before `cargo tauri build`"
            );
        }
    }

    tauri_build::build()
}
