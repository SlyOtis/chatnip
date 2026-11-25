export interface PointerDragHandlers {
  onmove: (event: PointerEvent) => void
  onend: (event: PointerEvent, overGraph: boolean) => void
}

const THRESHOLD = 6

export function pointerDrag(event: PointerEvent, handlers: PointerDragHandlers) {
  if (event.button !== 0) return
  const start = { x: event.clientX, y: event.clientY }
  let started = false
  const move = (e: PointerEvent) => {
    if (!started && Math.hypot(e.clientX - start.x, e.clientY - start.y) < THRESHOLD) return
    started = true
    handlers.onmove(e)
  }
  const up = (e: PointerEvent) => {
    window.removeEventListener('pointermove', move)
    window.removeEventListener('pointerup', up)
    if (!started) return
    handlers.onend(e, !!document.elementFromPoint(e.clientX, e.clientY)?.closest('.action-graph'))
  }
  window.addEventListener('pointermove', move)
  window.addEventListener('pointerup', up)
}
