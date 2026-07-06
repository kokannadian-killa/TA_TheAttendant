#!/bin/bash
# Integrator debug sweep — CP-01…CP-08 prep + B0 pre-flight (no role-owned crate edits).
# Serializes cargo via flock to avoid conflicts with parallel agents.
set -euo pipefail

REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
export REPO_ROOT
export TMPDIR="$REPO_ROOT/.tmp"
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$REPO_ROOT/.tmp/cargo-target}"
mkdir -p "$TMPDIR" "$CARGO_TARGET_DIR"

# shellcheck source=scripts/cargo-flock.sh
source "$REPO_ROOT/scripts/cargo-flock.sh"

LOG="$TMPDIR/cp-debug.log"
: >"$LOG"

echo "== CP-DEBUG: flock=$CARGO_FLOCK_FILE =="
echo "Log: $LOG"

with_cargo_flock bash -c "
  set -euo pipefail
  cd '$REPO_ROOT'
  echo '== B0 pre-flight =='
  bash scripts/intermission.sh all-fast
  echo
  echo '== CP-01 … CP-08 automated prep =='
  bash scripts/cp-all-prep.sh
" 2>&1 | tee -a "$LOG"

echo
echo "CP-DEBUG COMPLETE — see $LOG"
echo "Optional live gates:"
echo "  CP01_LIVE=1 bash scripts/cp01-prep.sh"
echo "  TA_DEV_PURCHASES=1 TA_DEV_VOICE=1 python3 scripts/build-ta.py --dev"
