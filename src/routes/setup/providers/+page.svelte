<script lang="ts">
  import { goto } from '$app/navigation'
  import Icon from '@iconify/svelte'
  import { api, providersStore, mockModeStore, loadMockMode, connectionStore, connectionReset } from '$lib/tauri'
  import type { MockClientKind } from '$lib/tauri/types'
  import { openDialog } from '$lib/dialog'
  import { mockClients } from '$lib/components/settings/Connections.svelte'
  import { Button, IconButton } from '$lib/components/ui'
  import { setupReady } from '$lib/startup'
  import { t } from '$lib/i18n.svelte'

  let connected = $derived(($providersStore?.data || []).filter((p) => p.is_connected).length)
  let ready = $derived(setupReady($providersStore?.data || []))
  const mockMode = $derived($mockModeStore)
  let mockBusy = $state<MockClientKind | null>(null)
  let failure = $state<string | null>(null)
  let adding = $state(false)

  async function addAccount() {
    if (adding) return
    adding = true
    try {
      await openDialog('add-account', {}, { width: 544, height: 560, label: t('settings.connections.addAccount') })
    } finally {
      adding = false
    }
  }

  $effect(() => {
    loadMockMode()
  })

  async function addMock(kind: MockClientKind) {
    mockBusy = kind
    try {
      await api.postMockConnection(kind)
      failure = null
    } catch (error) {
      failure = String(error)
    } finally {
      mockBusy = null
    }
  }

  async function continueToMain() {
    if (ready) await goto('/setup/intelligence')
  }
</script>

<div class="mx-auto flex h-full max-w-[44rem] flex-col justify-center px-10 py-8">
  <div class="flex items-center justify-between gap-4">
    <h1 class="text-[28px] font-semibold leading-tight tracking-tight text-ink">{t('setup.providers.title')}</h1>
    <IconButton icon="lucide:arrow-left" label={t('common.back')} testid="setup-providers-back" onclick={() => goto('/setup/welcome')} />
  </div>
  <p class="mt-4 text-[14px] text-ink-2">
    {t('setup.providers.intro')}
  </p>

  <div class="mt-8 grid grid-cols-[auto_minmax(0,1fr)] items-start gap-x-6 border-t border-line pt-4">
    <Button variant="secondary" icon="lucide:plus" class="w-full" testid="setup-add-account" disabled={adding} onclick={addAccount}>{t('settings.connections.addAccount')}</Button>
    <span class="text-[13px] text-ink-3">{t('settings.connections.addDescription')}</span>

  {#if mockMode?.enabled}
    <div class="col-span-2 mt-6" data-testid="setup-test-clients">
      <p class="text-[13px] font-medium text-ink-2">{t('settings.connections.testClients')}</p>
      <p class="text-[12px] text-ink-3">{t('setup.providers.testClientsHint')}</p>
      <ul class="mt-2 border-t border-line">
        {#each mockClients as client (client.kind)}
          <li class="grid h-10 grid-cols-[1.5rem_minmax(0,1fr)_auto] items-center gap-3 border-b border-line">
            <Icon icon="lucide:flask-conical" class="text-[15px] text-ink-3" />
            <span class="truncate text-[14px] text-ink">{client.label}</span>
            <IconButton size="sm" icon="lucide:plus" label={t('settings.connections.connectClient', { name: client.label })} testid="setup-mock-{client.kind}" busy={mockBusy === client.kind} disabled={mockBusy !== null} onclick={() => addMock(client.kind)} />
          </li>
        {/each}
      </ul>
    </div>
  {/if}

  {#if failure}
    <p class="col-span-2 mt-4 flex items-center gap-2 text-[13px] text-error-500">
      <span class="min-w-0 flex-1 break-words">{failure}</span>
      <Button size="sm" onclick={() => (failure = null)}>{t('common.dismiss')}</Button>
    </p>
  {/if}
  {#if $connectionStore.phase === 'failed'}
    <p class="col-span-2 mt-4 flex items-center gap-2 text-[13px] text-error-500">
      <span class="min-w-0 flex-1 break-words">{$connectionStore.message}</span>
      <Button size="sm" onclick={connectionReset}>{t('common.dismiss')}</Button>
    </p>
  {:else if $connectionStore.phase === 'connected'}
    <p class="col-span-2 mt-4 text-[13px] text-success-500">{t('setup.providers.connected', { name: $connectionStore.message ?? '' })}</p>
  {/if}

    <Button variant="primary" keys="↵" class="mt-8 w-full" testid="setup-providers-continue" disabled={!ready} onclick={continueToMain}>{t('common.continue')}</Button>
    <span class="mt-8 self-center font-mono text-[11px] text-ink-3">{t('setup.step', { step: 2, total: 4 })} · {ready ? t('setup.providers.connectedCount', { count: connected }) : t('setup.providers.needsAccount')}</span>
  </div>
</div>
