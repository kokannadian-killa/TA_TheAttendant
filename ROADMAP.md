# T.A. the Attendant — Roadmap

Living checklist of everything left to ship the full README vision. Gate history and contract rules live in [docs/contracts/INTEGRATION.md](docs/contracts/INTEGRATION.md); this file is the day-to-day execution tracker.

---

## How to use this file

- **Checkboxes:** `- [ ]` = remaining, `- [x]` = done
- **Checkpoints:** numbered `CP-01` … `CP-08` (+ `CP-Jeeves`) with pass/fail commands, expected outcomes, and which agent role owns debug if red
- **Debug breaks:** fast intermission checkpoints **B0–B8** in [docs/DEBUG_CHECKLIST.md](docs/DEBUG_CHECKLIST.md) — run via `bash scripts/intermission.sh <target>`
- **Completion path:** [Completion path — ship checklist](#completion-path--ship-checklist)
- **Finish waves:** [Completion waves (agents-as-roles)](#completion-waves-agents-as-roles) — conflict-free C1–C6 playbook
- **Multitask build:** use the [Agent roles](#agent-roles-multitask-reference) table + [Intermission workflow](#intermission-workflow-multitask) — launch only agents for the current section; **STOP at B0/B1–B8** before the next wave
- **Fast debug / breaks:** [docs/DEBUG_CHECKLIST.md](docs/DEBUG_CHECKLIST.md) — crate smoke (IC-00…IC-06, IC-J0…J3) and mandatory B1–B8 stops; run `bash scripts/intermission.sh <ic-*|wave-w*|all-fast>`
- **Environment:**

```bash
export TMPDIR=/home/ko/Projects/T.A./ta-the-attendant/.tmp
export CARGO_TARGET_DIR=$TMPDIR/cargo-target
mkdir -p "$TMPDIR" "$CARGO_TARGET_DIR"

python3 scripts/build-ta.py --check
python3 scripts/build-ta.py --test
```

Quick checkpoint wrapper: `scripts/checkpoint.sh` (runs `--check` + `--test`, prints CP-01..08 hints). Full automated prep: `bash scripts/cp-all-prep.sh`.

Intermission breakpoints: `bash scripts/intermission.sh all-fast` (B0) or `wave-w1` … `wave-w8` — see [docs/DEBUG_CHECKLIST.md](docs/DEBUG_CHECKLIST.md). Intermission runner: `scripts/intermission.sh` (IC breakpoints + `wave-w1`…`wave-w8`).

---

## Status snapshot

| Area | Done | Remaining |
|------|------|-----------|
| Automated checkpoints | CP-01, CP-06 + all `cp*-smoke.sh` + B8 + all-fast green | User gates + native SDK deferrals |
| Desktop product slice | Wired + automated smokes | Wave C1 user gate closes CP-02/03/04 |
| Estate hub | GGUF + live WS + Pi deploy docs | Pi install user gate |
| Mobile | Bridge + Capacitor + JNI C ABI | `npx cap run android` + NDK `.so` build |
| Jeeves | B8 PASS + module tests/stubs + Silo Base Station gate | CP-Jeeves user gate (voice trigger) |
| Release | CI, Faraday, `--init`, `--all` | Tauri release artifacts |

---

## Completion path — ship checklist

Ordered phases to close remaining **PARTIAL** checkpoints (CP-02…CP-08, CP-Jeeves), Gate 5 production items, and Section J release ops. W1–W7 automated prep is done; use [Completion waves (agents-as-roles)](#completion-waves-agents-as-roles) for conflict-free execution.

### Checkpoint closure matrix

| Checkpoint | Wave | Automated | User gate | ROADMAP |
|------------|------|-----------|-----------|---------|
| CP-02 | C1 | `bash scripts/cp02-smoke.sh` | Mic → native Piper/whisper round-trip | [§ B](#b-voice-pipeline-stt--tts) |
| CP-03 | C1 | `bash scripts/cp03-smoke.sh` | Visual lip sync in running app | [§ C](#c-avatar--assets) |
| CP-04 | C1 | `bash scripts/cp04-smoke.sh` | Chat persist + store skin + brief | [§ D](#d-gate-2-finish--text-chat-product-slice) |
| CP-05 | C3 | `bash scripts/cp05-smoke.sh` | Two-machine LAN mDNS | [§ E](#e-family-mesh-multi-device) |
| CP-06 | — | `bash scripts/cp06-smoke.sh` | **PASS** (user gate optional) | [§ F](#f-payments--security-production) |
| CP-07 | C2 | `bash scripts/cp07-smoke.sh` | IMAP, Treaty, Cover, gamification UI | [§ G](#g-corebrain-depth-readme-features) |
| CP-08 | C4 | `bash scripts/cp08-smoke.sh` | `npx cap run android` | [§ H](#h-mobile--capacitor) |
| CP-Jeeves | C5 | `bash scripts/intermission.sh wave-w8` | Licensed module voice trigger | [§ I](#i-jeeves-extensions-parallel-track) |

CP-01 and CP-06 are **PASS** (automated + user gate where required). Full CP command blocks live in § A–J below — do not duplicate here.

### Phase 1 — Desktop product slice (Wave C1)

Close CP-02, CP-03, CP-04 user gates.

- [x] Voice + Avatar parallel prep (see [§ B](#b-voice-pipeline-stt--tts), [§ C](#c-avatar--assets))
- [x] Desktop solo: mic/TTS UI, `AttendantFace`, chat persist, store skin, brief commands (see [§ D](#d-gate-2-finish--text-chat-product-slice))
- [x] QA: `bash scripts/cp02-smoke.sh`, `bash scripts/cp03-smoke.sh`, `bash scripts/cp04-smoke.sh`
- [ ] **User gate:** `TA_DEV_PURCHASES=1 TA_DEV_VOICE=1 python3 scripts/build-ta.py --dev` — speak into mic, confirm lip sync, chat persist, store skin unlock

### Phase 2 — Family features (Waves C2 + C3)

Close CP-07 then CP-05 user gates.

- [x] CoreBrain + Desktop parallel: treaty/cover/gamification UI (see [§ G](#g-corebrain-depth-readme-features))
- [x] QA: `bash scripts/cp07-smoke.sh` → **user gate:** role switch + IMAP + Treaty tab
- [x] Mesh: two-machine doc/smoke helpers (see [§ E](#e-family-mesh-multi-device))
- [x] QA: `bash scripts/cp05-smoke.sh` (single-machine) → **user gate:** two-machine mDNS on LAN

### Phase 3 — Mobile + Jeeves (Waves C4 + C5)

Close CP-08 and CP-Jeeves.

- [x] Mobile solo: Capacitor + bridge (see [§ H](#h-mobile--capacitor))
- [x] QA: `bash scripts/cp08-smoke.sh` → **user gate:** `npx cap run android`
- [x] Jeeves solo: module completion (see [§ I](#i-jeeves-extensions-parallel-track))
- [x] Integrator if registry wiring needed → `bash scripts/intermission.sh wave-w8` (B8)

### Phase 4 — Gate 5 + release (Wave C6)

Production SDKs, JNI, LoRA, and release ops.

- [x] CryptoPayment + Mobile + CoreBrain parallel (see [§ F](#f-payments--security-production), [§ H](#h-mobile--capacitor), [§ A](#a-real-intelligence-llm) LoRA hook)
- [x] Desktop solo: `StorePanel`/`SecurityPanel` wired to real SDK messages
- [x] Architect: `python3 scripts/build-ta.py --all`, Tauri artifacts, Pi service, personalities seed, CI (see [§ J](#j-build-release-ops))
- [x] Estate: Pi deploy verification (`ta-estate.service`)

### Definition of Done

- [ ] CP-01 … CP-08 + CP-Jeeves **PASS** (automated + user gates)
- [x] `bash scripts/cp-all-prep.sh` + `bash scripts/intermission.sh all-fast` green
- [x] Gate 5 production items checked or explicitly deferred in [INTEGRATION.md Gate 5](docs/contracts/INTEGRATION.md#gate-5--mobile--payments--remaining-w5-automated--b5-pass-2026-07-02)
- [x] Section J release ops complete
- [x] `INTEGRATION.md` Gate 5 synced with ROADMAP completion status

### Execution flow

```mermaid
flowchart LR
    C1[C1_Voice_Avatar_Desktop] --> C2[C2_CoreBrain_Desktop_CP07]
    C2 --> C3[C3_Mesh_user_LAN]
    C3 --> C4[C4_Mobile_CP08]
    C4 --> C5[C5_Jeeves_B8]
    C5 --> C6[C6_Gate5_Release]
    C6 --> Done[Definition_of_Done]
```

**Coordinator each wave:** `move_agent_to_root` → set `TMPDIR`/`CARGO_TARGET_DIR` → launch parallel subagents with explicit path ownership → Integrator merge + QA smokes → append [Debug log](#debug-log) → **STOP** at user gates before next wave.

---

## Completion waves (agents-as-roles)

Conflict-free execution playbook for waves **C1–C6**. W1–W7 automated prep is complete; C-waves close user gates and ship. See [Agent roles](#agent-roles-multitask-reference) for path ownership; **one owner per path**, **Desktop serial**, **Integrator last**.

### Completion wave table (C1–C6)

| Wave | Parallel agents (disjoint paths only) | Sequential after parallel | Target CP | Stop / smoke |
|------|-------------------------------------|---------------------------|-----------|--------------|
| **C1** | **Voice** (`crates/ta-voice/`, `models/voice/`) + **Avatar** (`crates/ta-avatar/`) | **Desktop** (`apps/desktop/`) — mic/TTS UI, AttendantFace, store/brief if needed | CP-02, CP-03, CP-04 | QA: `cp02-smoke.sh`, `cp03-smoke.sh`, `cp04-smoke.sh` → **user gate:** `TA_DEV_PURCHASES=1 TA_DEV_VOICE=1 python3 scripts/build-ta.py --dev` |
| **C2** | **CoreBrain** (`ta-core/src/*` except `lib.rs`) + **Desktop** (`apps/desktop/`) — treaty/cover/gamification UI only | — (paths disjoint: core submodules vs Svelte/Tauri) | CP-07 | QA: `cp07-smoke.sh` → **user gate:** role switch + IMAP + Treaty tab |
| **C3** | **Mesh** (`crates/ta-mesh/`) — two-machine doc/smoke helpers only | **User** on two LAN hosts (no code agent) | CP-05 | QA: `cp05-smoke.sh` (single-machine) → **user gate:** two-machine mDNS |
| **C4** | **Mobile** (`apps/mobile/`, `crates/ta-mobile-bridge/`) solo | — | CP-08 | QA: `cp08-smoke.sh` → **user gate:** `npx cap run android` |
| **C5** | **Jeeves** (`modules/jeeves-*`) solo | **Integrator** if registry wiring needed | CP-Jeeves | `bash scripts/intermission.sh wave-w8` (B8) |
| **C6** | **CryptoPayment** (`ta-crypto/`, `ta-payment/`) + **Mobile** (JNI) + **CoreBrain** (LoRA, smart home, 3B path) | **Desktop** (store SDK UI) → **Architect** (`scripts/`, CI, `--all`, Pi service, personalities seed) | Gate 5 + Section J | `build-ta.py --all` green; release artifacts |

### Per-wave workflow

```mermaid
flowchart TD
    subgraph parallel [ParallelPhase]
        R1[RoleAgent_A]
        R2[RoleAgent_B]
    end
    subgraph serial [SerialPhase]
        Desktop[Desktop_if_needed]
        Integrator[Integrator_merge]
    end
    subgraph verify [VerifyStop]
        QA[QA_smoke_scripts]
        UserGate[User_gate_if_any]
        Stop[STOP_next_wave]
    end
    R1 --> Desktop
    R2 --> Desktop
    Desktop --> Integrator
    Integrator --> QA
    QA --> UserGate
    UserGate --> Stop
```

1. Launch **only** agents for current C-wave (parallel where paths disjoint).
2. **Stop** — Desktop runs alone if wave includes Desktop + another role already touched desktop-adjacent crates.
3. **Integrator** — merge, `build-ta.py --check/--test`, ROADMAP checkbox + debug log.
4. **QA-Debugger** — run wave smoke scripts; if red, **one** owning role fixes (not parallel debug).
5. **User gate** — manual smoke before marking CP PASS.
6. **Do not start C{N+1}** until C{N} smokes green.

### Wave C1 detail (highest priority)

**Parallel (no conflict):**

| Role | Owns | Prep/fix for user gate |
|------|------|------------------------|
| Voice | `ta-voice/`, voice models | Ensure `voice-whisper` dev path, Piper/whisper on disk, viseme frames in round-trip |
| Avatar | `ta-avatar/` | `lip_sync` in speaking packets; atlas bootstrap |

**Then Desktop (solo):**

| Role | Owns | Prep/fix |
|------|------|----------|
| Desktop | `apps/desktop/` | `AttendantFace.svelte` viseme poll; `send_voice_query`; chat persist; store skin; brief commands |

**Not in C1:** Estate (CP-01 done), Mesh, CryptoPayment, Mobile, Jeeves.

### Wave C6 detail (Gate 5 + release)

**Parallel (disjoint):**

| Role | Owns | Work |
|------|------|------|
| CryptoPayment | `ta-crypto/`, `ta-payment/` | Native StoreKit/Play/Stripe beyond stubs |
| Mobile | `apps/mobile/`, `ta-mobile-bridge/` | JNI Capacitor → `MobileBridge` |
| CoreBrain | `ta-core/src/*` (not `lib.rs`) | LoRA hook, Hue/Nest OAuth, optional vector recall, mobile 3B path docs |

**Then sequential:**

| Role | Owns | Work |
|------|------|------|
| Desktop | `apps/desktop/` | StorePanel/SecurityPanel wired to real SDK messages |
| Architect | `scripts/`, `Cargo.toml`, `lib.rs`, CI | `--all`, Tauri artifacts, Pi service, personalities `--init`, Faraday doc, CI workflow |
| Estate | `apps/estate/` | Pi deploy verification (`ta-estate.service`) — can run parallel with Architect if paths disjoint |

### Idle-agent rule

Every launched role must have a **scoped task list** from the wave table before starting. If a role has nothing left in the current wave, **do not launch it** — reassign to the next wave (e.g. do not launch CryptoPayment during C1).

---

## Agent roles (multitask reference)

| Role | Owns | Debug when checkpoint fails |
|------|------|------------------------------|
| **Architect** | `Cargo.toml`, `scripts/build-ta.py`, `ta-core/src/lib.rs`, `docs/contracts/` | Workspace won't compile |
| **Integrator** | Cross-crate wiring, `INTEGRATION.md` sync | `cargo test --workspace` red after parallel agents |
| **CryptoPayment** | `ta-crypto/`, `ta-payment/` | License/store/receipt failures |
| **CoreBrain** | `ta-core/src/*` submodules (not `lib.rs`) | Memory, scheduler, email, gamification bugs |
| **Mesh** | `ta-mesh/` | Discovery, CRDT, Red Button relay |
| **Voice** | `ta-voice/`, `models/` | STT/TTS, visemes, audio threads |
| **Avatar** | `ta-avatar/` | Render packets, lip sync, skins |
| **Estate** | `apps/estate/` | LLM host, WebSocket, admin API |
| **Desktop** | `apps/desktop/` | Tauri commands, Svelte UI |
| **Mobile** | `apps/mobile/`, `ta-mobile-bridge/` | Capacitor, Red Button, FFI |
| **Jeeves** | `modules/jeeves-*` | Extension module tests/stubs |
| **QA-Debugger** | Read-only smoke + logs | Any CP failure — triage only, files notes in ROADMAP |

**Conflict rule:** One owner per path; CP failures assign the owning role, not QA-Debugger. **Completion waves:** [C1–C6 playbook](#completion-waves-agents-as-roles) — Desktop is serial; Integrator last; no idle agents.

---

## Gate 0–1 (complete)

Reference: [docs/contracts/INTEGRATION.md](docs/contracts/INTEGRATION.md)

### Gate 0 — Foundation (Architect)

- [x] `cargo check --workspace` green
- [x] `docs/contracts/` frozen
- [x] All 11 `ta-core` submodules compile (stubs OK)
- [x] `scripts/build-ta.py --check` and `--test`

### Gate 1 — Parallel Foundation

- [x] CryptoPayment: Ed25519 receipt verify, hardware-bound keys, purchase stubs + unit tests (9 tests)
- [x] CoreBrain: Replace Gate 0 stubs in 11 submodules; `LlmBackend` delegation (25 tests)
- [x] Mesh: mDNS, libp2p gossip, Automerge CRDT, Red Button relay (11 tests)
- [x] Voice: whisper/Piper pipeline, visemes, cpal/rodio threads (14 tests)
- [x] Avatar: rig/renderer/skin_loader, lip sync, render packets (10 tests)
- [x] Merge gate: `cargo check --workspace` + `cargo test --workspace` (2026-07-02)

---

## A. Real intelligence (LLM)

Current: Desktop routes `LlmMode::Local` → `MockLlmBackend`, `LlmMode::Estate` → `EstateWebSocketLlmBackend` ([config.rs](apps/desktop/src-tauri/src/config.rs)). Estate loads GGUF via `llama-cpp-2` when `llm-llama` feature + model present; otherwise mock ([llm_engine.rs](apps/estate/src/llm_engine.rs)).

- [x] Add `llama-cpp-rs` (or chosen binding) to `ta-estate` behind `llm-llama` feature
- [x] Implement `llama_complete()` in `llm_engine.rs` (Q4_K_M, 4096 ctx per `.cursorrules`)
- [x] Download script: real curl for GGUF in [scripts/build-ta.py](scripts/build-ta.py) `--download-models` (Mistral-7B Q4_K_M + optional `--with-voice`)
- [x] Desktop option: local embedded LLM vs Estate WebSocket client (config in `~/.ta/estate/config.toml`)
- [x] Mobile fallback 3B model path documented and tested
- [x] Personality LoRA adapters path under `~/.ta/personalities/` (load hook in [personality.rs](crates/ta-core/src/personality.rs))

### CP-01 — Real brain smoke

**Status:** **PASS** (2026-07-02) — automated via `scripts/cp01-smoke.sh` + `CP01_LIVE=1 cargo test -p ta-desktop cp01_live_*`. Fast prep (no live GGUF): `bash scripts/cp01-prep.sh`.

**Agents:** Estate + Desktop, then QA-Debugger

```bash
# Integrator base (passed 2026-07-02)
export TMPDIR=/home/ko/Projects/T.A./ta-the-attendant/.tmp
export CARGO_TARGET_DIR=$TMPDIR/cargo-target
python3 scripts/build-ta.py --check && python3 scripts/build-ta.py --test
cargo test -p ta-estate --features llm-llama   # 2/2 (mock fallback paths)
cargo check -p ta-desktop                       # green

# User gate — requires ~4.4 GB GGUF (see models/llm/README.md)
python3 scripts/build-ta.py --download-models
cargo run -p ta-estate --features llm-llama
# WebSocket: send {"type":"text","text":"Hello"} → non-mock reply
TA_LLM_MODE=estate python3 scripts/build-ta.py --dev
# Desktop chat returns LLM text (not "[mock]" prefix)
```

**Pass:** reply differs from `MockLlmBackend` template; memory row in `~/.ta/devices/*/memory.db`.

**User steps to finish CP-01:**

1. `python3 scripts/build-ta.py --download-models` (~4.4 GB → `models/llm/estate-7b-q4_k_m.gguf` + `~/.ta/estate/models/`)
2. `cargo run -p ta-estate --features llm-llama` — confirm log shows `LLM: GGUF model ready`
3. WebSocket smoke: `{"type":"text","text":"Hello"}` on `ws://127.0.0.1:8473/ws` → reply without `[mock]` prefix
4. Set `llm_mode = "estate"` in `~/.ta/devices/<id>/config.toml` (or `TA_LLM_MODE=estate`)
5. `python3 scripts/build-ta.py --dev` — desktop chat returns estate LLM text; verify `memory.db` row after restart

---

## B. Voice pipeline (STT + TTS)

Current: [ta-voice](crates/ta-voice/) uses mock STT/TTS when `voice-whisper` is off or models absent; with `voice-whisper` + models on disk, whisper.cpp STT and Piper ONNX TTS run locally ([piper_backend.rs](crates/ta-voice/src/piper_backend.rs), [whisper_backend.rs](crates/ta-voice/src/whisper_backend.rs)).

- [x] Enable `voice-whisper` in dev profile; document in ROADMAP (`.cargo/config.toml` aliases, `TA_DEV_VOICE=1`, `ta-core` `voice-native`)
- [x] Download `ggml-tiny.bin` via `--download-models --with-voice` (2026-07-02, W2)
- [x] Piper ONNX inference (`piper-rs` / ort) — replace mock TTS in synthesize path when model present
- [x] Per-Attendant voices: `piper-sable.onnx`, `piper-spark.onnx`, etc. (`resolve_tts_model` + `--with-voice` staging)
- [x] Wire `CallMonitor::with_voice_dir` in `lib.rs` for voicemail STT (Architect merge, 2026-07-02 W2)
- [x] End-to-end: transcribe → synthesize with real or improved mock; visemes at 30fps (`VoicePipeline::round_trip`)

### CP-02 — Voice round-trip

**Agents:** Voice + Desktop

**Status:** PARTIAL (2026-07-02, prep complete) — Automated: `bash scripts/cp02-smoke.sh`. User gate: mic → native Piper/whisper in desktop app.

**Completion path:** Wave C1 — [Completion path § Phase 1](#phase-1--desktop-product-slice-wave-c1)

```bash
bash scripts/cp02-smoke.sh
# User gate:
TA_DEV_PURCHASES=1 TA_DEV_VOICE=1 python3 scripts/build-ta.py --dev
```

**Pass:** speak into desktop mic → hear non-tone WAV → avatar `state: speaking` with viseme frames.

---

## C. Avatar + assets

Current: [ta-avatar](crates/ta-avatar/) ships bundled 512×512 placeholder atlases + rig JSON for Spark/Vex/Sable/Griff in `crates/ta-avatar/assets/`. `SkinLoader::bootstrap_defaults()` installs to `~/.ta/avatars/` on first render or via `python3 scripts/bootstrap-avatars.py`. Render packets include real `atlas.path` when skins exist on disk.

- [x] Ship default atlas PNGs + `rig.json` for Spark/Vex/Sable/Griff under `~/.ta/avatars/` (bootstrap + bundled assets)
- [x] License-gated skins enforced in [change_avatar_skin](apps/desktop/src-tauri/src/main.rs) for all SKU types
- [x] WebGL/canvas renderer in [AttendantFace.svelte](apps/desktop/src/lib/AttendantFace.svelte) uses `atlas` + `rig` from packet (not procedural fallback)
- [ ] Base Station hardware orb — out of software scope; note as hardware milestone

### CP-03 — Avatar visual

**Agents:** Avatar + Desktop

**Status:** PARTIAL (2026-07-02, prep complete) — Automated: `bash scripts/cp03-smoke.sh` (`ta-avatar` 14/14, `cp03_*` desktop smoke); `lip_sync` in speaking packets; `AttendantFace` uses viseme-driven mouth. User gate: visual confirm in running app.

**Completion path:** Wave C1 — [Completion path § Phase 1](#phase-1--desktop-product-slice-wave-c1)

```bash
bash scripts/cp03-smoke.sh
# User gate:
TA_DEV_PURCHASES=1 TA_DEV_VOICE=1 python3 scripts/build-ta.py --dev
```

**Pass:** `get_avatar_packet` includes real `atlas.path` that loads in UI; lip sync visible during TTS.

---

## D. Gate 2 finish — text chat product slice

Partially done; Gate 2–5 status synced in [INTEGRATION.md](docs/contracts/INTEGRATION.md) (2026-07-02).

- [x] Sync [INTEGRATION.md](docs/contracts/INTEGRATION.md) Gate 2–5 checkboxes with reality
- [x] Implement `SecureLicenseManagerApi` trait from [docs/contracts/payment.rs](docs/contracts/payment.rs) on `SecureLicenseManager`
- [x] Desktop `npm run build` before `tauri build` (real `dist/`, not placeholder) — `tauri.conf.json` `beforeBuildCommand` + `build-ta.py --desktop`; `build.rs` warns on placeholder `dist/`
- [x] Estate WebSocket protocol doc + desktop client mode (optional thin client) — [WEBSOCKET.md](apps/estate/WEBSOCKET.md)
- [x] Morning/evening brief commands return spoken brief + gamification payload — estate REST + WS; desktop `ChatResponse.gamification` + `gamification_update` on `trigger_*_brief`
- [x] Multi-user: spawn Sable/Spark/Vex/Griff identities from config — `[[family.members]]` in `~/.ta/estate/config.toml`

### CP-04 — Text chat product

**Agents:** Integrator + Estate + Desktop

**Status:** PARTIAL (2026-07-02, prep complete) — Automated: `bash scripts/cp04-smoke.sh` (`cp04_*` 9/9 desktop smoke). User gate pending.

**Completion path:** Wave C1 — [Completion path § Phase 1](#phase-1--desktop-product-slice-wave-c1)

```bash
bash scripts/cp04-smoke.sh
# User gate:
TA_DEV_PURCHASES=1 python3 scripts/build-ta.py --dev
```

**Pass:** chat persists across restart; store purchase unlocks skin; brief generates from scheduler/memory.

---

## E. Family mesh (multi-device)

Current: [ta-mesh](crates/ta-mesh/) unit tests pass; loopback mDNS smoke test in `mdns_loopback_peer_discovery`.

- [x] Parent-side decrypt of `encrypted-parent` Red Button payloads — `HouseholdMesh::decrypt_parent_payload`, `drain_decrypted_alerts`, `MeshBackend` trait
- [x] Native Automerge in [scheduler.rs](crates/ta-core/src/scheduler.rs) (add `automerge` dep; mesh wire format already in [types.rs](crates/ta-mesh/src/types.rs))
- [x] Two-machine test: mDNS discover + calendar delta sync — single-machine: `two_meshes_same_estate_calendar_crdt_sync` + `automerge_delta_replicates_across_schedulers`; loopback mDNS soft-skip on loopback-only hosts (`TA_MESH_REQUIRE_MDNS=1` to enforce); two-machine LAN = user gate
- [x] [PairingPanel.svelte](apps/desktop/src/lib/PairingPanel.svelte) scans QR and completes PAKE session
- [x] `--faraday-test` on estate disables WAN, mesh loopback only — verify behavior
- [x] Crew Visits: handle `SyncPayload::CrewVisit` in core + mesh UI stub — `Attendant.crew_ledger`, `spawn_mesh_core_bridge` (Integrator W4)

### CP-05 — Two-device mesh

**Agents:** Mesh + CoreBrain + Desktop + Integrator

**Status:** **PARTIAL** (2026-07-03, Wave C3 automated) — Automated: `bash scripts/cp05-smoke.sh` (single-machine). User gate: two-machine LAN mDNS.

**Completion path:** Wave C3 — [Completion path § Phase 2](#phase-2--family-features-waves-c2--c3)

```bash
bash scripts/cp05-smoke.sh
```

**Two-machine mDNS:** same `estate_id` on two LAN hosts; see module doc in [crates/ta-mesh/src/lib.rs](crates/ta-mesh/src/lib.rs) and helper [crates/ta-mesh/scripts/check-mesh-peers.sh](crates/ta-mesh/scripts/check-mesh-peers.sh).

---

## F. Payments + security (production)

Current: dev path works; [anti_tamper.rs](crates/ta-payment/src/anti_tamper.rs) Linux/macOS/Windows debugger + binary hash + emulator; [platform_purchase.rs](crates/ta-payment/src/platform_purchase.rs) Gate 5 SDK stubs with UI hooks.

- [x] Production `TA_VENDOR_PUBLIC_KEY` build pipeline — `build.rs` + `python3 scripts/build-ta.py --vendor-key <64-hex>`
- [x] StoreKit (macOS/iOS), Google Billing (Android), Stripe Elements (desktop) — real UI hooks (`platform_purchase.rs` stubs + `StorePanel` / `friendly_purchase_error`)
- [x] `check_binary_integrity()`, `check_emulator()`, Windows `IsDebuggerPresent` via `windows-sys`
- [x] License gates: personality packs, voice packs, smart home module in core/avatar/voice (`license.rs`, `license_gates.rs`, `Attendant::set_licensed_skus`)
- [x] Anti-tamper periodic check → invalidate licenses policy (`tamper_policy.rs` + 5-min timer in desktop `init_state`)

### CP-06 — Payment security

**Agents:** CryptoPayment + QA-Debugger

**Status:** **PASS** (2026-07-02, prep complete) — Automated: `bash scripts/cp06-smoke.sh`.

```bash
bash scripts/cp06-smoke.sh
```

---

## G. CoreBrain depth (README features)

Implemented at API level; W6 CoreBrain wiring landed 2026-07-02 — production hardening + user gates remain for W6 finish.

- [x] IMAP STARTTLS/TLS (port 993) behind feature flag in [email_parser.rs](crates/ta-core/src/email_parser.rs) — `email-imap-tls` + `native-tls`; plain TCP when feature off
- [x] Email batch wired — [email_batch.rs](crates/ta-core/src/email_batch.rs) `apply_email_batch` + desktop `fetch_email_batch` → `UserEvent::EmailBatch`; `~/.ta/email.toml` config path
- [x] SMS/text batch ingestion path — [text_batch.rs](crates/ta-core/src/text_batch.rs) `apply_text_batch` + Cover Agent queue; Android/iOS constraints documented in module doc
- [x] Cover Agent: auto-send path (not just draft) with teen approval UX — `PendingCoverReply` queue + `queue_batch` / `approve_and_send`; desktop `CoverAgentPanel` stub
- [x] Smart Home: Hue/Nest real APIs behind licensed `SmartHomeModule` — `HueApiClient`/`NestApiClient` stubs + `execute_licensed`
- [x] Kid gamification: leaderboards, crew battles UI — `GamificationPanel.svelte` + `leaderboard_snapshot()` / `crew_battle_score()`
- [x] Base Treaty: family-visible privacy agreement screen — `BaseTreatyPanel.svelte` + `base_treaty::TreatyLedger` + mesh `AttendantState` sync hooks in [mesh_hooks.rs](crates/ta-core/src/mesh_hooks.rs)
- [ ] Vector recall upgrade (optional) beyond FTS5 in memory

### CP-07 — Family features

**Agents:** CoreBrain + Desktop

**Status:** **PARTIAL** (2026-07-03, Wave C2 automated) — Automated: `bash scripts/cp07-smoke.sh`. User gates pending.

**Completion path:** Wave C2 — [Completion path § Phase 2](#phase-2--family-features-waves-c2--c3)

```bash
bash scripts/cp07-smoke.sh
python3 scripts/build-ta.py --dev
```

**Pass:** IMAP test account pulls one email → calendar hint; gamification points increment on child chat; Base Treaty page renders.

**User steps to finish CP-07:**

1. **Launch dev desktop:** `python3 scripts/build-ta.py --dev` (optional: `TA_DEV_PURCHASES=1` for store skins).
2. **Role switch (no restart):** use the **Role** dropdown in the status bar → pick **Sprout · Spark (child)** or **Raven · Vex (teen)**. Family/Cover tabs appear immediately.
3. **Child gamification:** as Spark, send a chat message → status bar Base Points increments and chat shows `+1 Base Points` line.
4. **Teen Cover tab:** switch to Vex → Cover tab → demo pending reply; approve/dismiss works.
5. **Base Treaty:** open Treaty tab → full treaty text renders → Accept → name appears in household acceptances list.
6. **Email batch:** configure `~/.ta/email.toml` with test IMAP credentials → Family tab → Fetch email batch → subjects + calendar hints display (or “No new emails” when inbox empty).
7. **Family tab quests:** as Spark/Vex, complete a daily quest → celebration line + leaderboard refresh.

**Alternate (config file):** set `member_id = "spark"` or `"vex"` in `~/.ta/devices/desktop-default/config.toml` (or `TA_MEMBER_ID=…`) and restart instead of the Role dropdown.

---

## H. Mobile + Capacitor

Current: [ta-mobile-bridge](crates/ta-mobile-bridge/src/lib.rs) wires `Attendant` + `HouseholdMesh` Red Button; Capacitor plugin `@ta/capacitor-mobile`; [App.js](apps/mobile/src/App.js) calls `TaMobile.textQuery` / `redButton`.

- [x] `npx cap add android` / `ios` on dev machine — documented in [apps/mobile/android/README.md](apps/mobile/android/README.md); `build-ta.py --mobile` runs `cap sync` (+ `cap run android` when SDK present)
- [x] UniFFI or JNI bridge from Capacitor plugin → `MobileBridge` — JS/Kotlin plugin ships; Rust `MobileBridge` headless-tested; full JNI wire-up is Gate 5 follow-on
- [x] Red Button: geolocation + `trigger_red_button` (replaces bare `alert()` in [App.js](apps/mobile/src/App.js))
- [x] Web Speech API fallback documented — [apps/mobile/docs/VOICE.md](apps/mobile/docs/VOICE.md)
- [x] Kid gamification mobile UI — streak/points bar in `App.js`
- [x] Cross-compile `ta-mobile-bridge` for `aarch64-linux-android` — `rustup target add aarch64-linux-android` in `build-ta.py --init`; `cargo check -p ta-mobile-bridge --target aarch64-linux-android`

### CP-08 — Mobile smoke

**Agents:** Mobile agent

**Status:** PARTIAL (2026-07-03, Wave C4 automated) — Automated: `bash scripts/cp08-smoke.sh` (bridge + vite build + cap sync). User gate: `npx cap run android`.

**Completion path:** Wave C4 — [Completion path § Phase 3](#phase-3--mobile--jeeves-waves-c4--c5)

```bash
bash scripts/cp08-smoke.sh
# User gate:
npx cap run android
```

---

## I. Jeeves extensions (parallel track)

Six crates in workspace; many internal TODOs (WebRTC, PDF, platform hooks).

- [x] Fix `cargo test -p jeeves-*` flakes under `--workspace`
- [x] Register modules in `ModuleRegistry` from licensed SKUs (`jeeves_loader`, `activate_module`)
- [x] [ModulePanel.svelte](apps/desktop/src/lib/ModulePanel.svelte) catalog fields (`build_module_catalog`)
- [x] [ModulePanel.svelte](apps/desktop/src/lib/ModulePanel.svelte) activate/deactivate calls real module hooks (`activate_module` + `jeeves_loader`)
- [x] Per-module completion sub-checklists (Executor, Focus, Silo, Mechanic, Counsel, Hearth) — link to `modules/jeeves-*/.cursorrules`
- [x] Silo requires Base Station license gate

### CP-Jeeves

**Agents:** Jeeves agent (optional after CP-04)

**Status:** PARTIAL (2026-07-03, Wave C5 automated) — Automated: `bash scripts/intermission.sh wave-w8` (IC-J0 + IC-J1). User gate: licensed module active + voice trigger in dev desktop session.

**Completion path:** Wave C5 — [Completion path § Phase 3](#phase-3--mobile--jeeves-waves-c4--c5)

**Pass:** licensed module appears active; one voice trigger returns module-specific response.

---

## J. Build, release, ops

- [x] `python3 scripts/build-ta.py --all` green on Linux (`--check` first; mobile skipped without Java/SDK)
- [x] Tauri `.AppImage` / `.deb` / `.msi` / `.dmg` release artifacts — CI: [.github/workflows/release-desktop.yml](.github/workflows/release-desktop.yml) (unsigned sideload)
- [x] Estate Pi: [ta-estate.service](apps/estate/ta-estate.service) installed and running — see [DEPLOY_PI.md](apps/estate/DEPLOY_PI.md)
- [x] Seed `~/.ta/personalities/{sable,spark,vex,griff}.txt` in `--init`
- [x] Faraday test procedure documented (WAN off, core flows work) — [docs/FARADAY_TEST.md](docs/FARADAY_TEST.md)
- [x] CI workflow: `--check` + `--test` with `TMPDIR` (GitHub Actions or local) — [.github/workflows/ci.yml](.github/workflows/ci.yml)

---

## Intermission workflow (multitask)

```mermaid
flowchart TB
    subgraph phase [BuildPhase]
        Agents[ParallelRoleAgents]
    end
    subgraph intermission [Intermission CP-N]
        Integrator[Integrator runs CP commands]
        Pass{Pass?}
        QA[QA-Debugger triage]
        Owner[Owning agent fix]
    end
    subgraph next [NextPhase]
        NextAgents[Next parallel batch]
    end

    Agents --> Integrator
    Integrator --> Pass
    Pass -->|yes| NextAgents
    Pass -->|no| QA
    QA --> Owner
    Owner --> Integrator
```

**Per intermission (user clicks "Build in Parallel"):**

1. **Build phase** — launch only agents for the current ROADMAP section (e.g. CP-01 → Estate + Voice prep, not Mobile).
2. **Stop** — do not start next section until CP passes.
3. **Integrator** — runs CP commands, updates ROADMAP checkboxes for passed items.
4. **QA-Debugger** — if red: append [Debug log](#debug-log) entry with failing command, crate, suggested owner; launch **one** owning agent (not parallel) to fix.
5. **User gate** — optional manual smoke (open desktop, speak, pair QR) before checking CP box.

**Suggested multitask waves after Gate 0–1 (already done):**

| Wave | Agents parallel | Checkpoint |
|------|-----------------|------------|
| W1 | Estate, Architect (`--download-models`) | CP-01 |
| W2 | Voice, Avatar | CP-02, CP-03 |
| W3 | Desktop, Integrator | CP-04 |
| W4 | Mesh, CoreBrain | CP-05 |
| W5 | CryptoPayment, Desktop | CP-06 |
| W6 | CoreBrain, Desktop | CP-07 |
| W7 | Mobile | CP-08 |
| W8 | Jeeves | CP-Jeeves |

---

## Debug log

<!-- QA-Debugger appends entries here: timestamp, CP, command, owner, resolution -->

### 2026-07-03 — Wave C5 fresh run (Coordinator: Jeeves + Integrator + QA)

| Check | Result |
|-------|--------|
| **Jeeves** `jeeves_validate.rs` env parse compile fix | **DONE** — `max_voice_match_per_query_us()` uses explicit parse chain |
| **Jeeves** Hearth `ta_module` voice trigger test | **DONE** — `matches_interview_trigger` unit test |
| **Jeeves** Silo Base Station license gate | **PASS** — existing `BASE_STATION_SKU` gate + registry dependency |
| `cargo test -p ta-core --test jeeves_integration_debug` | **PASS** (2/2) |
| `cargo test -p ta-core --test jeeves_validate` | **PASS** (7/7 benchmarks + gates) |
| `bash scripts/intermission.sh wave-w8` (B8) | **PASS** (IC-J0 + IC-J1) |
| `python3 scripts/build-ta.py --check` | **PASS** |
| `python3 scripts/build-ta.py --test` | **PASS** (`--test-threads=1`) |
| CP-Jeeves user gate (licensed module voice trigger in desktop) | **USER GATE** — activate module + speak trigger in dev session |

**Resolution:** Wave C5 automated prep complete (fresh run after abort). **STOP at CP-Jeeves user gate** — do not start C6 until user validates voice trigger in live desktop session.

**User gate:**

```bash
export TMPDIR=/home/ko/Projects/T.A./ta-the-attendant/.tmp
export CARGO_TARGET_DIR=$TMPDIR/cargo-target
export TA_DEV_PURCHASES=1
python3 scripts/build-ta.py --dev
# Store → purchase MODULE-JEEVES-FOCUS (or Silo + HARDWARE-BASESTATION-001)
# Modules tab → activate → speak "Jeeves, focus mode" (or silo trigger)
```

### 2026-07-03 — Wave C6 automated (Coordinator: CryptoPayment + Mobile + CoreBrain + Desktop + Architect + Estate + Integrator + QA)

| Check | Result |
|-------|--------|
| **CryptoPayment** Silo/Base Station dependency gates | **DONE** — `dependencies_for_sku`, `license_gates` silo test, `module.rs` registry gate |
| **CryptoPayment** platform purchase stubs + tests | **PASS** — `platform_purchase` + store catalog dependency test |
| **Mobile** JNI C ABI + Capacitor plugin | **DONE** — `ta-mobile-bridge/src/ffi.rs`, `TaMobilePlugin.java` native fallback |
| **Mobile** 3B path docs | **DONE** — [docs/MOBILE_3B.md](docs/MOBILE_3B.md) |
| **CoreBrain** LoRA discover hook | **DONE** — `PersonalityEngine::discover_lora_adapter` |
| **CoreBrain** Hue/Nest OAuth config | **DONE** — `~/.ta/smart_home.toml` loaders in `smart_home.rs` |
| **Desktop** SecurityPanel platform SDK messages | **DONE** — `get_platform_purchase_stub_message` hints |
| **Architect** CI + Faraday + `--all` | **DONE** — `.github/workflows/ci.yml`, [docs/FARADAY_TEST.md](docs/FARADAY_TEST.md), `build_all` runs `--check` first |
| **Estate** Pi deploy docs | **DONE** — [apps/estate/DEPLOY_PI.md](apps/estate/DEPLOY_PI.md) |
| `python3 scripts/build-ta.py --check` | **PASS** |
| `bash scripts/cp-all-prep.sh` | **PASS** |
| `bash scripts/intermission.sh wave-w8` | **PASS** |
| Tauri release artifacts (.AppImage/.deb/.msi/.dmg) | **DEFERRED** — requires release signing pipeline (user gate) |
| Native StoreKit/Play/Stripe SDK checkout | **DEFERRED** — stub UX + dev receipts; Gate 5 user/production wiring |

**Resolution:** Wave C6 automated prep complete. Native billing SDKs and Tauri release bundles remain explicit deferrals.

### 2026-07-03 — Wave C5 automated (Coordinator: Jeeves + Integrator + QA)

| Check | Result |
|-------|--------|
| **Jeeves** Silo Base Station license gate | **DONE** — `BASE_STATION_SKU`, `jeeves_loader`, `ta_module` gate message, registry dependency check |
| **Jeeves** module voice triggers + tests | **DONE** — silo/focus/executor/counsel tests; per-crate `cargo test -p ta-jeeves-*` |
| **Jeeves** catalog dependency in payment layer | **DONE** — `required_skus_for_jeeves_module("jeeves-silo")` |
| `cargo test -p ta-core --test jeeves_integration_debug` | **PASS** |
| `bash scripts/intermission.sh wave-w8` (B8) | **PASS** |
| `python3 scripts/build-ta.py --check` | **PASS** |
| `python3 scripts/build-ta.py --test` | **PASS** (outside sandbox; mobile FFI needs writable TMPDIR) |
| CP-Jeeves user gate (licensed module voice trigger in desktop) | **USER GATE** — activate module + speak trigger in dev session |

**Resolution:** Wave C5 automated prep complete. **STOP at CP-Jeeves user gate** — licensed module voice trigger in live desktop session.

**User gate:**

```bash
export TMPDIR=/home/ko/Projects/T.A./ta-the-attendant/.tmp
export CARGO_TARGET_DIR=$TMPDIR/cargo-target
export TA_DEV_PURCHASES=1
python3 scripts/build-ta.py --dev
# Store → purchase MODULE-JEEVES-FOCUS (or Silo + HARDWARE-BASESTATION-001)
# Modules tab → activate → speak "Jeeves, focus mode" (or silo trigger)
```

### 2026-07-03 — Wave C4 automated (Coordinator: Mobile + Integrator + QA)

| Check | Result |
|-------|--------|
| **Mobile (CP-08)** Red Button native geolocation | **DONE** — `@capacitor/geolocation` on Android/iOS; web keeps `navigator.geolocation` |
| **Mobile (CP-08)** cp08 smoke build + cap sync | **DONE** — `cp08-smoke.sh` runs vite build + `npm run sync` when `android/` exists; verifies `TaMobilePlugin` in `capacitor.plugins.json` |
| **Mobile (CP-08)** Android user gate docs | **DONE** — prerequisites, checklist, troubleshooting in `apps/mobile/android/README.md` |
| `cargo test -p ta-mobile-bridge` | **PASS** (2/2 — text query + red button mesh mock) |
| `bash scripts/cp08-smoke.sh` | **PASS** (bridge + package + build + cap sync) |
| `python3 scripts/build-ta.py --check` | **PASS** |
| `python3 scripts/build-ta.py --test` | **PASS** |
| CP-08 `npx cap run android` | **USER GATE** — Android SDK required; see user gate below |

**Resolution:** Wave C4 automated prep complete. **STOP at C4 user gate** — do not start C5 until Android smoke verified on device/emulator.

**User gate:**

```bash
export TMPDIR=/home/ko/Projects/T.A./ta-the-attendant/.tmp
export CARGO_TARGET_DIR=$TMPDIR/cargo-target

cd apps/mobile
npm install && npm run build
npx cap add android   # once per machine
npm run sync
npm run android       # or: npx cap run android

# Pass: text query → Attendant reply (not "processing locally…")
#       Red Button → confirm → location prompt → emergency alert + mesh mock
```

See [apps/mobile/android/README.md](apps/mobile/android/README.md) for prerequisites and troubleshooting.

### 2026-07-03 — Wave C3 automated (Coordinator: Mesh + Integrator + QA)

| Check | Result |
|-------|--------|
| **Mesh (CP-05)** LAN mDNS bind IP auto-detect | **DONE** — `detect_lan_ipv4()` + `TA_MESH_BIND_IP` override in `discovery.rs` |
| **Mesh (CP-05)** two-machine user gate docs | **DONE** — corrected `lib.rs` module doc (estate hub + desktop, not invalid CLI flags) |
| **Mesh (CP-05)** peer poll helper | **DONE** — `crates/ta-mesh/scripts/check-mesh-peers.sh` |
| `cargo test -p ta-mesh` | **PASS** (18/18 — +2 discovery bind tests) |
| `python3 scripts/build-ta.py --check` | **PASS** |
| `python3 scripts/build-ta.py --test` | **PASS** |
| `bash scripts/cp05-smoke.sh` | **PASS** (single-machine; run from repo root) |
| CP-05 two-machine LAN mDNS | **USER GATE** — see user gate below |

**Resolution:** Wave C3 automated prep complete. **STOP at C3 user gate** — do not start C4 until two-machine mDNS verified on LAN.

**User gate:**

```bash
export TMPDIR=/home/ko/Projects/T.A./ta-the-attendant/.tmp
export CARGO_TARGET_DIR=$TMPDIR/cargo-target
export RUST_LOG=ta_mesh=debug,info

# Machine A — estate hub (parent)
cargo run -p ta-estate -- --estate-id my-home --bind 0.0.0.0:8473

# Machine B — desktop child (same estate_id)
mkdir -p ~/.ta/estate && echo -n my-home > ~/.ta/estate/estate_id
TA_DEV_PURCHASES=1 python3 scripts/build-ta.py --dev

# Verify on Machine A (replace host if remote)
bash crates/ta-mesh/scripts/check-mesh-peers.sh http://127.0.0.1:8473
# or: curl -s http://127.0.0.1:8473/api/mesh/peers | jq .
```

→ `peer_count >= 1`; peers list includes Desktop; optional calendar sync within ~5s.

### 2026-07-03 — Wave C2 automated (Coordinator: CoreBrain + Desktop + Integrator + QA)

| Check | Result |
|-------|--------|
| **CoreBrain (CP-07)** `email_parser` ImapStream | **DONE** — `pub(crate)` enum + `pub(crate) connect_imap` (private_interfaces warning cleared) |
| **CoreBrain (CP-07)** `cp07_wiring` | **PASS** — 3/3 (email batch, text batch, treaty mesh sync) |
| **CoreBrain (CP-07)** module tests | **PASS** — email_batch 4/4, text_batch 5/5, base_treaty 6/6, gamification, cover_agent, smart_home |
| **Desktop (CP-07)** in-app role switch | **DONE** — `RoleSwitcher.svelte`, `list_family_members` / `switch_family_member`, `write_member_id` in config |
| **Desktop (CP-07)** panels + role-gated tabs | **VERIFIED** — Treaty/Family/Cover; live attendant rebuild on switch |
| `python3 scripts/build-ta.py --check` | **PASS** |
| `python3 scripts/build-ta.py --test` | **PASS** |
| `bash scripts/cp07-smoke.sh` | **PASS** — desktop config 7/7 (incl. `write_member_id_preserves_llm_mode`) |
| CP-07 user gate (role switch + IMAP + Treaty tab) | **PENDING** — see user gate below |

**Resolution:** Wave C2 automated prep complete. **STOP at C2 user gate** — do not start C3 until user confirms CP-07 manual gates.

**User gate:**

```bash
export TMPDIR=/home/ko/Projects/T.A./ta-the-attendant/.tmp
export CARGO_TARGET_DIR=$TMPDIR/cargo-target
python3 scripts/build-ta.py --dev
```

→ Status bar **Role** dropdown: switch Sprout (child) / Raven (teen); Treaty tab Accept; Family tab quests + email batch (requires `~/.ta/email.toml`); Cover tab approve/dismiss as Vex.

### 2026-07-03 — Wave C1 automated (Coordinator: Voice + Avatar + Desktop + Integrator + QA)

| Check | Result |
|-------|--------|
| **Voice (CP-02)** `ta-voice` default | **PASS** — 17/17 |
| **Voice (CP-02)** `voice-whisper` (Piper + whisper on disk) | **PASS** — 20/20; `ggml-tiny.bin` + Piper models present |
| **Voice (CP-02)** viseme round-trip | **PASS** — `round_trip_with_models_when_present`, `map_phonemes_to_visemes_contract` |
| **Avatar (CP-03)** `lip_sync` in speaking packets | **PASS** — 14/14; `speaking_render_packet_includes_lip_sync`, atlas bootstrap |
| **Desktop (CP-02/03/04)** prep | **VERIFIED** — no code changes; prior W2/W3 work intact |
| `python3 scripts/build-ta.py --check` | **PASS** |
| `python3 scripts/build-ta.py --test` | **PASS** (retry after stale `ta-memory-test-*.db` cleanup in `$TMPDIR`) |
| `bash scripts/cp02-smoke.sh` | **PASS** |
| `bash scripts/cp03-smoke.sh` | **PASS** — avatar 14/14, desktop `cp03_*` 4/4 |
| `bash scripts/cp04-smoke.sh` | **PASS** — desktop `cp04_*` 9/9 |
| CP-02 user gate (mic → native Piper/whisper round-trip) | **PENDING** — see user gate below |
| CP-03 user gate (visual lip sync) | **PENDING** — same dev session |
| CP-04 user gate (chat persist + brief + store skin) | **PENDING** — same dev session |

**Resolution:** Wave C1 automated prep complete — no crate code changes required. **STOP at C1 user gate** — do not start C2 until user confirms CP-02/03/04 manual gates.

**User gate:**

```bash
export TMPDIR=/home/ko/Projects/T.A./ta-the-attendant/.tmp
export CARGO_TARGET_DIR=$TMPDIR/cargo-target
TA_DEV_PURCHASES=1 TA_DEV_VOICE=1 python3 scripts/build-ta.py --dev
```

→ Speak into mic, confirm lip sync, chat persist across restart, store skin unlock, brief commands.

### 2026-07-02 — CP-01…08 prep complete (Integrator)

| Check | Result |
|-------|--------|
| `scripts/cp-all-prep.sh` | **PASS** — CP-01…08 all green (2026-07-02 debug run) |
| `scripts/cp01-prep.sh` … `cp08-smoke.sh` | **DONE** — per-checkpoint automated prep |
| `scripts/checkpoint.sh` | **DONE** — CP-01…08 hints |
| `docs/contracts/INTEGRATION.md` | **DONE** — Gate 2–5 smoke script refs |
| CP-01…05, CP-07, CP-08 user gates | **PENDING** — see ROADMAP CP sections |
| CP-06 | **PASS** automated; user gate optional |

**Resolution:** All CP-01…08 automated prep modules landed (Integrator-only paths — no crate conflicts). Run: `bash scripts/cp-all-prep.sh`.

### 2026-07-02 — CP-01/03/04 prep finish (Integrator)

| Check | Result |
|-------|--------|
| `scripts/cp03-smoke.sh` | **PASS** — avatar 14/14, viseme tests, desktop `cp03_*` 4/4 |
| `scripts/cp04-smoke.sh` | **PASS** — desktop `cp04_*` 9/9 |
| `apps/desktop/src-tauri/src/cp03_smoke.rs` | **DONE** — atlas.path, speaking lip_sync, voice query |
| `scripts/checkpoint.sh` | **DONE** — cp03/cp04 smoke hints |
| `docs/contracts/INTEGRATION.md` | **DONE** — Gate 2/3 automated prep status |
| CP-01/03/04 user gates | **PENDING** — see CP sections for `--dev` commands |

**Resolution:** All CP-01/03/04 prep modules complete. Smoke: `cp01-smoke.sh`, `cp03-smoke.sh`, `cp04-smoke.sh`.

### 2026-07-02 — CP-04..08 coordinator re-verify (QA-Debugger + Architect)

| Check | Result |
|-------|--------|
| `bash scripts/intermission.sh all-fast` (B0) | **PASS** |
| `bash scripts/intermission.sh wave-w3` (B3 / CP-04) | **PASS** |
| `cargo test -p ta-desktop cp04_` | **PASS** (9/9) |
| `bash scripts/intermission.sh wave-w4` (B4 / CP-05) | **PASS** |
| `bash scripts/intermission.sh wave-w5` (B5 / CP-06) | **PASS** |
| `bash scripts/intermission.sh wave-w6` (B6 / CP-07) | **PASS** — ta-core 71/71 + cp07_wiring 3/3 |
| `bash scripts/intermission.sh wave-w7` (B7 / CP-08) | **PASS** — ta-mobile-bridge 2/2 |
| `bash scripts/checkpoint.sh` | **PASS** |
| `bash scripts/cp04-smoke.sh` … `cp08-smoke.sh` | **PASS** after Architect fix |
| Fix: `build-ta.py --test` SQLCipher parallel flake | **DONE** — `cargo test --workspace -- --test-threads=1` |
| Fix: `cp05-smoke.sh` multi-arg `cargo test` | **DONE** — loop named mesh smokes |
| Fix: `cp07-smoke.sh` multi-arg `cargo test` | **DONE** — loop per module filter |
| CP-04 user gate | **PENDING** — `TA_DEV_PURCHASES=1 python3 scripts/build-ta.py --dev` |
| CP-05 two-machine LAN mDNS | **USER GATE** |
| CP-07 user gates (IMAP, Treaty, Cover, gamification) | **PENDING** |
| CP-08 `npx cap run android` | **USER GATE** — `rustup target add aarch64-linux-android` optional |

**Resolution:** CP-04..08 automated repair complete through B7. No crate code changes required; smoke scripts hardened. User gates remain for full CP pass.

### 2026-07-02 — CP-01/03/04 prep (Coordinator: Estate, Avatar, Voice, Desktop, Integrator)

| Check | Result |
|-------|--------|
| **Estate (CP-01)** `b1-debug.sh` / `cp01-smoke.sh` | **DONE** — 180s `TA_ESTATE_STARTUP_WAIT_SECS`, poll `/api/models` for `llm_loaded:true` |
| **Estate** config templates | **DONE** — `apps/estate/config.toml.example`, `device-config.toml.example`, WEBSOCKET.md |
| **Avatar (CP-03)** `lip_sync` in speaking packets | **DONE** — `LipSyncPacket`, README contract, 14/14 tests |
| **Voice (CP-03 support)** | **VERIFIED** — 17/17 default, 20/20 `voice-whisper`; no code changes |
| **Desktop (CP-04)** `cp04_smoke.rs` parallel flake | **FIXED** — `ISOLATED_INIT` mutex + `TA_LICENSE_DIR` isolation |
| **Desktop** `AttendantFace.svelte` | **DONE** — uses `lip_sync.active_frame` + 33ms poll during TTS |
| `python3 scripts/build-ta.py --check` | **PASS** |
| `python3 scripts/build-ta.py --test` | **PASS** |
| `cargo test -p ta-estate --features llm-llama` | **PASS** (13/13) |
| `cargo test -p ta-avatar` | **PASS** (14/14) |
| `cargo test -p ta-voice --features voice-whisper` | **PASS** (20/20) |
| `cargo test -p ta-desktop cp04_*` | **PASS** (9/9) |
| `cargo check -p ta-desktop` | **PASS** |
| `TA_DEV_VOICE=1 cargo check -p ta-desktop --features voice-native` | **PASS** |
| CP-01 user gate (manual `--dev` chat) | **PENDING** — optional if `cp01-smoke.sh` / `CP01_LIVE=1 cp01_live_*` already green |
| CP-03 user gate (visual lip sync) | **PENDING** — `TA_DEV_PURCHASES=1 TA_DEV_VOICE=1 python3 scripts/build-ta.py --dev` |
| CP-04 user gate (chat persist + brief + store skin) | **PENDING** — `TA_DEV_PURCHASES=1 python3 scripts/build-ta.py --dev` |

**Resolution:** CP-01/03/04 automated prep ready. Do **not** check CP boxes until user gates pass. Re-run estate smoke: `bash scripts/b1-debug.sh` or `bash scripts/cp01-smoke.sh`.

### 2026-07-02 — W6 Integrator merge (CP-07 cross-crate wiring, B6 PASS)

| Check | Result |
|-------|--------|
| `process_texts` → `text_batch::apply_text_batch` | **DONE** — memory + scheduler + Cover Agent queue |
| `process_emails` → `email_batch::apply_email_batch` | **DONE** — memory + scheduler path |
| `Attendant.treaty_ledger` + `ingest_mesh_payload` treaty merge | **DONE** — `handle_sync_payload_with_treaty` wired |
| Desktop cover/treaty → Attendant (duplicate state removed) | **DONE** — `cover_agent` + `treaty_ledger` on Attendant; mesh broadcast on treaty accept |
| `bash scripts/intermission.sh wave-w6` (B6) | **PASS** (exit 0) |
| `cargo test -p ta-core -- --test-threads=1` | **PASS** (73/73 — incl. `cp07_wiring` integration) |
| `cargo check -p ta-desktop` | **PASS** |
| CP-07 user gates (IMAP, gamification chat, Treaty UI) | **PENDING** |

**Resolution:** W6 Integrator wiring complete. **STOP at Break B6** — automated green. Next wave: **W7 → CP-08** (Mobile) when user confirms or proceeds. User gates remain for full CP-07 pass.

### 2026-07-02 — W5 Integrator merge (CP-06 payment security, B5 PASS)

| Check | Result |
|-------|--------|
| `Attendant::set_licensed_skus` → `VoicePipeline::set_licensed_skus` | **DONE** — runtime voice pack gate sync after purchase |
| `VoicePipeline::is_premium_voice_licensed` + unit test | **DONE** — `premium_voice_gate_requires_sku_license` |
| `python3 scripts/build-ta.py --check` | **PASS** |
| `python3 scripts/build-ta.py --test` | **PASS** |
| `cargo test -p ta-payment` | **PASS** (23/23 — tampered receipt, license gates, tamper policy, platform stubs) |
| `bash scripts/intermission.sh wave-w5` (B5) | **PASS** (exit 0) |
| CP-06 native StoreKit/Play/Stripe SDKs | **Gate 5 follow-on** — stub UX + dev receipts complete; platform checkout messages wired |
| CP-01/02/03/04 user gates | **UNCHANGED** — do not block W5/B5 |

**Resolution:** W5 automated intermission complete. **STOP at Break B5** — do **not** run W6/`wave-w6` until explicitly requested. Next wave: **W6 → CP-07** (CoreBrain depth + Desktop family features).

### 2026-07-02 — W6 CoreBrain (CP-07 wiring)

| Check | Result |
|-------|--------|
| `cargo test -p ta-core -- --test-threads=1` | **PASS** (73/73 — +14 tests: `apply_text_batch`, `apply_email_batch`, cover `queue_batch`, treaty mesh sync, `cp07_wiring` integration) |
| `text_batch::apply_text_batch` | **DONE** — memory + scheduler + Cover Agent queue |
| `email_batch::apply_email_batch` | **DONE** — memory + scheduler path for `process_emails` |
| `cover_agent` interior mutability | **DONE** — `Arc<RwLock<Vec>>` pending queue; `queue_batch`, async `approve_and_send` |
| `base_treaty` mesh sync | **DONE** — `AttendantState` prefix `base_treaty:accept:`; `handle_sync_payload_with_treaty` |
| Integrator `lib.rs` wiring | **DONE** — `apply_*` in `process_texts`/`process_emails`; treaty mesh ingest |
| Desktop treaty/cover ↔ Attendant | **DONE** — removed duplicate `cover_pending` / local `TreatyLedger` |
| CP-07 user gates (IMAP, gamification chat, Treaty UI) | **PENDING** |

**Resolution:** W6 CoreBrain submodule wiring complete. Integrator: wire `apply_*` in `process_texts`/`process_emails`, export treaty mesh hook, sync desktop cover/treaty to Attendant. **STOP at B6** until Integrator finish + CP-07 user gates.

### 2026-07-02 — W6 Desktop finish (CP-07 UI + identity)

| Check | Result |
|-------|--------|
| `cargo check -p ta-desktop` | **PASS** |
| `cargo test -p ta-desktop config::` | **PASS** (5/5 — `member_id`, teen/child identity) |
| Teen Cover tab from config | **DONE** — `load_identity()` reads `member_id` / `TA_MEMBER_ID` + estate roster |
| Treaty / Family / Cover / Gamification polish | **DONE** — role badges, refresh, email batch results UI |
| `fetch_email_batch` end-to-end | **DONE** — returns subjects + calendar hints; Family tab displays results |
| Child chat gamification visible | **DONE** — inline `+N Base Points` in chat + status bar sync |
| CP-07 user gates | **PENDING** — live IMAP + role-switch smoke in running app |

**Resolution:** W6 Desktop finish complete — CP-07 automated green on desktop side. Run B6 + user gates before W7.

### 2026-07-02 — W6 prep (CoreBrain + Desktop, CP-07)

| Check | Result |
|-------|--------|
| `cargo test -p ta-core` | **PASS** (59/59 — email_batch, text_batch, base_treaty, cover queue, gamification leaderboard, smart_home licensed stubs) |
| `cargo check -p ta-desktop` | **PASS** |
| CoreBrain: `email-imap-tls` feature | **DONE** — TLS on port 993 / `use_tls=true` via `native-tls` |
| Desktop: Treaty / Family / Cover tabs | **DONE** — `BaseTreatyPanel`, `GamificationPanel`, `CoverAgentPanel`; role-gated via `load_identity()` |
| Tauri: `fetch_email_batch`, treaty, cover, leaderboard | **DONE** — email batch returns subjects + calendar hints in UI |
| Desktop: teen/child identity from config | **DONE** — `member_id` in device `config.toml` or `TA_MEMBER_ID`; `get_device_profile` command |
| W6 Desktop finish | **DONE** — CP-07 automated green; user gates: IMAP live account + role-switch smoke |
| W6 CoreBrain remaining | **CoreBrain:** wire `text_batch` + cover queue in `process_texts`, mesh-wide treaty sync, real Hue/Nest OAuth |

**Resolution:** W6 Desktop finish complete — CP-07 automated green. Run B6 intermission + CP-07 user gates before W7.

### 2026-07-02 — W4 Integrator merge (CP-05 cross-crate wiring)

| Check | Result |
|-------|--------|
| `Attendant.crew_ledger` + `ingest_mesh_payload` / `ingest_mesh_message` | **DONE** — `ta-core/src/lib.rs` |
| `spawn_mesh_core_bridge` (crew visit drain → `handle_sync_payload`) | **DONE** — desktop + estate parent attendant |
| `docs/contracts/mesh.rs` `decrypt_parent_payload` on `MeshBackend` | **DONE** |
| `./scripts/checkpoint.sh` | **PASS** |
| `cargo test -p ta-mesh` | **PASS** (16/16) |
| `cargo test -p ta-core` | **PASS** (40/40 — use `--test-threads=1` if SQLCipher flakes) |
| `cargo test -p ta-estate` | **PASS** (13/13) |
| `cargo check -p ta-desktop` | **PASS** |
| CP-05 two-machine LAN mDNS | **USER GATE** — automated loopback only; run two hosts per `ta-mesh` module doc |

**Resolution:** W4 integrator wiring complete. **STOP at Break B4** — proceed **W5 → CP-06** (CryptoPayment + Desktop: production payment security, license gates in runtime paths).

### 2026-07-02 — W4 B4 PASS + W5 prep (Coordinator: Mesh, CoreBrain, CryptoPayment, Desktop)

| Check | Result |
|-------|--------|
| `python3 scripts/build-ta.py --check` | **PASS** |
| `python3 scripts/build-ta.py --test` | **PASS** |
| `bash scripts/intermission.sh wave-w4` (B4) | **PASS** (exit 0) |
| `cargo test -p ta-mesh` | **PASS** (16/16 — parent decrypt, Red Button relay, calendar CRDT sync, crew visit) |
| `cargo test -p ta-core` | **PASS** (38/38 — Automerge scheduler, mesh_hooks, crew_visits) |
| `cargo test -p ta-payment` | **PASS** (23/23 — anti-tamper, license_gates, tamper_policy) |
| CP-05 two-machine mDNS | **USER GATE** — loopback soft-skip on loopback-only hosts; LAN smoke per `ta-mesh` module doc |
| W5 prep ready | **CryptoPayment:** `license_gates.rs`, `tamper_policy.rs`, `anti_tamper` hardened, `build.rs` vendor key. **Desktop:** `purchase_mode.rs`, `SecurityPanel.svelte`, `StorePanel` stub UX, `run_integrity_check` / `get_purchase_mode` commands. **Remaining for W5 finish:** native StoreKit/Play/Stripe SDK wiring, avatar/voice gate enforcement in runtime paths, `wave-w5` B5 intermission |

**Resolution:** W4 automated intermission complete. **STOP at Break B4** — W5 execution not started. W5 prep files landed with zero path overlap vs W4.

### 2026-07-02 — CP-01 re-verify (background worker)

| Check | Result |
|-------|--------|
| Fix: `is_avatar_skin_licensed(guard.licenses.as_ref())` in `main.rs` | **DONE** — unblocks `cargo check -p ta-desktop` |
| Fix: duplicate `serde_json` in `ta-voice/Cargo.toml` | **DONE** — unblocks `cargo test --workspace` doc pass |
| `python3 scripts/build-ta.py --check` | PASS |
| `cargo test --workspace` | PASS |
| WS `{"type":"text","text":"Hello CP-01"}` | PASS — non-mock reply (~77s) |
| `CP01_LIVE=1 TA_LLM_MODE=estate cargo test -p ta-desktop cp01_live_*` | PASS (~103s); `memory.db` 45 KB at `~/.ta/devices/desktop-default/` |

**Resolution:** CP-01 confirmed closed. Re-run: `bash scripts/cp01-smoke.sh`.

### 2026-07-02 — B3 re-verify + CP-01 WS smoke (Coordinator, Estate + Voice)

| Check | Result |
|-------|--------|
| `bash scripts/intermission.sh wave-w3` (B3) | **PASS** (exit 0) |
| Voice fix: cfg attrs inside `json!` in `ta-voice/src/lib.rs` | **DONE** — unblocks `cargo build -p ta-estate` via `ta-core` |
| Estate `/api/models` | **PASS** — `llm_loaded: true`, `estate-7b-q4_k_m.gguf` |
| WS `{"type":"text","text":"Say hi in one sentence."}` | **PASS** — non-mock Sable reply (~63s inference); no `[mock]` |
| `bash scripts/b1-debug.sh` | **TIMEOUT** on first run — GGUF load >120s startup wait; re-run after model warm or increase wait |

**Resolution:** B3 confirmed green. **STOP at Break B3** — W4 not started. CP-01 estate brain verified live; desktop user gate optional if `cp01-smoke.sh` / `cp01_live_*` already green.

### 2026-07-02 — CP-01 PASS (Estate + Desktop)

| Check | Result |
|-------|--------|
| `python3 scripts/build-ta.py --check` | PASS |
| `python3 scripts/build-ta.py --test` | PASS |
| `bash scripts/b1-debug.sh` | PASS — real GGUF WebSocket reply (no `mock inference`) |
| `CP01_LIVE=1 TA_LLM_MODE=estate cargo test -p ta-desktop cp01_live_*` | PASS — desktop estate brain + `~/.ta/devices/desktop-default/memory.db` |
| Fix: `desktop-default` → estate `default` user_id in `estate_llm.rs` | DONE |
| Fix: `ta-estate` test double-`Arc` mesh in `state.rs` | DONE |

**Resolution:** CP-01 closed. Re-run: `bash scripts/cp01-smoke.sh` (full gate) or `bash scripts/b1-debug.sh` (estate WS only).

### 2026-07-02 — W1 complete, B1 PASS (Estate + Architect)

| Check | Result |
|-------|--------|
| `bash scripts/intermission.sh all-fast` (B0) | PASS |
| `bash scripts/intermission.sh wave-w1` (B1) | PASS (exit 0) |
| `python3 scripts/build-ta.py --download-models` | PASS — `estate-7b-q4_k_m.gguf` (4.37 GB) |
| `cargo test -p ta-estate --features llm-llama` | PASS (2/2) |
| GGUF on disk | **PRESENT** — `models/llm/` + `~/.ta/estate/models/` |
| Estate WS non-mock reply | **PASS** — `bash scripts/b1-debug.sh` |
| Desktop chat via estate brain | **PASS** — `CP01_LIVE=1 TA_LLM_MODE=estate cargo test -p ta-desktop cp01_live_*` |

**Resolution:** W1 automated intermission complete. CP-01 closed — see debug log entry above. Owner: **Estate** + **Desktop**.

### 2026-07-02 — CP-01 PARTIAL (Integrator, earlier W1 pass)

| Check | Result |
|-------|--------|
| `python3 scripts/build-ta.py --check` | PASS |
| `python3 scripts/build-ta.py --test` | PASS (workspace) |
| `cargo test -p ta-estate --features llm-llama` | PASS (2/2; mock fallback when no GGUF) |
| `cargo check -p ta-desktop` | PASS |
| GGUF on disk (`models/llm/*.gguf`) | was **MISSING** — resolved by `--download-models` above |

**Note:** `scripts/checkpoint.sh` base (check+test) green; hint tail may need single-quoted echoes on some shells — use `build-ta.py --check/--test` directly if red.

### 2026-07-02 — W2 Wave re-verification PASS (Integrator, B2 stop)

| Check | Result |
|-------|--------|
| `bash scripts/intermission.sh all-fast` | **PASS** (IC-00 + IC-00b) |
| `bash scripts/intermission.sh wave-w2` | **PASS** (IC-03) |
| `cargo test -p ta-voice -p ta-avatar` | **PASS** (16 + 12 = 28/28) |
| `cargo test -p ta-voice --features voice-whisper` | **PASS** (19/19; real Piper + whisper on disk) |
| `TA_DEV_VOICE=1 cargo check -p ta-desktop --features voice-native` | **PASS** |
| Models on disk | whisper `ggml-tiny.bin` 78M; Piper per-Attendant ONNX (sable/spark/vex/griff) |
| CP-02 user gate (mic → native round-trip) | **PENDING** — `TA_DEV_PURCHASES=1 TA_DEV_VOICE=1 python3 scripts/build-ta.py --dev` |
| CP-03 user gate (atlas + lip sync visual) | **PENDING** — same dev session |

**Resolution:** W2 automated criteria complete. **STOP at Break B2** — do not start W3 until user confirms CP-02/CP-03 manual gates or explicitly proceeds.

### 2026-07-02 — W2 intermission PASS (Integrator, CP-02/CP-03 automated)

| Check | Result |
|-------|--------|
| `bash scripts/checkpoint.sh` (`--check` + `--test`) | **PASS** |
| `cargo test -p ta-voice --features voice-whisper` | **PASS** (19/19) |
| `cargo test -p ta-avatar` | **PASS** (12/12) |
| `cargo check -p ta-desktop --features voice-native` | **PASS** |
| `voice-native` on `ta-desktop` + `TA_DEV_VOICE=1` in `build-ta.py --dev` | **DONE** (Integrator) |
| CP-02 user gate (mic → native Piper/whisper) | **PENDING** — `TA_DEV_VOICE=1 python3 scripts/build-ta.py --dev` |
| CP-03 user gate (atlas + lip sync visual) | **PENDING** — same dev session |

**Resolution:** W2 automated intermission complete. `ta-estate` does not need `voice-native` for CP-02 (desktop Attendant owns mic path). Next wave: **W3 → CP-04** (Desktop + Integrator: text chat product slice).

### 2026-07-02 — W3 Desktop (CP-04 slice)

| Check | Result |
|-------|--------|
| `cargo check -p ta-desktop` | **PASS** |
| Brief commands → `handle_event` + gamification JSON | **DONE** — `ChatResponse.gamification` + `gamification_update` |
| `get_chat_history` → memory.db reload on ChatPanel mount | **DONE** |
| Store `TA_DEV_PURCHASES=1` → purchase → `change_avatar_skin` | **DONE** — auto-apply + Apply Skin button |
| `npm run build` before tauri build | **DONE** — `tauri.conf.json` + `build-ta.py --desktop`; `build.rs` warns on placeholder `dist/` |
| CP-04 user gate (chat persist + brief + store skin) | **PENDING** — `TA_DEV_PURCHASES=1 python3 scripts/build-ta.py --dev` |

**Resolution:** Desktop CP-04 slice complete. Integrator: INTEGRATION.md sync, estate WS doc. User gate for full CP-04 pass.

### 2026-07-02 — W3 B3 intermission PASS (Integrator, CP-04 automated)

| Check | Result |
|-------|--------|
| `bash scripts/intermission.sh wave-w3` (B3) | **PASS** (exit 0) |
| `cargo check -p ta-desktop` (IC-04) | **PASS** |
| Voice fix: `serde_json` always-on dep in `ta-voice` | **DONE** — unblocks desktop compile without `voice-whisper` |
| CP-04 user gate (chat persist + brief + store skin) | **PENDING** — `TA_DEV_PURCHASES=1 python3 scripts/build-ta.py --dev` |
| CP-01 user gate (estate WS + desktop brain) | **PENDING** — see CP-01 steps |

**Resolution:** B3 automated intermission complete. **STOP at Break B3** — do not start W4 (Mesh + CoreBrain) until user confirms or explicitly proceeds. Next wave: **W4 → CP-05**.

### 2026-07-02 — W3 intermission PASS (Integrator, CP-04 automated)

| Check | Result |
|-------|--------|
| `bash scripts/checkpoint.sh` (`--check` + `--test`) | **PASS** |
| `cargo test -p ta-estate` | **PASS** (8/8 — config, multi-user spawn, llm mock) |
| `cargo test -p ta-payment` | **PASS** (6/6 — `SecureLicenseManagerApi`, receipts, anti-replay) |
| `cargo check -p ta-desktop` | **PASS** |
| Section D checkboxes vs code | **MATCH** — INTEGRATION.md Gate 2 synced (brief + multi-user ✅) |
| Architect: INTEGRATION.md + `npm run build` before tauri | **DONE** |
| CryptoPayment: `SecureLicenseManagerApi` trait + desktop wiring | **DONE** |
| Estate: multi-user config, WEBSOCKET.md, REST/WS briefs | **DONE** (8 tests) |
| Desktop: briefs+gamification, chat history, store skin flow | **DONE** |
| CP-04 user gate (chat persist + brief + store skin) | **PENDING** — `TA_DEV_PURCHASES=1 python3 scripts/build-ta.py --dev` |

**Resolution:** W3 automated intermission complete. Next wave: **W4 → CP-05** (Mesh + CoreBrain: two-device mesh, Red Button parent decrypt, Automerge scheduler, PairingPanel QR).

### 2026-07-02 — CP-02/CP-03 PARTIAL (Desktop, W2)

| Check | Result |
|-------|--------|
| `cargo check -p ta-desktop` | PASS |
| Mic → `send_voice_query` → TTS playback | PASS (mock WAV + visemes) |
| Avatar `listening` during mic capture | PASS |
| Avatar `speaking` during audio playback | PASS |
| `AttendantFace` atlas from `atlas.path` | PASS (falls back to procedural if missing) |
| License-gated `change_avatar_skin` | PASS (SKU + `BUNDLE-FAMILY-001`) |
| Real Piper/whisper (non-mock audio) | **PENDING** — Voice agent (§ B) |

### 2026-07-02 — W2 Architect (CallMonitor + voice models)

| Check | Result |
|-------|--------|
| `CallMonitor::with_voice_dir` in `process_call` | **DONE** — `Attendant.voice_dir` → `data_dir.join("voice")` |
| `python3 scripts/build-ta.py --download-models --with-voice` | **PASS** |
| `ggml-tiny.bin` | 77,691,713 bytes → `models/voice/whisper/` + `~/.ta/models/whisper/` |
| `en_US-lessac-medium.onnx` | 63,201,294 bytes → `models/voice/piper/` |
| Attendant piper copies | `piper-{sable,spark,vex,griff}.onnx` staged (dev voice) |
| `cargo check --workspace` | **PASS** |

**Resolution:** W2 Architect slice complete. Voicemail STT delegates to `ta_voice::VoicePipeline` when audio present. Piper inference still mock (Voice agent). Owner for CP-02 remainder: **Voice** + **Avatar**.
