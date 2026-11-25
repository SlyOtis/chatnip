import { describe, it, expect } from 'vitest'
import {
  dateOf,
  entriesOf,
  isDone,
  maskTokens,
  monthMatches,
  monthOfEntries,
  nudgeEntry,
  numberOf,
  previewRange,
  rangeOf,
  rangeTokens,
  resolvePreset,
  selectDay,
  slotText,
  slotsSet,
  typeStep,
  type Hints,
  type Part
} from './DateRangeField.svelte'
import { clampMonth, formatRange, stampOf, weeksOf, yearsOf } from './DateDropdown.svelte'

const numericParts: Part[] = [
  { type: 'day', value: '23' },
  { type: 'literal', value: '.' },
  { type: 'month', value: '11' },
  { type: 'literal', value: '.' },
  { type: 'year', value: '2026' }
]

const namedParts: Part[] = [
  { type: 'day', value: '23' },
  { type: 'literal', value: ' ' },
  { type: 'month', value: 'Nov' },
  { type: 'literal', value: ' ' },
  { type: 'year', value: '2026' }
]

const names = ['Jan', 'Feb', 'Mar', 'Apr', 'May', 'Jun', 'Jul', 'Aug', 'Sep', 'Oct', 'Nov', 'Dec']
const hints: Hints = { day: 'd', month: 'm', year: 'y' }
const tokens = rangeTokens(numericParts)
const day = tokens[0]
const month = tokens[2]
const year = tokens[4]
const named = maskTokens(namedParts, 'start')[2]
const twoDigitYear = maskTokens([{ type: 'day', value: '23' }, { type: 'literal', value: '/' }, { type: 'year', value: '26' }], 'start')[2]

const at = (y: number, m: number, d: number) => new Date(y, m - 1, d)

function entriesFor(start: string[], end: string[]): string[] {
  return [start[0], '', start[1], '', start[2], '', end[0], '', end[1], '', end[2]]
}

describe('maskTokens and rangeTokens', () => {
  it('builds day, month and year slots with their sizes from the locale parts', () => {
    expect(tokens.map((token) => token.field)).toEqual(['day', null, 'month', null, 'year', null, 'day', null, 'month', null, 'year'])
    expect(day.size).toBe(2)
    expect(year.size).toBe(4)
    expect(tokens[5].text).toBe(' – ')
    expect(tokens[6].edge).toBe('end')
  })

  it('marks a named month and a two digit year', () => {
    expect(named.named).toBe(true)
    expect(month.named).toBe(false)
    expect(twoDigitYear.size).toBe(2)
  })

  it('marks the year and the literal beside it', () => {
    expect(tokens.filter((token) => token.year && token.edge === 'start').length).toBe(2)
  })
})

describe('typed completion', () => {
  it('completes a day after one digit that cannot start a day', () => {
    expect(typeStep(day, '', '4', names)).toEqual({ kind: 'write', raw: '4', advance: true })
  })

  it('waits after one digit that can start a day', () => {
    expect(typeStep(day, '', '2', names)).toEqual({ kind: 'write', raw: '2', advance: false })
  })

  it('completes a day on the second digit', () => {
    expect(typeStep(day, '2', '3', names)).toEqual({ kind: 'write', raw: '23', advance: true })
  })

  it('completes a month after 2 and waits after 1', () => {
    expect(typeStep(month, '', '2', names).kind === 'write' && (typeStep(month, '', '2', names) as { advance: boolean }).advance).toBe(true)
    expect(typeStep(month, '', '1', names)).toEqual({ kind: 'write', raw: '1', advance: false })
  })

  it('restarts when typing into a complete segment', () => {
    expect(typeStep(day, '23', '5', names)).toEqual({ kind: 'write', raw: '5', advance: true })
    expect(typeStep(year, '2026', '1', names)).toEqual({ kind: 'write', raw: '1', advance: false })
  })

  it('completes a year at its size', () => {
    expect(typeStep(year, '202', '6', names)).toEqual({ kind: 'write', raw: '2026', advance: true })
    expect(typeStep(twoDigitYear, '2', '6', names)).toEqual({ kind: 'write', raw: '26', advance: true })
  })

  it('moves on for a key that is not a digit', () => {
    expect(typeStep(day, '2', '.', names)).toEqual({ kind: 'next' })
  })

  it('skips a literal token', () => {
    expect(typeStep(tokens[1], '', '1', names)).toEqual({ kind: 'skip' })
  })
})

describe('named month letters', () => {
  it('matches the month names by their first letters', () => {
    expect(monthMatches('ju', names)).toEqual([6, 7])
    expect(monthMatches('JUL', names)).toEqual([7])
  })

  it('waits while the letters match several months', () => {
    expect(typeStep(named, '', 'j', names)).toEqual({ kind: 'write', raw: 'j', advance: false })
    expect(typeStep(named, 'j', 'u', names)).toEqual({ kind: 'write', raw: 'ju', advance: false })
  })

  it('completes when the letters match one month', () => {
    expect(typeStep(named, 'ju', 'l', names)).toEqual({ kind: 'write', raw: 'jul', advance: true })
    expect(typeStep(named, '', 'n', names)).toEqual({ kind: 'write', raw: 'n', advance: true })
  })

  it('skips letters that match no month', () => {
    expect(typeStep(named, '', 'x', names)).toEqual({ kind: 'skip' })
  })

  it('restarts when digits follow letters', () => {
    expect(typeStep(named, 'ju', '1', names)).toEqual({ kind: 'write', raw: '1', advance: false })
  })

  it('does not take letters in a numeric month', () => {
    expect(typeStep(month, '', 'n', names)).toEqual({ kind: 'next' })
  })

  it('reads the typed letters as the month number', () => {
    expect(numberOf('month', 'nov', names)).toBe(11)
    expect(numberOf('month', 'ju', names)).toBeNull()
    expect(isDone(named, 'ju', names)).toBe(false)
    expect(isDone(named, 'jun', names)).toBe(true)
  })

  it('shows the full month name once done', () => {
    expect(slotText(named, 'n', names, hints)).toBe('Nov')
    expect(slotText(named, '', names, hints)).toBe('mmm')
  })
})

describe('two digit year', () => {
  it('lands in this century', () => {
    expect(numberOf('year', '26', names)).toBe(2026)
    expect(numberOf('year', '99', names)).toBe(2099)
    expect(numberOf('year', '05', names)).toBe(2005)
  })

  it('keeps a three or four digit year as typed', () => {
    expect(numberOf('year', '1999', names)).toBe(1999)
  })

  it('is not done at two digits in a four digit slot but reads as this century', () => {
    expect(isDone(year, '26', names)).toBe(false)
    expect(slotText(year, '26', names, hints)).toBe('26')
    expect(dateOf(tokens, entriesFor(['23', '11', '26'], ['', '', '']), 'start', names)).toEqual(at(2026, 11, 23))
  })

  it('shows a two digit slot as two digits', () => {
    expect(slotText(twoDigitYear, '26', names, hints)).toBe('26')
  })
})

describe('slots and hints', () => {
  it('shows the hint for an empty slot and the padded number for a done one', () => {
    expect(slotText(day, '', names, hints)).toBe('dd')
    expect(slotText(year, '', names, hints)).toBe('yyyy')
    expect(slotText(day, '4', names, hints)).toBe('04')
    expect(slotText(month, '1', names, hints)).toBe('1')
  })

  it('is set only when every slot is done', () => {
    const full = entriesFor(['23', '11', '2026'], ['29', '11', '2026'])
    expect(slotsSet(tokens, full, names)).toBe(true)
    expect(slotsSet(tokens, entriesFor(['23', '11', '202'], ['29', '11', '2026']), names)).toBe(false)
  })

  it('reads entries from a range and back', () => {
    const range = { start: at(2026, 11, 23), end: at(2026, 11, 29) }
    const entries = entriesOf(tokens, range)
    expect(entries).toEqual(entriesFor(['23', '11', '2026'], ['29', '11', '2026']))
    expect(entriesOf(tokens, { start: null, end: null }).every((entry) => entry === '')).toBe(true)
  })
})

describe('range commit', () => {
  const entries = (start: string[], end: string[]) => entriesFor(start, end)

  it('commits a typed forward range', () => {
    const range = rangeOf(tokens, entries(['23', '11', '2026'], ['29', '11', '2026']), names)
    expect(range).toEqual({ start: at(2026, 11, 23), end: at(2026, 11, 29) })
  })

  it('commits a one day range', () => {
    expect(rangeOf(tokens, entries(['23', '11', '2026'], ['23', '11', '2026']), names)).not.toBeNull()
  })

  it('never commits a backwards range', () => {
    expect(rangeOf(tokens, entries(['29', '11', '2026'], ['23', '11', '2026']), names)).toBeNull()
  })

  it('never commits an invalid date', () => {
    expect(dateOf(tokens, entries(['31', '02', '2026'], ['', '', '']), 'start', names)).toBeNull()
    expect(rangeOf(tokens, entries(['31', '02', '2026'], ['01', '03', '2026']), names)).toBeNull()
    expect(rangeOf(tokens, entries(['29', '02', '2027'], ['01', '03', '2027']), names)).toBeNull()
  })

  it('accepts 29 February in a leap year', () => {
    expect(dateOf(tokens, entries(['29', '02', '2028'], ['', '', '']), 'start', names)).toEqual(at(2028, 2, 29))
  })

  it('never commits while a segment is empty', () => {
    expect(rangeOf(tokens, entries(['23', '11', '2026'], ['29', '11', '']), names)).toBeNull()
  })

  it('never commits before min or after max', () => {
    const typed = entries(['23', '11', '2026'], ['29', '11', '2026'])
    expect(rangeOf(tokens, typed, names, undefined, at(2026, 11, 24), null)).toBeNull()
    expect(rangeOf(tokens, typed, names, undefined, null, at(2026, 11, 28))).toBeNull()
    expect(rangeOf(tokens, typed, names, undefined, at(2026, 11, 23), at(2026, 11, 29))).not.toBeNull()
  })
})

describe('arrow nudge', () => {
  const today = at(2026, 11, 25)

  it('steps the day and wraps past 31 and below 1', () => {
    expect(nudgeEntry(day, '30', 1, today, names)).toBe('31')
    expect(nudgeEntry(day, '31', 1, today, names)).toBe('01')
    expect(nudgeEntry(day, '01', -1, today, names)).toBe('31')
  })

  it('steps the month and wraps past 12 and below 1', () => {
    expect(nudgeEntry(month, '12', 1, today, names)).toBe('01')
    expect(nudgeEntry(month, '01', -1, today, names)).toBe('12')
  })

  it('steps the year without wrapping and stops at year 1', () => {
    expect(nudgeEntry(year, '2026', 1, today, names)).toBe('2027')
    expect(nudgeEntry(year, '001', -1, today, names)).toBe('1')
    expect(nudgeEntry(year, '9999', 1, today, names)).toBe('9999')
  })

  it('starts an empty slot at today', () => {
    expect(nudgeEntry(day, '', 1, today, names)).toBe('25')
    expect(nudgeEntry(month, '', -1, today, names)).toBe('11')
    expect(nudgeEntry(year, '', 1, today, names)).toBe('2026')
  })
})

describe('panel anchor', () => {
  const seed = at(2026, 5, 10)

  it('anchors on the typed month and year of the edge being edited', () => {
    const entries = entriesFor(['', '03', '2027'], ['', '', ''])
    expect(monthOfEntries(tokens, entries, 0, seed, names)).toEqual(at(2027, 3, 1))
  })

  it('falls back to the seed year', () => {
    const entries = entriesFor(['', '03', ''], ['', '', ''])
    expect(monthOfEntries(tokens, entries, 0, seed, names)).toEqual(at(2026, 3, 1))
  })

  it('has no anchor without a month', () => {
    expect(monthOfEntries(tokens, entriesFor(['', '', '2027'], ['', '', '']), 0, seed, names)).toBeNull()
  })

  it('reads the end edge for an end slot', () => {
    const entries = entriesFor(['', '03', '2027'], ['', '08', '2028'])
    expect(monthOfEntries(tokens, entries, 6, seed, names)).toEqual(at(2028, 8, 1))
  })
})

describe('range selection', () => {
  const empty = { start: null, end: null }

  it('sets the start on the first click', () => {
    expect(selectDay(empty, at(2026, 11, 10))).toEqual({ start: at(2026, 11, 10), end: null })
  })

  it('sets the end on a click after the start', () => {
    const next = selectDay({ start: at(2026, 11, 10), end: null }, at(2026, 11, 14))
    expect(next).toEqual({ start: at(2026, 11, 10), end: at(2026, 11, 14) })
  })

  it('sets the end on a click on the start day', () => {
    const next = selectDay({ start: at(2026, 11, 10), end: null }, at(2026, 11, 10))
    expect(next).toEqual({ start: at(2026, 11, 10), end: at(2026, 11, 10) })
  })

  it('compares days, not times', () => {
    const next = selectDay({ start: new Date(2026, 10, 10, 18), end: null }, new Date(2026, 10, 10, 6))
    expect(next.end).not.toBeNull()
  })

  it('restarts on a click before the start', () => {
    const next = selectDay({ start: at(2026, 11, 10), end: null }, at(2026, 11, 5))
    expect(next).toEqual({ start: at(2026, 11, 5), end: null })
  })

  it('restarts on a click after a complete range', () => {
    const next = selectDay({ start: at(2026, 11, 10), end: at(2026, 11, 14) }, at(2026, 11, 20))
    expect(next).toEqual({ start: at(2026, 11, 20), end: null })
  })

  it('previews the range to the hovered day', () => {
    const draft = { start: at(2026, 11, 10), end: null }
    expect(previewRange(draft, at(2026, 11, 14))).toEqual({ start: at(2026, 11, 10), end: at(2026, 11, 14) })
    expect(previewRange(draft, at(2026, 11, 10))).toEqual({ start: at(2026, 11, 10), end: at(2026, 11, 10) })
  })

  it('does not preview before the start, without a hover or on a complete range', () => {
    const draft = { start: at(2026, 11, 10), end: null }
    expect(previewRange(draft, at(2026, 11, 5))).toBe(draft)
    expect(previewRange(draft, null)).toBe(draft)
    const done = { start: at(2026, 11, 10), end: at(2026, 11, 12) }
    expect(previewRange(done, at(2026, 11, 20))).toBe(done)
  })

  it('resolves a fixed preset and a preset that reads today', () => {
    const today = at(2026, 11, 25)
    const fixed = { label: 'Fixed', value: { start: at(2026, 1, 1), end: at(2026, 1, 7) } }
    const rolling = { label: 'Rolling', value: (now: Date) => ({ start: now, end: new Date(now.getFullYear(), now.getMonth(), now.getDate() + 6) }) }
    expect(resolvePreset(fixed, today)).toEqual({ start: at(2026, 1, 1), end: at(2026, 1, 7) })
    expect(resolvePreset(rolling, today)).toEqual({ start: today, end: at(2026, 12, 1) })
  })
})

describe('panel helpers', () => {
  it('formats a range, an open start and an open end', () => {
    expect(formatRange({ start: null, end: null })).toBe('')
    expect(formatRange({ start: at(2026, 11, 23), end: null })).toMatch(/ – …$/)
    expect(formatRange({ start: null, end: at(2026, 11, 23) })).toMatch(/^… – /)
    expect(formatRange({ start: at(2026, 11, 23), end: at(2026, 11, 29) })).toContain(' – ')
  })

  it('stamps equal days alike regardless of time', () => {
    const a = { start: new Date(2026, 10, 23, 1), end: null }
    const b = { start: new Date(2026, 10, 23, 22), end: null }
    expect(stampOf(a)).toBe(stampOf(b))
    expect(stampOf(a)).not.toBe(stampOf({ start: at(2026, 11, 24), end: null }))
  })

  it('clamps a month into min and max', () => {
    const min = at(2026, 3, 15)
    const max = at(2026, 9, 15)
    expect(clampMonth(at(2025, 1, 20), min, max)).toEqual(at(2026, 3, 1))
    expect(clampMonth(at(2027, 1, 20), min, max)).toEqual(at(2026, 9, 1))
    expect(clampMonth(at(2026, 5, 20), min, max)).toEqual(at(2026, 5, 1))
  })

  it('lays out whole weeks from the week start', () => {
    const weeks = weeksOf(at(2026, 11, 1), 1)
    expect(weeks.every((week) => week.length === 7)).toBe(true)
    expect(weeks[0][0].getDay()).toBe(1)
    expect(weeks[0][0]).toEqual(at(2026, 10, 26))
    expect(weeks[weeks.length - 1][6]).toEqual(at(2026, 12, 6))
  })

  it('lists the years around the cursor or between min and max', () => {
    expect(yearsOf(2026, null, null)[0]).toBe(1996)
    expect(yearsOf(2026, null, null).length).toBe(61)
    expect(yearsOf(2026, at(2024, 1, 1), at(2027, 1, 1))).toEqual([2024, 2025, 2026, 2027])
  })
})
