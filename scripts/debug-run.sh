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
# Full automated debug sweep — writes NDJSON to .cursor/debug-eee88d.log (session eee88d)
# and legacy .cursor/debug-b38a7b.log for ROADMAP compatibility.
set -euo pipefail

REPO="$(cd "$(dirname "$0")/.." && pwd)"
export TMPDIR="${TMPDIR:-$REPO/.tmp}"
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$REPO/target}"
LOG="$REPO/.cursor/debug-eee88d.log"
LOG_LEGACY="$REPO/.cursor/debug-b38a7b.log"
SESSION_ID="eee88d"
mkdir -p "$REPO/.cursor" "$TMPDIR" "$CARGO_TARGET_DIR"
cd "$REPO"

log_step() {
  local hypothesis_id="$1" step="$2" status="$3" detail="${4:-}"
  python3 - <<PY
import json, time
payload = {
    "sessionId": "$SESSION_ID",
    "runId": "role-wave-sweep",
    "hypothesisId": "$hypothesis_id",
    "location": "scripts/debug-run.sh",
    "message": "$step",
    "data": {"status": "$status", "detail": """$detail"""},
    "timestamp": int(time.time() * 1000),
}
for path in ("$LOG", "$LOG_LEGACY"):
    with open(path, "a") as f:
        f.write(json.dumps(payload) + "\n")
PY
}

echo "== T.A. debug-run (session $SESSION_ID) =="
echo "Log: $LOG"
: > "$LOG"
: > "$LOG_LEGACY"

run_step() {
  local id="$1" name="$2"
  shift 2
  echo
  echo "==> $name"
  if "$@"; then
    log_step "$id" "$name" "PASS"
    echo "PASS — $name"
  else
    log_step "$id" "$name" "FAIL"
    echo "FAIL — $name" >&2
    exit 1
  fi
}

run_step "B0" "all-fast (B0 pre-flight)" bash scripts/intermission.sh all-fast
run_step "H1" "wave-w1 (B1 Estate+Architect)" bash scripts/intermission.sh wave-w1
run_step "H2" "wave-w2 (B2 Voice+Avatar)" bash scripts/intermission.sh wave-w2
run_step "H3" "wave-w3 (B3 Desktop)" bash scripts/intermission.sh wave-w3
run_step "H4" "wave-w4 (B4 Mesh+CoreBrain)" bash scripts/intermission.sh wave-w4
run_step "J0" "ic-j0 (Jeeves integration)" bash scripts/intermission.sh ic-j0
run_step "B8" "wave-w8 (B8 Jeeves crates)" bash scripts/intermission.sh wave-w8
run_step "V2" "voice-whisper native tests" \
  cargo test -p ta-voice --features voice-whisper --quiet
run_step "CP02" "build-ta workspace test" python3 scripts/build-ta.py --test

if [[ "${RUN_B1_SMOKE:-0}" == "1" ]]; then
  run_step "H4" "b1-debug estate GGUF + WS" bash scripts/b1-debug.sh
else
  echo
  echo "SKIP b1-debug (set RUN_B1_SMOKE=1 for ~10min GGUF load smoke)"
  log_step "H4" "b1-debug estate GGUF + WS" "SKIP" "RUN_B1_SMOKE not set"
fi

echo
echo "== debug-run complete =="
echo "Tail log: tail -30 $LOG"
