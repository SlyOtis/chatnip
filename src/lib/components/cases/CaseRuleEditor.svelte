<script module lang="ts">
  import type { CaseFile } from '$lib/tauri/types'

  export interface CaseRuleEditorProps {
    case_id: string
    case_name: string
  }

  export interface CaseRuleEditorResult {
    case: CaseFile
  }
</script>

<script lang="ts">
  import { api } from '$lib/tauri'
  import type { RuleCondition } from '$lib/tauri/types'
  import { Button, Segmented, Sheet } from '$lib/components/ui'
  import RuleConditions from '$lib/components/settings/RuleConditions.svelte'
  import { emptyCondition, regexError } from '$lib/components/settings/rules'
  import { t } from '$lib/i18n.svelte'

  interface Props extends CaseRuleEditorProps {
    onclose: () => void
    onresult: (result: CaseRuleEditorResult) => void
  }

  let { case_id, case_name, onclose, onresult }: Props = $props()

  let match = $state<'all' | 'any'>('all')
  let conditions = $state<RuleCondition[]>([emptyCondition()])
  let busy = $state(false)
  let failure = $state<string | null>(null)

  const valid = $derived(conditions.every((c) => c.value.trim().length > 0 && regexError(c) === null))

  async function save() {
    if (!valid || busy) return
    busy = true
    failure = null
    try {
      const saved = await api.postCaseRule({ case_id, match, conditions: conditions.map((c) => ({ ...c, value: c.value.trim() })) })
      onresult({ case: saved })
    } catch (error) {
      failure = String(error)
    } finally {
      busy = false
    }
  }
</script>

<Sheet label={t('cases.view.ruleSheet')} width="40rem" {onclose}>
  <form
    class="flex flex-col gap-3 px-5 py-4"
    onsubmit={(e) => {
      e.preventDefault()
      save()
    }}
    onkeydown={(e) => {
      if (e.key === 'Enter' && (e.metaKey || e.ctrlKey)) save()
    }}
  >
    <div class="flex items-center gap-3">
      <p class="flex-1 text-[14px] font-medium text-ink">{t('cases.view.ruleIntro', { name: case_name })}</p>
      <Segmented label={t('cases.view.match')} value={match} options={[{ value: 'all', label: t('cases.view.matchAll') }, { value: 'any', label: t('cases.view.matchAny') }]} onchange={(v) => (match = v as 'all' | 'any')} />
    </div>
    <RuleConditions bind:conditions />
    {#if failure}
      <p class="selectable text-[13px] text-error-600">{failure}</p>
    {/if}
    <button type="submit" class="hidden" aria-hidden="true" tabindex="-1"></button>
  </form>
  {#snippet footer()}
    <span class="flex-1 text-[12.5px] text-ink-3">{t('cases.view.ruleFooter')}</span>
    <Button size="sm" onclick={onclose}>{t('common.cancel')}</Button>
    <Button variant="primary" size="sm" keys="⌘↵" {busy} disabled={!valid} onclick={save}>{t('cases.view.addRule')}</Button>
  {/snippet}
</Sheet>
