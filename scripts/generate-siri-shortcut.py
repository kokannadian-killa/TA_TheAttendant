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
"""Generate the ask AURA Apple Shortcut (.shortcut plist) for LAN import."""

from __future__ import annotations

import plistlib
import shutil
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
OUT_DOCS = ROOT / "docs" / "distribution" / "siri"
OUT_ESTATE = ROOT / "apps" / "estate" / "static" / "siri"

BASE_URL = "http://estate.local:8473/app/?q="

# Fixed UUIDs so action outputs chain reliably after import.
UUID_DICTATE = "AURA-DICTATE-0001-4000-8000-000000000001"
UUID_ENCODE = "AURA-ENCODE-0002-4000-8000-000000000002"
UUID_TEXT = "AURA-TEXTURL-0003-4000-8000-000000000003"
UUID_OPEN = "AURA-OPENURL-0004-4000-8000-000000000004"


def build_shortcut() -> dict:
    return {
        "WFWorkflowClientVersion": "1113",
        "WFWorkflowClientRelease": "2.0",
        "WFWorkflowMinimumClientVersion": 900,
        "WFWorkflowMinimumClientVersionString": "900",
        "WFWorkflowName": "ask AURA",
        "WFWorkflowTypes": ["NCWidget", "WatchKit", "ActionExtension"],
        "WFWorkflowIcon": {
            "WFWorkflowIconGlyphNumber": 59511,
            "WFWorkflowIconStartColor": 4282601983,
        },
        "WFWorkflowActions": [
            {
                "WFWorkflowActionIdentifier": "is.workflow.actions.dictatetext",
                "WFWorkflowActionParameters": {
                    "WFLocaleIdentifier": "en_US",
                    "WFStopOnPause": False,
                },
                "UUID": UUID_DICTATE,
            },
            {
                "WFWorkflowActionIdentifier": "is.workflow.actions.urlencode",
                "WFWorkflowActionParameters": {
                    "WFInput": {
                        "Value": {
                            "OutputUUID": UUID_DICTATE,
                            "OutputName": "Dictated Text",
                            "Type": "ActionOutput",
                        },
                        "WFSerializationType": "WFTextTokenAttachment",
                    },
                },
                "UUID": UUID_ENCODE,
            },
            {
                "WFWorkflowActionIdentifier": "is.workflow.actions.text",
                "WFWorkflowActionParameters": {
                    "WFTextActionText": {
                        "Value": {
                            "attachmentsByRange": {
                                "{27, 1}": {
                                    "Type": "ActionOutput",
                                    "OutputName": "URL Encoded Text",
                                    "OutputUUID": UUID_ENCODE,
                                }
                            },
                            "string": BASE_URL,
                        },
                        "WFSerializationType": "WFTextTokenString",
                    },
                },
                "UUID": UUID_TEXT,
            },
            {
                "WFWorkflowActionIdentifier": "is.workflow.actions.openurl",
                "WFWorkflowActionParameters": {
                    "WFInput": {
                        "Value": {
                            "OutputUUID": UUID_TEXT,
                            "OutputName": "Text",
                            "Type": "ActionOutput",
                        },
                        "WFSerializationType": "WFTextTokenAttachment",
                    },
                },
                "UUID": UUID_OPEN,
            },
        ],
    }


def main() -> int:
    data = build_shortcut()
    for out_dir in (OUT_DOCS, OUT_ESTATE):
        out_dir.mkdir(parents=True, exist_ok=True)
        out_path = out_dir / "ask-aura.shortcut"
        with out_path.open("wb") as fh:
            plistlib.dump(data, fh, fmt=plistlib.FMT_BINARY)
        print(f"Wrote {out_path}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
