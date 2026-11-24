<script module lang="ts">
  import type { ContentItem } from '$lib/tauri/types'

  export interface ContentImportResult {
    item: ContentItem
  }
</script>

<script lang="ts">
  import { api } from '$lib/tauri'
  import { Button, Field, Sheet } from '$lib/components/ui'
  import { t } from '$lib/i18n.svelte'

  interface Props {
    onclose: () => void
    onresult: (result: ContentImportResult) => void
  }

  let { onclose, onresult }: Props = $props()

  let url = $state('')
  let busy = $state(false)
  let failure = $state<string | null>(null)

  const valid = $derived(/^https?:\/\//i.test(url.trim()))

  async function save() {
    if (!valid || busy) return
    busy = true
    failure = null
    try {
      onresult({ item: await api.postContentFromUrl(url.trim()) })
    } catch (error) {
      failure = String(error)
    } finally {
      busy = false
    }
  }
</script>

<Sheet testid="content-import" label={t('content.importUrl')} width="28rem" {onclose}>
  <form class="flex flex-col gap-3 p-4" onsubmit={(e) => { e.preventDefault(); save() }}>
    <p class="text-[14px] font-medium text-ink">{t('content.importTitle')}</p>
    <Field data-testid="content-import-field" bind:value={url} placeholder={t('content.importPlaceholder')} aria-label={t('content.importLabel')} autofocus />
    {#if failure}
      <p class="selectable text-[13px] text-error-600">{failure}</p>
    {/if}
    <div class="flex justify-end gap-2">
      <Button size="sm" onclick={onclose}>{t('common.cancel')}</Button>
      <Button testid="content-import-submit" size="sm" variant="primary" type="submit" icon="lucide:download" {busy} disabled={!valid}>{t('content.import')}</Button>
    </div>
  </form>
</Sheet>
