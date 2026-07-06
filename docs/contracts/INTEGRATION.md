# T.A. Integration Gates

Contract-first multi-agent build. **Do not invent parallel types** — implement traits in `docs/contracts/` inside the owning crate.

**Remaining work → [ROADMAP.md](../../ROADMAP.md)** (day-to-day checkboxes, CP-01…CP-08, agent waves). This file keeps gate history and contract rules only.

## Branch Naming

| Agent | Branch prefix |
|-------|----------------|
| Architect | `arch/gate0-foundation` |
| CryptoPayment | `crypto/*` |
| CoreBrain | `core/*` |
| Mesh | `mesh/*` |
| Voice | `voice/*` |
| Avatar | `avatar/*` |
| Estate | `estate/*` |
| Desktop | `desktop/*` |
| Mobile | `mobile/*` |
| Integrator | `integrate/gate-N-*` |

Only **Architect** or designated **Integrator** merges `integrate/gate-*` branches.

## Dependency Direction

```
apps → ta-core → {ta-voice, ta-avatar, ta-mesh, ta-crypto, ta-payment}
ta-payment → ta-crypto
ta-mesh → ta-crypto
```

**Forbidden:** `reqwest` except user-configured IMAP/SMTP. No cloud telemetry.

## Gate Checklist

### Gate 0 — Foundation (Architect) ✅

- [x] `cargo check --workspace` green
- [x] `docs/contracts/` frozen
- [x] All 11 `ta-core` submodules compile (stubs OK)
- [x] `scripts/build-ta.py --check` and `--test`

### Gate 1 — Parallel Foundation ✅

| Agent | Exit criteria | Status |
|-------|----------------|--------|
| CryptoPayment | Ed25519 receipt verify, hardware-bound keys, purchase stubs + unit tests | ✅ 9 tests (`ta-crypto` 3 + `ta-payment` 6) |
| CoreBrain | Replace Gate 0 stubs in 11 submodules; `LlmBackend` delegation | ✅ 25 tests |
| Mesh | mDNS, libp2p gossip, Automerge CRDT, Red Button relay | ✅ 11 tests |
| Voice | whisper/Piper pipeline, visemes, cpal/rodio threads | ✅ 14 tests |
| Avatar | rig/renderer/skin_loader, lip sync, render packets | ✅ 10 tests |

**Merge gate:** `cargo check --workspace` + `cargo test --workspace` ✅ (2026-07-02)

**Integrator fixes applied:**
- `apps/estate/src/main.rs`: import `ta_mesh::MeshBackend` for trait methods on `HouseholdMesh`
- `crates/ta-core/src/memory.rs`: standalone FTS5 schema (removed conflicting `content=` table); robust `forget()` via memories delete + JOIN recall; tests use `$TMPDIR`
- `crates/ta-core/src/estate.rs`: isolated temp dirs per test (fixes flaky config collision)
- `crates/ta-core/src/gamification.rs`: removed unused `Datelike` import
- Build env: use `TMPDIR=/home/ko/Projects/T.A./ta-the-attendant/.tmp` and `CARGO_TARGET_DIR` there when `/tmp` is full

**CryptoPayment vs Mesh:** `ta-mesh/src/crypto.rs` delegates to `ta_crypto::{encrypt_aes_gcm, decrypt_aes_gcm}` — CryptoPayment implementation retained.

### Gate 2 — Text Chat Vertical Slice (partial) 🔄

**Checkpoint:** [ROADMAP.md](../../ROADMAP.md) § A + § D — **CP-04** (W3). Day-to-day checkboxes live in ROADMAP only.

| Item | Status |
|------|--------|
| `llama-cpp-2` on `ta-estate` behind `llm-llama` feature | ✅ |
| `llama_complete()` in `llm_engine.rs` (Q4_K_M, 4096 ctx) | ✅ |
| `--download-models` GGUF curl (Mistral-7B Q4_K_M) | ✅ |
| Desktop `LlmMode::Local` (mock) vs `LlmMode::Estate` (WebSocket client) | ✅ |
| Estate WebSocket handler + `LlmEngine` trait wiring | ✅ |
| `Attendant::with_llm_backend` injection in `ta-core` | ✅ |
| CP-01 automated (W1/B1 green; GGUF on disk) | ✅ — `scripts/cp01-smoke.sh` |
| `SecureLicenseManagerApi` on `SecureLicenseManager` | ✅ |
| Desktop `npm run build` before `tauri build` (real `dist/`) | ✅ — `build-ta.py --desktop` |
| Morning/evening brief + gamification payload | ✅ — estate REST/WS + desktop `ChatResponse.gamification` |
| Multi-user Sable/Spark/Vex/Griff from config | ✅ — `[[family.members]]` in estate config; 8/8 `ta-estate` tests |
| CP-04 automated (`cp04_smoke.rs` + `scripts/cp04-smoke.sh`) | ✅ — user gate pending |
| CP-04 user gate (chat persist + store skin + brief smoke) | ⬜ |

### Gate 3 — Voice + Avatar (partial) 🔄

**Checkpoint:** [ROADMAP.md](../../ROADMAP.md) § B + § C — **CP-02**, **CP-03** (W2). Automated green 2026-07-02; user gates pending.

| Item | Status |
|------|--------|
| `voice-whisper` dev profile + `TA_DEV_VOICE=1` / `voice-native` on desktop | ✅ |
| `--download-models --with-voice` (whisper tiny + Piper dev voice) | ✅ |
| Piper ONNX inference when model present (`piper_backend.rs`) | ✅ |
| Per-Attendant piper copies (`piper-{sable,spark,vex,griff}.onnx`) | ✅ |
| `CallMonitor::with_voice_dir` → voicemail STT | ✅ |
| `VoicePipeline::round_trip` + visemes at 30fps | ✅ |
| `cargo test -p ta-voice --features voice-whisper` | ✅ 20/20 |
| Bundled atlases + `bootstrap_defaults()` → `~/.ta/avatars/` | ✅ |
| License-gated `change_avatar_skin` (all SKU types) | ✅ |
| `AttendantFace.svelte` atlas + rig + `lip_sync` from render packet | ✅ |
| `cargo test -p ta-avatar` | ✅ 14/14 |
| CP-03 automated (`cp03_smoke.rs` + `scripts/cp03-smoke.sh`) | ✅ — user gate pending |
| CP-02 automated (`scripts/cp02-smoke.sh`) | ✅ — user gate pending |
| CP-03 user gate (visual atlas + lip sync in running app) | ⬜ |
| Base Station hardware orb | ⬜ out of software scope |

### Gate 4 — Family Mesh (W4 automated — B4 PASS 2026-07-02)

**Checkpoint:** [ROADMAP.md](../../ROADMAP.md) § E — **CP-05** (W4). `scripts/cp05-smoke.sh`; two-machine LAN mDNS = user gate.

- [x] Parent-side decrypt of `encrypted-parent` Red Button payloads
- [x] Native Automerge in `scheduler.rs` (`automerge = "0.5"` in `ta-core`)
- [x] Two-machine mDNS + calendar delta sync (single-machine: `two_meshes_same_estate_calendar_crdt_sync`; LAN = user gate)
- [x] `PairingPanel.svelte` QR + PAKE session
- [x] `--faraday-test` on estate
- [x] `SyncPayload::CrewVisit` handler + UI stub (`mesh_hooks`, `crew_visits`, `CrewVisitPanel.svelte`)

### Gate 5 — Mobile + Payments + Remaining (W5 automated — B5 PASS 2026-07-02)

**Completion path:** [ROADMAP.md § Completion path — ship checklist](../../ROADMAP.md#completion-path--ship-checklist) (Wave C6 closes Gate 5 + Section J). Day-to-day execution: [Completion waves (agents-as-roles)](../../ROADMAP.md#completion-waves-agents-as-roles).

**Checkpoint:** [ROADMAP.md](../../ROADMAP.md) § F–H — **CP-06…CP-08** (W5–W7). W5: payment security automated green; native StoreKit/Play/Stripe SDK wiring remains Gate 5 follow-on (platform stub UX wired).

| Track | ROADMAP § | Status |
|-------|-----------|--------|
| Payments + anti-tamper | F | ✅ `scripts/cp06-smoke.sh` — native StoreKit/Play/Stripe **deferred** (stub UX + dev receipts) |
| CoreBrain depth (IMAP, gamification, Base Treaty) | G | ✅ `scripts/cp07-smoke.sh` — LoRA hook + Hue/Nest OAuth config loaders |
| Mobile Capacitor + FFI | H | ✅ `scripts/cp08-smoke.sh` — JNI C ABI + plugin fallback; 3B path in [MOBILE_3B.md](../MOBILE_3B.md) |
| Jeeves modules | I | ✅ registry + Silo Base Station gate + `wave-w8` B8 PASS |
| Build / release / ops | J | ✅ CI, Faraday doc, Pi deploy doc, `--init` personalities; Tauri artifacts **deferred** |

## Local Verify

```bash
export TMPDIR=/home/ko/Projects/T.A./ta-the-attendant/.tmp
export CARGO_TARGET_DIR=$TMPDIR/cargo-target
mkdir -p "$TMPDIR" "$CARGO_TARGET_DIR"

python3 scripts/build-ta.py --check   # cargo check --workspace
python3 scripts/build-ta.py --test    # cargo test --workspace
python3 scripts/build-ta.py --dev     # estate + desktop hot reload
bash scripts/cp-all-prep.sh           # CP-01…08 automated prep (fast)
```

## Blocked?

Open a note in this file under **Blockers** with agent name, file needed, and proposed trait change.

### Blockers

- **Native billing SDKs (StoreKit / Play / Stripe):** stub UX + `TA_DEV_PURCHASES=1` dev receipts complete; production checkout wiring deferred — see `platform_purchase.rs`.
- **Tauri release artifacts:** CI runs check/test/cp-all-prep; `.AppImage`/`.deb`/`.msi`/`.dmg` bundling deferred to release signing pipeline.
- **llama-cpp git dep:** Estate loads real GGUF via `llm-llama` on `ta-estate` (Gate 2 ✅); CP-01 manual smoke still pending — see ROADMAP § A.

### Architect notes (Gate 2+)

- **`LlmBackend` injection:** `Attendant::with_llm_backend(Arc<dyn LlmBackend>)` wired in `lib.rs`. Estate `LlmEngine` implements trait; mock fallback when no backend set.
- **`automerge` dep (Gate 4):** `scheduler.rs` stores opaque CRDT deltas locally. Add native Automerge merge when Mesh lands wire format.
- **IMAP TLS:** `email_parser.rs` uses plain TCP IMAP for user-configured accounts. Add STARTTLS/TLS (port 993) behind a feature flag in production.
- **Call monitor voice dir:** `CallMonitor::with_voice_dir` enables voicemail STT delegation to `ta_voice::VoicePipeline`.
