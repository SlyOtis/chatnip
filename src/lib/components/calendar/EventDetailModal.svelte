<script lang="ts">
  import { conversationHref } from '$lib/tauri/conversations'
  import { goto } from '$app/navigation'
  import { onMount } from 'svelte'
  import { listen } from '@tauri-apps/api/event'
  import Icon from '@iconify/svelte'
  import type { CalendarEvent } from './types'
  import { Button, ColourSwatch, Field, IconButton, Sheet, Switch, TagField } from '$lib/components/ui'
  import { openUrl } from '@tauri-apps/plugin-opener'
  import ProviderIcon from '$lib/components/icons/ProviderIcon.svelte'
  import { canEdit, conflictsOf, isRecurring, joinUrl, sourceMarks } from '$lib/calendar'
  import { addDays, localDateKey, localTimeKey } from '$lib/dates'
  import { formatDate, formatNumber, t, type MessageKey } from '$lib/i18n.svelte'
  import { api, providersStore } from '$lib/tauri'
  import type { CalendarResponse, EventDraft, EventScope, EventSource } from '$lib/tauri/types'

  interface Props {
    event_id: string
    starts_at: string
    ends_at: string
    onclose: () => void
    onresult: (result: { changed: boolean }) => void
  }

  let { event_id, starts_at, ends_at, onclose, onresult }: Props = $props()

  let event = $state<CalendarEvent | null>(null)
  let events = $state<CalendarEvent[]>([])
  let failure = $state<string | null>(null)
  let changed = false

  async function load() {
    const from = addDays(new Date(starts_at), -1)
    const to = addDays(new Date(ends_at), 2)
    try {
      const list = await api.getEvents({ start: from.toISOString(), end: to.toISOString(), include_dismissed: true })
      events = list
      event = list.find((item) => item.id === event_id || item.sources.some((source) => source.event_id === event_id)) ?? event
    } catch (error) {
      failure = String(error)
    }
  }

  onMount(() => {
    load()
    let off: (() => void) | undefined
    listen('events-updated', () => load()).then((dispose) => (off = dispose))
    return () => off?.()
  })

  function sourceIds(target: CalendarEvent): string[] {
    const ids = target.sources.map((s) => s.event_id)
    return ids.length ? ids : [target.id]
  }

  function done() {
    onresult({ changed: true })
  }

  async function setStatus(status: 'confirmed' | 'dismissed') {
    if (!event) return
    try {
      await api.putEvent({ event_id: event.id, status })
      done()
    } catch (error) {
      failure = String(error)
    }
  }

  async function unmerge() {
    if (!event) return
    try {
      await api.putEventMerge(event.sources.map((s) => s.event_id), false)
      done()
    } catch (error) {
      failure = String(error)
    }
  }

  const join = $derived(event ? joinUrl(event) : null)
  const sourceCount = $derived(event?.sources.length ?? 0)
  const status = $derived(event?.status ?? 'confirmed')
  const conversation = $derived(event?.conversation_id ?? null)
  const local = $derived(!!event && event.sources.every((s) => !s.calendar_id))
  const editable = $derived(!!event && canEdit(event))
  const recurring = $derived(!!event && isRecurring(event))
  const conflicts = $derived(event ? conflictsOf(event, events) : [])
  const RESPONSES: Record<string, MessageKey> = { accepted: 'calendar.response.accepted', tentativelyAccepted: 'calendar.response.maybe', tentative: 'calendar.response.maybe', declined: 'calendar.response.declined', organizer: 'calendar.response.organiser', needsAction: 'calendar.response.notAnswered', notResponded: 'calendar.response.notAnswered' }
  const ANSWERS: [CalendarResponse, MessageKey][] = [['accepted', 'calendar.answer.accept'], ['tentativelyAccepted', 'calendar.answer.maybe'], ['declined', 'calendar.answer.decline']]
  const SCOPES: [EventScope, MessageKey][] = [['this', 'calendar.scope.this'], ['following', 'calendar.scope.following'], ['all', 'calendar.scope.all']]
  let answering = $state<string | null>(null)
  let answerFailure = $state<string | null>(null)
  let answered = $state<Record<string, string>>({})
  let comment = $state('')
  let proposing = $state<string | null>(null)
  let propose_date = $state('')
  let propose_start = $state('')
  let propose_end = $state('')
  let reminded = $state(false)
  let remindFailure = $state<string | null>(null)

  let editing = $state(false)
  let pending = $state<'save' | 'delete' | null>(null)
  let title = $state('')
  let notes = $state('')
  let location = $state('')
  let all_day = $state(false)
  let start_date = $state('')
  let start_time = $state('')
  let end_date = $state('')
  let end_time = $state('')
  let attendee_input = $state('')
  let attendees = $state<string[]>([])
  let colour = $state<string | null>(null)

  function answerable(source: EventSource): boolean {
    const provider = ($providersStore.data ?? []).find((p) => p.id === source.provider_id)
    return !!provider?.capabilities.supports_calendar_responses && !!source.response_status && source.response_status !== 'organizer'
  }

  function proposable(source: EventSource): boolean {
    return answerable(source) && source.provider_type !== 'google'
  }

  async function answer(source: EventSource, response: CalendarResponse, proposed?: { start: string; end: string }) {
    answering = source.event_id
    answerFailure = null
    try {
      await api.putEventResponse(source.event_id, response, comment.trim() || undefined, proposed)
      answered[source.event_id] = response
      proposing = null
      changed = true
    } catch (error) {
      answerFailure = String(error)
    } finally {
      answering = null
    }
  }

  function startProposal(source: EventSource) {
    if (!event) return
    const starts = new Date(event.starts_at)
    const ends = new Date(event.ends_at)
    propose_date = localDateKey(starts)
    propose_start = localTimeKey(starts)
    propose_end = localTimeKey(ends)
    proposing = source.event_id
  }

  function sendProposal(source: EventSource) {
    const start = new Date(`${propose_date}T${propose_start}:00`)
    const end = new Date(`${propose_date}T${propose_end}:00`)
    if (Number.isNaN(start.getTime()) || Number.isNaN(end.getTime()) || end <= start) return
    answer(source, 'tentativelyAccepted', { start: start.toISOString(), end: end.toISOString() })
  }

  const STATUSES: Record<CalendarEvent['status'], MessageKey> = { proposed: 'calendar.status.proposed', confirmed: 'calendar.status.confirmed', dismissed: 'calendar.status.dismissed' }

  function formatTimeRange(e: CalendarEvent): string {
    const startDate = new Date(e.starts_at)
    const endDate = new Date(e.ends_at)
    const dateStr = formatDate(startDate, { weekday: 'long', month: 'long', day: 'numeric', year: 'numeric' })
    if (e.all_day) {
      const last = addDays(endDate, -1)
      return last > startDate ? t('calendar.detail.allDayUntil', { date: dateStr, until: formatDate(last, { weekday: 'long', month: 'long', day: 'numeric' }) }) : t('calendar.detail.allDay', { date: dateStr })
    }
    const startStr = formatDate(startDate, { hour: '2-digit', minute: '2-digit' })
    const endStr = formatDate(endDate, { hour: '2-digit', minute: '2-digit' })
    return `${dateStr}, ${startStr} – ${endStr}`
  }

  function openConversation(id: string) {
    goto(conversationHref(id))
  }

  function close() {
    if (changed) done()
    else onclose()
  }

  function startEditing() {
    if (!event) return
    const starts = new Date(event.starts_at)
    const ends = new Date(event.ends_at)
    title = event.title
    notes = event.notes
    location = event.location
    all_day = event.all_day
    start_date = localDateKey(starts)
    start_time = localTimeKey(starts)
    end_date = localDateKey(event.all_day ? addDays(ends, -1) : ends)
    end_time = localTimeKey(ends)
    attendees = [...event.attendees]
    attendee_input = ''
    colour = event.colour
    editing = true
  }

  function draft(): EventDraft {
    const starts = all_day ? new Date(`${start_date}T00:00:00`) : new Date(`${start_date}T${start_time}:00`)
    const ends = all_day ? addDays(new Date(`${end_date || start_date}T00:00:00`), 1) : new Date(`${end_date || start_date}T${end_time}:00`)
    return { title: title.trim(), notes: notes.trim(), location: location.trim(), starts_at: starts.toISOString(), ends_at: ends.toISOString(), all_day, attendees, colour, recurrence: event?.recurrence ?? null }
  }

  async function save(scope: EventScope = 'this') {
    if (!event || !title.trim()) return
    const body = draft()
    pending = null
    try {
      for (const id of sourceIds(event)) await api.putEvent({ event_id: id, draft: body, scope })
      editing = false
      done()
    } catch (error) {
      failure = String(error)
    }
  }

  async function remove(scope: EventScope = 'this') {
    if (!event) return
    pending = null
    try {
      for (const id of sourceIds(event)) await api.deleteEvent(id, scope)
      done()
    } catch (error) {
      failure = String(error)
    }
  }

  function askOr(action: 'save' | 'delete') {
    if (recurring) pending = action
    else if (action === 'save') save()
    else remove()
  }

  function pickScope(scope: EventScope) {
    if (pending === 'save') save(scope)
    else if (pending === 'delete') remove(scope)
  }

  function addAttendee() {
    const email = attendee_input.trim()
    if (email && email.includes('@') && !attendees.includes(email)) {
      attendees = [...attendees, email]
      attendee_input = ''
    }
  }

  async function remind() {
    if (!event) return
    remindFailure = null
    try {
      await api.postReminder({ conversation_id: event.conversation_id, note: event.title, at: new Date(new Date(event.starts_at).getTime() - 10 * 60 * 1000).toISOString() })
      reminded = true
    } catch (error) {
      remindFailure = String(error)
    }
  }

  function handleKeydown(e: KeyboardEvent) {
    if (editing && e.key === 'Enter' && (e.metaKey || e.ctrlKey)) askOr('save')
  }

  const line = 'flex items-start gap-3 border-b border-line py-2 last:border-b-0'
  const key = 'w-14 shrink-0 pt-0.5 font-mono text-[11px] text-ink-3'
</script>

{#if event}
  <Sheet testid="calendar-detail" label={event.title} width="30rem" onclose={close}>
    <div class="px-5 pb-3 pt-5" onkeydown={handleKeydown} role="presentation">
      {#if failure}
        <p data-testid="calendar-detail-failure" class="mb-2 text-[13px] text-error-500">{failure}</p>
      {/if}
      {#if editing}
        <input data-testid="calendar-detail-edit-title" bind:value={title} type="text" placeholder={t('calendar.create.eventTitle')} class="w-full border-b border-line bg-transparent pb-2 text-[15px] font-medium text-ink outline-none placeholder:text-ink-3 focus:border-accent" />
        <div class="mt-2">
          <div class={line}>
            <span class={key}>{t('calendar.detail.when')}</span>
            <div class="flex min-w-0 flex-1 flex-wrap items-center gap-2">
              <Field data-testid="calendar-detail-start-date" bind:value={start_date} type="date" size="sm" mono class="w-36" />
              {#if !all_day}<Field data-testid="calendar-detail-start-time" bind:value={start_time} type="time" size="sm" mono class="w-24" />{/if}
              <span class="text-ink-3">–</span>
              <Field data-testid="calendar-detail-end-date" bind:value={end_date} type="date" size="sm" mono class="w-36" />
              {#if !all_day}<Field data-testid="calendar-detail-end-time" bind:value={end_time} type="time" size="sm" mono class="w-24" />{/if}
            </div>
          </div>
          <div class={line}>
            <span class={key}>{t('calendar.create.allDayKey')}</span>
            <Switch testid="calendar-detail-all-day" bind:checked={all_day} label={t('calendar.allDay')} />
          </div>
          <div class={line}>
            <span class={key}>{t('calendar.detail.where')}</span>
            <input data-testid="calendar-detail-edit-location" bind:value={location} type="text" placeholder={t('calendar.create.location')} class="flex-1 bg-transparent text-[14px] text-ink outline-none placeholder:text-ink-3" />
          </div>
          <div class={line}>
            <span class={key}>{t('calendar.detail.with')}</span>
            <div class="flex min-w-0 flex-1 flex-wrap items-center gap-x-2 gap-y-1">
              {#each attendees as email (email)}
                <button type="button" data-testid="calendar-detail-attendee" data-email={email} class="inline-flex items-center gap-1 font-mono text-[12px] text-ink hover:text-error-600" onclick={() => (attendees = attendees.filter((a) => a !== email))} aria-label={t('calendar.create.removeAttendee', { email })}>
                  {email}<Icon icon="lucide:x" class="text-[12px] text-ink-3" />
                </button>
              {/each}
              <input data-testid="calendar-detail-attendee-input" bind:value={attendee_input} type="email" placeholder={attendees.length === 0 ? t('calendar.create.email') : ''} onkeydown={(e) => { if (e.key === 'Enter') { e.preventDefault(); addAttendee() } }} onblur={addAttendee} class="min-w-[8rem] flex-1 bg-transparent text-[14px] text-ink outline-none placeholder:text-ink-3" />
            </div>
          </div>
          <div class={line}>
            <span class={key}>{t('calendar.detail.colour')}</span>
            <ColourSwatch value={colour} clearable size="sm" label={t('calendar.detail.colour')} onpick={(value) => (colour = value)} />
          </div>
          <textarea data-testid="calendar-detail-edit-notes" bind:value={notes} placeholder={t('calendar.create.notes')} rows="3" class="mt-2 w-full resize-none bg-transparent py-1 text-[14px] leading-6 text-ink outline-none placeholder:text-ink-3"></textarea>
        </div>
      {:else}
        <h2 data-testid="calendar-detail-title" data-id={event.id} data-status={event.status} class="break-words text-[15px] font-semibold tracking-tight text-ink">{event.title}</h2>
        <p class="mt-0.5 text-[13px] text-ink-3">{event.origin === 'synced' ? (event.sources.length > 1 ? t('calendar.detail.inCalendars', { count: event.sources.length }) : t('calendar.detail.fromCalendar')) : t(STATUSES[event.status])}{event.origin === 'parsed' ? t('calendar.detail.parsedAt', { percent: formatNumber(event.confidence, { style: 'percent' }) }) : ''}{recurring ? ` · ${t('calendar.detail.repeats')}` : ''}</p>
        <div class="mt-2"><TagField objectType="event" objectId={event.id} /></div>
        <div class="mt-4">
          <div class={line}>
            <span class={key}>{t('calendar.detail.when')}</span>
            <span class="text-[14px] text-ink">{formatTimeRange(event)}</span>
          </div>
          {#if conflicts.length > 0}
            <div class={line}>
              <span class={key}>{t('calendar.detail.conflicts')}</span>
              <div class="flex min-w-0 flex-1 flex-col gap-0.5">
                <span data-testid="calendar-detail-conflicts" class="inline-flex w-fit items-center gap-1 rounded-full bg-warn-500/15 px-2 py-0.5 font-mono text-[11px] text-warn-600"><Icon icon="lucide:triangle-alert" class="text-[11px]" />{t('calendar.detail.conflictCount', { count: conflicts.length })}</span>
                {#each conflicts as other (other.id)}
                  <span class="truncate text-[13px] text-ink-2">{formatDate(other.starts_at, { hour: '2-digit', minute: '2-digit' })} {other.title}</span>
                {/each}
              </div>
            </div>
          {/if}
          {#if event.sources.length > 0}
            <div class={line}>
              <span class={key}>{t('calendar.detail.in')}</span>
              <div class="flex min-w-0 flex-1 flex-col gap-1">
                {#each event.sources as source (source.event_id)}
                  <div class="flex min-w-0 items-center gap-2 text-[14px] text-ink">
                    <span class="size-2 shrink-0 rounded-full" style:background={source.colour ?? 'var(--line-strong)'}></span>
                    <ProviderIcon providers={sourceMarks([source])} size="sm" />
                    <span class="min-w-0 flex-1 overflow-hidden text-ellipsis whitespace-nowrap">{source.calendar_name}</span>
                    {#if source.response_status}
                      {@const status = answered[source.event_id] ?? source.response_status}
                      <span data-testid="calendar-detail-response" data-source={source.event_id} data-status={status} class="font-mono text-[11px] text-ink-3">{RESPONSES[status] ? t(RESPONSES[status]) : status}</span>
                    {/if}
                  </div>
                  {#if answerable(source)}
                    <div class="flex flex-wrap items-center gap-1 pl-4">
                      {#each ANSWERS as [response, label] (response)}
                        <Button testid="calendar-answer-{response}" size="sm" variant={(answered[source.event_id] ?? source.response_status) === response ? 'primary' : 'secondary'} busy={answering === source.event_id} disabled={answering !== null} onclick={() => answer(source, response)}>{t(label)}</Button>
                      {/each}
                      {#if proposable(source)}
                        <Button testid="calendar-answer-propose" size="sm" icon="lucide:clock-arrow-up" disabled={answering !== null} onclick={() => (proposing === source.event_id ? (proposing = null) : startProposal(source))}>{t('calendar.detail.proposeTime')}</Button>
                      {/if}
                    </div>
                    <input data-testid="calendar-answer-comment" bind:value={comment} type="text" placeholder={t('calendar.detail.answerComment')} class="ml-4 bg-transparent text-[13px] text-ink outline-none placeholder:text-ink-3" />
                    {#if proposing === source.event_id}
                      <div class="ml-4 flex flex-wrap items-center gap-2">
                        <Field data-testid="calendar-propose-date" bind:value={propose_date} type="date" size="sm" mono class="w-36" />
                        <Field data-testid="calendar-propose-start" bind:value={propose_start} type="time" size="sm" mono class="w-24" />
                        <span class="text-ink-3">–</span>
                        <Field data-testid="calendar-propose-end" bind:value={propose_end} type="time" size="sm" mono class="w-24" />
                        <Button testid="calendar-propose-send" size="sm" variant="primary" busy={answering === source.event_id} onclick={() => sendProposal(source)}>{t('calendar.detail.sendProposal')}</Button>
                      </div>
                    {/if}
                  {/if}
                {/each}
                {#if answerFailure}
                  <p data-testid="calendar-answer-failure" class="text-[13px] text-error-500">{answerFailure}</p>
                {/if}
              </div>
            </div>
          {/if}
          {#if join}
            <div class={line}>
              <span class={key}>{t('calendar.detail.join')}</span>
              <Button testid="calendar-join" size="sm" variant="secondary" icon="lucide:video" onclick={() => openUrl(join as string).catch(() => {})}>{join.includes('meet.google') ? t('calendar.detail.joinMeet') : join.includes('teams.microsoft') ? t('calendar.detail.joinTeams') : t('calendar.detail.joinPlain')}</Button>
            </div>
          {/if}
          {#if event.location}
            <div class={line}>
              <span class={key}>{t('calendar.detail.where')}</span>
              <span class="text-[14px] text-ink">{event.location}</span>
            </div>
          {/if}
          {#if event.attendees.length > 0}
            <div class={line}>
              <span class={key}>{t('calendar.detail.with')}</span>
              <span class="font-mono text-[12px] leading-5 text-ink">{event.attendees.join(', ')}</span>
            </div>
          {/if}
          {#if event.notes}
            <div class={line}>
              <span class={key}>{t('calendar.detail.notes')}</span>
              <span class="whitespace-pre-wrap text-[14px] leading-6 text-ink-2">{event.notes}</span>
            </div>
          {/if}
          {#if event.conversation_id}
            <div class={line}>
              <span class={key}>{t('calendar.detail.from')}</span>
              <button data-testid="calendar-detail-conversation" class="text-[14px] text-accent hover:underline" onclick={() => conversation && openConversation(conversation)}>{t('calendar.detail.openConversation')}</button>
            </div>
          {/if}
          {#if event.status !== 'dismissed' && new Date(event.starts_at) > new Date()}
            <div class={line}>
              <span class={key}>{t('calendar.detail.remind')}</span>
              <Button testid="calendar-detail-remind" size="sm" icon={reminded ? 'lucide:bell-ring' : 'lucide:bell'} disabled={reminded} onclick={remind}>{reminded ? t('calendar.detail.reminded') : t('calendar.detail.remindMe')}</Button>
              {#if remindFailure}<span class="text-[13px] text-error-500">{remindFailure}</span>{/if}
            </div>
          {/if}
        </div>
      {/if}
    </div>
    {#snippet footer()}
      {#if pending}
        <span class="text-[12.5px] text-ink-3">{t(pending === 'save' ? 'calendar.scope.askSave' : 'calendar.scope.askDelete')}</span>
        <span class="ml-auto"></span>
        {#each SCOPES as [scope, label] (scope)}
          <Button testid="calendar-scope-{scope}" size="sm" variant={scope === 'this' ? 'primary' : 'secondary'} onclick={() => pickScope(scope)}>{t(label)}</Button>
        {/each}
        <IconButton size="sm" icon="lucide:x" label={t('common.cancel')} onclick={() => (pending = null)} />
      {:else if editing}
        <Button testid="calendar-detail-cancel-edit" onclick={() => (editing = false)}>{t('common.cancel')}</Button>
        <span class="ml-auto"></span>
        <Button testid="calendar-detail-save" variant="primary" keys="⌘↵" disabled={!title.trim()} onclick={() => askOr('save')}>{t('common.save')}</Button>
      {:else}
        {#if local || editable}
          <Button testid="calendar-detail-delete" variant="danger" icon="lucide:trash-2" onclick={() => askOr('delete')}>{t('common.delete')}</Button>
        {/if}
        {#if editable}
          <Button testid="calendar-detail-edit" icon="lucide:pencil" onclick={startEditing}>{t('common.edit')}</Button>
        {/if}
        {#if sourceCount > 1}
          <Button testid="calendar-detail-unmerge" icon="lucide:split" onclick={unmerge}>{t('calendar.detail.showSeparately')}</Button>
        {/if}
        <span class="ml-auto"></span>
        {#if status !== 'dismissed'}
          <Button testid="calendar-detail-dismiss" onclick={() => setStatus('dismissed')}>{t('common.dismiss')}</Button>
        {/if}
        {#if status !== 'confirmed'}
          <Button testid="calendar-detail-confirm" variant="primary" onclick={() => setStatus('confirmed')}>{t('common.confirm')}</Button>
        {:else}
          <Button testid="calendar-detail-close" onclick={close}>{t('common.close')}</Button>
        {/if}
      {/if}
    {/snippet}
  </Sheet>
{/if}
