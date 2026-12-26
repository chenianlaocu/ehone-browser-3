import { describe, it, expect, vi, beforeEach, afterEach } from 'vitest'
import { render, screen, fireEvent, waitFor, act, cleanup } from '@testing-library/react'
import App from '../App'
import { InternalPage } from '../pages/InternalPage'
import { DEFAULT_SHORTCUTS } from '../lib/shortcuts'

type AnyFn = (...args: any[]) => any
const h = vi.hoisted(() => ({
  calls: [] as string[], all: [] as any[], invokeHandler: null as AnyFn | null, listenHandler: null as AnyFn | null,
}))
vi.mock('@tauri-apps/api/core', () => ({
  invoke: (cmd: string, args?: any) => {
    h.calls.push('invoke:' + cmd); h.all.push({ cmd, args })
    return h.invokeHandler ? h.invokeHandler(cmd, args) : Promise.reject(new Error('no handler: ' + cmd))
  },
}))
vi.mock('@tauri-apps/api/event', () => ({
  listen: (name: string, cb: AnyFn) => {
    h.calls.push('listen:' + name)
    return h.listenHandler ? h.listenHandler(name, cb) : Promise.resolve(() => {})
  },
}))

const tab = (id: number, over: any = {}) => ({
  id, index: id - 1, kind: 'newtab', page: null, url: '', title: '新标签页', loading: false,
  canGoBack: false, canGoForward: false, private: false, favicon: null, pinned: false, muted: false, zoom: 1.05, ...over,
})
const snap = (tabs: any[], active: number | null = tabs[0]?.id ?? null, settings: any = {}) => ({
  tabs, active, windowId: 1, runtimeVersion: '159.0.4402.72', theme: 'light', fullscreen: false, findNative: true,
  settings: { intro_completed: true, show_bookmark_bar: true, font_size: 14, ...settings },
})
const ev = (name: string, payload: any) => act(async () => { for (const cb of listeners.get(name) ?? []) cb({ payload }) })
const listeners = new Map<string, AnyFn[]>()
const capture = () => {
  h.listenHandler = async (name: string, cb: AnyFn) => { const a = listeners.get(name) ?? []; a.push(cb); listeners.set(name, a); return () => {} }
}

beforeEach(() => {
  h.calls.length = 0; h.all.length = 0; h.invokeHandler = null; h.listenHandler = null; listeners.clear()
})
afterEach(() => { cleanup(); vi.useRealTimers() })

describe('S3 review: bookmark bar sync and context menu', () => {
  const bookmarks = [{ id: 7, title: 'Bookmark One', url: 'https://b1.test' }]
  const setup = (over: Record<string, AnyFn> = {}) => {
    capture()
    h.invokeHandler = async (cmd: string) => {
      if (cmd === 'browser_snapshot') return snap([tab(1, { kind: 'web', url: 'https://b1.test', title: 'Page' })])
      if (cmd === 'bookmark_bar_items') return bookmarks
      if (cmd === 'bookmark_update') return 1
      if (cmd === 'bookmark_delete') return 1
      if (cmd === 'bookmark_toggle_current') return true
      return over[cmd] ? over[cmd](cmd) : undefined
    }
  }
  it('shows bookmark-specific items and edits via bookmark_update', async () => {
    setup(); render(<App />)
    await waitFor(() => expect(screen.getByText('Bookmark One')).toBeTruthy())
    fireEvent.contextMenu(screen.getByText('Bookmark One'))
    await waitFor(() => expect(screen.getByTestId('context-menu')).toBeTruthy())
    expect(screen.getByText('在新标签页中打开')).toBeTruthy()
    expect(screen.getByText('复制链接地址')).toBeTruthy()
    expect(screen.getByText('移除收藏')).toBeTruthy()
    fireEvent.click(screen.getByText('编辑收藏'))
    const title = screen.getByTestId('bookmark-edit-title') as HTMLInputElement
    fireEvent.change(title, { target: { value: 'Bookmark Edited' } })
    fireEvent.click(screen.getByTestId('bookmark-edit-save'))
    await waitFor(() => expect(h.all.some((c) => c.cmd === 'bookmark_update')).toBe(true))
    expect(h.all.find((c) => c.cmd === 'bookmark_update').args).toEqual({ id: 7, title: 'Bookmark Edited', url: 'https://b1.test', folder: '' })
  })
  it('copies URL, opens in a new tab, and removes bookmark', async () => {
    setup(); render(<App />)
    await waitFor(() => expect(screen.getByText('Bookmark One')).toBeTruthy())
    fireEvent.contextMenu(screen.getByText('Bookmark One')); fireEvent.click(await screen.findByText('复制链接地址'))
    await waitFor(() => expect(h.all.find((c) => c.cmd === 'clipboard_write')?.args).toEqual({ text: 'https://b1.test' }))
    fireEvent.contextMenu(screen.getByText('Bookmark One')); fireEvent.click(await screen.findByText('在新标签页中打开'))
    await waitFor(() => expect(h.all.find((c) => c.cmd === 'tabs_create')?.args).toEqual({ url: 'https://b1.test', background: false }))
    fireEvent.contextMenu(screen.getByText('Bookmark One')); fireEvent.click(await screen.findByText('移除收藏'))
    await waitFor(() => expect(h.all.find((c) => c.cmd === 'bookmark_delete')?.args).toEqual({ id: 7 }))
  })
  it('refreshes the bookmark bar immediately after toggling the star', async () => {
    capture(); let n = 0
    h.invokeHandler = async (cmd: string) => {
      if (cmd === 'browser_snapshot') return snap([tab(1, { kind: 'web', url: 'https://new.test', title: 'New' })])
      if (cmd === 'bookmark_bar_items') { n++; return n === 1 ? [] : [{ id: 9, title: 'Fresh Bookmark', url: 'https://new.test' }] }
      if (cmd === 'bookmark_toggle_current') return true
      return undefined
    }
    render(<App />)
    await waitFor(() => expect(screen.getByText('暂无收藏')).toBeTruthy())
    fireEvent.click(screen.getByTestId('bookmark-star'))
    await waitFor(() => expect(screen.getByText('Fresh Bookmark')).toBeTruthy())
    expect(n).toBeGreaterThanOrEqual(2)
  })
})

describe('S3 review: complete shortcut actions and modal flows', () => {
  const setup = () => {
    capture()
    h.invokeHandler = async (cmd: string) => {
      if (cmd === 'browser_snapshot') return snap([tab(1, { title: 'Alpha', kind: 'web', url: 'https://a.test' }), tab(2, { title: '设置', kind: 'internal', page: 'settings', url: 'ehone://settings' })])
      if (cmd === 'clear_browsing_data') return { history: 1, downloads: 0, profile: true }
      if (cmd === 'tabs_create_private') return 3
      return undefined
    }
  }
  it('Ctrl+Shift+N opens a real private tab command', async () => {
    setup(); render(<App />); await waitFor(() => expect(screen.getByTestId('tab-1')).toBeTruthy())
    fireEvent.keyDown(window, { key: 'n', ctrlKey: true, shiftKey: true })
    await waitFor(() => expect(h.all.find((c) => c.cmd === 'tabs_create_private')?.args).toEqual({ background: false }))
  })
  it('Ctrl+Shift+Delete opens the clear-data dialog and invokes clear_browsing_data', async () => {
    setup(); render(<App />); await waitFor(() => expect(screen.getByTestId('tab-1')).toBeTruthy())
    fireEvent.keyDown(window, { key: 'Delete', ctrlKey: true, shiftKey: true })
    await waitFor(() => expect(screen.getByTestId('clear-data-modal')).toBeTruthy())
    fireEvent.click(screen.getByTestId('clear-confirm'))
    await waitFor(() => expect(h.all.find((c) => c.cmd === 'clear_browsing_data')?.args).toEqual({ history: true, downloads: true, cache: true, cookies: true }))
    await waitFor(() => expect(screen.queryByTestId('clear-data-modal')).toBeNull())
  })
  it('Ctrl+Shift+A opens real tab search and Enter activates the first match', async () => {
    setup(); render(<App />); await waitFor(() => expect(screen.getByTestId('tab-1')).toBeTruthy())
    fireEvent.keyDown(window, { key: 'A', ctrlKey: true, shiftKey: true })
    const input = await screen.findByTestId('tab-search-input')
    fireEvent.change(input, { target: { value: '设置' } })
    fireEvent.keyDown(input, { key: 'Enter' })
    await waitFor(() => expect(h.all.find((c) => c.cmd === 'tabs_activate')?.args).toEqual({ id: 2 }))
    expect(screen.queryByTestId('tab-search-modal')).toBeNull()
  })
})

describe('S3 review: real-page find wiring', () => {
  it('Ctrl+F on a web tab drives WebView2 find commands and count events', async () => {
    capture()
    h.invokeHandler = async (cmd: string) => {
      if (cmd === 'browser_snapshot') return snap([tab(1, { kind: 'web', url: 'https://a.test', title: 'A' })])
      if (cmd === 'find_start') return true
      return undefined
    }
    render(<App />); await waitFor(() => expect(screen.getByTestId('tab-1')).toBeTruthy())
    fireEvent.keyDown(window, { key: 'f', ctrlKey: true })
    const input = await screen.findByTestId('find-input')
    fireEvent.change(input, { target: { value: 'hello' } })
    await waitFor(() => expect(h.all.some((c) => c.cmd === 'find_start' && c.args.query === 'hello' && c.args.caseSensitive === false)).toBe(true))
    await ev('find://result', { tabId: 1, active: 1, total: 3 })
    await waitFor(() => expect(screen.getByTestId('find-count').textContent).toBe('1/3'))
    await ev('find://result', { tabId: 1, active: 2, total: 3 })
    await waitFor(() => expect(screen.getByTestId('find-count').textContent).toBe('2/3'))
    fireEvent.click(screen.getByTestId('find-next'))
    await waitFor(() => expect(h.calls).toContain('invoke:find_next'))
    fireEvent.click(screen.getByTestId('find-prev'))
    await waitFor(() => expect(h.calls).toContain('invoke:find_prev'))
    fireEvent.click(screen.getByTestId('find-case'))
    await waitFor(() => expect(h.all.some((c) => c.cmd === 'find_start' && c.args.query === 'hello' && c.args.caseSensitive === true)).toBe(true))
    fireEvent.click(screen.getByTestId('find-clear'))
    await waitFor(() => expect(h.all.some((c) => c.cmd === 'find_start' && c.args.query === '')).toBe(true))
    fireEvent.click(screen.getByTestId('find-close'))
    await waitFor(() => expect(h.calls).toContain('invoke:find_stop'))
    expect(screen.queryByTestId('find-bar')).toBeNull()
    expect(h.all.filter((c) => c.cmd === 'set_findbar_visible').map((c) => c.args.visible)).toContain(false)
  })

  it('shifts content for the find bar and finds inside shell-rendered pages', async () => {
    capture()
    h.invokeHandler = async (cmd: string) => { if (cmd === 'browser_snapshot') return snap([tab(1)]); return undefined }
    render(<App />); await waitFor(() => expect(screen.getByTestId('newtab-page')).toBeTruthy())
    const content = document.querySelector('.eh-content') as HTMLElement
    expect(content.style.top).toBe('118px')
    fireEvent.keyDown(window, { key: 'f', ctrlKey: true })
    const input = await screen.findByTestId('find-input')
    expect(content.style.top).toBe('162px')
    fireEvent.change(input, { target: { value: '设置' } })
    await waitFor(() => expect(screen.getByTestId('find-count').textContent).not.toBe('0/0'))
    expect(h.all.some((c) => c.cmd === 'find_start' && c.args.query === '设置')).toBe(false)
    expect(screen.getByTestId('find-bar').style.top).toBe('120px')
  })

  it('shows an explicit error when the Runtime lacks native Find', async () => {
    capture()
    h.invokeHandler = async (cmd: string) => {
      if (cmd === 'browser_snapshot') return { ...snap([tab(1, { kind: 'web', url: 'https://a.test' })]), findNative: false }
      return undefined
    }
    render(<App />); await waitFor(() => expect(screen.getByTestId('tab-1')).toBeTruthy())
    fireEvent.keyDown(window, { key: 'f', ctrlKey: true })
    await waitFor(() => expect(screen.getByTestId('find-error').textContent).toContain('不支持原生页内查找'))
  })
})

describe('S3 review: WebView2 accelerator route + normalized shortcuts', () => {
  it('routes browser://accelerator events to the same action dispatcher', async () => {
    capture()
    h.invokeHandler = async (cmd: string) => { if (cmd === 'browser_snapshot') return snap([tab(1, { kind: 'web', url: 'https://a.test', title: 'A' })]); return undefined }
    render(<App />); await waitFor(() => expect(screen.getByTestId('tab-1')).toBeTruthy())
    await ev('browser://accelerator', { action: 'new_tab', tabId: 1 })
    await waitFor(() => expect(h.calls).toContain('invoke:tabs_create'))
    await ev('browser://accelerator', { action: 'find', tabId: 1 })
    await waitFor(() => expect(screen.getByTestId('find-bar')).toBeTruthy())
  })
  it('normalizes a mixed-case shortcut returned by shortcuts_effective', async () => {
    capture()
    h.invokeHandler = async (cmd: string) => {
      if (cmd === 'browser_snapshot') return snap([tab(1, { kind: 'web', url: 'https://a.test', title: 'A' })])
      if (cmd === 'shortcuts_effective') return { find: 'alt+f' }
      return undefined
    }
    render(<App />)
    await waitFor(() => expect(h.calls).toContain('invoke:shortcuts_effective'))
    await act(async () => { for (let i = 0; i < 6; i++) await Promise.resolve() })
    fireEvent.keyDown(window, { key: 'f', altKey: true })
    await waitFor(() => expect(screen.getByTestId('find-bar')).toBeTruthy())
  })
  it('keeps reserved F11 as fullscreen', async () => {
    capture()
    h.invokeHandler = async (cmd: string) => { if (cmd === 'browser_snapshot') return snap([tab(1)]); return undefined }
    render(<App />); await waitFor(() => expect(screen.getByTestId('tab-1')).toBeTruthy())
    fireEvent.keyDown(window, { key: 'F11' })
    await waitFor(() => expect(h.calls).toContain('invoke:window_toggle_fullscreen'))
  })
})

describe('S3 review: scheduled theme boundary', () => {
  it('re-resolves at the local schedule boundary without another user action', async () => {
    vi.useFakeTimers(); vi.setSystemTime(new Date(2026, 0, 1, 19, 59, 59, 900))
    capture()
    h.invokeHandler = async (cmd: string) => {
      if (cmd === 'browser_snapshot') return snap([tab(1)], 1, { theme_mode: 'schedule', theme_schedule_start: '20:00', theme_schedule_end: '07:00' })
      if (cmd === 'theme_resolved') return new Date().getHours() >= 20 ? 'dark' : 'light'
      return undefined
    }
    render(<App />)
    await act(async () => { for (let i = 0; i < 20; i++) await Promise.resolve() })
    expect(document.documentElement.getAttribute('data-theme')).toBe('light')
    await act(async () => { await vi.advanceTimersByTimeAsync(600); for (let i = 0; i < 20; i++) await Promise.resolve() })
    expect(document.documentElement.getAttribute('data-theme')).toBe('dark')
  })
})

describe('S3 review: shortcut recorder and internal page live refresh', () => {
  const settingsData = (shortcuts: any = DEFAULT_SHORTCUTS) => ({
    page: 'settings', runtimeVersion: '159.0.4402.72',
    settings: { theme_mode: 'system', search_engine: 'bing', homepage: '', default_zoom: 1.05, shortcuts },
  })
  it('records a chord and saves canonical shortcuts after backend validation', async () => {
    h.invokeHandler = async (cmd: string) => {
      if (cmd === 'internal_snapshot') return settingsData()
      if (cmd === 'shortcuts_check') return { valid: true, messages: [] }
      if (cmd === 'settings_set_patch') return {}
      return undefined
    }
    render(<InternalPage page="settings" />)
    const key = await screen.findByTestId('set-shortcut-new_tab')
    fireEvent.click(screen.getByTestId('record-shortcut-new_tab'))
    fireEvent.keyDown(key, { key: 'k', ctrlKey: true, altKey: true })
    await waitFor(() => expect(key.textContent).toContain('Ctrl+Alt+K'))
    fireEvent.click(screen.getByTestId('shortcut-apply'))
    await waitFor(() => expect(h.all.some((c) => c.cmd === 'settings_set_patch')).toBe(true))
    const patch = h.all.find((c) => c.cmd === 'settings_set_patch').args.patch
    expect(patch.shortcuts.new_tab).toBe('Ctrl+Alt+K')
    expect(Object.keys(patch.shortcuts).length).toBe(11)
    await waitFor(() => expect(screen.getByTestId('shortcut-msg').textContent).toContain('已保存'))
  })
  it('rejects a reserved chord while recording', async () => {
    h.invokeHandler = async (cmd: string) => { if (cmd === 'internal_snapshot') return settingsData(); return undefined }
    render(<InternalPage page="settings" />)
    const key = await screen.findByTestId('set-shortcut-new_tab')
    fireEvent.click(screen.getByTestId('record-shortcut-new_tab'))
    fireEvent.keyDown(key, { key: 'F11' })
    await waitFor(() => expect(screen.getByTestId('shortcut-msg').textContent).toContain('保留快捷键'))
    expect(key.textContent).toContain('Ctrl+T')
  })
  it('reloads historical/collections pages when bookmarks://changed arrives', async () => {
    capture(); let n = 0
    h.invokeHandler = async (cmd: string) => {
      if (cmd === 'internal_snapshot') { n++; return { page: 'bookmarks', items: [{ id: 1, title: 'B', url: 'https://b.test' }] } }
      return undefined
    }
    render(<InternalPage page="bookmarks" />)
    await waitFor(() => expect(screen.getByText('B')).toBeTruthy())
    await waitFor(() => expect(listeners.has('bookmarks://changed')).toBe(true))
    const before = n
    await ev('bookmarks://changed', {})
    await waitFor(() => expect(n).toBeGreaterThan(before))
  })
})

describe('S3 supplement: site info permission center', () => {
  it('opens site info from the omnibox security button and updates a permission', async () => {
    capture()
    h.invokeHandler = async (cmd: string) => {
      if (cmd === 'browser_snapshot') return snap([tab(1, { kind: 'web', url: 'https://Example.com:8443/page', title: 'Example' })])
      if (cmd === 'permission_list') return [{ origin: 'https://example.com:8443', feature: 'camera', decision: 'deny' }]
      if (cmd === 'permission_set') return { ok: true }
      return undefined
    }
    render(<App />)
    await waitFor(() => expect(screen.getByTestId('site-info-btn')).toBeTruthy())
    fireEvent.click(screen.getByTestId('site-info-btn'))
    await waitFor(() => expect(screen.getByTestId('site-info-modal')).toBeTruthy())
    expect(screen.getByTestId('site-origin').textContent).toBe('https://example.com:8443')
    fireEvent.click(screen.getByTestId('perm-allow-camera'))
    await waitFor(() => expect(h.all.find((c) => c.cmd === 'permission_set')?.args).toEqual({ origin: 'https://example.com:8443', feature: 'camera', decision: 'allow' }))
    expect(h.all.some((c) => c.cmd === 'permission_list' && c.args.origin === 'https://example.com:8443')).toBe(true)
  })
})

describe('S3 supplement: crash recovery banner', () => {
  it('shows a crash recovery notice and acknowledges it', async () => {
    capture()
    h.invokeHandler = async (cmd: string) => {
      if (cmd === 'browser_snapshot') return { ...snap([tab(1)]), crashedLastRun: true }
      if (cmd === 'ack_crash_recovery') return true
      return undefined
    }
    render(<App />)
    await waitFor(() => expect(screen.getByTestId('crash-recovery-bar')).toBeTruthy())
    fireEvent.click(screen.getByTestId('crash-recovery-ack'))
    await waitFor(() => expect(h.calls).toContain('invoke:ack_crash_recovery'))
  })
})

describe('S3 supplement: omnibox suggestions', () => {
  it('fetches suggestions and keyboard selects a URL', async () => {
    capture()
    h.invokeHandler = async (cmd: string, args: any) => {
      if (cmd === 'browser_snapshot') return snap([tab(1)])
      if (cmd === 'omnibox_query') return { rid: args.rid, items: [{ key: 'k1', title: 'Hello Page', url: 'https://hello.test/', kind: 'history' }] }
      return undefined
    }
    render(<App />)
    await waitFor(() => expect(screen.getByTestId('omnibox')).toBeTruthy())
    fireEvent.focus(screen.getByTestId('omnibox'))
    fireEvent.change(screen.getByTestId('omnibox'), { target: { value: 'hel' } })
    await waitFor(() => expect(screen.getByTestId('omnibox-suggestions').textContent).toContain('Hello Page'), { timeout: 1500 })
    fireEvent.keyDown(screen.getByTestId('omnibox'), { key: 'ArrowDown' })
    fireEvent.keyDown(screen.getByTestId('omnibox'), { key: 'Enter' })
    await waitFor(() => expect(h.all.some((c) => c.cmd === 'omnibox_commit' && c.args.text === 'https://hello.test/')).toBe(true))
  })
  it('removes a single suggestion without committing it', async () => {
    capture()
    h.invokeHandler = async (cmd: string, args: any) => {
      if (cmd === 'browser_snapshot') return snap([tab(1)])
      if (cmd === 'omnibox_query') return { rid: args.rid, items: [{ key: 'k1', title: 'Hello Page', url: 'https://hello.test/', kind: 'history' }] }
      if (cmd === 'suggestion_dismiss') return 1
      return undefined
    }
    render(<App />)
    await waitFor(() => expect(screen.getByTestId('omnibox')).toBeTruthy())
    fireEvent.focus(screen.getByTestId('omnibox'))
    fireEvent.change(screen.getByTestId('omnibox'), { target: { value: 'hel' } })
    await waitFor(() => expect(screen.getByTestId('omnibox-suggestions')).toBeTruthy(), { timeout: 1500 })
    fireEvent.mouseDown(screen.getByTestId('ac-remove-0'))
    await waitFor(() => expect(h.all.find((c) => c.cmd === 'suggestion_dismiss')?.args).toEqual({ url: 'https://hello.test/' }))
    await waitFor(() => expect(screen.queryByTestId('omnibox-suggestions')).toBeNull())
  })
})
