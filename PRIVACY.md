The Attendant: Sovereign Edition (BASE)
Copyright (c) 2026 Kaine Mathew Couture
All rights reserved.

Sovereign AI Technologies Inc. is a planned business name.
All intellectual property rights are currently held by the author.
Upon formal incorporation, rights will be assigned to the corporate entity.

For licensing terms, see LICENSE and LICENSE-PROPRIETARY.md in the project root.

# BASE Privacy Guarantee

**Last updated:** July 3, 2026

## The Short Version

We cannot see your data. We do not want your data. We have architected BASE
so that it is physically impossible for us to collect your data.

This is not a privacy policy. This is a **technical impossibility statement.**

## What We Mean by "Zero Cloud"

- **No remote servers:** BASE runs entirely on your devices. There is no
  "BASE cloud" for us to subpoena, breach, or sell.
- **No telemetry:** The Estate hub has no hardcoded DNS endpoints, no
  beaconing, no update checks without your explicit action.
- **No data transmission:** Your voice, your calendars, your memories, and
  your conversations never leave your local network. We cannot intercept them
  because we are not on your network.
- **No accounts:** You do not create a username or password with us. You
  authenticate by physically pairing devices via QR code or NFC.

## What Data We Do NOT Collect

| Data Type | Cloud AI Assistants | BASE |
|-----------|---------------------|------|
| Voice recordings | Stored indefinitely on remote servers | **Never leaves your device** |
| Conversation history | Mined for training and advertising | **Encrypted on your local vault** |
| Calendar events | Synced through vendor cloud | **Synced P2P over your WiFi** |
| Family photos | Uploaded for facial recognition | **Stay on your devices** |
| Location data | Tracked 24/7 | **Only used locally for mesh discovery** |
| Purchase history | Sold to data brokers | **License keys are cryptographically verified locally** |

## The "Faraday Test"

BASE remains fully functional inside a Faraday cage (a room that blocks all
electromagnetic signals). This is not a metaphor. If you can physically
prevent your devices from reaching the internet, BASE still works because it
never needed the internet to begin with.

## Third Parties

We do not use:
- Google Analytics
- Firebase
- Mixpanel
- Amplitude
- Sentry (cloud-hosted)
- Any CDN for proprietary code

The only network requests BASE makes are:
1. **Optional:** Checking a public GitHub repository for signed firmware updates
   (only if you explicitly enable updates)
2. **Optional:** Downloading open-source AI models from Hugging Face on first
   install (you can also supply your own model file)

## Your Rights

Because we have no data about you, we cannot:
- Delete your data (we don't have it)
- Export your data (you already own it)
- Comply with government requests for your data (we don't have it)

Your data is on your hardware, protected by your encryption keys, which are
mathematically sharded across your family's devices. See SECURITY.md for
technical details.

## Contact

If you have questions about this privacy guarantee, contact:
KaineCouture@Gmail.com

Alberta, Canada
