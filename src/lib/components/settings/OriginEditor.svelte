<script module lang="ts">
  import type { IntelligenceKind } from '$lib/tauri/types'

  export interface OriginEditorProps {
    connection_id: string | null
    kind: IntelligenceKind
  }

  export type OriginEditorResult = { saved: true }
</script>

<script lang="ts">
  import Icon from '@iconify/svelte'
  import { onMount } from 'svelte'
  import { api } from '$lib/tauri'
  import { SECRET_MARKER } from '$lib/tauri/types'
  import { configFields, emptyConfig, kindIcon, kindLabel } from '$lib/intelligence'
  import { Button, Field, Select, Sheet, Switch } from '$lib/components/ui'
  import { t } from '$lib/i18n.svelte'

  interface Props extends OriginEditorProps {
    onclose: () => void
    onresult: (result: OriginEditorResult) => void
  }

  let { connection_id = null, kind, onclose, onresult }: Props = $props()

  let name = $state('')
  let config = $state<Record<string, string>>({})
  let is_default = $state(false)
  let sealed = $state<Set<string>>(new Set())
  let loaded = $state(false)
  let saving = $state(false)
  let failure = $state<string | null>(null)

  const title = $derived(connection_id ? t('settings.origins.edit') : t('settings.origins.new', { kind: kindLabel(kind) }))

  onMount(async () => {
    try {
      const connections = await api.getIntelligenceConnections()
      const connection = connections.find((entry) => entry.id === connection_id) ?? null
      if (connection) {
        sealed = new Set(Object.entries(connection.config).filter(([, value]) => value === SECRET_MARKER).map(([key]) => key))
        name = connection.name
        config = { ...emptyConfig(connection.kind), ...Object.fromEntries(Object.entries(connection.config).map(([key, value]) => [key, value === SECRET_MARKER ? '' : value])) }
        is_default = connection.is_default
      } else {
        name = kindLabel(kind)
        config = emptyConfig(kind)
        is_default = connections.length === 0
      }
    } catch (error) {
      failure = String(error)
    } finally {
      loaded = true
    }
  })

  async function save() {
    if (!name.trim() || saving) return
    saving = true
    failure = null
    try {
      if (connection_id) {
        const kept = Object.fromEntries(Object.entries(config).map(([key, value]) => [key, !value && sealed.has(key) ? SECRET_MARKER : value]))
        await api.putIntelligenceConnection({ connection_id, name: name.trim(), config: kept, is_default })
      } else {
        await api.postIntelligenceConnection({ kind, name: name.trim(), config, is_default })
      }
      onresult({ saved: true })
    } catch (error) {
      failure = String(error)
    } finally {
      saving = false
    }
  }

  function keydown(e: KeyboardEvent) {
    if (e.key === 'Enter' && (e.metaKey || e.ctrlKey)) save()
  }
</script>

<Sheet label={title} {onclose}>
  {#if loaded}
    <form
      class="flex flex-col gap-4 px-5 py-4"
      onsubmit={(e) => {
        e.preventDefault()
        save()
      }}
      onkeydown={keydown}
    >
      <div class="flex items-center gap-2">
        <Icon icon={kindIcon(kind)} class="text-[16px] text-ink-3" />
        <h4 class="text-[15px] font-semibold tracking-tight text-ink">{title}</h4>
      </div>
      <label class="flex flex-col gap-1">
        <span class="text-[13px] font-medium text-ink-2">{t('common.name')}</span>
        <Field bind:value={name} />
      </label>
      {#each configFields(kind) as field (field.key)}
        <label class="flex flex-col gap-1">
          <span class="text-[13px] font-medium text-ink-2">{field.label}</span>
          {#if field.options}
            <Select bind:value={config[field.key]} options={field.options.map((o) => ({ value: o, label: o }))} />
          {:else}
            <Field mono type={field.secret ? 'password' : 'text'} placeholder={field.secret && sealed.has(field.key) ? t('settings.registrations.savedInKeychain') : (field.placeholder ?? '')} bind:value={config[field.key]} autocomplete="off" spellcheck="false" />
          {/if}
          <span class="text-[12px] text-ink-3">{field.help}</span>
        </label>
      {/each}
      <div class="flex items-center gap-3 text-[13px] text-ink">
        <Switch label={t('settings.origins.useDefault')} bind:checked={is_default} />
        {t('settings.origins.useDefault')}
      </div>
      {#if failure}
        <p class="text-[13px] text-error-500">{failure}</p>
      {/if}
    </form>
  {/if}
  {#snippet footer()}
    <span class="mr-auto"></span>
    <Button onclick={onclose}>{t('common.cancel')}</Button>
    <Button variant="primary" keys="⌘↵" busy={saving} disabled={!name.trim()} onclick={save}>{t('common.save')}</Button>
  {/snippet}
</Sheet>
