<script module lang="ts">
  export interface ExpectationEditorProps {
    case_id: string
  }

  export type ExpectationEditorResult = { created: true }
</script>

<script lang="ts">
  import { api } from '$lib/tauri'
  import { endOfDay } from '$lib/tauri/cases'
  import type { ExpectationKind } from '$lib/tauri/types'
  import { Button, Field, Segmented, Sheet } from '$lib/components/ui'
  import { t } from '$lib/i18n.svelte'

  interface Props extends ExpectationEditorProps {
    onclose: () => void
    onresult: (result: ExpectationEditorResult) => void
  }

  let { case_id, onclose, onresult }: Props = $props()

  let title = $state('')
  let kind = $state<ExpectationKind>('file')
  let from = $state('')
  let subject = $state('')
  let filename = $state('')
  let due = $state('')
  let busy = $state(false)
  let failure = $state<string | null>(null)

  const kinds = $derived<{ value: ExpectationKind; label: string }[]>([
    { value: 'file', label: t('cases.expect.kindFile') },
    { value: 'message', label: t('cases.expect.kindMessage') },
    { value: 'reply', label: t('cases.expect.kindReply') }
  ])

  const blank = (value: string) => (value.trim() ? value.trim() : null)

  async function save() {
    if (!title.trim()) {
      failure = t('cases.expect.needTitle')
      return
    }
    busy = true
    failure = null
    try {
      await api.postExpectation({
        case_id,
        title: title.trim(),
        kind,
        from_match: blank(from),
        subject_match: blank(subject),
        filename_match: kind === 'file' ? blank(filename) : null,
        due_at: endOfDay(due)
      })
      onresult({ created: true })
    } catch (error) {
      failure = String(error)
    } finally {
      busy = false
    }
  }
</script>

<Sheet label={t('cases.expect.sheet')} width="30rem" {onclose}>
  <form
    class="flex flex-col gap-3 p-4"
    onsubmit={(e) => {
      e.preventDefault()
      save()
    }}
  >
    <p class="text-[15px] font-semibold tracking-tight text-ink">{t('cases.expect.title')}</p>
    <Segmented bind:value={kind} options={kinds} size="sm" label={t('cases.expect.what')} />
    <label class="flex flex-col gap-1">
      <span class="text-[13px] text-ink-2">{t('cases.expect.fieldTitle')}</span>
      <Field bind:value={title} placeholder={t('cases.expect.titlePlaceholder')} autofocus />
    </label>
    <label class="flex flex-col gap-1">
      <span class="text-[13px] text-ink-2">{t('cases.expect.from')}</span>
      <Field bind:value={from} placeholder={t('cases.expect.fromPlaceholder')} />
    </label>
    <label class="flex flex-col gap-1">
      <span class="text-[13px] text-ink-2">{t('cases.expect.subject')}</span>
      <Field bind:value={subject} placeholder={t('cases.expect.subjectPlaceholder')} />
    </label>
    {#if kind === 'file'}
      <label class="flex flex-col gap-1">
        <span class="text-[13px] text-ink-2">{t('cases.expect.filename')}</span>
        <Field bind:value={filename} mono placeholder={t('cases.expect.filenamePlaceholder')} />
      </label>
    {/if}
    <label class="flex flex-col gap-1">
      <span class="text-[13px] text-ink-2">{t('cases.expect.due')}</span>
      <Field bind:value={due} type="date" size="sm" mono class="w-40" />
    </label>
    {#if failure}
      <p class="selectable text-[13px] text-error-600">{failure}</p>
    {/if}
    <button type="submit" class="hidden" aria-hidden="true" tabindex="-1"></button>
  </form>
  {#snippet footer()}
    <span class="flex-1 text-[12.5px] text-ink-3">{t('cases.expect.footer')}</span>
    <Button size="sm" onclick={onclose}>{t('common.cancel')}</Button>
    <Button variant="primary" size="sm" {busy} onclick={save}>{t('cases.expect.save')}</Button>
  {/snippet}
</Sheet>
