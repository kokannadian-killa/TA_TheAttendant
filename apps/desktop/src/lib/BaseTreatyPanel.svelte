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

  let loading = true
  let error = ''
  let status = ''
  let treaty = {
    text: '',
    accepted: false,
    accepted_by: [],
    user_name: ''
  }
  let accepting = false
  let familyRole = 'Parent'

  async function loadTreaty() {
    loading = true
    error = ''
    try {
      treaty = await invoke('get_base_treaty')
      try {
        familyRole = await invoke('get_family_role')
      } catch (_) {
        familyRole = 'Parent'
      }
    } catch (e) {
      error = String(e)
    } finally {
      loading = false
    }
  }

  async function acceptTreaty() {
    accepting = true
    error = ''
    status = ''
    try {
      const result = await invoke('accept_base_treaty')
      treaty = {
        ...treaty,
        accepted: result.accepted,
        accepted_by: result.accepted_by ?? []
      }
      status = 'Base Treaty accepted for this household.'
    } catch (e) {
      error = String(e)
    } finally {
      accepting = false
    }
  }

  loadTreaty()
</script>

<div class="treaty-panel">
  <div class="treaty-header">
    <h2>📜 Base Treaty</h2>
    <p class="subtitle">Family-visible privacy agreement. Local-only — no cloud callbacks.</p>
    <button class="refresh-btn" disabled={loading} on:click={loadTreaty}>
      {loading ? 'Loading…' : 'Refresh'}
    </button>
  </div>

  {#if loading}
    <p class="hint">Loading treaty…</p>
  {:else if error}
    <p class="error">{error}</p>
  {:else}
    <div class="profile-row">
      <span class="role-badge">{familyRole}</span>
      <span class="profile-name">{treaty.user_name}</span>
    </div>

    {#if treaty.accepted}
      <p class="accepted-banner">✓ You ({treaty.user_name}) have accepted the Base Treaty.</p>
    {:else}
      <p class="pending-banner">Review and accept to continue household onboarding.</p>
    {/if}

    <pre class="treaty-text">{treaty.text}</pre>

    <div class="actions">
      {#if !treaty.accepted}
        <button class="accept-btn" disabled={accepting} on:click={acceptTreaty}>
          {accepting ? 'Accepting…' : 'Accept Base Treaty'}
        </button>
      {/if}
    </div>

    {#if treaty.accepted_by?.length}
      <div class="accepted-list">
        <h4>Household acceptances ({treaty.accepted_by.length})</h4>
        <ul>
          {#each treaty.accepted_by as name}
            <li>{name}</li>
          {/each}
        </ul>
      </div>
    {/if}

    {#if status}
      <p class="status">{status}</p>
    {/if}
  {/if}
</div>

<style>
  .treaty-panel {
    padding: 1rem;
    color: #e0e0e0;
    overflow-y: auto;
    flex: 1;
  }

  .treaty-header {
    margin-bottom: 1rem;
    display: flex;
    flex-wrap: wrap;
    align-items: flex-start;
    gap: 0.5rem;
  }

  .treaty-header h2 {
    flex: 1 1 100%;
    margin: 0 0 0.35rem;
  }

  h2, h4 {
    margin: 0 0 0.35rem;
  }

  .subtitle, .hint {
    color: #8a8aaa;
    font-size: 0.85rem;
    margin: 0;
    flex: 1 1 100%;
  }

  .refresh-btn {
    background: #2a2a3a;
    border: 1px solid #3a3a5c;
    color: #c0c0d0;
    padding: 0.35rem 0.75rem;
    border-radius: 6px;
    cursor: pointer;
    font-size: 0.78rem;
  }

  .profile-row {
    display: flex;
    align-items: center;
    gap: 0.5rem;
    margin-bottom: 0.75rem;
  }

  .role-badge {
    background: rgba(90, 90, 140, 0.35);
    color: #a0a0c0;
    padding: 0.2rem 0.5rem;
    border-radius: 10px;
    font-size: 0.72rem;
    text-transform: uppercase;
  }

  .profile-name {
    color: #c0c0d0;
    font-size: 0.85rem;
  }

  .accepted-banner {
    background: rgba(0, 255, 136, 0.12);
    border: 1px solid rgba(0, 255, 136, 0.35);
    color: #00ff88;
    padding: 0.6rem 0.75rem;
    border-radius: 8px;
    font-size: 0.85rem;
    margin: 0 0 0.75rem;
  }

  .pending-banner {
    background: rgba(255, 204, 0, 0.1);
    border: 1px solid rgba(255, 204, 0, 0.3);
    color: #ffcc00;
    padding: 0.6rem 0.75rem;
    border-radius: 8px;
    font-size: 0.85rem;
    margin: 0 0 0.75rem;
  }

  .treaty-text {
    background: #1a1a2e;
    border: 1px solid #2a2a3a;
    border-radius: 8px;
    padding: 1rem;
    font-family: inherit;
    font-size: 0.82rem;
    line-height: 1.5;
    white-space: pre-wrap;
    margin: 0 0 1rem;
    max-height: 320px;
    overflow-y: auto;
  }

  .actions {
    margin-bottom: 1rem;
  }

  .accept-btn {
    background: #0a3a2a;
    border: 1px solid #00ff88;
    color: #00ff88;
    padding: 0.6rem 1.25rem;
    border-radius: 8px;
    cursor: pointer;
    font-size: 0.9rem;
    font-weight: 600;
  }

  .accept-btn:disabled {
    opacity: 0.6;
    cursor: not-allowed;
  }

  .accepted-list ul {
    list-style: none;
    padding: 0;
    margin: 0;
  }

  .accepted-list li {
    background: #12121a;
    border: 1px solid #2a2a3a;
    border-radius: 6px;
    padding: 0.4rem 0.6rem;
    margin-bottom: 0.35rem;
    font-size: 0.85rem;
    text-transform: capitalize;
  }

  .error { color: #ff6666; font-size: 0.85rem; }
  .status { color: #66ff99; font-size: 0.85rem; }
</style>
