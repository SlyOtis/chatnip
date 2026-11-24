<script lang="ts">
  import Icon from '@iconify/svelte'
  import { api } from '$lib/tauri'
  import { describeExpectation, formatArrival, formatDue, sortExpectations } from '$lib/tauri/cases'
  import type { CaseExpectation, CaseFile } from '$lib/tauri/types'
  import { Button, IconButton } from '$lib/components/ui'
  import { openDialog } from '$lib/dialog'
  import type { ExpectationEditorProps, ExpectationEditorResult } from './ExpectationEditor.svelte'
  import { t } from '$lib/i18n.svelte'

  interface Props {
    caseFile: CaseFile
    onopen: (expectation: CaseExpectation) => void
  }

  let { caseFile, onopen }: Props = $props()

  const expectations = $derived(sortExpectations(caseFile.expectations))

  function start() {
    openDialog<ExpectationEditorResult, ExpectationEditorProps>('expectation-editor', { case_id: caseFile.id }, { width: 480, height: 560, label: t('cases.expect.sheet') })
  }

  async function toggle(expectation: CaseExpectation) {
    await api.putExpectation({ expectation_id: expectation.id, status: expectation.status === 'arrived' ? 'pending' : 'arrived' }).catch(() => {})
  }

  async function drop(expectation: CaseExpectation) {
    await api.deleteExpectation(expectation.id).catch(() => {})
  }
</script>

<div class="flex items-center gap-2 pb-2">
  <h2 class="flex-1 text-[13px] font-medium text-ink-2">{t('cases.expect.heading')}</h2>
  <Button size="sm" icon="lucide:plus" onclick={start}>{t('cases.expect.start')}</Button>
</div>

{#if expectations.length === 0}
  <p class="pb-2 text-[13px] leading-5 text-ink-3">{t('cases.expect.empty')}</p>
{:else}
  <ul class="flex flex-col" role="list" aria-label={t('cases.expect.heading')}>
    {#each expectations as expectation (expectation.id)}
      {@const arrived = expectation.status === 'arrived'}
      {@const overdue = expectation.status === 'overdue'}
      <li class="group flex items-start gap-2.5 border-b border-line py-2 last:border-b-0">
        <button class="mt-0.5 flex size-4 shrink-0 items-center justify-center rounded-full {arrived ? 'bg-accent text-accent-ink' : overdue ? 'ring-1 ring-signal' : 'ring-1 ring-line-strong hover:ring-ink-3'}" onclick={() => toggle(expectation)} aria-label={arrived ? t('cases.expect.markExpected') : t('cases.expect.markArrived')} aria-pressed={arrived}>
          {#if arrived}<Icon icon="lucide:check" class="text-[11px]" />{/if}
        </button>
        <div class="min-w-0 flex-1">
          <p class="truncate text-[14px] leading-5 {arrived ? 'text-ink-2' : 'text-ink'}">{expectation.title}</p>
          {#if arrived}
            <button class="block max-w-full truncate text-left text-[12.5px] leading-5 text-accent hover:underline" onclick={() => onopen(expectation)}>
              {#if expectation.arrived_attachment_name}<span class="font-mono">{expectation.arrived_attachment_name}</span> · {/if}{formatArrival(expectation)}
            </button>
          {:else}
            <p class="truncate text-[12.5px] leading-5 {overdue ? 'text-signal' : 'text-ink-3'}">
              {[formatDue(expectation), describeExpectation(expectation)].filter(Boolean).join(' · ') || t('cases.expect.waiting')}
            </p>
          {/if}
        </div>
        <IconButton icon="lucide:x" label={t('cases.expect.stop')} size="sm" tone="danger" class="opacity-0 group-hover:opacity-100 focus:opacity-100" onclick={() => drop(expectation)} />
      </li>
    {/each}
  </ul>
{/if}
