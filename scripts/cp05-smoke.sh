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
# CP-05 — Two-device mesh automated prep (Mesh + CoreBrain; single-machine).
set -euo pipefail

REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
export TMPDIR="$REPO_ROOT/.tmp"
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$REPO_ROOT/.tmp/cargo-target}"
mkdir -p "$TMPDIR" "$CARGO_TARGET_DIR"

echo "== CP-05: ta-mesh unit tests =="
cargo test -p ta-mesh

echo
echo "== CP-05: mesh security + discovery smoke =="
# cargo test accepts one TESTNAME filter; run named smokes explicitly.
MESH_SMOKE_TESTS=(
  parent_decrypt_roundtrip
  trigger_red_button_encrypt_relay_parent_decrypt
  mdns_loopback_peer_discovery
  two_meshes_same_estate_calendar_crdt_sync
)
for t in "${MESH_SMOKE_TESTS[@]}"; do
  cargo test -p ta-mesh "$t"
done

echo
echo "== CP-05: ta-core mesh hooks + crew visits =="
CORE_MESH_TESTS=(mesh_hooks crew_visits ingest_mesh)
for t in "${CORE_MESH_TESTS[@]}"; do
  cargo test -p ta-core "$t" -- --test-threads=1
done

echo
echo "== CP-05: estate mesh hub compile =="
cargo test -p ta-estate mesh

echo
echo "== CP-05: desktop compile (mesh bridge wired) =="
cargo check -p ta-desktop

echo
echo "CP-05 automated prep PASSED (single-machine)."
echo "User gate: two LAN hosts, same estate_id — see crates/ta-mesh/src/lib.rs"
echo "  Poll peers: bash crates/ta-mesh/scripts/check-mesh-peers.sh http://127.0.0.1:8473"
