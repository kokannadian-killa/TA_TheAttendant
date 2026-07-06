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
# CP-01 — Real brain smoke (Estate GGUF + WebSocket + desktop estate client).
set -euo pipefail

REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
export TMPDIR="$REPO_ROOT/.tmp"
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$REPO_ROOT/.tmp/cargo-target}"
mkdir -p "$TMPDIR" "$CARGO_TARGET_DIR"

BIND="${TA_ESTATE_BIND:-127.0.0.1:8473}"
WS_URL="${TA_ESTATE_WS_URL:-ws://${BIND}/ws}"
STARTUP_WAIT_SECS="${TA_ESTATE_STARTUP_WAIT_SECS:-180}"
ESTATE_PID=""

wait_for_estate_ready() {
  local bind=$1
  local max_secs=$2
  for _ in $(seq 1 "$max_secs"); do
    local resp
    resp=$(curl -sf "http://${bind}/api/models" 2>/dev/null) || true
    if [[ -n "$resp" ]] && node -e '
      const d = JSON.parse(process.argv[1]);
      process.exit(d.llm_loaded === true ? 0 : 1);
    ' "$resp" 2>/dev/null; then
      echo "$resp"
      return 0
    fi
    sleep 1
  done
  echo "Estate not ready on ${bind} after ${max_secs}s (need llm_loaded:true from /api/models)" >&2
  return 1
}

cleanup() {
  if [[ -n "${ESTATE_PID}" ]] && kill -0 "$ESTATE_PID" 2>/dev/null; then
    kill "$ESTATE_PID" 2>/dev/null || true
    wait "$ESTATE_PID" 2>/dev/null || true
  fi
}
trap cleanup EXIT

echo "== CP-01: integrator base =="
python3 "$REPO_ROOT/scripts/build-ta.py" --check
python3 "$REPO_ROOT/scripts/build-ta.py" --test

echo
echo "== CP-01: ta-estate llm-llama unit tests =="
cargo test -p ta-estate --features llm-llama

echo
echo "== CP-01: GGUF on disk =="
if [[ ! -f "$HOME/.ta/estate/models/estate-7b-q4_k_m.gguf" ]]; then
  echo "Missing GGUF — run: python3 scripts/build-ta.py --download-models" >&2
  exit 1
fi
ls -lh "$HOME/.ta/estate/models/estate-7b-q4_k_m.gguf"

echo
echo "== CP-01: estate hub (llm-llama) on $BIND (startup wait up to ${STARTUP_WAIT_SECS}s) =="
cargo build -p ta-estate --features llm-llama --quiet
cargo run -p ta-estate --features llm-llama --quiet -- --bind "$BIND" &
ESTATE_PID=$!

echo "== CP-01: waiting for /api/models (llm_loaded:true) =="
wait_for_estate_ready "$BIND" "$STARTUP_WAIT_SECS" >/dev/null

echo
echo "== CP-01: WebSocket non-mock reply (B1 path) =="
node - <<NODE "$BIND"
const bind = process.argv[2];
const ws = new WebSocket(`ws://${bind}/ws`);
const timeout = setTimeout(() => {
  console.error('WebSocket timeout (180s)');
  process.exit(1);
}, 180_000);
ws.addEventListener('open', () => {
  ws.send(JSON.stringify({ type: 'text', text: 'Hello CP-01' }));
});
ws.addEventListener('message', (ev) => {
  clearTimeout(timeout);
  const body = String(ev.data);
  if (body.includes('mock inference')) {
    console.error('FAIL: mock reply:', body.slice(0, 200));
    process.exit(1);
  }
  console.log('PASS: non-mock WebSocket reply');
  ws.close();
  process.exit(0);
});
ws.addEventListener('error', (err) => {
  clearTimeout(timeout);
  console.error(err.message || err);
  process.exit(1);
});
NODE

echo
echo "== CP-01: desktop Attendant via TA_LLM_MODE=estate =="
export CP01_LIVE=1
export TA_LLM_MODE=estate
export TA_ESTATE_WS_URL="$WS_URL"
cargo test -p ta-desktop cp01_live_desktop_estate_brain_and_memory -- --nocapture

echo
echo "CP-01 PASSED — real GGUF brain, WebSocket, and desktop estate client verified."
