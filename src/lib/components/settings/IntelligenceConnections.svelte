<script lang="ts">
  import { LIGHT, type Light } from './Connections.svelte'
  import { onMount } from 'svelte'
  import { anchored, boxOf } from '$lib/popover'
  import Icon from '@iconify/svelte'
  import { listen } from '@tauri-apps/api/event'
  import { openUrl } from '@tauri-apps/plugin-opener'
  import { api } from '$lib/tauri'
  import { type AiSetup, type IntelligenceConnection, type IntelligenceKind, type PullProgress } from '$lib/tauri/types'
  import { CLAUDE_ALIASES, claudeConnectionInput, formatBytes, kindIcon, kindLabel, kinds, localConnection, missingModel, ollamaConnectionInput, ollamaStep, pullPercent } from '$lib/intelligence'
  import { Button, Field, IconButton, MenuItem } from '$lib/components/ui'
  import { openDialog } from '$lib/dialog'
  import type { OriginEditorProps, OriginEditorResult } from './OriginEditor.svelte'
  import { t } from '$lib/i18n.svelte'

  interface Props {
    cards?: boolean
    onchange?: (connections: IntelligenceConnection[]) => void
  }

  let { cards = false, onchange }: Props = $props()

  const frame = $derived(cards ? 'group flex flex-col gap-3 rounded-[var(--radius-card)] bg-paper-2 p-4 shadow-[inset_0_0_0_1px_var(--line)]' : 'group flex flex-col gap-2 border-b border-line py-3 last:border-b-0')

  let setup = $state<AiSetup | null>(null)
  let connections = $state<IntelligenceConnection[]>([])
  let checking = $state(false)
  let busy = $state<string | null>(null)
  let pulls = $state<Record<string, PullProgress>>({})
  let ollamaModel = $state('')
  let suggesting = $state<boolean | null>(null)
  let startFailure = $state<string | null>(null)
  let drafts = $state<Record<string, string>>({})
  let discovered = $state<Record<string, string[]>>({})
  let failure = $state<string | null>(null)
  let picking = $state(false)
  let addButton = $state<HTMLDivElement | null>(null)
  let tests = $state<Record<string, string>>({})
  let testing = $state<Record<string, boolean>>({})

  const claude = $derived(localConnection(connections, 'claude_cli'))
  const ollama = $derived(localConnection(connections, 'ollama'))
  const others = $derived(connections.filter((c) => c.id !== claude?.id && c.id !== ollama?.id))
  const addable = $derived(kinds.filter((k) => k.kind !== 'claude_cli' && k.kind !== 'ollama'))
  const step = $derived(setup ? ollamaStep(setup.ollama) : null)
  const installed = $derived(setup?.ollama.models ?? [])
  const ollamaHint = $derived(ollama?.config.model ? t('settings.ai.modelMissing', { model: ollama.config.model }) : t('settings.ai.modelUnset'))
  const ollamaNeeds = $derived(!!ollama && !!setup?.ollama.running && missingModel(ollama.config.model, installed.map((m) => m.name)))

  export async function refresh(rediscover = false) {
    checking = true
    failure = null
    try {
      setup = await api.getAiSetup(rediscover)
    } catch (error) {
      failure = String(error)
    }
    try {
      connections = await api.getIntelligenceConnections()
    } catch (error) {
      failure = String(error)
    }
    drafts = Object.fromEntries(connections.map((c) => [c.id, c.config.model ?? '']))
    discovered = {}
    ollamaModel = ollama?.config.model || ollamaModel || installed[0]?.name || ''
    onchange?.(connections)
    checking = false
  }

  onMount(() => {
    refresh()
    const stop = listen<PullProgress>('ollama-pull', (event) => {
      pulls = { ...pulls, [event.payload.model]: event.payload }
    })
    return () => {
      stop.then((unlisten) => unlisten())
    }
  })

  async function run(key: string, action: () => Promise<unknown>) {
    busy = key
    failure = null
    try {
      await action()
      await refresh()
    } catch (error) {
      failure = String(error)
    } finally {
      busy = null
    }
  }

  function switchOnClaude() {
    const status = setup?.claude
    if (status) run('claude', () => api.postIntelligenceConnection(claudeConnectionInput(status, '')))
  }

  function switchOnOllama() {
    const status = setup?.ollama
    if (status) run('ollama', () => api.postIntelligenceConnection(ollamaConnectionInput(status, ollamaModel)))
  }

  function chooseModel(connection: IntelligenceConnection | undefined, model: string) {
    const next = model.trim()
    if (!connection || (connection.config.model ?? '') === next) return
    run(connection.kind, () => api.putIntelligenceConnection({ connection_id: connection.id, config: { ...connection.config, model: next } }))
  }

  function discover(connection: IntelligenceConnection) {
    if (discovered[connection.id] || connection.kind === 'claude_cli') return
    discovered = { ...discovered, [connection.id]: connection.models }
    api.getIntelligenceModels(connection.id).then((models) => (discovered = { ...discovered, [connection.id]: models })).catch(() => {})
  }

  function modelOptions(connection: IntelligenceConnection): string[] {
    const listed = connection.kind === 'claude_cli' ? [...connection.models, ...(setup?.claude.models ?? [])] : (discovered[connection.id] ?? connection.models)
    return [...new Set(listed.filter((m) => !!m))]
  }

  async function startOllama() {
    busy = 'start'
    startFailure = null
    try {
      await api.postOllamaStart()
      await refresh()
    } catch (error) {
      startFailure = String(error)
    } finally {
      busy = null
    }
  }

  function pull(model: string) {
    pulls = { ...pulls, [model]: { model, status: 'starting', completed: null, total: null, done: false, error: null } }
    run('pull', async () => {
      await api.postOllamaPull(model)
      if (!ollamaModel) ollamaModel = model
    })
  }

  async function startAdd(kind: IntelligenceKind) {
    picking = false
    const result = await openDialog<OriginEditorResult, OriginEditorProps>('origin-editor', { connection_id: null, kind }, { width: 512, height: 520, label: t('settings.origins.new', { kind: kindLabel(kind) }) })
    if (result) await refresh()
  }

  async function startEdit(connection: IntelligenceConnection) {
    const result = await openDialog<OriginEditorResult, OriginEditorProps>('origin-editor', { connection_id: connection.id, kind: connection.kind }, { width: 512, height: 520, label: t('settings.origins.edit') })
    if (result) await refresh()
  }

  function remove(connection: IntelligenceConnection) {
    run(connection.kind, () => api.deleteIntelligenceConnection(connection.id))
  }

  function makeDefault(connection: IntelligenceConnection) {
    run(connection.kind, () => api.putIntelligenceConnection({ connection_id: connection.id, is_default: true }))
  }

  async function test(connection: IntelligenceConnection) {
    testing = { ...testing, [connection.id]: true }
    try {
      const result = await api.postIntelligenceConnectionTest(connection.id)
      tests = { ...tests, [connection.id]: result }
    } catch (error) {
      tests = { ...tests, [connection.id]: String(error) }
    } finally {
      testing = { ...testing, [connection.id]: false }
    }
  }

</script>

{#snippet dot(tone: Light)}
  <span class="size-1.5 shrink-0 rounded-full {LIGHT[tone]}"></span>
{/snippet}

{#snippet tools(connection: IntelligenceConnection, local: boolean)}
  <div class="flex items-center gap-1 pl-3">
    <IconButton size="sm" icon="lucide:activity" label={t('common.test')} busy={testing[connection.id]} onclick={() => test(connection)} />
    <IconButton size="sm" icon="lucide:pencil" label={t('common.edit')} onclick={() => startEdit(connection)} />
    {#if !connection.is_default}
      <IconButton size="sm" icon="lucide:star" label={t('settings.origins.makeDefault')} onclick={() => makeDefault(connection)} />
    {/if}
    <IconButton size="sm" icon={local ? 'lucide:power' : 'lucide:x'} label={local ? t('settings.ai.switchOff') : t('common.remove')} tone="danger" busy={busy === connection.kind} onclick={() => remove(connection)} />
  </div>
{/snippet}

{#snippet marker(connection: IntelligenceConnection | undefined)}
  {#if connection?.is_default}
    <span class="shrink-0 font-mono text-[11px] text-ink-3">{t('settings.origins.default')}</span>
  {/if}
{/snippet}

{#snippet typed(connection: IntelligenceConnection, placeholder: string)}
  <div id={connection.is_default ? 'ai.default-model' : undefined} class="flex min-w-0 items-center gap-2">
    <Field
      size="sm"
      mono
      class="w-[min(18rem,40vw)]"
      list="provider-models-{connection.id}"
      aria-label={t('settings.models.model')}
      title={t('settings.ai.typeModel')}
      {placeholder}
      autocomplete="off"
      spellcheck="false"
      bind:value={() => drafts[connection.id] ?? '', (value) => (drafts[connection.id] = value)}
      onfocus={() => discover(connection)}
      onchange={() => chooseModel(connection, drafts[connection.id] ?? '')}
      onkeydown={(e) => e.key === 'Enter' && chooseModel(connection, drafts[connection.id] ?? '')}
    />
    <datalist id="provider-models-{connection.id}">
      {#each modelOptions(connection) as option (option)}
        <option value={option}></option>
      {/each}
    </datalist>
  </div>
{/snippet}

{#snippet outcome(connection: IntelligenceConnection | undefined)}
  {#if connection && tests[connection.id]}
    <p class="font-mono text-[12px] text-ink-2 selectable">{tests[connection.id]}</p>
  {/if}
{/snippet}

<div id="ai.connection" class={cards ? '' : 'py-7'}>
  {#if !cards}
    <div class="mb-3 flex items-end gap-4">
      <div class="min-w-0 flex-1">
        <h2 class="text-[15px] font-semibold tracking-tight text-ink">{t('settings.origins.title')}</h2>
        <p class="mt-0.5 max-w-[68ch] text-[13.5px] leading-5 text-ink-3">{t('settings.origins.description')}</p>
      </div>
      <div class="flex shrink-0 items-center gap-1">
        <IconButton icon="lucide:refresh-cw" label={t('settings.ai.checkAgain')} size="sm" busy={checking} onclick={() => refresh(true)} />
        <div class="relative" bind:this={addButton}>
          <Button variant="primary" icon="lucide:plus" onclick={() => (picking = !picking)}>{t('settings.origins.add')}</Button>
          {#if picking}
            <div class="menu w-64" use:anchored={{ at: () => boxOf(addButton), onclose: () => (picking = false) }} role="menu">
              {#each addable as kind (kind.kind)}
                <MenuItem icon={kind.icon} onclick={() => startAdd(kind.kind)}>{kind.label}</MenuItem>
              {/each}
            </div>
          {/if}
        </div>
      </div>
    </div>
  {/if}
  {#if failure}
    <p class="mb-2 text-[13px] text-error-500">{failure}</p>
  {/if}

  <ul class={cards ? 'flex flex-col gap-3' : 'border-y border-line'}>
    <li id="ai.claude" data-testid="ai-provider" data-kind="claude_cli" class={frame}>
      <div class="grid grid-cols-[1rem_minmax(0,1fr)_auto] items-center gap-3">
        <Icon icon={kindIcon('claude_cli')} class="text-[14px] text-ink-3" />
        <div class="flex min-w-0 items-center gap-2 leading-none">
          <span class="flex shrink-0 items-center gap-1.5 text-[14px] font-medium leading-none text-ink">
            {@render dot(!setup?.claude.installed ? 'red' : !setup.claude.signed_in ? 'amber' : claude ? 'green' : 'grey')}
            Claude Code
          </span>
          {@render marker(claude)}
          {#if setup?.claude.installed}
            <span class="truncate font-mono text-[12px] leading-none text-ink-3" title={setup.claude.binary ?? ''}>{t('settings.ai.found')}{setup.claude.version ? ` · ${setup.claude.version}` : ''}</span>
          {/if}
        </div>
        {#if claude}
          {@render tools(claude, true)}
        {:else if setup?.claude.installed}
          <IconButton size="sm" icon="lucide:power" label={t('settings.ai.switchOn')} testid="claude-switch-on" busy={busy === 'claude'} onclick={switchOnClaude} />
        {/if}
      </div>
      <div class="flex min-w-0 flex-col gap-2">
        <p class="max-w-[68ch] text-[13px] leading-5 text-ink-3">{kinds.find((k) => k.kind === 'claude_cli')?.summary}</p>
        {#if !setup}
          <p class="text-[13px] text-ink-3">{t('settings.ai.checking')}</p>
        {:else if !setup.claude.installed}
          <p class="text-[13px] leading-5 text-ink-3">{t('settings.ai.claudeMissing')}</p>
          <div><Button size="sm" icon="lucide:external-link" onclick={() => openUrl('https://claude.com/claude-code')}>{t('settings.ai.getClaude')}</Button></div>
        {:else}
          <p data-testid="claude-account" class="min-w-0 overflow-hidden text-ellipsis whitespace-nowrap text-[13px] {setup.claude.signed_in ? 'text-ink-2' : 'text-warn-600'}">
            {setup.claude.signed_in && setup.claude.account ? t('settings.ai.signedIn', { account: `${setup.claude.account}${setup.claude.plan ? ` · ${setup.claude.plan}` : ''}` }) : t('settings.ai.notSignedIn')}
          </p>
          {#if claude}
            {@const claudeModel = setup.claude_model || setup.claude.model}
            <ul id={claude.is_default ? 'ai.default-model' : undefined} data-testid="claude-model" class="flex flex-col gap-0.5" role="listbox" aria-label={t('settings.models.model')}>
              {#each ['', ...modelOptions(claude).filter((option) => option !== claudeModel)] as model (model)}
                {@const chosen = (claude.config.model ?? '') === model}
                <li>
                  <button type="button" role="option" aria-selected={chosen} data-value={model} class="flex h-8 w-full items-center gap-2 rounded-[0.5rem] px-2 text-left {chosen ? 'bg-accent-soft text-ink' : 'text-ink-2 hover:bg-paper-3 hover:text-ink'}" onclick={() => chooseModel(claude, model)}>
                    <Icon icon={chosen ? 'lucide:circle-check' : 'lucide:circle'} class="shrink-0 text-[14px] {chosen ? 'text-accent' : 'text-ink-3'}" />
                    <span class="min-w-0 flex-1 truncate font-mono text-[12.5px]">{model ? (CLAUDE_ALIASES[model] ?? model) : (setup.claude_model || setup.claude.model || t('settings.origins.default'))}</span>
                    {#if !model}<span class="shrink-0 font-mono text-[11px] text-ink-3">{t('settings.origins.default')}</span>{:else if CLAUDE_ALIASES[model]}<span class="shrink-0 font-mono text-[11px] text-ink-3">{model}</span>{/if}
                  </button>
                </li>
              {/each}
            </ul>
          {/if}
        {/if}
        {@render outcome(claude)}
      </div>
    </li>

    <li id="ai.ollama" data-testid="ai-provider" data-kind="ollama" class={frame}>
      <div class="grid grid-cols-[1rem_minmax(0,1fr)_auto] items-center gap-3">
        <Icon icon={kindIcon('ollama')} class="text-[14px] text-ink-3" />
        <div class="flex min-w-0 items-center gap-2 leading-none">
          <span class="flex shrink-0 items-center gap-1.5 text-[14px] font-medium leading-none text-ink">
            {@render dot(!setup?.ollama.running ? (step === 'install' ? 'grey' : 'red') : ollamaNeeds ? 'amber' : ollama ? 'green' : 'grey')}
            Ollama
          </span>
          {@render marker(ollama)}
          {#if setup?.ollama.running}
            <span class="truncate font-mono text-[12px] leading-none text-ink-3">{t('settings.ai.running')} · {setup.ollama.version} · {setup.ollama.host}</span>
          {/if}
        </div>
        {#if ollama}
          {@render tools(ollama, true)}
        {:else if step === 'ready'}
          <IconButton size="sm" icon="lucide:power" label={t('settings.ai.switchOn')} testid="ollama-switch-on" busy={busy === 'ollama'} onclick={switchOnOllama} />
        {/if}
      </div>
      <div class="flex min-w-0 flex-col gap-2">
        <p class="max-w-[68ch] text-[13px] leading-5 text-ink-3">{kinds.find((k) => k.kind === 'ollama')?.summary}</p>
        {#if !setup}
          <p class="text-[13px] text-ink-3">{t('settings.ai.checking')}</p>
        {:else if step === 'install'}
          <p class="text-[13px] leading-5 text-ink-3">{t('settings.ai.ollamaMissing')}</p>
          <div><Button size="sm" icon="lucide:download" onclick={() => openUrl(setup?.ollama.download_url ?? 'https://ollama.com/download')}>{t('settings.ai.downloadOllama')}</Button></div>
        {:else if step === 'start'}
          <p class="text-[13px] leading-5 text-ink-3">{t('settings.ai.ollamaStopped')}</p>
          <div><Button size="sm" icon="lucide:play" testid="ollama-start" busy={busy === 'start'} onclick={startOllama}>{t('settings.ai.startOllama')}</Button></div>
          {#if startFailure}
            <p data-testid="ollama-start-failure" class="min-w-0 overflow-hidden text-ellipsis whitespace-nowrap text-[12px] text-error-500" title={startFailure}>{startFailure}</p>
          {/if}
        {:else}
          {#if installed.length === 0}
            <p class="text-[13px] text-ink-3">{t('settings.ai.noModels')}</p>
          {:else}
            <ul id={ollama?.is_default ? 'ai.default-model' : undefined} data-testid="ollama-model" class="flex flex-col gap-0.5" role="listbox" aria-label={t('settings.models.model')}>
              {#each installed as model (model.name)}
                {@const chosen = (ollama ? (ollama.config.model ?? '') : ollamaModel) === model.name}
                <li>
                  <button type="button" role="option" aria-selected={chosen} data-value={model.name} class="flex h-8 w-full items-center gap-2 rounded-[0.5rem] px-2 text-left {chosen ? 'bg-accent-soft text-ink' : 'text-ink-2 hover:bg-paper-3 hover:text-ink'}" onclick={() => ((ollamaModel = model.name), chooseModel(ollama, model.name))}>
                    <Icon icon={chosen ? 'lucide:circle-check' : 'lucide:circle'} class="shrink-0 text-[14px] {chosen ? 'text-accent' : 'text-ink-3'}" />
                    <span class="min-w-0 flex-1 truncate font-mono text-[12.5px]">{model.name}</span>
                    {#if model.size_bytes}<span class="shrink-0 font-mono text-[11px] text-ink-3">{formatBytes(model.size_bytes)}</span>{/if}
                  </button>
                </li>
              {/each}
            </ul>
            {#if ollamaNeeds}
              <p data-testid="ollama-model-needed" class="flex items-center gap-1.5 text-[12.5px] text-warn-600"><Icon icon="lucide:triangle-alert" class="shrink-0 text-[13px]" />{ollamaHint}</p>
            {/if}
          {/if}
          {#if setup.suggestions.length}
            {@const open = suggesting ?? installed.length === 0}
            <div class="flex items-center justify-between gap-3">
              <p class="text-[12px] font-medium text-ink-3">{t('settings.ai.notInstalledPull')}</p>
              <IconButton size="sm" icon={open ? 'lucide:chevron-up' : 'lucide:chevron-down'} label={t('settings.ai.notInstalledPull')} testid="ollama-suggestions-toggle" onclick={() => (suggesting = !open)} />
            </div>
            {#if open}
            <ul class="flex flex-col gap-0.5">
              {#each setup.suggestions as suggestion (suggestion.name)}
                {@const progress = pulls[suggestion.name]}
                {@const percent = pullPercent(progress)}
                <li class="grid grid-cols-[minmax(0,1fr)_auto] items-center gap-x-3 rounded-[0.5rem] px-2 py-1.5 hover:bg-paper-3">
                  <span class="flex min-w-0 flex-col">
                    <span class="flex items-baseline gap-2">
                      <span class="font-mono text-[12.5px] text-ink">{suggestion.name}</span>
                      <span class="font-mono text-[11px] text-ink-3">{suggestion.size}</span>
                    </span>
                    <span class="text-[12px] leading-4 text-ink-3">{suggestion.good_for}</span>
                    {#if progress && !progress.done}
                      <span class="mt-1 flex items-center gap-2">
                        <span class="h-1 flex-1 overflow-hidden rounded-full bg-paper-3"><span class="block h-full bg-accent" style:width="{percent ?? 0}%"></span></span>
                        <span class="font-mono text-[10.5px] text-ink-3">{percent != null ? `${percent}%` : progress.status}</span>
                      </span>
                    {:else if progress?.error}
                      <span class="text-[12px] text-error-500">{progress.error}</span>
                    {/if}
                  </span>
                  {#if progress?.done && !progress.error}
                    <span class="flex items-center gap-1 text-[12px] text-ink-3"><Icon icon="lucide:check" class="text-[12px]" />{t('settings.ai.pulled')}</span>
                  {:else}
                    <IconButton size="sm" icon="lucide:download" label={`${t('settings.ai.pull')} ${suggestion.name}`} disabled={!!progress && !progress.done} onclick={() => pull(suggestion.name)} />
                  {/if}
                </li>
              {/each}
            </ul>
            {/if}
          {/if}
        {/if}
        {@render outcome(ollama)}
      </div>
    </li>

    {#each others as connection (connection.id)}
      <li data-testid="ai-provider" data-kind={connection.kind} class={frame}>
        <div class="grid grid-cols-[1rem_minmax(0,1fr)_auto] items-center gap-3">
          <Icon icon={kindIcon(connection.kind)} class="text-[14px] text-ink-3" />
          <div class="flex min-w-0 items-center gap-2 leading-none">
            <span class="flex shrink-0 items-center gap-1.5 text-[14px] font-medium leading-none text-ink">
              {@render dot(connection.available ? 'green' : 'red')}
              {connection.name}
            </span>
            {@render marker(connection)}
            <span class="truncate text-[13px] leading-none text-ink-3">{kindLabel(connection.kind)}{connection.detail ? ` · ${connection.detail}` : ''}</span>
          </div>
          {@render tools(connection, false)}
        </div>
        <div class="flex min-w-0 flex-col gap-2">
          <p class="max-w-[68ch] text-[13px] leading-5 text-ink-3">{kinds.find((k) => k.kind === connection.kind)?.summary}</p>
          {@render typed(connection, t('settings.ai.typeModel'))}
          {@render outcome(connection)}
        </div>
      </li>
    {/each}
  </ul>
</div>
