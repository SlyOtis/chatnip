import { describe, it, expect, vi, afterEach, beforeAll } from 'vitest'
import { render, screen, fireEvent, cleanup } from '@testing-library/svelte'
import IconPicker from './IconPicker.svelte'
import { t } from '$lib/i18n.svelte'

vi.mock('$lib/icons', () => ({
  loadIconBank: () => Promise.resolve(['lucide:folder', 'lucide:star']),
  searchIcons: (names: string[]) => names
}))

beforeAll(() => {
  Element.prototype.scrollIntoView = () => {}
})

afterEach(() => cleanup())

const inDialog = new Map<string, unknown>([['dialog', true]])

function reset() {
  return screen.queryByRole('button', { name: t('app.iconPicker.useDefault') })
}

describe('IconPicker reset entry', () => {
  it('shows when a custom icon is set and a fallback exists', () => {
    render(IconPicker, { props: { value: 'lucide:star', fallback: 'lucide:folder', onclose: () => {} }, context: inDialog })
    expect(reset()).toBeInTheDocument()
  })

  it('hides when no custom icon is set', () => {
    render(IconPicker, { props: { value: null, fallback: 'lucide:folder', onclose: () => {} }, context: inDialog })
    expect(reset()).toBeNull()
  })

  it('hides when there is no fallback', () => {
    render(IconPicker, { props: { value: 'lucide:star', onclose: () => {} }, context: inDialog })
    expect(reset()).toBeNull()
  })

  it('answers null for the reset entry', async () => {
    const onresult = vi.fn()
    render(IconPicker, { props: { value: 'lucide:star', fallback: 'lucide:folder', onresult, onclose: () => {} }, context: inDialog })
    await fireEvent.click(reset()!)
    expect(onresult).toHaveBeenCalledWith({ value: null })
  })
})

describe('IconPicker inline pick', () => {
  it('hands the icon to onpick then closes when there is no onresult', async () => {
    const calls: string[] = []
    const onpick = vi.fn(() => calls.push('pick'))
    const onclose = vi.fn(() => calls.push('close'))
    render(IconPicker, { props: { value: null, onpick, onclose }, context: inDialog })
    const options = await screen.findAllByTestId('icon-option')
    await fireEvent.click(options.find((option) => option.getAttribute('data-value') === 'lucide:star')!)
    expect(onpick).toHaveBeenCalledWith('lucide:star')
    expect(onclose).toHaveBeenCalledTimes(1)
    expect(calls).toEqual(['pick', 'close'])
  })
})
