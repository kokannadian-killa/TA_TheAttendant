# T.A. Mobile — Android / Capacitor

## Quick start (CP-08)

### Prerequisites

- Node.js 18+ and npm
- [Android Studio](https://developer.android.com/studio) with SDK Platform 33+ and a virtual device or USB device
- `JAVA_HOME` pointing at Android Studio’s bundled JDK (or JDK 17)
- Optional (Rust JNI follow-on): `rustup target add aarch64-linux-android`

### Build and run

```bash
cd apps/mobile
npm install
npm run build
npx cap add android    # once per machine — or use committed android/
npm run sync           # copies dist + registers @ta/capacitor-mobile + geolocation
npm run android        # alias: cap run android — emulator or USB device
```

**CI sideload APK:** GitHub Actions workflow [`.github/workflows/release-android.yml`](../../../.github/workflows/release-android.yml) builds `app-debug.apk` on tag push or manual dispatch. Download from Actions artifacts.

**LAN PWA (iOS Add to Home Screen):** Estate serves the same web shell at `http://estate.local:8473/app/` after `python3 scripts/build-ta.py --pwa` (or `--estate`). See [docs/distribution/siri/ask-aura.json](../../../docs/distribution/siri/ask-aura.json) for Siri shortcut.

From repo root: `python3 scripts/build-ta.py --mobile` runs install, build, sync, and `cap run android` when the SDK is present.

### User gate checklist (Wave C4)

1. App launches on emulator or device (no crash on splash).
2. **Text query:** type a message → Send → reply contains Attendant text (e.g. “I heard you say” / Spark mock). Must **not** show bare “processing locally…”.
3. **Red Button:** tap 🚨 → confirm → allow location if prompted → alert shows emergency text + coordinates (or “Location unavailable”) + “(mesh mock relay)”.
4. Optional: mic button fills input via Web Speech on web preview only; native voice is Gate 5 / Estate whisper.

## Architecture

| Layer | Path |
|-------|------|
| UI | `src/App.js` — chat, Red Button (Capacitor Geolocation on native), gamification bar |
| Capacitor plugin | `plugins/capacitor-ta-mobile/` — `TaMobile.textQuery` / `redButton` |
| Rust bridge | `crates/ta-mobile-bridge/` — `MobileBridge` + `ta-mesh` Red Button (headless tests) |
| Headless CI | `bash scripts/cp08-smoke.sh` — bridge tests + vite build + cap sync when `android/` exists |

## Rust bridge (JNI / cross-compile)

```bash
export TMPDIR=/path/to/ta-the-attendant/.tmp
export CARGO_TARGET_DIR=$TMPDIR/cargo-target
rustup target add aarch64-linux-android
cargo check -p ta-mobile-bridge --target aarch64-linux-android
```

Wire JNI from `TaMobilePlugin.java` → `MobileBridge::text_query` / `red_button` (Wave C6).

`TaMobilePlugin` loads `libta_mobile_bridge.so` when packaged; without the native `.so` it falls back to mock responses (CP-08 smoke still passes).

Build the native library:

```bash
export TMPDIR=/path/to/ta-the-attendant/.tmp
export CARGO_TARGET_DIR=$TMPDIR/cargo-target
rustup target add aarch64-linux-android
cargo build -p ta-mobile-bridge --release --target aarch64-linux-android
# Copy .so into apps/mobile/android/app/src/main/jniLibs/arm64-v8a/libta_mobile_bridge.so
```

JNI symbols: `taMobileInit`, `taMobileTextQuery`, `taMobileRedButton` (see `crates/ta-mobile-bridge/src/ffi.rs`). See [docs/MOBILE_3B.md](../../../docs/MOBILE_3B.md) for local 3B fallback path.

Native library name: `libta_mobile_bridge.so` (C ABI in `crates/ta-mobile-bridge/src/ffi.rs`). When the `.so` is absent, the plugin falls back to in-process mock strings (CP-08 smoke).

## Voice

See [docs/VOICE.md](../docs/VOICE.md) for Web Speech API fallback.

## Troubleshooting

| Issue | Fix |
|-------|-----|
| `npx cap` not found | Use `npm run sync` / `npm run android` (local `@capacitor/cli`) |
| Gradle / SDK errors | Open `android/` in Android Studio; sync Gradle; accept SDK licenses |
| Red Button no location | Grant location permission; ensure `@capacitor/geolocation` synced (see `capacitor.plugins.json`) |
| Stale web assets | `npm run build && npm run sync` before `npm run android` |
