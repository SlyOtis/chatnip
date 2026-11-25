<script module lang="ts">
  export type OrganiseDialogResult = { applied: true }
</script>

<script lang="ts">
  import Icon from '@iconify/svelte'
  import { tick } from 'svelte'
  import { api } from '$lib/tauri'
  import { applyGroupProposal } from '$lib/tauri/groups'
  import type { GroupProposal } from '$lib/tauri/types'
  import { Button, IconButton, Sheet } from '$lib/components/ui'
  import { t } from '$lib/i18n.svelte'
  import ModelChoice from './ModelChoice.svelte'

  interface Props {
    onclose: () => void
    onresult: (result: OrganiseDialogResult) => void
  }

  let { onclose, onresult }: Props = $props()

  let turns = $state<{ role: 'you' | 'assistant'; text: string }[]>([])
  let proposal = $state<GroupProposal | null>(null)
  let text = $state('')
  let asking = $state(false)
  let applying = $state(false)
  let failure = $state<string | null>(null)
  let log = $state<HTMLDivElement | null>(null)

  $effect(() => {
    turns.length
    asking
    tick().then(() => log?.scrollTo({ top: log.scrollHeight }))
  })

  async function send() {
    const ask = text.trim()
    if (!ask || asking) return
    asking = true
    failure = null
    try {
      const next = await api.postGroupProposal(proposal ? { previous: proposal, comment: ask } : { instruction: ask })
      turns = [...turns, { role: 'you', text: ask }, { role: 'assistant', text: next.reply }]
      proposal = next
      text = ''
    } catch (error) {
      failure = String(error)
    } finally {
      asking = false
    }
  }

  async function accept() {
    if (!proposal || applying) return
    applying = true
    failure = null
    try {
      await applyGroupProposal(proposal)
      onresult({ applied: true })
    } catch (error) {
      failure = String(error)
    } finally {
      applying = false
    }
  }
</script>

<Sheet label={t('settings.organise.title')} testid="organise-dialog" {onclose}>
  <div class="flex min-h-full flex-col">
    <div bind:this={log} class="no-scrollbar flex min-h-0 flex-1 flex-col gap-2.5 overflow-y-auto p-4">
      <div class="flex items-center gap-2.5">
        <span class="grid size-7 shrink-0 place-items-center rounded-full bg-accent-soft text-[14px] text-accent"><Icon icon="lucide:sparkles" /></span>
        <strong class="min-w-0 flex-1 truncate text-[14px] font-semibold text-ink">{t('settings.organise.title')}</strong>
      </div>
      {#if !turns.length}
        <p class="text-[13px] leading-5 text-ink-3">{t('settings.organise.intro')}</p>
        <button type="button" data-testid="organise-example" class="self-start rounded-[0.625rem] px-3 py-2 text-left text-[12.5px] leading-5 text-ink-2 hairline hover:bg-paper-3 hover:text-ink" onclick={() => (text = t('settings.organise.placeholder'))}>{t('settings.organise.placeholder')}</button>
      {/if}
      {#each turns as turn, i (i)}
        <p class="max-w-[88%] whitespace-pre-wrap rounded-[0.875rem] px-3 py-2 text-[13px] leading-5 {turn.role === 'you' ? 'self-end rounded-br-[0.25rem] bg-accent text-accent-ink' : 'self-start rounded-bl-[0.25rem] bg-paper-2 text-ink hairline'}">{turn.text}</p>
      {/each}
      {#if asking}
        <p class="flex items-center gap-2 self-start text-[12.5px] text-ink-3" role="status"><Icon icon="lucide:loader-circle" class="animate-spin text-[14px] text-accent" />{t('settings.organise.thinking')}</p>
      {/if}
      {#if proposal}
        <div class="divide-y divide-line rounded-[var(--radius-card)] bg-paper-2 hairline" data-testid="organise-proposal">
          {#if proposal.groups.length === 0}
            <p class="px-4 py-3 text-[13px] text-ink-3">{t('settings.organise.empty')}</p>
          {/if}
          {#each proposal.groups as group, i (i)}
            <div class="flex items-start gap-3 px-4 py-3" data-testid="organise-group">
              <div class="min-w-0 flex-1">
                <p class="truncate text-[14px] font-medium text-ink">{group.name}</p>
                <p class="mt-0.5 text-[12.5px] leading-5 text-ink-3">{group.justification}</p>
              </div>
              <span class="shrink-0 font-mono text-[11px] text-ink-3">{t('settings.organise.conversations', { count: group.conversation_ids.length })}</span>
            </div>
          {/each}
        </div>
      {/if}
      {#if failure}
        <p class="text-[13px] text-error-500">{failure}</p>
      {/if}
    </div>

    <div class="shrink-0 border-t border-line p-3">
      <div class="mb-3 flex flex-col gap-1.5">
        <div class="flex items-center justify-between gap-3">
          <span class="text-[13px] font-medium text-ink-2">{t('settings.models.feature.organise')}</span>
          <ModelChoice label={t('settings.models.feature.organise')} testid="organise-model" feature="organise" />
        </div>
        <p class="text-[12px] leading-5 text-ink-3">{t('settings.organise.recommend')}</p>
      </div>
      <form onsubmit={(e) => { e.preventDefault(); send() }}>
        <div class="flex items-end gap-2 rounded-[0.75rem] bg-paper-2 py-2 pl-3 pr-2 hairline focus-within:shadow-[inset_0_0_0_1px_var(--line-strong)]">
          <textarea rows="2" data-testid="organise-input" class="min-w-0 flex-1 resize-none bg-transparent text-[13px] leading-5 text-ink outline-none placeholder:text-ink-3" placeholder={proposal ? t('settings.organise.comment') : t('settings.organise.placeholder')} aria-label={t('settings.organise.title')} bind:value={text} onkeydown={(e) => { if (e.key === 'Enter' && !e.shiftKey) { e.preventDefault(); send() } }}></textarea>
          <IconButton size="sm" tone="primary" icon="lucide:arrow-up" label={t('common.send')} testid="organise-send" busy={asking} disabled={!text.trim()} onclick={send} />
        </div>
      </form>
    </div>
  </div>
  {#snippet footer()}
    <Button testid="organise-cancel" onclick={onclose}>{t('common.cancel')}</Button>
    <span class="ml-auto"></span>
    <Button variant="primary" testid="organise-accept" busy={applying} disabled={!proposal || proposal.groups.length === 0} onclick={accept}>{t('settings.organise.accept')}</Button>
  {/snippet}
</Sheet>
