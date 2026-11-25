import { describe, it, expect, vi, afterEach } from 'vitest'
import { render, cleanup, fireEvent } from '@testing-library/svelte'
import Field from './Field.svelte'
import { profileStore } from '$lib/tauri/profile'

function setFormat(format: '12h' | '24h') {
  profileStore.set({ data: { settings: { time_format: format } } } as never)
}

function input(container: HTMLElement) {
  return container.querySelector('input')!
}

async function type(el: HTMLInputElement, text: string) {
  el.value = text
  await fireEvent.change(el)
}

afterEach(() => {
  cleanup()
  profileStore.set(undefined as never)
})

describe('Field time', () => {
  it('shows 14:00 in the 24h format', () => {
    setFormat('24h')
    const { container } = render(Field, { type: 'time', value: '14:00' })
    expect(input(container).value).toBe('14:00')
  })

  it('shows 2:00 PM for 14:00 in the 12h format', () => {
    setFormat('12h')
    const { container } = render(Field, { type: 'time', value: '14:00' })
    expect(input(container).value).toBe('2:00 PM')
  })

  it('shows 12:00 AM for midnight in the 12h format', () => {
    setFormat('12h')
    const { container } = render(Field, { type: 'time', value: '00:00' })
    expect(input(container).value).toBe('12:00 AM')
  })

  it('keeps the evening when 8 is typed over an afternoon time in 12h', async () => {
    setFormat('12h')
    const onchange = vi.fn()
    const { container } = render(Field, { type: 'time', value: '14:00', onchange })
    await type(input(container), '8')
    expect(onchange).toHaveBeenCalledTimes(1)
    expect(input(container).value).toBe('8:00 PM')
  })

  it('reads 4:30 pm as 16:30 in 12h', async () => {
    setFormat('12h')
    const seen: string[] = []
    const { container } = render(Field, { type: 'time', value: '09:00', onchange: (e: Event) => seen.push((e.currentTarget as HTMLInputElement).value) })
    await type(input(container), '4:30 pm')
    expect(seen).toEqual(['16:30'])
    expect(input(container).value).toBe('4:30 PM')
  })

  it('reads 0930 as 09:30 in 24h', async () => {
    setFormat('24h')
    const seen: string[] = []
    const { container } = render(Field, { type: 'time', value: '14:00', onchange: (e: Event) => seen.push((e.currentTarget as HTMLInputElement).value) })
    await type(input(container), '0930')
    expect(seen).toEqual(['09:30'])
    expect(input(container).value).toBe('09:30')
  })

  it('restores the display and stays silent on text that is not a time', async () => {
    setFormat('12h')
    const onchange = vi.fn()
    const { container } = render(Field, { type: 'time', value: '14:00', onchange })
    await type(input(container), 'banana')
    expect(onchange).not.toHaveBeenCalled()
    expect(input(container).value).toBe('2:00 PM')
  })

  it('hands onchange an HH:mm value in 12h and shows the formatted time afterwards', async () => {
    setFormat('12h')
    const seen: string[] = []
    const { container } = render(Field, { type: 'time', value: '09:00', onchange: (e: Event) => seen.push((e.currentTarget as HTMLInputElement).value) })
    await type(input(container), '11:15 pm')
    expect(seen).toEqual(['23:15'])
    expect(input(container).value).toBe('11:15 PM')
  })

  it('leaves a text Field as a plain input', async () => {
    setFormat('12h')
    const onchange = vi.fn()
    const { container } = render(Field, { type: 'text', value: 'hello', onchange })
    expect(input(container).value).toBe('hello')
    await type(input(container), '8')
    expect(onchange).toHaveBeenCalledTimes(1)
    expect(input(container).value).toBe('8')
  })
})
