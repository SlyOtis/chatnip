<script module lang="ts">
  export interface CasePickerProps {
    conversation_ids: string[]
    message_ids: string[]
    create: boolean
  }
</script>

<script lang="ts">
  import { onMount } from 'svelte'
  import { goto } from '$app/navigation'
  import { api, casesStore, loadCases } from '$lib/tauri'
  import { caseSignal, filterCases, memberships, waitingCount } from '$lib/tauri/cases'
  import type { CaseFile } from '$lib/tauri/types'
  import { Button, Field, Kbd, MenuItem, Sheet } from '$lib/components/ui'
  import { t } from '$lib/i18n.svelte'

  interface Props extends CasePickerProps {
    onclose: () => void
  }

  let { conversation_ids, message_ids, create: creating, onclose }: Props = $props()

  let query = $state('')
  let index = $state(0)
  let busy = $state(false)
  let failure = $state<string | null>(null)

  const hasTarget = $derived(conversation_ids.length > 0 || message_ids.length > 0)
  const inside = $derived(memberships($casesStore, conversation_ids, message_ids))
  const matches = $derived(filterCases($casesStore, query))
  const canCreate = $derived(query.trim().length > 0 && !$casesStore.some((c) => c.name.toLowerCase() === query.trim().toLowerCase()))
  const total = $derived(matches.length + (canCreate ? 1 : 0))

  onMount(() => {
    loadCases().catch((error) => (failure = String(error)))
  })

  $effect(() => {
    query
    index = 0
  })

  async function toggle(c: CaseFile) {
    if (!hasTarget) {
      goto('/main/case/' + c.id)
      return
    }
    busy = true
    failure = null
    const input = { case_id: c.id, conversation_ids, message_ids }
    try {
      await (inside.has(c.id) ? api.deleteCaseItems(input) : api.putCaseItems(input))
      await loadCases()
    } catch (error) {
      failure = String(error)
    } finally {
      busy = false
    }
  }

  async function createCase() {
    if (!query.trim()) return
    busy = true
    failure = null
    try {
      const created = await api.postCase({ name: query.trim(), conversation_ids, message_ids })
      query = ''
      await loadCases()
      if (creating || !hasTarget) goto('/main/case/' + created.id)
    } catch (error) {
      failure = String(error)
    } finally {
      busy = false
    }
  }

  function keydown(e: KeyboardEvent) {
    if (e.key === 'ArrowDown') {
      e.preventDefault()
      index = Math.min(index + 1, Math.max(total - 1, 0))
    } else if (e.key === 'ArrowUp') {
      e.preventDefault()
      index = Math.max(index - 1, 0)
    } else if (e.key === 'Enter') {
      e.preventDefault()
      if (index < matches.length) toggle(matches[index])
      else if (canCreate) createCase()
    }
  }
</script>

<Sheet label={hasTarget ? t('inbox.addToCase') : t('cases.title')} width="28rem" {onclose}>
  <div class="p-3 pb-1">
    <Field bind:value={query} placeholder={creating ? t('cases.picker.nameNew') : t('cases.picker.find')} onkeydown={keydown} aria-label={t('cases.picker.caseName')} autofocus />
  </div>
  <div class="p-1.5" role="menu" aria-label={t('cases.title')}>
    {#each matches as c, i (c.id)}
      <MenuItem selected={i === index} checked={inside.has(c.id)} detail={waitingCount(c) ? t('cases.waitingCount', { count: waitingCount(c) }) : undefined} onclick={() => toggle(c)}>
        <span class="mr-2 inline-block size-2 rounded-full align-middle" style:background={c.color}></span><span class={caseSignal(c) ? 'text-ink' : c.status === 'done' ? 'text-ink-3' : ''}>{c.name}</span>
      </MenuItem>
    {/each}
    {#if canCreate}
      <MenuItem icon="lucide:plus" selected={index === matches.length} onclick={createCase}>{t('cases.picker.newCase', { name: query.trim() })}</MenuItem>
    {:else if matches.length === 0}
      <p class="px-2.5 py-2 text-[13px] text-ink-3">{t('cases.picker.empty')}</p>
    {/if}
    {#if failure}
      <p class="selectable px-2.5 py-1 text-[13px] text-error-600">{failure}</p>
    {/if}
  </div>
  {#snippet footer()}
    <span class="flex-1 text-[12.5px] text-ink-3">
      {#if hasTarget}
        {inside.size ? t('cases.picker.inCases', { count: inside.size }) : t('cases.picker.notInCase')}
      {:else}
        <Kbd keys="↵" /> {t('cases.picker.toOpen')}
      {/if}
    </span>
    <Button variant="primary" size="sm" {busy} onclick={onclose}>{t('common.done')}</Button>
  {/snippet}
</Sheet>
