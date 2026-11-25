<script lang="ts">
  import { conversationHref } from '$lib/tauri/conversations'
  import Icon from '@iconify/svelte'
  import { onMount } from 'svelte'
  import { goto } from '$app/navigation'
  import { listen } from '@tauri-apps/api/event'
  import { openUrl } from '@tauri-apps/plugin-opener'
  import { api } from '$lib/tauri'
  import CalendarGrid from '$lib/components/calendar/CalendarGrid.svelte'
  import MiniMonth from '$lib/components/calendar/MiniMonth.svelte'
  import type { CalendarEvent, CalendarView } from '$lib/components/calendar/types'
  import type { EventDraft, EventScope, ProviderCalendar } from '$lib/tauri/types'
  import { dialogOpen, openDialog } from '$lib/dialog'
  import { Button, DateRangeField, IconButton, PageHeader, PaneGrid, Segmented, Select, Switch } from '$lib/components/ui'
  import ProviderIcon from '$lib/components/icons/ProviderIcon.svelte'
  import { calendarSetting, canEdit, connections, eventMs, fetchRange, findGaps, joinable, joinUrl, mergeWindows, navigateDate, SPAN_MAX, VIEW_LADDER, weekStartIndex, windowOf, workingHours, type RangeWindow } from '$lib/calendar'
  import { addDays } from '$lib/dates'
  import type { DateRange } from '$lib/components/ui/DateDropdown.svelte'
  import { formatDate, formatNumber, t } from '$lib/i18n.svelte'
  import { calendarCollapsedKey, layoutSettings, flag, toggleFlag } from '$lib/layoutSettings'
  import { registerShortcut } from '$lib/shortcuts'

  const STALE_MS = 5 * 60 * 1000
  const ROUTE = '/main/calendar'

  let loaded = $state<Record<string, CalendarEvent>>({})
  let windows = $state<RangeWindow[]>([])
  let generation = 0
  let proposed = $state<CalendarEvent[]>([])
  let calendars = $state<ProviderCalendar[]>([])
  const groups = $derived(connections(calendars))
  let selected_date = $state(new Date())
  let current_view = $state<CalendarView>('week')
  let span = $state(1)
  let agendaWeeks = $state(1)
  let selected_id = $state<string | null>(null)
  let now = $state(new Date())
  const spanOptions = $derived(Array.from({ length: SPAN_MAX[current_view] ?? 1 }, (_, i) => ({ value: String(i + 1), label: `×${i + 1}` })))
  let scanning = $state(false)
  let scanned = $state<number | null>(null)
  let exported = $state<string | null>(null)
  let failure = $state<string | null>(null)
  let undo = $state<{ label: string; revert: () => Promise<void> } | null>(null)

  const weekStart = $derived(weekStartIndex($layoutSettings))
  const hours = $derived(workingHours($layoutSettings))
  const hideWeekends = $derived(calendarSetting($layoutSettings, 'calendar.hideWeekends') === 'true')
  const secondZone = $derived(calendarSetting($layoutSettings, 'calendar.secondTimeZone') || null)

  const VIEW_OPTIONS = $derived([
    { value: 'year', label: t('calendar.view.year') },
    { value: 'quarter', label: t('calendar.view.quarter') },
    { value: 'month', label: t('calendar.view.month') },
    { value: 'week', label: t('calendar.view.week') },
    { value: 'day', label: t('calendar.view.day') },
    { value: 'agenda', label: t('calendar.view.agenda') }
  ])

  $effect(() => {
    current_view
    span = 1
    agendaWeeks = 1
  })

  const count = $derived(current_view === 'agenda' ? agendaWeeks : span)
  const gridSpan = $derived(current_view === 'agenda' ? agendaWeeks : span)
  const shownWindow = $derived(windowOf(current_view, selected_date, count, weekStart))
  const shownRange = $derived({ start: shownWindow.start, end: new Date(shownWindow.end.getTime() - 1) })
  const range = $derived(fetchRange(current_view, selected_date, count, weekStart))
  const rangeKey = $derived(`${range.start.getTime()}:${range.end.getTime()}`)

  const events = $derived.by(() => {
    const start = range.start.getTime()
    const end = range.end.getTime()
    return Object.values(loaded)
      .filter((event) => {
        const span = eventMs(event)
        return span.start < end && span.end > start
      })
      .sort((a, b) => a.starts_at.localeCompare(b.starts_at))
  })
  const allLoaded = $derived(Object.values(loaded))
  const selectedEvent = $derived(selected_id ? (loaded[selected_id] ?? null) : null)
  const joinNow = $derived(events.find((event) => joinable(event, now)) ?? null)

  function replaceRange(startMs: number, endMs: number, list: CalendarEvent[]) {
    const next: Record<string, CalendarEvent> = {}
    for (const event of Object.values(loaded)) {
      const span = eventMs(event)
      if (!(span.start < endMs && span.end > startMs)) next[event.id] = event
    }
    for (const event of list) next[event.id] = event
    loaded = next
  }

  async function load(start: Date, end: Date, visible: boolean) {
    const gaps = findGaps(windows, start.getTime(), end.getTime(), STALE_MS, Date.now())
    if (gaps.length === 0) return
    const mine = generation
    for (const gap of gaps) {
      try {
        const list = await api.getEvents({ start: new Date(gap.startMs).toISOString(), end: new Date(gap.endMs).toISOString() })
        if (mine !== generation) return
        replaceRange(gap.startMs, gap.endMs, list)
        windows = mergeWindows([...windows, { startMs: gap.startMs, endMs: gap.endMs, loadedAt: Date.now() }])
        failure = visible ? null : failure
      } catch (e) {
        if (visible) failure = String(e)
        return
      }
    }
  }

  async function loadVisible() {
    const { start, end } = range
    await load(start, end, true)
    const before = fetchRange(current_view, navigateDate(current_view, selected_date, -1, count), count, weekStart)
    const after = fetchRange(current_view, navigateDate(current_view, selected_date, 1, count), count, weekStart)
    load(before.start, before.end, false)
    load(after.start, after.end, false)
  }

  async function reload() {
    generation += 1
    windows = []
    try {
      const [pending, known] = await Promise.all([api.getProposedEvents(), api.getCalendars()])
      proposed = pending
      calendars = known
    } catch (e) {
      failure = String(e)
    }
    await loadVisible()
  }

  $effect(() => {
    rangeKey
    loadVisible()
  })

  onMount(() => {
    let dispose: (() => void) | undefined
    listen('events-updated', () => reload()).then((off) => (dispose = off))
    reload()
    const tick = setInterval(() => (now = new Date()), 30000)
    registerShortcut({ key: 't', route: ROUTE, description: 'calendar.shortcut.today', category: 'app.shortcutCategory.navigation', action: () => !sheetOpen() && (selected_date = new Date()) })
    registerShortcut({ key: 'k', route: ROUTE, description: 'calendar.shortcut.previous', category: 'app.shortcutCategory.navigation', action: () => !sheetOpen() && navigate(-1) })
    registerShortcut({ key: 'j', route: ROUTE, description: 'calendar.shortcut.next', category: 'app.shortcutCategory.navigation', action: () => !sheetOpen() && navigate(1) })
    VIEW_LADDER.forEach((view, i) => registerShortcut({ key: String(i + 1), route: ROUTE, description: 'calendar.shortcut.view', category: 'app.shortcutCategory.view', action: () => !sheetOpen() && (current_view = view) }))
    registerShortcut({ key: 'n', route: ROUTE, description: 'calendar.shortcut.new', category: 'app.shortcutCategory.navigation', action: () => !sheetOpen() && handleCreate(nextSlot()) })
    registerShortcut({ key: 'Enter', route: ROUTE, description: 'calendar.shortcut.open', category: 'app.shortcutCategory.navigation', action: () => !sheetOpen() && !!selectedEvent && handleEventClick(selectedEvent) })
    registerShortcut({ key: 'Delete', route: ROUTE, description: 'calendar.shortcut.delete', category: 'app.shortcutCategory.navigation', action: deleteSelected })
    registerShortcut({ key: 'Backspace', route: ROUTE, description: 'calendar.shortcut.delete', category: 'app.shortcutCategory.navigation', action: deleteSelected })
    registerShortcut({ key: 'Escape', route: ROUTE, description: 'calendar.shortcut.clear', category: 'app.shortcutCategory.navigation', action: () => (sheetOpen() || !selected_id ? false : ((selected_id = null), true)) })
    registerShortcut({ key: 'ArrowUp', route: ROUTE, description: 'calendar.shortcut.earlier', category: 'app.shortcutCategory.navigation', action: () => shiftSelected(-15 * 60 * 1000, 0) })
    registerShortcut({ key: 'ArrowDown', route: ROUTE, description: 'calendar.shortcut.later', category: 'app.shortcutCategory.navigation', action: () => shiftSelected(15 * 60 * 1000, 0) })
    registerShortcut({ key: 'ArrowLeft', route: ROUTE, description: 'calendar.shortcut.dayBefore', category: 'app.shortcutCategory.navigation', action: () => shiftSelected(0, -1) })
    registerShortcut({ key: 'ArrowRight', route: ROUTE, description: 'calendar.shortcut.dayAfter', category: 'app.shortcutCategory.navigation', action: () => shiftSelected(0, 1) })
    return () => {
      dispose?.()
      clearInterval(tick)
    }
  })

  function sheetOpen(): boolean {
    return dialogOpen()
  }

  function nextSlot(): Date {
    const at = new Date()
    at.setMinutes(Math.ceil(at.getMinutes() / 15) * 15, 0, 0)
    return at
  }

  function navigate(direction: number) {
    selected_date = navigateDate(current_view, selected_date, direction, current_view === 'agenda' ? 1 : span)
  }

  function zoomTo(view: CalendarView, date: Date) {
    current_view = view
    selected_date = date
  }

  async function handleCreate(start: Date, end: Date | null = null, all_day = false, title = '', conversation_id: string | null = null) {
    const result = await openDialog<{ created: number; failures: string[] }>(
      'event-create',
      { initial_date: start.toISOString(), initial_end: end?.toISOString() ?? null, initial_all_day: all_day, initial_title: title, conversation_id, working_hours: hours },
      { width: 480, height: 640, label: t('calendar.create.title') }
    )
    if (!result) return
    if (result.failures.length) failure = t('calendar.page.partialCreate', { count: result.created, failures: result.failures.join('; ') })
    await reload()
  }

  function handleDrop(conversation_id: string, name: string, at: Date) {
    handleCreate(at, null, false, name, conversation_id)
  }

  async function handleEventClick(event: CalendarEvent) {
    selected_id = event.id
    const result = await openDialog<{ changed: boolean }>('event-detail', { event_id: event.id, starts_at: event.starts_at, ends_at: event.ends_at }, { width: 480, height: 640, label: event.title })
    if (result?.changed) await reload()
  }

  function apply(id: string, patch: Partial<CalendarEvent>) {
    const current = loaded[id]
    if (!current) return
    loaded = { ...loaded, [id]: { ...current, ...patch } }
  }

  function draftOf(event: CalendarEvent, start: Date, end: Date): EventDraft {
    return { title: event.title, notes: event.notes, location: event.location, starts_at: start.toISOString(), ends_at: end.toISOString(), all_day: event.all_day, attendees: event.attendees, colour: event.colour, recurrence: event.recurrence }
  }

  function sourceIds(event: CalendarEvent): string[] {
    const ids = event.sources.map((s) => s.event_id)
    return ids.length ? ids : [event.id]
  }

  async function moveEvent(event: CalendarEvent, start: Date, end: Date, undoable = true) {
    if (!canEdit(event)) return
    const previous = { starts_at: event.starts_at, ends_at: event.ends_at }
    const draft = draftOf(event, start, end)
    generation += 1
    apply(event.id, { starts_at: draft.starts_at, ends_at: draft.ends_at as string })
    try {
      for (const id of sourceIds(event)) await api.putEvent({ event_id: id, draft, scope: 'this' })
      const moved = { ...event, starts_at: draft.starts_at, ends_at: draft.ends_at as string }
      undo = undoable ? { label: t('calendar.page.moved', { title: event.title, time: formatDate(start, { weekday: 'short', hour: '2-digit', minute: '2-digit' }) }), revert: () => moveEvent(moved, new Date(previous.starts_at), new Date(previous.ends_at), false) } : null
    } catch (e) {
      apply(event.id, previous)
      failure = String(e)
    }
  }

  async function copyEvents(copied: CalendarEvent[], day: Date) {
    const target = new Date(day.getFullYear(), day.getMonth(), day.getDate())
    const problems: string[] = []
    try {
      for (const event of copied) {
        const { start, end } = eventMs(event)
        const from = new Date(start)
        const days = Math.round((target.getTime() - new Date(from.getFullYear(), from.getMonth(), from.getDate()).getTime()) / (24 * 60 * 60 * 1000))
        const targets = event.sources.filter((s) => s.calendar_id && s.can_write).map((s) => s.calendar_id as string)
        const result = await api.postEvent({ draft: draftOf(event, addDays(from, days), addDays(new Date(end), days)), targets })
        problems.push(...result.failures)
      }
      if (problems.length) failure = problems.join('; ')
    } catch (e) {
      failure = String(e)
    }
    await reload()
  }

  function shiftSelected(ms: number, days: number): boolean {
    const event = selectedEvent
    if (sheetOpen() || !event || !canEdit(event)) return false
    const { start, end } = eventMs(event)
    moveEvent(event, addDays(new Date(start + ms), days), addDays(new Date(end + ms), days))
    return true
  }

  function deleteSelected(): boolean {
    const event = selectedEvent
    if (sheetOpen() || !event || !canEdit(event)) return false
    if (event.recurrence || event.series_id) {
      handleEventClick(event)
      return true
    }
    remove(event, 'this')
    return true
  }

  async function setStatus(event: CalendarEvent, status: 'confirmed' | 'dismissed') {
    try {
      await api.putEvent({ event_id: event.id, status })
      await reload()
    } catch (e) {
      failure = String(e)
    }
  }

  async function toggleCalendar(calendar: ProviderCalendar, enabled: boolean) {
    try {
      await api.putCalendar(calendar.id, enabled)
      await reload()
    } catch (e) {
      failure = String(e)
    }
  }

  async function remove(event: CalendarEvent, scope: EventScope) {
    generation += 1
    const { [event.id]: gone, ...rest } = loaded
    loaded = rest
    if (selected_id === event.id) selected_id = null
    try {
      for (const id of sourceIds(event)) await api.deleteEvent(id, scope)
      await reload()
    } catch (e) {
      if (gone) loaded = { ...loaded, [event.id]: gone }
      failure = String(e)
    }
  }

  async function scan() {
    scanning = true
    scanned = null
    try {
      scanned = (await api.postActionBackfill('find_appointments', 50)).runs
      await reload()
    } catch (e) {
      failure = String(e)
    } finally {
      scanning = false
    }
  }

  async function exportIcs() {
    try {
      exported = await api.getCalendarExport()
    } catch (e) {
      failure = String(e)
    }
  }

  async function revert() {
    const pending = undo
    undo = null
    if (pending) await pending.revert()
  }

  function proposedTime(event: CalendarEvent): string {
    const d = new Date(event.starts_at)
    const day = formatDate(d, { weekday: 'short', day: 'numeric', month: 'short' })
    return event.all_day ? day : `${day} ${formatDate(d, { hour: '2-digit', minute: '2-digit' })}`
  }

  function pickRange(picked: DateRange) {
    if (picked.start) selected_date = picked.start
  }

  function pickDay(date: Date) {
    selected_date = date
    if (current_view === 'year' || current_view === 'quarter') current_view = 'month'
  }

  const bannerKind = $derived(failure ? 'failure' : undo ? 'undo' : exported ? 'exported' : null)
</script>

<PaneGrid name="calendar" class="bg-paper" panes={[{ key: 'grid' }, { key: 'calendars', size: '22rem', min: '16rem', max: '36vw', edge: 'start' }]}>
  {#snippet pane(key)}
  {#if key === 'grid'}
  <div class="flex min-h-0 min-w-0 flex-1 flex-col">
    <PageHeader testid="calendar-header">
      {#snippet title()}
        <span class="min-w-0 truncate">{t('app.rail.calendar')}</span>
      {/snippet}
      {#snippet actions()}
        {#if joinNow}
          {@const url = joinUrl(joinNow) as string}
          <Button testid="calendar-join-now" size="sm" variant="primary" icon="lucide:video" onclick={() => openUrl(url).catch(() => {})}>{t('calendar.page.joinNow', { title: joinNow.title })}</Button>
        {/if}
        <Button testid="calendar-scan" icon="lucide:scan-search" busy={scanning} onclick={scan}>
          {t('calendar.page.scan')}
          {#if scanned !== null}
            <span data-testid="calendar-scanned" class="font-mono text-[11px] text-accent">{scanned}</span>
          {/if}
        </Button>
        <Button testid="calendar-export" icon="lucide:download" onclick={exportIcs}>{t('calendar.page.export')}</Button>
        <Button testid="calendar-create" variant="primary" icon="lucide:plus" onclick={() => handleCreate(nextSlot())}>{t('calendar.create.title')}</Button>
      {/snippet}
      {#snippet left()}
        <Segmented testid="calendar-view" bind:value={current_view} options={VIEW_OPTIONS} size="sm" label={t('calendar.page.view')} />
        {#if (SPAN_MAX[current_view] ?? 1) > 1}
          <Select testid="calendar-span" size="sm" value={String(span)} options={spanOptions} onchange={(v) => (span = Number(v))} />
        {/if}
      {/snippet}
      {#snippet right()}
        <IconButton testid="calendar-today" icon="lucide:calendar" label={t('common.today')} size="sm" onclick={() => (selected_date = new Date())} />
        <IconButton testid="calendar-prev" icon="lucide:chevron-left" label={t('common.previous')} size="sm" onclick={() => navigate(-1)} />
        <DateRangeField testid="calendar-title" value={shownRange} week_start={weekStart} onchange={pickRange} />
        <IconButton testid="calendar-next" icon="lucide:chevron-right" label={t('common.next')} size="sm" onclick={() => navigate(1)} />
      {/snippet}
    </PageHeader>

    {#if bannerKind}
      <div data-testid="calendar-banner" data-kind={bannerKind} class="flex shrink-0 items-center gap-2 border-b border-line px-4 py-1.5 text-[12.5px] {failure ? 'text-error-500' : 'text-ink-3'}">
        {#if failure}
          {failure}
        {:else if undo}
          {undo.label}
          <Button testid="calendar-undo" size="sm" variant="secondary" icon="lucide:undo-2" onclick={revert}>{t('calendar.page.undo')}</Button>
        {:else}
          {t('calendar.page.exportedTo')} <span data-testid="calendar-exported" class="font-mono">{exported}</span>
        {/if}
        <IconButton class="ml-auto" size="sm" icon="lucide:x" label={t('common.dismiss')} onclick={() => { failure = null; exported = null; undo = null }} />
      </div>
    {/if}

    <div class="min-h-0 flex-1">
      <CalendarGrid
        {events}
        view={current_view}
        span={gridSpan}
        {selected_date}
        week_start={weekStart}
        working_hours={hours}
        hide_weekends={hideWeekends}
        second_time_zone={secondZone}
        {selected_id}
        oncreate={handleCreate}
        oneventclick={handleEventClick}
        onselect={(event) => (selected_id = event?.id ?? null)}
        onmove={(event, start, end) => moveEvent(event, start, end)}
        ondrop={handleDrop}
        oncopy={copyEvents}
        onmore={() => (agendaWeeks += 1)}
        onzoom={zoomTo}
        onspan={(value) => (span = value)}
      />
    </div>
  </div>
  {:else}
  <aside class="flex min-h-0 flex-1 flex-col">
    <MiniMonth {selected_date} events={allLoaded} week_start={weekStart} onpick={pickDay} />
    {#if groups.length > 0}
      <div class="flex h-12 shrink-0 items-center gap-2 px-5 pt-1">
        <h2 class="text-[14px] font-semibold text-ink">{t('calendar.page.calendars')}</h2>
        <span class="font-mono text-[11px] text-ink-3">{calendars.filter((c) => c.enabled).length}/{calendars.length}</span>
      </div>
      <div class="max-h-[40%] shrink-0 overflow-y-auto border-b border-line px-5 pb-3">
        {#each groups as group (group.provider_id)}
          {@const folded = flag($layoutSettings, calendarCollapsedKey(group.provider_id))}
          {@const on = group.calendars.filter((c) => c.enabled).length}
          <button type="button" data-testid="calendar-group" data-id={group.provider_id} aria-expanded={!folded} class="mt-1 flex h-8 w-full items-center gap-2 rounded-[0.5rem] px-1 text-left text-[12.5px] text-ink-2 hover:bg-paper-2" onclick={() => toggleFlag(calendarCollapsedKey(group.provider_id))}>
            <Icon icon={folded ? 'lucide:chevron-right' : 'lucide:chevron-down'} class="shrink-0 text-[13px] text-ink-3" />
            <ProviderIcon providers={[group.mark]} conversationType="email" />
            <span class="min-w-0 flex-1 overflow-hidden text-ellipsis whitespace-nowrap font-medium text-ink">{group.name}</span>
            <span class="flex shrink-0 items-center gap-1">
              {#each group.calendars as calendar (calendar.id)}
                <span class="size-1.5 rounded-full {calendar.enabled ? '' : 'opacity-30'}" style:background={calendar.colour ?? 'var(--line-strong)'}></span>
              {/each}
            </span>
            <span class="shrink-0 font-mono text-[11px] text-ink-3">{on}/{group.calendars.length}</span>
          </button>
          {#each folded ? [] : group.calendars as calendar (calendar.id)}
            <div data-testid="calendar-calendar" data-id={calendar.id} data-enabled={calendar.enabled} class="flex h-8 items-center gap-2.5 pl-6 text-[13.5px] {calendar.enabled ? 'text-ink' : 'text-ink-3'}">
              <span class="size-2 shrink-0 rounded-full" style:background={calendar.colour ?? 'var(--line-strong)'}></span>
              <span class="min-w-0 flex-1 overflow-hidden text-ellipsis whitespace-nowrap">{calendar.name}</span>
              {#if !calendar.can_write}<span class="font-mono text-[10px] text-ink-3">{t('calendar.page.readOnly')}</span>{/if}
              <Switch testid="calendar-toggle" checked={calendar.enabled} label={t('calendar.page.showCalendar', { name: calendar.name })} onchange={(on) => toggleCalendar(calendar, on)} />
            </div>
          {/each}
        {/each}
      </div>
    {/if}
    <div class="flex h-12 shrink-0 items-center gap-2 px-5 pt-1">
      <h2 class="text-[14px] font-semibold text-ink">{t('calendar.page.proposed')}</h2>
      {#if proposed.length > 0}
        <span class="font-mono text-[11px] text-ink-3">{proposed.length}</span>
      {/if}
    </div>
    <div class="min-h-0 flex-1 overflow-y-auto px-5 pb-4">
      {#if proposed.length === 0}
        <p class="pt-1 text-[13.5px] leading-5 text-ink-3">{t('calendar.page.nothingProposed')}</p>
      {:else}
        {#each proposed as event (event.id)}
          <div data-testid="calendar-proposed" data-id={event.id} class="border-b border-line py-3 last:border-b-0">
            <button data-testid="calendar-proposed-detail" class="w-full text-left" onclick={() => handleEventClick(event)}>
              <div class="text-[14px] font-medium leading-5 text-ink">{event.title}</div>
              <div class="mt-0.5 font-mono text-[11px] text-ink-3">{proposedTime(event)} · {formatNumber(event.confidence, { style: 'percent' })}</div>
            </button>
            <div class="mt-2 flex items-center gap-1">
              <Button testid="calendar-proposed-confirm" size="sm" variant="secondary" onclick={() => setStatus(event, 'confirmed')}>{t('common.confirm')}</Button>
              <Button testid="calendar-proposed-dismiss" size="sm" onclick={() => setStatus(event, 'dismissed')}>{t('common.dismiss')}</Button>
              {#if event.conversation_id}
                <Button testid="calendar-proposed-open" size="sm" class="ml-auto text-ink-3" onclick={() => goto(conversationHref(event.conversation_id ?? ''))}>{t('common.open')}</Button>
              {/if}
            </div>
          </div>
        {/each}
      {/if}
    </div>
  </aside>
  {/if}
  {/snippet}
</PaneGrid>
