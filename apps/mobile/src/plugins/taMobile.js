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

import { registerPlugin } from '@capacitor/core'

const ESTATE_WS_PATH = '/ws'

function isEstatePwa() {
  if (typeof window === 'undefined') return false
  return window.location.pathname.startsWith('/app')
}

function wsUrl() {
  const scheme = window.location.protocol === 'https:' ? 'wss:' : 'ws:'
  return `${scheme}//${window.location.host}${ESTATE_WS_PATH}`
}

function parseEstateReply(payload) {
  if (payload.error) {
    throw new Error(payload.error)
  }
  if (payload.type === 'full' || payload.type === 'brief') {
    return payload.text || '(no reply text)'
  }
  if (payload.type === 'urgent') {
    return `${payload.title || 'Alert'}: ${payload.body || ''}`
  }
  if (payload.type === 'ack') {
    return 'Acknowledged.'
  }
  return JSON.stringify(payload)
}

function estateTextQuery(text) {
  return new Promise((resolve, reject) => {
    const ws = new WebSocket(wsUrl())
    const timeout = setTimeout(() => {
      ws.close()
      reject(new Error('Estate hub timed out'))
    }, 30000)

    ws.onopen = () => {
      ws.send(JSON.stringify({ type: 'text', text, user_id: 'mobile-pwa' }))
    }

    ws.onmessage = (event) => {
      clearTimeout(timeout)
      try {
        const payload = JSON.parse(event.data)
        resolve({ text: parseEstateReply(payload) })
      } catch (err) {
        reject(err)
      } finally {
        ws.close()
      }
    }

    ws.onerror = () => {
      clearTimeout(timeout)
      reject(new Error('Could not reach Estate hub WebSocket'))
    }
  })
}

const TaMobileWeb = {
  async textQuery({ text }) {
    if (isEstatePwa()) {
      return estateTextQuery(text)
    }
    const name = 'Spark'
    return {
      text: `(${name}) I heard you say: "${text}". Running locally with mock inference.`,
    }
  },
  async redButton({ lat, lng }) {
    const loc =
      lat != null && lng != null
        ? ` Location: ${Number(lat).toFixed(4)}, ${Number(lng).toFixed(4)}.`
        : ''
    return {
      text: `🚨 RED BUTTON ACTIVATED by Explorer:${loc} Emergency alert sent to all family members.`,
      meshMock: true,
    }
  },
}

export const TaMobile = registerPlugin('TaMobile', {
  web: TaMobileWeb,
})
