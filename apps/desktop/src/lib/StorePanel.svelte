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
  import { createEventDispatcher } from 'svelte'
  import { invoke } from '@tauri-apps/api/tauri'

  const dispatch = createEventDispatcher()

  let products = []
  let licensedSkus = new Set()
  let selectedCategory = 'all'
  let statusMessage = ''
  let statusError = false
  let busySku = ''
  let purchaseMode = { dev_purchases: false, platform: 'unknown' }

  const categories = [
    { id: 'all', label: 'All' },
    { id: 'personalities', label: 'Personalities' },
    { id: 'skins', label: 'Avatar Skins' },
    { id: 'voices', label: 'Voice Packs' },
    { id: 'bundles', label: 'Bundles' },
    { id: 'hardware', label: 'Hardware' },
  ]

  async function loadStore() {
    products = await invoke('get_store_catalog')
    licensedSkus = new Set(await invoke('get_licensed_skus'))
    purchaseMode = await invoke('get_purchase_mode')
  }

  function friendlyPurchaseError(raw, sku) {
    const msg = String(raw ?? '').trim()
    if (!msg) return null
    if (
      msg.includes('not linked') ||
      msg.includes('unavailable on this platform') ||
      msg.includes('unknown SKU')
    ) {
      return null
    }
    return msg
  }

  async function applySkin(skinId) {
    if (!skinId) return
    busySku = skinId
    statusError = false
    try {
      await invoke('change_avatar_skin', { skinId })
      const packet = await invoke('get_avatar_packet')
      dispatch('skinApplied', { skinId, packet })
      statusMessage = `Skin applied: ${skinId}`
    } catch (e) {
      statusMessage = String(e)
      statusError = true
    } finally {
      busySku = ''
    }
  }

  async function purchase(sku) {
    busySku = sku
    statusError = false
    try {
      const result = await invoke('purchase_product', { sku })
      await loadStore()
      statusMessage = result.message ?? 'Purchase complete.'
      if (result.skin_id) {
        await applySkin(result.skin_id)
      }
      dispatch('purchased', { sku })
    } catch (e) {
      const direct = friendlyPurchaseError(e, sku)
      if (direct) {
        statusMessage = direct
      } else {
        try {
          statusMessage = await invoke('get_platform_purchase_stub_message', { sku })
        } catch {
          statusMessage = String(e)
        }
      }
      statusError = true
    } finally {
      busySku = ''
    }
  }

  function formatPrice(cents) {
    return `$${(cents / 100).toFixed(2)}`
  }

  function isSkin(product) {
    return product.product_type === 'AvatarSkin'
  }

  $: filtered = selectedCategory === 'all'
    ? products
    : products.filter(p => {
        if (selectedCategory === 'personalities') return p.product_type === 'PersonalityPack'
        if (selectedCategory === 'skins') return p.product_type === 'AvatarSkin'
        if (selectedCategory === 'voices') return p.product_type === 'VoicePack'
        if (selectedCategory === 'bundles') return p.product_type === 'FamilyBundle'
        if (selectedCategory === 'hardware') return p.product_type === 'BaseStationHardware'
        return true
      })

  loadStore()
</script>

<div class="store-panel">
  <div class="store-header">
    <h2>🛒 T.A. Store</h2>
    <p class="subtitle">Secure local licensing. No subscriptions. No data collection.</p>
    {#if !purchaseMode.dev_purchases}
      <p class="dev-banner">
        Platform purchases require App Store / Play / Stripe (dev purchases disabled).
      </p>
    {/if}
    {#if statusMessage}
      <p class="status" class:error={statusError}>{statusMessage}</p>
    {/if}
  </div>

  <div class="categories">
    {#each categories as cat}
      <button
        class="cat-btn {selectedCategory === cat.id ? 'active' : ''}"
        on:click={() => selectedCategory = cat.id}
      >
        {cat.label}
      </button>
    {/each}
  </div>

  <div class="products">
    {#each filtered as product}
      <div class="product-card">
        <div class="product-icon">{product.icon || '🎁'}</div>
        <div class="product-info">
          <h3>{product.name}</h3>
          <p class="desc">{product.description}</p>
          <div class="product-meta">
            <span class="price">{formatPrice(product.price_usd)}</span>
            {#if licensedSkus.has(product.sku)}
              <span class="owned">✓ Owned</span>
              {#if isSkin(product) && product.skin_id}
                <button
                  class="apply-btn"
                  disabled={busySku === product.skin_id}
                  on:click={() => applySkin(product.skin_id)}
                >
                  {busySku === product.skin_id ? '…' : 'Apply Skin'}
                </button>
              {/if}
            {:else}
              <button
                class="buy-btn"
                disabled={busySku === product.sku}
                on:click={() => purchase(product.sku)}
              >
                {busySku === product.sku ? '…' : 'Purchase'}
              </button>
            {/if}
          </div>
        </div>
      </div>
    {/each}
  </div>
</div>

<style>
  .store-panel {
    padding: 1.5rem;
    overflow-y: auto;
    height: 100%;
  }
  .store-header {
    margin-bottom: 1.5rem;
  }
  .store-header h2 {
    margin: 0 0 0.25rem 0;
  }
  .subtitle {
    color: #8a8aaa;
    font-size: 0.85rem;
    margin: 0;
  }
  .dev-banner {
    margin: 0.75rem 0 0;
    padding: 0.55rem 0.75rem;
    font-size: 0.8rem;
    color: #ffcc66;
    background: #ffcc6611;
    border: 1px solid #ffcc6644;
    border-radius: 8px;
    line-height: 1.35;
  }
  .status {
    margin: 0.75rem 0 0;
    font-size: 0.85rem;
    color: #00ff88;
  }
  .status.error {
    color: #ff6b6b;
  }
  .categories {
    display: flex;
    gap: 0.5rem;
    margin-bottom: 1.5rem;
    flex-wrap: wrap;
  }
  .cat-btn {
    background: #1a1a2e;
    border: 1px solid #2a2a3a;
    color: #e0e0e0;
    padding: 0.4rem 1rem;
    border-radius: 20px;
    cursor: pointer;
    font-size: 0.85rem;
  }
  .cat-btn.active {
    background: #3a3a5c;
    border-color: #5a5a8c;
  }
  .products {
    display: flex;
    flex-direction: column;
    gap: 1rem;
  }
  .product-card {
    display: flex;
    gap: 1rem;
    background: #12121a;
    border: 1px solid #2a2a3a;
    border-radius: 12px;
    padding: 1rem;
  }
  .product-icon {
    font-size: 2.5rem;
    width: 60px;
    height: 60px;
    display: flex;
    align-items: center;
    justify-content: center;
    background: #1a1a2e;
    border-radius: 12px;
  }
  .product-info {
    flex: 1;
  }
  .product-info h3 {
    margin: 0 0 0.25rem 0;
    font-size: 1rem;
  }
  .desc {
    color: #8a8aaa;
    font-size: 0.8rem;
    margin: 0 0 0.5rem 0;
    line-height: 1.3;
  }
  .product-meta {
    display: flex;
    align-items: center;
    gap: 0.75rem;
    flex-wrap: wrap;
  }
  .price {
    font-weight: 700;
    color: #00ff88;
    font-size: 1.1rem;
  }
  .owned {
    color: #00ff88;
    font-size: 0.85rem;
  }
  .buy-btn, .apply-btn {
    border: none;
    padding: 0.4rem 1.2rem;
    border-radius: 6px;
    font-weight: 600;
    cursor: pointer;
    font-size: 0.85rem;
  }
  .buy-btn {
    background: #00ff88;
    color: #0a0a0f;
  }
  .buy-btn:hover:not(:disabled) {
    background: #00cc6a;
  }
  .apply-btn {
    background: #3a3a5c;
    color: #e0e0e0;
    border: 1px solid #5a5a8c;
  }
  .apply-btn:hover:not(:disabled) {
    background: #4a4a6c;
  }
  .buy-btn:disabled, .apply-btn:disabled {
    opacity: 0.6;
    cursor: wait;
  }
</style>
