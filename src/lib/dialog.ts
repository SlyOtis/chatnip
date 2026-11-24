import { emitTo, listen, type UnlistenFn } from '@tauri-apps/api/event'
import { getCurrentWindow, LogicalPosition, LogicalSize } from '@tauri-apps/api/window'
import { WebviewWindow } from '@tauri-apps/api/webviewWindow'

export const DIALOG_PREFIX = 'dialog-'
export const RESULT_EVENT = 'dialog-result'
export const INTENT_EVENT = 'dialog-intent'
export const MAIN_LABEL = 'main'

export interface DialogOptions {
  width: number
  height: number
  label: string
}

export interface DialogPayload<P> {
  name: string
  props: P
  opener: string
}

export interface DialogResult<R> {
  label: string
  result: R | null
}

export type DialogIntent = { kind: 'goto'; path: string } | { kind: 'view'; view: string } | { kind: 'tag'; tag_id: string } | { kind: 'details' }

const openDialogs = new Map<string, WebviewWindow>()

export function isDialogWindow(label = currentLabel()): boolean {
  return label.startsWith(DIALOG_PREFIX)
}

export function currentLabel(): string {
  try {
    return getCurrentWindow().label
  } catch {
    return MAIN_LABEL
  }
}

function encode(value: unknown): string {
  const bytes = new TextEncoder().encode(JSON.stringify(value))
  let binary = ''
  for (const byte of bytes) binary += String.fromCharCode(byte)
  return encodeURIComponent(btoa(binary))
}

function decode<T>(hash: string): T | null {
  try {
    const binary = atob(decodeURIComponent(hash.replace(/^#/, '')))
    const bytes = Uint8Array.from(binary, (char) => char.charCodeAt(0))
    return JSON.parse(new TextDecoder().decode(bytes)) as T
  } catch {
    return null
  }
}

export function dialogPayload<P>(hash = typeof location === 'undefined' ? '' : location.hash): DialogPayload<P> {
  return decode<DialogPayload<P>>(hash) ?? { name: '', props: {} as P, opener: MAIN_LABEL }
}

export function dialogProps<P>(): P {
  return dialogPayload<P>().props
}

export function dialogOpen(): boolean {
  return openDialogs.size > 0
}

export async function openDialog<R = unknown, P = Record<string, unknown>>(name: string, props: P, options: DialogOptions): Promise<R | null> {
  const opener = getCurrentWindow()
  const label = `${DIALOG_PREFIX}${crypto.randomUUID().slice(0, 8)}`
  const [position, size, scale] = await Promise.all([opener.outerPosition(), opener.outerSize(), opener.scaleFactor()])
  const x = Math.round(position.x / scale + (size.width / scale - options.width) / 2)
  const y = Math.round(position.y / scale + (size.height / scale - options.height) / 2)
  const window = new WebviewWindow(label, {
    url: `/dialog/${name}#${encode({ name, props, opener: opener.label })}`,
    parent: isDialogWindow(opener.label) ? MAIN_LABEL : opener,
    title: options.label,
    width: options.width,
    height: options.height,
    x,
    y,
    decorations: false,
    transparent: true,
    shadow: true,
    resizable: true,
    minimizable: false,
    maximizable: false,
    skipTaskbar: true,
    visible: false
  })
  openDialogs.set(label, window)
  return new Promise<R | null>((resolve) => {
    let settled = false
    let unlisten: UnlistenFn | undefined
    const finish = (result: R | null) => {
      if (settled) return
      settled = true
      openDialogs.delete(label)
      unlisten?.()
      resolve(result)
    }
    listen<DialogResult<R>>(RESULT_EVENT, (event) => {
      if (event.payload.label === label) finish(event.payload.result)
    }).then((off) => {
      unlisten = off
      if (settled) off()
    })
    window.once('tauri://destroyed', () => finish(null))
    window.once('tauri://error', () => finish(null))
  })
}

export async function closeDialog<R = unknown>(result: R | null = null): Promise<void> {
  const current = getCurrentWindow()
  const { opener } = dialogPayload()
  await emitTo(opener, RESULT_EVENT, { label: current.label, result } satisfies DialogResult<R>).catch(() => {})
  await current.close().catch(() => current.destroy())
}

export async function showDialog(): Promise<void> {
  const current = getCurrentWindow()
  await current.show().catch(() => {})
  await current.setFocus().catch(() => {})
}

export async function fitDialog(width: number, height: number, maxHeight: number): Promise<void> {
  const current = getCurrentWindow()
  await current.setSize(new LogicalSize(Math.round(width), Math.round(Math.min(height, maxHeight)))).catch(() => {})
}

export async function placeDialog(x: number, y: number): Promise<void> {
  await getCurrentWindow().setPosition(new LogicalPosition(Math.round(x), Math.round(y))).catch(() => {})
}

export async function navigateMain(intent: DialogIntent): Promise<void> {
  const { opener } = dialogPayload()
  await emitTo(opener === MAIN_LABEL || !opener ? MAIN_LABEL : opener, INTENT_EVENT, intent).catch(() => {})
  await emitTo(MAIN_LABEL, INTENT_EVENT, intent).catch(() => {})
}

export function watchIntents(handle: (intent: DialogIntent) => void): () => void {
  let off: UnlistenFn | undefined
  listen<DialogIntent>(INTENT_EVENT, (event) => handle(event.payload)).then((unlisten) => (off = unlisten))
  return () => off?.()
}
