import { describe, expect, it } from 'vitest'
import { filterChoices, groupChoices, type Choice } from './choices'

const options: Choice[] = [
  { value: 'a', label: 'Daily digest', group: 'Summaries' },
  { value: 'b', label: 'Weekly digest', group: 'Summaries' },
  { value: 'c', label: 'Calendar', group: 'Pages' },
  { value: 'd', label: 'Inbox' },
]

describe('filterChoices', () => {
  it('returns every option for an empty query', () => {
    expect(filterChoices(options, '  ')).toEqual(options)
  })

  it('matches words in any order over the label', () => {
    expect(filterChoices(options, 'digest weekly').map((c) => c.value)).toEqual(['b'])
  })

  it('matches the group name as well as the label', () => {
    expect(filterChoices(options, 'pages').map((c) => c.value)).toEqual(['c'])
    expect(filterChoices(options, 'summaries daily').map((c) => c.value)).toEqual(['a'])
  })

  it('ignores case and returns nothing when a word misses', () => {
    expect(filterChoices(options, 'CALENDAR').map((c) => c.value)).toEqual(['c'])
    expect(filterChoices(options, 'calendar nope')).toEqual([])
  })

  it('stops at 200 rows', () => {
    const many = Array.from({ length: 250 }, (_, i) => ({ value: String(i), label: `Item ${i}` }))
    expect(filterChoices(many, '')).toHaveLength(200)
    expect(filterChoices(many, 'item')).toHaveLength(200)
  })
})

describe('groupChoices', () => {
  it('groups consecutive choices and runs the index through the whole list', () => {
    const groups = groupChoices(options)
    expect(groups.map((g) => g.name)).toEqual(['Summaries', 'Pages', ''])
    expect(groups.map((g) => g.items.map((i) => i.index))).toEqual([[0, 1], [2], [3]])
    expect(groups[0].items[1].choice.value).toBe('b')
  })

  it('names ungrouped choices with an empty string', () => {
    expect(groupChoices([{ value: 'x', label: 'X' }])).toEqual([{ name: '', items: [{ choice: { value: 'x', label: 'X' }, index: 0 }] }])
  })

  it('starts a new group when a name returns after another', () => {
    const groups = groupChoices([
      { value: '1', label: '1', group: 'A' },
      { value: '2', label: '2', group: 'B' },
      { value: '3', label: '3', group: 'A' },
    ])
    expect(groups.map((g) => g.name)).toEqual(['A', 'B', 'A'])
    expect(groups[2].items[0].index).toBe(2)
  })

  it('returns no groups for no choices', () => {
    expect(groupChoices([])).toEqual([])
  })
})
