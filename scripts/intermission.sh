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
# Runnable intermission breakpoints for multitask builds (non-interactive, CI-friendly).
# Full integrator wrapper with CP hints → scripts/checkpoint.sh
set -euo pipefail

REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
export TMPDIR="$REPO_ROOT/.tmp"
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$REPO_ROOT/target}"

mkdir -p "$TMPDIR" "$CARGO_TARGET_DIR"

TARGET="${1:-}"

usage() {
  cat <<EOF
Usage: bash scripts/intermission.sh <target>

Intermission targets (IC):
  ic-00      cargo check --workspace
  ic-00b     build-ta.py --check + --test
  ic-01      cargo test -p ta-core -p ta-payment -p ta-crypto
  ic-02      cargo test -p ta-mesh
  ic-03      cargo test -p ta-voice -p ta-avatar
  ic-04      cargo check -p ta-desktop
  ic-05      cargo check -p ta-estate
  ic-05b     cargo check + test -p ta-estate --features llm-llama
  ic-06      cargo test --workspace (slow)
  ic-j0      jeeves_integration_debug test
  ic-j1      cargo check all ta-jeeves-* crates
  ic-j2      per-crate jeeves tests (optional; may warn)

Wave aliases (B1–B8):
  wave-w1 … wave-w8    map to ROADMAP multitask waves
  all-fast             ic-00 + ic-00b (Break B0)

Env: TMPDIR=$TMPDIR
     CARGO_TARGET_DIR=$CARGO_TARGET_DIR
EOF
}

pass_break() {
  local name="$1"
  echo
  echo "BREAK PASSED — $name"
}

fail_break() {
  local name="$1"
  local owner="$2"
  echo
  echo "BREAK FAILED — $name — owner: $owner" >&2
  exit 1
}

run_ic_00() {
  echo "==> IC-00: cargo check --workspace"
  if cargo check --workspace; then
    pass_break "IC-00 (workspace check)"
  else
    fail_break "IC-00 (workspace check)" "Architect"
  fi
}

run_ic_00b() {
  echo "==> IC-00b: python3 scripts/build-ta.py --check"
  if python3 "$REPO_ROOT/scripts/build-ta.py" --check; then
    echo "==> IC-00b: python3 scripts/build-ta.py --test"
    if python3 "$REPO_ROOT/scripts/build-ta.py" --test; then
      pass_break "IC-00b (build-ta check + test)"
    else
      fail_break "IC-00b (build-ta test)" "Architect"
    fi
  else
    fail_break "IC-00b (build-ta check)" "Architect"
  fi
}

run_ic_01() {
  echo "==> IC-01: cargo test -p ta-core -p ta-payment -p ta-crypto"
  if cargo test -p ta-core -p ta-payment -p ta-crypto -- --test-threads=1; then
    pass_break "IC-01 (core / payment / crypto)"
  else
    fail_break "IC-01 (core / payment / crypto)" "CoreBrain / CryptoPayment"
  fi
}

run_ic_02() {
  echo "==> IC-02: cargo test -p ta-mesh"
  if cargo test -p ta-mesh; then
    pass_break "IC-02 (mesh)"
  else
    fail_break "IC-02 (mesh)" "Mesh"
  fi
}

run_ic_03() {
  echo "==> IC-03: cargo test -p ta-voice -p ta-avatar"
  if cargo test -p ta-voice -p ta-avatar; then
    pass_break "IC-03 (voice / avatar)"
  else
    fail_break "IC-03 (voice / avatar)" "Voice / Avatar"
  fi
}

run_ic_04() {
  echo "==> IC-04: cargo check -p ta-desktop"
  if cargo check -p ta-desktop; then
    pass_break "IC-04 (desktop)"
  else
    fail_break "IC-04 (desktop)" "Desktop"
  fi
}

run_ic_05() {
  echo "==> IC-05: cargo check -p ta-estate"
  if cargo check -p ta-estate; then
    pass_break "IC-05 (estate)"
  else
    fail_break "IC-05 (estate)" "Estate"
  fi
}

run_ic_05b() {
  echo "==> IC-05b: cargo check -p ta-estate --features llm-llama"
  if cargo check -p ta-estate --features llm-llama; then
    echo "==> IC-05b: cargo test -p ta-estate --features llm-llama"
    if cargo test -p ta-estate --features llm-llama; then
      pass_break "IC-05b (estate llm-llama check + test)"
    else
      fail_break "IC-05b (estate llm-llama test)" "Estate"
    fi
  else
    fail_break "IC-05b (estate llm-llama check)" "Estate"
  fi
}

run_ic_06() {
  echo "==> IC-06: cargo test --workspace (may be slow)"
  echo "    Tip: skip if disk tight; use all-fast + wave breaks instead."
  if cargo test --workspace; then
    pass_break "IC-06 (full workspace tests)"
  else
    fail_break "IC-06 (full workspace tests)" "Integrator"
  fi
}

run_ic_j0() {
  echo "==> IC-J0: cargo test -p ta-core --test jeeves_integration_debug"
  if cargo test -p ta-core --test jeeves_integration_debug; then
    pass_break "IC-J0 (jeeves integration debug)"
  else
    fail_break "IC-J0 (jeeves integration debug)" "Jeeves / Desktop"
  fi
}

run_ic_j1() {
  echo "==> IC-J1: cargo check all ta-jeeves-* crates"
  local crates=(
    ta-jeeves-executor
    ta-jeeves-focus
    ta-jeeves-silo
    ta-jeeves-mechanic
    ta-jeeves-counsel
    ta-jeeves-hearth
  )
  local crate
  for crate in "${crates[@]}"; do
    echo "    checking $crate"
    if ! cargo check -p "$crate"; then
      fail_break "IC-J1 ($crate)" "Jeeves"
    fi
  done
  pass_break "IC-J1 (all jeeves crates)"
}

run_ic_j2() {
  echo "==> IC-J2: per-crate jeeves tests (optional — parallel flake risk)"
  echo "    WARNING: may flake under --workspace parallel load; see INTEGRATION.md"
  local crates=(
    ta-jeeves-executor
    ta-jeeves-focus
    ta-jeeves-silo
    ta-jeeves-mechanic
    ta-jeeves-counsel
    ta-jeeves-hearth
  )
  local crate failed=0
  for crate in "${crates[@]}"; do
    echo "    testing $crate"
    if ! cargo test -p "$crate"; then
      echo "    WARNING: $crate tests failed (IC-J2 optional)" >&2
      failed=1
    fi
  done
  if [[ "$failed" -eq 0 ]]; then
    pass_break "IC-J2 (jeeves per-crate tests)"
  else
    echo
    echo "BREAK WARNING — IC-J2 had failures (optional target; exit 0)" >&2
    exit 0
  fi
}

run_all_fast() {
  run_ic_00
  run_ic_00b
  echo
  echo "BREAK PASSED — all-fast (B0 pre-flight)"
}

run_wave_w1() {
  run_ic_01
  run_ic_05
  run_ic_05b
  echo
  echo "BREAK PASSED — wave-w1 (B1 after W1 Estate/models)"
}

run_wave_w2() {
  run_ic_03
  echo
  echo "BREAK PASSED — wave-w2 (B2 after W2 Voice/Avatar)"
}

run_wave_w3() {
  run_ic_04
  echo
  echo "BREAK PASSED — wave-w3 (B3 after W3 Desktop)"
}

run_wave_w4() {
  run_ic_01
  run_ic_02
  echo
  echo "BREAK PASSED — wave-w4 (B4 after W4 Mesh/CoreBrain)"
}

run_wave_w5() {
  run_ic_01
  echo "==> IC-PAY: cargo test -p ta-payment"
  if cargo test -p ta-payment; then
    pass_break "IC-PAY (payment security)"
  else
    fail_break "IC-PAY (payment security)" "CryptoPayment"
  fi
  echo
  echo "BREAK PASSED — wave-w5 (B5 after W5 Crypto/Desktop store)"
}

run_wave_w6() {
  run_ic_01
  echo
  echo "BREAK PASSED — wave-w6 (B6 after W6 CoreBrain depth)"
}

run_wave_w7() {
  echo "==> wave-w7 (B7): mobile bridge + desktop compile smoke"
  echo "==> IC-MOB: cargo test -p ta-mobile-bridge"
  if cargo test -p ta-mobile-bridge; then
    pass_break "IC-MOB (mobile bridge)"
  else
    fail_break "IC-MOB (mobile bridge)" "Mobile"
  fi
  run_ic_04
  echo
  echo "BREAK PASSED — wave-w7 (B7 after W7 Mobile — partial OK)"
}

run_wave_w8() {
  run_ic_j0
  run_ic_j1
  echo
  echo "BREAK PASSED — wave-w8 (B8 after W8 Jeeves)"
}

if [[ -z "$TARGET" ]]; then
  usage
  exit 1
fi

echo "==> TMPDIR=$TMPDIR"
echo "==> CARGO_TARGET_DIR=$CARGO_TARGET_DIR"
echo

case "$TARGET" in
  ic-00) run_ic_00 ;;
  ic-00b) run_ic_00b ;;
  ic-01) run_ic_01 ;;
  ic-02) run_ic_02 ;;
  ic-03) run_ic_03 ;;
  ic-04) run_ic_04 ;;
  ic-05) run_ic_05 ;;
  ic-05b) run_ic_05b ;;
  ic-06) run_ic_06 ;;
  ic-j0) run_ic_j0 ;;
  ic-j1) run_ic_j1 ;;
  ic-j2) run_ic_j2 ;;
  all-fast) run_all_fast ;;
  wave-w1) run_wave_w1 ;;
  wave-w2) run_wave_w2 ;;
  wave-w3) run_wave_w3 ;;
  wave-w4) run_wave_w4 ;;
  wave-w5) run_wave_w5 ;;
  wave-w6) run_wave_w6 ;;
  wave-w7) run_wave_w7 ;;
  wave-w8) run_wave_w8 ;;
  -h|--help|help) usage ;;
  *)
    echo "Unknown target: $TARGET" >&2
    usage
    exit 1
    ;;
esac
