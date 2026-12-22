import { invoke } from '@tauri-apps/api/core'
import type { BrowserSnapshot } from './types'

export const browserSnapshot = () => invoke<BrowserSnapshot>('browser_snapshot')
export const tabsCreate = (url: string | null = null, background = false) => invoke<number>('tabs_create', { url, background })
export const tabsActivate = (id: number) => invoke<void>('tabs_activate', { id })
export const tabsClose = (id: number) => invoke<void>('tabs_close', { id })
export const omniboxCommit = (text: string) => invoke<void>('omnibox_commit', { text })
export const navBack = (id: number) => invoke<void>('nav_back', { id })
export const navForward = (id: number) => invoke<void>('nav_forward', { id })
export const navReload = (id: number) => invoke<void>('nav_reload', { id })
export const navStop = (id: number) => invoke<void>('nav_stop', { id })
export const navHome = () => invoke<void>('nav_home')

// S2
export const internalSnapshot = (page: string) => invoke<any>('internal_snapshot', { page })
export const omniboxQuery = (text: string, rid: number) => invoke<{ rid: number; items: any[] }>('omnibox_query', { text, rid })
export const settingsSetPatch = (patch: any) => invoke<any>('settings_set_patch', { patch })
export const legacyImport = (dir: string) => invoke<any>('legacy_import', { dir })
export const bookmarkAdd = (title: string, url: string, folder = '') => invoke<number>('bookmark_add', { title, url, folder })
export const bookmarkDelete = (id: number) => invoke<number>('bookmark_delete', { id })
export const historyDelete = (id: number) => invoke<number>('history_delete', { id })
export const historyClear = () => invoke<number>('history_clear')
export const openInternal = (page: string, background = false) => invoke<number>('open_internal', { page, background })
