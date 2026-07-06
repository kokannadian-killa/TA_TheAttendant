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

  export let currentMemberId = ''
  export let familyRole = 'Parent'

  let members = []
  let switching = false
  let error = ''

  async function loadMembers() {
    try {
      members = await invoke('list_family_members')
    } catch (e) {
      error = String(e)
    }
  }

  async function onSwitch(event) {
    const memberId = event.target.value
    if (!memberId || memberId === currentMemberId) return

    switching = true
    error = ''
    try {
      const result = await invoke('switch_family_member', { memberId })
      currentMemberId = result.member_id
      familyRole = result.role
      dispatch('switched', result)
    } catch (e) {
      error = String(e)
      event.target.value = currentMemberId
    } finally {
      switching = false
    }
  }

  loadMembers()
</script>

<div class="role-switcher" title="Switch household member (writes member_id to device config)">
  <label for="member-select">Role</label>
  <select
    id="member-select"
    disabled={switching || members.length === 0}
    value={currentMemberId}
    on:change={onSwitch}
  >
    {#if members.length === 0}
      <option value="">Loading…</option>
    {:else}
      {#each members as member}
        <option value={member.id}>
          {member.name} · {member.attendant} ({member.role})
        </option>
      {/each}
    {/if}
  </select>
  {#if switching}
    <span class="switching">Switching…</span>
  {/if}
  {#if error}
    <span class="error" title={error}>!</span>
  {/if}
</div>

<style>
  .role-switcher {
    display: flex;
    align-items: center;
    gap: 0.35rem;
    font-size: 0.72rem;
  }

  label {
    color: #6a6a8a;
    text-transform: uppercase;
    letter-spacing: 0.04em;
  }

  select {
    background: #1a1a2e;
    border: 1px solid #3a3a5c;
    color: #e0e0e0;
    border-radius: 6px;
    padding: 0.2rem 0.4rem;
    font-size: 0.72rem;
    max-width: 11rem;
  }

  select:disabled {
    opacity: 0.6;
  }

  .switching {
    color: #8a8aaa;
    font-size: 0.68rem;
  }

  .error {
    color: #ff6666;
    font-weight: 700;
    cursor: help;
  }
</style>
