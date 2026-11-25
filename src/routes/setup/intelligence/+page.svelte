<script lang="ts">
  import { goto } from '$app/navigation'
  import type { IntelligenceConnection } from '$lib/tauri/types'
  import { api, providersStore } from '$lib/tauri'
  import { applyGroupProposal } from '$lib/tauri/groups'
  import AiSetup from '$lib/components/settings/AiSetup.svelte'
  import IntelligenceConnections from '$lib/components/settings/IntelligenceConnections.svelte'
  import { Button, IconButton } from '$lib/components/ui'
  import { MAIN_ROUTE, SETUP_PROVIDERS, setupReady } from '$lib/startup'
  import { t } from '$lib/i18n.svelte'

  let connections = $state<IntelligenceConnection[]>([])
  let list = $state<IntelligenceConnections | null>(null)
  let checking = $state(false)
  let tools = $state(false)
  let organise = $state(false)
  const ready = $derived(setupReady($providersStore?.data || []))

  async function check() {
    checking = true
    try {
      await list?.refresh(true)
    } finally {
      checking = false
    }
  }

  function back() {
    if (tools) tools = false
    else goto(SETUP_PROVIDERS)
  }

  async function organiseSidebar() {
    try {
      await applyGroupProposal(await api.postGroupProposal({ instruction: '' }))
    } catch {}
  }

  async function forward() {
    if (!tools) {
      tools = true
      return
    }
    if (!ready) {
      goto(SETUP_PROVIDERS)
      return
    }
    if (organise && connections.length > 0) await organiseSidebar()
    goto(MAIN_ROUTE)
  }
</script>

<div class="mx-auto flex h-full max-w-[56rem] flex-col justify-center px-10 py-8">
  <div class="flex shrink-0 items-center justify-between gap-4">
    <h1 class="text-[28px] font-semibold leading-tight tracking-tight text-ink">{tools ? t('setup.tools.title') : t('setup.intelligence.title')}</h1>
    <span class="flex shrink-0 items-center gap-1">
      {#if !tools}
        <IconButton icon="lucide:refresh-cw" label={t('settings.ai.checkAgain')} testid="setup-intelligence-check" busy={checking} onclick={check} />
      {/if}
      <IconButton icon="lucide:arrow-left" label={t('common.back')} testid="setup-intelligence-back" onclick={back} />
    </span>
  </div>
  <p class="mt-4 shrink-0 text-[14px] text-ink-2">{tools ? t('setup.tools.intro') : t('setup.intelligence.intro')}</p>

  <div class="-mx-2 mt-10 min-h-0 overflow-y-auto px-2" data-testid={tools ? 'setup-tools' : 'setup-models'}>
    {#if tools}
      <AiSetup part="developer" />
    {:else}
      <IntelligenceConnections cards bind:this={list} onchange={(next) => (connections = next)} />
      <label class="mt-6 flex items-center gap-3 text-[14px] text-ink {connections.length ? '' : 'opacity-40'}">
        <input type="checkbox" data-testid="setup-organise" class="accent-[var(--accent)]" disabled={connections.length === 0} bind:checked={organise} />
        {t('setup.intelligence.organise')}
      </label>
    {/if}
  </div>

  <div class="mt-8 flex shrink-0 items-center justify-between gap-6">
    {#if !tools}
      <Button variant="primary" keys="↵" testid="setup-continue" onclick={forward}>{t('common.continue')}</Button>
      <span class="font-mono text-[11px] text-ink-3">{t('setup.step', { step: 3, total: 4 })} · {t('setup.intelligence.origins', { count: connections.length })}</span>
    {:else}
      <Button variant="primary" keys="↵" testid="setup-finish" onclick={forward}>{ready ? t('setup.intelligence.open') : t('setup.intelligence.back')}</Button>
      <span class="font-mono text-[11px] text-ink-3">{t('setup.step', { step: 4, total: 4 })}{ready ? '' : ` · ${t('setup.providers.needsAccount')}`}</span>
    {/if}
  </div>
</div>
