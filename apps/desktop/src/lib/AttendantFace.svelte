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
  import { onMount } from 'svelte'
  import { invoke } from '@tauri-apps/api/tauri'
  import { convertFileSrc } from '@tauri-apps/api/tauri'

  let canvas
  let ctx
  let animationId
  let packet = null
  let pollTimer

  let atlasImage = null
  let loadedAtlasPath = ''
  let speakingOverride = false
  let listeningOverride = false
  let lipSyncFrames = []
  let speechElapsedMs = 0
  let speechAnimId = null

  onMount(() => {
    ctx = canvas.getContext('2d')
    pollTimer = setInterval(async () => {
      try {
        packet = await invoke('get_avatar_packet')
      } catch (_) { /* ignore */ }
    }, 33)
    animate()
    return () => {
      clearInterval(pollTimer)
      cancelAnimationFrame(animationId)
    }
  })

  export function applyResponse(resp) {
    if (resp?.avatar_packet) {
      packet = resp.avatar_packet
      maybeLoadAtlas(resp.avatar_packet)
    }
    if (resp?.lip_sync_frames) {
      lipSyncFrames = Array.isArray(resp.lip_sync_frames) ? resp.lip_sync_frames : []
    }
  }

  export function applyPacket(p) {
    if (!p) return
    packet = p
    maybeLoadAtlas(p)
  }

  export async function refresh() {
    try {
      packet = await invoke('get_avatar_packet')
      maybeLoadAtlas(packet)
    } catch (_) { /* ignore */ }
  }

  export function setSpeakingActive(active) {
    speakingOverride = active
    if (!active) {
      speechElapsedMs = 0
      lipSyncFrames = []
      if (speechAnimId) cancelAnimationFrame(speechAnimId)
      speechAnimId = null
    }
  }

  /** Play TTS WAV and drive mouth from viseme timeline synced to audio element. */
  export function playSpeech(audioB64, frames) {
    lipSyncFrames = Array.isArray(frames) ? frames : []
    speakingOverride = true
    speechElapsedMs = 0

    return new Promise((resolve) => {
      if (!audioB64) {
        speakingOverride = false
        resolve()
        return
      }
      try {
        const binary = atob(audioB64)
        const bytes = new Uint8Array(binary.length)
        for (let i = 0; i < binary.length; i++) bytes[i] = binary.charCodeAt(i)
        const blob = new Blob([bytes], { type: 'audio/wav' })
        const url = URL.createObjectURL(blob)
        const audio = new Audio(url)

        const tick = () => {
          speechElapsedMs = audio.currentTime * 1000
          speechAnimId = requestAnimationFrame(tick)
        }

        audio.onplay = () => {
          speechAnimId = requestAnimationFrame(tick)
        }
        audio.onended = () => {
          URL.revokeObjectURL(url)
          if (speechAnimId) cancelAnimationFrame(speechAnimId)
          speechAnimId = null
          speakingOverride = false
          speechElapsedMs = 0
          resolve()
        }
        audio.onerror = () => {
          URL.revokeObjectURL(url)
          speakingOverride = false
          resolve()
        }
        audio.play().catch(() => {
          URL.revokeObjectURL(url)
          speakingOverride = false
          resolve()
        })
      } catch {
        speakingOverride = false
        resolve()
      }
    })
  }

  export function setListeningActive(active) {
    listeningOverride = active
  }

  async function maybeLoadAtlas(p) {
    const path = p?.atlas?.path
    if (!path || path === loadedAtlasPath) return
    loadedAtlasPath = path
    atlasImage = null
    try {
      const img = new Image()
      img.src = convertFileSrc(path)
      await new Promise((resolve, reject) => {
        img.onload = resolve
        img.onerror = reject
      })
      atlasImage = img
    } catch {
      atlasImage = null
      loadedAtlasPath = ''
    }
  }

  $: if (packet?.atlas?.path) {
    maybeLoadAtlas(packet)
  }

  function effectiveState(p) {
    if (speakingOverride) return 'speaking'
    if (listeningOverride) return 'listening'
    return p?.state ?? 'idle'
  }

  /** Prefer audio-synced visemes during TTS; fall back to backend packet mouth. */
  function resolveMouthOpenness(p, state) {
    if (speakingOverride && lipSyncFrames.length > 0) {
      const frame = lipSyncFrames.find((f) =>
        speechElapsedMs >= f.timestamp_ms &&
        speechElapsedMs < f.timestamp_ms + f.duration_ms
      )
      if (frame) {
        return visemeToOpenness(frame.viseme, frame.intensity ?? 1)
      }
    }

    const packetOpen = p?.mouth?.openness ?? 0
    if (p?.lip_sync?.active_frame && packetOpen > 0) {
      return packetOpen
    }
    if (state === 'speaking' && packetOpen < 0.08) {
      return 0.25 + Math.sin(Date.now() / 90) * 0.15
    }
    return packetOpen
  }

  function visemeToOpenness(viseme, intensity) {
    const v = typeof viseme === 'string' ? viseme.toLowerCase() : ''
    const base = {
      silence: 0.05,
      sil: 0.05,
      aa: 0.85,
      ae_ah: 0.75,
      iy: 0.45,
      uw: 0.55,
      eh_ay: 0.65,
      p_b_m: 0.15,
    }
    const key = v.replace(/[^a-z_]/g, '')
    const open = base[key] ?? 0.5
    return open * Math.min(1, Math.max(0.2, intensity))
  }

  function drawFacialFeatures(cx, cy, p, state) {
    const eyeOpen = p?.eyes?.openness ?? 1.0
    const isBlinking = p?.eyes?.is_blinking
    const eyeH = 12 * (isBlinking ? 0.1 : eyeOpen)
    const gazeX = (p?.eyes?.gaze_x ?? 0) * 18
    const gazeY = (p?.eyes?.gaze_y ?? 0) * 12

    ctx.fillStyle = '#2a1a0a'
    ctx.beginPath()
    ctx.ellipse(cx - 28 + gazeX, cy - 22 + gazeY, 10, eyeH, 0, 0, Math.PI * 2)
    ctx.ellipse(cx + 28 + gazeX, cy - 22 + gazeY, 10, eyeH, 0, 0, Math.PI * 2)
    ctx.fill()

    if (eyeH > 5) {
      ctx.fillStyle = '#fff'
      ctx.beginPath()
      ctx.arc(cx - 24 + gazeX, cy - 26 + gazeY, 4, 0, Math.PI * 2)
      ctx.arc(cx + 32 + gazeX, cy - 26 + gazeY, 4, 0, Math.PI * 2)
      ctx.fill()
    }

    const emotion = p?.emotion ?? 'Neutral'
    const deform = p?.rig?.deform ?? {}
    const browLift = ((deform.brow_left_lift ?? 0) + (deform.brow_right_lift ?? 0)) * 8
    const browOffset = emotion === 'Concerned' ? -5 : emotion === 'Happy' ? 3 : 0
    ctx.strokeStyle = '#5a3a2a'
    ctx.lineWidth = 3
    ctx.beginPath()
    ctx.moveTo(cx - 45, cy - 42 + browOffset + browLift)
    ctx.quadraticCurveTo(cx - 28, cy - 48 + browOffset + browLift, cx - 12, cy - 42 + browOffset + browLift)
    ctx.stroke()
    ctx.beginPath()
    ctx.moveTo(cx + 12, cy - 42 + browOffset + browLift)
    ctx.quadraticCurveTo(cx + 28, cy - 48 + browOffset + browLift, cx + 45, cy - 42 + browOffset + browLift)
    ctx.stroke()

    let mouthOpen = resolveMouthOpenness(p, state)
    const mouthW = 28 + mouthOpen * 18 + (p?.mouth?.width ?? 0.45) * 10
    const mouthH = 4 + mouthOpen * 16 + (deform.jaw_offset ?? 0) * 20

    ctx.fillStyle = '#5a3a2a'
    ctx.beginPath()
    ctx.ellipse(cx, cy + 38, mouthW, mouthH, 0, 0, Math.PI * 2)
    ctx.fill()

    if (mouthOpen > 0.3) {
      ctx.fillStyle = '#8a1a2a'
      ctx.beginPath()
      ctx.ellipse(cx, cy + 40, mouthW * 0.65, mouthH * 0.65, 0, 0, Math.PI * 2)
      ctx.fill()
    } else if (state !== 'speaking') {
      ctx.strokeStyle = '#5a3a2a'
      ctx.lineWidth = 2
      ctx.beginPath()
      ctx.arc(cx, cy + 30, 25, 0.2, Math.PI - 0.2)
      ctx.stroke()
    }

    if (p?.overlay) {
      ctx.fillStyle = 'rgba(255,200,0,0.6)'
      ctx.font = '24px sans-serif'
      ctx.fillText('✨', cx + 50, cy - 60)
    }
  }

  function drawProcedural(cx, cy, p, state) {
    const skinColor = p?.skin?.includes('cyber') ? '#c8b0e0' : '#e8c4a0'
    ctx.fillStyle = skinColor
    ctx.beginPath()
    ctx.ellipse(cx, cy, 85, 105, 0, 0, Math.PI * 2)
    ctx.fill()
    drawFacialFeatures(cx, cy, p, state)
  }

  function drawAtlas(cx, cy, p, state) {
    const aw = p?.atlas?.width || atlasImage.width
    const ah = p?.atlas?.height || atlasImage.height
    const headTilt = (p?.head_tilt ?? 0) * (Math.PI / 180)
    const scale = Math.min(200 / aw, 240 / ah) * 2

    ctx.save()
    ctx.translate(cx, cy)
    ctx.rotate(headTilt * 0.015)
    const root = p?.rig?.bones?.root
    if (root) {
      ctx.translate(root[0] * 40, root[1] * 40)
    }
    ctx.drawImage(atlasImage, -aw * scale / 2, -ah * scale / 2, aw * scale, ah * scale)
    ctx.restore()

    // Lip sync + eyes on top of atlas (viseme-driven mouth from packet)
    drawFacialFeatures(cx, cy, p, state)
  }

  function animate() {
    ctx.clearRect(0, 0, canvas.width, canvas.height)

    const cx = canvas.width / 2
    const breath = packet?.breathing ?? Math.sin(Date.now() / 1000) * 3
    const cy = canvas.height / 2 + breath
    const state = effectiveState(packet)

    const gradient = ctx.createRadialGradient(cx, cy, 60, cx, cy, 140)
    gradient.addColorStop(0, 'rgba(100, 100, 200, 0.15)')
    gradient.addColorStop(1, 'rgba(0, 0, 0, 0)')
    ctx.fillStyle = gradient
    ctx.fillRect(0, 0, canvas.width, canvas.height)

    const useAtlas = atlasImage && packet?.atlas?.path
    if (useAtlas) {
      drawAtlas(cx, cy, packet, state)
    } else {
      drawProcedural(cx, cy, packet, state)
    }

    if (state === 'listening') {
      ctx.strokeStyle = 'rgba(0, 255, 136, 0.5)'
      ctx.lineWidth = 3
      ctx.beginPath()
      ctx.arc(cx, cy, 115, 0, Math.PI * 2)
      ctx.stroke()
    }

    animationId = requestAnimationFrame(animate)
  }
</script>

<canvas bind:this={canvas} width={400} height={400}></canvas>

<style>
  canvas {
    border-radius: 50%;
    box-shadow: 0 0 80px rgba(100, 100, 200, 0.25), 0 0 20px rgba(0, 0, 0, 0.5);
  }
</style>
