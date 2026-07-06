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
  import { onMount, onDestroy } from 'svelte'

  export let onResponse = () => {}
  export let onSpeakingStart = () => {}
  export let onSpeakingEnd = () => {}
  export let onListeningStart = () => {}
  export let onListeningEnd = () => {}
  export let onPointsUpdate = () => {}
  /** Called with full ChatResponse when TTS should play (lip-sync aware). */
  export let onSpeakResponse = null

  const WELCOME = {
    from: 'ta',
    text: 'Good morning! I am T.A., your personal Attendant. How may I serve you today?'
  }

  let messages = [WELCOME]
  let inputText = ''
  let isListening = false
  let isSending = false
  let pttActive = false
  let familyRole = 'Parent'
  let lastPoints = 0
  let gamifiesChat = false
  let voiceStatus = ''

  onMount(async () => {
    try {
      const history = await invoke('get_chat_history')
      if (history?.length) {
        messages = history
      }
    } catch (_) {
      /* first run — welcome message stays */
    }

    try {
      familyRole = await invoke('get_family_role')
      gamifiesChat = familyRole === 'Child' || familyRole === 'Teen'
      const bp = await invoke('get_base_points')
      lastPoints = bp.points ?? 0
    } catch (_) {
      gamifiesChat = false
    }

    try {
      const vs = await invoke('get_voice_pipeline_status')
      voiceStatus = vs.whisper_loaded && vs.piper_loaded
        ? 'Native voice ready'
        : vs.voice_native_build
          ? 'Voice models loading — check models/voice/'
          : 'Rebuild with TA_DEV_VOICE=1 for whisper + Piper'
    } catch (_) {
      voiceStatus = ''
    }

    window.addEventListener('keydown', onKeyDown)
    window.addEventListener('keyup', onKeyUp)
  })

  onDestroy(() => {
    window.removeEventListener('keydown', onKeyDown)
    window.removeEventListener('keyup', onKeyUp)
  })

  function isTypingTarget(el) {
    if (!el) return false
    const tag = el.tagName?.toLowerCase()
    return tag === 'input' || tag === 'textarea' || el.isContentEditable
  }

  async function onKeyDown(e) {
    if (e.code !== 'Space' || e.repeat || isTypingTarget(e.target)) return
    if (pttActive || isSending) return
    e.preventDefault()
    await beginPushToTalk()
  }

  async function onKeyUp(e) {
    if (e.code !== 'Space' || isTypingTarget(e.target)) return
    if (!pttActive) return
    e.preventDefault()
    await endPushToTalk()
  }

  function gamificationLine(resp) {
    const newPoints = resp.gamification?.points
    if (newPoints == null || !gamifiesChat) return null

    if (resp.gamification_update?.celebration_line) {
      return `⭐ ${resp.gamification_update.celebration_line}`
    }

    const delta = newPoints - lastPoints
    if (delta > 0) {
      return `⭐ +${delta} Base Points (total: ${newPoints})`
    }
    return null
  }

  async function deliverResponse(resp) {
    onResponse(resp)
    const pointsLine = gamificationLine(resp)
    if (pointsLine) {
      messages = [...messages, { from: 'gamification', text: pointsLine }]
    }
    if (resp.gamification?.points != null) {
      lastPoints = resp.gamification.points
      onPointsUpdate({ points: resp.gamification.points })
      window.dispatchEvent(new CustomEvent('ta-gamification', { detail: resp.gamification }))
    }
    if (resp.audio_b64) {
      onSpeakingStart()
      if (onSpeakResponse) {
        await onSpeakResponse(resp)
      }
      onSpeakingEnd()
    }
  }

  export function addMessage(msg) {
    messages = [...messages, msg]
  }

  async function sendMessage() {
    if (!inputText.trim() || isSending) return
    messages = [...messages, { from: 'user', text: inputText }]
    const text = inputText
    inputText = ''
    isSending = true

    try {
      const resp = await invoke('send_text_query', { text })
      messages = [...messages, { from: 'ta', text: resp.text }]
      await deliverResponse(resp)
    } catch (e) {
      messages = [...messages, { from: 'ta', text: `Error: ${e}` }]
    } finally {
      isSending = false
    }
  }

  async function beginPushToTalk() {
    if (isListening || isSending || pttActive) return
    pttActive = true
    isListening = true
    onListeningStart()
    try {
      await invoke('voice_ptt_begin')
    } catch (e) {
      pttActive = false
      isListening = false
      onListeningEnd()
      messages = [...messages, { from: 'ta', text: `Mic error: ${e}` }]
    }
  }

  async function endPushToTalk() {
    if (!pttActive) return
    pttActive = false
    isListening = false
    onListeningEnd()
    isSending = true

    try {
      const resp = await invoke('voice_ptt_end')
      messages = [...messages, { from: 'user', text: '🎤 (voice)' }]
      messages = [...messages, { from: 'ta', text: resp.text }]
      await deliverResponse(resp)
    } catch (e) {
      messages = [...messages, { from: 'ta', text: `Voice error: ${e}` }]
    } finally {
      isSending = false
    }
  }

  async function startVoice() {
    await beginPushToTalk()
    setTimeout(() => {
      if (pttActive) endPushToTalk()
    }, 3000)
  }
</script>

<div class="chat-panel">
  <div class="chat-header">
    <span class="ta-name">T.A.</span>
    <span class="status-dot online"></span>
    {#if voiceStatus}
      <span class="voice-hint" title={voiceStatus}>{voiceStatus}</span>
    {/if}
  </div>

  <div class="messages">
    {#each messages as msg}
      <div class="message {msg.from}">
        {msg.text}
      </div>
    {/each}
  </div>

  <div class="ptt-hint">
    Hold <kbd>Space</kbd> to speak · release to hear AURA respond
  </div>

  <div class="input-area">
    <button
      class="mic-btn {isListening ? 'recording' : ''}"
      on:click={startVoice}
      disabled={isSending}
      title="Hold Space or click for push-to-talk"
    >
      {isListening ? '🔴' : '🎤'}
    </button>
    <input
      type="text"
      placeholder="Ask T.A. anything..."
      bind:value={inputText}
      on:keypress={(e) => e.key === 'Enter' && sendMessage()}
      disabled={isSending}
    />
    <button class="send-btn" on:click={sendMessage} disabled={isSending}>➤</button>
  </div>
</div>

<style>
  .chat-panel {
    display: flex;
    flex-direction: column;
    flex: 1;
    min-height: 0;
    overflow: hidden;
  }

  .chat-header {
    padding: 1rem 1.5rem;
    border-bottom: 1px solid #2a2a3a;
    display: flex;
    align-items: center;
    gap: 0.5rem;
    flex-wrap: wrap;
  }

  .ta-name {
    font-weight: 600;
    font-size: 1.1rem;
  }

  .voice-hint {
    font-size: 0.7rem;
    color: #6a8a7a;
    margin-left: auto;
  }

  .status-dot {
    width: 8px;
    height: 8px;
    border-radius: 50%;
    background: #00ff88;
    box-shadow: 0 0 6px #00ff88;
  }

  .ptt-hint {
    flex-shrink: 0;
    text-align: center;
    font-size: 0.72rem;
    color: #6a6a8a;
    padding: 0.35rem 1rem;
    border-top: 1px solid #1a1a28;
  }

  .ptt-hint kbd {
    background: #2a2a3a;
    border: 1px solid #4a4a6a;
    border-radius: 4px;
    padding: 0.1rem 0.35rem;
    font-size: 0.7rem;
  }

  .messages {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    padding: 1rem;
    display: flex;
    flex-direction: column;
    gap: 0.75rem;
  }

  .message {
    padding: 0.75rem 1rem;
    border-radius: 14px;
    max-width: 85%;
    word-wrap: break-word;
    font-size: 0.9rem;
    line-height: 1.4;
  }

  .message.user {
    background: #3a3a5c;
    margin-left: auto;
    border-bottom-right-radius: 4px;
  }

  .message.ta {
    background: #1a2a1a;
    border: 1px solid #2a3a2a;
    border-bottom-left-radius: 4px;
  }

  .message.gamification {
    background: rgba(255, 204, 0, 0.08);
    border: 1px solid rgba(255, 204, 0, 0.25);
    color: #ffcc00;
    font-size: 0.82rem;
    align-self: center;
    max-width: 95%;
    text-align: center;
  }

  .input-area {
    display: flex;
    flex-shrink: 0;
    padding: 1rem;
    gap: 0.5rem;
    border-top: 1px solid #2a2a3a;
  }

  .input-area input {
    flex: 1;
    background: #1a1a2e;
    border: 1px solid #2a2a3a;
    color: #e0e0e0;
    padding: 0.75rem 1rem;
    border-radius: 24px;
    font-size: 0.95rem;
  }

  .mic-btn, .send-btn {
    width: 44px;
    height: 44px;
    border-radius: 50%;
    border: none;
    background: #3a3a5c;
    color: white;
    font-size: 18px;
    display: flex;
    align-items: center;
    justify-content: center;
    cursor: pointer;
  }

  .mic-btn.recording {
    background: #ff4444;
    animation: pulse 1s infinite;
  }

  @keyframes pulse {
    0%, 100% { transform: scale(1); }
    50% { transform: scale(1.1); }
  }

  .mic-btn:active, .send-btn:active {
    transform: scale(0.95);
  }
</style>
