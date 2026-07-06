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

  let modules = []
  let loading = true
  let error = ''

  async function loadModules() {
    loading = true
    error = ''
    try {
      modules = await invoke('list_modules')
    } catch (e) {
      error = String(e)
    } finally {
      loading = false
    }
  }

  async function toggleModule(moduleId, active) {
    try {
      await invoke('activate_module', { moduleId, active })
      modules = await invoke('list_modules')
    } catch (e) {
      error = String(e)
    }
  }

  function formatPrice(cents) {
    return `$${(cents / 100).toFixed(2)}`
  }

  loadModules()
</script>

<div class="module-panel">
  <div class="module-header">
    <h2>Jeeves Extensions</h2>
    <p class="subtitle">Licensed modules extend T.A. with specialized capabilities.</p>
  </div>

  {#if loading}
    <p class="status">Loading modules...</p>
  {:else if error}
    <p class="status error">{error}</p>
  {:else}
    <div class="modules">
      {#each modules as mod}
        <div class="module-card {mod.licensed ? 'licensed' : 'unlicensed'}">
          <div class="module-icon">{mod.icon || '🎩'}</div>
          <div class="module-info">
            <h3>{mod.name}</h3>
            <p class="desc">{mod.description}</p>
            <p class="trigger">Voice: "{mod.voice_trigger}"</p>
            <div class="module-meta">
              <span class="price">{formatPrice(mod.price_usd)}</span>
              {#if mod.licensed}
                <span class="badge licensed">Licensed</span>
                <label class="toggle">
                  <input
                    type="checkbox"
                    checked={mod.active}
                    on:change={(e) => toggleModule(mod.id, e.target.checked)}
                  />
                  {mod.active ? 'Active' : 'Inactive'}
                </label>
              {:else}
                <span class="badge unlicensed">Not licensed</span>
              {/if}
            </div>
          </div>
        </div>
      {/each}
    </div>
  {/if}
</div>

<style>
  .module-panel {
    padding: 1.5rem;
    overflow-y: auto;
    height: 100%;
  }
  .module-header {
    margin-bottom: 1.5rem;
  }
  .module-header h2 {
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
  .modules {
    display: flex;
    flex-direction: column;
    gap: 1rem;
  }
  .module-card {
    display: flex;
    gap: 1rem;
    background: #12121a;
    border: 1px solid #2a2a3a;
    border-radius: 12px;
    padding: 1rem;
  }
  .module-card.unlicensed {
    opacity: 0.7;
  }
  .module-icon {
    font-size: 2.5rem;
    width: 60px;
    height: 60px;
    display: flex;
    align-items: center;
    justify-content: center;
    background: #1a1a2e;
    border-radius: 12px;
  }
  .module-info {
    flex: 1;
  }
  .module-info h3 {
    margin: 0 0 0.25rem 0;
    font-size: 1rem;
  }
  .desc {
    color: #8a8aaa;
    font-size: 0.8rem;
    margin: 0 0 0.35rem 0;
    line-height: 1.3;
  }
  .trigger {
    color: #6a6a8a;
    font-size: 0.75rem;
    font-style: italic;
    margin: 0 0 0.5rem 0;
  }
  .module-meta {
    display: flex;
    align-items: center;
    gap: 0.75rem;
    flex-wrap: wrap;
  }
  .price {
    font-weight: 700;
    color: #00ff88;
    font-size: 1rem;
  }
  .badge {
    font-size: 0.75rem;
    padding: 0.2rem 0.6rem;
    border-radius: 12px;
    font-weight: 600;
  }
  .badge.licensed {
    background: #0a3a2a;
    color: #00ff88;
  }
  .badge.unlicensed {
    background: #3a2a2a;
    color: #ff8888;
  }
  .toggle {
    display: flex;
    align-items: center;
    gap: 0.4rem;
    font-size: 0.85rem;
    color: #c0c0d0;
    cursor: pointer;
  }
  .toggle input {
    accent-color: #00ff88;
  }
</style>
