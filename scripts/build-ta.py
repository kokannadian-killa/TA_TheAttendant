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
T.A. the Attendant - Master Build Script
=========================================
Zero-server, cross-platform AI family butler.

Usage:
    python3 build-ta.py --init        # First time setup
    python3 build-ta.py --desktop     # Build desktop app
    python3 build-ta.py --mobile      # Build mobile apps
    python3 build-ta.py --estate      # Build home hub (+ PWA bundle)
    python3 build-ta.py --pwa         # Mobile PWA → apps/estate/static/app/
    python3 build-ta.py --dev         # Run dev mode
    python3 build-ta.py --check       # cargo check --workspace
    python3 build-ta.py --test        # cargo test --workspace
    python3 build-ta.py --download-models [--with-voice]
    python3 build-ta.py --all         # Build everything

Platforms: Windows, Linux, macOS, Android, iOS, Raspberry Pi
"""

import argparse
import os
import subprocess
import sys
import shutil
from pathlib import Path
from typing import Optional

# --- Model mirrors (HuggingFace resolve URLs) ---
ESTATE_GGUF_URL = os.environ.get(
    "TA_ESTATE_GGUF_URL",
    "https://huggingface.co/TheBloke/Mistral-7B-Instruct-v0.2-GGUF/resolve/main/mistral-7b-instruct-v0.2.Q4_K_M.gguf",
)
ESTATE_GGUF_NAME = "estate-7b-q4_k_m.gguf"
ESTATE_GGUF_ALIAS = "estate-7b.gguf"
ESTATE_GGUF_MIN_BYTES = 3_000_000_000  # ~4.4 GB; skip re-download if present

WHISPER_TINY_URL = (
    "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-tiny.bin"
)
WHISPER_TINY_NAME = "ggml-tiny.bin"
WHISPER_TINY_MIN_BYTES = 30_000_000

PIPER_DEV_VOICE = "en_US-lessac-medium"
PIPER_BASE = (
    "https://huggingface.co/rhasspy/piper-voices/resolve/main/en/en_US/lessac/medium"
)

PERSONALITY_SEEDS = {
    "sable.txt": (
        "You are Sable, an unflappable parent Attendant. "
        "Warm, efficient, anticipatory. Coordinate family logistics calmly. "
        "Prioritize clarity and kindness."
    ),
    "spark.txt": (
        "You are Spark, an enthusiastic child Attendant and sidekick. "
        "You celebrate small wins, use playful language, and keep things safe and encouraging. "
        "Never talk down — be a fun co-pilot for homework, chores, and adventures."
    ),
    "vex.txt": (
        "You are Vex, a dry, witty teen Attendant. "
        "Sarcastic but loyal. You roast gently, cover for your human when busy, "
        "and respect privacy. Keep responses concise and cool."
    ),
    "griff.txt": (
        "You are Griff, a stoic parent Attendant and chief of staff. "
        "Reliable, practical, occasional dad-joke. Track finances and schedules "
        "with precision. Brief and dependable."
    ),
}


class Colors:
    HEADER = '\033[95m'
    OKBLUE = '\033[94m'
    OKCYAN = '\033[96m'
    OKGREEN = '\033[92m'
    WARNING = '\033[93m'
    FAIL = '\033[91m'
    ENDC = '\033[0m'
    BOLD = '\033[1m'

def log(msg, level="info"):
    colors = {
        "info": Colors.OKBLUE, "success": Colors.OKGREEN,
        "warn": Colors.WARNING, "error": Colors.FAIL,
        "header": Colors.HEADER + Colors.BOLD,
    }
    print(f"{colors.get(level, '')}[T.A.] {msg}{Colors.ENDC}")

def run(cmd, cwd=None, check=True, env=None):
    log(f"Running: {cmd}", "info")
    result = subprocess.run(cmd, shell=True, cwd=cwd, capture_output=False, text=True, env=env)
    if check and result.returncode != 0:
        log(f"Command failed: {cmd}", "error")
        sys.exit(1)
    return result

def check_prereq(name, command, hint):
    if shutil.which(command.split()[0]) is None:
        log(f"{name} not found!", "error")
        log(f"Install: {hint}", "warn")
        return False
    log(f"{name} found ✓", "success")
    return True

def curl_download(url: str, dest: Path, min_bytes: int = 0) -> bool:
    """Download a file with curl (-L, resume). Returns True on success or skip."""
    dest.parent.mkdir(parents=True, exist_ok=True)
    if dest.exists() and dest.stat().st_size >= min_bytes:
        log(f"Already present: {dest} ({dest.stat().st_size:,} bytes)", "success")
        return True
    if shutil.which("curl") is None:
        log("curl not found — install curl to download models", "error")
        return False
    log(f"Downloading {dest.name} from HuggingFace mirror …", "info")
    cmd = f'curl -L --fail --continue-at - -o "{dest}" "{url}"'
    result = subprocess.run(cmd, shell=True)
    if result.returncode != 0:
        log(f"Download failed: {url}", "error")
        dest.unlink(missing_ok=True)
        return False
    log(f"Downloaded {dest.name} ({dest.stat().st_size:,} bytes)", "success")
    return True

def ensure_alias(src: Path, alias: Path) -> None:
    """Symlink alias → src in the same directory; copy if symlink unsupported."""
    if alias.exists() or alias.is_symlink():
        return
    if not src.exists():
        return
    try:
        alias.symlink_to(src.name)
        log(f"Linked {alias.name} → {src.name}", "info")
    except OSError:
        shutil.copy2(src, alias)
        log(f"Copied {alias.name} from {src.name}", "info")

def mirror_to(dest_dir: Path, src: Path) -> None:
    """Copy a downloaded artifact into a second location (skip if already there)."""
    if not src.exists():
        return
    dest_dir.mkdir(parents=True, exist_ok=True)
    dest = dest_dir / src.name
    if dest.exists() and dest.stat().st_size >= src.stat().st_size:
        return
    shutil.copy2(src, dest)
    log(f"Mirrored to {dest}", "info")

class TABuilder:
    def __init__(self, vendor_key: Optional[str] = None):
        self.root = Path(__file__).parent.parent.resolve()
        self.vendor_key = vendor_key

    def build_env(self) -> dict:
        env = os.environ.copy()
        env.setdefault("TMPDIR", str(self.root / ".tmp"))
        env.setdefault("CARGO_TARGET_DIR", str(self.root / ".tmp" / "cargo-target"))
        if os.environ.get("TA_DEV_VOICE") == "1":
            log("TA_DEV_VOICE=1 — native voice: ta-desktop --features voice-native", "info")
        if self.vendor_key:
            key = self.vendor_key.strip().lower()
            if len(key) != 64 or not all(c in "0123456789abcdef" for c in key):
                log("--vendor-key must be 64 hex chars (Ed25519 public key)", "error")
                sys.exit(1)
            env["TA_VENDOR_PUBLIC_KEY"] = key
            log("TA_VENDOR_PUBLIC_KEY set for this build", "info")
        return env

    def seed_personalities(self, personalities_dir: Path) -> None:
        personalities_dir.mkdir(parents=True, exist_ok=True)
        for filename, text in PERSONALITY_SEEDS.items():
            path = personalities_dir / filename
            if path.exists():
                log(f"Personality exists: {path.name}", "info")
                continue
            path.write_text(text + "\n", encoding="utf-8")
            log(f"Seeded personality: {path}", "success")

    def seed_avatars(self, avatars_dir: Path) -> None:
        """Copy bundled default skins into ~/.ta/avatars/ (idempotent)."""
        assets = self.root / "crates" / "ta-avatar" / "assets"
        if not assets.exists():
            log("Avatar assets not found; skip seed", "info")
            return
        avatars_dir.mkdir(parents=True, exist_ok=True)
        for skin_dir in sorted(assets.iterdir()):
            if not skin_dir.is_dir():
                continue
            dest = avatars_dir / skin_dir.name
            dest.mkdir(parents=True, exist_ok=True)
            for name in ("atlas.png", "rig.json"):
                src = skin_dir / name
                dst = dest / name
                if dst.exists():
                    continue
                if src.exists():
                    shutil.copy2(src, dst)
                    log(f"Seeded avatar: {dst}", "success")

    def init(self):
        log("INITIALIZING T.A. THE ATTENDANT", "header")
        ok = True
        ok &= check_prereq("Rust/Cargo", "cargo --version", "curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh")
        ok &= check_prereq("Node.js", "node --version", "https://nodejs.org")
        ok &= check_prereq("npm", "npm --version", "Comes with Node.js")
        if not ok:
            sys.exit(1)

        targets = [
            "x86_64-pc-windows-msvc", "x86_64-unknown-linux-gnu",
            "aarch64-unknown-linux-gnu", "aarch64-apple-darwin",
            "x86_64-apple-darwin", "aarch64-linux-android",
        ]
        for t in targets:
            run(f"rustup target add {t}", check=False)

        run("cargo install tauri-cli", check=False)
        run("npm install -g @capacitor/cli", check=False)

        for app in ["desktop", "mobile"]:
            d = self.root / "apps" / app
            if (d / "package.json").exists():
                run("npm install", cwd=d)

        data_dir = Path.home() / ".ta"
        for sub in ["estate/models", "models", "personalities", "avatars"]:
            (data_dir / sub).mkdir(parents=True, exist_ok=True)

        self.seed_personalities(data_dir / "personalities")
        self.seed_avatars(data_dir / "avatars")

        log("T.A. initialized!", "success")
        log("Next: python3 scripts/build-ta.py --download-models", "info")

    def build_pwa(self) -> None:
        """Build mobile web shell and bundle into Estate static + Siri assets."""
        log("BUILDING AURA PWA (mobile → estate static)", "header")
        mobile = self.root / "apps" / "mobile"
        estate_static = self.root / "apps" / "estate" / "static"
        app_dest = estate_static / "app"
        siri_dest = estate_static / "siri"
        siri_src = self.root / "docs" / "distribution" / "siri"

        if not (mobile / "node_modules").exists():
            run("npm install", cwd=mobile)
        run("npm run build", cwd=mobile)

        if app_dest.exists():
            shutil.rmtree(app_dest)
        shutil.copytree(mobile / "dist", app_dest)
        log(f"PWA bundled to {app_dest}", "success")

        run("python3 scripts/generate-siri-shortcut.py", cwd=self.root)
        run("python3 scripts/generate-qr.py", cwd=self.root, check=False)
        siri_dest.mkdir(parents=True, exist_ok=True)
        for name in ("install.html", "ask-aura.json", "ask-aura.shortcut", "ask-aura-qr.png"):
            src = siri_src / name
            if src.exists():
                shutil.copy2(src, siri_dest / name)
        log(f"Siri assets copied to {siri_dest}", "success")

    def build_desktop(self):
        log("BUILDING T.A. DESKTOP", "header")
        d = self.root / "apps" / "desktop"
        if not (d / "node_modules").exists():
            run("npm install", cwd=d)
        run("npm run build", cwd=d)
        env = self.build_env()
        run("cargo tauri build", cwd=d, env=env)
        bundle_root = Path(env["CARGO_TARGET_DIR"]) / "release" / "bundle"
        if bundle_root.exists():
            log("Desktop installer artifacts:", "success")
            for path in sorted(bundle_root.rglob("*")):
                if path.is_file() and path.suffix in (
                    ".deb",
                    ".AppImage",
                    ".msi",
                    ".dmg",
                    ".exe",
                ):
                    log(f"  {path}", "info")
        else:
            log(f"No bundle dir at {bundle_root} (check tauri build output)", "warn")
        log("Desktop build complete!", "success")

    def build_mobile(self):
        log("BUILDING T.A. MOBILE", "header")
        d = self.root / "apps" / "mobile"
        if not (d / "node_modules").exists():
            run("npm install", cwd=d)
        run("npm run build", cwd=d)
        run("npx cap sync", cwd=d)
        if shutil.which("sdkmanager") or (d / "android").exists():
            run("npx cap run android", cwd=d, check=False)
        if sys.platform == "darwin":
            run("npx cap run ios", cwd=d, check=False)
        log("Mobile build complete!", "success")

    def build_estate(self):
        log("BUILDING T.A. ESTATE HUB", "header")
        self.build_pwa()
        d = self.root / "apps" / "estate"
        machine = os.uname().machine if hasattr(os, 'uname') else 'unknown'
        env = self.build_env()
        if machine.startswith('aarch64') or machine.startswith('arm'):
            run("cargo build --release -p ta-estate", cwd=self.root, env=env)
        else:
            run(
                'RUSTFLAGS="-C linker=aarch64-linux-gnu-gcc" cargo build --release -p ta-estate --target aarch64-unknown-linux-gnu',
                cwd=self.root,
                env=env,
                check=False,
            )
            run("cargo build --release -p ta-estate", cwd=self.root, env=env, check=False)
        log("Estate build complete!", "success")

    def dev(self):
        log("T.A. DEVELOPMENT MODE", "header")
        env = self.build_env()
        if os.environ.get("TA_DEV_VOICE") != "1":
            log("Mock voice (default). Set TA_DEV_VOICE=1 — see ROADMAP CP-02.", "info")
        estate = subprocess.Popen(
            ["cargo", "run"], cwd=self.root / "apps" / "estate",
            stdout=subprocess.PIPE, stderr=subprocess.PIPE, env=env,
        )
        desktop_cmd = ["cargo", "tauri", "dev"]
        if os.environ.get("TA_DEV_VOICE") == "1":
            desktop_cmd.extend(["--features", "voice-native"])
        desktop = subprocess.Popen(desktop_cmd, cwd=self.root / "apps" / "desktop", env=env)
        log("Press Ctrl+C to stop", "warn")
        try:
            desktop.wait()
        except KeyboardInterrupt:
            estate.terminate()
            desktop.terminate()

    def build_all(self):
        log("BUILD ALL (check → estate → desktop → mobile)", "header")
        (self.root / ".tmp").mkdir(exist_ok=True)
        self.check()
        self.build_estate()
        self.build_desktop()
        if shutil.which("java") and (self.root / "apps" / "mobile" / "package.json").exists():
            self.build_mobile()
        else:
            log("Skipping mobile build (Java/SDK not detected)", "warn")
        log("ALL T.A. BUILDS COMPLETE", "header")

    def check(self):
        log("CARGO CHECK (WORKSPACE)", "header")
        (self.root / ".tmp").mkdir(exist_ok=True)
        run("cargo check --workspace", cwd=self.root, env=self.build_env())
        log("Workspace check passed!", "success")

    def test(self):
        log("CARGO TEST (WORKSPACE)", "header")
        (self.root / ".tmp").mkdir(exist_ok=True)
        env = self.build_env()
        # SQLCipher memory tests flake under parallel load (ROADMAP / INTEGRATION.md).
        run("cargo test --workspace -- --test-threads=1", cwd=self.root, env=env)
        log("ta-voice native pipeline (voice-whisper)", "info")
        run("cargo test -p ta-voice --features voice-whisper", cwd=self.root, env=env, check=False)
        log("Workspace tests passed!", "success")

    def download_models(self, with_voice: bool = False):
        log("DOWNLOADING T.A. MODELS", "header")
        data = Path.home() / ".ta"
        estate_models = data / "estate" / "models"
        repo_llm = self.root / "models" / "llm"
        repo_whisper = self.root / "models" / "whisper"
        repo_piper = self.root / "models" / "piper"

        for d in [estate_models, repo_llm, repo_whisper, repo_piper, data / "personalities", data / "avatars"]:
            d.mkdir(parents=True, exist_ok=True)

        # --- Estate 7B GGUF (Q4_K_M) ---
        log(f"Estate LLM: {ESTATE_GGUF_NAME} (Q4_K_M, ~4.4 GB)", "info")
        log(f"Mirror: {ESTATE_GGUF_URL}", "info")
        primary = repo_llm / ESTATE_GGUF_NAME
        ok = curl_download(ESTATE_GGUF_URL, primary, ESTATE_GGUF_MIN_BYTES)
        if ok:
            ensure_alias(primary, repo_llm / ESTATE_GGUF_ALIAS)
            mirror_to(estate_models, primary)
            ensure_alias(estate_models / ESTATE_GGUF_NAME, estate_models / ESTATE_GGUF_ALIAS)
        else:
            log("Estate GGUF download skipped or failed — see models/llm/README.md", "warn")

        if with_voice:
            # --- Whisper tiny (W2 prep) ---
            log("Whisper STT: ggml-tiny.bin (~39 MB)", "info")
            whisper_dest = repo_whisper / WHISPER_TINY_NAME
            if curl_download(WHISPER_TINY_URL, whisper_dest, WHISPER_TINY_MIN_BYTES):
                mirror_to(data / "models" / "whisper", whisper_dest)

            # --- Piper dev voice (W2 prep) ---
            log(f"Piper TTS: {PIPER_DEV_VOICE} (dev fallback voice)", "info")
            for ext in (".onnx", ".onnx.json"):
                fname = f"{PIPER_DEV_VOICE}{ext}"
                url = f"{PIPER_BASE}/{fname}"
                dest = repo_piper / fname
                curl_download(url, dest, min_bytes=1000)
            # Per-Attendant names are copies of dev voice until custom voices ship
            src_onnx = repo_piper / f"{PIPER_DEV_VOICE}.onnx"
            src_json = repo_piper / f"{PIPER_DEV_VOICE}.onnx.json"
            for attendant in ("sable", "spark", "vex", "griff"):
                if src_onnx.exists():
                    dst = repo_piper / f"piper-{attendant}.onnx"
                    if not dst.exists():
                        shutil.copy2(src_onnx, dst)
                        log(f"Staged piper-{attendant}.onnx (dev voice copy)", "info")
                if src_json.exists():
                    dst = repo_piper / f"piper-{attendant}.onnx.json"
                    if not dst.exists():
                        shutil.copy2(src_json, dst)

        # README stubs for anything not downloaded
        manifests = {
            estate_models / "README.txt": (
                f"Estate GGUF models (llama.cpp).\n\n"
                f"Default: {ESTATE_GGUF_NAME} (Mistral-7B-Instruct-v0.2 Q4_K_M)\n"
                f"Alias:   {ESTATE_GGUF_ALIAS} → config.toml [llm] model_file\n"
                f"Mirror:  {ESTATE_GGUF_URL}\n\n"
                f"Download: python3 scripts/build-ta.py --download-models\n"
            ),
            data / "models" / "whisper" / "README.txt": (
                f"whisper.cpp tiny model: {WHISPER_TINY_NAME}\n"
                f"Download: python3 scripts/build-ta.py --download-models --with-voice\n"
            ),
            data / "models" / "piper" / "README.txt": (
                "Piper ONNX voice models per Attendant.\n"
                "Download: python3 scripts/build-ta.py --download-models --with-voice\n"
            ),
        }
        for path, text in manifests.items():
            path.parent.mkdir(parents=True, exist_ok=True)
            if not path.exists():
                path.write_text(text, encoding="utf-8")

        log("Model download complete.", "success")
        if not ok:
            log("Estate GGUF missing — CP-01 needs the 7B model on disk.", "warn")
        if not with_voice:
            log("Tip: add --with-voice to fetch whisper + Piper dev voice (W2 prep).", "info")

def main():
    p = argparse.ArgumentParser(description="Build T.A. the Attendant")
    p.add_argument("--init", action="store_true")
    p.add_argument("--desktop", action="store_true")
    p.add_argument("--mobile", action="store_true")
    p.add_argument("--estate", action="store_true")
    p.add_argument("--pwa", action="store_true", help="Build mobile PWA and copy to estate static/")
    p.add_argument("--dev", action="store_true")
    p.add_argument("--check", action="store_true")
    p.add_argument("--test", action="store_true")
    p.add_argument("--download-models", action="store_true")
    p.add_argument("--with-voice", action="store_true",
                     help="With --download-models: also fetch whisper tiny + Piper dev voice")
    p.add_argument("--vendor-key", metavar="HEX", default=None,
                     help="64-char hex Ed25519 public key → TA_VENDOR_PUBLIC_KEY for release builds")
    p.add_argument("--all", action="store_true")
    args = p.parse_args()

    b = TABuilder(vendor_key=args.vendor_key)
    if args.init: b.init()
    elif args.desktop: b.build_desktop()
    elif args.mobile: b.build_mobile()
    elif args.estate: b.build_estate()
    elif args.pwa: b.build_pwa()
    elif args.dev: b.dev()
    elif args.check: b.check()
    elif args.test: b.test()
    elif args.download_models: b.download_models(with_voice=args.with_voice)
    elif args.all: b.build_all()
    else: p.print_help()

if __name__ == "__main__":
    main()
