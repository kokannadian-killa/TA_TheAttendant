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
# CP-02 — Voice round-trip automated prep (Voice + Desktop compile).
set -euo pipefail

REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
export TMPDIR="$REPO_ROOT/.tmp"
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$REPO_ROOT/.tmp/cargo-target}"
mkdir -p "$TMPDIR" "$CARGO_TARGET_DIR"

echo "== CP-02: ta-voice default tests =="
cargo test -p ta-voice

echo
echo "== CP-02: ta-voice voice-whisper (Piper + whisper when models present) =="
cargo test -p ta-voice --features voice-whisper

echo
echo "== CP-02: viseme + lip-sync (ta-avatar) =="
cargo test -p ta-avatar viseme

echo
echo "== CP-02: desktop voice-native compile =="
export TA_DEV_VOICE=1
cargo check -p ta-desktop --features voice-native

echo
echo "CP-02 automated prep PASSED."
echo "User gate: TA_DEV_PURCHASES=1 TA_DEV_VOICE=1 python3 scripts/build-ta.py --dev"
echo "  → speak into mic → hear non-tone WAV → avatar speaking with visemes."
