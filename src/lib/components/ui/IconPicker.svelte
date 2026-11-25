<script lang="ts">
  import Icon from '@iconify/svelte'
  import { getContext, onMount } from 'svelte'
  import Sheet from './Sheet.svelte'
  import Field from './Field.svelte'
  import Button from './Button.svelte'
  import { loadIconBank, searchIcons } from '$lib/icons'
  import { t } from '$lib/i18n.svelte'
  import type { Box } from '$lib/popover'
  import { openDialog } from '$lib/dialog'

  interface Props {
    label?: string
    value?: string | null
    fallback?: string
    resetLabel?: string
    at?: Box | null
    onpick?: (value: string | null) => void
    onclose?: () => void
    onresult?: (result: { value: string | null }) => void
  }

  let { label, value = null, fallback, resetLabel, onpick, onclose, onresult }: Props = $props()

  const inDialog = getContext<boolean | undefined>('dialog') === true

  let names = $state<string[]>([])
  let query = $state('')
  let failed = $state(false)
  let active = $state(0)
  let list = $state<HTMLDivElement | null>(null)

  const icons = $derived(searchIcons(names, query))

  onMount(() => {
    if (!inDialog) {
      openDialog<{ value: string | null }>('icon-picker', { label, value, fallback, resetLabel }, { width: 544, height: 600, label: label ?? t('app.iconPicker.title') })
        .then((result) => {
          if (result) onpick?.(result.value)
        })
        .finally(() => onclose?.())
      return
    }
    loadIconBank()
      .then((bank) => (names = bank))
      .catch(() => (failed = true))
  })

  $effect(() => {
    const index = icons.indexOf(value ?? '')
    active = query.trim() || index < 0 ? 0 : index
  })

  $effect(() => {
    list?.querySelector<HTMLElement>(`[data-index="${active}"]`)?.scrollIntoView({ block: 'nearest' })
  })

  function pick(next: string | null) {
    if (onresult) {
      onresult({ value: next })
      return
    }
    onpick?.(next)
    onclose?.()
  }

  function columns(): number {
    if (!list) return 1
    const grid = list.querySelector<HTMLElement>('[data-grid]')
    return grid ? getComputedStyle(grid).gridTemplateColumns.split(' ').length : 1
  }

  function keydown(e: KeyboardEvent) {
    const steps: Record<string, number> = { ArrowDown: columns(), ArrowUp: -columns(), ArrowRight: 1, ArrowLeft: -1 }
    if (e.key in steps && steps[e.key] !== 0) {
      e.preventDefault()
      active = Math.max(0, Math.min(icons.length - 1, active + steps[e.key]))
      return
    }
    if (e.key === 'Enter' && icons[active] !== undefined) {
      e.preventDefault()
      pick(icons[active])
    }
  }
</script>

{#snippet body()}
  <div class="flex flex-col gap-3 p-4" role="presentation" onkeydown={keydown}>
    <div class="flex items-center gap-3">
      <span class="flex size-9 shrink-0 items-center justify-center rounded-[0.5rem] bg-paper-3 text-[18px] text-ink">
        <Icon icon={value ?? fallback ?? 'lucide:circle-dashed'} />
      </span>
      <Field data-testid="icon-picker-search" bind:value={query} placeholder={names.length ? t('app.iconPicker.searchCount', { count: names.length }) : t('app.iconPicker.search')} aria-label={t('app.iconPicker.search')} autocomplete="off" />
      {#if value && fallback}
        <Button size="sm" icon="lucide:rotate-ccw" class="shrink-0" onclick={() => pick(null)}>{resetLabel ?? t('app.iconPicker.useDefault')}</Button>
      {/if}
    </div>
    <div bind:this={list} class="contents">
      {#if failed}
        <p class="text-[13px] text-ink-3">{t('app.iconPicker.failed')}</p>
      {:else if !names.length}
        <p class="text-[13px] text-ink-3">{t('app.iconPicker.loading')}</p>
      {:else if !icons.length}
        <p class="text-[13px] text-ink-3">{t('app.iconPicker.noMatch', { query })}</p>
      {:else}
        <div data-grid class="grid grid-cols-[repeat(auto-fill,minmax(2.5rem,1fr))] gap-1">
          {#each icons as icon, index (icon)}
            <button
              type="button"
              data-testid="icon-option"
              data-value={icon}
              data-index={index}
              class="flex aspect-square items-center justify-center rounded-[0.5rem] text-[16px] {icon === value ? 'bg-accent-soft text-accent' : index === active ? 'bg-paper-3 text-ink' : 'text-ink-2 hover:bg-paper-3 hover:text-ink'}"
              title={icon.slice(7)}
              aria-label={icon.slice(7)}
              aria-pressed={icon === value}
              onclick={() => pick(icon)}
            >
              <Icon {icon} />
            </button>
          {/each}
        </div>
      {/if}
    </div>
  </div>
{/snippet}

{#snippet footer()}
    <span class="text-[12px] text-ink-3">{t('app.iconPicker.shown', { shown: icons.length, total: names.length })}</span>
    <span class="ml-auto"></span>
    <Button size="sm" keys="esc" onclick={() => onclose?.()}>{t('common.close')}</Button>
{/snippet}

{#if inDialog}
  <Sheet label={label ?? t('app.iconPicker.title')} width="34rem" testid="icon-picker" onclose={() => onclose?.()} {footer}>{@render body()}</Sheet>
{/if}
