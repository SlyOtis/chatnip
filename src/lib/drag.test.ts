import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { pointerDrag } from './drag'

function pointer(type: string, x: number, y: number, button = 0) {
  return new MouseEvent(type, { clientX: x, clientY: y, button }) as unknown as PointerEvent
}

describe('pointer drag', () => {
  const onmove = vi.fn()
  const onend = vi.fn()
  const handlers = { onmove, onend }

  beforeEach(() => {
    onmove.mockReset()
    onend.mockReset()
    document.elementFromPoint = vi.fn(() => null)
  })

  afterEach(() => {
    window.dispatchEvent(pointer('pointerup', 0, 0))
  })

  it('does nothing until the pointer has moved 6 px', () => {
    pointerDrag(pointer('pointerdown', 100, 100), handlers)
    window.dispatchEvent(pointer('pointermove', 103, 104))
    window.dispatchEvent(pointer('pointerup', 103, 104))
    expect(onmove).not.toHaveBeenCalled()
    expect(onend).not.toHaveBeenCalled()
  })

  it('moves and ends once the threshold is crossed, over the graph', () => {
    const graph = document.createElement('div')
    graph.className = 'action-graph'
    const inner = document.createElement('span')
    graph.appendChild(inner)
    document.elementFromPoint = vi.fn(() => inner)
    pointerDrag(pointer('pointerdown', 100, 100), handlers)
    window.dispatchEvent(pointer('pointermove', 110, 100))
    window.dispatchEvent(pointer('pointermove', 300, 200))
    window.dispatchEvent(pointer('pointerup', 300, 200))
    expect(onmove).toHaveBeenCalledTimes(2)
    expect(onend).toHaveBeenCalledTimes(1)
    expect(onend.mock.calls[0][1]).toBe(true)
    expect(document.elementFromPoint).toHaveBeenCalledWith(300, 200)
  })

  it('ends outside the graph when the release is elsewhere', () => {
    document.elementFromPoint = vi.fn(() => document.body)
    pointerDrag(pointer('pointerdown', 100, 100), handlers)
    window.dispatchEvent(pointer('pointermove', 150, 100))
    window.dispatchEvent(pointer('pointerup', 150, 100))
    expect(onend).toHaveBeenCalledTimes(1)
    expect(onend.mock.calls[0][1]).toBe(false)
  })

  it('ends outside the graph when nothing is under the pointer', () => {
    pointerDrag(pointer('pointerdown', 100, 100), handlers)
    window.dispatchEvent(pointer('pointermove', 150, 100))
    window.dispatchEvent(pointer('pointerup', 150, 100))
    expect(onend.mock.calls[0][1]).toBe(false)
  })

  it('ignores a button other than the left', () => {
    pointerDrag(pointer('pointerdown', 100, 100, 2), handlers)
    window.dispatchEvent(pointer('pointermove', 200, 200))
    window.dispatchEvent(pointer('pointerup', 200, 200))
    expect(onmove).not.toHaveBeenCalled()
    expect(onend).not.toHaveBeenCalled()
  })

  it('removes its listeners after the release', () => {
    pointerDrag(pointer('pointerdown', 100, 100), handlers)
    window.dispatchEvent(pointer('pointermove', 150, 100))
    window.dispatchEvent(pointer('pointerup', 150, 100))
    onmove.mockClear()
    onend.mockClear()
    window.dispatchEvent(pointer('pointermove', 400, 400))
    window.dispatchEvent(pointer('pointerup', 400, 400))
    expect(onmove).not.toHaveBeenCalled()
    expect(onend).not.toHaveBeenCalled()
  })

  it('removes its listeners after a release that never crossed the threshold', () => {
    pointerDrag(pointer('pointerdown', 100, 100), handlers)
    window.dispatchEvent(pointer('pointerup', 100, 100))
    window.dispatchEvent(pointer('pointermove', 400, 400))
    expect(onmove).not.toHaveBeenCalled()
  })
})
