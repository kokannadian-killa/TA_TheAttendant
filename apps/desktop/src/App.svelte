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
  import AttendantFace from './lib/AttendantFace.svelte'
  import ChatPanel from './lib/ChatPanel.svelte'
  import StatusBar from './lib/StatusBar.svelte'
  import ModulePanel from './lib/ModulePanel.svelte'
  import StorePanel from './lib/StorePanel.svelte'
  import PairingPanel from './lib/PairingPanel.svelte'
  import CrewVisitPanel from './lib/CrewVisitPanel.svelte'
  import SecurityPanel from './lib/SecurityPanel.svelte'
  import BaseTreatyPanel from './lib/BaseTreatyPanel.svelte'
  import GamificationPanel from './lib/GamificationPanel.svelte'
  import CoverAgentPanel from './lib/CoverAgentPanel.svelte'

  let userName = 'Commander'
  let status = 'Connecting to local Estate...'
  let basePoints = 0
  let activeTab = 'chat'
  let familyRole = 'Parent'
  let memberId = 'sable'
  let attendantName = 'T.A.'
  let isTeen = false
  let isKidOrTeen = false
  let attendantFace

  async function checkStatus() {
    status = await invoke('get_attendant_status')
    const bp = await invoke('get_base_points')
    basePoints = bp.points ?? 0
    try {
      const profile = await invoke('get_device_profile')
      familyRole = profile.role ?? 'Parent'
      memberId = profile.member_id ?? memberId
      userName = profile.name ?? userName
      attendantName = profile.attendant_name ?? attendantName
      isTeen = familyRole === 'Teen'
      isKidOrTeen = familyRole === 'Child' || familyRole === 'Teen'
    } catch (_) {
      try {
        familyRole = await invoke('get_family_role')
        isTeen = familyRole === 'Teen'
        isKidOrTeen = familyRole === 'Child' || familyRole === 'Teen'
      } catch {
        isTeen = false
        isKidOrTeen = false
      }
    }
  }

  function onGamificationPoints(event) {
    if (event.detail?.points != null) {
      basePoints = event.detail.points
    }
  }

  function onChatPointsUpdate(detail) {
    if (detail?.points != null) {
      basePoints = detail.points
    }
  }

  function applyGamification(resp) {
    if (resp?.gamification?.points != null) {
      basePoints = resp.gamification.points
    }
  }

  function appendBriefToChat(resp, label) {
    if (!resp?.text) return
    chatPanel?.addMessage?.({ from: 'ta', text: resp.text })
    if (resp.gamification_update?.celebration_line) {
      chatPanel?.addMessage?.({
        from: 'ta',
        text: `⭐ ${resp.gamification_update.celebration_line}`
      })
    }
  }

  let chatPanel

  async function onSpeakResponse(resp) {
    if (attendantFace?.playSpeech) {
      await attendantFace.playSpeech(resp.audio_b64, resp.lip_sync_frames)
    }
  }

  async function doMorningBrief() {
    const resp = await invoke('trigger_morning_brief')
    status = 'Morning SitRep delivered!'
    applyGamification(resp)
    onChatResponse(resp)
    appendBriefToChat(resp, 'Morning Brief')
    if (resp.audio_b64) {
      onSpeakingStart()
      await attendantFace?.playSpeech?.(resp.audio_b64, resp.lip_sync_frames)
      onSpeakingEnd()
    }
  }

  async function doEveningDebrief() {
    const resp = await invoke('trigger_evening_debrief')
    status = 'Evening debrief ready.'
    applyGamification(resp)
    onChatResponse(resp)
    appendBriefToChat(resp, 'Evening Debrief')
    if (resp.audio_b64) {
      onSpeakingStart()
      await attendantFace?.playSpeech?.(resp.audio_b64, resp.lip_sync_frames)
      onSpeakingEnd()
    }
  }

  function onStoreSkinApplied(event) {
    const { packet } = event.detail
    if (packet) {
      attendantFace?.applyPacket?.(packet)
    } else {
      attendantFace?.refresh?.()
    }
    status = `Avatar skin updated.`
  }

  function playMorningAudio(b64) {
    return new Promise((resolve) => {
      try {
        const binary = atob(b64)
        const bytes = new Uint8Array(binary.length)
        for (let i = 0; i < binary.length; i++) bytes[i] = binary.charCodeAt(i)
        const blob = new Blob([bytes], { type: 'audio/wav' })
        const url = URL.createObjectURL(blob)
        const audio = new Audio(url)
        audio.onended = () => { URL.revokeObjectURL(url); resolve() }
        audio.onerror = () => resolve()
        audio.play().catch(() => resolve())
      } catch {
        resolve()
      }
    })
  }

  async function releaseHounds() {
    await invoke('release_the_hounds', { message: 'Leave for school in 5 minutes!' })
    status = 'Hounds released!'
  }

  function onChatResponse(resp) {
    attendantFace?.applyResponse(resp)
  }

  function onSpeakingStart() {
    attendantFace?.setSpeakingActive(true)
  }

  function onSpeakingEnd() {
    attendantFace?.setSpeakingActive(false)
  }

  function onListeningStart() {
    attendantFace?.setListeningActive(true)
  }

  function onListeningEnd() {
    attendantFace?.setListeningActive(false)
  }

  function onRoleSwitched(event) {
    const result = event.detail
    if (!result) return
    memberId = result.member_id ?? memberId
    userName = result.name ?? userName
    attendantName = result.attendant_name ?? attendantName
    familyRole = result.role ?? familyRole
    isTeen = familyRole === 'Teen'
    isKidOrTeen = familyRole === 'Child' || familyRole === 'Teen'
    status = result.message ?? `Switched to ${userName} (${familyRole})`
    if (isTeen) {
      activeTab = 'cover'
    } else if (isKidOrTeen) {
      activeTab = 'family'
    } else if (activeTab === 'cover' || activeTab === 'family') {
      activeTab = 'chat'
    }
    checkStatus()
    attendantFace?.refresh?.()
  }

  checkStatus()

  if (typeof window !== 'undefined') {
    window.addEventListener('ta-gamification', (e) => {
      if (e.detail?.points != null) basePoints = e.detail.points
    })
  }
</script>

<main class="container">
  <StatusBar
    {status}
    {basePoints}
    {familyRole}
    {userName}
    {attendantName}
    {memberId}
    on:roleSwitched={onRoleSwitched}
  />

  <div class="main-layout">
    <div class="avatar-section">
      <AttendantFace bind:this={attendantFace} />
      <div class="quick-actions">
        <button on:click={doMorningBrief}>🌅 Morning Brief</button>
        <button on:click={doEveningDebrief}>🌙 Evening Debrief</button>
        <button on:click={releaseHounds}>📢 Release the Hounds</button>
      </div>
    </div>

    <div class="chat-section">
      <div class="tab-bar">
        <button class:active={activeTab === 'chat'} on:click={() => activeTab = 'chat'}>Chat</button>
        <button class:active={activeTab === 'store'} on:click={() => activeTab = 'store'}>Store</button>
        <button class:active={activeTab === 'modules'} on:click={() => activeTab = 'modules'}>Jeeves</button>
        <button class:active={activeTab === 'pair'} on:click={() => activeTab = 'pair'}>Pair</button>
        <button class:active={activeTab === 'crew'} on:click={() => activeTab = 'crew'}>Crew</button>
        <button class:active={activeTab === 'treaty'} on:click={() => activeTab = 'treaty'}>Treaty</button>
        {#if isKidOrTeen}
          <button class:active={activeTab === 'family'} on:click={() => activeTab = 'family'}>Family</button>
        {/if}
        {#if isTeen}
          <button class:active={activeTab === 'cover'} on:click={() => activeTab = 'cover'}>Cover</button>
        {/if}
        <button class:active={activeTab === 'security'} on:click={() => activeTab = 'security'}>Security</button>
      </div>
      <div class="tab-content">
        {#if activeTab === 'chat'}
          <ChatPanel
            bind:this={chatPanel}
            onResponse={onChatResponse}
            onPointsUpdate={onChatPointsUpdate}
            onSpeakingStart={onSpeakingStart}
            onSpeakingEnd={onSpeakingEnd}
            onListeningStart={onListeningStart}
            onListeningEnd={onListeningEnd}
            onSpeakResponse={onSpeakResponse}
          />
        {:else if activeTab === 'store'}
          <StorePanel on:skinApplied={onStoreSkinApplied} />
        {:else if activeTab === 'pair'}
          <PairingPanel />
        {:else if activeTab === 'crew'}
          <CrewVisitPanel />
        {:else if activeTab === 'treaty'}
          <BaseTreatyPanel />
        {:else if activeTab === 'family' && isKidOrTeen}
          <GamificationPanel on:pointsUpdate={onGamificationPoints} />
        {:else if activeTab === 'cover' && isTeen}
          <CoverAgentPanel />
        {:else if activeTab === 'security'}
          <SecurityPanel />
        {:else}
          <ModulePanel />
        {/if}
      </div>
    </div>
  </div>
</main>

<style>
  :global(body) {
    margin: 0;
    background: #0a0a0f;
    color: #e0e0e0;
    font-family: 'Segoe UI', system-ui, sans-serif;
    overflow: hidden;
  }

  .container {
    display: flex;
    flex-direction: column;
    height: 100vh;
  }

  .main-layout {
    display: flex;
    flex: 1;
    overflow: hidden;
  }

  .avatar-section {
    flex: 1;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    background: radial-gradient(circle at center, #1a1a2e 0%, #0a0a0f 100%);
    padding: 2rem;
    gap: 1.5rem;
  }

  .quick-actions {
    display: flex;
    gap: 0.75rem;
    flex-wrap: wrap;
    justify-content: center;
  }

  .quick-actions button {
    background: #2a2a3a;
    border: 1px solid #3a3a5c;
    color: #e0e0e0;
    padding: 0.6rem 1.2rem;
    border-radius: 8px;
    cursor: pointer;
    font-size: 0.9rem;
    transition: all 0.2s;
  }

  .quick-actions button:hover {
    background: #3a3a5c;
    border-color: #5a5a8c;
  }

  .chat-section {
    width: 420px;
    background: #12121a;
    border-left: 1px solid #2a2a3a;
    display: flex;
    flex-direction: column;
    min-height: 0;
    overflow: hidden;
  }

  .tab-bar {
    display: flex;
    border-bottom: 1px solid #2a2a3a;
    flex-shrink: 0;
    flex-wrap: wrap;
  }

  .tab-content {
    flex: 1;
    min-height: 0;
    overflow: hidden;
    display: flex;
    flex-direction: column;
  }

  .tab-bar button {
    flex: 1 1 auto;
    min-width: 3.5rem;
    background: transparent;
    border: none;
    color: #8a8aaa;
    padding: 0.75rem 0.25rem;
    cursor: pointer;
    font-size: 0.72rem;
    border-bottom: 2px solid transparent;
  }

  .tab-bar button.active {
    color: #e0e0e0;
    border-bottom-color: #00ff88;
  }

  .tab-bar button:hover {
    color: #c0c0d0;
  }
</style>
