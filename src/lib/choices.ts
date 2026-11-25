export interface Choice {
  value: string
  label: string
  icon?: string
  color?: string | null
  group?: string
  mono?: boolean
}

export interface ChoiceGroup {
  name: string
  items: { choice: Choice; index: number }[]
}

const LIMIT = 200

export function filterChoices(options: Choice[], query: string): Choice[] {
  const words = query.trim().toLowerCase().split(/\s+/).filter(Boolean)
  return options.filter((choice) => words.every((word) => `${choice.label} ${choice.group ?? ''}`.toLowerCase().includes(word))).slice(0, LIMIT)
}

export function groupChoices(choices: Choice[]): ChoiceGroup[] {
  return choices.reduce<ChoiceGroup[]>((all, choice, index) => {
    const name = choice.group ?? ''
    const last = all[all.length - 1]
    if (last && last.name === name) last.items.push({ choice, index })
    else all.push({ name, items: [{ choice, index }] })
    return all
  }, [])
}
