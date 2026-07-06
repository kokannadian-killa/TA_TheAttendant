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
# CP-03 — Avatar visual + lip-sync automated prep (Avatar + Voice + Desktop).
set -euo pipefail

REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
export TMPDIR="$REPO_ROOT/.tmp"
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$REPO_ROOT/.tmp/cargo-target}"
mkdir -p "$TMPDIR" "$CARGO_TARGET_DIR"

echo "== CP-03: integrator base =="
python3 "$REPO_ROOT/scripts/build-ta.py" --check

echo
echo "== CP-03: ta-avatar unit tests =="
cargo test -p ta-avatar

echo
echo "== CP-03: ta-voice viseme pipeline =="
cargo test -p ta-voice viseme

echo
echo "== CP-03: desktop avatar packet + lip-sync smoke =="
cargo test -p ta-desktop cp03_

echo
echo "== CP-03: voice-native desktop compile (optional) =="
if [[ "${TA_DEV_VOICE:-0}" == "1" ]]; then
  cargo check -p ta-desktop --features voice-native
else
  echo "(skip — set TA_DEV_VOICE=1 to verify native voice compile)"
fi

echo
echo "CP-03 automated prep PASSED."
echo "User gate: TA_DEV_PURCHASES=1 TA_DEV_VOICE=1 python3 scripts/build-ta.py --dev"
echo "  → confirm atlas loads and mouth moves during TTS playback."
