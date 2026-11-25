<script lang="ts">
  import type { Snippet } from 'svelte'

  interface Props {
    testid?: string
    title: Snippet
    actions?: Snippet
    centre?: Snippet
    left?: Snippet
    right?: Snippet
  }

  let { testid, title, actions, centre, left, right }: Props = $props()
</script>

<header class="grid shrink-0 grid-cols-[minmax(0,auto)_minmax(0,1fr)_auto] items-center gap-x-3 gap-y-1 bg-paper-2 px-[clamp(0.75rem,1.5%,1.25rem)] py-3" data-testid={testid}>
  <h2 class="col-start-1 row-start-1 flex min-w-0 items-center gap-2 text-[1.25rem] font-semibold leading-tight text-ink">
    {@render title()}
  </h2>
  <div class="col-start-3 row-start-1 flex items-center gap-2 justify-self-end">
    {@render actions?.()}
  </div>
  <div class="col-span-full row-start-2 empty:hidden">
    {@render centre?.()}
  </div>
  <div class="col-start-1 row-start-3 flex min-w-0 items-center gap-2">
    {@render left?.()}
  </div>
  <div class="col-span-2 col-start-2 row-start-3 flex min-w-0 items-center justify-end gap-2">
    {@render right?.()}
  </div>
</header>
