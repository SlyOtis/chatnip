<script lang="ts">
  import { onMount } from 'svelte'
  import { api, providersStore } from '$lib/tauri'
  import type { CacheCleanup, CacheSizes } from '$lib/tauri/types'
  import { Button, Field, Row, Section, Select } from '$lib/components/ui'
  import { formatBytes } from '$lib/intelligence'
  import { t } from '$lib/i18n.svelte'

  const TOTAL = 'total'

  let sizes = $state<CacheSizes | null>(null)
  let settings = $state<Record<string, string>>({})
  let drafts = $state<Record<string, string>>({})
  let saving = $state<Record<string, boolean>>({})
  let cleaning = $state(false)
  let removed = $state<CacheCleanup | null>(null)
  let failure = $state<string | null>(null)

  const providers = $derived($providersStore.data ?? [])
  const periods = $derived([
    { value: '', label: t('settings.cache.periodDefault') },
    { value: '30', label: t('settings.cache.period30') },
    { value: '90', label: t('settings.cache.period90') },
    { value: '180', label: t('settings.cache.period180') },
    { value: '365', label: t('settings.cache.period365') },
    { value: '0', label: t('settings.cache.periodAll') }
  ])

  function keys(scope: string): string[] {
    return scope === TOTAL ? ['cache.messages_mb', 'cache.files_mb'] : [`cache.messages_mb.${scope}`, `cache.files_mb.${scope}`]
  }

  function size(bytes: number): string {
    return formatBytes(bytes) || '0 B'
  }

  function used(scope: string): string {
    const found = scope === TOTAL ? sizes : sizes?.providers.find((p) => p.provider_id === scope)
    return t('settings.cache.used', { messages: size(found?.messages_bytes ?? 0), files: size(found?.files_bytes ?? 0) })
  }

  function dirty(scope: string): boolean {
    return keys(scope).some((key) => (drafts[key] ?? '') !== (settings[key] ?? ''))
  }

  async function load() {
    try {
      sizes = await api.getCacheSizes()
      failure = null
    } catch (error) {
      failure = String(error)
    }
  }

  onMount(async () => {
    try {
      settings = await api.getAppSettings()
      drafts = { ...settings }
    } catch (error) {
      failure = String(error)
    }
    await load()
  })

  async function saveLimits(scope: string) {
    saving = { ...saving, [scope]: true }
    try {
      for (const key of keys(scope)) {
        if ((drafts[key] ?? '') !== (settings[key] ?? '')) settings = await api.putAppSetting(key, drafts[key] ?? '')
        drafts = { ...drafts, [key]: settings[key] ?? '' }
      }
      failure = null
      await load()
    } catch (error) {
      failure = String(error)
    } finally {
      saving = { ...saving, [scope]: false }
    }
  }

  async function putPeriod(providerId: string, days: string) {
    try {
      settings = await api.putAppSetting(`sync.history_days.${providerId}`, days)
      failure = null
    } catch (error) {
      failure = String(error)
    }
  }

  async function cleanup() {
    cleaning = true
    try {
      removed = await api.postCacheCleanup()
      failure = null
      await load()
    } catch (error) {
      failure = String(error)
    } finally {
      cleaning = false
    }
  }
</script>

{#snippet limits(scope: string)}
  {@const [messagesKey, filesKey] = keys(scope)}
  <Field
    size="sm"
    mono
    type="text"
    inputmode="numeric"
    class="w-[clamp(5rem,12vw,7rem)]"
    data-testid="cache-limit"
    data-key={messagesKey}
    aria-label={t('settings.cache.messagesLimit')}
    placeholder={t('settings.cache.messagesLimit')}
    autocomplete="off"
    spellcheck="false"
    bind:value={() => drafts[messagesKey] ?? '', (value) => (drafts[messagesKey] = value)}
    onkeydown={(e) => e.key === 'Enter' && saveLimits(scope)}
  />
  <Field
    size="sm"
    mono
    type="text"
    inputmode="numeric"
    class="w-[clamp(5rem,12vw,7rem)]"
    data-testid="cache-limit"
    data-key={filesKey}
    aria-label={t('settings.cache.filesLimit')}
    placeholder={t('settings.cache.filesLimit')}
    autocomplete="off"
    spellcheck="false"
    bind:value={() => drafts[filesKey] ?? '', (value) => (drafts[filesKey] = value)}
    onkeydown={(e) => e.key === 'Enter' && saveLimits(scope)}
  />
  <Button size="sm" variant="secondary" testid="cache-save-{scope}" busy={saving[scope]} disabled={!dirty(scope)} onclick={() => saveLimits(scope)}>{t('common.save')}</Button>
{/snippet}

<Section id="accounts.cache" title={t('settings.cache.title')} description={t('settings.cache.description')}>
  {#snippet actions()}
    <Button size="sm" variant="secondary" icon="lucide:eraser" testid="cache-cleanup" busy={cleaning} onclick={cleanup}>{t('settings.cache.cleanup')}</Button>
  {/snippet}
  <Row id="accounts.cache-total" label={t('settings.cache.total')} hint={used(TOTAL)}>
    <div class="flex flex-wrap items-center justify-end gap-2">{@render limits(TOTAL)}</div>
  </Row>
  {#each providers as provider (provider.id)}
    <Row id="accounts.cache-{provider.id}" testid="cache-provider-{provider.id}" label={provider.name} hint={used(provider.id)}>
      <div class="flex flex-wrap items-center justify-end gap-2">
        <Select size="sm" class="w-[clamp(8rem,22vw,11rem)]" testid="cache-period-{provider.id}" dialog={`${t('settings.cache.period')} · ${provider.name}`} value={settings[`sync.history_days.${provider.id}`] ?? ''} options={periods} onchange={(days) => putPeriod(provider.id, days)} />
        {@render limits(provider.id)}
      </div>
    </Row>
  {/each}
  {#if removed}
    <p data-testid="cache-removed" class="py-2 text-[13px] text-ink-3">{t('settings.cache.removed', { messages: size(removed.removed_messages_bytes), files: size(removed.removed_files_bytes), count: removed.conversations })}</p>
  {/if}
  {#if failure}
    <p class="py-2 text-[13px] text-error-500">{failure}</p>
  {/if}
</Section>
