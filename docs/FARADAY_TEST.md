# Faraday cage test procedure (Section J / Wave C6)

Verify T.A. core flows work **without WAN** — local mesh, Estate LLM, voice, and Jeeves modules must not require cloud APIs.

## Prerequisites

- Estate hub running on LAN (`cargo run -p ta-estate --features llm-llama`)
- Desktop child on same LAN with `llm_mode = "estate"` or local mock
- Optional: Jeeves Silo licensed + Base Station SKU for air-gapped workspace smoke

## Procedure

1. **Disconnect WAN** on the test machine(s) — unplug uplink or enable airplane mode on Wi‑Fi while keeping LAN.
2. **Estate hub:** confirm WebSocket responds:
   ```bash
   curl -s http://127.0.0.1:8473/api/health
   # Estate also supports: cargo run -p ta-estate -- --faraday-test
   ```
3. **Desktop:** `TA_DEV_PURCHASES=1 TA_DEV_VOICE=1 python3 scripts/build-ta.py --dev`
   - Send chat message → reply without cloud error strings
   - Optional mic round-trip (CP-02 user gate)
4. **Mesh (CP-05 user gate):** two LAN hosts — `peer_count >= 1` on estate `/api/mesh/peers`
5. **Mobile (offline):** Red Button + text query via mock/JNI bridge — no network fetch in app logs
6. **Jeeves Silo:** voice trigger "Jeeves, open the silo" → local secure workspace message (requires licenses)

## Pass

- No outbound HTTPS required for steps 2–6
- `bash scripts/intermission.sh all-fast` green before test (automated prep)
- Document any step that still requires WAN as a Gate 5 deferral in `docs/contracts/INTEGRATION.md`

## Fail / defer

| Symptom | Owner | Notes |
|---------|-------|-------|
| Store purchase needs Stripe | CryptoPayment | Expected — use `TA_DEV_PURCHASES=1` |
| Hue/Nest live control | CoreBrain | OAuth stubs only until user config |
| Android JNI 3B | Mobile | See [MOBILE_3B.md](MOBILE_3B.md) |
