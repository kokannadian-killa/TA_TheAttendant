#!/bin/bash
# Integrator-only: serialize cargo invocations across agents (flock on TMPDIR).
# Usage: source scripts/cargo-flock.sh && with_cargo_flock cargo test -p ta-core
set -euo pipefail

_REPO_ROOT="${REPO_ROOT:-$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)}"
export TMPDIR="${TMPDIR:-$_REPO_ROOT/.tmp}"
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$TMPDIR/cargo-target}"
mkdir -p "$TMPDIR" "$CARGO_TARGET_DIR"

CARGO_FLOCK_FILE="${CARGO_FLOCK_FILE:-$TMPDIR/cargo-build.lock}"

with_cargo_flock() {
  if command -v flock >/dev/null 2>&1; then
    flock "$CARGO_FLOCK_FILE" "$@"
  else
    "$@"
  fi
}

export -f with_cargo_flock 2>/dev/null || true
