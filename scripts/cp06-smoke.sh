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
# CP-06 — Payment security automated prep (CryptoPayment).
set -euo pipefail

REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
export TMPDIR="$REPO_ROOT/.tmp"
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$REPO_ROOT/.tmp/cargo-target}"
mkdir -p "$TMPDIR" "$CARGO_TARGET_DIR"

echo "== CP-06: ta-crypto =="
cargo test -p ta-crypto

echo
echo "== CP-06: ta-payment (receipts, tamper, license gates) =="
cargo test -p ta-payment -- --test-threads=1

echo
echo "== CP-06: desktop store/security panels compile =="
cargo check -p ta-desktop

echo
echo "CP-06 automated prep PASSED."
echo "User gate: TA_DEV_PURCHASES=0 → platform stub in Store; dev purchase unlocks SKU when TA_DEV_PURCHASES=1."
