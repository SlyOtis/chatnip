<script lang="ts">
  import Icon from '@iconify/svelte'
  import type { CalendarEvent } from './types'
  import ProviderIcon from '$lib/components/icons/ProviderIcon.svelte'
  import { eventColour, joinUrl, sourceMarks } from '$lib/calendar'
  import { formatDate, t } from '$lib/i18n.svelte'
  import { showTooltip } from '$lib/tooltip'

  interface Props {
    event: CalendarEvent
    compact: boolean
    part?: 'single' | 'first' | 'middle' | 'last'
    selected?: boolean
    conflict?: boolean
    tip?: boolean
    row?: boolean
    onclick: () => void
    onpointerdown?: (e: PointerEvent) => void
  }

  let { event, compact, part = 'single', selected = false, conflict = false, tip = true, row = false, onclick, onpointerdown }: Props = $props()

  const proposed = $derived(event.status === 'proposed')
  const colour = $derived(eventColour(event) ?? 'var(--accent)')
  const marks = $derived(sourceMarks(event.sources))
  const online = $derived(!!joinUrl(event))
  const repeats = $derived(!!event.recurrence || !!event.series_id)
  const fill = $derived(`linear-gradient(135deg, color-mix(in srgb, ${colour} 78%, var(--paper-3)), color-mix(in srgb, ${colour} 46%, var(--paper-2)))`)

  function formatTime(iso: string): string {
    return formatDate(iso, { hour: '2-digit', minute: '2-digit' })
  }

  const secondary = $derived(event.all_day ? t('calendar.allDay') : `${formatTime(event.starts_at)} – ${formatTime(event.ends_at)}`)
  const chips = $derived([...new Set(event.sources.map((s) => s.calendar_name).filter(Boolean))])

  function hover(e: MouseEvent) {
    if (!tip) return
    showTooltip(e.currentTarget as HTMLElement, `${event.title}  •  ${secondary}`)
  }

  function pick(e: MouseEvent) {
    e.stopPropagation()
    onclick()
  }
</script>

<button
  type="button"
  data-testid="calendar-event"
  data-id={event.id}
  data-status={event.status}
  data-compact={compact ? '1' : undefined}
  data-row={row ? '1' : undefined}
  data-conflict={conflict ? '1' : undefined}
  data-selected={selected ? '1' : undefined}
  class="bar part-{part} {proposed ? 'is-proposed' : ''} {selected ? 'is-selected' : ''}"
  style:--bar-colour={colour}
  aria-label={conflict ? `${event.title} · ${t('calendar.grid.conflict')}` : event.title}
  onmouseenter={hover}
  onclick={pick}
  onpointerdown={onpointerdown}
>
  {#if !proposed}<span class="bar-fill" style:background={fill} aria-hidden="true"></span>{/if}
  <span class="bar-content">
    {#if row}
      <span class="row-pill">{secondary}</span>
      <span class="row-name">{event.title}{#if conflict}<Icon icon="lucide:triangle-alert" class="bar-glyph bar-warn" />{/if}{#if repeats}<Icon icon="lucide:repeat" class="bar-glyph" />{/if}{#if online}<Icon icon="lucide:video" class="bar-glyph" />{/if}</span>
      {#if event.location}<span class="row-secondary">{event.location}</span>{/if}
      <span class="row-chips">
        {#if proposed}<span class="row-chip">{t('calendar.status.proposed')}</span>{/if}
        {#each chips as chip (chip)}<span class="row-chip">{chip}</span>{/each}
      </span>
    {:else if compact}
      <span class="bar-compact">{#if !event.all_day}<span class="bar-time">{formatTime(event.starts_at)}</span>{/if}{event.title}{#if repeats}<Icon icon="lucide:repeat" class="bar-glyph" />{/if}{#if conflict}<Icon icon="lucide:triangle-alert" class="bar-glyph bar-warn" />{/if}</span>
    {:else}
      <span class="bar-primary">
        <span class="bar-title">{event.title}</span>
        {#if conflict}<Icon icon="lucide:triangle-alert" class="bar-glyph bar-warn" />{/if}
        {#if repeats}<Icon icon="lucide:repeat" class="bar-glyph" />{/if}
        {#if online}<Icon icon="lucide:video" class="bar-glyph" />{/if}
        <ProviderIcon providers={marks} size="xs" max={3} />
      </span>
      {#if proposed}<span class="bar-status">{t('calendar.status.proposed')}</span>{/if}
      <span class="bar-secondary">{secondary}</span>
      {#if event.location}
        <span class="bar-secondary bar-place"><Icon icon="lucide:map-pin" class="bar-glyph" />{event.location}</span>
      {/if}
    {/if}
  </span>
</button>

<style>
  .bar {
    position: relative;
    display: block;
    width: 100%;
    height: 100%;
    min-width: 0;
    min-height: 0;
    padding: 0;
    border: 0;
    border-radius: 0.375rem;
    background: var(--paper-2);
    color: var(--ink);
    font: inherit;
    text-align: left;
    cursor: pointer;
    overflow: hidden;
    user-select: none;
    transition:
      filter 0.1s ease,
      box-shadow 0.15s ease;
  }
  .bar:hover {
    filter: brightness(1.06);
    box-shadow: 0 1px 4px rgb(0 0 0 / 0.18);
  }
  .bar:focus-visible,
  .bar.is-selected {
    outline: 2px solid var(--accent);
    outline-offset: 1px;
  }
  .bar.part-first {
    border-bottom-left-radius: 0;
    border-bottom-right-radius: 0;
  }
  .bar.part-middle {
    border-radius: 0;
  }
  .bar.part-last {
    border-top-left-radius: 0;
    border-top-right-radius: 0;
  }
  .bar[data-compact].part-first {
    border-radius: 0.375rem 0 0 0.375rem;
  }
  .bar[data-compact].part-last {
    border-radius: 0 0.375rem 0.375rem 0;
  }
  .bar.is-proposed {
    background: transparent;
    outline: 1px dashed var(--line-strong);
    outline-offset: -1px;
    color: var(--ink-2);
  }
  .bar.is-proposed.is-selected {
    outline: 2px solid var(--accent);
    outline-offset: 1px;
  }
  .bar-fill {
    position: absolute;
    inset: 0;
    pointer-events: none;
  }
  .bar-content {
    position: absolute;
    inset: 0;
    display: flex;
    flex-direction: column;
    gap: 0.05rem;
    padding: 0.25rem 0.5rem;
    overflow: hidden;
    pointer-events: none;
    text-shadow: 0 1px 2px rgb(0 0 0 / 0.35);
  }
  .bar[data-compact] .bar-content {
    flex-direction: row;
    align-items: center;
    gap: 0.35rem;
    padding: 0 0.4rem;
  }
  .bar[data-row] {
    height: auto;
    min-height: 2.5rem;
  }
  .bar[data-row] .bar-content {
    position: relative;
    flex-direction: row;
    flex-wrap: wrap;
    align-items: center;
    gap: 0.375rem 0.625rem;
    padding: 0.4375rem 0.8rem;
  }
  .row-pill {
    padding: 0.15rem 0.5rem;
    font-size: 0.75rem;
    font-weight: 600;
    font-variant-numeric: tabular-nums;
    white-space: nowrap;
  }
  .row-name {
    display: flex;
    align-items: center;
    gap: 0.35rem;
    padding: 0.125rem 0.4375rem;
    font-size: 0.8125rem;
    font-weight: 700;
  }
  .row-secondary {
    flex: 1 1 8rem;
    min-width: 0;
    overflow: hidden;
    font-size: 0.6875rem;
    text-overflow: ellipsis;
    white-space: nowrap;
    opacity: 0.7;
  }
  .row-chips {
    display: inline-flex;
    flex-wrap: wrap;
    gap: 0.3rem;
    margin-left: auto;
  }
  .row-chip {
    padding: 0.08rem 0.72rem;
    border: 1px solid color-mix(in srgb, currentColor, transparent 78%);
    border-radius: 9999px;
    background: color-mix(in srgb, currentColor, transparent 88%);
    font-size: 0.625rem;
    font-weight: 600;
    white-space: nowrap;
  }
  .bar-primary {
    display: flex;
    align-items: center;
    gap: 0.35rem;
    min-width: 0;
    font-size: 0.8125rem;
    font-weight: 700;
    letter-spacing: 0.01em;
    line-height: 1.2;
  }
  .bar-title {
    min-width: 0;
    flex: 1 1 auto;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .bar-status {
    align-self: flex-start;
    max-width: 100%;
    padding: 0 0.5em;
    border-radius: 9999px;
    background: color-mix(in oklab, currentColor, transparent 82%);
    font-size: 0.625rem;
    font-weight: 600;
    line-height: 1.5;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .bar-secondary {
    display: flex;
    align-items: center;
    gap: 0.25rem;
    font-family: var(--font-mono);
    font-size: 0.6875rem;
    font-weight: 500;
    opacity: 0.88;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
    max-width: 100%;
  }
  .bar-place {
    font-family: inherit;
  }
  .bar-compact {
    display: flex;
    align-items: center;
    gap: 0.35rem;
    min-width: 0;
    font-size: 0.6875rem;
    font-weight: 600;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .bar-time {
    font-family: var(--font-mono);
    opacity: 0.85;
  }
  .bar :global(.bar-glyph) {
    flex: 0 0 auto;
    font-size: 0.75rem;
  }
  .bar :global(.bar-warn) {
    color: var(--signal);
  }
  @container (max-height: 2.6rem) {
    .bar-secondary {
      display: none;
    }
  }
  @container (max-height: 3.6rem) {
    .bar-status,
    .bar-place {
      display: none;
    }
  }
</style>
