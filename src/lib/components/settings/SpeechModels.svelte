<script module lang="ts">
  export type SpeechModelsProps = Record<string, never>

  export type SpeechModelsResult = { changed: true }
</script>

<script lang="ts">
  import Icon from '@iconify/svelte'
  import { onMount } from 'svelte'
  import { Button, IconButton, Sheet } from '$lib/components/ui'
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

  const choices = $derived(voice.setup?.choices ?? [])

  onMount(() => {
    voice.load().catch((error) => (failure = String(error)))
  })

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
      {#each choices as choice (choice.name)}
        {@const progress = voice.progress[choice.name]}
        {@const percent = pullPercent(progress)}
        {@const downloading = !!progress && !progress.done}
        <li class="grid grid-cols-[minmax(0,1fr)_auto] items-center gap-x-3 rounded-[0.5rem] px-2 py-1.5 {choice.selected ? 'bg-accent-soft' : 'hover:bg-paper-3'}">
          <button type="button" aria-pressed={choice.selected} data-value={choice.name} disabled={busy || voice.settingUp} class="flex min-w-0 items-start gap-2 text-left" onclick={() => run(() => voice.choose(choice))}>
            <Icon icon={choice.selected ? 'lucide:circle-check' : 'lucide:circle'} class="mt-0.5 shrink-0 text-[14px] {choice.selected ? 'text-accent' : 'text-ink-3'}" />
            <span class="flex min-w-0 flex-col">
              <span class="flex items-baseline gap-2">
                <span class="truncate font-mono text-[12.5px] text-ink">{choice.name}</span>
                <span class="shrink-0 font-mono text-[11px] text-ink-3">{choice.size}</span>
                {#if choice.recommended}<span class="shrink-0 text-[11px] font-medium text-accent">{t('settings.voice.recommended')}</span>{/if}
              </span>
              <span class="text-[12px] leading-4 text-ink-3">{choice.good_for}</span>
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
          {:else if choice.selected && choice.present}
            <IconButton size="sm" icon="lucide:trash-2" tone="danger" label={t('settings.voice.delete')} testid="voice-model-delete" disabled={busy || voice.settingUp} onclick={() => run(() => voice.deleteSetup())} />
          {/if}
        </li>
      {/each}
    </ul>
    {#if failure}
      <p class="text-[13px] text-error-500">{failure}</p>
    {/if}
  </div>
  {#snippet footer()}
    <span class="mr-auto"></span>
    <Button onclick={onclose}>{t('common.close')}</Button>
  {/snippet}
</Sheet>
