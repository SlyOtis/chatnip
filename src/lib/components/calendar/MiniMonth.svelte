<script lang="ts">
  import type { CalendarEvent } from './types'
  import { IconButton } from '$lib/components/ui'
  import { addDays, localDateKey, sameDay, startOfWeek } from '$lib/dates'
  import { formatDate, t } from '$lib/i18n.svelte'

  interface Props {
    selected_date: Date
    events: CalendarEvent[]
    week_start?: number
    onpick: (date: Date) => void
  }

  let { selected_date, events, week_start = 1, onpick }: Props = $props()

  let shown = $state(new Date(selected_date.getFullYear(), selected_date.getMonth(), 1))
  let focusedKey = $state<string | null>(null)
  let grid = $state<HTMLDivElement | null>(null)

  $effect(() => {
    shown = new Date(selected_date.getFullYear(), selected_date.getMonth(), 1)
  })

  const today = new Date()
  const dayNames = $derived(Array.from({ length: 7 }, (_, i) => formatDate(addDays(startOfWeek(new Date(2024, 0, 7), week_start), i), { weekday: 'narrow' })))
  const weeks = $derived.by(() => {
    const first = startOfWeek(shown, week_start)
    const last = new Date(shown.getFullYear(), shown.getMonth() + 1, 0)
    const end = addDays(startOfWeek(last, week_start), 7)
    const out: Date[][] = []
    for (let start = first; start < end; start = addDays(start, 7)) out.push(Array.from({ length: 7 }, (_, i) => addDays(start, i)))
    return out
  })
  const marked = $derived.by(() => {
    const keys = new Set<string>()
    for (const event of events) {
      if (event.status === 'dismissed') continue
      const start = new Date(event.starts_at)
      const end = new Date(Math.max(new Date(event.ends_at).getTime() - 1, start.getTime()))
      for (let day = new Date(start.getFullYear(), start.getMonth(), start.getDate()); day <= end; day = addDays(day, 1)) keys.add(localDateKey(day))
    }
    return keys
  })
  const label = $derived.by(() => {
    const text = formatDate(shown, { month: 'long', year: 'numeric' })
    return text.charAt(0).toUpperCase() + text.slice(1)
  })

  function move(months: number) {
    shown = new Date(shown.getFullYear(), shown.getMonth() + months, 1)
  }

  function focusDay(date: Date) {
    focusedKey = localDateKey(date)
    if (date.getMonth() !== shown.getMonth()) shown = new Date(date.getFullYear(), date.getMonth(), 1)
    requestAnimationFrame(() => grid?.querySelector<HTMLElement>(`[data-date="${localDateKey(date)}"]`)?.focus())
  }

  function keydown(e: KeyboardEvent, day: Date) {
    const steps: Record<string, number> = { ArrowLeft: -1, ArrowRight: 1, ArrowUp: -7, ArrowDown: 7 }
    if (e.key in steps) {
      e.preventDefault()
      focusDay(addDays(day, steps[e.key]))
    } else if (e.key === 'PageUp' || e.key === 'PageDown') {
      e.preventDefault()
      move(e.key === 'PageUp' ? -1 : 1)
    } else if (e.key === 'Enter' || e.key === ' ') {
      e.preventDefault()
      onpick(day)
    }
  }
</script>

<div data-testid="calendar-mini-month" class="select-none px-3 pb-2 pt-1">
  <div class="flex h-8 items-center gap-1">
    <span class="min-w-0 flex-1 truncate text-[12.5px] font-semibold text-ink">{label}</span>
    <IconButton testid="calendar-mini-prev" size="sm" icon="lucide:chevron-left" label={t('common.previous')} onclick={() => move(-1)} />
    <IconButton testid="calendar-mini-next" size="sm" icon="lucide:chevron-right" label={t('common.next')} onclick={() => move(1)} />
  </div>
  <div bind:this={grid} class="grid grid-cols-7 gap-y-0.5" role="grid" aria-label={label}>
    {#each dayNames as name, i (i)}
      <span class="text-center font-mono text-[10px] text-ink-3">{name}</span>
    {/each}
    {#each weeks as week, w (w)}
      {#each week as day (day.getTime())}
        {@const key = localDateKey(day)}
        {@const inMonth = day.getMonth() === shown.getMonth()}
        {@const picked = sameDay(day, selected_date)}
        <button
          type="button"
          role="gridcell"
          data-testid="calendar-mini-day"
          data-date={key}
          aria-selected={picked}
          tabindex={(focusedKey ?? localDateKey(selected_date)) === key ? 0 : -1}
          class="relative mx-auto flex aspect-square w-full max-w-7 items-center justify-center rounded-full font-mono text-[11px] {picked ? 'bg-accent text-accent-ink' : sameDay(day, today) ? 'font-bold text-accent' : inMonth ? 'text-ink hover:bg-paper-2' : 'text-ink-3/60 hover:bg-paper-2'}"
          onclick={() => onpick(day)}
          onkeydown={(e) => keydown(e, day)}
        >
          {day.getDate()}
          {#if marked.has(key)}
            <span class="absolute bottom-0.5 size-1 rounded-full {picked ? 'bg-accent-ink' : 'bg-accent'}"></span>
          {/if}
        </button>
      {/each}
    {/each}
  </div>
</div>
