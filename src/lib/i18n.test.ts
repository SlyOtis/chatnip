import { afterEach, describe, expect, it } from 'vitest'
import { applyLocale, detectLocale, formatDate, formatNumber, getLocale, parseLocaleChoice, t, translate, type MessageKey } from '$lib/i18n.svelte'
import { en } from '$lib/i18n/en'
import { nb } from '$lib/i18n/nb'
import { profileStore } from '$lib/tauri/profile'

const placeholders = (message: unknown): string[] => [...JSON.stringify(message).matchAll(/\{(\w+)\}/g)].map((m) => m[1]).sort()

afterEach(() => applyLocale('en'))

describe('dictionaries', () => {
  it('gives Norwegian exactly the English keys', () => {
    expect(Object.keys(nb).sort()).toEqual(Object.keys(en).sort())
  })

  it('keeps the same placeholders in both languages', () => {
    for (const key of Object.keys(en) as MessageKey[]) {
      expect([key, ...new Set(placeholders(nb[key]))]).toEqual([key, ...new Set(placeholders(en[key]))])
    }
  })

  it('has no empty messages', () => {
    for (const dictionary of [en, nb]) {
      for (const [key, message] of Object.entries(dictionary)) expect([key, JSON.stringify(message).length > 2]).toEqual([key, true])
    }
  })
})

describe('t', () => {
  it('reads the active locale', () => {
    expect(t('common.save')).toBe('Save')
    applyLocale('nb')
    expect(getLocale()).toBe('nb')
    expect(t('common.save')).toBe('Lagre')
  })

  it('falls back to English for a key missing in Norwegian', () => {
    const key = 'common.save' as MessageKey
    const saved = nb[key]
    delete (nb as Partial<typeof nb>)[key]
    try {
      expect(translate('nb', key)).toBe('Save')
    } finally {
      nb[key] = saved
    }
  })

  it('returns the key when no dictionary has it', () => {
    expect(translate('nb', 'missing.key' as MessageKey)).toBe('missing.key')
  })

  it('interpolates named values and leaves unknown ones', () => {
    expect(translate('en', 'dates.yesterdayAt', { time: '14:30' })).toBe('Yesterday 14:30')
    expect(translate('nb', 'dates.yesterdayAt', { time: '14:30' })).toBe('I går 14:30')
    expect(translate('en', 'dates.yesterdayAt')).toBe('Yesterday {time}')
  })

  it('selects plural forms with Intl.PluralRules', () => {
    expect(translate('en', 'common.messages', { count: 1 })).toBe('1 message')
    expect(translate('en', 'common.messages', { count: 2 })).toBe('2 messages')
    expect(translate('nb', 'common.messages', { count: 1 })).toBe('1 melding')
    expect(translate('nb', 'common.messages', { count: 0 })).toBe('0 meldinger')
    expect(translate('nb', 'common.unread', { count: 5 })).toBe('5 uleste')
  })

  it('formats counts with the locale number format', () => {
    expect(translate('en', 'common.messages', { count: 12000 })).toBe('12,000 messages')
    expect(translate('nb', 'common.messages', { count: 12000 }).replace(/\s/g, ' ')).toBe('12 000 meldinger')
  })
})

describe('locale detection', () => {
  it('maps every Norwegian tag to Bokmål', () => {
    expect(detectLocale(['nb-NO'])).toBe('nb')
    expect(detectLocale(['nn'])).toBe('nb')
    expect(detectLocale(['no_NO'])).toBe('nb')
  })

  it('uses the first supported language and defaults to English', () => {
    expect(detectLocale(['en-US', 'nb-NO'])).toBe('en')
    expect(detectLocale(['de-DE', 'nb'])).toBe('nb')
    expect(detectLocale(['sv-SE', 'de'])).toBe('en')
    expect(detectLocale([])).toBe('en')
  })

  it('reads stored choices and treats anything else as system', () => {
    expect(parseLocaleChoice('nb')).toBe('nb')
    expect(parseLocaleChoice('en')).toBe('en')
    expect(parseLocaleChoice('fr')).toBe('system')
    expect(parseLocaleChoice(undefined)).toBe('system')
  })
})

describe('Intl formatting', () => {
  it('formats dates and numbers in the active locale', () => {
    const date = new Date(2025, 5, 10, 8, 5)
    expect(formatDate(date, { month: 'long' })).toBe('June')
    expect(formatNumber(1234.5)).toBe('1,234.5')
    applyLocale('nb')
    expect(formatDate(date, { month: 'long' })).toBe('juni')
    expect(formatNumber(1234.5).replace(/\s/g, ' ')).toBe('1 234,5')
  })
})

describe('formatDate with the time format setting', () => {
  const afternoon = new Date(2025, 5, 10, 14, 30, 5)
  const midnight = new Date(2025, 5, 10, 0, 5)
  const clock: Intl.DateTimeFormatOptions = { hour: '2-digit', minute: '2-digit' }
  const setFormat = (format: '12h' | '24h') => profileStore.set({ data: { settings: { time_format: format } } } as never)

  afterEach(() => profileStore.set(null as never))

  it('shows 24 hour time when the setting is 24h', () => {
    setFormat('24h')
    expect(formatDate(afternoon, clock)).toBe('14:30')
    expect(formatDate(midnight, clock)).toBe('00:05')
  })

  it('shows am and pm when the setting is 12h', () => {
    setFormat('12h')
    expect(formatDate(afternoon, clock)).toMatch(/^02:30\s?pm$/i)
    expect(formatDate(midnight, clock)).toMatch(/^12:05\s?am$/i)
  })

  it('shows 24 hour time while the profile is not loaded', () => {
    expect(formatDate(afternoon, clock)).toBe('14:30')
    profileStore.set({ data: null } as never)
    expect(formatDate(afternoon, clock)).toBe('14:30')
  })

  it('switches the output of the same call when the setting changes', () => {
    setFormat('24h')
    const before = formatDate(afternoon, clock)
    setFormat('12h')
    const during = formatDate(afternoon, clock)
    setFormat('24h')
    expect(before).toBe('14:30')
    expect(during).toMatch(/pm$/i)
    expect(formatDate(afternoon, clock)).toBe('14:30')
  })

  it('follows the setting in Norwegian too', () => {
    applyLocale('nb')
    setFormat('24h')
    expect(formatDate(afternoon, clock)).toMatch(/^14[:.]30$/)
    setFormat('12h')
    expect(formatDate(afternoon, clock)).toMatch(/^02:30\s?p\.?m\.?$/i)
  })

  it('applies the setting to timeStyle', () => {
    setFormat('24h')
    expect(formatDate(afternoon, { timeStyle: 'short' })).toBe('14:30')
    expect(formatDate(afternoon, { timeStyle: 'medium' })).toBe('14:30:05')
    setFormat('12h')
    expect(formatDate(afternoon, { timeStyle: 'short' })).toMatch(/^0?2:30\s?pm$/i)
    expect(formatDate(afternoon, { dateStyle: 'short', timeStyle: 'medium' })).toMatch(/0?2:30:05\s?pm$/i)
  })

  it('leaves date only options identical in both formats', () => {
    const cases: Intl.DateTimeFormatOptions[] = [{ month: 'long' }, { month: 'short', day: 'numeric' }, { dateStyle: 'medium' }, { weekday: 'long' }]
    for (const options of cases) {
      setFormat('24h')
      const h23 = formatDate(afternoon, options)
      setFormat('12h')
      expect(formatDate(afternoon, options)).toBe(h23)
    }
  })
})
