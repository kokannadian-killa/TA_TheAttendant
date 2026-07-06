# Mobile 3B fallback model path (Wave C6 / Gate 5)

When the phone cannot reach the Estate hub (offline, no LAN, or child device without mesh parent), T.A. Mobile can run a **local 3B-class GGUF** instead of the 7B Estate model.

## Recommended model

| Field | Value |
|-------|--------|
| Model | Phi-3-mini or Llama-3.2-3B-Instruct GGUF Q4_K_M |
| Min RAM | ~3 GB free on device |
| Path | `~/.ta/mobile/models/mobile-3b-q4_k_m.gguf` |
| Alias | `~/.ta/mobile/models/mobile-3b.gguf` (symlink) |

## Download (dev / manual)

```bash
export TMPDIR=/home/ko/Projects/T.A./ta-the-attendant/.tmp
export CARGO_TARGET_DIR=$TMPDIR/cargo-target
mkdir -p ~/.ta/mobile/models

# Example mirror — override TA_MOBILE_3B_URL for your chosen GGUF
curl -L --fail -o ~/.ta/mobile/models/mobile-3b-q4_k_m.gguf \
  "${TA_MOBILE_3B_URL:-https://huggingface.co/microsoft/Phi-3-mini-4k-instruct-gguf/resolve/main/Phi-3-mini-4k-instruct-q4.gguf}"
ln -sf mobile-3b-q4_k_m.gguf ~/.ta/mobile/models/mobile-3b.gguf
```

## Runtime selection

1. **Default (CP-08):** `MobileBridge` uses `MockLlmBackend` — sufficient for Capacitor smoke and Red Button mesh mock.
2. **Gate 5 JNI path:** When `libta_mobile_bridge.so` is linked, set `TA_MOBILE_LLM=local` and place the GGUF at the path above.
3. **Estate preferred:** When mesh parent is reachable, mobile should prefer Estate WebSocket (future: `MobileBridge::with_estate_ws`).

## Verify

```bash
export TMPDIR=/home/ko/Projects/T.A./ta-the-attendant/.tmp
export CARGO_TARGET_DIR=$TMPDIR/cargo-target
cargo test -p ta-mobile-bridge
cargo check -p ta-mobile-bridge --target aarch64-linux-android
test -f ~/.ta/mobile/models/mobile-3b.gguf && echo "3B model present"
```

## Pass criteria

- Documented path exists and is referenced from `apps/mobile/android/README.md`
- Headless bridge tests green without the 3B file on disk
- Optional user gate: load 3B GGUF on device and confirm non-mock reply via JNI (requires NDK build of `ta-mobile-bridge`)
