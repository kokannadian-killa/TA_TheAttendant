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
"""Generate QR PNG for ask AURA shortcut import on the LAN."""

from __future__ import annotations

import subprocess
import sys
import shutil
from pathlib import Path
from urllib.parse import quote

ROOT = Path(__file__).resolve().parent.parent
OUT_DOCS = ROOT / "docs" / "distribution" / "siri"
OUT_ESTATE = ROOT / "apps" / "estate" / "static" / "siri"

SHORTCUT_URL = "http://estate.local:8473/siri/ask-aura.shortcut"
IMPORT_URL = f"shortcuts://import-shortcut?url={quote(SHORTCUT_URL, safe='')}"


def write_qr_png(text: str, dest: Path) -> None:
    if shutil.which("qrencode"):
        subprocess.check_call(["qrencode", "-o", str(dest), text])
        return

    try:
        import qrcode

        img = qrcode.make(text)
        img.save(dest)
        return
    except ImportError:
        pass

    result = subprocess.run(
        ["npx", "--yes", "qrcode", "-o", str(dest), text],
        capture_output=True,
        text=True,
    )
    if result.returncode == 0 and dest.exists():
        return

    raise RuntimeError(
        "Could not generate QR PNG. Install qrencode, qrcode (`pip install qrcode[pil]`), "
        "or ensure Node/npx is available."
    )


def main() -> int:
    for out_dir in (OUT_DOCS, OUT_ESTATE):
        out_dir.mkdir(parents=True, exist_ok=True)
        png = out_dir / "ask-aura-qr.png"
        write_qr_png(IMPORT_URL, png)
        print(f"Wrote {png}")
        print(f"  encodes: {IMPORT_URL}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
