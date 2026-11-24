import type { BusySpan, CalendarEvent, EventSource, FreeBusy, ProviderCalendar } from '$lib/tauri/types'
import type { CalendarView } from '$lib/components/calendar/types'
import { providerIcon, providerLabel } from '$lib/providerIcons'
import { addDays, sameDay, startOfWeek } from '$lib/dates'
import { formatDate, t } from '$lib/i18n.svelte'

export const LOCAL_TARGET = 'local'

export type MeetingKind = 'teams' | 'meet'

export interface CalendarConnection {
  provider_id: string
  name: string
  mark: { provider_type: string; external_id: string | null; name: string }
  calendars: ProviderCalendar[]
}

function source(calendar: Pick<ProviderCalendar, 'provider_type' | 'provider_external_id'>) {
  return { provider_type: calendar.provider_type, external_id: calendar.provider_external_id }
}

export function meetingKind(calendar: Pick<ProviderCalendar, 'provider_type' | 'provider_external_id'>): MeetingKind | null {
  const icon = providerIcon(source(calendar), 'email')
  if (icon.includes('microsoft')) return 'teams'
  if (icon.includes('google')) return 'meet'
  return null
}

export function meetingKinds(calendars: ProviderCalendar[], targets: string[]): MeetingKind[] {
  const kinds = new Set<MeetingKind>()
  for (const calendar of calendars) {
    if (!targets.includes(calendar.id)) continue
    const kind = meetingKind(calendar)
    if (kind) kinds.add(kind)
  }
  return [...kinds]
}

export function meetingLabel(kinds: MeetingKind[]): string {
  if (kinds.length === 2) return t('calendar.meeting.either')
  return kinds[0] === 'meet' ? 'Google Meet' : t('calendar.meeting.teams')
}

export function connections(calendars: ProviderCalendar[]): CalendarConnection[] {
  const byProvider = new Map<string, CalendarConnection>()
  for (const calendar of calendars) {
    const known = byProvider.get(calendar.provider_id)
    if (known) {
      known.calendars.push(calendar)
      continue
    }
    byProvider.set(calendar.provider_id, {
      provider_id: calendar.provider_id,
      name: calendar.provider_name || providerLabel(source(calendar)),
      mark: { ...source(calendar), name: calendar.provider_name },
      calendars: [calendar]
    })
  }
  return [...byProvider.values()]
}

export function defaultTargets(calendars: ProviderCalendar[]): string[] {
  const primary = calendars.find((c) => c.can_write && c.enabled && c.is_primary) ?? calendars.find((c) => c.can_write && c.enabled)
  return primary ? [primary.id] : [LOCAL_TARGET]
}

export function sourceMarks(sources: EventSource[]) {
  return sources
    .filter((s) => s.provider_type)
    .map((s) => ({ provider_type: s.provider_type as string, external_id: s.provider_external_id, name: s.calendar_name, conversation_type: 'email' }))
}

export function eventColour(event: CalendarEvent): string | null {
  return event.colour ?? event.sources.find((s) => s.colour)?.colour ?? null
}

export function joinUrl(event: CalendarEvent): string | null {
  return event.online_meeting_url ?? event.sources.find((s) => s.online_meeting_url)?.online_meeting_url ?? null
}

export function canEdit(event: CalendarEvent): boolean {
  const remote = event.sources.filter((s) => s.calendar_id)
  if (remote.length === 0) return event.origin !== 'synced' || !event.calendar_id
  if (!remote.every((s) => s.can_write)) return false
  return event.response_status === 'organizer' || !event.organizer
}

export function isRecurring(event: CalendarEvent): boolean {
  return !!event.recurrence || !!event.series_id
}

export function eventMs(event: Pick<CalendarEvent, 'starts_at' | 'ends_at'>): { start: number; end: number } {
  const start = new Date(event.starts_at).getTime()
  return { start, end: Math.max(new Date(event.ends_at).getTime(), start) }
}

export function conflictsOf(event: CalendarEvent, events: CalendarEvent[]): CalendarEvent[] {
  if (event.all_day) return []
  const own = eventMs(event)
  const day = new Date(own.start)
  return events.filter((other) => {
    if (other.id === event.id || other.all_day || other.status === 'dismissed') return false
    if (other.sources.some((s) => event.sources.some((mine) => mine.event_id === s.event_id))) return false
    const span = eventMs(other)
    return span.start < own.end && span.end > own.start && sameDay(day, new Date(span.start))
  })
}

export interface RangeWindow {
  startMs: number
  endMs: number
  loadedAt: number
}

export interface RangeGap {
  startMs: number
  endMs: number
}

export function mergeWindows(windows: RangeWindow[]): RangeWindow[] {
  if (windows.length <= 1) return windows.slice()
  const sorted = [...windows].sort((a, b) => a.startMs - b.startMs)
  const out: RangeWindow[] = [{ ...sorted[0] }]
  for (let i = 1; i < sorted.length; i += 1) {
    const last = out[out.length - 1]
    const next = sorted[i]
    if (next.startMs <= last.endMs) {
      last.endMs = Math.max(last.endMs, next.endMs)
      last.loadedAt = Math.max(last.loadedAt, next.loadedAt)
    } else out.push({ ...next })
  }
  return out
}

export function findGaps(loaded: RangeWindow[], start: number, end: number, staleMs: number, nowMs: number): RangeGap[] {
  const fresh = loaded.filter((w) => nowMs - w.loadedAt < staleMs)
  if (fresh.length === 0) return [{ startMs: start, endMs: end }]
  const sorted = [...fresh].sort((a, b) => a.startMs - b.startMs)
  const gaps: RangeGap[] = []
  let cursor = start
  for (const w of sorted) {
    if (w.endMs <= cursor) continue
    if (w.startMs > cursor) gaps.push({ startMs: cursor, endMs: Math.min(w.startMs, end) })
    cursor = Math.max(cursor, w.endMs)
    if (cursor >= end) break
  }
  if (cursor < end) gaps.push({ startMs: cursor, endMs: end })
  return gaps
}

export const VIEW_LADDER: CalendarView[] = ['year', 'quarter', 'month', 'week', 'day', 'agenda']

export const SPAN_MAX: Partial<Record<CalendarView, number>> = { day: 31, week: 26, month: 24, year: 10 }

export const WEEK_STARTS = ['sun', 'mon', 'tue', 'wed', 'thu', 'fri', 'sat'] as const

export type WeekStart = (typeof WEEK_STARTS)[number]

export const CALENDAR_DEFAULTS = {
  'calendar.weekStart': 'mon',
  'calendar.workingHours': '08:00-16:00',
  'calendar.hideWeekends': 'false',
  'calendar.secondTimeZone': ''
} as const

export type CalendarSettingKey = keyof typeof CALENDAR_DEFAULTS

export function calendarSetting(settings: Record<string, string>, key: CalendarSettingKey): string {
  return settings[key] || CALENDAR_DEFAULTS[key]
}

export function weekStartIndex(settings: Record<string, string>): number {
  const index = WEEK_STARTS.indexOf(calendarSetting(settings, 'calendar.weekStart') as WeekStart)
  return index < 0 ? 1 : index
}

export function workingHours(settings: Record<string, string>): [number, number] {
  const [from, to] = calendarSetting(settings, 'calendar.workingHours').split('-')
  const hour = (value: string | undefined, fallback: number) => {
    const [h, m] = (value ?? '').split(':').map(Number)
    return Number.isFinite(h) ? h + (Number.isFinite(m) ? m / 60 : 0) : fallback
  }
  return [hour(from, 8), hour(to, 16)]
}

export function windowOf(view: CalendarView, date: Date, count: number, weekStart = 1): { start: Date; end: Date } {
  const y = date.getFullYear()
  const m = date.getMonth()
  if (view === 'year') return { start: new Date(y, 0, 1), end: new Date(y + count, 0, 1) }
  if (view === 'quarter') return { start: new Date(y, Math.floor(m / 3) * 3, 1), end: new Date(y, Math.floor(m / 3) * 3 + 3, 1) }
  if (view === 'month') return { start: new Date(y, m, 1), end: new Date(y, m + count, 1) }
  if (view === 'week' || view === 'agenda') {
    const start = startOfWeek(date, weekStart)
    return { start, end: addDays(start, 7 * count) }
  }
  const start = new Date(y, m, date.getDate())
  return { start, end: addDays(start, count) }
}

export function navigateDate(view: CalendarView, date: Date, direction: number, count: number): Date {
  const next = new Date(date)
  if (view === 'year') next.setFullYear(next.getFullYear() + direction * count)
  else if (view === 'quarter') next.setMonth(next.getMonth() + direction * 3)
  else if (view === 'month') next.setMonth(next.getMonth() + direction * count)
  else if (view === 'week' || view === 'agenda') next.setDate(next.getDate() + direction * 7 * count)
  else next.setDate(next.getDate() + direction * count)
  return next
}

function cap(text: string): string {
  return text.charAt(0).toUpperCase() + text.slice(1)
}

export function rangeLabel(view: CalendarView, date: Date, count: number, weekStart = 1): string {
  const { start, end } = windowOf(view, date, count, weekStart)
  const last = new Date(end.getTime() - 1)
  if (view === 'year') return count > 1 ? `${start.getFullYear()} – ${last.getFullYear()}` : String(start.getFullYear())
  if (view === 'quarter') return `Q${Math.floor(start.getMonth() / 3) + 1} ${start.getFullYear()}`
  if (view === 'month') return count > 1 ? `${cap(formatDate(start, { month: 'short', year: 'numeric' }))} – ${cap(formatDate(last, { month: 'short', year: 'numeric' }))}` : cap(formatDate(start, { month: 'long', year: 'numeric' }))
  if (view === 'day' && count === 1) return cap(formatDate(start, { weekday: 'long', month: 'long', day: 'numeric', year: 'numeric' }))
  return `${cap(formatDate(start, { day: 'numeric', month: 'short' }))} – ${cap(formatDate(last, { day: 'numeric', month: 'short', year: 'numeric' }))}`
}

export function fetchRange(view: CalendarView, date: Date, count: number, weekStart = 1): { start: Date; end: Date } {
  const { start, end } = windowOf(view, date, count, weekStart)
  const lead = view === 'month' || view === 'quarter' || view === 'year' ? 7 : 0
  return { start: addDays(start, -lead), end: addDays(end, lead) }
}

export const RECURRENCES = ['none', 'daily', 'weekly', 'monthly', 'yearly'] as const

export type Recurrence = (typeof RECURRENCES)[number]

export function recurrenceRule(frequency: Recurrence, until: string): string | null {
  if (frequency === 'none') return null
  const rule = `FREQ=${frequency.toUpperCase()}`
  if (!until) return rule
  const [y, m, d] = until.split('-')
  return `${rule};UNTIL=${y}${m}${d}T000000Z`
}

export function recurrenceOf(rule: string | null): { frequency: Recurrence; until: string } {
  const frequency = (rule?.match(/FREQ=(\w+)/)?.[1] ?? 'NONE').toLowerCase()
  const until = rule?.match(/UNTIL=(\d{4})(\d{2})(\d{2})/)
  return { frequency: (RECURRENCES as readonly string[]).includes(frequency) ? (frequency as Recurrence) : 'none', until: until ? `${until[1]}-${until[2]}-${until[3]}` : '' }
}

export function busyOn(free: FreeBusy[], day: Date): BusySpan[] {
  const dayStart = new Date(day.getFullYear(), day.getMonth(), day.getDate()).getTime()
  const dayEnd = addDays(new Date(dayStart), 1).getTime()
  return free
    .flatMap((person) => person.busy)
    .map((span) => ({ start: new Date(Math.max(new Date(span.start).getTime(), dayStart)).toISOString(), end: new Date(Math.min(new Date(span.end).getTime(), dayEnd)).toISOString() }))
    .filter((span) => new Date(span.start).getTime() < new Date(span.end).getTime())
}

export function freeSlot(free: FreeBusy[], day: Date, minutes: number, hours: [number, number], stepMinutes = 15): { start: Date; end: Date } | null {
  const spans = busyOn(free, day).map((span) => ({ start: new Date(span.start).getTime(), end: new Date(span.end).getTime() }))
  const base = new Date(day.getFullYear(), day.getMonth(), day.getDate()).getTime()
  const from = base + hours[0] * 3600000
  const to = base + hours[1] * 3600000
  const length = minutes * 60000
  for (let start = from; start + length <= to; start += stepMinutes * 60000) {
    const end = start + length
    if (!spans.some((span) => span.start < end && span.end > start)) return { start: new Date(start), end: new Date(end) }
  }
  return null
}

export function joinable(event: CalendarEvent, now: Date, leadMinutes = 10): boolean {
  if (!joinUrl(event) || event.status === 'dismissed') return false
  const { start, end } = eventMs(event)
  const at = now.getTime()
  return at >= start - leadMinutes * 60000 && at < end
}
