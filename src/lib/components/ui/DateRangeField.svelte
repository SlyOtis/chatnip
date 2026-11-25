<script module lang="ts">
  import type { DatePreset, DateRange } from './DateDropdown.svelte'
  export { formatEdge, previewRange, resolvePreset, selectDay } from './DateDropdown.svelte'

  export type DateField = 'day' | 'month' | 'year'
  export type Edge = 'start' | 'end'
  export type Hints = Record<DateField, string>
  export type Part = Pick<Intl.DateTimeFormatPart, 'type' | 'value'>
  export type TypeStep = { kind: 'next' } | { kind: 'skip' } | { kind: 'write'; raw: string; advance: boolean }

  export interface MaskToken {
    field: DateField | null
    text: string
    size: number
    edge: Edge
    year: boolean
    named: boolean
  }

  export const FIELD_CEILING: Record<DateField, number> = { day: 31, month: 12, year: 9999 }

  const FIELDS: DateField[] = ['day', 'month', 'year']
  const DIGITS = /^\d+$/

  const pad2 = (n: number): string => String(n).padStart(2, '0')

  export function maskTokens(parts: Part[], edge: Edge): MaskToken[] {
    const kept = parts
      .filter((part) => part.type === 'literal' || FIELDS.includes(part.type as DateField))
      .reduce<Part[]>((acc, part) => {
        const last = acc[acc.length - 1]
        if (part.type === 'literal' && (!last || last.type === 'literal')) return acc
        acc.push(part)
        return acc
      }, [])
    const trimmed = kept[kept.length - 1]?.type === 'literal' ? kept.slice(0, -1) : kept
    const yearAt = trimmed.findIndex((part) => part.type === 'year')
    const besideYear = yearAt > 0 ? yearAt - 1 : yearAt + 1
    return trimmed.map((part, index) => {
      const year = yearAt >= 0 && (index === yearAt || index === besideYear)
      if (part.type === 'literal') return { field: null, text: part.value, size: 0, edge, year, named: false }
      const field = part.type as DateField
      return {
        field,
        text: '',
        size: field === 'year' && part.value.length !== 2 ? 4 : 2,
        edge,
        year,
        named: field === 'month' && !DIGITS.test(part.value)
      }
    })
  }

  export function rangeTokens(parts: Part[]): MaskToken[] {
    return [...maskTokens(parts, 'start'), { field: null, text: ' – ', size: 0, edge: 'start', year: false, named: false }, ...maskTokens(parts, 'end')]
  }

  export function monthMatches(raw: string, names: string[], locale?: string): number[] {
    const needle = raw.toLocaleLowerCase(locale)
    return names.reduce<number[]>((acc, name, index) => {
      if (name.toLocaleLowerCase(locale).startsWith(needle)) acc.push(index + 1)
      return acc
    }, [])
  }

  export function numberOf(field: DateField, raw: string, names: string[], locale?: string): number | null {
    if (!raw) return null
    if (field === 'month' && !DIGITS.test(raw)) {
      const matched = monthMatches(raw, names, locale)
      return matched.length === 1 ? matched[0] : null
    }
    if (!DIGITS.test(raw)) return null
    const numeric = field === 'year' && raw.length < 3 ? 2000 + (Number(raw) % 100) : Number(raw)
    return numeric >= 1 ? numeric : null
  }

  export function isDone(token: MaskToken, raw: string, names: string[], locale?: string): boolean {
    const field = token.field
    if (!raw || !field) return false
    if (field === 'month' && !DIGITS.test(raw)) return monthMatches(raw, names, locale).length === 1
    if (field === 'year') return raw.length >= token.size
    return raw.length >= 2 || Number(raw) * 10 > FIELD_CEILING[field]
  }

  export function digitsOf(date: Date, token: MaskToken): string {
    if (token.field === 'day') return pad2(date.getDate())
    if (token.field === 'month') return pad2(date.getMonth() + 1)
    return String(date.getFullYear())
  }

  export function entriesOf(tokens: MaskToken[], range: DateRange): string[] {
    return tokens.map((token) => {
      if (!token.field) return ''
      const date = token.edge === 'end' ? range.end : range.start
      return date ? digitsOf(date, token) : ''
    })
  }

  export function hintOf(token: MaskToken, names: string[], hints: Hints): string {
    if (token.field === 'month') return hints.month.repeat(token.named ? Math.max(...names.map((name) => name.length)) : 2)
    if (token.field === 'year') return hints.year.repeat(token.size)
    return hints.day.repeat(2)
  }

  export function slotText(token: MaskToken, raw: string, names: string[], hints: Hints, locale?: string): string {
    if (!token.field) return token.text
    if (!raw) return hintOf(token, names, hints)
    if (!isDone(token, raw, names, locale)) return raw
    const numeric = numberOf(token.field, raw, names, locale)
    if (numeric === null) return raw
    if (token.field === 'month') return token.named ? names[numeric - 1] : pad2(Math.min(numeric, 12))
    if (token.field === 'year') return token.size === 2 ? pad2(numeric % 100) : String(numeric)
    return pad2(Math.min(numeric, 31))
  }

  export function slotsSet(tokens: MaskToken[], entries: string[], names: string[], locale?: string): boolean {
    return tokens.every((token, index) => !token.field || isDone(token, entries[index] ?? '', names, locale))
  }

  export function dateOf(tokens: MaskToken[], entries: string[], edge: Edge, names: string[], locale?: string): Date | null {
    const parts: Partial<Record<DateField, number>> = {}
    tokens.forEach((token, index) => {
      if (!token.field || token.edge !== edge) return
      const numeric = numberOf(token.field, entries[index] ?? '', names, locale)
      if (numeric !== null) parts[token.field] = numeric
    })
    if (parts.year === undefined || parts.month === undefined || parts.day === undefined) return null
    const built = new Date(2000, 0, 1)
    built.setFullYear(parts.year, parts.month - 1, parts.day)
    if (built.getFullYear() !== parts.year || built.getMonth() !== parts.month - 1 || built.getDate() !== parts.day) return null
    return built
  }

  export function rangeOf(tokens: MaskToken[], entries: string[], names: string[], locale?: string, min: Date | null = null, max: Date | null = null): DateRange | null {
    const start = dateOf(tokens, entries, 'start', names, locale)
    const end = dateOf(tokens, entries, 'end', names, locale)
    if (!start || !end || end < start) return null
    for (const date of [start, end]) {
      if (min && date < min) return null
      if (max && date > max) return null
    }
    return { start, end }
  }

  export function typeStep(token: MaskToken, held: string, key: string, names: string[], locale?: string): TypeStep {
    if (!token.field) return { kind: 'skip' }
    const letters = token.field === 'month' && token.named && /\p{L}/u.test(key)
    if (!letters && !/\d/.test(key)) return { kind: 'next' }
    const mixed = letters !== (held !== '' && !DIGITS.test(held))
    const raw = (mixed || isDone(token, held, names, locale) ? '' : held) + key
    if (token.field === 'month' && letters && !monthMatches(raw, names, locale).length) return { kind: 'skip' }
    return { kind: 'write', raw, advance: isDone(token, raw, names, locale) }
  }

  export function todayOf(field: DateField, today: Date): number {
    if (field === 'day') return today.getDate()
    if (field === 'month') return today.getMonth() + 1
    return today.getFullYear()
  }

  export function nudgeEntry(token: MaskToken, raw: string, direction: number, today: Date, names: string[], locale?: string): string {
    const field = token.field
    if (!field) return raw
    const held = numberOf(field, raw, names, locale)
    const span = FIELD_CEILING[field]
    const next = held === null ? todayOf(field, today) : field === 'year' ? Math.min(Math.max(held + direction, 1), FIELD_CEILING.year) : 1 + ((((held - 1 + direction) % span) + span) % span)
    return field === 'year' ? String(next) : pad2(next)
  }

  export function monthOfEntries(tokens: MaskToken[], entries: string[], at: number, seed: Date, names: string[], locale?: string): Date | null {
    const token = tokens[at]
    if (!token) return null
    const partial: Partial<Record<DateField, number>> = {}
    tokens.forEach((entry, index) => {
      if (!entry.field || entry.edge !== token.edge) return
      const numeric = numberOf(entry.field, entries[index] ?? '', names, locale)
      if (numeric !== null) partial[entry.field] = numeric
    })
    if (partial.month === undefined) return null
    return new Date(partial.year ?? seed.getFullYear(), partial.month - 1, 1)
  }
</script>

<script lang="ts">
  import { tick, untrack } from 'svelte'
  import { t, formatDate, intlLocale } from '$lib/i18n.svelte'
  import { anchored, boxOf } from '$lib/popover'
  import { hideTooltip, showTooltip } from '$lib/tooltip'
  import DateDropdown, { DATE_OPTIONS, formatRange } from './DateDropdown.svelte'
  import IconButton from './IconButton.svelte'

  interface Props {
    value: DateRange
    placeholder?: string
    testid?: string
    week_start?: number
    min?: Date | null
    max?: Date | null
    presets?: DatePreset[]
    disabled?: boolean
    clearable?: boolean
    onchange?: (value: DateRange) => void
  }

  let { value, placeholder, testid, week_start = 1, min = null, max = null, presets = [], disabled = false, clearable = false, onchange }: Props = $props()

  const id = $props.id()
  let trigger = $state<HTMLDivElement | null>(null)
  let meta = $state<HTMLElement | null>(null)
  let sizer = $state<HTMLElement | null>(null)
  let entries = $state<string[]>([])
  let active = $state(-1)
  let open = $state(false)
  let short = $state(false)
  let insideDown = false

  const locale = $derived(intlLocale())
  const parts = $derived(new Intl.DateTimeFormat(locale, DATE_OPTIONS).formatToParts(new Date(2001, 0, 1)))
  const tokens = $derived(rangeTokens(parts))
  const names = $derived(Array.from({ length: 12 }, (_, i) => formatDate(new Date(2001, i, 1), { month: 'short' })))
  const hints = $derived<Hints>({ day: t('calendar.range.hintDay'), month: t('calendar.range.hintMonth'), year: t('calendar.range.hintYear') })
  const slots = $derived(tokens.flatMap((token, index) => (token.field ? [index] : [])))
  const set = $derived(slotsSet(tokens, entries, names, locale))
  const filled = $derived(value.start !== null || value.end !== null)
  const fit = $derived(value.start !== null && value.end !== null && value.start.getFullYear() === value.end.getFullYear())
  const resting = $derived(active < 0 && !open && entries.every((raw) => !raw))
  const label = (field: DateField) => t(field === 'day' ? 'calendar.view.day' : field === 'month' ? 'calendar.view.month' : 'calendar.view.year')

  const panelSelected = $derived<DateRange>({ start: dateOf(tokens, entries, 'start', names, locale), end: dateOf(tokens, entries, 'end', names, locale) })
  const panelAnchor = $derived(monthOfEntries(tokens, entries, active >= 0 ? active : slots[0], value.start ?? new Date(), names, locale))

  function shows(token: MaskToken): boolean {
    return !(short && active < 0 && token.year)
  }

  function sync() {
    entries = entriesOf(tokens, value)
  }

  $effect.pre(() => {
    const next = entriesOf(tokens, value)
    untrack(() => {
      if (active < 0) entries = next
    })
  })

  function measure() {
    if (!fit || !meta || !sizer) {
      short = false
      return
    }
    short = sizer.scrollWidth > meta.getBoundingClientRect().width + 0.5
  }

  $effect(() => {
    if (!meta) return
    const observer = new ResizeObserver(measure)
    observer.observe(meta)
    return () => observer.disconnect()
  })

  $effect(() => {
    fit
    entries
    tokens
    void tick().then(measure)
  })

  $effect(() => {
    if (disabled) open = false
  })

  function openPanel() {
    if (disabled || open) return
    hideTooltip()
    open = true
  }

  function close(result?: DateRange) {
    open = false
    if (result) onchange?.(result)
  }

  function dismiss() {
    setTimeout(() => {
      if (insideDown) {
        insideDown = false
        return
      }
      open = false
    })
  }

  function down() {
    insideDown = open
    setTimeout(() => (insideDown = false))
  }

  function focusSlot(index: number) {
    active = index
    void tick().then(() => trigger?.querySelector<HTMLElement>(`[data-slot="${index}"]`)?.focus())
  }

  function stepSlot(direction: number) {
    const to = slots[slots.indexOf(active) + direction]
    if (to !== undefined) focusSlot(to)
  }

  function write(index: number, raw: string) {
    const next = [...entries]
    next[index] = raw
    entries = next
  }

  function commitTyped() {
    if (!set) return
    const next = rangeOf(tokens, entries, names, locale, min, max)
    if (next) onchange?.(next)
  }

  function nudge(index: number, direction: number) {
    write(index, nudgeEntry(tokens[index], entries[index] ?? '', direction, new Date(), names, locale))
    commitTyped()
  }

  function slotKeydown(e: KeyboardEvent, index: number) {
    if (disabled) return
    if (e.key === 'ArrowDown' && e.altKey) {
      e.preventDefault()
      openPanel()
    } else if (e.key === 'ArrowUp' || e.key === 'ArrowDown') {
      e.preventDefault()
      nudge(index, e.key === 'ArrowUp' ? 1 : -1)
    } else if (e.key === 'ArrowLeft' || e.key === 'ArrowRight') {
      e.preventDefault()
      stepSlot(e.key === 'ArrowLeft' ? -1 : 1)
    } else if (e.key === 'Backspace') {
      e.preventDefault()
      if (entries[index]) write(index, '')
      else stepSlot(-1)
    } else if (e.key === 'Enter') {
      e.preventDefault()
      commitTyped()
    }
  }

  function typeKey(index: number, key: string) {
    const step = typeStep(tokens[index], entries[index] ?? '', key, names, locale)
    if (step.kind === 'next') stepSlot(1)
    if (step.kind !== 'write') return
    write(index, step.raw)
    if (step.advance) stepSlot(1)
    commitTyped()
  }

  function slotBeforeInput(e: InputEvent, index: number) {
    e.preventDefault()
    if (disabled) return
    if (e.inputType === 'deleteContentBackward') {
      if (entries[index]) write(index, '')
      else stepSlot(-1)
      return
    }
    if (!e.inputType.startsWith('insert') || !e.data) return
    for (const key of e.data) typeKey(active >= 0 ? active : index, key)
  }

  function slotBlur() {
    requestAnimationFrame(() => {
      if (trigger?.contains(document.activeElement)) return
      active = -1
      sync()
    })
  }

  function triggerClick(e: MouseEvent) {
    if (disabled) return
    if (!(e.target as HTMLElement).closest('[data-slot]')) focusSlot(slots.find((index) => !entries[index]) ?? slots[0])
    openPanel()
  }

  function triggerKeydown(e: KeyboardEvent) {
    if (e.key === 'ArrowDown' && e.altKey) {
      e.preventDefault()
      openPanel()
    }
  }

  function clear(e: MouseEvent) {
    e.stopPropagation()
    onchange?.({ start: null, end: null })
    sync()
  }

  function showTip() {
    if (!filled || !trigger || open || disabled) return
    showTooltip(trigger, formatRange(value))
  }
</script>

<div class="relative inline-flex min-w-0 max-w-full" data-open={open ? '1' : '0'} data-disabled={disabled ? '1' : '0'}>
  <div
    bind:this={trigger}
    role="combobox"
    tabindex="-1"
    aria-label={t('calendar.range.mode')}
    aria-haspopup="dialog"
    aria-expanded={open}
    aria-controls="{id}-panel"
    class="flex min-w-0 cursor-text items-center gap-1 rounded-[0.375rem] px-1 text-[13px] font-medium leading-[1.4] text-ink hover:bg-paper-2 {disabled ? 'opacity-55' : ''}"
    onpointerdowncapture={down}
    onclick={triggerClick}
    onkeydown={triggerKeydown}
    onmouseenter={showTip}
    onfocusin={showTip}
    onfocusout={hideTooltip}
  >
    <span bind:this={meta} class="grid min-w-0 flex-[1_1_auto] grid-cols-[minmax(0,max-content)] overflow-hidden">
      <span bind:this={sizer} aria-hidden="true" class="invisible col-start-1 row-start-1 h-0 overflow-hidden whitespace-nowrap tabular-nums {resting ? '[contain:inline-size]' : ''}">{#each tokens as token, index (index)}<span class={token.field ? 'px-[0.05em]' : 'whitespace-pre'}>{slotText(token, entries[index] ?? '', names, hints, locale)}</span>{/each}</span>
      <span data-testid={testid} data-fit={fit ? '1' : null} data-short={short ? '1' : null} class="col-start-1 row-start-1 min-w-0 truncate tabular-nums {resting ? 'opacity-0 [contain:inline-size]' : ''}">{#each tokens as token, index (index)}{#if shows(token)}{#if token.field}<span
              class="rounded-[0.25rem] px-[0.05em] caret-transparent outline-none focus:bg-accent focus:text-accent-ink {entries[index] ? '' : 'text-ink-3'}"
              data-slot={index}
              role="spinbutton"
              tabindex={disabled ? undefined : 0}
              contenteditable={disabled ? 'false' : 'true'}
              inputmode="numeric"
              spellcheck="false"
              aria-label={label(token.field)}
              aria-valuenow={numberOf(token.field, entries[index] ?? '', names, locale) ?? undefined}
              aria-valuetext={slotText(token, entries[index] ?? '', names, hints, locale)}
              onfocus={() => (active = index)}
              onblur={slotBlur}
              onkeydown={(e) => slotKeydown(e, index)}
              onbeforeinput={(e) => slotBeforeInput(e, index)}>{slotText(token, entries[index] ?? '', names, hints, locale)}</span>{:else}<span class="whitespace-pre text-ink-2">{token.text}</span>{/if}{/if}{/each}</span>
      {#if resting}
        <span aria-hidden="true" class="pointer-events-none col-start-1 row-start-1 truncate text-ink-3">{placeholder ?? t('calendar.range.select')}</span>
      {/if}
    </span>
    {#if clearable && filled && !disabled}
      <IconButton size="sm" icon="lucide:x" label={t('common.clear')} onclick={clear} />
    {/if}
  </div>
  {#if open}
    <div id="{id}-panel" class="menu w-max min-w-72" role="dialog" aria-label={t('calendar.range.mode')} use:anchored={{ at: () => boxOf(trigger), align: 'start', onclose: dismiss }}>
      <DateDropdown selected={panelSelected} anchor={panelAnchor} {min} {max} {week_start} {presets} onpick={(next) => (entries = entriesOf(tokens, next))} onclose={close} />
    </div>
  {/if}
</div>
