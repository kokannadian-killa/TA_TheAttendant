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
# Integrator checkpoint wrapper: workspace check + test, CP-01..08 verification hints.
# Full intermission breakpoint runner → scripts/intermission.sh (see docs/DEBUG_CHECKLIST.md)
set -euo pipefail

REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
export TMPDIR="$REPO_ROOT/.tmp"
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$REPO_ROOT/target}"

mkdir -p "$TMPDIR" "$CARGO_TARGET_DIR"

echo "==> TMPDIR=$TMPDIR"
echo "==> CARGO_TARGET_DIR=$CARGO_TARGET_DIR"
echo

echo "==> python3 scripts/build-ta.py --check"
python3 "$REPO_ROOT/scripts/build-ta.py" --check

echo
echo "==> python3 scripts/build-ta.py --test"
python3 "$REPO_ROOT/scripts/build-ta.py" --test

echo
echo "==> Automated prep sweep (CP-01..08, fast — no live GGUF unless CP01_LIVE=1):"
echo "  bash scripts/cp-all-prep.sh"
echo
echo "==> Per-checkpoint smoke scripts:"
echo "  bash scripts/cp01-prep.sh      # CP-01 fast (cp01-smoke.sh for full live GGUF)"
echo "  bash scripts/cp02-smoke.sh     # CP-02 voice"
echo "  bash scripts/cp03-smoke.sh     # CP-03 avatar"
echo "  bash scripts/cp04-smoke.sh     # CP-04 desktop product"
echo "  bash scripts/cp05-smoke.sh     # CP-05 mesh"
echo "  bash scripts/cp06-smoke.sh     # CP-06 payment"
echo "  bash scripts/cp07-smoke.sh     # CP-07 family features"
echo "  bash scripts/cp08-smoke.sh     # CP-08 mobile"
echo
echo "==> User gates (manual — see ROADMAP.md):"
echo "  CP-01: TA_LLM_MODE=estate python3 scripts/build-ta.py --dev"
echo "  CP-02/03: TA_DEV_PURCHASES=1 TA_DEV_VOICE=1 python3 scripts/build-ta.py --dev"
echo "  CP-04: TA_DEV_PURCHASES=1 python3 scripts/build-ta.py --dev"
echo "  CP-05: two-machine LAN mDNS"
echo "  CP-08: npx cap run android"
echo
echo "Checkpoint base passed (check + test green)."
echo
echo "==> Intermission breakpoints (docs/DEBUG_CHECKLIST.md)"
echo "  bash scripts/intermission.sh all-fast    # B0 pre-flight"
echo "  bash scripts/intermission.sh wave-w1 … wave-w8   # after each multitask wave"
echo "  bash scripts/intermission.sh --help      # full IC target list"
