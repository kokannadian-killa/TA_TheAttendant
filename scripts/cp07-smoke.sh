#!/bin/bash
# The Attendant: Sovereign Edition (BASE)
# Copyright (c) 2026 Kaine Mathew Couture
# All rights reserved.
#
# Sovereign AI Technologies Inc. is a planned business name.
# All intellectual property rights are currently held by the author.
# Upon formal incorporation, rights will be assigned to the corporate entity.
#
# This file is part of the open core of BASE and is licensed under the MIT License.
# See LICENSE in the project root for full terms.
#
# CP-07 — Family features automated prep (CoreBrain + Desktop).
set -euo pipefail

REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
export TMPDIR="$REPO_ROOT/.tmp"
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$REPO_ROOT/.tmp/cargo-target}"
mkdir -p "$TMPDIR" "$CARGO_TARGET_DIR"

echo "== CP-07: ta-core family feature tests =="
cargo test -p ta-core --test cp07_wiring -- --test-threads=1

echo
echo "== CP-07: ta-core email/text/treaty/gamification modules =="
CP07_MODULES=(email_batch text_batch base_treaty gamification cover_agent smart_home)
for m in "${CP07_MODULES[@]}"; do
  cargo test -p ta-core "$m" -- --test-threads=1
done

echo
echo "== CP-07: desktop family panels compile =="
cargo check -p ta-desktop

echo
echo "== CP-07: desktop config smoke =="
cargo test -p ta-desktop config:: -- --test-threads=1

echo
echo "CP-07 automated prep PASSED."
echo "User gate: python3 scripts/build-ta.py --dev — Treaty tab, Cover tab (vex), gamification (spark), IMAP batch."
