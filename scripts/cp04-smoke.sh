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
# CP-04 — Text chat product slice automated prep (Desktop + Integrator).
set -euo pipefail

REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
export TMPDIR="$REPO_ROOT/.tmp"
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$REPO_ROOT/.tmp/cargo-target}"
mkdir -p "$TMPDIR" "$CARGO_TARGET_DIR"

echo "== CP-04: integrator base =="
python3 "$REPO_ROOT/scripts/build-ta.py" --check

echo
echo "== CP-04: desktop product slice tests =="
cargo test -p ta-desktop cp04_

echo
echo "== CP-04: optional live purchase gate =="
if [[ "${CP04_LIVE:-0}" == "1" ]]; then
  export TA_DEV_PURCHASES=1
  cargo test -p ta-desktop cp04_live_purchase_unlocks_skin -- --nocapture
else
  echo "(skip live purchase — set CP04_LIVE=1 TA_DEV_PURCHASES=1 to run)"
fi

echo
echo "CP-04 automated prep PASSED."
echo "User gate: TA_DEV_PURCHASES=1 python3 scripts/build-ta.py --dev"
echo "  → chat persists across restart; store purchase unlocks skin; brief generates."
