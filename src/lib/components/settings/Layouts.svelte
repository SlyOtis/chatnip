<script lang="ts">
  import Icon from '@iconify/svelte'
  import { MenuItem } from '$lib/components/ui'
  import { anchored, boxOf } from '$lib/popover'
  import TemplateEditor from '$lib/components/actions/TemplateEditor.svelte'
  import { layoutSettings, messageLayoutKey, putLayoutSetting } from '$lib/layoutSettings'
  import { compileTemplate, failedTemplates, forgetTemplates, type TemplateKind } from '$lib/template'
  import { t, type MessageKey } from '$lib/i18n.svelte'

  const KINDS: { value: TemplateKind; label: MessageKey; icon: string }[] = [
    { value: 'chat', label: 'settings.layouts.chat', icon: 'lucide:message-circle' },
    { value: 'mail', label: 'settings.layouts.mail', icon: 'lucide:mail' },
    { value: 'bot', label: 'settings.layouts.bot', icon: 'lucide:bot' },
    { value: 'invite', label: 'settings.layouts.invite', icon: 'lucide:calendar-check' },
    { value: 'notification', label: 'settings.layouts.notification', icon: 'lucide:bell-ring' },
    { value: 'digest', label: 'settings.layouts.digest', icon: 'lucide:newspaper' },
    { value: 'system', label: 'settings.layouts.system', icon: 'lucide:info' },
    { value: 'media', label: 'settings.layouts.media', icon: 'lucide:image' }
  ]

  let kind = $state<TemplateKind>('chat')
  let failure = $state<string | null>(null)
  let picking = $state(false)
  let trigger = $state<HTMLDivElement | null>(null)
  let timer: ReturnType<typeof setTimeout> | null = null

  const custom = $derived(new Set(KINDS.filter((k) => $layoutSettings[messageLayoutKey(k.value)]?.trim()).map((k) => k.value)))

  function save(source: string) {
    if (timer) clearTimeout(timer)
    const target = kind
    timer = setTimeout(async () => {
      failure = null
      if (source.trim() && !(await compileTemplate(source)).ok) return
      failedTemplates.delete(`layout:${target}`)
      putLayoutSetting(messageLayoutKey(target), source.trim() ? source : null).catch((error) => (failure = String(error)))
    }, 400)
  }

  $effect(() => () => {
    if (timer) clearTimeout(timer)
    forgetTemplates()
  })
</script>

{#snippet kinds()}
  {@const current = KINDS.find((k) => k.value === kind) ?? KINDS[0]}
  <div class="relative" bind:this={trigger}>
    <button type="button" data-testid="layouts-kind" data-value={kind} aria-haspopup="menu" aria-expanded={picking} class="flex h-7 items-center gap-1.5 rounded-[0.5rem] px-1.5 text-[13.5px] text-ink hover:bg-paper-3" onclick={() => (picking = !picking)}>
      <Icon icon={current.icon} class="text-[14px] text-ink-3" />
      <span>{t(current.label)}{custom.has(current.value) ? ' •' : ''}</span>
      <Icon icon="lucide:chevron-down" class="text-[13px] text-ink-3" />
    </button>
    {#if picking}
      <div class="menu w-56" use:anchored={{ at: () => boxOf(trigger), onclose: () => (picking = false) }} role="menu" aria-label={t('settings.layouts.kind')}>
        {#each KINDS as option (option.value)}
          <MenuItem icon={option.icon} selected={option.value === kind} onclick={() => { picking = false; kind = option.value }}>{t(option.label)}{custom.has(option.value) ? ' •' : ''}</MenuItem>
        {/each}
      </div>
    {/if}
  </div>
{/snippet}

<div class="flex min-h-0 flex-1 flex-col" id="layouts.editor">
  {#if failure}<p class="border-b border-line px-4 py-2 text-[12.5px] text-error-600">{failure}</p>{/if}
  <div class="min-h-0 flex-1" data-testid="layouts-editor">
    {#key kind}
      <TemplateEditor title={t(KINDS.find((k) => k.value === kind)?.label ?? 'settings.layouts.chat')} {kind} value={$layoutSettings[messageLayoutKey(kind)] ?? ''} description={t('settings.layouts.description')} picker={kinds} onchange={save} />
    {/key}
  </div>
</div>
