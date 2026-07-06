#!/bin/bash
# CP-Jeeves — validation + latency benchmarks (run BEFORE implementation changes).
#
# Usage:
#   bash scripts/cp-jeeves-validate.sh
#   JEEVES_MAX_MATCH_PER_QUERY_US=1000 bash scripts/cp-jeeves-validate.sh
#
# Parses JEEVES_BENCH: lines from jeeves_validate tests for latency gates.
set -euo pipefail

REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
export REPO_ROOT
export TMPDIR="$REPO_ROOT/.tmp"
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$REPO_ROOT/.tmp/cargo-target}"
mkdir -p "$TMPDIR" "$CARGO_TARGET_DIR"

# shellcheck source=scripts/cargo-flock.sh
source "$REPO_ROOT/scripts/cargo-flock.sh"

BENCH_LOG="$TMPDIR/jeeves-bench.log"
: >"$BENCH_LOG"

echo "== CP-Jeeves validate: latency + correctness =="
echo "   TMPDIR=$TMPDIR"
echo "   CARGO_TARGET_DIR=$CARGO_TARGET_DIR"
echo "   Thresholds: JEEVES_MAX_MATCH_PER_QUERY_US=${JEEVES_MAX_MATCH_PER_QUERY_US:-1000} \
JEEVES_MAX_ROUTE_MS=${JEEVES_MAX_ROUTE_MS:-2000} \
JEEVES_MAX_REGISTER_MS=${JEEVES_MAX_REGISTER_MS:-50}"
echo

run_step() {
  local name="$1"
  shift
  echo "----------------------------------------"
  echo ">> $name"
  echo "----------------------------------------"
  if with_cargo_flock "$@" 2>&1 | tee -a "$BENCH_LOG"; then
    echo ">>> $name PASS"
  else
    echo ">>> $name FAIL" >&2
    exit 1
  fi
  echo
}

# 1. Rust validation + benchmark suite (prints JEEVES_BENCH: metrics)
run_step "jeeves_validate (correctness + latency)" \
  cargo test -p ta-core --test jeeves_validate -- --nocapture --test-threads=1

# 2. Parse benchmark lines; fail if any status=FAIL
if grep -E '^JEEVES_BENCH:.*status=FAIL' "$BENCH_LOG" >/dev/null 2>&1; then
  echo "Latency benchmarks FAILED:" >&2
  grep -E '^JEEVES_BENCH:.*status=FAIL' "$BENCH_LOG" >&2
  exit 1
fi

echo "== Latency summary =="
grep -E '^JEEVES_BENCH:' "$BENCH_LOG" || true
echo

# 3. Headless voice routing + registry + payment gates (single flock batch)
run_step "jeeves routing + license gates" \
  cargo test -p ta-core --test jeeves_integration_debug \
    -p ta-core silo_requires_base_station \
    -p ta-payment jeeves_silo_requires_base_station \
    -- --test-threads=1

# 4. Per-crate jeeves voice trigger tests (sequential — avoids workspace flake)
JEEVES_CRATES=(
  ta-jeeves-executor
  ta-jeeves-focus
  ta-jeeves-silo
  ta-jeeves-mechanic
  ta-jeeves-counsel
  ta-jeeves-hearth
)
for crate in "${JEEVES_CRATES[@]}"; do
  run_step "$crate unit tests" \
    cargo test -p "$crate" -- --test-threads=1
done

# 5. Workspace parallel jeeves smoke (flake detector)
echo "----------------------------------------"
echo ">> workspace parallel jeeves (flake check)"
echo "----------------------------------------"
if with_cargo_flock cargo test \
  -p ta-jeeves-executor -p ta-jeeves-focus -p ta-jeeves-silo \
  -p ta-jeeves-mechanic -p ta-jeeves-counsel -p ta-jeeves-hearth \
  -p ta-core --test jeeves_validate --test jeeves_integration_debug \
  2>&1 | tee -a "$BENCH_LOG"; then
  echo ">>> workspace parallel jeeves PASS"
else
  echo ">>> workspace parallel jeeves FAIL (flake or regression)" >&2
  exit 1
fi
echo

# 6. Full B8 intermission
run_step "intermission wave-w8 (B8)" \
  bash "$REPO_ROOT/scripts/intermission.sh" wave-w8

echo
echo "########################################"
echo "# CP-Jeeves validate COMPLETE"
echo "# Bench log: $BENCH_LOG"
echo "########################################"
echo
echo "User gate: TA_DEV_PURCHASES=1 python3 scripts/build-ta.py --dev"
echo "  → purchase MODULE-JEEVES-FOCUS → activate → speak trigger"
