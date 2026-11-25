import type { Component } from 'svelte'

<<<<<<< HEAD
export type DialogName = 'add-account' | 'event-create' | 'event-detail' | 'search' | 'shortcuts' | 'channel-browser' | 'discuss' | 'email-compose' | 'forward' | 'image-upload' | 'new-chat' | 'set-status' | 'icon-picker' | 'emoji-picker' | 'gif-picker' | 'tag-editor' | 'chat-dialog' | 'identity-add' | 'stats-sender' | 'group-editor' | 'inbox-editor' | 'origin-editor' | 'play' | 'prompt-editor' | 'expectation-editor' | 'case-picker' | 'case-rule' | 'content-picker' | 'content-import' | 'speech-models'
=======
export type DialogName = 'add-account' | 'event-create' | 'event-detail' | 'search' | 'shortcuts' | 'channel-browser' | 'discuss' | 'email-compose' | 'forward' | 'image-upload' | 'new-chat' | 'set-status' | 'icon-picker' | 'emoji-picker' | 'gif-picker' | 'tag-editor' | 'chat-dialog' | 'identity-add' | 'stats-sender' | 'group-editor' | 'inbox-editor' | 'origin-editor' | 'organise' | 'play' | 'prompt-editor' | 'expectation-editor' | 'case-picker' | 'case-rule' | 'content-picker' | 'content-import'
>>>>>>> main

export const DIALOGS: Record<DialogName, () => Promise<{ default: Component<never> }>> = {
  'add-account': () => import('$lib/components/settings/AddAccount.svelte') as Promise<{ default: Component<never> }>,
  'icon-picker': () => import('$lib/components/ui/IconPicker.svelte') as Promise<{ default: Component<never> }>,
  'emoji-picker': () => import('$lib/components/EmojiPicker.svelte') as Promise<{ default: Component<never> }>,
  'gif-picker': () => import('$lib/components/conversation/GifPicker.svelte') as Promise<{ default: Component<never> }>,
  'tag-editor': () => import('$lib/components/ui/TagEditor.svelte') as Promise<{ default: Component<never> }>,
  'chat-dialog': () => import('$lib/components/conversation/ChatDialog.svelte') as Promise<{ default: Component<never> }>,
  'identity-add': () => import('$lib/components/conversation/details/Identities.svelte') as Promise<{ default: Component<never> }>,
  'stats-sender': () => import('$lib/components/stats/SenderSheet.svelte') as Promise<{ default: Component<never> }>,
  'event-create': () => import('$lib/components/calendar/CreateEventModal.svelte') as Promise<{ default: Component<never> }>,
  'event-detail': () => import('$lib/components/calendar/EventDetailModal.svelte') as Promise<{ default: Component<never> }>,
  search: () => import('$lib/components/modals/SearchModal.svelte') as Promise<{ default: Component<never> }>,
  shortcuts: () => import('$lib/components/modals/ShortcutsModal.svelte') as Promise<{ default: Component<never> }>,
  'channel-browser': () => import('$lib/components/modals/ChannelBrowserModal.svelte') as Promise<{ default: Component<never> }>,
  discuss: () => import('$lib/components/modals/DiscussModal.svelte') as Promise<{ default: Component<never> }>,
  'email-compose': () => import('$lib/components/modals/EmailComposeModal.svelte') as Promise<{ default: Component<never> }>,
  forward: () => import('$lib/components/modals/ForwardModal.svelte') as Promise<{ default: Component<never> }>,
  'image-upload': () => import('$lib/components/modals/ImageUploadModal.svelte') as Promise<{ default: Component<never> }>,
  'new-chat': () => import('$lib/components/modals/NewChatModal.svelte') as Promise<{ default: Component<never> }>,
  'set-status': () => import('$lib/components/modals/SetStatusModal.svelte') as Promise<{ default: Component<never> }>,
  'group-editor': () => import('$lib/components/settings/GroupEditor.svelte') as Promise<{ default: Component<never> }>,
  'inbox-editor': () => import('$lib/components/settings/InboxEditor.svelte') as Promise<{ default: Component<never> }>,
  'origin-editor': () => import('$lib/components/settings/OriginEditor.svelte') as Promise<{ default: Component<never> }>,
  organise: () => import('$lib/components/settings/OrganiseDialog.svelte') as Promise<{ default: Component<never> }>,
  play: () => import('$lib/components/actions/PlayPanel.svelte') as Promise<{ default: Component<never> }>,
  'prompt-editor': () => import('$lib/components/actions/PromptEditor.svelte') as Promise<{ default: Component<never> }>,
  'expectation-editor': () => import('$lib/components/cases/ExpectationEditor.svelte') as Promise<{ default: Component<never> }>,
  'case-picker': () => import('$lib/components/cases/CasePicker.svelte') as Promise<{ default: Component<never> }>,
  'case-rule': () => import('$lib/components/cases/CaseRuleEditor.svelte') as Promise<{ default: Component<never> }>,
  'content-picker': () => import('$lib/components/content/ContentPicker.svelte') as Promise<{ default: Component<never> }>,
  'content-import': () => import('$lib/components/content/ContentImport.svelte') as Promise<{ default: Component<never> }>,
  'speech-models': () => import('$lib/components/settings/SpeechModels.svelte') as Promise<{ default: Component<never> }>
}

export function dialogComponent(name: string): (() => Promise<{ default: Component<never> }>) | null {
  return name in DIALOGS ? DIALOGS[name as DialogName] : null
}
