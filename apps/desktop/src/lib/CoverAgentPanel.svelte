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
  let pending = []
  let acting = null
  let profile = { name: '', attendant_name: 'Vex', role: 'Teen' }

  async function loadPending() {
    loading = true
    error = ''
    try {
      pending = await invoke('get_cover_agent_pending')
      try {
        profile = await invoke('get_device_profile')
      } catch (_) {
        profile = { name: '', attendant_name: 'Vex', role: 'Teen' }
      }
    } catch (e) {
      error = String(e)
    } finally {
      loading = false
    }
  }

  async function approve(id) {
    acting = id
    error = ''
    status = ''
    try {
      status = await invoke('approve_cover_reply', { id })
      await loadPending()
    } catch (e) {
      error = String(e)
    } finally {
      acting = null
    }
  }

  async function dismiss(id) {
    acting = id
    error = ''
    status = ''
    try {
      status = await invoke('dismiss_cover_reply', { id })
      await loadPending()
    } catch (e) {
      error = String(e)
    } finally {
      acting = null
    }
  }

  function formatTime(ts) {
    if (!ts) return ''
    return new Date(ts).toLocaleString()
  }

  loadPending()
</script>

<div class="cover-panel">
  <div class="cover-header">
    <h2>🛡️ Cover Agent</h2>
    <p class="subtitle">
      Teen-only — {profile.attendant_name} drafts replies while you're busy. Kid Zone threads never appear here.
    </p>
    <div class="profile-row">
      <span class="role-badge">{profile.role}</span>
      {#if profile.name}
        <span class="profile-name">{profile.name}</span>
      {/if}
      <button class="refresh-btn" disabled={loading} on:click={loadPending}>
        {loading ? 'Loading…' : 'Refresh'}
      </button>
    </div>
  </div>

  {#if error}
    <p class="error">{error}</p>
  {/if}
  {#if status}
    <p class="status">{status}</p>
  {/if}

  {#if loading}
    <p class="hint">Loading pending replies…</p>
  {:else if pending.length === 0}
    <p class="hint">
      No pending cover replies. Set <code>member_id = "vex"</code> in
      <code>~/.ta/devices/desktop-default/config.toml</code> for teen demo queue.
    </p>
  {:else}
    <ul class="pending-list">
      {#each pending as reply}
        <li>
          <div class="meta">
            <strong>{reply.to}</strong>
            <span class="thread">{reply.thread_id}</span>
            <time>{formatTime(reply.queued_at)}</time>
          </div>
          <p class="draft">{reply.draft}</p>
          <div class="actions">
            <button
              class="approve-btn"
              disabled={acting === reply.id}
              on:click={() => approve(reply.id)}
            >
              Approve & send
            </button>
            <button
              class="dismiss-btn"
              disabled={acting === reply.id}
              on:click={() => dismiss(reply.id)}
            >
              Dismiss
            </button>
          </div>
        </li>
      {/each}
    </ul>
  {/if}
</div>

<style>
  .cover-panel {
    padding: 1rem;
    color: #e0e0e0;
    overflow-y: auto;
    flex: 1;
  }

  .cover-header { margin-bottom: 1rem; }
  h2 { margin: 0 0 0.35rem; }

  .subtitle, .hint {
    color: #8a8aaa;
    font-size: 0.85rem;
    margin: 0 0 0.75rem;
  }

  .hint code {
    color: #a0c0ff;
    font-size: 0.75rem;
  }

  .profile-row {
    display: flex;
    align-items: center;
    gap: 0.5rem;
    flex-wrap: wrap;
  }

  .role-badge {
    background: rgba(255, 136, 0, 0.15);
    border: 1px solid rgba(255, 136, 0, 0.35);
    color: #ffaa66;
    padding: 0.2rem 0.5rem;
    border-radius: 10px;
    font-size: 0.72rem;
    text-transform: uppercase;
  }

  .profile-name {
    color: #c0c0d0;
    font-size: 0.85rem;
  }

  .refresh-btn {
    margin-left: auto;
    background: #2a2a3a;
    border: 1px solid #3a3a5c;
    color: #c0c0d0;
    padding: 0.35rem 0.75rem;
    border-radius: 6px;
    cursor: pointer;
    font-size: 0.78rem;
  }

  .pending-list {
    list-style: none;
    padding: 0;
    margin: 0;
  }

  .pending-list li {
    background: #1a1a2e;
    border: 1px solid #2a2a3a;
    border-radius: 10px;
    padding: 0.85rem;
    margin-bottom: 0.65rem;
  }

  .meta {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 0.5rem;
    margin-bottom: 0.5rem;
    font-size: 0.85rem;
  }

  .thread {
    color: #8a8aaa;
    font-size: 0.75rem;
  }

  time {
    color: #6a6a8a;
    font-size: 0.7rem;
    margin-left: auto;
  }

  .draft {
    background: #12121a;
    border: 1px solid #2a2a3a;
    border-radius: 8px;
    padding: 0.65rem;
    margin: 0 0 0.65rem;
    font-size: 0.85rem;
    line-height: 1.4;
  }

  .actions {
    display: flex;
    gap: 0.5rem;
  }

  .approve-btn, .dismiss-btn {
    padding: 0.45rem 0.85rem;
    border-radius: 6px;
    cursor: pointer;
    font-size: 0.8rem;
    border: 1px solid transparent;
  }

  .approve-btn {
    background: #0a3a2a;
    border-color: #00ff88;
    color: #00ff88;
  }

  .dismiss-btn {
    background: #2a2a3a;
    border-color: #3a3a5c;
    color: #c0c0d0;
  }

  .approve-btn:disabled, .dismiss-btn:disabled {
    opacity: 0.5;
    cursor: not-allowed;
  }

  .error { color: #ff6666; font-size: 0.85rem; }
  .status { color: #66ff99; font-size: 0.85rem; }
</style>
