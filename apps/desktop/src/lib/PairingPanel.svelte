/**
 * The Attendant: Sovereign Edition (BASE)
 * Copyright (c) 2026 Kaine Mathew Couture
 * All rights reserved.
 *
 * Sovereign AI Technologies Inc. is a planned business name.
 * All intellectual property rights are currently held by the author.
 * Upon formal incorporation, rights will be assigned to the corporate entity.
 *
 * This file is part of the open core of BASE and is licensed under the MIT License.
 * See LICENSE in the project root for full terms.
 */

<script>
  import { invoke } from '@tauri-apps/api/tauri'

  /** @type {'host' | 'join'} */
  let mode = 'host'
  let qrSvg = ''
  let payloadJson = ''
  let expiresAt = 0
  let error = ''
  let status = ''

  let joinQrInput = ''
  let joinResult = null

  let acceptDeviceId = ''
  let acceptPubkey = ''

  async function loadQr() {
    error = ''
    status = ''
    joinResult = null
    try {
      const resp = await invoke('get_pairing_qr')
      qrSvg = resp.qr_svg ?? ''
      payloadJson = resp.payload_json ?? ''
      expiresAt = resp.expires_at ?? 0
    } catch (e) {
      error = String(e)
      qrSvg = ''
      payloadJson = ''
    }
  }

  async function completeJoin() {
    error = ''
    status = ''
    joinResult = null
    const trimmed = joinQrInput.trim()
    if (!trimmed) {
      error = 'Paste the estate QR JSON payload first.'
      return
    }
    try {
      joinResult = await invoke('complete_pairing', { qrJson: trimmed })
      status = joinResult?.message ?? 'Pairing complete on this device.'
    } catch (e) {
      error = String(e)
    }
  }

  async function acceptDevice() {
    error = ''
    status = ''
    const deviceId = acceptDeviceId.trim()
    const pubkey = acceptPubkey.trim()
    if (!deviceId || !pubkey) {
      error = 'Device ID and ephemeral pubkey are required.'
      return
    }
    try {
      status = await invoke('accept_pairing', {
        deviceId,
        devicePubkeyB64: pubkey,
      })
      acceptDeviceId = ''
      acceptPubkey = ''
    } catch (e) {
      error = String(e)
    }
  }

  function expiryLabel(ts) {
    if (!ts) return ''
    const d = new Date(ts * 1000)
    return `Expires ${d.toLocaleTimeString()}`
  }

  if (mode === 'host') {
    loadQr()
  }
</script>

<div class="pairing-panel">
  <div class="mode-toggle">
    <button class:active={mode === 'host'} on:click={() => { mode = 'host'; loadQr() }}>
      Host (show QR)
    </button>
    <button class:active={mode === 'join'} on:click={() => { mode = 'join' }}>
      Join (scan / paste)
    </button>
  </div>

  {#if error}
    <p class="error">{error}</p>
  {/if}
  {#if status}
    <p class="status">{status}</p>
  {/if}

  {#if mode === 'host'}
    <h3>Pair New Device</h3>
    <p class="hint">
      Another T.A. device scans this QR or pastes the payload, then shares its ephemeral pubkey back.
    </p>

    {#if qrSvg}
      <div class="qr-wrap">{@html qrSvg}</div>
      {#if expiresAt}
        <p class="meta">{expiryLabel(expiresAt)}</p>
      {/if}
      <details class="payload-details">
        <summary>Raw QR payload</summary>
        <pre class="qr">{payloadJson}</pre>
      </details>
      <button class="secondary" on:click={loadQr}>Refresh QR</button>

      <div class="accept-block">
        <h4>Accept joining device</h4>
        <p class="hint">Stub: paste values from the joining device's PAKE step.</p>
        <label>
          Device ID
          <input bind:value={acceptDeviceId} placeholder="phone-1" />
        </label>
        <label>
          Device ephemeral pubkey (base64)
          <textarea bind:value={acceptPubkey} rows="3" placeholder="From join flow…" />
        </label>
        <button on:click={acceptDevice}>Complete host PAKE</button>
      </div>
    {:else if !error}
      <p class="hint">Loading pairing QR…</p>
    {/if}
  {:else}
    <h3>Join Household</h3>
    <p class="hint">
      Scan the estate QR with a camera app (stub) or paste the JSON payload from the host screen.
    </p>
    <label>
      Estate QR payload (JSON)
      <textarea bind:value={joinQrInput} rows="6" placeholder="Paste estate QR JSON from the host Pair tab" />
    </label>
    <button on:click={completeJoin}>Complete PAKE on this device</button>

    {#if joinResult}
      <div class="join-result">
        <p><strong>Device ID:</strong> {joinResult.device_id}</p>
        <p class="hint">Share this pubkey with the host to finalize pairing:</p>
        <pre class="qr">{joinResult.device_pubkey_b64}</pre>
      </div>
    {/if}
  {/if}
</div>

<style>
  .pairing-panel {
    padding: 1rem;
    color: #e0e0e0;
    overflow-y: auto;
    flex: 1;
  }
  h3, h4 { margin: 0 0 0.5rem; }
  .hint { color: #8a8aaa; font-size: 0.85rem; margin: 0 0 0.75rem; }
  .meta { color: #6a8a7a; font-size: 0.8rem; margin: 0.25rem 0 0.75rem; }
  .mode-toggle {
    display: flex;
    gap: 0.5rem;
    margin-bottom: 1rem;
  }
  .mode-toggle button {
    flex: 1;
    background: #1a1a2e;
    border: 1px solid #2a2a3a;
    color: #8a8aaa;
    padding: 0.45rem 0.5rem;
    border-radius: 6px;
    cursor: pointer;
    font-size: 0.8rem;
  }
  .mode-toggle button.active {
    color: #e0e0e0;
    border-color: #00ff88;
    background: #1e2a24;
  }
  .qr-wrap {
    display: flex;
    justify-content: center;
    padding: 0.75rem;
    background: #e8e8f0;
    border-radius: 8px;
    margin-bottom: 0.5rem;
  }
  .qr-wrap :global(svg) {
    width: 200px;
    height: 200px;
  }
  .qr {
    background: #1a1a2e;
    padding: 0.75rem;
    border-radius: 8px;
    font-size: 0.7rem;
    overflow-x: auto;
    word-break: break-all;
    white-space: pre-wrap;
  }
  .payload-details {
    margin: 0.5rem 0;
    font-size: 0.85rem;
  }
  .payload-details summary {
    cursor: pointer;
    color: #8a8aaa;
    margin-bottom: 0.35rem;
  }
  .accept-block, .join-result {
    margin-top: 1.25rem;
    padding-top: 1rem;
    border-top: 1px solid #2a2a3a;
  }
  label {
    display: block;
    font-size: 0.8rem;
    color: #a0a0c0;
    margin-bottom: 0.75rem;
  }
  input, textarea {
    display: block;
    width: 100%;
    margin-top: 0.35rem;
    box-sizing: border-box;
    background: #1a1a2e;
    border: 1px solid #3a3a5c;
    color: #e0e0e0;
    padding: 0.5rem;
    border-radius: 6px;
    font-family: inherit;
    font-size: 0.8rem;
  }
  .error { color: #ff6666; font-size: 0.85rem; }
  .status { color: #66ff99; font-size: 0.85rem; }
  button {
    background: #2a2a3a;
    border: 1px solid #3a3a5c;
    color: #e0e0e0;
    padding: 0.5rem 1rem;
    border-radius: 6px;
    cursor: pointer;
    font-size: 0.85rem;
  }
  button.secondary {
    margin-top: 0.5rem;
  }
  button:hover {
    background: #3a3a5c;
  }
</style>
