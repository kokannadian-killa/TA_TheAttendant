# ta-avatar

2.5D Living Portrait engine for T.A. Attendants — rig, skin loader, lip sync, and WebGL-friendly render packets.

## Viseme packet contract

Lip sync is driven by `ta_voice::VisemeFrame` timelines produced by the voice pipeline at **30 fps** (~33.33 ms per frame).

```rust
pub struct VisemeFrame {
    pub timestamp_ms: f32,   // ms from utterance start
    pub viseme: Viseme,      // mouth shape category
    pub intensity: f32,      // 0.0–1.0 blend weight
    pub duration_ms: f32,    // hold time (≤ one 30 fps frame)
}
```

### Pipeline

1. **Voice** (`ta-voice`) synthesizes speech and maps phonemes → `Vec<VisemeFrame>` via `PhonemeToVisemeMap::map_phonemes`.
2. **Core** forwards visemes to avatar state on TTS start (`AvatarState::set_speaking_state`).
3. **Avatar** advances `speaking_elapsed_ms` each `update(dt)` tick (target `dt = 1/30` s).
4. Active frame: `timestamp_ms ≤ elapsed < timestamp_ms + duration_ms`.
5. **Rig** maps `(viseme, intensity)` → `MouthShape { openness, width, corner_lift, current_viseme }`.

Viseme labels in `current_viseme` are short drawable keys (`"sil"`, `"ae"`, `"iy"`, …) — see `AvatarRig::viseme_to_mouth`.

### Integration example

```rust
use ta_avatar::{AvatarRoleHint, AvatarState};
use ta_voice::{PhonemeToVisemeMap, VisemeFrame};

let map = PhonemeToVisemeMap::default();
let frames = map.map_phonemes(&[("AE".into(), 0.0, 100.0)]);

let mut avatar = AvatarState::new(AvatarRoleHint::Child, "Spark");
avatar.set_speaking_state(&frames);

for _ in 0..90 {
    avatar.update(1.0 / 30.0); // 30 fps render loop
}
let packet = avatar.to_render_packet();
```

## Render packet contract

JSON emitted by `AvatarState::to_render_packet()` / `AvatarRenderer::to_render_packet()`.

### Core fields (UI contract)

| Key | Type | Notes |
|-----|------|-------|
| `attendant_name` | string | Display name |
| `emotion` | string enum | `Neutral`, `Happy`, … |
| `emotion_intensity` | f32 | 0.0–1.0 |
| `mouth` | object | `openness`, `width`, `corner_lift`, `current_viseme` |
| `eyes` | object | `openness`, `gaze_x`, `gaze_y`, blink state |
| `head_tilt` | f32 | degrees |
| `breathing` | f32 | 0.0–1.0 phase |
| `state` | string | `idle` \| `listening` \| `thinking` \| `speaking` |
| `skin` | string | e.g. `spark_default` |
| `overlay` | string? | emotion/role overlay id |
| `lip_sync` | object? | **Only when `state == "speaking"`** — see below |

### Lip-sync fields (speaking only)

| Key | Type | Notes |
|-----|------|-------|
| `lip_sync.elapsed_ms` | f32 | ms since `set_speaking_state` |
| `lip_sync.active_frame` | object | current [`VisemeFrame`](#viseme-packet-contract) |

Desktop draws the mouth from `mouth.openness` / `mouth.width` (derived from the active viseme). `lip_sync` is for debug, sync checks, and future rig-driven mouth meshes.

### Atlas + rig extensions (CP-03)

| Key | Type | Notes |
|-----|------|-------|
| `atlas.path` | string | Absolute path to `atlas.png` (empty if skin not bootstrapped) |
| `atlas.width` | u32 | PNG width |
| `atlas.height` | u32 | PNG height |
| `rig.bones` | object | bone name → `[x, y, rotation, scale]` |
| `rig.mesh_vertices` | usize | vertex count for deform mesh |
| `rig.deform` | object | mouth/brow/cheek deform params |
| `idle` | object | role idle micro-motion offsets |

Skins bootstrap from bundled assets to `~/.ta/avatars/<skin_id>/` via `SkinLoader::bootstrap_defaults()`.

## Tests

```bash
export TMPDIR=/path/to/repo/.tmp
export CARGO_TARGET_DIR=$TMPDIR/cargo-target
cargo test -p ta-avatar
```

Coverage (14 unit tests): 30 fps viseme cadence, lip-sync time advancement, `lip_sync` in speaking packets, render packet schema round-trip, and `atlas.path` when a skin is loaded.

## CP-03 user gate (manual)

Automated criteria are green when `cargo test -p ta-avatar` passes. Remaining manual check in a running Desktop dev session:

1. Launch with `TA_DEV_VOICE=1 python3 scripts/build-ta.py --dev`
2. Trigger TTS — confirm `AttendantFace` loads atlas from `atlas.path`
3. Visually confirm mouth shapes change during speech (lip sync overlay)
