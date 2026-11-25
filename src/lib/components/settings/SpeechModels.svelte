<script module lang="ts">
  export type SpeechModelsProps = Record<string, never>

  export type SpeechModelsResult = { changed: true }
</script>

<script lang="ts">
  import Icon from '@iconify/svelte'
  import { onMount } from 'svelte'
  import { Button, Field, IconButton, Sheet } from '$lib/components/ui'
  import { pullPercent } from '$lib/intelligence'
  import { voice } from '$lib/voice.svelte'
  import { t } from '$lib/i18n.svelte'

  interface Props {
    onclose: () => void
    onresult: (result: SpeechModelsResult) => void
  }

  let { onclose }: Props = $props()

  let busy = $state(false)
  let failure = $state<string | null>(null)
  let adding = $state(false)
  let linkName = $state('')
  let linkUrl = $state('')
  let linkError = $state<string | null>(null)

  const choices = $derived(voice.setup?.choices ?? [])

  onMount(() => {
    voice.load().catch((error) => (failure = String(error)))
  })

  function cancelLink() {
    adding = false
    linkName = ''
    linkUrl = ''
    linkError = null
  }

  async function addLink() {
    busy = true
    try {
      await voice.postLink(linkName.trim(), linkUrl.trim())
      cancelLink()
    } catch (error) {
      linkError = String(error)
    } finally {
      busy = false
    }
  }

  async function run(action: () => Promise<unknown>) {
    busy = true
    try {
      await action()
      failure = null
    } catch (error) {
      failure = String(error)
    } finally {
      busy = false
    }
  }
</script>

<Sheet label={t('settings.voice.models')} {onclose}>
  <div class="flex flex-col gap-3 px-5 py-4">
    <div class="flex flex-col gap-1">
      <h4 class="text-[15px] font-semibold tracking-tight text-ink">{t('settings.voice.models')}</h4>
      <p class="text-[12.5px] text-ink-3">{t('settings.voice.chooseHint')}</p>
    </div>
    <ul data-testid="speech-models" class="flex flex-col gap-0.5">
      {#each choices as choice (choice.url)}
        {@const progress = voice.progress[choice.file]}
        {@const percent = pullPercent(progress)}
        {@const downloading = !!progress && !progress.done}
        <li class="grid grid-cols-[minmax(0,1fr)_auto] items-center gap-x-3 rounded-[0.5rem] px-2 py-1.5 {choice.selected ? 'bg-accent-soft' : 'hover:bg-paper-3'}">
          <button type="button" aria-pressed={choice.selected} data-value={choice.name} disabled={busy || voice.settingUp} class="flex min-w-0 items-start gap-2 text-left" onclick={() => run(() => voice.choose(choice))}>
            <Icon icon={choice.selected ? 'lucide:circle-check' : 'lucide:circle'} class="mt-0.5 shrink-0 text-[14px] {choice.selected ? 'text-accent' : 'text-ink-3'}" />
            <span class="flex min-w-0 flex-col">
              <span class="flex items-baseline gap-2">
                <span class="truncate font-mono text-[12.5px] text-ink">{choice.name}</span>
                {#if choice.size}<span class="shrink-0 font-mono text-[11px] text-ink-3">{choice.size}</span>{/if}
                {#if choice.recommended}<span class="shrink-0 text-[11px] font-medium text-accent">{t('settings.voice.recommended')}</span>{/if}
              </span>
              {#if choice.good_for}<span class="text-[12px] leading-4 text-ink-3">{choice.good_for}</span>{/if}
              <span class="text-[12px] leading-4 {choice.present ? 'text-ink-2' : 'text-ink-3'}">{choice.present ? t('settings.voice.downloaded') : t('settings.voice.notDownloaded')}</span>
              {#if downloading}
                <span class="mt-1 flex items-center gap-2">
                  <span class="h-1 w-[min(12rem,40vw)] overflow-hidden rounded-full bg-paper-3"><span class="block h-full bg-accent" style:width="{percent ?? 0}%"></span></span>
                  <span class="font-mono text-[10.5px] text-ink-3">{percent != null ? `${percent}%` : ''}</span>
                </span>
              {/if}
            </span>
          </button>
          {#if downloading}
            <IconButton size="sm" icon="lucide:x" label={t('settings.voice.cancel')} testid="voice-model-cancel" disabled={busy} onclick={() => run(() => voice.deleteSetup())} />
          {:else}
            <span class="flex items-center gap-0.5">
              {#if choice.selected && choice.present}
                <IconButton size="sm" icon="lucide:trash-2" tone="danger" label={t('settings.voice.delete')} testid="voice-model-delete" disabled={busy || voice.settingUp} onclick={() => run(() => voice.deleteSetup())} />
              {/if}
              <IconButton size="sm" icon="lucide:unlink" label={t('settings.voice.removeLink')} testid="voice-link-remove" disabled={busy || voice.settingUp} onclick={() => run(() => voice.deleteLink(choice.url))} />
            </span>
          {/if}
        </li>
      {/each}
    </ul>
    {#if adding}
      <form data-testid="voice-link-form" class="flex flex-col gap-2 rounded-[0.75rem] bg-paper-2 p-3" onsubmit={(e) => { e.preventDefault(); addLink() }}>
        <Field data-testid="voice-link-name" placeholder={t('common.name')} aria-label={t('common.name')} autocomplete="off" bind:value={linkName} />
        <Field data-testid="voice-link-url" mono placeholder={t('settings.voice.linkPlaceholder')} aria-label={t('settings.voice.link')} autocomplete="off" spellcheck="false" bind:value={linkUrl} />
        {#if linkError}
          <p data-testid="voice-link-error" class="text-[12px] text-error-500">{linkError}</p>
        {/if}
        <div class="flex items-center justify-between">
          <Button testid="voice-link-cancel" disabled={busy} onclick={cancelLink}>{t('common.cancel')}</Button>
          <Button variant="primary" type="submit" testid="voice-link-add" disabled={!linkName.trim() || !linkUrl.trim()} {busy}>{t('common.add')}</Button>
        </div>
      </form>
    {/if}
    {#if failure}
      <p class="text-[13px] text-error-500">{failure}</p>
    {/if}
  </div>
  {#snippet footer()}
    {#if !adding}
      <Button icon="lucide:plus" testid="voice-link-new" onclick={() => (adding = true)}>{t('settings.voice.addLink')}</Button>
    {/if}
    <span class="mr-auto"></span>
    <Button onclick={onclose}>{t('common.close')}</Button>
  {/snippet}
</Sheet>
