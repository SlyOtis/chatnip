<script lang="ts">
  import { onMount } from 'svelte'
  import Sheet from './Sheet.svelte'
  import Field from './Field.svelte'
  import Button from './Button.svelte'
  import IconPicker from './IconPicker.svelte'
  import ColourSwatch from './ColourSwatch.svelte'
  import TagMark from './TagMark.svelte'
  import { api } from '$lib/tauri'
  import { TAG_COLOURS, loadTags, tagRecordsStore } from '$lib/tauri/tags'
  import type { Tag, TagKind } from '$lib/tauri/types'
  import { t } from '$lib/i18n.svelte'

  interface Props {
    tag_id?: string | null
    kind?: TagKind
    name?: string
    onclose: () => void
    onresult?: (result: { tag: Tag }) => void
  }

  let { tag_id = null, kind = 'tag', name: initialName = '', onclose, onresult }: Props = $props()

  const tag = $derived(tag_id ? ($tagRecordsStore.find((entry) => entry.id === tag_id) ?? null) : null)
  let name = $state(initialName)
  let icon = $state<string | null>(null)
  let color = $state(TAG_COLOURS[0])
  let seeded = $state(false)
  let picking = $state(false)
  let saving = $state(false)
  let failure = $state<string | null>(null)

  $effect(() => {
    if (!tag || seeded) return
    seeded = true
    name = tag.name
    icon = tag.icon ?? null
    color = tag.color
  })

  onMount(() => {
    if (tag_id && !$tagRecordsStore.length) loadTags().catch((error) => (failure = String(error)))
  })

  async function save() {
    const trimmed = name.trim()
    if (!trimmed || saving) return
    saving = true
    try {
      const base = tag ?? (await api.postTag({ name: trimmed, color, kind }))
      const saved = await api.putTag({ tag_id: base.id, name: trimmed, color, icon: icon ?? '' })
      await loadTags()
      onresult?.({ tag: saved })
    } catch (error) {
      failure = String(error)
    } finally {
      saving = false
    }
  }
</script>

{#snippet mark()}
  <TagMark tag={{ name, color, icon }} size="md" />
{/snippet}

<Sheet label={tag_id ? t('app.tagEditor.edit') : t('app.tagEditor.new')} width="26rem" {onclose}>
  <form
    class="flex flex-col gap-3 p-4"
    onsubmit={(e) => {
      e.preventDefault()
      save()
    }}
  >
    <div class="flex items-center gap-2">
      <Field bind:value={name} glyph={mark} onicon={() => (picking = true)} placeholder={t('app.tagEditor.name')} aria-label={t('common.name')} autocomplete="off" />
      <ColourSwatch value={color} onpick={(next) => next && (color = next)} />
    </div>
    {#if failure}
      <p class="text-[13px] text-error-600">{failure}</p>
    {/if}
    <div class="flex justify-end gap-2">
      <Button size="sm" onclick={onclose}>{t('common.cancel')}</Button>
      <Button size="sm" variant="primary" type="submit" keys="↵" disabled={!name.trim()} busy={saving}>{tag_id ? t('common.save') : t('common.create')}</Button>
    </div>
  </form>
</Sheet>

{#if picking}
  <IconPicker value={icon} fallback="lucide:circle-small" resetLabel={t('app.tagEditor.useDot')} onpick={(next) => (icon = next)} onclose={() => (picking = false)} />
{/if}
