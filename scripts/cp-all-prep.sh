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
# CP-01 … CP-08 — Full automated prep sweep (Integrator; no live GGUF unless CP01_LIVE=1).
set -euo pipefail

REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
export REPO_ROOT
export TMPDIR="$REPO_ROOT/.tmp"
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$REPO_ROOT/.tmp/cargo-target}"
mkdir -p "$TMPDIR" "$CARGO_TARGET_DIR"

# shellcheck source=scripts/cargo-flock.sh
source "$REPO_ROOT/scripts/cargo-flock.sh"

LOG="$TMPDIR/cp-all-prep.log"
: >"$LOG"

run_cp() {
  local name="$1"
  shift
  echo
  echo "########################################"
  echo "# $name"
  echo "########################################"
  if with_cargo_flock "$@" 2>&1 | tee -a "$LOG"; then
    echo ">>> $name PASS" | tee -a "$LOG"
  else
    echo ">>> $name FAIL" | tee -a "$LOG" >&2
    exit 1
  fi
}

echo "== CP-ALL-PREP: integrator base (flocked) =="
with_cargo_flock python3 "$REPO_ROOT/scripts/build-ta.py" --check | tee -a "$LOG"

run_cp "CP-01" bash "$REPO_ROOT/scripts/cp01-prep.sh"
run_cp "CP-02" bash "$REPO_ROOT/scripts/cp02-smoke.sh"
run_cp "CP-03" bash "$REPO_ROOT/scripts/cp03-smoke.sh"
run_cp "CP-04" bash "$REPO_ROOT/scripts/cp04-smoke.sh"
run_cp "CP-05" bash "$REPO_ROOT/scripts/cp05-smoke.sh"
run_cp "CP-06" bash "$REPO_ROOT/scripts/cp06-smoke.sh"
run_cp "CP-07" bash "$REPO_ROOT/scripts/cp07-smoke.sh"
run_cp "CP-08" bash "$REPO_ROOT/scripts/cp08-smoke.sh"
run_cp "CP-Jeeves" bash "$REPO_ROOT/scripts/cp-jeeves-validate.sh"

echo
echo "########################################"
echo "# CP-01 … CP-08 + CP-Jeeves automated prep COMPLETE"
echo "# Log: $LOG"
echo "########################################"
