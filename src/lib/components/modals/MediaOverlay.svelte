<script lang="ts">
  import Icon from '@iconify/svelte'
  import { mediaPreview } from '$lib/modals'
  import { IconButton } from '$lib/components/ui'
  import { t } from '$lib/i18n.svelte'

  type Kind = 'image' | 'video' | 'audio' | 'pdf' | 'text' | 'file'

  const TEXT = ['txt', 'md', 'markdown', 'json', 'csv', 'tsv', 'log', 'xml', 'yaml', 'yml', 'toml', 'ini', 'html', 'css', 'js', 'ts', 'svelte', 'vue', 'rs', 'go', 'sh', 'sql', 'ics']
  const TEXT_LIMIT = 400_000

  const item = $derived($mediaPreview)
  const extension = $derived((item?.name.split('.').pop() ?? '').toLowerCase())
  const kind = $derived.by<Kind>(() => {
    if (!item) return 'file'
    const mime = item.mime.toLowerCase()
    if (mime.startsWith('image/') || (!mime && !item.name.includes('.'))) return 'image'
    if (mime.startsWith('video/')) return 'video'
    if (mime.startsWith('audio/')) return 'audio'
    if (mime === 'application/pdf' || extension === 'pdf') return 'pdf'
    if (mime.startsWith('text/') || mime === 'application/json' || TEXT.includes(extension)) return 'text'
    if (['png', 'jpg', 'jpeg', 'gif', 'webp', 'svg', 'avif', 'bmp'].includes(extension)) return 'image'
    if (['mp4', 'mov', 'webm', 'm4v'].includes(extension)) return 'video'
    if (['mp3', 'wav', 'm4a', 'ogg', 'flac', 'aac'].includes(extension)) return 'audio'
    return 'file'
  })

  let text = $state<string | null>(null)
  let failure = $state<string | null>(null)

  $effect(() => {
    text = null
    failure = null
    if (!item || kind !== 'text') return
    let live = true
    fetch(item.source)
      .then((response) => (response.ok ? response.text() : Promise.reject(new Error(String(response.status)))))
      .then((body) => {
        if (live) text = body.slice(0, TEXT_LIMIT)
      })
      .catch((error) => {
        if (live) failure = String(error)
      })
    return () => {
      live = false
    }
  })

  function close() {
    mediaPreview.set(null)
  }

  function save() {
    if (!item) return
    const link = document.createElement('a')
    link.href = item.source
    link.download = item.name || 'file'
    link.click()
  }

  function keydown(event: KeyboardEvent) {
    if (!item || event.key !== 'Escape') return
    event.preventDefault()
    event.stopPropagation()
    close()
  }
</script>

<svelte:window onkeydowncapture={keydown} />

{#if item}
  <div data-testid="media-overlay" data-kind={kind} data-no-drag role="dialog" aria-modal="true" aria-label={item.name || t('modals.image.title')} class="media-overlay frost-dark enter-fade fixed inset-0 z-[90] flex flex-col">
    <button type="button" class="absolute inset-0 cursor-default" aria-label={t('common.close')} tabindex="-1" onclick={close}></button>
    <header class="relative flex h-12 shrink-0 items-center gap-2 pl-[clamp(1rem,2%,1.5rem)] pr-[clamp(0.5rem,1.5%,1rem)]">
      <span class="min-w-0 flex-1 truncate text-[13.5px] font-medium text-ink">{item.name}</span>
      <IconButton icon="lucide:download" label={t('common.save')} testid="media-overlay-save" onclick={save} />
      <IconButton icon="lucide:x" label={t('common.close')} keys="esc" testid="media-overlay-close" onclick={close} />
    </header>
    <div class="pointer-events-none relative grid min-h-0 flex-1 place-items-center px-[clamp(1rem,4%,3rem)] pb-[clamp(1rem,4%,3rem)]">
      {#if kind === 'image'}
        <img src={item.source} alt={item.name || t('modals.image.enlarged')} class="pointer-events-auto max-h-full max-w-full rounded-[0.5rem] object-contain" />
      {:else if kind === 'video'}
        <video src={item.source} class="pointer-events-auto max-h-full max-w-full rounded-[0.5rem]" controls autoplay playsinline></video>
      {:else if kind === 'audio'}
        <div class="pointer-events-auto flex w-[min(100%,32rem)] flex-col items-center gap-4">
          <Icon icon="lucide:audio-lines" class="text-[40px] text-ink-3" />
          <audio src={item.source} class="w-full" controls autoplay></audio>
        </div>
      {:else if kind === 'pdf'}
        <iframe src={item.source} title={item.name} class="pointer-events-auto h-full w-full max-w-[70rem] rounded-[0.5rem] bg-white"></iframe>
      {:else if kind === 'text'}
        {#if failure}
          <p class="pointer-events-auto text-[13px] text-error-500">{failure}</p>
        {:else}
          <pre class="pointer-events-auto h-full w-full max-w-[70rem] overflow-auto rounded-[0.5rem] bg-[rgb(255_255_255/0.06)] p-5 font-mono text-[12.5px] leading-5 text-ink selectable">{text ?? ''}</pre>
        {/if}
      {:else}
        <div class="pointer-events-auto flex flex-col items-center gap-3 text-center">
          <Icon icon="lucide:file" class="text-[40px] text-ink-3" />
          <p class="max-w-[40ch] break-words text-[14px] text-ink">{item.name}</p>
          <IconButton icon="lucide:download" label={t('common.save')} onclick={save} />
        </div>
      {/if}
    </div>
  </div>
{/if}
