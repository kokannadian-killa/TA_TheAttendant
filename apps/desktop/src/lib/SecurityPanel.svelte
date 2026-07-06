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

  let purchaseMode = { dev_purchases: false, platform: 'unknown' }
  let integrity = { ok: null, message: '' }
  let licensedSkus = []
  let modules = []
  let loading = true
  let checking = false
  let error = ''
  let platformHints = []

  const sampleSkus = [
    'MODULE-SMARTHOME-001',
    'HARDWARE-BASESTATION-001',
    'MODULE-JEEVES-SILO',
  ]

  async function loadPlatformHints() {
    platformHints = await Promise.all(
      sampleSkus.map(async (sku) => ({
        sku,
        message: await invoke('get_platform_purchase_stub_message', { sku }),
      }))
    )
  }

  async function loadSecurity() {
    loading = true
    error = ''
    try {
      purchaseMode = await invoke('get_purchase_mode')
      licensedSkus = await invoke('get_licensed_skus')
      modules = await invoke('list_modules')
      await runIntegrityCheck()
      await loadPlatformHints()
    } catch (e) {
      error = String(e)
    } finally {
      loading = false
    }
  }

  async function runIntegrityCheck() {
    checking = true
    try {
      integrity = await invoke('run_integrity_check')
    } catch (e) {
      integrity = { ok: false, message: String(e) }
    } finally {
      checking = false
    }
  }

  $: licensedModules = modules.filter((m) => m.licensed)
  $: gatedModules = modules.filter((m) => !m.licensed)
  $: activeLicensed = licensedModules.filter((m) => m.active)

  loadSecurity()
</script>

<div class="security-panel">
  <div class="security-header">
    <h2>🔒 Security</h2>
    <p class="subtitle">Local integrity checks and license gates. Zero-server validation.</p>
  </div>

  {#if loading}
    <p class="status">Loading security status…</p>
  {:else if error}
    <p class="status error">{error}</p>
  {:else}
    <section class="card">
      <h3>Integrity check</h3>
      <p class="desc">Anti-tamper: debugger, binary integrity, emulator, root/jailbreak.</p>
      <div class="row">
        {#if integrity.ok === true}
          <span class="badge ok">✓ Passed</span>
        {:else if integrity.ok === false}
          <span class="badge fail">✗ Failed</span>
        {:else}
          <span class="badge pending">—</span>
        {/if}
        <button class="action-btn" disabled={checking} on:click={runIntegrityCheck}>
          {checking ? 'Checking…' : 'Re-run check'}
        </button>
      </div>
      {#if integrity.message}
        <p class="detail" class:fail-text={integrity.ok === false}>{integrity.message}</p>
      {/if}
    </section>

    <section class="card">
      <h3>Purchase mode</h3>
      <p class="desc">Platform: <strong>{purchaseMode.platform}</strong></p>
      <div class="row">
        {#if purchaseMode.dev_purchases}
          <span class="badge warn">Dev purchases ON</span>
        {:else}
          <span class="badge muted">Platform checkout (dev purchases off)</span>
        {/if}
      </div>
      {#if !purchaseMode.dev_purchases}
        <p class="detail">
          Platform purchases require App Store / Play / Stripe. Set <code>TA_DEV_PURCHASES=1</code> for local testing.
        </p>
      {/if}
    </section>

    <section class="card">
      <h3>Licensed feature gates</h3>
      <p class="desc">
        {licensedSkus.length} licensed SKU{licensedSkus.length === 1 ? '' : 's'} ·
        {licensedModules.length} Jeeves module{licensedModules.length === 1 ? '' : 's'} unlocked ·
        {activeLicensed.length} active
      </p>
      {#if licensedSkus.length > 0}
        <ul class="sku-list">
          {#each licensedSkus as sku}
            <li>{sku}</li>
          {/each}
        </ul>
      {:else}
        <p class="detail muted-text">No licenses on this device yet. Visit the Store tab.</p>
      {/if}
      {#if gatedModules.length > 0}
        <p class="detail gated">Gated modules: {gatedModules.map((m) => m.name).join(', ')}</p>
      {/if}
    </section>

    <section class="card">
      <h3>Platform checkout (Gate 5)</h3>
      <p class="desc">SDK stub messages when native billing is not linked.</p>
      {#if platformHints.length > 0}
        <ul class="sku-list">
          {#each platformHints as hint}
            <li><strong>{hint.sku}</strong> — {hint.message}</li>
          {/each}
        </ul>
      {/if}
    </section>
  {/if}
</div>

<style>
  .security-panel {
    padding: 1.5rem;
    overflow-y: auto;
    height: 100%;
  }
  .security-header {
    margin-bottom: 1.25rem;
  }
  .security-header h2 {
    margin: 0 0 0.25rem 0;
  }
  .subtitle {
    color: #8a8aaa;
    font-size: 0.85rem;
    margin: 0;
  }
  .status {
    color: #8a8aaa;
    font-size: 0.9rem;
  }
  .status.error {
    color: #ff6b6b;
  }
  .card {
    background: #12121a;
    border: 1px solid #2a2a3a;
    border-radius: 12px;
    padding: 1rem 1.1rem;
    margin-bottom: 1rem;
  }
  .card h3 {
    margin: 0 0 0.35rem 0;
    font-size: 0.95rem;
  }
  .desc {
    color: #8a8aaa;
    font-size: 0.8rem;
    margin: 0 0 0.75rem 0;
    line-height: 1.35;
  }
  .row {
    display: flex;
    align-items: center;
    gap: 0.75rem;
    flex-wrap: wrap;
  }
  .badge {
    font-size: 0.8rem;
    padding: 0.25rem 0.6rem;
    border-radius: 999px;
    border: 1px solid #2a2a3a;
  }
  .badge.ok {
    color: #00ff88;
    border-color: #00ff8844;
    background: #00ff8811;
  }
  .badge.fail {
    color: #ff6b6b;
    border-color: #ff6b6b44;
    background: #ff6b6b11;
  }
  .badge.warn {
    color: #ffcc66;
    border-color: #ffcc6644;
    background: #ffcc6611;
  }
  .badge.muted,
  .badge.pending {
    color: #8a8aaa;
  }
  .detail {
    margin: 0.75rem 0 0;
    font-size: 0.8rem;
    color: #b0b0c8;
    line-height: 1.4;
  }
  .detail.fail-text {
    color: #ff9b9b;
  }
  .detail.muted-text {
    color: #6a6a8a;
  }
  .detail.gated {
    color: #8a8aaa;
  }
  .sku-list {
    margin: 0.5rem 0 0;
    padding-left: 1.2rem;
    font-size: 0.78rem;
    color: #c0c0d8;
    max-height: 120px;
    overflow-y: auto;
  }
  .sku-list li {
    margin-bottom: 0.2rem;
  }
  code {
    font-size: 0.75rem;
    background: #1a1a2e;
    padding: 0.1rem 0.35rem;
    border-radius: 4px;
  }
  .action-btn {
    background: #2a2a3a;
    border: 1px solid #3a3a5c;
    color: #e0e0e0;
    padding: 0.35rem 0.9rem;
    border-radius: 6px;
    cursor: pointer;
    font-size: 0.8rem;
  }
  .action-btn:hover:not(:disabled) {
    background: #3a3a5c;
  }
  .action-btn:disabled {
    opacity: 0.6;
    cursor: wait;
  }
</style>
