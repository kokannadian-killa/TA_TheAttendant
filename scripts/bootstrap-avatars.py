#!/usr/bin/env python3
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
"""Install default T.A. avatar skins to ~/.ta/avatars/ (CP-03 bootstrap)."""

from __future__ import annotations

import shutil
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
ASSETS = ROOT / "crates" / "ta-avatar" / "assets"
DEFAULT_SKINS = ("spark_default", "vex_default", "sable_default", "griff_default")
EXAMPLE = ROOT / "crates" / "ta-avatar" / "examples" / "bootstrap.rs"


def bootstrap_via_rust() -> int:
    if EXAMPLE.exists():
        return subprocess.call(
            [
                "cargo",
                "run",
                "--quiet",
                "-p",
                "ta-avatar",
                "--example",
                "bootstrap",
            ],
            cwd=ROOT,
        )

    dest_root = Path.home() / ".ta" / "avatars"
    dest_root.mkdir(parents=True, exist_ok=True)
    for skin_id in DEFAULT_SKINS:
        src = ASSETS / skin_id
        dest = dest_root / skin_id
        dest.mkdir(parents=True, exist_ok=True)
        for name in ("atlas.png", "rig.json"):
            shutil.copy2(src / name, dest / name)
        print(f"Installed {skin_id} -> {dest}")
    return 0


def main() -> int:
    if not ASSETS.exists():
        print(f"Missing bundled assets: {ASSETS}", file=sys.stderr)
        return 1
    return bootstrap_via_rust()


if __name__ == "__main__":
    raise SystemExit(main())
