<script lang="ts">
  import type { Snippet } from 'svelte'
  import type { HTMLInputAttributes } from 'svelte/elements'
  import Icon from '@iconify/svelte'
  import { showTooltip } from '$lib/tooltip'
  import { t } from '$lib/i18n.svelte'
  import { profileStore } from '$lib/tauri/profile'

  interface Props extends Omit<HTMLInputAttributes, 'size' | 'value' | 'class'> {
    value?: string
    mono?: boolean
    size?: 'sm' | 'md'
    class?: string
    icon?: string
    onicon?: () => void
    glyph?: Snippet
    inline?: boolean
  }

  let { value = $bindable(''), mono = false, size = 'md', class: className = '', icon, onicon, glyph, inline = false, ...rest }: Props = $props()

  const sizes = { sm: 'h-7 px-2', md: 'h-8 px-2.5' }
  const type = { sm: 'text-[13px]', md: 'text-[14px]' }
  const monoType = { sm: 'text-[11.5px]', md: 'text-[12.5px]' }
  const tiles = { sm: 'size-7 text-[14px]', md: 'size-8 text-[15px]' }

  const twelve = $derived($profileStore?.data?.settings?.time_format === '12h')
  const isTime = $derived(rest.type === 'time')
  const classes = $derived(`w-full min-w-0 rounded-none border-0 bg-transparent text-ink outline-none placeholder:text-ink-3 ${inline ? 'rounded-[0.375rem] hover:bg-paper-2 focus:bg-paper-2' : 'border-b border-line focus:border-ink-3'} ${sizes[size]} ${mono ? `font-mono tabular-nums ${monoType[size]}` : type[size]} ${className}`)

  function formatTime(hhmm: string, is12: boolean) {
    const m = /^(\d{2}):(\d{2})$/.exec(hhmm)
    if (!m) return ''
    if (!is12) return hhmm
    const h = Number(m[1])
    return `${h % 12 || 12}:${m[2]} ${h < 12 ? 'AM' : 'PM'}`
  }

  function parseTime(text: string, is12: boolean, current: string) {
    const m = /^(\d{1,2})(?:[:.]?(\d{2}))?\s*(am|pm)?$/i.exec(text)
    if (!m || (m[3] && !is12)) return null
    let h = Number(m[1])
    const min = Number(m[2] ?? 0)
    if (min > 59 || h > 23) return null
    if (is12 && m[3]) {
      if (h < 1 || h > 12) return null
      h = (h % 12) + (m[3].toLowerCase() === 'pm' ? 12 : 0)
    } else if (is12 && h >= 1 && h <= 12) {
      h = (h % 12) + (current && Number(current.slice(0, 2)) >= 12 ? 12 : 0)
    }
    return `${String(h).padStart(2, '0')}:${String(min).padStart(2, '0')}`
  }

  function commitTime(e: Event & { currentTarget: EventTarget & HTMLInputElement }) {
    const el = e.currentTarget
    const text = el.value.trim()
    const next = text === '' ? '' : parseTime(text, twelve, value)
    if (next === null) {
      el.value = formatTime(value, twelve)
      return
    }
    el.value = next
    value = next
    rest.onchange?.(e)
    el.value = formatTime(next, twelve)
  }
</script>

{#snippet input()}
  {#if isTime}
    <input
      class={classes}
      {...rest}
      type="text"
      inputmode="numeric"
      value={formatTime(value, twelve)}
      onchange={commitTime}
    />
  {:else}
    <input bind:value class={classes} {...rest} />
  {/if}
{/snippet}

{#if icon || glyph}
  <div class="flex w-full min-w-0 items-center gap-2">
    <button
      type="button"
      class="flex shrink-0 items-center justify-center rounded-[0.5rem] text-ink-2 hover:text-ink disabled:cursor-default {inline ? 'hover:bg-paper-3' : 'bg-paper-3'} {tiles[size]}"
      data-testid="field-icon"
      aria-label={t('app.iconPicker.change')}
      disabled={!onicon || !!rest.disabled || !!rest.readonly}
      onmouseenter={(e) => showTooltip(e.currentTarget, t('app.iconPicker.change'))}
      onclick={onicon}
    >
      {#if glyph}{@render glyph()}{:else if icon}<Icon {icon} />{/if}
    </button>
    {@render input()}
  </div>
{:else}
  {@render input()}
{/if}
