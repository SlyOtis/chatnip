<script lang="ts">
  import Icon from '@iconify/svelte'
  import { onMount } from 'svelte'
  import type { FreeBusy, ProviderCalendar } from '$lib/tauri/types'
  import { api } from '$lib/tauri'
  import { Button, Field, Kbd, Select, Sheet, Switch } from '$lib/components/ui'
  import ProviderIcon from '$lib/components/icons/ProviderIcon.svelte'
  import { busyOn, connections, defaultTargets, freeSlot, LOCAL_TARGET, meetingKinds, meetingLabel, RECURRENCES, recurrenceRule, type Recurrence } from '$lib/calendar'
  import { addDays, localDateKey, localTimeKey } from '$lib/dates'
  import { t, type MessageKey } from '$lib/i18n.svelte'

  interface Props {
    initial_date: string
    initial_end?: string | null
    initial_all_day?: boolean
    initial_title?: string
    conversation_id?: string | null
    working_hours?: [number, number]
    onclose: () => void
    onresult: (result: { created: number; failures: string[] }) => void
  }

  let { initial_date, initial_end = null, initial_all_day = false, initial_title = '', conversation_id = null, working_hours = [8, 16], onclose, onresult }: Props = $props()

  let calendars = $state<ProviderCalendar[]>([])
  let targets = $state<string[]>([])
  let online_meeting = $state(false)
  const writable = $derived(calendars.filter((c) => c.can_write))
  const groups = $derived(connections(writable))
  const kinds = $derived(meetingKinds(writable, targets))
  const localOn = $derived(targets.includes(LOCAL_TARGET))
  const remoteTargets = $derived(targets.filter((id) => id !== LOCAL_TARGET))

  function toggleTarget(id: string) {
    targets = targets.includes(id) ? targets.filter((target) => target !== id) : [...targets, id]
  }

  let quick = $state('')
  let parsing = $state(false)
  let title = $state(initial_title)
  let notes = $state('')
  let location = $state('')
  let all_day = $state(initial_all_day)
  let start_date = $state('')
  let start_time = $state('')
  let end_date = $state('')
  let end_time = $state('')
  let attendee_input = $state('')
  let attendees = $state<string[]>([])
  let frequency = $state<Recurrence>('none')
  let until = $state('')
  let free = $state<FreeBusy[]>([])
  let freeFor = $state('')
  let searching = $state(false)
  let noSlot = $state(false)
  let saving = $state(false)
  let failure = $state<string | null>(null)

  const RECURRENCE_LABELS: Record<Recurrence, MessageKey> = { none: 'calendar.recurrence.none', daily: 'calendar.recurrence.daily', weekly: 'calendar.recurrence.weekly', monthly: 'calendar.recurrence.monthly', yearly: 'calendar.recurrence.yearly' }
  const recurrenceOptions = $derived(RECURRENCES.map((value) => ({ value, label: t(RECURRENCE_LABELS[value]) })))

  onMount(() => {
    const starts = new Date(initial_date)
    const start = Number.isNaN(starts.getTime()) ? new Date() : starts
    const end = initial_end ? new Date(initial_end) : new Date(start.getTime() + 60 * 60 * 1000)
    start_date = localDateKey(start)
    start_time = localTimeKey(start)
    end_date = localDateKey(initial_all_day ? addDays(end, -1) : end)
    end_time = localTimeKey(end)
    api
      .getCalendars()
      .then((known) => {
        calendars = known
        targets = defaultTargets(known.filter((c) => c.can_write))
      })
      .catch((error) => (failure = String(error)))
  })

  const day = $derived(start_date ? new Date(`${start_date}T00:00:00`) : null)
  const busy = $derived(day ? busyOn(free, day) : [])

  $effect(() => {
    const wanted = attendees.length > 0 && remoteTargets.length > 0 && start_date ? `${start_date}|${[...attendees].sort().join(',')}` : ''
    if (wanted === freeFor) return
    freeFor = wanted
    if (!wanted || !day) {
      free = []
      return
    }
    const from = day.toISOString()
    const to = addDays(day, 1).toISOString()
    api.getFreeBusy({ emails: attendees, start: from, end: to }).then((found) => { if (freeFor === wanted) free = found }).catch(() => (free = []))
  })

  function addAttendee() {
    const email = attendee_input.trim()
    if (email && email.includes('@') && !attendees.includes(email)) {
      attendees = [...attendees, email]
      attendee_input = ''
    }
  }

  function removeAttendee(email: string) {
    attendees = attendees.filter((a) => a !== email)
  }

  function handleAttendeeKeydown(e: KeyboardEvent) {
    if (e.key === 'Enter') {
      e.preventDefault()
      addAttendee()
    }
  }

  async function parseQuick(e: KeyboardEvent) {
    if (e.key !== 'Enter' || !quick.trim() || parsing) return
    e.preventDefault()
    parsing = true
    try {
      const [draft] = await api.postEventDraft(quick.trim())
      if (!draft) return
      title = draft.title || title
      notes = draft.notes ?? notes
      location = draft.location ?? location
      all_day = !!draft.all_day
      const starts = new Date(draft.starts_at)
      if (!Number.isNaN(starts.getTime())) {
        start_date = localDateKey(starts)
        start_time = localTimeKey(starts)
        const ends = draft.ends_at ? new Date(draft.ends_at) : new Date(starts.getTime() + (all_day ? 24 : 1) * 60 * 60 * 1000)
        end_date = localDateKey(all_day ? addDays(ends, -1) : ends)
        end_time = localTimeKey(ends)
      }
      for (const email of draft.attendees ?? []) if (email.includes('@') && !attendees.includes(email)) attendees = [...attendees, email]
      quick = ''
    } catch {
      noSlot = false
    } finally {
      parsing = false
    }
  }

  function durationMinutes(): number {
    const starts = new Date(`${start_date}T${start_time || '00:00'}:00`).getTime()
    const ends = new Date(`${end_date || start_date}T${end_time || '01:00'}:00`).getTime()
    return Math.max(15, Math.round((ends - starts) / 60000) || 60)
  }

  function findTime() {
    if (!day) return
    searching = true
    const slot = freeSlot(free, day, durationMinutes(), working_hours)
    searching = false
    noSlot = !slot
    if (!slot) return
    start_date = localDateKey(slot.start)
    start_time = localTimeKey(slot.start)
    end_date = localDateKey(slot.end)
    end_time = localTimeKey(slot.end)
  }

  async function handleSubmit() {
    if (!title.trim() || targets.length === 0 || saving) return
    const starts = all_day ? new Date(`${start_date}T00:00:00`) : new Date(`${start_date}T${start_time}:00`)
    const ends = all_day ? addDays(new Date(`${end_date || start_date}T00:00:00`), 1) : new Date(`${end_date || start_date}T${end_time}:00`)
    saving = true
    failure = null
    try {
      const result = await api.postEvent({
        draft: { title: title.trim(), notes: notes.trim(), location: location.trim(), starts_at: starts.toISOString(), ends_at: ends.toISOString(), all_day, attendees, recurrence: recurrenceRule(frequency, until) },
        targets,
        online_meeting: online_meeting && kinds.length > 0,
        conversation_id
      })
      onresult({ created: result.events.length, failures: result.failures })
    } catch (error) {
      failure = String(error)
    } finally {
      saving = false
    }
  }

  function handleKeydown(e: KeyboardEvent) {
    if (e.key === 'Enter' && (e.metaKey || e.ctrlKey)) handleSubmit()
  }

  function pct(iso: string): number {
    const at = new Date(iso)
    return ((at.getHours() * 60 + at.getMinutes()) / 1440) * 100
  }

  const line = 'flex items-center gap-3 border-b border-line py-2'
  const key = 'w-14 shrink-0 font-mono text-[11px] text-ink-3'
</script>

<Sheet testid="calendar-create-sheet" label={t('calendar.create.title')} width="30rem" onclose={onclose}>
  <div class="px-5 pb-3 pt-5" onkeydown={handleKeydown} role="presentation">
    <div class="mb-2 flex items-center gap-2 rounded-[0.5rem] bg-paper-2 px-2.5">
      <Icon icon={parsing ? 'lucide:loader-circle' : 'lucide:sparkles'} class="shrink-0 text-[13px] text-ink-3 {parsing ? 'animate-spin' : ''}" />
      <input data-testid="calendar-create-quick" bind:value={quick} type="text" placeholder={t('calendar.create.quickAdd')} onkeydown={parseQuick} class="h-8 w-full bg-transparent text-[13.5px] text-ink outline-none placeholder:text-ink-3" />
    </div>
    <input data-testid="calendar-create-title" bind:value={title} type="text" placeholder={t('calendar.create.eventTitle')} class="w-full border-b border-line bg-transparent pb-2 text-[15px] font-medium text-ink outline-none placeholder:text-ink-3 focus:border-accent" />
    {#if failure}
      <p data-testid="calendar-create-failure" class="mt-2 text-[13px] text-error-500">{failure}</p>
    {/if}
    <div class={line}>
      <span class={key}>{t('calendar.detail.when')}</span>
      <Field data-testid="calendar-create-start-date" bind:value={start_date} type="date" size="sm" mono class="w-36" />
      {#if !all_day}
        <Field data-testid="calendar-create-start-time" bind:value={start_time} type="time" size="sm" mono class="w-24" />
      {/if}
      <span class="text-ink-3">–</span>
      <Field data-testid="calendar-create-end-date" bind:value={end_date} type="date" size="sm" mono class="w-36" />
      {#if !all_day}
        <Field data-testid="calendar-create-end-time" bind:value={end_time} type="time" size="sm" mono class="w-24" />
      {/if}
    </div>
    {#if attendees.length > 0 && remoteTargets.length > 0 && !all_day}
      <div class={line}>
        <span class={key}>{t('calendar.create.busy')}</span>
        <div data-testid="calendar-create-busy" class="relative h-3 min-w-0 flex-1 overflow-hidden rounded-full bg-paper-2" title={t('calendar.create.busyHint')}>
          <span class="absolute inset-y-0 bg-accent/15" style:left="{(working_hours[0] / 24) * 100}%" style:width="{((working_hours[1] - working_hours[0]) / 24) * 100}%"></span>
          {#each busy as span (span.start + span.end)}
            <span class="absolute inset-y-0 bg-error-500/60" style:left="{pct(span.start)}%" style:width="{Math.max(0.5, pct(span.end) - pct(span.start))}%"></span>
          {/each}
        </div>
        <Button testid="calendar-create-find-time" size="sm" icon="lucide:calendar-search" busy={searching} onclick={findTime}>{t('calendar.create.findTime')}</Button>
      </div>
      {#if noSlot}
        <p class="py-1 text-[12.5px] text-ink-3">{t('calendar.create.noSlot')}</p>
      {/if}
    {/if}
    <div class={line}>
      <span class={key}>{t('calendar.create.allDayKey')}</span>
      <Switch testid="calendar-create-all-day" bind:checked={all_day} label={t('calendar.allDay')} />
    </div>
    <div class={line}>
      <span class={key}>{t('calendar.create.repeat')}</span>
      <Select testid="calendar-create-repeat" size="sm" class="w-36" value={frequency} options={recurrenceOptions} onchange={(value) => (frequency = value as Recurrence)} />
      {#if frequency !== 'none'}
        <span class="text-[12px] text-ink-3">{t('calendar.create.until')}</span>
        <Field data-testid="calendar-create-until" bind:value={until} type="date" size="sm" mono class="w-36" />
      {/if}
    </div>
    <div class={line}>
      <span class={key}>{t('calendar.detail.where')}</span>
      <input data-testid="calendar-create-location" bind:value={location} type="text" placeholder={t('calendar.create.location')} class="flex-1 bg-transparent text-[14px] text-ink outline-none placeholder:text-ink-3" />
    </div>
    <div class={line}>
      <span class={key}>{t('calendar.detail.with')}</span>
      <div class="flex min-w-0 flex-1 flex-wrap items-center gap-x-2 gap-y-1">
        {#each attendees as email (email)}
          <button type="button" data-testid="calendar-create-attendee" data-email={email} class="inline-flex items-center gap-1 font-mono text-[12px] text-ink hover:text-error-600" onclick={() => removeAttendee(email)} aria-label={t('calendar.create.removeAttendee', { email })}>
            {email}<Icon icon="lucide:x" class="text-[12px] text-ink-3" />
          </button>
        {/each}
        <input data-testid="calendar-create-attendee-input" bind:value={attendee_input} type="email" placeholder={attendees.length === 0 ? t('calendar.create.email') : ''} onkeydown={handleAttendeeKeydown} onblur={addAttendee} class="min-w-[8rem] flex-1 bg-transparent text-[14px] text-ink outline-none placeholder:text-ink-3" />
      </div>
    </div>
    <textarea data-testid="calendar-create-notes" bind:value={notes} placeholder={t('calendar.create.notes')} rows="3" class="mt-2 w-full resize-none bg-transparent py-1 text-[14px] leading-6 text-ink outline-none placeholder:text-ink-3"></textarea>
    {#if conversation_id}
      <p class="flex items-center gap-1.5 text-[12.5px] text-ink-3"><Icon icon="lucide:link" class="text-[12px]" />{t('calendar.create.linkedConversation')}</p>
    {/if}
    <div class="mt-2 border-t border-line pt-3">
      <div class="mb-1.5 flex items-center gap-3">
        <span class={key}>{t('calendar.create.landsIn')}</span>
        <span class="text-[12.5px] text-ink-3">{targets.length > 1 ? t('calendar.create.linked', { count: targets.length }) : t('calendar.create.pick')}</span>
      </div>
      <div class="flex flex-col">
        {#each groups as group (group.provider_id)}
          <div class="flex items-center gap-2 pb-0.5 pt-1.5 text-[12px] text-ink-3">
            <ProviderIcon providers={[group.mark]} conversationType="email" />
            <span class="min-w-0 overflow-hidden text-ellipsis whitespace-nowrap">{group.name}</span>
          </div>
          {#each group.calendars as calendar (calendar.id)}
            {@const on = targets.includes(calendar.id)}
            <button type="button" role="checkbox" data-testid="calendar-create-target" data-id={calendar.id} aria-checked={on} class="flex h-8 items-center gap-2.5 rounded-[0.5rem] px-2 text-left text-[14px] text-ink hover:bg-paper-2" onclick={() => toggleTarget(calendar.id)}>
              <span class="flex size-4 shrink-0 items-center justify-center rounded-[0.25rem] {on ? 'bg-accent text-accent-ink' : 'hairline'}">
                {#if on}<Icon icon="lucide:check" class="text-[12px]" />{/if}
              </span>
              <span class="size-2 shrink-0 rounded-full" style:background={calendar.colour ?? 'var(--line-strong)'}></span>
              <span class="min-w-0 flex-1 overflow-hidden text-ellipsis whitespace-nowrap">{calendar.name}</span>
              {#if calendar.is_primary}<span class="font-mono text-[11px] text-ink-3">{t('calendar.create.primary')}</span>{/if}
            </button>
          {/each}
        {/each}
        <button type="button" role="checkbox" data-testid="calendar-create-target" data-id={LOCAL_TARGET} aria-checked={localOn} class="mt-1 flex h-8 items-center gap-2.5 rounded-[0.5rem] px-2 text-left text-[14px] text-ink hover:bg-paper-2" onclick={() => toggleTarget(LOCAL_TARGET)}>
          <span class="flex size-4 shrink-0 items-center justify-center rounded-[0.25rem] {localOn ? 'bg-accent text-accent-ink' : 'hairline'}">
            {#if localOn}<Icon icon="lucide:check" class="text-[12px]" />{/if}
          </span>
          <Icon icon="lucide:hard-drive" class="shrink-0 text-[13px] text-ink-3" />
          <span class="flex-1">{t('calendar.create.local')}</span>
        </button>
      </div>
      {#if kinds.length > 0}
        <div class="mt-2 flex items-center gap-3 border-t border-line pt-2">
          <span class={key}>{t('calendar.create.online')}</span>
          <Icon icon={kinds[0] === 'meet' && kinds.length === 1 ? 'logos:google-meet' : 'logos:microsoft-teams'} class="shrink-0 text-[14px] grayscale" />
          <span class="flex-1 text-[14px] text-ink">{meetingLabel(kinds)}</span>
          <Switch testid="calendar-create-online" bind:checked={online_meeting} label={meetingLabel(kinds)} />
        </div>
      {/if}
      {#if attendees.length > 0 && remoteTargets.length > 0}
        <p class="mt-2 text-[12.5px] leading-5 text-ink-3">{t(remoteTargets.length === 1 ? 'calendar.create.invitesOne' : 'calendar.create.invitesEach', { to: attendees.length === 1 ? attendees[0] : t('common.people', { count: attendees.length }) })}</p>
      {/if}
    </div>
  </div>
  {#snippet footer()}
    <span class="flex items-center gap-1.5 text-[12px] text-ink-3"><Kbd keys="esc" /> {t('calendar.create.close')}</span>
    <Button testid="calendar-create-cancel" class="ml-auto" onclick={onclose}>{t('common.cancel')}</Button>
    <Button testid="calendar-create-submit" variant="primary" keys="⌘↵" busy={saving} disabled={!title.trim() || targets.length === 0} onclick={handleSubmit}>{attendees.length > 0 && remoteTargets.length > 0 ? t('calendar.create.createInvite') : t('common.create')}</Button>
  {/snippet}
</Sheet>
