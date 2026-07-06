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

import { Geolocation } from '@capacitor/geolocation'

export const App = {
  render() {
    return `
      <div class="mobile-container">
        <div class="header">
          <span class="logo">🎩 T.A.</span>
          <span class="serverless">🔒 Local</span>
        </div>

        <div class="avatar-area">
          <canvas id="avatar-canvas" width="280" height="280"></canvas>
          <div class="status-badge">● Online</div>
          <div class="emotion-indicator" id="emotion">Listening...</div>
        </div>

        <div class="gamification-bar">
          <span class="streak">🔥 12 days</span>
          <span class="points">⭐ 1,240 BP</span>
        </div>

        <div class="chat-area">
          <div id="messages" class="messages"></div>
          <div class="input-row">
            <button id="red-btn" class="red-btn" title="Red Button Emergency">🚨</button>
            <button id="mic-btn" class="mic-btn">🎤</button>
            <input type="text" id="text-input" placeholder="Ask T.A. anything...">
            <button id="send-btn" class="send-btn">➤</button>
          </div>
        </div>
      </div>

      <style>
        .mobile-container {
          height: 100%;
          display: flex;
          flex-direction: column;
        }
        .header {
          display: flex;
          justify-content: space-between;
          align-items: center;
          padding: 12px 16px;
          background: #0d0d15;
          border-bottom: 1px solid #2a2a3a;
        }
        .logo { font-weight: 700; font-size: 1.1rem; }
        .serverless {
          background: rgba(0,255,136,0.1);
          color: #00ff88;
          padding: 4px 10px;
          border-radius: 12px;
          font-size: 0.7rem;
          border: 1px solid rgba(0,255,136,0.3);
        }
        .avatar-area {
          flex: 1;
          display: flex;
          flex-direction: column;
          align-items: center;
          justify-content: center;
          background: radial-gradient(circle at center, #1a1a2e 0%, #0a0a0f 100%);
          position: relative;
          padding: 1rem;
        }
        #avatar-canvas {
          border-radius: 50%;
          box-shadow: 0 0 40px rgba(100,100,200,0.3);
        }
        .status-badge {
          position: absolute;
          bottom: 60px;
          background: rgba(0,255,136,0.1);
          color: #00ff88;
          padding: 6px 16px;
          border-radius: 20px;
          font-size: 12px;
          border: 1px solid rgba(0,255,136,0.3);
        }
        .emotion-indicator {
          margin-top: 8px;
          font-size: 0.8rem;
          color: #8a8aaa;
        }
        .gamification-bar {
          display: flex;
          justify-content: center;
          gap: 1.5rem;
          padding: 8px;
          background: #12121a;
          border-top: 1px solid #2a2a3a;
          border-bottom: 1px solid #2a2a3a;
          font-size: 0.8rem;
        }
        .streak { color: #ff8844; }
        .points { color: #ffcc00; }
        .chat-area {
          height: 38%;
          background: #12121a;
          display: flex;
          flex-direction: column;
        }
        .messages {
          flex: 1;
          overflow-y: auto;
          padding: 12px;
        }
        .input-row {
          display: flex;
          padding: 10px;
          gap: 6px;
          border-top: 1px solid #2a2a3a;
        }
        .input-row input {
          flex: 1;
          background: #1a1a2e;
          border: 1px solid #2a2a3a;
          color: #e0e0e0;
          padding: 10px 14px;
          border-radius: 20px;
          font-size: 15px;
        }
        .mic-btn, .send-btn, .red-btn {
          width: 44px;
          height: 44px;
          border-radius: 50%;
          border: none;
          display: flex;
          align-items: center;
          justify-content: center;
          font-size: 18px;
        }
        .mic-btn { background: #3a3a5c; color: white; }
        .send-btn { background: #00ff88; color: #0a0a0f; }
        .red-btn { background: #ff4444; color: white; }
        .mic-btn:active, .send-btn:active, .red-btn:active {
          transform: scale(0.95);
        }
        .message {
          margin-bottom: 10px;
          padding: 10px 14px;
          border-radius: 14px;
          max-width: 80%;
          word-wrap: break-word;
          font-size: 0.9rem;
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
      </style>
    `
  },

  init(platform, TaMobile) {
    this.platform = platform
    this.TaMobile = TaMobile
    this.setupAvatar()
    this.setupChat()
    this.setupVoice(platform)
    this.setupRedButton()
    this.handleDeepLink()
  },

  handleDeepLink() {
    const params = new URLSearchParams(window.location.search)
    const q = params.get('q')
    if (!q) return
    const input = document.getElementById('text-input')
    if (!input) return
    input.value = q
    window.history.replaceState({}, '', window.location.pathname)
    setTimeout(() => {
      document.getElementById('send-btn')?.click()
    }, 100)
  },

  setupAvatar() {
    const canvas = document.getElementById('avatar-canvas')
    const ctx = canvas.getContext('2d')
    let phase = 0

    const draw = () => {
      phase += 0.02
      const breath = Math.sin(phase) * 3
      ctx.clearRect(0, 0, 280, 280)

      const cx = 140
      const cy = 140 + breath

      // Glow
      const grad = ctx.createRadialGradient(cx, cy, 50, cx, cy, 120)
      grad.addColorStop(0, 'rgba(100,100,200,0.15)')
      grad.addColorStop(1, 'rgba(0,0,0,0)')
      ctx.fillStyle = grad
      ctx.fillRect(0, 0, 280, 280)

      // Face
      ctx.fillStyle = '#e8c4a0'
      ctx.beginPath()
      ctx.ellipse(cx, cy, 70, 90, 0, 0, Math.PI * 2)
      ctx.fill()

      // Eyes
      ctx.fillStyle = '#2a1a0a'
      ctx.beginPath()
      ctx.ellipse(cx - 22, cy - 18, 7, 9, 0, 0, Math.PI * 2)
      ctx.ellipse(cx + 22, cy - 18, 7, 9, 0, 0, Math.PI * 2)
      ctx.fill()

      // Shine
      ctx.fillStyle = '#fff'
      ctx.beginPath()
      ctx.arc(cx - 19, cy - 21, 3, 0, Math.PI * 2)
      ctx.arc(cx + 25, cy - 21, 3, 0, Math.PI * 2)
      ctx.fill()

      // Mouth
      ctx.fillStyle = '#5a3a2a'
      ctx.beginPath()
      ctx.ellipse(cx, cy + 32, 18, 4, 0, 0, Math.PI * 2)
      ctx.fill()

      requestAnimationFrame(draw)
    }
    draw()
  },

  setupChat() {
    const input = document.getElementById('text-input')
    const sendBtn = document.getElementById('send-btn')
    const messages = document.getElementById('messages')
    const TaMobile = this.TaMobile

    const addMsg = (text, from) => {
      const div = document.createElement('div')
      div.className = 'message ' + from
      div.textContent = text
      messages.appendChild(div)
      messages.scrollTop = messages.scrollHeight
    }

    const send = async () => {
      const text = input.value.trim()
      if (!text) return
      addMsg(text, 'user')
      input.value = ''
      document.getElementById('emotion').textContent = 'Thinking...'
      try {
        const { text: reply } = await TaMobile.textQuery({ text })
        addMsg(reply, 'ta')
        document.getElementById('emotion').textContent = 'Listening...'
      } catch (err) {
        addMsg(`Error: ${err.message || err}`, 'ta')
        document.getElementById('emotion').textContent = 'Error'
      }
    }

    sendBtn.addEventListener('click', send)
    input.addEventListener('keypress', (e) => { if (e.key === 'Enter') send() })
  },

  setupVoice(platform) {
    const micBtn = document.getElementById('mic-btn')
    micBtn.addEventListener('click', async () => {
      if (platform === 'web') {
        const rec = new (window.SpeechRecognition || window.webkitSpeechRecognition)()
        rec.lang = 'en-US'
        rec.start()
        rec.onresult = (e) => {
          document.getElementById('text-input').value = e.results[0][0].transcript
        }
      } else {
        console.log('Native voice → whisper.cpp on Estate')
      }
    })
  },

  async getRedButtonLocation() {
    if (this.platform !== 'web') {
      try {
        await Geolocation.requestPermissions()
        const pos = await Geolocation.getCurrentPosition({
          enableHighAccuracy: true,
          timeout: 5000,
        })
        return { lat: pos.coords.latitude, lng: pos.coords.longitude }
      } catch (e) {
        console.warn('Native geolocation unavailable:', e)
        return { lat: null, lng: null }
      }
    }
    if (!navigator.geolocation) return { lat: null, lng: null }
    try {
      const pos = await new Promise((resolve, reject) =>
        navigator.geolocation.getCurrentPosition(resolve, reject, { timeout: 5000 })
      )
      return { lat: pos.coords.latitude, lng: pos.coords.longitude }
    } catch (e) {
      console.warn('Geolocation unavailable:', e)
      return { lat: null, lng: null }
    }
  },

  setupRedButton() {
    const btn = document.getElementById('red-btn')
    const TaMobile = this.TaMobile
    btn.addEventListener('click', async () => {
      if (!confirm('🚨 ACTIVATE RED BUTTON?\nThis will alert all family members immediately.')) return

      const { lat, lng } = await this.getRedButtonLocation()

      const locText = lat != null ? `Location: ${lat.toFixed(4)}, ${lng.toFixed(4)}` : 'Location unavailable'
      try {
        const { text: alertText } = await TaMobile.redButton({
          lat: lat ?? 0,
          lng: lng ?? 0,
        })
        alert(`${alertText}\n${locText}\n(mesh mock relay)`)
      } catch (err) {
        alert(`Red Button error: ${err.message || err}`)
      }
    })
  }
}
