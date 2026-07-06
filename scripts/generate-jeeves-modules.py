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
"""
Generate Jeeves extension module scaffolds from upstream generator scripts.

Reads part1.txt–part6.txt from ../Extention applications/, rewrites paths to
this project root, and executes each generator idempotently.

Usage:
    python3 scripts/generate-jeeves-modules.py              # all modules
    python3 scripts/generate-jeeves-modules.py --all
    python3 scripts/generate-jeeves-modules.py --module executor
"""

from __future__ import annotations

import argparse
import json
import re
import sys
from datetime import datetime, timezone
from pathlib import Path

SCRIPT_DIR = Path(__file__).resolve().parent
PROJECT_ROOT = SCRIPT_DIR.parent
GENERATORS_DIR = PROJECT_ROOT.parent / "Extention applications"
MANIFEST_PATH = SCRIPT_DIR / "jeeves-modules-manifest.json"
OLD_BASE_DIR = "/mnt/agents/output/ta-the-attendant"

MODULES = {
    "executor": ("part1.txt", "jeeves-executor"),
    "focus": ("part2.txt", "jeeves-focus"),
    "silo": ("part3.txt", "jeeves-silo"),
    "mechanic": ("part4.txt", "jeeves-mechanic"),
    "counsel": ("part5.txt", "jeeves-counsel"),
    "hearth": ("part6.txt", "jeeves-hearth"),
}

ROOT_CURSORRULES_START = re.compile(
    r"^# (?:\d+\. )?Update main \.cursorrules.*$",
    re.MULTILINE,
)


def adapt_generator_source(source: str, project_root: Path) -> str:
    """Rewrite base_dir and strip root .cursorrules appends (coordinator handles those)."""
    adapted = source.replace(OLD_BASE_DIR, str(project_root))

    start_match = ROOT_CURSORRULES_START.search(adapted)
    if start_match:
        tail = adapted[start_match.start() :]
        write_match = re.search(
            r"with open\(main_cursorrules_path, \"a\"\) as f:\n"
            r"    f\.write\('''.*?'''\)\n",
            tail,
            re.DOTALL,
        )
        if write_match:
            end = start_match.start() + write_match.end()
            adapted = adapted[: start_match.start()] + adapted[end:]

    return adapted


def log(msg: str) -> None:
    print(f"[jeeves-gen] {msg}")


def list_module_files(module_dir: Path) -> list[str]:
    if not module_dir.exists():
        return []
    return sorted(
        str(path.relative_to(PROJECT_ROOT))
        for path in module_dir.rglob("*")
        if path.is_file()
    )


def run_generator(module_key: str) -> dict:
    part_file, crate_dir = MODULES[module_key]
    generator_path = GENERATORS_DIR / part_file
    module_dir = PROJECT_ROOT / "modules" / crate_dir

    if not generator_path.exists():
        raise FileNotFoundError(f"Generator not found: {generator_path}")

    source = generator_path.read_text(encoding="utf-8")
    adapted = adapt_generator_source(source, PROJECT_ROOT)

    log(f"Running {part_file} -> modules/{crate_dir}")
    exec(compile(adapted, str(generator_path), "exec"), {"__name__": "__main__"})

    files = list_module_files(module_dir)
    return {
        "module": module_key,
        "crate_dir": crate_dir,
        "generator": str(generator_path),
        "output_dir": str(module_dir.relative_to(PROJECT_ROOT)),
        "file_count": len(files),
        "files": files,
    }


def load_manifest() -> dict:
    if MANIFEST_PATH.exists():
        return json.loads(MANIFEST_PATH.read_text(encoding="utf-8"))
    return {"modules": {}}


def write_manifest(selected: list[str], module_results: list[dict]) -> None:
    manifest = load_manifest()
    manifest["project_root"] = str(PROJECT_ROOT)
    manifest["generators_dir"] = str(GENERATORS_DIR)
    manifest["generated_at"] = datetime.now(timezone.utc).isoformat()

    modules = manifest.setdefault("modules", {})
    for result in module_results:
        modules[result["module"]] = result

    manifest["selected"] = selected
    MANIFEST_PATH.write_text(json.dumps(manifest, indent=2) + "\n", encoding="utf-8")
    log(f"Wrote manifest: {MANIFEST_PATH.relative_to(PROJECT_ROOT)}")


def parse_args() -> argparse.Namespace:
    parser = argparse.ArgumentParser(description="Generate Jeeves module scaffolds")
    parser.add_argument(
        "--module",
        choices=sorted(MODULES.keys()),
        help="Generate a single module",
    )
    parser.add_argument(
        "--all",
        action="store_true",
        help="Generate all modules (default when --module is omitted)",
    )
    return parser.parse_args()


def main() -> int:
    args = parse_args()

    if args.module:
        selected = [args.module]
    else:
        selected = sorted(MODULES.keys())

    if not GENERATORS_DIR.exists():
        log(f"ERROR: Generators directory not found: {GENERATORS_DIR}")
        return 1

    (PROJECT_ROOT / "modules").mkdir(parents=True, exist_ok=True)

    results: list[dict] = []
    for module_key in selected:
        try:
            results.append(run_generator(module_key))
        except Exception as exc:
            log(f"ERROR generating {module_key}: {exc}")
            return 1

    write_manifest(selected, results)
    log(f"Done. Generated {len(results)} module(s).")
    return 0


if __name__ == "__main__":
    sys.exit(main())
