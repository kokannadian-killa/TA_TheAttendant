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
# CP-01 — Fast automated prep (no live GGUF). Full live gate: cp01-smoke.sh or CP01_LIVE=1.
set -euo pipefail

REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
export TMPDIR="$REPO_ROOT/.tmp"
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$REPO_ROOT/.tmp/cargo-target}"
mkdir -p "$TMPDIR" "$CARGO_TARGET_DIR"

echo "== CP-01 prep: ta-estate llm-llama unit tests =="
cargo test -p ta-estate --features llm-llama

echo
echo "== CP-01 prep: desktop estate mode config smoke =="
cargo test -p ta-desktop cp01_estate_mode_from_env

echo
echo "== CP-01 prep: estate compile =="
cargo check -p ta-estate --features llm-llama

if [[ -f "$HOME/.ta/estate/models/estate-7b-q4_k_m.gguf" ]] && [[ "${CP01_LIVE:-0}" == "1" ]]; then
  echo
  echo "== CP-01: GGUF present + CP01_LIVE=1 — running full cp01-smoke.sh =="
  exec bash "$REPO_ROOT/scripts/cp01-smoke.sh"
fi

echo
echo "CP-01 automated prep PASSED (fast — no live GGUF)."
echo "Full gate: python3 scripts/build-ta.py --download-models && bash scripts/cp01-smoke.sh"
echo "User gate: TA_LLM_MODE=estate python3 scripts/build-ta.py --dev"
