<script lang="ts">
  import Icon from '@iconify/svelte'
  import { tick } from 'svelte'
  import { Button, IconButton } from '$lib/components/ui'
  import { t } from '$lib/i18n.svelte'

  interface Props {
    turns: { role: 'you' | 'assistant'; text: string }[]
    busy: boolean
    badge: { label: string; title: string } | null
    onask: (instruction: string) => Promise<boolean>
    onconfigure: () => void
    onclose: () => void
  }

  let { turns, busy, badge, onask, onconfigure, onclose }: Props = $props()

  let text = $state('')
  let log = $state<HTMLDivElement | null>(null)

  $effect(() => {
    turns.length
    busy
    tick().then(() => log?.scrollTo({ top: log.scrollHeight }))
  })

  async function send() {
    const ask = text.trim()
    if (!ask || busy) return
    text = ''
    if (!(await onask(ask))) text = ask
  }
</script>

<div class="flex h-full min-h-0 flex-col" data-testid="template-assistant">
  <header class="flex h-12 shrink-0 items-center gap-2.5 border-b border-line px-4">
    <span class="grid size-7 shrink-0 place-items-center rounded-full bg-accent-soft text-[14px] text-accent"><Icon icon="lucide:sparkles" /></span>
    <strong class="min-w-0 flex-1 truncate text-[14px] font-semibold text-ink">{t('actions.template.assistant')}</strong>
    <IconButton size="sm" icon="lucide:x" label={t('common.close')} keys="esc" testid="template-assistant-close" onclick={onclose} />
  </header>

  <div bind:this={log} class="no-scrollbar flex min-h-0 flex-1 flex-col gap-2.5 overflow-y-auto p-4">
    {#if !turns.length}
      <p class="text-[13px] leading-5 text-ink-3">{t('actions.template.intro')}</p>
      <button type="button" class="self-start rounded-[0.625rem] px-3 py-2 text-left text-[12.5px] leading-5 text-ink-2 hairline hover:bg-paper-3 hover:text-ink" onclick={() => (text = t('actions.template.placeholder'))}>{t('actions.template.placeholder')}</button>
    {/if}
    {#each turns as turn, i (i)}
      <p class="max-w-[88%] whitespace-pre-wrap rounded-[0.875rem] px-3 py-2 text-[13px] leading-5 {turn.role === 'you' ? 'self-end rounded-br-[0.25rem] bg-accent text-accent-ink' : 'self-start rounded-bl-[0.25rem] bg-paper-2 text-ink hairline'}">{turn.text}</p>
    {/each}
    {#if busy}
      <p class="flex items-center gap-2 self-start text-[12.5px] text-ink-3" role="status"><Icon icon="lucide:loader-circle" class="animate-spin text-[14px] text-accent" />{t('actions.template.ask')}</p>
    {/if}
  </div>

  <form class="shrink-0 border-t border-line p-3" onsubmit={(e) => { e.preventDefault(); send() }}>
    {#if badge}
      <Button size="sm" variant="warn" class="w-full" testid="template-assist-needs" icon="lucide:triangle-alert" title={badge.title} onclick={onconfigure}>{badge.label}</Button>
    {:else}
      <div class="flex items-end gap-2 rounded-[0.75rem] bg-paper-2 py-2 pl-3 pr-2 hairline focus-within:shadow-[inset_0_0_0_1px_var(--line-strong)]">
        <textarea rows="2" class="min-w-0 flex-1 resize-none bg-transparent text-[13px] leading-5 text-ink outline-none placeholder:text-ink-3" placeholder={t('actions.template.placeholder')} aria-label={t('actions.template.assistant')} bind:value={text} onkeydown={(e) => { if (e.key === 'Enter' && !e.shiftKey) { e.preventDefault(); send() } }}></textarea>
        <IconButton size="sm" tone="primary" icon="lucide:arrow-up" label={t('actions.template.ask')} testid="template-assist-send" {busy} disabled={!text.trim()} onclick={send} />
      </div>
    {/if}
  </form>
</div>
