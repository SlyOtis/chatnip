<script module lang="ts">
  import { addDays, startOfDay, startOfWeek } from '$lib/dates'
  import { formatDate } from '$lib/i18n.svelte'

  export interface DateRange {
    start: Date | null
    end: Date | null
  }

  export interface DatePreset {
    label: string
    value: DateRange | ((today: Date) => DateRange)
  }

  export const DATE_OPTIONS: Intl.DateTimeFormatOptions = { day: '2-digit', month: '2-digit', year: 'numeric' }

  export function formatEdge(date: Date): string {
    return formatDate(date, DATE_OPTIONS)
  }

  export function formatRange(range: DateRange): string {
    if (range.start && range.end) return `${formatEdge(range.start)} – ${formatEdge(range.end)}`
    if (range.start) return `${formatEdge(range.start)} – …`
    if (range.end) return `… – ${formatEdge(range.end)}`
    return ''
  }

  export function stampOf(range: DateRange): string {
    return `${range.start ? startOfDay(range.start) : ''}:${range.end ? startOfDay(range.end) : ''}`
  }

  export function selectDay(draft: DateRange, day: Date): DateRange {
    if (!draft.start || draft.end) return { start: day, end: null }
    if (startOfDay(day) < startOfDay(draft.start)) return { start: day, end: null }
    return { start: draft.start, end: day }
  }

  export function previewRange(draft: DateRange, hover: Date | null): DateRange {
    if (draft.start && !draft.end && hover && startOfDay(hover) >= startOfDay(draft.start)) return { start: draft.start, end: hover }
    return draft
  }

  export function resolvePreset(preset: DatePreset, today: Date): DateRange {
    return typeof preset.value === 'function' ? preset.value(today) : preset.value
  }

  export function clampMonth(date: Date, min: Date | null, max: Date | null): Date {
    const month = new Date(date.getFullYear(), date.getMonth(), 1)
    if (min && month < new Date(min.getFullYear(), min.getMonth(), 1)) return new Date(min.getFullYear(), min.getMonth(), 1)
    if (max && month > new Date(max.getFullYear(), max.getMonth(), 1)) return new Date(max.getFullYear(), max.getMonth(), 1)
    return month
  }

  export function weeksOf(shown: Date, week_start: number): Date[][] {
    const first = startOfWeek(shown, week_start)
    const last = new Date(shown.getFullYear(), shown.getMonth() + 1, 0)
    const end = addDays(startOfWeek(last, week_start), 7)
    const out: Date[][] = []
    for (let start = first; start < end; start = addDays(start, 7)) out.push(Array.from({ length: 7 }, (_, i) => addDays(start, i)))
    return out
  }

  export function yearsOf(cursor: number, min: Date | null, max: Date | null): number[] {
    const half = 30
    const first = min ? min.getFullYear() : Math.min(cursor, max?.getFullYear() ?? cursor) - half
    const last = max ? max.getFullYear() : Math.max(cursor, first) + half
    const out: number[] = []
    for (let year = first; year <= last; year++) out.push(year)
    return out
  }
</script>

<script lang="ts">
  import Icon from '@iconify/svelte'
  import { untrack } from 'svelte'
  import Button from './Button.svelte'
  import IconButton from './IconButton.svelte'
  import { sameDay } from '$lib/dates'
  import { t } from '$lib/i18n.svelte'
  import { showTooltip } from '$lib/tooltip'

  interface Props {
    selected: DateRange
    anchor?: Date | null
    min?: Date | null
    max?: Date | null
    week_start?: number
    presets?: DatePreset[]
    onpick: (value: DateRange) => void
    onclose: (value?: DateRange) => void
  }

  let { selected, anchor = null, min = null, max = null, week_start = 1, presets = [], onpick, onclose }: Props = $props()

  const today = new Date()
  const day = (date: Date) => new Date(startOfDay(date))
  const draftOf = (range: DateRange): DateRange => ({ start: range.start ? day(range.start) : null, end: range.end ? day(range.end) : null })

  let draft = $state<DateRange>(untrack(() => draftOf(selected)))
  let shown = $state(untrack(() => clampMonth(anchor ?? selected.start ?? selected.end ?? today, min, max)))
  let hover = $state<Date | null>(null)
  let yearOpen = $state(false)
  let yearList = $state<HTMLDivElement | null>(null)
  let seenSelected = untrack(() => stampOf(selected))

  const view = $derived(previewRange(draft, hover))
  const weeks = $derived(weeksOf(shown, week_start))
  const dayNames = $derived(Array.from({ length: 7 }, (_, i) => formatDate(addDays(startOfWeek(new Date(2024, 0, 7), week_start), i), { weekday: 'narrow' })))
  const years = $derived(yearsOf(shown.getFullYear(), min, max))
  const label = $derived.by(() => {
    const text = formatDate(shown, { month: 'long', year: 'numeric' })
    return text.charAt(0).toUpperCase() + text.slice(1)
  })
  const head = $derived(formatRange(draft) || t('calendar.range.select'))
  const canPrev = $derived(!min || new Date(shown.getFullYear(), shown.getMonth(), 1) > new Date(min.getFullYear(), min.getMonth(), 1))
  const canNext = $derived(!max || new Date(shown.getFullYear(), shown.getMonth(), 1) < new Date(max.getFullYear(), max.getMonth(), 1))
  const complete = $derived(draft.start !== null && draft.end !== null)
  const todayBlocked = $derived(blocked(today))
  const shownPresets = $derived(presets.map((preset) => ({ preset, value: draftOf(resolvePreset(preset, today)) })))

  function blocked(date: Date): boolean {
    const ms = startOfDay(date)
    return (min !== null && ms < startOfDay(min)) || (max !== null && ms > startOfDay(max))
  }

  function commit(next: DateRange) {
    const before = stampOf(draft)
    draft = next
    if (stampOf(next) === before || stampOf(next) === stampOf(selected)) return
    onpick(next)
  }

  $effect(() => {
    const incoming = stampOf(selected)
    untrack(() => {
      if (incoming === seenSelected) return
      seenSelected = incoming
      if (incoming !== stampOf(draft)) draft = draftOf(selected)
    })
  })

  $effect(() => {
    if (anchor) shown = clampMonth(anchor, min, max)
  })

  $effect(() => {
    if (!yearOpen || !yearList) return
    const active = yearList.querySelector<HTMLElement>('[aria-current="true"]')
    if (active) yearList.scrollTo({ top: Math.max(0, active.offsetTop - yearList.clientHeight / 2 + active.offsetHeight / 2) })
  })

  function move(months: number) {
    if (months < 0 ? !canPrev : !canNext) return
    shown = new Date(shown.getFullYear(), shown.getMonth() + months, 1)
  }

  function pickDay(date: Date) {
    if (blocked(date)) return
    commit(selectDay(draft, day(date)))
  }

  function pickYear(year: number) {
    shown = clampMonth(new Date(year, shown.getMonth(), 1), min, max)
    yearOpen = false
  }

  function pickPreset(value: DateRange) {
    commit(value)
    const start = value.start ?? value.end
    if (start) shown = clampMonth(start, min, max)
  }

  function goToday() {
    shown = clampMonth(today, min, max)
    if (todayBlocked) return
    commit({ start: day(today), end: null })
  }

  function confirm() {
    if (complete) onclose(draft)
  }

  function headTip(e: MouseEvent & { currentTarget: HTMLElement }) {
    const el = e.currentTarget
    if (el.scrollWidth > el.clientWidth + 1) showTooltip(el, head)
  }
</script>

<div data-testid="date-range-panel" class="flex flex-col">
  <div class="flex items-baseline gap-2 whitespace-nowrap px-3 pb-2 pt-1.5">
    <span class="shrink-0 text-[11.5px] text-ink-3">{t('calendar.range.mode')}</span>
    <span data-testid="date-range-head" class="min-w-0 truncate text-[13px] font-medium tabular-nums text-ink" onmouseenter={headTip} role="presentation">{head}</span>
  </div>
  <div class="menu-sep"></div>
  <div class="px-2 pb-2">
    <div class="flex h-8 items-center gap-1">
      <button type="button" data-testid="date-range-month" aria-expanded={yearOpen} class="flex h-7 items-center gap-1 rounded-[0.5rem] px-2 text-[13px] font-semibold text-ink hover:bg-paper-3" onclick={() => (yearOpen = !yearOpen)}>
        {label}
        <Icon icon="lucide:chevron-right" class="text-[13px] text-ink-3 {yearOpen ? 'rotate-90' : ''}" />
      </button>
      <div class="flex-1"></div>
      <IconButton testid="date-range-prev" size="sm" icon="lucide:chevron-left" label={t('common.previous')} disabled={!canPrev} onclick={() => move(-1)} />
      <IconButton testid="date-range-next" size="sm" icon="lucide:chevron-right" label={t('common.next')} disabled={!canNext} onclick={() => move(1)} />
    </div>
    {#if yearOpen}
      <div bind:this={yearList} data-testid="date-range-years" class="relative grid max-h-56 grid-cols-3 gap-1 overflow-y-auto py-1">
        {#each years as year (year)}
          <button type="button" data-testid="date-range-year" aria-current={year === shown.getFullYear()} class="rounded-full py-1.5 text-[12.5px] tabular-nums {year === shown.getFullYear() ? 'bg-accent text-accent-ink' : 'text-ink hover:bg-paper-3'}" onclick={() => pickYear(year)}>{year}</button>
        {/each}
      </div>
    {:else}
      <div class="grid grid-cols-7 gap-y-0.5" role="grid" aria-label={label} tabindex="-1" onmouseleave={() => (hover = null)}>
        {#each dayNames as name, i (i)}
          <span class="py-1 text-center font-mono text-[10px] text-ink-3">{name}</span>
        {/each}
        {#each weeks as week, w (w)}
          {#each week as date (date.getTime())}
            {@const off = blocked(date)}
            {@const from = view.start !== null && sameDay(date, view.start)}
            {@const to = view.end !== null && sameDay(date, view.end)}
            {@const between = view.start !== null && view.end !== null && startOfDay(date) > startOfDay(view.start) && startOfDay(date) < startOfDay(view.end)}
            <button
              type="button"
              role="gridcell"
              data-testid="date-range-day"
              data-date={`${date.getFullYear()}-${String(date.getMonth() + 1).padStart(2, '0')}-${String(date.getDate()).padStart(2, '0')}`}
              aria-selected={from || to || between}
              disabled={off}
              class="relative flex aspect-square w-full items-center justify-center text-[12.5px] tabular-nums disabled:cursor-default {from || to ? 'bg-accent text-accent-ink' : between ? 'bg-accent-soft text-ink' : off ? 'text-ink-3/40' : sameDay(date, today) ? 'font-bold text-accent hover:bg-paper-3' : date.getMonth() === shown.getMonth() ? 'text-ink hover:bg-paper-3' : 'text-ink-3/60 hover:bg-paper-3'} {between ? 'rounded-none' : from && to ? 'rounded-full' : from ? (view.end ? 'rounded-l-full' : 'rounded-full') : to ? 'rounded-r-full' : 'rounded-full'}"
              onmouseenter={() => (hover = off ? hover : date)}
              onclick={() => pickDay(date)}
            >
              {date.getDate()}
            </button>
          {/each}
        {/each}
      </div>
    {/if}
  </div>
  {#if shownPresets.length}
    <div data-testid="date-range-presets" class="flex flex-wrap gap-1.5 px-3 pb-2">
      {#each shownPresets as { preset, value } (preset.label)}
        {@const on = stampOf(value) === stampOf(draft)}
        <button type="button" data-testid="date-range-preset" aria-pressed={on} class:is-active={on} class="hairline h-6 rounded-full px-2.5 text-[12px] {on ? 'bg-accent text-accent-ink' : 'text-ink-2 hover:bg-paper-3 hover:text-ink'}" onclick={() => pickPreset(value)}>{preset.label}</button>
      {/each}
    </div>
  {/if}
  <div class="menu-sep"></div>
  <div class="flex items-center gap-1 px-1 pt-1">
    <Button testid="date-range-today" size="sm" disabled={todayBlocked} onclick={goToday}>{t('common.today')}</Button>
    <Button testid="date-range-clear" size="sm" onclick={() => commit({ start: null, end: null })}>{t('common.clear')}</Button>
    <div class="flex-1"></div>
    <Button testid="date-range-cancel" size="sm" onclick={() => onclose()}>{t('common.cancel')}</Button>
    <Button testid="date-range-confirm" size="sm" variant="primary" disabled={!complete} onclick={confirm}>{t('common.confirm')}</Button>
  </div>
</div>
