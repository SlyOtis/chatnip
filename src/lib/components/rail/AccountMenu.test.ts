import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { cleanup, render, screen, waitFor } from '@testing-library/svelte'
import { invoke } from '@tauri-apps/api/core'
import { goto } from '$app/navigation'
import AccountMenu from './AccountMenu.svelte'
import { providersStore, putAccountUsed } from '$lib/tauri/providers'
import type { Provider } from '$lib/tauri/types'

vi.mock('$app/navigation', () => ({ goto: vi.fn() }))

function provider(id: string, name: string, display: string, extra: Partial<Provider> = {}): Provider {
  return {
    id,
    name,
    provider_type: 'microsoft',
    external_id: null,
    is_connected: true,
    missing_scopes: [],
    capabilities: { supports_presence: true },
    account: { user_id: `u-${id}`, display_name: display, email: null, avatar_url: null, avatar_data: null },
    last_used_at: null,
    ...extra
  } as unknown as Provider
}

const work = provider('work', 'Northwind', 'Milo Oakes', { last_used_at: '2026-10-14T08:00:00Z' })
const slack = provider('slack', 'Acme', 'milo.o', { provider_type: 'slack', last_used_at: '2026-10-15T08:00:00Z' })
const mail = provider('mail', 'milo@mail.no', 'Milo', { provider_type: 'imap', capabilities: { supports_presence: false } as Provider['capabilities'], missing_scopes: ['Mail.Send'] })

beforeEach(() => {
  providersStore.set({ is_loading: false, data: [work, slack, mail] })
  vi.mocked(invoke).mockImplementation((cmd: string) => Promise.reject(new Error(cmd)))
})

afterEach(() => {
  cleanup()
  vi.mocked(invoke).mockReset()
  vi.mocked(goto).mockReset()
})

describe('the sidebar account', () => {
  it('shows the account used last with its own name', () => {
    render(AccountMenu)
    expect(screen.getByTestId('rail-account-name')).toHaveTextContent('milo.o')
  })

  it('follows the account acted through as it changes', async () => {
    render(AccountMenu)
    putAccountUsed('work', '2026-10-16T08:00:00Z')
    await waitFor(() => expect(screen.getByTestId('rail-account-name')).toHaveTextContent('Milo Oakes'))
  })
})
