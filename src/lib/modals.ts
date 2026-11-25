import { writable } from 'svelte/store'
import { openDialog } from '$lib/dialog'
import { t } from '$lib/i18n.svelte'
import { putAccountUsed } from '$lib/tauri/providers'
import { updatePresence, type UserPresence } from '$lib/tauri/presence'
import type {
  ChannelBrowserModalData,
  DiscussModalData,
  EmailComposeModalData,
  ImageModalData,
  SearchModalData,
  ShortcutsModalData,
  StatusModalData,
  ImageUploadModalData
} from './types'

export type ModalData = SearchModalData | ImageModalData | ImageUploadModalData | EmailComposeModalData | DiscussModalData | StatusModalData | ShortcutsModalData | ChannelBrowserModalData

export interface StatusResult {
  user_id: string
  presence: Partial<UserPresence>
}

export interface MediaPreview {
  source: string
  name: string
  mime: string
}

export const mediaPreview = writable<MediaPreview | null>(null)

export const IMAGE_SHARE = 0.85

export function imageWindow(width: number | undefined, height: number | undefined, screen: { width: number; height: number }): { width: number; height: number } {
  const maxWidth = Math.round(screen.width * IMAGE_SHARE)
  const maxHeight = Math.round(screen.height * IMAGE_SHARE)
  if (!width || !height) return { width: Math.min(960, maxWidth), height: Math.min(720, maxHeight) }
  const scale = Math.min(1, maxWidth / width, maxHeight / height)
  return { width: Math.max(320, Math.round(width * scale)), height: Math.max(240, Math.round(height * scale)) }
}

export async function modalsShow(data: ModalData): Promise<void> {
  if ('query' in data) {
    await openDialog('search', { query: data.query, conversation_id: data.conversation_id ?? null, group_id: data.group_id ?? null }, { width: Math.min(736, Math.round(screen.availWidth * 0.92)), height: 560, label: t('modals.palette') })
    return
  }
  if ('shortcuts' in data) {
    await openDialog('shortcuts', {}, { width: 544, height: 600, label: t('modals.command.shortcuts') })
    return
  }
  if ('browseChannels' in data) {
    await openDialog('channel-browser', {}, { width: 608, height: 560, label: t('modals.channels.title') })
    return
  }
  if ('source' in data) {
    mediaPreview.set({ source: data.source, name: data.alt ?? '', mime: data.mime ?? '' })
    return
  }
  if ('currentImage' in data || 'newImage' in data) {
    const picked = await openDialog<{ image: string | null }>('image-upload', { currentImage: data.currentImage ?? null, title: data.title ?? null, library: !!data.library, resettable: !!data.resettable }, { width: 480, height: 560, label: data.title ?? t('modals.avatar.title') })
    if (picked) data.onpick?.(picked.image)
    return
  }
  if ('mode' in data) {
    const { original_message, ...rest } = data
    await openDialog('email-compose', { ...rest, conversation_id: data.conversation_id ?? original_message?.conversation_id ?? null, original_message_id: original_message?.id ?? null }, { width: 704, height: 680, label: t('modals.compose.label') })
    return
  }
  if ('message' in data) {
    await openDialog('discuss', { message_id: data.message.id, conversation_id: data.conversation_id }, { width: 640, height: 560, label: t('modals.discuss.label') })
    return
  }
  if ('initial_emoji' in data || 'initial_text' in data) {
    const status = await openDialog<StatusResult>('set-status', { initial_emoji: data.initial_emoji ?? '', initial_text: data.initial_text ?? '', provider_id: data.provider_id ?? null }, { width: 416, height: 540, label: t('modals.status.setTitle') })
    if (!status) return
    updatePresence(status.user_id, status.presence)
    putAccountUsed(data.provider_id)
  }
}
