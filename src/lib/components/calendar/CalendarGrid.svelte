<script lang="ts">
  import { addDays, sameDay, startOfWeek } from '$lib/dates'
  import { canEdit } from '$lib/calendar'
  import { onMount } from 'svelte'
  import type { CalendarEvent as CalendarEventType, CalendarView } from './types'
  import CalendarEventItem from './CalendarEvent.svelte'
  import { formatDate, t } from '$lib/i18n.svelte'

  interface Props {
    events: CalendarEventType[]
    view: CalendarView
    selected_date: Date
    span?: number
    week_start?: number
    working_hours?: [number, number]
    hide_weekends?: boolean
    second_time_zone?: string | null
    selected_id?: string | null
    oncreate: (start: Date, end: Date | null, all_day: boolean) => void
    oneventclick: (event: CalendarEventType) => void
    onselect?: (event: CalendarEventType | null) => void
    onmove?: (event: CalendarEventType, start: Date, end: Date) => void
    ondrop?: (conversation_id: string, name: string, at: Date) => void
    onmore?: () => void
    onzoom?: (view: CalendarView, date: Date) => void
  }

  interface Unit {
    label: string
    start: Date
    end: Date
    zoom: CalendarView
  }

  interface Indexed {
    event: CalendarEventType
    startMs: number
    endMs: number
  }

  type Part = 'single' | 'first' | 'middle' | 'last'

  interface Placed {
    event: CalendarEventType
    dayIndex: number
    topPct: number
    heightPct: number
    leftPct: number
    widthPct: number
    part: Part
  }

  interface Bar {
    event: CalendarEventType
    start: number
    end: number
    lane: number
    part: Part
  }

  interface Ghost {
    dayIndex: number
    startMin: number
    endMin: number
    label: string
  }

  interface Preview {
    id: string
    startMs: number
    endMs: number
    label: string
  }

  interface DragHandlers {
    cursor: string
    onMove: (ev: PointerEvent) => void
    onEnd: () => void
    onCancel: () => void
  }

  let { events, view, selected_date, span = 1, week_start = 1, working_hours, hide_weekends = false, second_time_zone = null, selected_id = null, oncreate, oneventclick, onselect, onmove, ondrop, onmore, onzoom }: Props = $props()

  const HOURS = Array.from({ length: 24 }, (_, i) => i)
  const LADDER: CalendarView[] = ['year', 'quarter', 'month', 'week', 'day', 'agenda']
  const DAY_MS = 24 * 60 * 60 * 1000
  const MIN_MS = 30 * 60 * 1000
  const MINUTE_MS = 60 * 1000
  const SNAP_MIN = 15
  const DRAG_PX = 4
  const DAY_MIN = 24 * 60
  const CHIP_REM = 1.45
  const CHIP_GAP_REM = 0.25
  const DATE_REM = 1
  const CONVERSATION_TYPE = 'application/x-chatnip-conversation'

  let scroller = $state<HTMLDivElement | null>(null)
  let firstCell = $state<HTMLDivElement | null>(null)
  let sentinel = $state<HTMLDivElement | null>(null)
  let columnEls = $state<HTMLDivElement[]>([])
  let monthFit = $state(3)
  let now = $state(new Date())
  let ghost = $state<Ghost | null>(null)
  let preview = $state<Preview | null>(null)
  let suppressClick = false
  let suppressBlockClick: string | null = null

  function dayStart(d: Date): Date {
    return new Date(d.getFullYear(), d.getMonth(), d.getDate())
  }

  function keyOf(d: Date): number {
    return d.getFullYear() * 10000 + (d.getMonth() + 1) * 100 + d.getDate()
  }

  function dayRun(from: Date, count: number): Date[] {
    return Array.from({ length: count }, (_, i) => addDays(from, i))
  }

  function weekend(d: Date): boolean {
    return d.getDay() === 0 || d.getDay() === 6
  }

  function visible(days: Date[]): Date[] {
    return hide_weekends ? days.filter((d) => !weekend(d)) : days
  }

  function atMinute(day: Date, minutes: number): Date {
    return new Date(day.getFullYear(), day.getMonth(), day.getDate(), 0, minutes)
  }

  function shift(d: Date, days: number, minutes: number): Date {
    return new Date(d.getFullYear(), d.getMonth(), d.getDate() + days, d.getHours(), d.getMinutes() + minutes, d.getSeconds())
  }

  function daysBetween(from: Date, to: Date): number {
    return Math.round((dayStart(to).getTime() - dayStart(from).getTime()) / DAY_MS)
  }

  function rangeLabel(start: Date, end: Date): string {
    return `${formatDate(start, { hour: '2-digit', minute: '2-digit' })} – ${formatDate(end, { hour: '2-digit', minute: '2-digit' })}`
  }

  const dayLabel = $derived(Array.from({ length: 7 }, (_, w) => formatDate(new Date(2024, 0, 7 + w), { weekday: 'short' })))
  const headDays = $derived(visible(dayRun(startOfWeek(new Date(2024, 0, 7), week_start), 7)))
  const monthCols = $derived(headDays.length)

  const weekDays = $derived(visible(dayRun(startOfWeek(selected_date, week_start), 7 * span)))
  const dayDays = $derived.by(() => {
    const run = dayRun(dayStart(selected_date), span)
    const kept = visible(run)
    return kept.length ? kept : run
  })
  const columns = $derived(view === 'day' ? dayDays : view === 'agenda' ? visible(dayRun(startOfWeek(selected_date, week_start), 7 * span)) : weekDays)

  function isoWeek(d: Date): number {
    const date = new Date(Date.UTC(d.getFullYear(), d.getMonth(), d.getDate()))
    const day = date.getUTCDay() || 7
    date.setUTCDate(date.getUTCDate() + 4 - day)
    const yearStart = new Date(Date.UTC(date.getUTCFullYear(), 0, 1))
    return Math.ceil(((date.getTime() - yearStart.getTime()) / DAY_MS + 1) / 7)
  }

  const index = $derived.by(() => {
    const timed = new Map<number, Indexed[]>()
    const bars = new Map<number, Indexed[]>()
    const all: Indexed[] = []
    const put = (map: Map<number, Indexed[]>, key: number, item: Indexed) => {
      const list = map.get(key)
      if (list) list.push(item)
      else map.set(key, [item])
    }
    for (const event of events) {
      const startMs = new Date(event.starts_at).getTime()
      if (Number.isNaN(startMs)) continue
      const first = dayStart(new Date(startMs))
      let endMs = new Date(event.ends_at).getTime()
      if (Number.isNaN(endMs) || endMs < startMs) endMs = startMs
      if (event.all_day && endMs <= startMs) endMs = addDays(first, 1).getTime()
      const spanning = event.all_day || endMs - startMs >= DAY_MS
      const item: Indexed = { event, startMs, endMs }
      all.push(item)
      const target = spanning ? bars : timed
      let placed = 0
      for (let d = first; d.getTime() < endMs && placed < 400; d = addDays(d, 1)) {
        put(target, keyOf(d), item)
        placed += 1
      }
      if (placed === 0) put(target, keyOf(first), item)
    }
    const byStart = (a: Indexed, b: Indexed) => a.startMs - b.startMs || b.endMs - a.endMs
    all.sort(byStart)
    for (const list of timed.values()) list.sort(byStart)
    for (const list of bars.values()) list.sort(byStart)
    return { timed, bars, all }
  })

  const conflicts = $derived.by(() => {
    const out = new Set<string>()
    for (const list of index.timed.values()) {
      for (let i = 0; i < list.length; i += 1) {
        for (let j = i + 1; j < list.length; j += 1) {
          if (list[j].startMs >= list[i].endMs) break
          if (list[j].event.id === list[i].event.id) continue
          out.add(list[i].event.id)
          out.add(list[j].event.id)
        }
      }
    }
    return out
  })

  function timedOn(day: Date): Indexed[] {
    return index.timed.get(keyOf(day)) ?? []
  }

  function barsOn(day: Date): Indexed[] {
    return index.bars.get(keyOf(day)) ?? []
  }

  function dedupe(items: Indexed[]): Indexed[] {
    const seen = new Set<string>()
    const out: Indexed[] = []
    for (const item of items) {
      if (seen.has(item.event.id)) continue
      seen.add(item.event.id)
      out.push(item)
    }
    return out
  }

  function eventsOn(day: Date): CalendarEventType[] {
    return [...barsOn(day), ...timedOn(day)].map((item) => item.event)
  }

  function betweenItems(start: Date, end: Date): Indexed[] {
    const items: Indexed[] = []
    let guard = 0
    for (let d = dayStart(start); d.getTime() < end.getTime() && guard < 400; d = addDays(d, 1), guard += 1) {
      items.push(...barsOn(d), ...timedOn(d))
    }
    return dedupe(items)
      .filter((item) => item.startMs < end.getTime() && item.endMs > start.getTime())
      .sort((a, b) => a.startMs - b.startMs)
  }

  function between(start: Date, end: Date): CalendarEventType[] {
    return betweenItems(start, end).map((item) => item.event)
  }

  function hoursIn(start: Date, end: Date): number {
    const total = betweenItems(start, end).reduce((sum, item) => sum + Math.max(0, Math.min(item.endMs, end.getTime()) - Math.max(item.startMs, start.getTime())), 0)
    return Math.round(total / 360000) / 10
  }

  const units = $derived.by((): Unit[] => {
    const y = selected_date.getFullYear()
    if (view === 'year' && span > 1) {
      return Array.from({ length: span * 4 }, (_, i) => {
        const start = new Date(y, i * 3, 1)
        return { label: `Q${(i % 4) + 1} ${start.getFullYear()}`, start, end: new Date(y, i * 3 + 3, 1), zoom: 'quarter' as CalendarView }
      })
    }
    if (view === 'year') {
      return Array.from({ length: 12 }, (_, i) => {
        const start = new Date(y, i, 1)
        const label = formatDate(start, { month: 'long' })
        return { label: label.charAt(0).toUpperCase() + label.slice(1), start, end: new Date(y, i + 1, 1), zoom: 'month' as CalendarView }
      })
    }
    if (view === 'quarter') {
      const first = new Date(y, Math.floor(selected_date.getMonth() / 3) * 3, 1)
      const end = new Date(y, first.getMonth() + 3, 1)
      const out: Unit[] = []
      for (let start = startOfWeek(first, week_start); start < end; start = addDays(start, 7)) {
        out.push({ label: t('calendar.page.weekNumber', { week: isoWeek(start) }), start, end: addDays(start, 7), zoom: 'week' })
      }
      return out
    }
    return []
  })

  const monthWeeks = $derived.by(() => {
    const first = new Date(selected_date.getFullYear(), selected_date.getMonth(), 1)
    const last = new Date(selected_date.getFullYear(), selected_date.getMonth() + span, 0)
    const end = startOfWeek(last, week_start)
    const weeks: Date[][] = []
    for (let start = startOfWeek(first, week_start); start.getTime() <= end.getTime(); start = addDays(start, 7)) {
      weeks.push(visible(dayRun(start, 7)))
    }
    return weeks
  })

  const monthFrom = $derived(new Date(selected_date.getFullYear(), selected_date.getMonth(), 1))
  const monthTo = $derived(new Date(selected_date.getFullYear(), selected_date.getMonth() + span, 1))

  function barRows(days: Date[]): { bars: Bar[]; lanes: number } {
    if (days.length === 0) return { bars: [], lanes: 0 }
    const items = dedupe(days.flatMap((d) => barsOn(d))).sort((a, b) => a.startMs - b.startMs || b.endMs - a.endMs)
    const rowStart = days[0].getTime()
    const rowEnd = addDays(days[days.length - 1], 1).getTime()
    const laneEnds: number[] = []
    const bars: Bar[] = []
    for (const item of items) {
      let first = -1
      let last = -1
      days.forEach((d, i) => {
        if (item.startMs < addDays(d, 1).getTime() && item.endMs > d.getTime()) {
          if (first < 0) first = i
          last = i
        }
      })
      if (first < 0) continue
      let lane = laneEnds.findIndex((end) => end < first)
      if (lane < 0) {
        lane = laneEnds.length
        laneEnds.push(last)
      } else laneEnds[lane] = last
      const startsHere = item.startMs >= rowStart
      const endsHere = item.endMs <= rowEnd
      bars.push({ event: item.event, start: first, end: last, lane, part: startsHere ? (endsHere ? 'single' : 'first') : endsHere ? 'last' : 'middle' })
    }
    return { bars, lanes: laneEnds.length }
  }

  const weekBars = $derived(view === 'month' || view === 'year' || view === 'quarter' || view === 'agenda' ? { bars: [], lanes: 0 } : barRows(columns))

  function minuteOf(ms: number, day: Date): number {
    const d = new Date(ms)
    if (sameDay(d, day)) return d.getHours() * 60 + d.getMinutes() + d.getSeconds() / 60
    return ms < day.getTime() ? 0 : DAY_MIN
  }

  function listFor(day: Date): Indexed[] {
    const moving = preview
    const list = timedOn(day).filter((item) => item.event.id !== moving?.id)
    if (!moving) return list
    const dayEnd = addDays(day, 1).getTime()
    if (moving.startMs < dayEnd && moving.endMs > day.getTime()) {
      const base = index.all.find((item) => item.event.id === moving.id)
      if (base) list.push({ event: base.event, startMs: moving.startMs, endMs: moving.endMs })
    }
    return list
  }

  function place(days: Date[]): Placed[] {
    const out: Placed[] = []
    days.forEach((day, dayIdx) => {
      const dayEnd = addDays(day, 1).getTime()
      const bounds = (item: Indexed) => ({ s: item.startMs, e: Math.max(item.endMs, item.startMs + MIN_MS) })
      const list = listFor(day).slice().sort((a, b) => bounds(a).s - bounds(b).s || bounds(b).e - bounds(a).e)
      const finalize = (cluster: { item: Indexed; col: number }[]) => {
        const count = cluster.reduce((m, s) => Math.max(m, s.col + 1), 0)
        for (const slot of cluster) {
          const { s, e } = bounds(slot.item)
          const topPct = (minuteOf(s, day) / DAY_MIN) * 100
          const heightPct = Math.min(100 - topPct, ((minuteOf(e, day) - minuteOf(s, day)) / DAY_MIN) * 100)
          if (heightPct <= 0) continue
          const startsHere = s >= day.getTime()
          const endsHere = e <= dayEnd
          out.push({ event: slot.item.event, dayIndex: dayIdx, topPct, heightPct, leftPct: (slot.col / count) * 100, widthPct: 100 / count, part: startsHere ? (endsHere ? 'single' : 'first') : endsHere ? 'last' : 'middle' })
        }
      }
      let cluster: { item: Indexed; col: number }[] = []
      let clusterEnd = -Infinity
      let columnEnds: number[] = []
      for (const item of list) {
        const { s, e } = bounds(item)
        if (s >= clusterEnd) {
          if (cluster.length) finalize(cluster)
          cluster = []
          columnEnds = []
          clusterEnd = -Infinity
        }
        let col = columnEnds.findIndex((end) => end <= s)
        if (col === -1) {
          col = columnEnds.length
          columnEnds.push(e)
        } else columnEnds[col] = e
        cluster.push({ item, col })
        clusterEnd = Math.max(clusterEnd, e)
      }
      if (cluster.length) finalize(cluster)
    })
    return out
  }

  const placed = $derived(view === 'week' || view === 'day' ? place(columns) : [])
  const nowPct = $derived(((now.getHours() * 60 + now.getMinutes()) / DAY_MIN) * 100)

  const zoneValid = $derived.by(() => {
    if (!second_time_zone) return false
    try {
      new Intl.DateTimeFormat(undefined, { timeZone: second_time_zone })
      return true
    } catch {
      return false
    }
  })
  const timeCols = $derived(zoneValid ? 2 : 1)

  function zoneHour(hour: number): string {
    const day = columns[0] ?? dayStart(selected_date)
    return formatDate(new Date(day.getFullYear(), day.getMonth(), day.getDate(), hour), { hour: '2-digit', minute: '2-digit', timeZone: second_time_zone as string })
  }

  function formatHour(hour: number): string {
    return `${String(hour).padStart(2, '0')}:00`
  }

  function offHours(hour: number): boolean {
    return !!working_hours && (hour < working_hours[0] || hour >= working_hours[1])
  }

  function createAt(day: Date, e: MouseEvent) {
    if (suppressClick) return
    const slot = (e.target as HTMLElement).closest<HTMLElement>('[data-testid="calendar-slot"]')
    if (!slot) return
    onselect?.(null)
    const target = new Date(day)
    target.setHours(Number(slot.dataset.hour), 0, 0, 0)
    oncreate(target, null, false)
  }

  function createOn(day: Date, e: MouseEvent | null) {
    if (e && (e.target as HTMLElement).closest('[data-testid="calendar-event"]')) return
    onselect?.(null)
    oncreate(new Date(day), null, false)
  }

  function pickBlock(event: CalendarEventType) {
    if (suppressBlockClick === event.id) return
    onselect?.(event)
    oneventclick(event)
  }

  let handlers: DragHandlers | null = null
  let raf = 0
  let pending: PointerEvent | null = null
  let priorCursor = ''
  let priorSelect = ''

  function flushMove() {
    raf = 0
    const ev = pending
    pending = null
    if (ev && handlers) handlers.onMove(ev)
  }

  function onDragMove(ev: PointerEvent) {
    pending = ev
    if (!raf) raf = requestAnimationFrame(flushMove)
  }

  function onDragUp() {
    endDrag(false)
  }

  function onDragCancel() {
    endDrag(true)
  }

  function onDragKey(ev: KeyboardEvent) {
    if (ev.key === 'Escape') endDrag(true)
  }

  function endDrag(cancelled: boolean) {
    if (!handlers) return
    if (raf) {
      cancelAnimationFrame(raf)
      raf = 0
    }
    pending = null
    window.removeEventListener('pointermove', onDragMove)
    window.removeEventListener('pointerup', onDragUp)
    window.removeEventListener('pointercancel', onDragCancel)
    window.removeEventListener('keydown', onDragKey)
    document.body.style.cursor = priorCursor
    document.body.style.userSelect = priorSelect
    const h = handlers
    handlers = null
    if (cancelled) h.onCancel()
    else h.onEnd()
  }

  function startDrag(opts: DragHandlers) {
    if (handlers) return
    handlers = opts
    priorCursor = document.body.style.cursor
    priorSelect = document.body.style.userSelect
    document.body.style.cursor = opts.cursor
    document.body.style.userSelect = 'none'
    window.addEventListener('pointermove', onDragMove)
    window.addEventListener('pointerup', onDragUp)
    window.addEventListener('pointercancel', onDragCancel)
    window.addEventListener('keydown', onDragKey)
  }

  function columnAt(clientX: number): number {
    return columnEls.findIndex((el) => {
      if (!el) return false
      const r = el.getBoundingClientRect()
      return clientX >= r.left && clientX < r.right
    })
  }

  function minuteAt(el: HTMLElement, clientY: number): number {
    const r = el.getBoundingClientRect()
    return Math.min(DAY_MIN, Math.max(0, ((clientY - r.top) / r.height) * DAY_MIN))
  }

  function snap(minutes: number): number {
    return Math.round(minutes / SNAP_MIN) * SNAP_MIN
  }

  function releaseClick() {
    suppressClick = true
    setTimeout(() => (suppressClick = false), 0)
  }

  function pressColumn(day: Date, dayIndex: number, e: PointerEvent) {
    if (e.button !== 0) return
    if ((e.target as HTMLElement).closest('.block, [data-testid="calendar-event"]')) return
    const el = columnEls[dayIndex]
    if (!el) return
    const anchor = Math.floor(minuteAt(el, e.clientY) / SNAP_MIN) * SNAP_MIN
    const startY = e.clientY
    let moved = false
    let range = { start: anchor, end: anchor + SNAP_MIN }
    startDrag({
      cursor: 'ns-resize',
      onMove: (ev) => {
        if (!moved && Math.abs(ev.clientY - startY) < DRAG_PX) return
        moved = true
        const cursor = snap(minuteAt(el, ev.clientY))
        range = cursor >= anchor ? { start: anchor, end: Math.max(anchor + SNAP_MIN, cursor) } : { start: Math.min(anchor - SNAP_MIN, cursor), end: anchor }
        ghost = { dayIndex, startMin: range.start, endMin: range.end, label: rangeLabel(atMinute(day, range.start), atMinute(day, range.end)) }
      },
      onEnd: () => {
        ghost = null
        if (!moved) return
        releaseClick()
        onselect?.(null)
        oncreate(atMinute(day, range.start), atMinute(day, range.end), false)
      },
      onCancel: () => {
        ghost = null
        if (moved) releaseClick()
      }
    })
  }

  function pressBlock(p: Placed, mode: 'move' | 'resize', e: PointerEvent) {
    if (e.button !== 0) return
    if (!canEdit(p.event)) return
    e.stopPropagation()
    const el = columnEls[p.dayIndex]
    const base = index.all.find((item) => item.event.id === p.event.id)
    if (!el || !base) return
    const origStart = new Date(base.startMs)
    const origEnd = new Date(base.endMs)
    const startY = e.clientY
    let moved = false
    let next = { start: origStart, end: origEnd }
    startDrag({
      cursor: mode === 'move' ? 'grabbing' : 'ns-resize',
      onMove: (ev) => {
        const dy = ev.clientY - startY
        const hover = mode === 'move' ? columnAt(ev.clientX) : -1
        if (!moved && Math.abs(dy) < DRAG_PX && (hover < 0 || hover === p.dayIndex)) return
        moved = true
        const r = el.getBoundingClientRect()
        const dMin = Math.round(((dy / r.height) * DAY_MIN) / SNAP_MIN) * SNAP_MIN
        if (mode === 'move') {
          const dayDelta = hover >= 0 ? daysBetween(columns[p.dayIndex], columns[hover]) : 0
          next = { start: shift(origStart, dayDelta, dMin), end: shift(origEnd, dayDelta, dMin) }
        } else {
          const end = shift(origEnd, 0, dMin)
          next = { start: origStart, end: end.getTime() < origStart.getTime() + SNAP_MIN * MINUTE_MS ? shift(origStart, 0, SNAP_MIN) : end }
        }
        preview = { id: p.event.id, startMs: next.start.getTime(), endMs: next.end.getTime(), label: rangeLabel(next.start, next.end) }
      },
      onEnd: () => {
        preview = null
        if (!moved) return
        suppressBlockClick = p.event.id
        setTimeout(() => (suppressBlockClick = null), 0)
        onmove?.(p.event, next.start, next.end)
      },
      onCancel: () => {
        preview = null
        if (moved) {
          suppressBlockClick = p.event.id
          setTimeout(() => (suppressBlockClick = null), 0)
        }
      }
    })
  }

  function dropData(e: DragEvent): { id: string; name: string } | null {
    const raw = e.dataTransfer?.getData(CONVERSATION_TYPE)
    if (!raw) return null
    try {
      const parsed = JSON.parse(raw)
      if (parsed && typeof parsed.id === 'string') return { id: parsed.id, name: typeof parsed.name === 'string' ? parsed.name : '' }
    } catch {
      return null
    }
    return null
  }

  function allowDrop(e: DragEvent) {
    if (!e.dataTransfer || !Array.from(e.dataTransfer.types).includes(CONVERSATION_TYPE)) return
    e.preventDefault()
    e.dataTransfer.dropEffect = 'copy'
  }

  function dropOnColumn(day: Date, dayIndex: number, e: DragEvent) {
    const data = dropData(e)
    if (!data) return
    e.preventDefault()
    const el = columnEls[dayIndex]
    const hour = el ? Math.floor(minuteAt(el, e.clientY) / 60) : 9
    ondrop?.(data.id, data.name, atMinute(day, hour * 60))
  }

  function dropOnDay(day: Date, e: DragEvent) {
    const data = dropData(e)
    if (!data) return
    e.preventDefault()
    ondrop?.(data.id, data.name, atMinute(day, 9 * 60))
  }

  function anchorAt(target: EventTarget | null): Date {
    const cell = target instanceof Element ? target.closest<HTMLElement>('[data-date]') : null
    const stamp = cell?.dataset.date
    return stamp ? new Date(stamp) : new Date(selected_date)
  }

  function stepZoom(direction: number, anchor: Date) {
    const at = LADDER.indexOf(view)
    const next = LADDER[Math.min(LADDER.length - 1, Math.max(0, at + direction))]
    if (next !== view) onzoom?.(next, anchor)
  }

  function pinchZoom(node: HTMLElement) {
    let gathered = 0
    let settle: ReturnType<typeof setTimeout> | null = null
    let lastScale = 1
    const reset = () => {
      if (settle) clearTimeout(settle)
      settle = setTimeout(() => (gathered = 0), 300)
    }
    const wheel = (e: WheelEvent) => {
      if (!e.ctrlKey) return
      e.preventDefault()
      gathered += e.deltaY
      reset()
      if (Math.abs(gathered) < 40) return
      const direction = gathered > 0 ? -1 : 1
      gathered = 0
      stepZoom(direction, anchorAt(e.target))
    }
    const gestureStart = (e: Event) => {
      e.preventDefault()
      lastScale = 1
    }
    const gestureChange = (e: Event) => {
      e.preventDefault()
      const scale = (e as Event & { scale?: number }).scale ?? 1
      if (scale > lastScale * 1.25) {
        lastScale = scale
        stepZoom(1, anchorAt(e.target))
      } else if (scale < lastScale / 1.25) {
        lastScale = scale
        stepZoom(-1, anchorAt(e.target))
      }
    }
    node.addEventListener('wheel', wheel, { passive: false })
    node.addEventListener('gesturestart', gestureStart, { passive: false })
    node.addEventListener('gesturechange', gestureChange, { passive: false })
    return {
      destroy() {
        if (settle) clearTimeout(settle)
        node.removeEventListener('wheel', wheel)
        node.removeEventListener('gesturestart', gestureStart)
        node.removeEventListener('gesturechange', gestureChange)
      }
    }
  }

  function measureFit() {
    if (!firstCell) return
    const rem = parseFloat(getComputedStyle(document.documentElement).fontSize)
    const available = firstCell.clientHeight - (DATE_REM + 0.8 + CHIP_GAP_REM) * rem
    const next = Math.max(1, Math.floor(available / ((CHIP_REM + CHIP_GAP_REM) * rem)))
    if (next !== monthFit) monthFit = next
  }

  $effect(() => {
    view
    const target = scroller
    if (!target || view === 'month') return
    const rem = parseFloat(getComputedStyle(document.documentElement).fontSize)
    target.scrollTop = Math.max(0, (now.getHours() - 1) * 4 * rem)
  })

  $effect(() => {
    const cell = firstCell
    if (!cell) return
    const observer = new ResizeObserver(() => measureFit())
    observer.observe(cell)
    measureFit()
    return () => observer.disconnect()
  })

  $effect(() => {
    const node = sentinel
    const root = scroller
    if (!node || view !== 'agenda') return
    const observer = new IntersectionObserver(
      (entries) => {
        if (entries.some((entry) => entry.isIntersecting)) onmore?.()
      },
      { root }
    )
    observer.observe(node)
    return () => observer.disconnect()
  })

  onMount(() => {
    const tick = setInterval(() => (now = new Date()), 60000)
    return () => {
      clearInterval(tick)
      endDrag(true)
    }
  })
</script>

<div data-testid="calendar-grid" data-view={view} class="cal" style:--week-cols={columns.length} style:--time-cols={timeCols} style:--month-cols={monthCols}>
  <div class="cal-inner" bind:this={scroller} use:pinchZoom>
    {#if view === 'month'}
      <div class="month-grid">
        <div class="month-dows">
          {#each headDays as day (day.getDay())}
            <div class="month-dow">{dayLabel[day.getDay()]}</div>
          {/each}
        </div>
        {#each monthWeeks as week, w (week[0]?.getTime() ?? w)}
          {@const row = barRows(week)}
          {@const fit = Math.max(0, monthFit - row.lanes)}
          <div class="month-week" style:--lanes={row.lanes}>
            {#each week as day, d (day.getTime())}
              {@const list = timedOn(day).map((item) => item.event)}
              {@const inMonth = day >= monthFrom && day < monthTo}
              <div
                data-testid="calendar-day"
                data-date={day.toDateString()}
                role="button"
                tabindex="0"
                class="month-cell {inMonth ? '' : 'is-other-month'} {sameDay(day, now) ? 'is-today' : ''}"
                bind:this={() => null, (el) => { if (w === 0 && d === 0) firstCell = el }}
                onclick={(e) => createOn(day, e)}
                onkeydown={(e) => e.key === 'Enter' && createOn(day, null)}
                ondragover={allowDrop}
                ondrop={(e) => dropOnDay(day, e)}
              >
                <span class="month-date">{day.getDate()}</span>
                {#if row.lanes}<span class="month-lanes"></span>{/if}
                {#each list.slice(0, fit) as event (event.id)}
                  <div class="month-chip"><CalendarEventItem {event} compact selected={selected_id === event.id} conflict={conflicts.has(event.id)} onclick={() => pickBlock(event)} /></div>
                {/each}
                {#if list.length > fit}
                  <span class="month-more">+{list.length - fit}</span>
                {/if}
              </div>
            {/each}
            {#if row.bars.length}
              <div class="month-bars">
                {#each row.bars as bar (bar.event.id)}
                  <div class="month-bar" style:grid-column="{bar.start + 1} / {bar.end + 2}" style:grid-row={bar.lane + 1}>
                    <CalendarEventItem event={bar.event} compact part={bar.part} selected={selected_id === bar.event.id} onclick={() => pickBlock(bar.event)} />
                  </div>
                {/each}
              </div>
            {/if}
          </div>
        {/each}
      </div>
    {:else if view === 'year' || view === 'quarter'}
      <div class="unit-grid" data-testid="calendar-units">
        {#each units as unit (unit.start.getTime())}
          {@const list = between(unit.start, unit.end)}
          {@const hours = hoursIn(unit.start, unit.end)}
          <div data-testid="calendar-unit" role="button" tabindex="0" class="month-cell unit-cell {now >= unit.start && now < unit.end ? 'is-today' : ''}" data-date={unit.start.toDateString()} onclick={() => onzoom?.(unit.zoom, unit.start)} onkeydown={(e) => e.key === 'Enter' && onzoom?.(unit.zoom, unit.start)}>
            <span class="unit-head"><span class="month-date">{unit.label}</span>{#if hours}<span class="unit-total">{t('calendar.page.hours', { count: hours })}</span>{/if}</span>
            {#each list.slice(0, monthFit) as event (event.id)}
              <div class="month-chip"><CalendarEventItem {event} compact selected={selected_id === event.id} conflict={conflicts.has(event.id)} onclick={() => pickBlock(event)} /></div>
            {/each}
            {#if list.length > monthFit}
              <span class="month-more">+{list.length - monthFit}</span>
            {/if}
          </div>
        {/each}
      </div>
    {:else if view === 'agenda'}
      <div class="agenda" data-testid="calendar-agenda">
        {#each columns as day (day.getTime())}
          {@const list = eventsOn(day)}
          {#if list.length}
            <h2 class="agenda-day {sameDay(day, now) ? 'is-today' : ''}" data-date={day.toDateString()}>{dayLabel[day.getDay()]} {day.getDate()}</h2>
            <ol class="agenda-list">
              {#each list as event (event.id)}
                <li class="agenda-item"><CalendarEventItem {event} compact={false} selected={selected_id === event.id} conflict={conflicts.has(event.id)} onclick={() => pickBlock(event)} /></li>
              {/each}
            </ol>
          {/if}
        {/each}
        {#if !columns.some((day) => eventsOn(day).length)}
          <p class="agenda-empty">{t('calendar.page.nothingInRange')}</p>
        {/if}
        <div class="agenda-more" bind:this={sentinel}></div>
      </div>
    {:else}
      <div class="week">
        <div class="week-head">
          <div class="time-col time-head" style:grid-column="1 / {timeCols + 1}"></div>
          {#each columns as day (day.getTime())}
            <div class="day-head {sameDay(day, now) ? 'is-today' : ''}" data-date={day.toDateString()}>{dayLabel[day.getDay()]} {day.getDate()}</div>
          {/each}
        </div>
        {#if weekBars.bars.length}
          <div class="week-allday" style:--lanes={weekBars.lanes}>
            <div class="time-col allday-label" style:grid-column="1 / {timeCols + 1}" style:grid-row="1 / {weekBars.lanes + 1}">{t('calendar.allDay')}</div>
            {#each columns as day, i (day.getTime())}
              <div class="allday-cell" style:grid-column={timeCols + i + 1} style:grid-row="1 / {weekBars.lanes + 1}" role="presentation" ondragover={allowDrop} ondrop={(e) => dropOnDay(day, e)}></div>
            {/each}
            {#each weekBars.bars as bar (bar.event.id)}
              <div class="allday-bar" style:grid-column="{timeCols + bar.start + 1} / {timeCols + bar.end + 2}" style:grid-row={bar.lane + 1}>
                <CalendarEventItem event={bar.event} compact part={bar.part} selected={selected_id === bar.event.id} onclick={() => pickBlock(bar.event)} />
              </div>
            {/each}
          </div>
        {/if}
        <div class="week-body">
          {#if zoneValid}
            <div class="time-col time-zone">
              {#each HOURS as hour (hour)}
                <div class="hour-label {hour === 0 ? 'is-first' : ''}">{hour === 0 ? '' : zoneHour(hour)}</div>
              {/each}
            </div>
          {/if}
          <div class="time-col">
            {#each HOURS as hour (hour)}
              <div class="hour-label {hour === 0 ? 'is-first' : ''}">{hour === 0 ? '' : formatHour(hour)}</div>
            {/each}
          </div>
          {#each columns as day, dayIndex (day.getTime())}
            <div
              class="week-day {sameDay(day, now) ? 'is-today' : ''}"
              data-date={day.toDateString()}
              role="button"
              tabindex="0"
              aria-label={t('calendar.grid.newEventAt', { day: dayLabel[day.getDay()], time: '' })}
              bind:this={columnEls[dayIndex]}
              onclick={(e) => createAt(day, e)}
              onkeydown={(e) => e.key === 'Enter' && createOn(day, null)}
              onpointerdown={(e) => pressColumn(day, dayIndex, e)}
              ondragover={allowDrop}
              ondrop={(e) => dropOnColumn(day, dayIndex, e)}
            >
              {#each HOURS as hour (hour)}
                <div class="hour-row {offHours(hour) ? 'is-off' : ''}" data-testid="calendar-slot" data-day={dayIndex} data-hour={hour}></div>
              {/each}
              {#each placed.filter((p) => p.dayIndex === dayIndex) as p (p.event.id + ':' + p.dayIndex)}
                {@const editable = canEdit(p.event)}
                <div class="block part-{p.part} {preview?.id === p.event.id ? 'is-dragging' : ''} {editable ? 'is-editable' : ''}" style:top="{p.topPct}%" style:height="{p.heightPct}%" style:left="{p.leftPct}%" style:width="calc({p.widthPct}% - 4px)">
                  <CalendarEventItem event={p.event} compact={false} part={p.part} selected={selected_id === p.event.id} conflict={conflicts.has(p.event.id)} onclick={() => pickBlock(p.event)} onpointerdown={(e) => pressBlock(p, 'move', e)} />
                  {#if editable && (p.part === 'single' || p.part === 'last')}
                    <div class="block-resize" aria-hidden="true" title={t('calendar.grid.resize')} onpointerdown={(e) => pressBlock(p, 'resize', e)}></div>
                  {/if}
                  {#if preview?.id === p.event.id}
                    <span class="drag-label">{preview.label}</span>
                  {/if}
                </div>
              {/each}
              {#if ghost && ghost.dayIndex === dayIndex}
                <div class="ghost" style:top="{(ghost.startMin / DAY_MIN) * 100}%" style:height="{((ghost.endMin - ghost.startMin) / DAY_MIN) * 100}%"><span class="drag-label">{ghost.label}</span></div>
              {/if}
              {#if sameDay(day, now)}
                <div class="now-line" style:top="{nowPct}%"><span class="now-dot"></span></div>
              {/if}
            </div>
          {/each}
        </div>
      </div>
    {/if}
  </div>
</div>

<style>
  .cal {
    --hour-min: 4rem;
    --cell-min-h: 6rem;
    --chip-h: 1.45rem;
    --chip-gap: 0.25rem;
    --date-h: 1rem;
    position: relative;
    display: flex;
    flex-direction: column;
    height: 100%;
    min-height: 0;
    color: var(--ink);
  }
  .cal-inner {
    flex: 1 1 auto;
    min-height: 0;
    overflow: auto;
  }
  .week {
    display: flex;
    flex-direction: column;
    width: 100%;
    min-height: 100%;
  }
  .week-head,
  .week-allday,
  .week-body {
    display: grid;
    grid-template-columns: repeat(var(--time-cols, 1), 4rem) repeat(var(--week-cols, 7), minmax(0, 1fr));
  }
  .week-head {
    position: sticky;
    top: 0;
    z-index: 5;
    background: var(--paper);
    border-bottom: 1px solid var(--line-strong);
  }
  .day-head {
    padding: 0.5rem;
    border-left: 1px solid var(--line);
    font-size: 0.75rem;
    font-weight: 600;
    letter-spacing: 0.02em;
    color: var(--ink-2);
    text-align: center;
    user-select: none;
    font-variant-numeric: tabular-nums;
  }
  .day-head.is-today {
    color: var(--accent);
    box-shadow: inset 0 -2px 0 0 var(--accent);
  }
  .week-allday {
    position: sticky;
    top: 2.1rem;
    z-index: 4;
    grid-template-rows: repeat(var(--lanes, 1), var(--chip-h));
    row-gap: 0.125rem;
    padding: 0.25rem 0;
    background: var(--paper);
    border-bottom: 1px solid var(--line);
  }
  .allday-label {
    display: flex;
    align-items: center;
    justify-content: flex-end;
    padding-right: 0.55rem;
    font-size: 0.6875rem;
    color: var(--ink-3);
  }
  .allday-cell {
    border-left: 1px solid var(--line);
  }
  .allday-bar {
    z-index: 1;
    min-width: 0;
    padding: 0 0.25rem;
  }
  .week-body {
    grid-template-rows: 1fr;
    flex: 1 0 auto;
    min-height: calc(24 * var(--hour-min));
    isolation: isolate;
  }
  .time-col {
    border-right: 1px solid var(--line-strong);
    min-height: 0;
  }
  .time-zone {
    border-right: 1px solid var(--line);
  }
  .week-body .time-col {
    display: grid;
    grid-template-rows: repeat(24, minmax(var(--hour-min), 1fr));
  }
  .hour-label {
    position: relative;
    display: flex;
    align-items: flex-start;
    justify-content: flex-end;
    padding-right: 0.55rem;
    margin-top: -0.5em;
    font-family: var(--font-mono);
    font-size: 0.6875rem;
    font-variant-numeric: tabular-nums;
    line-height: 1;
    color: var(--ink-3);
  }
  .time-zone .hour-label {
    color: color-mix(in srgb, var(--ink-3) 70%, transparent);
  }
  .hour-label::after {
    content: '';
    position: absolute;
    right: -1px;
    top: calc(0.5em - 0.5px);
    width: 6px;
    height: 1px;
    background: var(--line-strong);
  }
  .hour-label.is-first::after {
    display: none;
  }
  .week-day {
    position: relative;
    display: grid;
    grid-template-rows: repeat(24, minmax(var(--hour-min), 1fr));
    border-left: 1px solid var(--line);
    min-height: 0;
    cursor: cell;
    touch-action: none;
  }
  .week-day:focus-visible {
    outline: 2px solid var(--accent);
    outline-offset: -2px;
  }
  .week-day.is-today {
    background: color-mix(in srgb, var(--accent) 4%, transparent);
  }
  .hour-row {
    position: relative;
    border-top: 1px solid var(--line);
    pointer-events: none;
  }
  .hour-row.is-off {
    background: color-mix(in srgb, var(--paper-2) 55%, transparent);
  }
  .hour-row::after {
    content: '';
    position: absolute;
    left: 0;
    right: 0;
    top: 50%;
    border-top: 1px dashed var(--line);
    opacity: 0.55;
  }
  .hour-row:first-child {
    border-top-color: var(--line-strong);
  }
  .block {
    position: absolute;
    z-index: 4;
    margin-left: 2px;
    min-height: 1.25rem;
    container-type: size;
  }
  .block.is-editable {
    cursor: grab;
  }
  .block.is-dragging {
    z-index: 7;
    opacity: 0.85;
  }
  .block-resize {
    position: absolute;
    left: 0;
    right: 0;
    bottom: 0;
    height: 0.4rem;
    cursor: ns-resize;
    z-index: 1;
  }
  .ghost {
    position: absolute;
    left: 2px;
    right: 2px;
    z-index: 5;
    border-radius: 0.375rem;
    background: color-mix(in srgb, var(--accent) 22%, transparent);
    outline: 1px dashed var(--accent);
    outline-offset: -1px;
    pointer-events: none;
  }
  .drag-label {
    position: absolute;
    left: 0.25rem;
    top: 0.15rem;
    z-index: 2;
    padding: 0 0.3rem;
    border-radius: 0.25rem;
    background: var(--paper);
    font-family: var(--font-mono);
    font-size: 0.6875rem;
    color: var(--ink);
    white-space: nowrap;
    pointer-events: none;
  }
  .now-line {
    position: absolute;
    left: 0;
    right: 0;
    z-index: 6;
    height: 1px;
    background: var(--signal);
    pointer-events: none;
  }
  .now-dot {
    position: absolute;
    left: -0.25rem;
    top: -3px;
    width: 7px;
    height: 7px;
    border-radius: 9999px;
    background: var(--signal);
  }
  .month-grid {
    display: flex;
    flex-direction: column;
    gap: 1px;
    background: var(--line);
    min-height: 100%;
  }
  .month-dows {
    position: sticky;
    top: 0;
    z-index: 2;
    display: grid;
    grid-template-columns: repeat(var(--month-cols, 7), minmax(0, 1fr));
    gap: 1px;
    background: var(--line);
  }
  .month-dow {
    background: var(--paper);
    padding: 0.4rem 0.6rem;
    font-size: 0.6875rem;
    font-weight: 600;
    letter-spacing: 0.04em;
    color: var(--ink-3);
  }
  .month-week {
    position: relative;
    display: grid;
    grid-template-columns: repeat(var(--month-cols, 7), minmax(0, 1fr));
    gap: 1px;
    flex: 1 0 auto;
    min-height: var(--cell-min-h);
    overflow: hidden;
  }
  .month-bars {
    position: absolute;
    inset: 0;
    display: grid;
    grid-template-columns: repeat(var(--month-cols, 7), minmax(0, 1fr));
    grid-auto-rows: var(--chip-h);
    column-gap: 1px;
    row-gap: var(--chip-gap);
    align-content: start;
    padding-top: calc(0.4rem + var(--date-h) + var(--chip-gap));
    pointer-events: none;
  }
  .month-bar {
    min-width: 0;
    margin: 0 0.5rem;
    pointer-events: auto;
  }
  .month-cell {
    position: relative;
    display: flex;
    flex-direction: column;
    gap: var(--chip-gap);
    min-height: 0;
    padding: 0.4rem 0.5rem;
    overflow: hidden;
    background: var(--paper);
    text-align: left;
    cursor: cell;
  }
  .month-cell:focus-visible {
    outline: 2px solid var(--accent);
    outline-offset: -2px;
  }
  .month-cell.is-other-month {
    background: color-mix(in srgb, var(--paper-2) 60%, var(--paper));
  }
  .month-cell.is-other-month .month-date {
    opacity: 0.4;
  }
  .month-cell.is-today .month-date {
    color: var(--accent);
    font-weight: 700;
  }
  .month-date {
    display: block;
    height: var(--date-h);
    line-height: var(--date-h);
    font-family: var(--font-mono);
    font-size: 0.75rem;
    font-weight: 600;
    color: var(--ink-2);
  }
  .month-lanes {
    flex: 0 0 auto;
    height: calc(var(--lanes, 0) * (var(--chip-h) + var(--chip-gap)) - var(--chip-gap));
  }
  .month-chip {
    height: var(--chip-h);
    width: 100%;
    flex: 0 0 auto;
  }
  .unit-grid {
    display: grid;
    grid-template-columns: repeat(4, minmax(0, 1fr));
    grid-auto-rows: minmax(var(--cell-min-h), 1fr);
    gap: 1px;
    background: var(--line);
    min-height: 100%;
  }
  .unit-head {
    display: flex;
    align-items: baseline;
    justify-content: space-between;
    gap: 0.5rem;
  }
  .unit-total {
    font-family: var(--font-mono);
    font-size: 0.6875rem;
    color: var(--ink-3);
  }
  .agenda {
    display: flex;
    flex-direction: column;
    gap: 0.25rem;
    padding: 0.75rem 1rem 1.5rem;
  }
  .agenda-day {
    position: sticky;
    top: 0;
    z-index: 1;
    padding: 0.5rem 0 0.25rem;
    background: var(--paper);
    font-size: 0.75rem;
    font-weight: 600;
    letter-spacing: 0.02em;
    color: var(--ink-2);
  }
  .agenda-day.is-today {
    color: var(--accent);
  }
  .agenda-list {
    display: flex;
    flex-direction: column;
    gap: 0.25rem;
  }
  .agenda-item {
    height: 3.5rem;
    container-type: size;
  }
  .agenda-empty {
    padding: 2rem 0;
    text-align: center;
    font-size: 0.8125rem;
    color: var(--ink-3);
  }
  .agenda-more {
    height: 1px;
  }
  .month-more {
    font-family: var(--font-mono);
    font-size: 0.6875rem;
    color: var(--ink-3);
  }
</style>
