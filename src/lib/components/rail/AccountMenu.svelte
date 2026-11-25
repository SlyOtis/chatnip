<script lang="ts">
  import Icon from '@iconify/svelte'
  import { goto } from '$app/navigation'
  import { providersStore } from '$lib/tauri'
  import { accountAvatar, accountName, lastUsedAccount } from '$lib/accounts'
  import { Avatar } from '$lib/components/ui'
  import { t } from '$lib/i18n.svelte'

  interface Props {
    class?: string
  }

  let { class: className = '' }: Props = $props()

  const providers = $derived($providersStore.data ?? [])
  const current = $derived(lastUsedAccount(providers))
  const name = $derived(current ? accountName(current) : t('app.rail.noAccount'))

  function openProfile() {
    goto('/main/profile')
  }

</script>

<div class={className}>
  <button type="button" class="col-span-2 grid h-full cursor-pointer grid-cols-[var(--icon-cell)_minmax(0,1fr)] items-center text-left" data-testid="rail-account-profile" onclick={openProfile} title={t('inbox.row.openProfile', { name })}>
    <span class="flex items-center justify-center">
      {#if current}
        <Avatar source={accountAvatar(current)} size="md" />
      {:else}
        <Icon icon="lucide:user-round" class="text-[15px] text-ink-3" />
      {/if}
    </span>
    <span class="min-w-0 overflow-hidden text-ellipsis whitespace-nowrap pl-1 text-[14.5px] font-medium text-ink" data-testid="rail-account-name">{name}</span>
  </button>
</div>
