<script lang="ts">
  import Icon from '@iconify/svelte'
  import { openUrl } from '@tauri-apps/plugin-opener'
  import { api, connectionFailed, connectionReset, connectionStore, connectionWaiting, providersStore } from '$lib/tauri'
  import { SECRET_MARKER, type Provider, type ProviderSetup } from '$lib/tauri/types'
  import { Button, Field, IconButton, Row, Sheet } from '$lib/components/ui'
  import ConnectSlack from '../../../routes/setup/providers/slack/ConnectSlack.svelte'
  import ConnectImap from '../../../routes/setup/providers/imap/ConnectImap.svelte'
  import { providerLabel } from '$lib/providerIcons'
  import { t, type MessageKey } from '$lib/i18n.svelte'

  type Kind = 'microsoft' | 'google' | 'slack' | 'imap'
  type Step = 'pick' | 'register'

  interface Value {
    key: string
    label: MessageKey
    hint: MessageKey
    secret?: boolean
    placeholder?: string
    optional?: boolean
  }

  interface Props {
    onclose: () => void
  }

  let { onclose }: Props = $props()

  const VALUES: Record<Kind, Value[]> = {
    microsoft: [
      { key: 'microsoft.client_id', label: 'settings.registrations.clientId', hint: 'settings.connections.value.microsoftClientId' },
      { key: 'microsoft.tenant', label: 'settings.registrations.tenant', hint: 'settings.connections.value.microsoftTenant', placeholder: 'organizations', optional: true }
    ],
    google: [
      { key: 'google.client_id', label: 'settings.registrations.clientId', hint: 'settings.connections.value.googleClientId' },
      { key: 'google.client_secret', label: 'settings.registrations.clientSecret', hint: 'settings.connections.value.googleClientSecret', secret: true }
    ],
    slack: [
      { key: 'slack.client_id', label: 'settings.registrations.clientId', hint: 'settings.connections.value.slackClientId' },
      { key: 'slack.app_token', label: 'settings.registrations.slackAppToken', hint: 'settings.connections.value.slackAppToken', secret: true, placeholder: 'xapp-' }
    ],
    imap: []
  }

  const kinds = $derived<{ value: Kind; label: string; icon: string }[]>([
    { value: 'microsoft', label: 'Microsoft 365', icon: 'logos:microsoft-icon' },
    { value: 'google', label: 'Google', icon: 'logos:google-icon' },
    { value: 'slack', label: 'Slack', icon: 'logos:slack-icon' },
    { value: 'imap', label: t('setup.providers.imap.title'), icon: 'lucide:at-sign' }
  ])

  let step = $state<Step>('pick')
  let kind = $state<Kind | null>(null)
  let settings = $state<Record<string, string>>({})
  let setups = $state<ProviderSetup[]>([])
  let drafts = $state<Record<string, string>>({})
  let saving = $state(false)
  let failure = $state<string | null>(null)
  let removing = $state<Record<string, boolean>>({})

  const providers = $derived($providersStore.data ?? [])
  const name = $derived(kinds.find((k) => k.value === kind)?.label ?? '')
  const values = $derived(kind ? VALUES[kind] : [])
  const setup = $derived(setups.find((s) => s.provider_type === kind) ?? null)
  const stored = (key: string) => (settings[key] ?? '').trim() !== ''
  const filled = (value: Value) => stored(value.key) || (drafts[value.key] ?? '').trim() !== ''
  const required = $derived(values.filter((value) => !value.optional))
  const missing = $derived(required.some((value) => !stored(value.key)))
  const ready = $derived(required.every(filled))
  const waiting = $derived($connectionStore.phase === 'waiting')

  async function load() {
    try {
      const [known, values] = await Promise.all([api.getConnectionSetup().catch(() => [] as ProviderSetup[]), api.getAppSettings()])
      setups = known
      settings = values
      failure = null
    } catch (error) {
      failure = String(error)
    }
  }

  $effect(() => {
    load()
  })

  $effect(() => {
    if (kind && $connectionStore.phase === 'connected') kind = null
  })

  function pick(next: Kind) {
    kind = next
    drafts = {}
    if ($connectionStore.phase !== 'waiting') connectionReset()
    if (next !== 'imap' && missing) step = 'register'
    else signIn()
  }

  async function signIn() {
    if ((kind !== 'microsoft' && kind !== 'google') || $connectionStore.phase === 'waiting') return
    connectionWaiting(kind)
    try {
      await api.postProviderAuth(kind)
    } catch (error) {
      connectionFailed(String(error))
    }
  }

  async function disconnect(provider: Provider) {
    if (!confirm(t('settings.connections.disconnectConfirm', { name: provider.name, service: providerLabel(provider) }))) return
    removing[provider.id] = true
    try {
      await api.deleteProvider(provider.id)
      failure = null
    } catch (error) {
      failure = String(error)
    } finally {
      removing[provider.id] = false
    }
  }

  function cancel() {
    connectionReset()
    kind = null
  }

  function back() {
    step = 'pick'
    kind = null
  }

  async function save() {
    if (!ready || saving) return
    saving = true
    try {
      for (const value of values) {
        const draft = (drafts[value.key] ?? '').trim()
        if (draft) await api.putAppSetting(value.key, draft)
      }
      await load()
      failure = null
      step = 'pick'
      signIn()
    } catch (error) {
      failure = String(error)
    } finally {
      saving = false
    }
  }

  function finish() {
    connectionReset()
    onclose()
  }

  function onkeydown(e: KeyboardEvent) {
    if (e.key === 'Enter' && step === 'register' && (e.target as HTMLElement).tagName === 'INPUT') {
      e.preventDefault()
      save()
    }
  }
</script>

<Sheet testid="add-account" label={t('settings.connections.addAccount')} width="34rem" onclose={finish}>
  <div class="px-5 pb-3 pt-5" role="presentation" {onkeydown}>
    <div class="flex items-baseline gap-3">
      <h2 class="text-[15px] font-semibold tracking-tight text-ink">
        {#if step === 'pick'}{t('settings.connections.addAccount')}{:else}{t('settings.connections.registerTitle', { name })}{/if}
      </h2>
    </div>

    {#if failure}
      <p data-testid="add-account-failure" class="mt-2 border-b border-line pb-2 text-[13px] text-error-500">{failure}</p>
    {/if}

    {#if step === 'pick'}
      <p class="mt-2 max-w-[60ch] text-[13px] leading-5 text-ink-3">{t('settings.connections.addDescription')}</p>
      <div class="mt-3 flex flex-col gap-0.5" role="listbox" aria-label={t('settings.connections.pickProvider')}>
        {#each kinds as choice (choice.value)}
          {@const busy = waiting && $connectionStore.providerType === choice.value}
          {@const joined = providers.filter((p) => p.provider_type === choice.value)}
          {@const composing = kind === 'imap' && choice.value === 'imap'}
          {#if kind === choice.value && kind === 'slack'}
            <div data-testid="add-account-connect" data-value={choice.value} class="rounded-[0.5rem] bg-paper-2 px-3 shadow-[inset_0_0_0_1px_var(--line)]">
              <ConnectSlack />
            </div>
          {:else}
            <div class="rounded-[0.5rem] {busy || composing || joined.length ? 'bg-paper-2' : ''}">
            <div class="flex h-8 items-center">
              <button type="button" role="option" aria-selected={busy} data-testid="add-account-provider" data-value={choice.value} disabled={waiting} class="flex h-8 min-w-0 flex-1 items-center gap-2 rounded-[0.5rem] pl-2 text-left text-[14px] {busy ? 'text-ink' : 'text-ink-2 enabled:hover:bg-paper-3 enabled:hover:text-ink disabled:opacity-50'}" onclick={() => pick(choice.value)}>
                <Icon icon={choice.icon} class="shrink-0 text-[16px]" />
                <span class="min-w-0 flex-1 truncate">{choice.label}</span>
                {#if !busy && !composing}<span class="grid size-8 shrink-0 place-items-center"><Icon icon="lucide:plus" class="text-[14px] text-ink-3" /></span>{/if}
              </button>
              {#if busy}
                <Icon icon="lucide:loader-circle" class="mr-1 shrink-0 animate-spin text-[14px] text-accent" />
                <span class="grid size-8 shrink-0 place-items-center"><IconButton size="sm" icon="lucide:x" label={t('common.cancel')} testid="add-account-cancel" onclick={cancel} /></span>
              {/if}
              {#if composing}
                <span class="grid size-8 shrink-0 place-items-center"><IconButton size="sm" icon="lucide:x" label={t('common.cancel')} testid="add-account-cancel" onclick={cancel} /></span>
              {/if}
            </div>
            {#each joined as provider (provider.id)}
              <button type="button" data-testid="add-account-connected" data-provider={provider.id} data-connected={provider.is_connected} title={t('common.disconnect')} disabled={removing[provider.id]} class="group flex h-8 w-full items-center gap-1.5 rounded-[0.5rem] pl-8 text-left text-[12.5px] text-ink-3 hover:bg-paper-3 hover:text-ink disabled:opacity-50" onclick={() => disconnect(provider)}>
                <Icon icon={provider.is_connected ? 'lucide:circle-check' : 'lucide:circle-alert'} class="shrink-0 text-[14px] {provider.is_connected ? 'text-success-500' : 'text-error-500'}" />
                <span class="min-w-0 flex-1 truncate">{provider.is_connected ? t('settings.connections.doneTitle') : t('settings.connections.disconnected')} · {provider.account?.email ?? provider.name}</span>
                <span class="grid size-8 shrink-0 place-items-center"><Icon icon="lucide:unplug" class="text-[14px] text-ink-3 group-hover:text-error-500" /></span>
              </button>
            {/each}
            {#if composing}
              <div data-testid="add-account-connect" data-value="imap" class="px-3 pt-1">
                <ConnectImap bind:open={() => true, (next) => { if (!next) kind = null }} />
              </div>
            {/if}
            {#if busy}
              <p data-testid="add-account-waiting" class="pb-1 pl-8 pr-2 text-[12.5px] leading-5 text-ink-3">{t('settings.connections.waitingHint')}</p>
            {:else if kind === choice.value && $connectionStore.phase === 'failed'}
              <p class="flex items-center gap-2 pb-1 pl-8 pr-2 text-[12.5px] leading-5 text-error-500"><span class="min-w-0 flex-1 break-words">{$connectionStore.message}</span><Button size="sm" onclick={connectionReset}>{t('common.dismiss')}</Button></p>
            {/if}
            </div>
          {/if}
        {/each}
      </div>
      {#if (kind === 'slack' || kind === 'imap') && $connectionStore.phase === 'failed'}
        <p class="mt-3 flex items-center gap-2 text-[13px] text-error-500"><span class="min-w-0 flex-1 break-words">{$connectionStore.message}</span><Button size="sm" onclick={connectionReset}>{t('common.dismiss')}</Button></p>
      {/if}
    {:else}
      <p class="mt-2 max-w-[60ch] text-[13px] leading-5 text-ink-3">{t('settings.connections.registerHint', { name })}</p>
      {#if setup}
        <Row label={t('settings.registrations.redirect')} hint={t('settings.registrations.redirectHint')}>
          <span class="font-mono text-[12px] text-ink-2 selectable">{setup.redirect_uri}</span>
          <IconButton size="sm" icon="lucide:external-link" label={t('settings.registrations.openConsole', { name })} onclick={() => openUrl(setup.console_url)} />
        </Row>
      {/if}
      {#each values as value (value.key)}
        <Row label={t(value.label)} hint={t(value.hint)} for={value.key}>
          {#if stored(value.key) && !value.secret}
            <span class="font-mono text-[12px] text-ink-2">{settings[value.key]}</span>
          {:else}
            <Field id={value.key} data-testid="add-account-field-{value.key}" mono type={value.secret ? 'password' : 'text'} class="w-[clamp(12rem,45%,20rem)]" bind:value={() => drafts[value.key] ?? '', (next) => (drafts[value.key] = next)} placeholder={value.secret && settings[value.key] === SECRET_MARKER ? t('settings.registrations.savedInKeychain') : (value.placeholder ?? '')} autocomplete="off" spellcheck="false" />
          {/if}
        </Row>
      {/each}
    {/if}
  </div>
  {#snippet footer()}
    {#if step === 'register'}
      <Button testid="add-account-back" onclick={back}>{t('common.back')}</Button>
    {:else}
      <Button testid="add-account-skip" onclick={finish}>{t('common.cancel')}</Button>
    {/if}
    <span class="ml-auto"></span>
    {#if step === 'pick'}
      <Button testid="add-account-finish" variant="primary" disabled={!providers.some((p) => p.is_connected)} onclick={finish}>{t('common.complete')}</Button>
    {:else}
      <Button testid="add-account-next" variant="primary" keys="↵" disabled={!ready} busy={saving} onclick={save}>{t('common.next')}</Button>
    {/if}
  {/snippet}
</Sheet>
