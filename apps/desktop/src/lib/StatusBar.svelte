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
  import RoleSwitcher from './RoleSwitcher.svelte'
  import { createEventDispatcher } from 'svelte'

  const dispatch = createEventDispatcher()

  export let status = 'Online'
  export let basePoints = 0
  export let familyRole = 'Parent'
  export let userName = ''
  export let attendantName = 'T.A.'
  export let memberId = ''

  function onRoleSwitched(event) {
    dispatch('roleSwitched', event.detail)
  }
</script>

<div class="status-bar">
  <div class="left">
    <span class="logo">🎩 {attendantName}</span>
    <span class="divider">|</span>
    {#if userName}
      <span class="user">{userName}</span>
      <span class="role-badge">{familyRole}</span>
    {/if}
    <RoleSwitcher currentMemberId={memberId} on:switched={onRoleSwitched} />
    <span class="divider">|</span>
    <span class="status">{status}</span>
  </div>
  <div class="right">
    <span class="points">⭐ Base Points: {basePoints}</span>
    <span class="serverless-badge">🔒 Zero-Server</span>
  </div>
</div>

<style>
  .status-bar {
    display: flex;
    justify-content: space-between;
    align-items: center;
    padding: 0.6rem 1.5rem;
    background: #0d0d15;
    border-bottom: 1px solid #2a2a3a;
    font-size: 0.85rem;
    gap: 0.5rem;
    flex-wrap: wrap;
  }

  .left, .right {
    display: flex;
    align-items: center;
    gap: 0.75rem;
    flex-wrap: wrap;
  }

  .logo {
    font-weight: 700;
    font-size: 1rem;
  }

  .user {
    color: #c0c0d0;
    font-size: 0.82rem;
  }

  .role-badge {
    background: rgba(90, 90, 140, 0.35);
    color: #a0a0c0;
    padding: 0.15rem 0.45rem;
    border-radius: 10px;
    font-size: 0.68rem;
    text-transform: uppercase;
    letter-spacing: 0.04em;
  }

  .divider {
    color: #3a3a5c;
  }

  .status {
    color: #00ff88;
    font-size: 0.78rem;
    max-width: 28rem;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .points {
    color: #ffcc00;
  }

  .serverless-badge {
    background: rgba(0, 255, 136, 0.1);
    color: #00ff88;
    padding: 0.2rem 0.6rem;
    border-radius: 12px;
    font-size: 0.75rem;
    border: 1px solid rgba(0, 255, 136, 0.3);
  }
</style>
