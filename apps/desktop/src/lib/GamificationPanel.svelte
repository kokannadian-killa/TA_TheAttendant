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
  import { createEventDispatcher } from 'svelte'

  const dispatch = createEventDispatcher()

  let loading = true
  let error = ''
  let status = ''
  let completing = null
  let fetchingEmail = false
  let emailResult = null
  let data = {
    points: 0,
    streak_days: 0,
    quests: [],
    leaderboard: [],
    crew_battle: null
  }

  async function loadGamification() {
    loading = true
    error = ''
    try {
      data = await invoke('get_gamification_leaderboard')
      if (data.points != null) {
        dispatch('pointsUpdate', { points: data.points })
        window.dispatchEvent(new CustomEvent('ta-gamification', { detail: { points: data.points } }))
      }
    } catch (e) {
      error = String(e)
    } finally {
      loading = false
    }
  }

  async function completeQuest(questId) {
    completing = questId
    error = ''
    status = ''
    try {
      const resp = await invoke('complete_quest', { questId })
      if (resp.gamification?.points != null) {
        dispatch('pointsUpdate', { points: resp.gamification.points })
        window.dispatchEvent(new CustomEvent('ta-gamification', {
          detail: resp.gamification
        }))
      }
      if (resp.gamification_update?.celebration_line) {
        status = resp.gamification_update.celebration_line
      } else if (resp.text) {
        status = resp.text
      }
      await loadGamification()
    } catch (e) {
      error = String(e)
    } finally {
      completing = null
    }
  }

  async function fetchEmails() {
    fetchingEmail = true
    error = ''
    status = ''
    emailResult = null
    try {
      emailResult = await invoke('fetch_email_batch')
      status = emailResult.summary ?? `Processed ${emailResult.email_count ?? 0} emails.`
    } catch (e) {
      error = String(e)
    } finally {
      fetchingEmail = false
    }
  }

  loadGamification()
</script>

<div class="game-panel">
  <div class="game-header">
    <h2>⭐ Family Base Points</h2>
    <p class="subtitle">Quests, streaks, and crew rivalry — all local, no leaderboard servers.</p>
    <button class="refresh-btn" disabled={loading} on:click={loadGamification}>
      {loading ? 'Refreshing…' : 'Refresh'}
    </button>
  </div>

  {#if loading}
    <p class="hint">Loading gamification…</p>
  {:else if error}
    <p class="error">{error}</p>
  {:else}
    <div class="stats-row">
      <div class="stat">
        <span class="label">Base Points</span>
        <span class="value points">{data.points}</span>
      </div>
      <div class="stat">
        <span class="label">Streak</span>
        <span class="value streak">{data.streak_days} days</span>
      </div>
    </div>

    <section class="card">
      <h3>Daily quests</h3>
      {#if data.quests?.length === 0}
        <p class="hint">No quests for this role — use the <strong>Role</strong> dropdown in the status bar (Sprout/Vex) or set <code>member_id</code> in device config.</p>
      {:else}
        <ul class="quest-list">
          {#each data.quests as quest}
            <li class:done={quest.completed}>
              <div class="quest-info">
                <strong>{quest.title}</strong>
                <span class="pts">+{quest.points} BP</span>
              </div>
              {#if !quest.completed}
                <button
                  class="quest-btn"
                  disabled={completing === quest.id}
                  on:click={() => completeQuest(quest.id)}
                >
                  {completing === quest.id ? '…' : 'Complete'}
                </button>
              {:else}
                <span class="done-badge">Done</span>
              {/if}
            </li>
          {/each}
        </ul>
      {/if}
    </section>

    <section class="card">
      <h3>Leaderboard</h3>
      <p class="hint">Household mesh snapshot — peers sync when estate is online.</p>
      <table class="leaderboard">
        <thead>
          <tr>
            <th>#</th>
            <th>Name</th>
            <th>BP</th>
            <th>Streak</th>
          </tr>
        </thead>
        <tbody>
          {#each data.leaderboard ?? [] as row}
            <tr class:self={row.is_self}>
              <td>{row.rank}</td>
              <td>{row.display_name}{row.is_self ? ' (you)' : ''}</td>
              <td>{row.base_points}</td>
              <td>{row.streak_days}d</td>
            </tr>
          {/each}
        </tbody>
      </table>
    </section>

    {#if data.crew_battle}
      <section class="card battle">
        <h3>Crew battle</h3>
        <p class="rival">vs {data.crew_battle.rival_family}</p>
        <div class="battle-scores">
          <div class="score us">
            <span class="label">Our crew</span>
            <span class="value">{data.crew_battle.our_score}</span>
          </div>
          <span class="vs">VS</span>
          <div class="score them">
            <span class="label">Rival</span>
            <span class="value">{data.crew_battle.rival_score}</span>
          </div>
        </div>
        <p class="hint">Streak bonus: +{data.crew_battle.streak_bonus} applied locally.</p>
      </section>
    {/if}

    <section class="card email-card">
      <h3>Email batch</h3>
      <p class="hint">
        Pull unseen IMAP via <code>~/.ta/email.toml</code> → calendar hints land in scheduler memory.
      </p>
      <button class="secondary-btn" disabled={fetchingEmail} on:click={fetchEmails}>
        {fetchingEmail ? 'Fetching…' : 'Fetch email batch'}
      </button>

      {#if emailResult}
        <div class="email-result">
          <p class="email-summary">{emailResult.summary}</p>
          <p class="email-meta">
            {emailResult.email_count ?? 0} email(s) · {emailResult.event_count ?? 0} calendar hint(s)
          </p>
          {#if emailResult.subjects?.length}
            <ul class="subject-list">
              {#each emailResult.subjects as subject}
                <li>{subject}</li>
              {/each}
            </ul>
          {/if}
          {#if emailResult.events?.length}
            <h4>Calendar hints</h4>
            <ul class="hint-list">
              {#each emailResult.events as event}
                <li>
                  <strong>{event.summary}</strong>
                  <span class="source">{event.source}</span>
                </li>
              {/each}
            </ul>
          {/if}
        </div>
      {/if}
    </section>

    {#if status}
      <p class="status">{status}</p>
    {/if}
  {/if}
</div>

<style>
  .game-panel {
    padding: 1rem;
    color: #e0e0e0;
    overflow-y: auto;
    flex: 1;
  }

  .game-header {
    margin-bottom: 1rem;
    display: flex;
    flex-wrap: wrap;
    align-items: flex-start;
    gap: 0.5rem;
  }

  .game-header h2 {
    flex: 1 1 100%;
    margin: 0 0 0.35rem;
  }

  h2, h3, h4 {
    margin: 0 0 0.35rem;
  }

  .subtitle, .hint {
    color: #8a8aaa;
    font-size: 0.82rem;
    margin: 0 0 0.5rem;
  }

  .hint code { color: #a0c0ff; font-size: 0.75rem; }

  .refresh-btn {
    background: #2a2a3a;
    border: 1px solid #3a3a5c;
    color: #c0c0d0;
    padding: 0.35rem 0.75rem;
    border-radius: 6px;
    cursor: pointer;
    font-size: 0.78rem;
  }

  .stats-row {
    display: flex;
    gap: 1rem;
    margin-bottom: 1rem;
  }

  .stat {
    flex: 1;
    background: #1a1a2e;
    border: 1px solid #2a2a3a;
    border-radius: 8px;
    padding: 0.75rem;
    display: flex;
    flex-direction: column;
    gap: 0.25rem;
  }

  .label { font-size: 0.75rem; color: #8a8aaa; }
  .value { font-size: 1.4rem; font-weight: 700; }
  .value.points { color: #ffcc00; }
  .value.streak { color: #00ff88; font-size: 1.1rem; }

  .card {
    background: #12121a;
    border: 1px solid #2a2a3a;
    border-radius: 10px;
    padding: 0.85rem;
    margin-bottom: 0.85rem;
  }

  .quest-list {
    list-style: none;
    padding: 0;
    margin: 0;
  }

  .quest-list li {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 0.5rem;
    padding: 0.5rem 0;
    border-bottom: 1px solid #2a2a3a;
    font-size: 0.85rem;
  }

  .quest-list li:last-child { border-bottom: none; }
  .quest-list li.done { opacity: 0.65; }

  .quest-info { display: flex; flex-direction: column; gap: 0.15rem; }
  .pts { color: #ffcc00; font-size: 0.75rem; }

  .quest-btn, .secondary-btn {
    background: #2a2a3a;
    border: 1px solid #3a3a5c;
    color: #e0e0e0;
    padding: 0.35rem 0.75rem;
    border-radius: 6px;
    cursor: pointer;
    font-size: 0.8rem;
    white-space: nowrap;
  }

  .quest-btn:disabled, .secondary-btn:disabled {
    opacity: 0.5;
    cursor: not-allowed;
  }

  .done-badge {
    font-size: 0.75rem;
    color: #00ff88;
    font-weight: 600;
  }

  .leaderboard {
    width: 100%;
    border-collapse: collapse;
    font-size: 0.8rem;
  }

  .leaderboard th {
    text-align: left;
    color: #8a8aaa;
    font-weight: 500;
    padding: 0.35rem 0.25rem;
    border-bottom: 1px solid #2a2a3a;
  }

  .leaderboard td {
    padding: 0.4rem 0.25rem;
    border-bottom: 1px solid #1a1a2e;
  }

  .leaderboard tr.self td {
    color: #00ff88;
    font-weight: 600;
  }

  .battle-scores {
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 1rem;
    margin: 0.75rem 0;
  }

  .score {
    text-align: center;
    flex: 1;
    background: #1a1a2e;
    border-radius: 8px;
    padding: 0.75rem;
  }

  .score.us .value { color: #00ff88; }
  .score.them .value { color: #ff8888; }
  .score .value { display: block; font-size: 1.5rem; font-weight: 700; }
  .vs { color: #6a6a8a; font-weight: 700; }
  .rival { color: #c0c0d0; font-size: 0.9rem; margin: 0; }

  .email-result {
    margin-top: 0.75rem;
    padding-top: 0.75rem;
    border-top: 1px solid #2a2a3a;
  }

  .email-summary {
    color: #66ff99;
    font-size: 0.85rem;
    margin: 0 0 0.35rem;
  }

  .email-meta {
    color: #8a8aaa;
    font-size: 0.78rem;
    margin: 0 0 0.5rem;
  }

  .subject-list, .hint-list {
    list-style: none;
    padding: 0;
    margin: 0;
    font-size: 0.82rem;
  }

  .subject-list li, .hint-list li {
    background: #1a1a2e;
    border: 1px solid #2a2a3a;
    border-radius: 6px;
    padding: 0.45rem 0.6rem;
    margin-bottom: 0.35rem;
  }

  .hint-list li {
    display: flex;
    flex-direction: column;
    gap: 0.15rem;
  }

  .source {
    color: #8a8aaa;
    font-size: 0.72rem;
  }

  .error { color: #ff6666; font-size: 0.85rem; }
  .status { color: #66ff99; font-size: 0.85rem; margin-top: 0.5rem; }
</style>
