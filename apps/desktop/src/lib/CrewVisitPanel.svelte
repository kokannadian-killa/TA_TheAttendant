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

  let visits = []
  let toFamily = ''
  let message = ''
  let loading = true
  let error = ''
  let status = ''

  async function loadVisits() {
    loading = true
    error = ''
    try {
      visits = await invoke('list_crew_visits')
    } catch (e) {
      error = String(e)
    } finally {
      loading = false
    }
  }

  async function sendVisit() {
    error = ''
    status = ''
    const family = toFamily.trim()
    const text = message.trim()
    if (!family || !text) {
      error = 'Target family and message are required.'
      return
    }
    try {
      status = await invoke('send_crew_visit', { toFamily: family, message: text })
      message = ''
      await loadVisits()
    } catch (e) {
      error = String(e)
    }
  }

  function formatTime(ts) {
    if (!ts) return ''
    return new Date(ts).toLocaleString()
  }

  loadVisits()
</script>

<div class="crew-panel">
  <h3>Crew Visits</h3>
  <p class="hint">
    Safe social stub — broadcasts <code>SyncPayload::CrewVisit</code> on the household mesh.
    Inbound visits from friends appear here once mesh handlers are wired.
  </p>

  {#if error}
    <p class="error">{error}</p>
  {/if}
  {#if status}
    <p class="status">{status}</p>
  {/if}

  <div class="send-form">
    <label>
      Friend's family ID
      <input bind:value={toFamily} placeholder="family-smith" />
    </label>
    <label>
      Message for their T.A.
      <textarea bind:value={message} rows="3" placeholder="Hey! Want to team up on the quest?" />
    </label>
    <button on:click={sendVisit}>Send Crew Visit</button>
  </div>

  <div class="visit-log">
    <h4>Visit log (local stub)</h4>
    {#if loading}
      <p class="hint">Loading…</p>
    {:else if visits.length === 0}
      <p class="hint">No crew visits yet.</p>
    {:else}
      <ul>
        {#each visits as visit}
          <li>
            <span class="dir">{visit.direction}</span>
            <strong>{visit.from_user}</strong>
            <span class="family">@{visit.from_family}</span>
            <p>{visit.message}</p>
            <time>{formatTime(visit.timestamp)}</time>
          </li>
        {/each}
      </ul>
    {/if}
  </div>
</div>

<style>
  .crew-panel {
    padding: 1rem;
    color: #e0e0e0;
    overflow-y: auto;
    flex: 1;
  }
  h3, h4 { margin: 0 0 0.5rem; }
  .hint {
    color: #8a8aaa;
    font-size: 0.85rem;
    margin: 0 0 0.75rem;
  }
  .hint code {
    font-size: 0.75rem;
    color: #a0c0ff;
  }
  .send-form {
    margin-bottom: 1.25rem;
    padding-bottom: 1rem;
    border-bottom: 1px solid #2a2a3a;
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
  button {
    background: #2a2a3a;
    border: 1px solid #3a3a5c;
    color: #e0e0e0;
    padding: 0.5rem 1rem;
    border-radius: 6px;
    cursor: pointer;
    font-size: 0.85rem;
  }
  button:hover { background: #3a3a5c; }
  .error { color: #ff6666; font-size: 0.85rem; }
  .status { color: #66ff99; font-size: 0.85rem; }
  ul {
    list-style: none;
    padding: 0;
    margin: 0;
  }
  li {
    background: #1a1a2e;
    border: 1px solid #2a2a3a;
    border-radius: 8px;
    padding: 0.75rem;
    margin-bottom: 0.5rem;
    font-size: 0.85rem;
  }
  li p { margin: 0.35rem 0; }
  .dir {
    text-transform: uppercase;
    font-size: 0.65rem;
    color: #00ff88;
    margin-right: 0.5rem;
  }
  .family { color: #8a8aaa; font-size: 0.75rem; margin-left: 0.35rem; }
  time { color: #6a6a8a; font-size: 0.7rem; }
</style>
