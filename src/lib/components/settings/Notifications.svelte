<script lang="ts">
  import { onMount } from 'svelte'
  import { api } from '$lib/tauri'
  import { Row, Section, Switch } from '$lib/components/ui'
  import { t, type MessageKey } from '$lib/i18n.svelte'

  const KINDS = ['messages', 'mentions', 'mail', 'calendar', 'reminders', 'sends', 'sync'] as const

  interface Props {
    part: 'notifications' | 'tray'
  }

  let { part }: Props = $props()

  let settings = $state<Record<string, string>>({})
  let failure = $state<string | null>(null)

  const enabled = $derived((settings['notifications.enabled'] ?? 'true') === 'true')
  const tray = $derived((settings['tray.enabled'] ?? 'true') === 'true')

  function on(key: string): boolean {
    return (settings[key] ?? 'true') === 'true'
  }

  onMount(load)

  async function load() {
    try {
      settings = await api.getAppSettings()
      failure = null
    } catch (error) {
      failure = String(error)
    }
  }

  async function put(key: string, value: boolean) {
    try {
      settings = await api.putAppSetting(key, value ? 'true' : 'false')
      failure = null
    } catch (error) {
      failure = String(error)
    }
  }
</script>

<div>
  {#if part === 'notifications'}
  <Section id="notifications.alerts" title={t('settings.notifications.title')} description={t('settings.notifications.description')}>
    {#if failure}
      <p class="mb-2 text-[13px] text-error-500">{failure}</p>
    {/if}
    <Row id="notifications.enabled" label={t('settings.notifications.enabled')} hint={t('settings.notifications.enabledHint')}>
      <Switch testid="notifications-setting-enabled" checked={enabled} label={t('settings.notifications.enabled')} onchange={(value) => put('notifications.enabled', value)} />
    </Row>
    {#each KINDS as kind (kind)}
      <Row id="notifications.{kind}" label={t(`settings.notifications.${kind}` as MessageKey)} hint={t(`settings.notifications.${kind}Hint` as MessageKey)}>
        <Switch testid="notifications-setting-{kind}" checked={on(`notifications.${kind}`)} disabled={!enabled} label={t(`settings.notifications.${kind}` as MessageKey)} onchange={(value) => put(`notifications.${kind}`, value)} />
      </Row>
    {/each}
  </Section>
  {:else}
  <Section title={t('settings.tray.title')} description={t('settings.tray.description')}>
    {#if failure}
      <p class="mb-2 text-[13px] text-error-500">{failure}</p>
    {/if}
    <Row id="general.tray" label={t('settings.tray.enabled')} hint={t('settings.tray.enabledHint')}>
      <Switch testid="tray-setting-enabled" checked={tray} label={t('settings.tray.enabled')} onchange={(value) => put('tray.enabled', value)} />
    </Row>
    <Row id="general.close-to-tray" label={t('settings.tray.closeToTray')} hint={t('settings.tray.closeToTrayHint')}>
      <Switch testid="tray-setting-close" checked={on('tray.close_to_tray')} disabled={!tray} label={t('settings.tray.closeToTray')} onchange={(value) => put('tray.close_to_tray', value)} />
    </Row>
  </Section>
  {/if}
</div>
