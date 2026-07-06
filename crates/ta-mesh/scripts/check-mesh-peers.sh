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
# CP-05 two-machine user gate helper — poll /api/mesh/peers until a remote peer appears.
set -euo pipefail

BASE_URL="${1:-http://127.0.0.1:8473}"
TIMEOUT_SECS="${TA_MESH_PEER_WAIT_SECS:-90}"
INTERVAL_SECS="${TA_MESH_PEER_POLL_SECS:-3}"

echo "Polling ${BASE_URL}/api/mesh/peers for up to ${TIMEOUT_SECS}s (interval ${INTERVAL_SECS}s)..."

deadline=$((SECONDS + TIMEOUT_SECS))
while (( SECONDS < deadline )); do
  if ! body="$(curl -fsS "${BASE_URL}/api/mesh/peers" 2>/dev/null)"; then
    echo "  waiting for estate hub..."
    sleep "$INTERVAL_SECS"
    continue
  fi

  peer_count="$(echo "$body" | python3 -c "import json,sys; print(json.load(sys.stdin).get('peer_count', 0))")"
  echo "  peer_count=${peer_count}"

  if [[ "$peer_count" =~ ^[1-9][0-9]*$ ]]; then
    echo
    echo "PASS: remote mesh peer(s) visible."
    echo "$body" | python3 -m json.tool
    exit 0
  fi

  sleep "$INTERVAL_SECS"
done

echo
echo "FAIL: no remote peers after ${TIMEOUT_SECS}s."
echo "Check: same estate_id on both hosts, LAN mDNS (UDP 5353), TA_MESH_BIND_IP if multi-homed."
curl -fsS "${BASE_URL}/api/mesh/peers" | python3 -m json.tool || true
exit 1
