# Debug Checklist — Fast Triage & Intermission Breaks

Companion to [ROADMAP.md](../ROADMAP.md): **how to verify and debug in under 5 minutes per break**. Use checkboxes during multitask builds; run commands via `scripts/intermission.sh` for non-interactive CI-style breaks.

**ROADMAP** = product roadmap and deep smoke (CP-01…CP-08). **This file** = crate-area smoke + mandatory STOP rules between parallel agent waves.

---

## Break B0 — Pre-flight (always run first)

**STOP:** Do not launch parallel agents until B0 passes.

### Environment

```bash
export TMPDIR=/home/ko/Projects/T.A./ta-the-attendant/.tmp
export CARGO_TARGET_DIR=$TMPDIR/cargo-target   # or: $REPO/target if disk allows
mkdir -p "$TMPDIR" "$CARGO_TARGET_DIR"
```

- [ ] `TMPDIR` and `CARGO_TARGET_DIR` set; directories exist



### IC-00 — Workspace compile

```bash
bash scripts/intermission.sh ic-00
# or: cargo check --workspace
```

- [ ] **IC-00** passes (exit 0)



### IC-00b — Build script gate

```bash
bash scripts/intermission.sh ic-00b
# or: python3 scripts/build-ta.py --check && python3 scripts/build-ta.py --test
```

- [ ] **IC-00b** passes (exit 0)

**Quick pre-flight:** `bash scripts/intermission.sh all-fast` runs IC-00 + IC-00b.

---



## Intermission checks (IC-00 … IC-06)


| ID         | Command                                            | Pass          | Owner if red              |
| ---------- | -------------------------------------------------- | ------------- | ------------------------- |
| **IC-00**  | `cargo check --workspace`                          | exit 0        | Architect                 |
| **IC-00b** | `build-ta.py --check` + `--test`                   | exit 0        | Architect                 |
| **IC-01**  | `cargo test -p ta-core -p ta-payment -p ta-crypto` | exit 0        | CoreBrain / CryptoPayment |
| **IC-02**  | `cargo test -p ta-mesh`                            | exit 0        | Mesh                      |
| **IC-03**  | `cargo test -p ta-voice -p ta-avatar`              | exit 0        | Voice / Avatar            |
| **IC-04**  | `cargo check -p ta-desktop`                        | exit 0        | Desktop                   |
| **IC-05**  | `cargo check -p ta-estate`                         | exit 0        | Estate                    |
| **IC-06**  | `cargo test --workspace`                           | exit 0 (slow) | Integrator                |


- [ ] IC-01 core / payment / crypto green
- [ ] IC-02 mesh green
- [x] IC-03 voice / avatar green
- [ ] IC-04 desktop compiles
- [ ] IC-05 estate compiles
- [ ] IC-06 full workspace tests (optional before release; skip if disk tight)

---



## Intermission matrix — Breaks B1–B8

Map each multitask wave ([ROADMAP § Suggested multitask waves](../ROADMAP.md#suggested-multitask-waves-after-gate-01-already-done)) to a required intermission.


| Break  | After wave                 | Run                                    | Pass       | Owner if red       |
| ------ | -------------------------- | -------------------------------------- | ---------- | ------------------ |
| **B1** | W1 (Estate, models)        | `bash scripts/intermission.sh wave-w1` | exit 0     | Estate / Architect |
| **B2** | W2 (Voice, Avatar)         | `wave-w2`                              | exit 0     | Voice / Avatar     |
| **B3** | W3 (Desktop)               | `wave-w3`                              | exit 0     | Desktop            |
| **B4** | W4 (Mesh, CoreBrain)       | `wave-w4`                              | exit 0     | Mesh / CoreBrain   |
| **B5** | W5 (Crypto, Desktop store) | `wave-w5`                              | exit 0     | CryptoPayment      |
| **B6** | W6 (CoreBrain depth)       | `wave-w6`                              | exit 0     | CoreBrain          |
| **B7** | W7 (Mobile)                | `wave-w7`                              | partial OK | Mobile             |
| **B8** | W8 (Jeeves)                | `wave-w8`                              | exit 0     | Jeeves / Desktop   |




### Checkboxes (hard stops)

- [x] **B1** — after Estate/model work. **STOP:** do not proceed to W2 until checked.
- [x] **B2** — after Voice/Avatar work. **STOP:** do not proceed to W3 until checked.
- [x] **B3** — after Desktop/Tauri changes. **STOP:** do not proceed to W4 until checked.
- [x] **B4** — after Mesh/CoreBrain work. **STOP:** do not proceed to W5 until checked.
- [x] **B5** — after Crypto/Desktop store work. **STOP:** do not proceed to W6 until checked.
- [x] **B6** — after CoreBrain depth work. **STOP:** do not proceed to W7 until checked.
- [x] **B7** — after Mobile work (IC-04 or mobile doc smoke). **STOP:** do not proceed to W8 until checked.
- [ ] **B8** — after any `modules/jeeves-`* or module wiring change. **STOP:** do not merge Jeeves work until IC-J0 passes.

**B-merge (optional):** full `ic-06` / `cargo test --workspace` before release — slow; skip if disk tight.

---



## Jeeves debug track (Break B8 detail)



### IC-J0 — Headless voice routing

```bash
bash scripts/intermission.sh ic-j0
# cargo test -p ta-core --test jeeves_integration_debug
```

- [ ] **IC-J0** passes — mock Focus module returns `MOCK_FOCUS_ACTIVATED` for voice trigger

Test file: [crates/ta-core/tests/jeeves_integration_debug.rs](../crates/ta-core/tests/jeeves_integration_debug.rs)

### IC-J1 — All Jeeves crates compile

```bash
bash scripts/intermission.sh ic-j1
```

- [ ] **IC-J1** passes — `cargo check` green for all six `ta-jeeves-`* crates



### IC-J2 — Per-crate tests (optional)

```bash
bash scripts/intermission.sh ic-j2   # warns; may flake under parallel load
```

- [ ] **IC-J2** (optional) — per-crate `cargo test -p ta-jeeves-`*; see [INTEGRATION.md](contracts/INTEGRATION.md) for parallel flake notes



### IC-J3 — Manual desktop smoke

- [ ] Open Desktop → Jeeves tab shows licensed modules with catalog fields
- [ ] `TA_DEV_PURCHASES=1` dev purchase unlocks a module SKU
- [ ] Activate module → `activate_module` registers hooks
- [ ] Voice/text: **"Jeeves, focus mode"** → module-specific reply (not generic Sable mock)



### Failure symptom table


| Symptom                                 | Likely cause             | Where to look                                                                         |
| --------------------------------------- | ------------------------ | ------------------------------------------------------------------------------------- |
| Mock Sable reply instead of module text | Module not registered    | [jeeves_loader.rs](../apps/desktop/src-tauri/src/jeeves_loader.rs), `activate_module` |
| "Not licensed" / module greyed out      | SKU not in license store | [ta-payment](../crates/ta-payment) dev purchase path (`TA_DEV_PURCHASES=1`)           |
| Missing name/description/icon in UI     | Catalog not built        | `build_module_catalog` in [main.rs](../apps/desktop/src-tauri/src/main.rs)            |
| IC-J0 red, desktop green                | Routing logic in ta-core | [jeeves_integration_debug.rs](../crates/ta-core/tests/jeeves_integration_debug.rs)    |


---



## Deep checkpoints (ROADMAP only)

Long product smoke — do not duplicate here. Check off in [ROADMAP.md](../ROADMAP.md) after manual verification.

- [ ] [CP-01 — Real brain smoke](../ROADMAP.md#cp-01--real-brain-smoke) (Estate + Desktop LLM)
- [ ] [CP-02 — Voice round-trip](../ROADMAP.md#cp-02--voice-round-trip)
- [ ] [CP-03 — Avatar visual](../ROADMAP.md#cp-03--avatar-visual)
- [ ] [CP-04 — Text chat product](../ROADMAP.md#cp-04--text-chat-product) (automated B3 + cp04-smoke green; user gate pending)
- [ ] [CP-05 — Two-device mesh](../ROADMAP.md#cp-05--two-device-mesh) (automated green; two-machine LAN user gate)
- [x] [CP-06 — Payment security](../ROADMAP.md#cp-06--payment-security)
- [ ] [CP-07 — Family features](../ROADMAP.md#cp-07--family-features) (automated B6 + cp07-smoke green; user gates pending)
- [ ] [CP-08 — Mobile smoke](../ROADMAP.md#cp-08--mobile-smoke) (automated B7 + cp08-smoke green; `npx cap run android` user gate)
- [ ] [CP-Jeeves](../ROADMAP.md#cp-jeeves)

Wrapper: `scripts/checkpoint.sh` runs build-ta gates. Full automated prep: `bash scripts/cp-all-prep.sh` (CP-01…08). Per-CP: `scripts/cp01-prep.sh` … `scripts/cp08-smoke.sh`.

---



## Cursor debug sessions (NDJSON)

Session log path: `.cursor/debug-b38a7b.log` (session `b38a7b`).

**Full automated sweep:**

```bash
export TMPDIR=/home/ko/Projects/T.A./ta-the-attendant/.tmp
export CARGO_TARGET_DIR=/home/ko/Projects/T.A./ta-the-attendant/target
bash scripts/debug-run.sh
# Optional: estate GGUF + WebSocket smoke (~10 min)
RUN_B1_SMOKE=1 bash scripts/debug-run.sh
```

For agent-led Jeeves sessions, [crates/ta-core/src/debug_log.rs](../crates/ta-core/src/debug_log.rs) appends NDJSON to `~/.cursor/debug-logs/debug-4e7b16.log`.

The [jeeves_integration_debug](../crates/ta-core/tests/jeeves_integration_debug.rs) test exercises the same voice-routing path headlessly (no Tauri) and is the fastest signal for Jeeves wiring regressions — prefer **IC-J0** over full desktop smoke during iteration.

---



## Debug log

Append-only triage notes (mirror [ROADMAP Debug log](../ROADMAP.md#debug-log)).


| Date | Break | Command | Owner | Resolution |
| ---- | ----- | ------- | ----- | ---------- |
| 2026-07-02 | B0–B4 (post-fix) | `bash scripts/debug-run.sh` (eee88d) | CoreBrain + Desktop | **PASS** — fixed W6 compile: `email_parser` trait bound parens, `EmailBatchResult`/`TextBatchResult` Eq derives, `FamilyRole::Guest` match, `data_dir.clone()` in desktop `init_state` |
| 2026-07-02 | B0–B4 | `bash scripts/debug-run.sh` (session eee88d) | Integrator | **PASS** — role-wave sweep green; prior red was CoreBrain `scheduler.rs` Automerge WIP (missing dep / E0502/E0599) blocking B0 |
| 2026-07-02 | B3–B7 | `bash scripts/intermission.sh wave-w3` … `wave-w7` + `build-ta.py --test` | QA-Debugger + Architect | **PASS** — all intermissions green; `build-ta.py --test` hardened with `--test-threads=1` for SQLCipher flake |


