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
# B1 debug smoke — estate GGUF load + WebSocket text query (writes NDJSON to .cursor/debug-b38a7b.log)
set -euo pipefail

REPO="$(cd "$(dirname "$0")/.." && pwd)"
export TMPDIR="${TMPDIR:-$REPO/.tmp}"
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$REPO/.tmp/cargo-target}"
mkdir -p "$TMPDIR" "$CARGO_TARGET_DIR" "$REPO/.cursor"

LOG="$REPO/.cursor/debug-b38a7b.log"
BIND="127.0.0.1:18473"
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

echo "== B1 debug: building ta-estate with llm-llama =="
cargo build -p ta-estate --features llm-llama --quiet

echo "== B1 debug: starting estate on $BIND (startup wait up to ${STARTUP_WAIT_SECS}s) =="
cargo run -p ta-estate --features llm-llama --quiet -- --bind "$BIND" &
ESTATE_PID=$!

echo "== B1 debug: waiting for /api/models (llm_loaded:true) =="
MODELS_JSON=$(wait_for_estate_ready "$BIND" "$STARTUP_WAIT_SECS")

echo "== B1 debug: /api/models =="
echo "$MODELS_JSON"

echo "== B1 debug: WebSocket text query =="
node - <<'NODE' "$BIND"
const bind = process.argv[2];
const ws = new WebSocket(`ws://${bind}/ws`);
const timeout = setTimeout(() => {
  console.error('WebSocket timeout (180s)');
  process.exit(1);
}, 180_000);
ws.addEventListener('open', () => {
  ws.send(JSON.stringify({ type: 'text', text: 'Hello' }));
});
ws.addEventListener('message', (ev) => {
  clearTimeout(timeout);
  console.log(ev.data);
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
echo "== B1 debug: log tail ($LOG) =="
if [[ -f "$LOG" ]]; then
  tail -20 "$LOG"
else
  echo "(no debug log yet)"
fi
