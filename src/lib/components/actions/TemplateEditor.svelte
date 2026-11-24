<script lang="ts">
  import { untrack, type Snippet } from 'svelte'
  import { goto } from '$app/navigation'
  import Icon from '@iconify/svelte'
  import { Button, IconButton, PaneGrid, Segmented, Select } from '$lib/components/ui'
  import { api, messagesStore } from '$lib/tauri'
  import type { ActionDiagnostic, ActionRun } from '$lib/tauri/types'
  import { presented, inviteOf } from '$lib/messageKind'
  import { LOG_STEP, requirementBadge, requirementsFor, statusLabel, type NodeRequirement } from '$lib/actions'
  import { t } from '$lib/i18n.svelte'
  import { compileTemplate, defaultTemplate, forgetTemplates, SAMPLE_PROPS, templateProps, type TemplateKind, type TemplateProps } from '$lib/template'
  import CodeEditor from './CodeEditor.svelte'
  import TemplateFrame from '../conversation/messages/TemplateFrame.svelte'
  import TemplateAssistant from './TemplateAssistant.svelte'
  import { pagePanel } from '$lib/shell.svelte'

  interface Props {
    title: string
    kind: TemplateKind
    value: string
    owner?: { action_id: string; node_id: string } | null
    description?: string
    picker?: Snippet
    onchange: (source: string) => void
    onclose?: () => void
  }

  let { title, kind, value, owner = null, description = '', picker, onchange, onclose }: Props = $props()

  let source = $state(untrack(() => value.trim() || defaultTemplate(kind)))
  type Mode = 'code' | 'preview' | 'both'

  let mode = $state<Mode>('code')
  let theme = $state<'day' | 'night'>('day')
  let picked = $state('')
  let diagnostics = $state<ActionDiagnostic[]>([])
  let runtimeError = $state<string | null>(null)
  let checked = $state<'ok' | 'failed' | null>(null)
  let dry = $state<ActionRun | null>(null)
  let busy = $state<'check' | 'dry' | 'assist' | null>(null)
  let assistantOpen = $state(false)
  let turns = $state<{ role: 'you' | 'assistant'; text: string }[]>([])
  let proposal = $state<{ source: string; original: string } | null>(null)
  let needs = $state.raw<NodeRequirement[]>([])
  const badge = $derived(requirementBadge(needs))

  const messages = $derived(($messagesStore.data ?? []).slice(-40).reverse())
  const pickable = $derived([{ value: '', label: t('actions.template.sample') }, ...messages.map((m) => ({ value: m.id, label: `${m.sender_name ?? m.sender_email ?? t('actions.template.someone')}: ${(m.subject || m.content || '').replace(/<[^>]+>/g, ' ').slice(0, 60)}` }))])
  const preview = $derived.by<TemplateProps>(() => {
    const message = messages.find((m) => m.id === picked)
    if (!message) return { ...SAMPLE_PROPS[kind], theme }
    const presentation = { ...presented(message), kind }
    return templateProps(message, presentation, inviteOf(message), theme)
  })

  function edit(next: string) {
    source = next
    checked = null
    onchange(next)
  }

  async function check(): Promise<boolean> {
    busy = 'check'
    const compiled = await compileTemplate(source)
    busy = null
    diagnostics = compiled.ok ? [] : compiled.diagnostics.map((d) => ({ severity: 'error', message: d.message, node: null, edge: null, line: d.line, column: d.column }))
    checked = compiled.ok ? 'ok' : 'failed'
    return compiled.ok
  }

  async function dryRun() {
    if (!(await check())) return
    runtimeError = null
    if (mode === 'code') mode = 'preview'
    if (!picked || !owner) {
      dry = null
      return
    }
    busy = 'dry'
    try {
      dry = await api.postActionNodeRun(owner.action_id, owner.node_id, { message: { id: picked } }, true, picked)
    } catch {
      runtimeError = t('actions.requirement.failed')
    } finally {
      busy = null
    }
  }

  function configure() {
    const href = badge?.href
    needs = []
    if (href) goto(href)
  }

  async function assist(ask: string): Promise<boolean> {
    turns = [...turns, { role: 'you', text: ask }]
    busy = 'assist'
    try {
      const outcome = await api.postTemplateAssist({ action_id: owner?.action_id ?? null, node_id: owner?.node_id ?? null, kind, instruction: ask, source })
      needs = requirementsFor([outcome.requirement])
      if (needs.length) {
        turns = turns.slice(0, -1)
        return false
      }
      turns = [...turns, { role: 'assistant', text: outcome.explanation || t('actions.template.newVersion') }]
      if (outcome.source.trim() && outcome.source !== source) proposal = { source: outcome.source, original: source }
      if (mode === 'preview') mode = 'code'
      return true
    } catch {
      turns = [...turns, { role: 'assistant', text: t('actions.requirement.failed') }]
      return true
    } finally {
      busy = null
    }
  }

  function apply() {
    if (!proposal) return
    edit(proposal.source)
    proposal = null
    check()
  }

  function reset() {
    source = defaultTemplate(kind)
    checked = null
    onchange('')
    check()
  }

  $effect(() => {
    pagePanel.set(assistantOpen ? () => (assistantOpen = false) : null)
    return () => pagePanel.set(null)
  })

  function keydown(event: KeyboardEvent) {
    if (!assistantOpen || event.key !== 'Escape' || event.defaultPrevented) return
    event.preventDefault()
    event.stopPropagation()
    assistantOpen = false
  }

  $effect(() => () => forgetTemplates())
</script>

{#snippet codeView()}
  <div class="h-full min-h-0 [&>div]:rounded-none">
    <CodeEditor label={t('actions.template.source')} language="svelte" value={proposal ? proposal.source : source} original={proposal?.original ?? null} readonly={!!proposal} {diagnostics} onchange={edit} />
  </div>
{/snippet}

{#snippet previewView()}
  <div class="no-scrollbar flex h-full min-h-0 flex-col gap-3 overflow-y-auto p-4">
    <Select size="sm" bind:value={picked} options={pickable} />
    <div class="rounded-[0.75rem] p-4 {theme === 'night' ? 'frost-dark bg-[#211e1b]' : 'frost-light bg-[#faf8f4]'}">
      <TemplateFrame {source} props={preview} onerror={(message) => (runtimeError = message)} oncompiled={(found) => { if (found.length) checked = 'failed' }} />
    </div>
    {#if dry}
      <div class="flex flex-col gap-1">
        <span class="text-[12px] font-medium uppercase tracking-wide text-ink-3">{t('actions.template.would')}</span>
        {#each dry.log.filter((entry) => entry.kind !== LOG_STEP) as entry, i (i)}
          <p class="text-[12.5px] text-ink-2"><span class="font-mono text-[11px] text-ink-3">{statusLabel(entry.status)}</span> {entry.detail}</p>
        {/each}
      </div>
    {/if}
  </div>
{/snippet}

<div class="flex h-full min-h-0 flex-col" data-testid="template-editor">
  <header class="grid shrink-0 grid-cols-[minmax(0,auto)_minmax(0,1fr)_auto] items-center gap-x-3 gap-y-1 bg-paper-2 px-[clamp(0.75rem,1.5%,1.25rem)] py-3" data-testid="template-header">
    <h2 class="col-start-1 row-start-1 flex min-w-0 items-center gap-2 text-[1.25rem] font-semibold leading-tight text-ink">
      <span class="min-w-0 truncate">{title}</span>
    </h2>
    <div class="col-start-3 row-start-1 flex items-center gap-2 justify-self-end">
      <Button size="sm" variant="secondary" icon="lucide:play" busy={busy === 'dry'} testid="template-dry-run" onclick={dryRun}>{t('actions.page.dryRun')}</Button>
      <Button size="sm" icon="lucide:circle-check" busy={busy === 'check'} testid="template-check" onclick={check}>{t('actions.template.check')}</Button>
      {#if onclose}<IconButton size="sm" icon="lucide:x" label={t('actions.template.close')} onclick={onclose} />{/if}
    </div>
    {#if description}
      <p class="col-span-full row-start-2 pb-1.5 text-[13px] leading-[1.4] text-ink-3">{description}</p>
    {/if}
    <div class="col-start-1 row-start-3 flex min-w-0 items-center gap-2">
      <Segmented label={t('actions.template.editor')} testid="template-tabs" value={mode} options={[{ value: 'preview', label: t('actions.template.preview') }, { value: 'code', label: t('actions.inspector.code') }, { value: 'both', label: t('actions.template.both') }]} onchange={(v) => (mode = v as Mode)} />
      {@render picker?.()}
    </div>
    <div class="col-span-2 col-start-2 row-start-3 flex min-w-0 items-center justify-end gap-2">
      {#if mode !== 'code'}
        <IconButton size="sm" icon={theme === 'night' ? 'lucide:moon' : 'lucide:sun'} label={theme === 'night' ? t('actions.template.night') : t('actions.template.day')} testid="template-theme" onclick={() => (theme = theme === 'night' ? 'day' : 'night')} />
      {/if}
      <IconButton size="sm" icon="lucide:rotate-ccw" label={t('actions.picker.builtin')} testid="template-builtin" onclick={reset} />
      <IconButton size="sm" icon="lucide:sparkles" label={t('actions.template.assistant')} testid="template-assistant-toggle" active={assistantOpen} onclick={() => (assistantOpen = !assistantOpen)} />
    </div>
  </header>
  {#if proposal}
    <div class="flex items-center gap-2 border-b border-line bg-accent-soft px-4 py-2 text-[13px] text-ink">
      <Icon icon="lucide:sparkles" />
      <span class="flex-1">{t('actions.template.proposal')}</span>
      <Button size="sm" onclick={() => (proposal = null)}>{t('actions.page.discard')}</Button>
      <Button size="sm" variant="primary" onclick={apply}>{t('common.apply')}</Button>
    </div>
  {/if}
  <div class="min-h-0 flex-1">
    <PaneGrid name="template" panes={[{ key: 'content' }, { key: 'assistant', size: '24rem', min: '18rem', max: '40vw', open: assistantOpen, edge: 'start', class: 'bg-paper' }]}>
      {#snippet pane(key)}
        {#if key === 'content'}
          <div class="flex h-full min-h-0 flex-col">
            <div class="grid min-h-0 flex-1 {mode === 'both' ? 'grid-cols-2' : 'grid-cols-1'}">
    {#if mode !== 'preview'}
      <section class="min-h-0 min-w-0 {mode === 'both' ? 'border-r border-line' : ''}" data-testid="template-code">{@render codeView()}</section>
    {/if}
    {#if mode !== 'code'}
      <section class="min-h-0 min-w-0" data-testid="template-preview">{@render previewView()}</section>
    {/if}
            </div>
  {#if checked === 'ok' && !runtimeError}
    <p class="flex shrink-0 items-center gap-1.5 border-t border-line px-4 py-1.5 text-[12.5px] text-success-600"><Icon icon="lucide:circle-check" />{t('actions.template.compiles')}</p>
  {:else if diagnostics.length || runtimeError}
    <ul class="flex max-h-[30%] shrink-0 flex-col gap-1 overflow-y-auto border-t border-line px-4 py-1.5" role="status">
      {#each diagnostics as d, i (i)}
        <li class="flex gap-1.5 text-[12.5px] leading-4 text-error-600"><Icon icon="lucide:triangle-alert" class="mt-0.5 shrink-0" />{d.line ? t('actions.page.line', { line: d.line }) : ''}{d.message}</li>
      {/each}
      {#if runtimeError}<li class="flex gap-1.5 text-[12.5px] leading-4 text-error-600"><Icon icon="lucide:triangle-alert" class="mt-0.5 shrink-0" />{runtimeError}</li>{/if}
    </ul>
  {/if}
          </div>
        {:else}
          <TemplateAssistant {turns} busy={busy === 'assist'} {badge} onask={assist} onconfigure={configure} onclose={() => (assistantOpen = false)} />
        {/if}
      {/snippet}
    </PaneGrid>
  </div>
</div>

<svelte:window onkeydowncapture={keydown} />
