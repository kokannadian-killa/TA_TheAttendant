# 🎩 T.A. the Attendant

> **Your personal butler. Zero servers. Zero cloud. Your home, your AI.**

T.A. is a fully local, cross-platform AI family assistant with personalized talking avatars, 
zero-server mesh networking, on-device voice processing, and a **secure hardware-bound payment system**.
Each family member gets their own Attendant — a unique AI character with a name, voice, appearance, and personality.

## Meet Your Attendants

| Family Member | Attendant Name | Personality |
|---------------|----------------|-------------|
| Child | **Spark** | Enthusiastic sidekick. High-fives for brushing teeth. Gasps at level-ups. |
| Teen | **Vex** | Dry, witty, sarcastic but loyal. Roasts you for sleeping in. Covers for you. |
| Parent (Mom) | **Sable** | Unflappable, efficient, warm. Anticipates needs before spoken. |
| Parent (Dad) | **Griff** | Stoic, reliable, occasional dad-joke. Tracks finances like a chief of staff. |

## ✨ Everything Included

- 🎙️ **Voice Pipeline** — Whisper.cpp STT + Piper TTS with real-time lip sync
- 🎭 **Talking Avatars** — 2.5D living portraits with emotions, blinking, breathing
- 🧠 **Memory Ledger** — Remembers preferences, inside jokes, past conversations
- 📧 **Email Parser** — Reads Gmail/Outlook locally, extracts logistics automatically
- 💬 **Text Monitor** — Scans SMS for scheduling hints, respects kid privacy zones
- 📞 **Call Monitor** — Known contact detection, voicemail transcription, urgency scoring
- 📅 **Family Scheduler** — CRDT calendar, conflict detection, auto-scheduling
- 🌅 **Morning Brief** — "SitRep" delivered by your avatar with voice
- 🌙 **Evening Debrief** — Summarizes decisions, celebrates streaks, queues tomorrow
- 🎮 **Kid Gamification** — Base Points, streaks, quests (not chores!), leaderboards, crew battles
- 👥 **Safe Social** — "Crew Visits" — kids connect with friends' T.A. avatars
- 🕵️ **Cover Agent** — Teen's T.A. auto-responds to friends when busy
- 🚨 **Red Button** — Kid panic button. Shares location + opens audio to parents
- 📜 **Base Treaty** — Transparent privacy agreement visible to all family members
- 🏠 **Smart Home** — Bedtime Sequence, device orchestration
- 🔮 **Physical Base Station** — Optional kitchen orb with always-visible avatar
- 💳 **Secure Payment System** — Hardware-bound licenses, Ed25519 receipts, zero-server validation

## 💳 Payment System (Absolutely Safe)

```
┌─────────────────────────────────────────────┐
│         T.A. SECURE PAYMENT SYSTEM           │
├─────────────────────────────────────────────┤
│  Layer 1: Receipt Signature (Ed25519)      │
│  Layer 2: Hardware Fingerprint Binding         │
│  Layer 3: SQLCipher AES-256 Storage          │
│  Layer 4: Memory-Only Key Derivation         │
│  Layer 5: Anti-Tamper (Debugger/Root Check)  │
└─────────────────────────────────────────────┘
```

**Security Features:**
- ✅ **Zero-server validation** — No backend license server. Works offline forever.
- ✅ **Cryptographic receipts** — Ed25519 signed by offline vendor key.
- ✅ **Hardware binding** — License locked to CPU + motherboard + disk + MAC.
- ✅ **Encrypted storage** — SQLCipher with AES-256-GCM.
- ✅ **Anti-replay** — Each transaction redeemable exactly once.
- ✅ **Anti-tamper** — Debugger detection, root/jailbreak detection, binary integrity.
- ✅ **No subscriptions** — All purchases are one-time perpetual licenses.
- ✅ **Platform native** — Apple StoreKit, Google Billing Library, Stripe Elements (desktop).

**Available Products:**
- Personality Packs ($9.99) — Pro versions of Sable, Vex, Spark, Griff
- Avatar Skins ($3.99–$4.99) — Cyberpunk, Wizard, Astronaut, Military
- Voice Packs ($4.99–$5.99) — British Butler, Cybernetic, Regional accents
- Family Bundle ($24.99) — All personalities + skins + voices (save 40%)
- Base Station Hardware ($79.99) — Physical kitchen orb device
- Smart Home Module ($14.99) — Hue, Nest, Zigbee integration
- Jeeves Extensions ($19.99–$29.99) — Executor, Focus, Silo, Mechanic, Counsel, Hearth

## Jeeves Extensions

Optional addon modules that extend T.A. with specialized Jeeves personas. Each is a separate Rust crate under `modules/` implementing the `TAModule` plugin trait.

| Module | Price | Voice Trigger | Description |
|--------|-------|---------------|-------------|
| **Executor** | $29.99 | "Jeeves, check in" | Digital estate, dead man's switch, crypto inheritance |
| **Focus** | $19.99 | "Jeeves, focus mode" | Distraction blocking, flow detection, cognitive OS |
| **Silo** | $24.99 | "Jeeves, open the silo" | Air-gapped P2P workspace (requires Base Station) |
| **Mechanic** | $24.99 | "Jeeves, torque spec for..." | Tradesman assistant, OBD2, parts lookup |
| **Counsel** | $24.99 | "Jeeves, review this contract" | Contract review, risk analysis |
| **Hearth** | $19.99 | "Jeeves, start family interview" | Family time capsule, life story export |

Licenses are hardware-bound perpetual purchases via the same Ed25519 + SQLCipher stack as personality packs. The desktop app shows module status in the **Jeeves** tab (`ModulePanel.svelte`).

Regenerate scaffolds: `python3 scripts/generate-jeeves-modules.py`

## Architecture

```
┌─────────────────────────────────────────────────────────────┐
│                 T.A. HOUSEHOLD MESH                          │
│      (mDNS/Bonjour → QUIC P2P → CRDT Sync)                 │
├─────────────────────────────────────────────────────────────┤
│  ┌──────────┐  ┌──────────┐  ┌──────────┐  ┌──────────┐  │
│  │  Parent  │  │   Kid    │  │   Teen   │  │  Estate  │  │
│  │  Phone   │  │  Tablet  │  │  Phone   │  │   Hub    │  │
│  │ (Sable)  │  │ (Spark)  │  │  (Vex)   │  │ (Brain)  │  │
│  └──────────┘  └──────────┘  └──────────┘  └──────────┘  │
└─────────────────────────────────────────────────────────────┘
```

## Quick Start

**Contributors:** see [ROADMAP.md](ROADMAP.md) for the living checklist, checkpoints (CP-01…CP-08), and multitask agent waves. For **quick debug breaks** between waves, use [docs/DEBUG_CHECKLIST.md](docs/DEBUG_CHECKLIST.md) and `bash scripts/intermission.sh all-fast`.

### 1. Initialize
```bash
python3 scripts/build-ta.py --init
```

### 2. Open in Cursor
```bash
cursor .
# The .cursorrules file gives Cursor full architectural context
```

### 3. Build
```bash
# Desktop (Windows/Linux/macOS)
python3 scripts/build-ta.py --desktop

# Mobile (Android/iOS)
python3 scripts/build-ta.py --mobile

# Estate Hub (Raspberry Pi)
python3 scripts/build-ta.py --estate

# Dev mode (hot reload)
python3 scripts/build-ta.py --dev

# Everything
python3 scripts/build-ta.py --all
```

## Project Structure

```
ta-the-attendant/
├── .cursorrules              # Cursor AI context & rules
├── Cargo.toml                # Rust workspace root
├── crates/
│   ├── ta-core/              # Attendant brain, personality, memory, scheduler
│   ├── ta-mesh/              # P2P networking, CRDT sync, Red Button alerts
│   ├── ta-crypto/            # AES-256, PAKE, Ed25519, key management
│   ├── ta-voice/             # Whisper.cpp STT, Piper TTS, viseme mapping
│   ├── ta-avatar/            # 2.5D rig, lip sync, emotional states, skins
│   └── ta-payment/           # Secure licensing, hardware binding, store catalog
├── modules/                  # Jeeves extension crates (jeeves-executor, focus, silo, ...)
├── apps/
│   ├── estate/               # Headless home hub (Rust + Axum admin panel)
│   ├── desktop/              # Tauri app with avatar, chat, and store
│   └── mobile/               # Capacitor app with Red Button and voice
├── scripts/
│   └── build-ta.py           # Master build script
└── models/                   # GGUF models, Piper voice models, avatar skins
```

## Platform Targets

| Platform | Tech | Output |
|----------|------|--------|
| Windows | Tauri | `.msi` installer |
| Linux | Tauri | `.AppImage` / `.deb` |
| macOS | Tauri | `.dmg` bundle |
| Android | Capacitor | `.apk` |
| iOS | Capacitor | `.ipa` |
| Raspberry Pi | Rust | Binary + systemd service |

## Zero-Server Guarantee

- ❌ No hardcoded DNS or telemetry endpoints
- ❌ No cloud APIs — all AI runs locally via llama.cpp
- ❌ No subscription — one-time hardware + personality purchases
- ❌ No auto-updates phoning home — signed USB or LAN peer discovery
- ❌ No license server — all validation is local cryptography
- ✅ Open core — mesh protocol and crypto are open-source
- ✅ Faraday Test — works inside a signal-blocking cage

## Data Directory

```
~/.ta/
├── estate/           # Home hub data, LLM models
├── devices/<id>/     # Per-device settings, memory, voice cache
├── mesh/             # CRDT sync blobs, message queue
├── personalities/    # System prompts, LoRA adapters
├── avatars/          # Atlas PNGs, rig JSONs, skin packs
└── licenses.db       # SQLCipher encrypted payment licenses
```

## License

- **Open Source:** Mesh protocol, cryptography, CRDT engine, payment validation logic
- **Proprietary:** Personality packs, voice models, avatar skins, avatar engine

---

**Built with Cursor. Powered by Rust. Owned by you.**


## License

BASE is dual-licensed:

- **Open Core** (mesh, CRDT, LLM wrapper): [MIT License](LICENSE) — free to use, modify, distribute
- **Proprietary** (avatar, personalities, payments, modules): [Source-available](LICENSE-PROPRIETARY.md) — personal use free, commercial use requires license

Copyright (c) 2026 Kaine Mathew Couture. All rights reserved.
Sovereign AI Technologies Inc. is a planned business name.
