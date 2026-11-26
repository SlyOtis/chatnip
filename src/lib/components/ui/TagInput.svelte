<script lang="ts">
  import TagMark from './TagMark.svelte'
  import type { TagEditorResult } from './TagEditor.svelte'
  import { api, loadTags, tagsStore, groupsStore, TAG_COLOURS } from '$lib/tauri'
  import type { Tag } from '$lib/tauri/types'
  import { openDialog } from '$lib/dialog'
  import { t } from '$lib/i18n.svelte'

  let draft = $state('')
  let failure = $state<string | null>(null)
  let dragging = $state<number | null>(null)
  let dropAt = $state<number | null>(null)

  async function create() {
    const name = draft.trim()
    if (!name) return
    try {
      await api.postTag({ name, kind: 'tag', position: $tagsStore.length, color: TAG_COLOURS[0] })
      await loadTags()
      draft = ''
      failure = null
    } catch (error) {
      failure = String(error)
    }
  }

  function keydown(e: KeyboardEvent) {
    if (e.key !== 'Enter') return
    e.preventDefault()
    create()
  }

  async function reorder(from: number, to: number) {
    if (from === to) return
    const order = [...$tagsStore]
    const [item] = order.splice(from, 1)
    order.splice(to, 0, item)
    try {
      await Promise.all(order.map((tag, position) => api.putTag({ tag_id: tag.id, position })))
      await loadTags()
      failure = null
    } catch (error) {
      failure = String(error)
    }
  }

  async function edit(tag: Tag) {
    const result = await openDialog<TagEditorResult>('tag-editor', { tag_id: tag.id }, { width: 416, height: 227, label: t('app.tagEditor.edit') })
    if (result) await loadTags()
  }
</script>

<div data-testid="tag-input">
  <div class="flex min-w-0 flex-wrap items-center gap-1.5 rounded-[0.625rem] bg-paper-2 px-3 py-2 hairline focus-within:ring-2 focus-within:ring-accent">
    {#each $tagsStore as tag, index (tag.id)}
      <span
        class="flex h-6 items-center gap-1.5 rounded-full bg-paper-3 px-2 text-[12.5px] {dropAt === index && dragging !== index ? 'shadow-[inset_2px_0_0_var(--accent)]' : ''}"
        data-testid="tag-input-chip"
        data-id={tag.id}
        draggable="true"
        ondragstart={(e) => {
          dragging = index
          e.dataTransfer?.setData('text/plain', tag.id)
        }}
        ondragover={(e) => {
          e.preventDefault()
          dropAt = index
        }}
        ondragleave={() => (dropAt = null)}
        ondrop={(e) => {
          e.preventDefault()
          if (dragging !== null) reorder(dragging, index)
          dragging = null
          dropAt = null
        }}
        ondragend={() => {
          dragging = null
          dropAt = null
        }}
      >
        <button type="button" class="flex min-w-0 items-center" onclick={() => edit(tag)}>
          <TagMark {tag} size="xs" label />
        </button>
        {#if $groupsStore.filter((g) => g.tag_id === tag.id).length > 0}
          <span class="shrink-0 font-mono text-[11px] text-ink-3">{t('settings.sorting.group')}</span>
        {/if}
      </span>
    {/each}
    <input
      class="h-6 min-w-24 flex-1 bg-transparent text-[13px] text-ink outline-none placeholder:text-ink-3"
      data-testid="tag-input-field"
      placeholder={t('settings.sorting.newTag')}
      aria-label={t('settings.sorting.newTag')}
      autocomplete="off"
      bind:value={draft}
      onkeydown={keydown}
    />
  </div>
  {#if failure}
    <p class="mt-1.5 text-[13px] text-error-500">{failure}</p>
  {/if}
</div>
