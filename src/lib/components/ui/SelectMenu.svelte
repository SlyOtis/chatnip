<script lang="ts">
  import Icon from '@iconify/svelte'
  import Field from './Field.svelte'
  import { filterChoices, groupChoices, type Choice } from '$lib/choices'
  import { anchored, type Box } from '$lib/popover'
  import { t } from '$lib/i18n.svelte'

  interface Props {
    label?: string
    value: string | null
    options: Choice[]
    at: () => Box | null
    onpick: (value: string) => void
    onclose: () => void
  }

  let { label, value, options, at, onpick, onclose }: Props = $props()

  let query = $state('')
  let active = $state(0)
  let panel = $state<HTMLDivElement | null>(null)
  let list = $state<HTMLDivElement | null>(null)

  const choices = $derived(filterChoices(options, query))
  const groups = $derived(groupChoices(choices))
  const minWidth = $derived(at()?.width)

  $effect(() => {
    panel?.querySelector<HTMLInputElement>('input')?.focus()
  })

  $effect(() => {
    const index = choices.findIndex((choice) => choice.value === value)
    active = query.trim() || index < 0 ? 0 : index
  })

  $effect(() => {
    list?.querySelector<HTMLElement>(`[data-index="${active}"]`)?.scrollIntoView({ block: 'nearest' })
  })

  function keydown(e: KeyboardEvent) {
    if (e.key === 'ArrowDown' || e.key === 'ArrowUp') {
      e.preventDefault()
      e.stopPropagation()
      active = Math.max(0, Math.min(choices.length - 1, active + (e.key === 'ArrowDown' ? 1 : -1)))
      return
    }
    if (e.key === 'Enter' && e.target instanceof HTMLInputElement && choices[active]) {
      e.preventDefault()
      onpick(choices[active].value)
    }
  }
</script>

<div bind:this={panel} class="menu flex w-[min(24rem,90vw)] flex-col" style:min-width={minWidth ? `${minWidth}px` : undefined} use:anchored={{ at, align: 'start', onclose }} role="presentation" data-testid="select-menu" onkeydowncapture={keydown}>
  <div class="px-1 pb-1">
    <Field data-testid="select-search" size="sm" bind:value={query} placeholder={t('app.select.search', { count: options.length })} aria-label={label ?? t('common.search')} autocomplete="off" />
  </div>
  <div bind:this={list} class="flex max-h-[min(20rem,50vh)] min-h-0 flex-col overflow-y-auto">
    {#if !choices.length}
      <p class="px-2.5 py-1.5 text-[13px] text-ink-3">{t('app.select.noMatch', { query })}</p>
    {:else}
      <div class="flex flex-col gap-1" role="listbox" aria-label={label}>
        {#each groups as group, g (group.name + g)}
          <div class="flex flex-col gap-px" role="group" aria-label={group.name || undefined}>
            {#if group.name}
              <p class="px-2.5 pt-1 text-[12.5px] font-medium text-ink-3">{group.name}</p>
            {/if}
            {#each group.items as { choice, index } (choice.value)}
              {@const chosen = choice.value === value}
              <button
                type="button"
                role="option"
                tabindex="-1"
                data-testid="select-option"
                data-value={choice.value}
                data-index={index}
                aria-selected={chosen}
                class="flex h-8 w-full shrink-0 items-center gap-2.5 rounded-[0.5rem] px-2.5 text-left text-[14px] text-ink {index === active ? 'bg-paper-3' : 'hover:bg-paper-3'}"
                onmouseenter={() => (active = index)}
                onclick={() => onpick(choice.value)}
              >
                {#if choice.color}
                  <span class="size-2 shrink-0 rounded-full" style:background={choice.color}></span>
                {:else if choice.icon}
                  <Icon icon={choice.icon} class="shrink-0 text-[15px] {chosen ? 'text-accent' : 'text-ink-3'}" />
                {/if}
                <span class="min-w-0 flex-1 overflow-hidden text-ellipsis whitespace-nowrap {choice.mono ? 'font-mono text-[12.5px]' : ''}">{choice.label}</span>
                {#if chosen}<Icon icon="lucide:check" class="shrink-0 text-[15px] text-accent" />{/if}
              </button>
            {/each}
          </div>
        {/each}
      </div>
    {/if}
  </div>
</div>
