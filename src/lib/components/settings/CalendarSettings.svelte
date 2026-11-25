<script lang="ts">
  import { api } from '$lib/tauri'
  import { Button, Field, Row, Section, Select, Switch } from '$lib/components/ui'
  import { formatDate, t } from '$lib/i18n.svelte'
  import { layoutSettings, putLayoutSetting } from '$lib/layoutSettings'
  import { calendarSetting, WEEK_STARTS } from '$lib/calendar'

  let exported = $state<string | null>(null)
  let exporting = $state(false)
  let failure = $state<string | null>(null)

  const weekStart = $derived(calendarSetting($layoutSettings, 'calendar.weekStart'))
  const hours = $derived(calendarSetting($layoutSettings, 'calendar.workingHours').split('-'))
  const hideWeekends = $derived(calendarSetting($layoutSettings, 'calendar.hideWeekends') === 'true')
  const secondZone = $derived(calendarSetting($layoutSettings, 'calendar.secondTimeZone'))
  const weekStartChoices = $derived(WEEK_STARTS.map((day, i) => ({ value: day, label: formatDate(new Date(2024, 0, 7 + i), { weekday: 'long' }) })))
  const zoneChoices = $derived([{ value: '', label: t('calendar.settings.noSecondZone') }, ...Intl.supportedValuesOf('timeZone').map((zone) => ({ value: zone, label: zone.replace(/_/g, ' '), group: zone.split('/')[0] }))])

  function putHours(from: string, to: string) {
    if (from && to) putLayoutSetting('calendar.workingHours', `${from}-${to}`).catch((error) => (failure = String(error)))
  }

  async function exportIcs() {
    exporting = true
    try {
      exported = await api.getCalendarExport()
      failure = null
    } catch (error) {
      failure = String(error)
    } finally {
      exporting = false
    }
  }
</script>

<div>
  <Section id="calendar.display" title={t('calendar.settings.display')} description={t('calendar.settings.displayDescription')}>
    <Row id="calendar.week-start" label={t('calendar.settings.weekStart')} hint={t('calendar.settings.weekStartHint')}>
      <Select size="sm" class="w-[clamp(10rem,40%,16rem)]" testid="calendar-setting-week-start" dialog={t('calendar.settings.weekStart')} value={weekStart} options={weekStartChoices} onchange={(value) => putLayoutSetting('calendar.weekStart', value).catch((error) => (failure = String(error)))} />
    </Row>
    <Row id="calendar.weekends" label={t('calendar.settings.hideWeekends')} hint={t('calendar.settings.hideWeekendsHint')}>
      <Switch testid="calendar-setting-weekends" checked={hideWeekends} label={t('calendar.settings.hideWeekends')} onchange={(on) => putLayoutSetting('calendar.hideWeekends', on ? 'true' : null).catch((error) => (failure = String(error)))} />
    </Row>
    <Row id="calendar.second-zone" label={t('calendar.settings.secondZone')} hint={t('calendar.settings.secondZoneHint')}>
      <Select size="sm" class="w-[clamp(12rem,40%,20rem)]" testid="calendar-setting-second-zone" dialog={t('calendar.settings.secondZone')} placeholder={t('calendar.settings.noSecondZone')} value={secondZone} options={zoneChoices} onchange={(value) => putLayoutSetting('calendar.secondTimeZone', value || null).catch((error) => (failure = String(error)))} />
    </Row>
  </Section>

  <Section id="calendar.hours" title={t('calendar.settings.workingHours')}>
    <Row id="calendar.working-hours" label={t('calendar.settings.workingHours')} hint={t('calendar.settings.workingHoursHint')}>
      <span class="flex items-center gap-2">
        <Field data-testid="calendar-setting-hours-from" type="time" size="sm" mono class="w-24" value={hours[0]} onchange={(e) => putHours((e.currentTarget as HTMLInputElement).value, hours[1])} />
        <span class="text-ink-3">–</span>
        <Field data-testid="calendar-setting-hours-to" type="time" size="sm" mono class="w-24" value={hours[1]} onchange={(e) => putHours(hours[0], (e.currentTarget as HTMLInputElement).value)} />
      </span>
    </Row>
  </Section>

  <Section title={t('calendar.page.export')}>
    <Row id="calendar.export" label={t('settings.calendar.export')} hint={t('settings.calendar.exportHint')}>
      <Button size="sm" icon="lucide:download" busy={exporting} onclick={exportIcs}>{t('calendar.page.export')}</Button>
    </Row>
    {#if failure}
      <p class="py-2 text-[13px] text-error-600">{failure}</p>
    {/if}
    {#if exported}
      <p class="truncate font-mono text-[12px] text-ink-2 selectable" title={exported}>{exported}</p>
    {/if}
  </Section>
</div>
