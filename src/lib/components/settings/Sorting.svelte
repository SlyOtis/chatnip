<script lang="ts">
  import Icon from '@iconify/svelte'
  import { api } from '$lib/tauri'
  import { Button, Row, Section, Switch, TagInput } from '$lib/components/ui'
  import { onMount } from 'svelte'
  import Groups from './Groups.svelte'
  import { t } from '$lib/i18n.svelte'

  interface Props {
    part: 'organise' | 'actions'
  }

  let { part }: Props = $props()

  let failure = $state<string | null>(null)
  let sorting = $state(false)
  let sorted = $state<number | null>(null)
  let actionsOn = $state(true)

  onMount(() => {
    if (part === 'actions') api.getAppSettings().then((all) => (actionsOn = all['actions.enabled'] !== 'false')).catch((error) => (failure = String(error)))
  })

  async function putActions(on: boolean) {
    actionsOn = on
    try {
      await api.putAppSetting('actions.enabled', on ? 'true' : 'false')
      failure = null
    } catch (error) {
      actionsOn = !on
      failure = String(error)
    }
  }

  async function resort(withAssistant: boolean) {
    sorting = true
    sorted = null
    try {
      sorted = (await api.postActionBackfill(withAssistant ? null : 'sort_splits', 200)).runs
      failure = null
    } catch (error) {
      failure = String(error)
    } finally {
      sorting = false
    }
  }
</script>

<div>
  {#if failure}
    <div class="flex items-center gap-3 border-b border-line py-3 text-[13px] text-ink">
      <Icon icon="lucide:circle-alert" class="text-[15px] text-error-500" />
      <p class="flex-1">{failure}</p>
      <Button size="sm" onclick={() => (failure = null)}>{t('common.dismiss')}</Button>
    </div>
  {/if}

  {#if part === 'organise'}
  <Section id="organise.tags" title={t('settings.inbox.tags')} description={t('settings.sorting.tagsDescription')}>
    <TagInput />
  </Section>

  <Groups />
  {:else}
  <Section id="actions.run" title={t('settings.actions.running')}>
    <Row id="actions.enabled" label={t('settings.actions.enabled')} hint={t('settings.actions.enabledHint')}>
      <Switch label={t('settings.actions.enabled')} checked={actionsOn} onchange={putActions} />
    </Row>
    <div class="flex flex-wrap items-center gap-2 pt-3">
      <Button busy={sorting} onclick={() => resort(true)}>{t('settings.sorting.runAll')}</Button>
      <Button disabled={sorting} onclick={() => resort(false)}>{t('settings.sorting.runSplits')}</Button>
      {#if sorted !== null && !sorting}
        <span class="font-mono text-[12px] text-ink-2">{t('settings.sorting.runs', { count: sorted })}</span>
      {/if}
    </div>
  </Section>
  {/if}
</div>
