<script lang="ts">
  import Icon from '@iconify/svelte'
  import SelectMenu from './SelectMenu.svelte'
  import type { Choice } from '$lib/choices'
  import { boxOf } from '$lib/popover'

  interface Props {
    value: string
    options: Choice[]
    size?: 'sm' | 'md'
    class?: string
    testid?: string
    dialog?: string
    placeholder?: string
    muted?: boolean
    open?: boolean
    onchange?: (value: string) => void
  }

  let { value = $bindable(), options, size = 'md', class: className = '', testid, dialog, placeholder = '', muted = false, open = $bindable(false), onchange }: Props = $props()
  const sizes = { sm: 'h-7 pl-2 pr-7', md: 'h-8 pl-2.5 pr-8' }
  const type = { sm: 'text-[13px]', md: 'text-[14px]' }
  const monoType = { sm: 'text-[11.5px]', md: 'text-[12.5px]' }

  let trigger = $state<HTMLButtonElement | null>(null)

  const current = $derived(options.find((option) => option.value === value) ?? null)

  function close() {
    open = false
    trigger?.focus()
  }

  function pick(next: string) {
    if (next !== value) {
      value = next
      onchange?.(next)
    }
    close()
  }
</script>

{#if dialog}
  <span class="relative inline-flex min-w-0 rounded-[0.5rem] bg-paper-3 focus-within:ring-2 focus-within:ring-accent {className}">
    <button
      bind:this={trigger}
      type="button"
      data-testid={testid}
      data-value={value}
      aria-haspopup="listbox"
      aria-expanded={open}
      class="flex w-full min-w-0 items-center gap-2 rounded-[0.5rem] bg-transparent text-left text-ink outline-none {sizes[size]} {current?.mono ? `font-mono tabular-nums ${monoType[size]}` : type[size]}"
      onclick={() => (open = !open)}
    >
      {#if current?.color}
        <span class="size-2 shrink-0 rounded-full" style:background={current.color}></span>
      {:else if current?.icon}
        <Icon icon={current.icon} class="shrink-0 text-[14px] text-ink-3" />
      {/if}
      <span class="min-w-0 flex-1 overflow-hidden text-ellipsis whitespace-nowrap {current && !muted ? '' : 'text-ink-3'}">{current?.label ?? placeholder}</span>
    </button>
    <Icon icon="lucide:chevrons-up-down" class="pointer-events-none absolute right-2 top-1/2 -translate-y-1/2 text-[14px] text-ink-3" />
  </span>
  {#if open}
    <SelectMenu label={dialog} {value} {options} at={() => boxOf(trigger)} onpick={pick} onclose={close} />
  {/if}
{:else}
  <span class="relative inline-flex min-w-0 rounded-[0.5rem] bg-paper-3 focus-within:ring-2 focus-within:ring-accent {className}">
    <select
      data-testid={testid}
      bind:value
      class="w-full min-w-0 appearance-none rounded-[0.5rem] border-0 bg-transparent text-ink outline-none {sizes[size]} {type[size]}"
      onchange={(e) => onchange?.(e.currentTarget.value)}
    >
      {#each options as option (option.value)}
        <option value={option.value}>{option.label}</option>
      {/each}
    </select>
    <Icon icon="lucide:chevron-down" class="pointer-events-none absolute right-2 top-1/2 -translate-y-1/2 text-[14px] text-ink-3" />
  </span>
{/if}
