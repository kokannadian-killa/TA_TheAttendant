# Estate WebSocket Protocol

Thin-client contract for desktop and mobile apps connecting to the T.A. Estate hub (`ta-estate` on port **8473** by default).

All messages are JSON text frames over `ws://<estate-host>:8473/ws`. One request → one response per connection message (request/response, not streaming).

## Family configuration

Attendants are spawned from `~/.ta/estate/config.toml`:

```toml
[[family.members]]
id = "sable"
name = "Commander"
attendant = "Sable"
role = "parent"

[[family.members]]
id = "spark"
name = "Sprout"
attendant = "Spark"
role = "child"

[[family.members]]
id = "vex"
name = "Raven"
attendant = "Vex"
role = "teen"

[[family.members]]
id = "griff"
name = "Chief"
attendant = "Griff"
role = "parent"
```

If the file is missing or `[family.members]` is empty, the hub spawns the default Sable / Spark / Vex / Griff roster above.

`user_id` in every request selects which family member's Attendant handles the message. The legacy alias `"default"` maps to the first configured member.

List configured members via REST: `GET /api/attendants`.

## Client → Estate (requests)

### Text chat

```json
{
  "type": "text",
  "user_id": "sable",
  "text": "What's on the calendar today?"
}
```

Shorthand (type optional when `text` is present):

```json
{
  "user_id": "spark",
  "text": "Help me with homework"
}
```

### Morning brief

```json
{
  "type": "morning_brief",
  "user_id": "sable"
}
```

### Evening debrief

```json
{
  "type": "evening_debrief",
  "user_id": "spark"
}
```

Alias accepted: `"evening_brief"`.

## Estate → Client (responses)

### Full response (chat, briefs with TTS)

```json
{
  "type": "full",
  "text": "Good morning, Commander. You have two events today…",
  "audio_b64": "…",
  "viseme_count": 42,
  "emotion": "Neutral",
  "gamification_update": null
}
```

Evening debrief may include a gamification payload:

```json
{
  "type": "full",
  "text": "…",
  "audio_b64": "…",
  "viseme_count": 38,
  "emotion": "Sleepy",
  "gamification_update": { "points_earned": 10, "celebration_line": "…" }
}
```

### Brief (short acknowledgement)

```json
{
  "type": "brief",
  "text": "Executed: lights → off"
}
```

### Urgent alert

```json
{
  "type": "urgent",
  "title": "🚨 RED BUTTON ACTIVATED",
  "body": "…",
  "urgency": "Critical",
  "suggested_action": null
}
```

### Ack

```json
{ "type": "ack" }
```

### Error

```json
{ "error": "unknown user_id: nobody" }
```

## REST endpoints

| Method | Path | Query | Response |
|--------|------|-------|----------|
| GET | `/api/models` | — | `{ "llm_model", "llm_loaded", "uses_real_inference", "voice_models", "avatar_skins" }` |
| GET | `/api/attendants` | — | configured family roster |
| GET | `/api/brief/morning` | `user_id=sable` | same JSON as WebSocket brief |
| GET | `/api/brief/evening` | `user_id=spark` | same JSON as WebSocket brief |

Poll `/api/models` until `llm_loaded: true` before sending chat (GGUF cold start can exceed 120s). Smoke scripts use a 180s default (`TA_ESTATE_STARTUP_WAIT_SECS`).

Brief REST endpoints return the same JSON shape as WebSocket responses (`type: full` with text, audio, visemes, gamification).

## Estate data layout

Default hub data directory: `~/.ta/estate/` (override with `--data-dir`).

| Path | Purpose |
|------|---------|
| `~/.ta/estate/config.toml` | Family roster (`[[family.members]]`; template: `apps/estate/config.toml.example`) |
| `~/.ta/estate/models/*.gguf` | GGUF weights (`Q4_K_M` preferred; e.g. `estate-7b-q4_k_m.gguf`) |
| `~/.ta/estate/devices/<user_id>/` | Per-member device state on the hub |

Build with real inference: `cargo run -p ta-estate --features llm-llama`.

## Desktop thin-client mode

Set in device config (`~/.ta/devices/<device_id>/config.toml`; template: `apps/estate/device-config.toml.example`) or environment:

```toml
llm_mode = "estate"
estate_ws_url = "ws://192.168.1.10:8473/ws"
```

Or:

```bash
export TA_LLM_MODE=estate
export TA_ESTATE_WS_URL=ws://192.168.1.10:8473/ws
```

The desktop `EstateWebSocketLlmBackend` sends `type: text` with the device `user_id` and parses `full` / `brief` / `urgent` replies (see `apps/desktop/src-tauri/src/estate_llm.rs`).

### Local memory (desktop)

Chat history persists on the **desktop device**, not the hub:

```
~/.ta/devices/<device_id>/memory.db
```

After an estate-backed chat session, verify a row exists in `memory.db` and survives app restart (`CP01_LIVE=1 TA_LLM_MODE=estate cargo test -p ta-desktop cp01_live_*`).

## Smoke test

```bash
cargo run -p ta-estate --features llm-llama
# In another terminal:
websocat ws://127.0.0.1:8473/ws
{"type":"text","user_id":"vex","text":"Hello"}
{"type":"morning_brief","user_id":"spark"}
curl 'http://127.0.0.1:8473/api/attendants'
curl 'http://127.0.0.1:8473/api/brief/morning?user_id=sable'
```
