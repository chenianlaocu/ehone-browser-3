import { describe, it, expect, vi, beforeEach, afterEach } from 'vitest'
import { render, screen, fireEvent, waitFor, act, cleanup } from '@testing-library/react'
import App from '../App'

type AnyFn = (...args: any[]) => any

const h = vi.hoisted(() => ({
  calls: [] as string[],
  invokeHandler: null as AnyFn | null,
  listenHandler: null as AnyFn | null,
}))

vi.mock('@tauri-apps/api/core', () => ({
  invoke: (cmd: string, args?: any) => {
    h.calls.push('invoke:' + cmd)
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
    h.listenHandler = async (_name: string, listener: AnyFn) => { cb = listener; return () => {} }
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