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
# CP-08 — Mobile smoke automated prep (Mobile bridge + Capacitor sync).
set -euo pipefail

REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
export TMPDIR="$REPO_ROOT/.tmp"
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$REPO_ROOT/.tmp/cargo-target}"
mkdir -p "$TMPDIR" "$CARGO_TARGET_DIR"

echo "== CP-08: ta-mobile-bridge headless tests =="
CP08_DATA="$TMPDIR/cp08-mobile-$$"
mkdir -p "$CP08_DATA"
export TA_MOBILE_DATA_DIR="$CP08_DATA"
cargo test -p ta-mobile-bridge -- --test-threads=1

echo
echo "== CP-08: mobile app package sanity =="
MOBILE="$REPO_ROOT/apps/mobile"
if [[ -f "$MOBILE/package.json" ]]; then
  node -e "require('$MOBILE/package.json')"
  echo "apps/mobile/package.json OK"
else
  echo "apps/mobile/package.json missing" >&2
  exit 1
fi

echo
echo "== CP-08: mobile vite build + cap sync =="
(
  cd "$MOBILE"
  if [[ ! -d node_modules ]]; then
    npm install --no-audit --no-fund
  fi
  npm run build
  if [[ -d android ]]; then
    npm run sync
    if grep -q 'TaMobilePlugin' android/app/src/main/assets/capacitor.plugins.json; then
      echo "cap sync OK — TaMobile + geolocation plugins registered"
    else
      echo "TaMobile plugin missing from capacitor.plugins.json" >&2
      exit 1
    fi
  else
    echo "(skip cap sync — run once: cd apps/mobile && npm run build && npx cap add android)"
  fi
)

echo
echo "== CP-08: Android cross-compile check (optional) =="
if rustup target list --installed 2>/dev/null | grep -q aarch64-linux-android; then
  cargo check -p ta-mobile-bridge --target aarch64-linux-android
else
  echo "(skip — run: rustup target add aarch64-linux-android)"
fi

echo
echo "CP-08 automated prep PASSED."
echo "User gate: npx cap run android (Android SDK required) — text query + Red Button."
