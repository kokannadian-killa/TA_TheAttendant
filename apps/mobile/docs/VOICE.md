# Web Speech API fallback (mobile web + dev browser)

When running `apps/mobile` in a desktop browser (`npm run build && npx vite preview`) or before native voice ships:

- **Mic button** uses `window.SpeechRecognition` / `webkitSpeechRecognition` (Chrome, Safari).
- Transcript fills the text input; user taps Send → `TaMobile.textQuery` (Capacitor plugin or web fallback).
- **Native Android/iOS:** speech routes to Estate whisper.cpp when the JNI bridge is linked; until then use text chat.

## Permissions

- Browser: allow microphone when prompted.
- Capacitor: `@capacitor/microphone` removed — use Web Speech on web platform only; native mic via future `ta-mobile-bridge` FFI.

## CP-08 smoke

```bash
# Headless (CI / no SDK)
bash scripts/cp08-smoke.sh

# User gate (Android SDK)
cd apps/mobile && npm install && npm run build
npx cap add android && npx cap sync && npx cap run android
```

Red Button on native uses `@capacitor/geolocation` (runtime permission prompt). Web preview uses `navigator.geolocation`.
