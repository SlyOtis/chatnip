<script lang="ts">
  import type { Component } from 'svelte'
  import { page } from '$app/state'
  import { closeDialog, dialogProps } from '$lib/dialog'
  import { dialogComponent } from '$lib/dialogs'

  type DialogComponent = Component<Record<string, unknown>>

  const name = $derived(page.params.name ?? '')
  const props = dialogProps<Record<string, unknown>>()
  let Dialog = $state<DialogComponent | null>(null)

  $effect(() => {
    const load = dialogComponent(name)
    if (!load) return
    load().then((loaded) => (Dialog = loaded.default as unknown as DialogComponent))
  })
</script>

{#if Dialog}
  <Dialog {...props} onclose={() => closeDialog()} onresult={(result: unknown) => closeDialog(result)} />
{/if}
