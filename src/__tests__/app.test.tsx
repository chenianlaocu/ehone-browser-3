import { describe, it, expect, vi, beforeEach, afterEach } from 'vitest'
import { render, screen, fireEvent, waitFor, act, cleanup } from '@testing-library/react'
import App from '../App'
import { InternalPage } from '../pages/InternalPage'

type AnyFn = (...args: any[]) => any

const h = vi.hoisted(() => ({
  calls: [] as string[],
  last: null as any,
  all: [] as any[],
  invokeHandler: null as AnyFn | null,
  listenHandler: null as AnyFn | null,
}))

vi.mock('@tauri-apps/api/core', () => ({
  invoke: (cmd: string, args?: any) => {
    h.calls.push('invoke:' + cmd); h.last = { cmd, args }; h.all.push({ cmd, args })
    return h.invokeHandler ? h.invokeHandler(cmd, args) : Promise.reject(new Error('no handler'))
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
  canGoBack: false, canGoForward: false, private: false, favicon: null, pinned: false, muted: false, ...over,
})
const snap = (tabs: any[], active: number | null = 1, settings: any = {}) => ({ tabs, active, windowId: 1, runtimeVersion: '159.0.4402.72', theme: 'light', fullscreen: false, settings: { intro_completed: true, show_bookmark_bar: true, font_size: 14, ...settings } })

afterEach(() => cleanup())

beforeEach(() => {
  h.calls.length = 0
  h.all.length = 0
  h.invokeHandler = null
  h.listenHandler = null
})

describe('App snapshot listener initialisation', () => {
  it('registers the tabs://snapshot listener before the first browser_snapshot call', async () => {
    h.listenHandler = async () => () => {}
    h.invokeHandler = async () => snap([tab(1)])
    render(<App />)
    await waitFor(() => expect(h.calls).toContain('invoke:browser_snapshot'))
    expect(h.calls.indexOf('listen:tabs://snapshot')).toBeGreaterThanOrEqual(0)
    expect(h.calls.indexOf('listen:tabs://snapshot')).toBeLessThan(h.calls.indexOf('invoke:browser_snapshot'))
  })

  it('lets a live snapshot event win over a late initial snapshot response', async () => {
    let cb: AnyFn | undefined
    h.listenHandler = async (name: string, listener: AnyFn) => { if (name === 'tabs://snapshot') cb = listener; return () => {} }
    let resolveSnapshot: AnyFn | undefined
    h.invokeHandler = () => new Promise((res) => { resolveSnapshot = res })

    render(<App />)
    await waitFor(() => expect(cb).toBeTruthy())

    await act(async () => { cb!({ payload: snap([tab(1, { title: 'EVENT-TITLE' })]) }) })
    await waitFor(() => expect(screen.getAllByText('EVENT-TITLE').length).toBeGreaterThan(0))

    await act(async () => { resolveSnapshot!(snap([tab(1, { title: 'OLD-TITLE' })])); await Promise.resolve() })
    expect(screen.queryByText('OLD-TITLE')).toBeNull()
    expect(screen.getAllByText('EVENT-TITLE').length).toBeGreaterThan(0)
  })
})

describe('App IPC error feedback', () => {
  it('shows the command error when a tab/nav IPC command rejects', async () => {
    h.listenHandler = async () => () => {}
    h.invokeHandler = async (cmd: string) => {
      if (cmd === 'browser_snapshot') return snap([tab(1)])
      if (cmd === 'nav_home') throw new Error('boom-from-invoke')
      return undefined
    }
    render(<App />)
    await waitFor(() => expect(screen.getByTestId('nav-home')).toBeTruthy())
    fireEvent.click(screen.getByTestId('nav-home'))
    await waitFor(() => expect(screen.getByTestId('error-bar').textContent).toContain('boom-from-invoke'))
    expect(screen.getByTestId('error-bar').textContent).toContain('命令错误')
  })
})

describe('App omnibox input interaction', () => {
  it('submits the typed text through omnibox_commit on Enter', async () => {
    h.listenHandler = async () => () => {}
    h.invokeHandler = async (cmd: string) => {
      if (cmd === 'browser_snapshot') return snap([tab(1)])
      return undefined
    }
    render(<App />)
    const input = screen.getByTestId('omnibox') as HTMLInputElement
    fireEvent.change(input, { target: { value: 'hello world' } })
    expect(input.value).toBe('hello world')
    await act(async () => { fireEvent.keyDown(input, { key: 'Enter' }) })
    await waitFor(() => expect(h.calls).toContain('invoke:omnibox_commit'))
    const idx = h.calls.indexOf('invoke:omnibox_commit')
    expect(idx).toBeGreaterThan(0)
  })
})
describe('S3 Chrome completeness UI', () => {
  it('renders the bookmark bar from bookmark_bar_items', async () => {
    h.listenHandler = async () => () => {}
    h.invokeHandler = async (cmd: string) => {
      if (cmd === 'browser_snapshot') return snap([tab(1)])
      if (cmd === 'bookmark_bar_items') return [{ title: 'B1', url: 'https://b1.test' }]
      return undefined
    }
    render(<App />)
    await waitFor(() => expect(screen.getByTestId('bookmark-bar').textContent).toContain('B1'))
  })

  it('Ctrl+T shortcut invokes tabs_create', async () => {
    h.listenHandler = async () => () => {}
    h.invokeHandler = async (cmd: string) => { if (cmd === 'browser_snapshot') return snap([tab(1)]); return undefined }
    render(<App />)
    await waitFor(() => expect(screen.getByTestId('tab-add')).toBeTruthy())
    fireEvent.keyDown(window, { key: 't', ctrlKey: true })
    await waitFor(() => expect(h.calls).toContain('invoke:tabs_create'))
  })

  it('tab right-click shows context menu and pin item calls tabs_set_pinned', async () => {
    h.listenHandler = async () => () => {}
    h.invokeHandler = async (cmd: string) => {
      if (cmd === 'browser_snapshot') return snap([tab(1)])
      if (cmd === 'context_menu_model') return { kind: 'tab', items: ['固定/取消固定'] }
      return undefined
    }
    render(<App />)
    await waitFor(() => expect(screen.getByTestId('tab-1')).toBeTruthy())
    fireEvent.contextMenu(screen.getByTestId('tab-1'))
    await waitFor(() => expect(screen.getByTestId('context-menu')).toBeTruthy())
    fireEvent.click(screen.getByText('固定/取消固定'))
    await waitFor(() => expect(h.calls).toContain('invoke:tabs_set_pinned'))
  })
})
describe('S3 Intro wizard', () => {
  it('is functional: 4 pages, theme/engine/restore/cookies values, finish calls intro_apply and content is hidden', async () => {
    h.listenHandler = async () => () => {}
    h.invokeHandler = async (cmd: string) => {
      if (cmd === 'browser_snapshot') return snap([tab(1)], 1, { intro_completed: false })
      if (cmd === 'search_engines') return [{ key: 'bing', name: '必应' }, { key: 'baidu', name: '百度' }]
      if (cmd === 'set_content_hidden') return true
      if (cmd === 'intro_apply') return {}
      return undefined
    }
    render(<App />)
    await waitFor(() => expect(screen.getByTestId('intro-wizard')).toBeTruthy())
    expect(h.calls).toContain('invoke:set_content_hidden')
    fireEvent.click(screen.getByTestId('intro-next'))
    expect(screen.getByTestId('intro-step').textContent).toContain('2 / 4')
    fireEvent.change(screen.getByTestId('intro-theme'), { target: { value: 'dark' } })
    fireEvent.click(screen.getByTestId('intro-next'))
    fireEvent.change(screen.getByTestId('intro-engine'), { target: { value: 'baidu' } })
    fireEvent.click(screen.getByTestId('intro-next'))
    fireEvent.click(screen.getByTestId('intro-restore'))
    fireEvent.click(screen.getByTestId('intro-finish'))
    await waitFor(() => expect(h.calls).toContain('invoke:intro_apply'))
    expect(h.last).toEqual({ cmd: 'intro_apply', args: { payload: { theme_mode: 'dark', search_engine: 'baidu', restore_last_session: false, save_cookies: true } } })
  })
})
describe('S3.1 settings page + system theme', () => {
  it('settings page is editable: theme select calls settings_set_patch', async () => {
    h.invokeHandler = async (cmd: string) => {
      if (cmd === 'internal_snapshot') return { page: 'settings', settings: { theme_mode: 'system', search_engine: 'bing', homepage: 'https://www.bing.com', default_zoom: 1.05 } }
      if (cmd === 'settings_set_patch') return {}
      return undefined
    }
    render(<InternalPage page="settings" />)
    await waitFor(() => expect(screen.getByTestId('set-theme-mode')).toBeTruthy())
    fireEvent.change(screen.getByTestId('set-theme-mode'), { target: { value: 'dark' } })
    await waitFor(() => expect(h.calls).toContain('invoke:settings_set_patch'))
    const c = h.all.find((x: any) => x.cmd === 'settings_set_patch')
    expect(c.args).toEqual({ patch: { theme_mode: 'dark' } })
  })

  it('theme_mode=system follows prefers-color-scheme: dark', async () => {
    const orig = window.matchMedia
    window.matchMedia = ((q: string) => ({ matches: true, media: q, onchange: null, addEventListener: () => {}, removeEventListener: () => {}, addListener: () => {}, removeListener: () => {}, dispatchEvent: () => false })) as any
    h.listenHandler = async () => () => {}
    h.invokeHandler = async (cmd: string) => { if (cmd === 'browser_snapshot') return snap([tab(1)], 1, { theme_mode: 'system' }); return undefined }
    render(<App />)
    await waitFor(() => expect(document.documentElement.getAttribute('data-theme')).toBe('dark'))
    window.matchMedia = orig
  })
})

describe('S3 fix: middle-click freeze + tab close gestures', () => {
  const twoTabs = (settings: any = {}) => snap([
    tab(1),
    tab(2, { kind: 'internal', page: 'settings', url: 'ehone://settings', title: '设置' }),
  ], 2, settings)

  it('middle-click on a tab closes it (tab_close_middle_click default on)', async () => {
    h.listenHandler = async () => () => {}
    h.invokeHandler = async (cmd: string) => { if (cmd === 'browser_snapshot') return twoTabs(); return undefined }
    render(<App />)
    await waitFor(() => expect(screen.getByTestId('tab-2')).toBeTruthy())
    const aux = new MouseEvent('auxclick', { bubbles: true, cancelable: true, button: 1 })
    await act(async () => { screen.getByTestId('tab-2').dispatchEvent(aux) })
    await waitFor(() => expect(h.calls).toContain('invoke:tabs_close'))
    expect(h.last).toEqual({ cmd: 'tabs_close', args: { id: 2 } })
    expect(h.calls).not.toContain('invoke:tabs_activate')
  })

  it('middle-click on a tab does nothing when tab_close_middle_click is off', async () => {
    h.listenHandler = async () => () => {}
    h.invokeHandler = async (cmd: string) => { if (cmd === 'browser_snapshot') return twoTabs({ tab_close_middle_click: false }); return undefined }
    render(<App />)
    await waitFor(() => expect(screen.getByTestId('tab-2')).toBeTruthy())
    const aux = new MouseEvent('auxclick', { bubbles: true, cancelable: true, button: 1 })
    await act(async () => { screen.getByTestId('tab-2').dispatchEvent(aux) })
    expect(h.calls).not.toContain('invoke:tabs_close')
  })

  it('double-click on a tab closes it (tab_close_double_click default on)', async () => {
    h.listenHandler = async () => () => {}
    h.invokeHandler = async (cmd: string) => { if (cmd === 'browser_snapshot') return twoTabs(); return undefined }
    render(<App />)
    await waitFor(() => expect(screen.getByTestId('tab-1')).toBeTruthy())
    await act(async () => { fireEvent.doubleClick(screen.getByTestId('tab-1')) })
    await waitFor(() => expect(h.calls).toContain('invoke:tabs_close'))
    expect(h.last).toEqual({ cmd: 'tabs_close', args: { id: 1 } })
  })

  it('double-click on a tab does nothing when tab_close_double_click is off', async () => {
    h.listenHandler = async () => () => {}
    h.invokeHandler = async (cmd: string) => { if (cmd === 'browser_snapshot') return twoTabs({ tab_close_double_click: false }); return undefined }
    render(<App />)
    await waitFor(() => expect(screen.getByTestId('tab-1')).toBeTruthy())
    await act(async () => { fireEvent.doubleClick(screen.getByTestId('tab-1')) })
    expect(h.calls).not.toContain('invoke:tabs_close')
  })

  it('native click, click, dblclick still closes the tab while the click activation IPC is pending', async () => {
    let releaseActivate: (() => void) | undefined
    let activateCalls = 0
    h.listenHandler = async () => () => {}
    h.invokeHandler = (cmd: string) => {
      if (cmd === 'browser_snapshot') return Promise.resolve(twoTabs())
      if (cmd === 'tabs_activate') {
        activateCalls += 1
        if (activateCalls === 1) return new Promise<void>((res) => { releaseActivate = res })
        return Promise.resolve()
      }
      return Promise.resolve(undefined)
    }
    render(<App />)
    await waitFor(() => expect(screen.getByTestId('tab-1')).toBeTruthy())
    const el = screen.getByTestId('tab-1')
    // A Windows double-click arrives as two complete clicks followed by dblclick. The first click's
    // activation IPC is still pending when the trailing dblclick is dispatched.
    await act(async () => { fireEvent.click(el); await Promise.resolve() })
    expect(h.calls).toContain('invoke:tabs_activate')
    expect(releaseActivate).toBeTruthy()
    await act(async () => { fireEvent.click(el); await Promise.resolve() })
    await act(async () => { fireEvent.doubleClick(el); await Promise.resolve() })
    expect(h.calls).not.toContain('invoke:tabs_close')
    await act(async () => { releaseActivate!(); for (let i = 0; i < 6; i++) await Promise.resolve() })
    await waitFor(() => expect(h.all.some((c) => c.cmd === 'tabs_close' && c.args?.id === 1)).toBe(true))
    expect(h.all.filter((c) => c.cmd === 'tabs_close')).toEqual([{ cmd: 'tabs_close', args: { id: 1 } }])
  })
})
