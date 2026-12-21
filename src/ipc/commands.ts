import { invoke } from '@tauri-apps/api/core'
import type { BrowserSnapshot } from './types'

// Strongly typed wrappers around the Rust commands (S1 surface).
export const browserSnapshot = () => invoke<BrowserSnapshot>('browser_snapshot')
export const tabsCreate = (url: string | null = null, background = false) =>
  invoke<number>('tabs_create', { url, background })
export const tabsActivate = (id: number) => invoke<void>('tabs_activate', { id })
export const tabsClose = (id: number) => invoke<void>('tabs_close', { id })
export const omniboxCommit = (text: string) => invoke<void>('omnibox_commit', { text })
export const navBack = (id: number) => invoke<void>('nav_back', { id })
export const navForward = (id: number) => invoke<void>('nav_forward', { id })
export const navReload = (id: number) => invoke<void>('nav_reload', { id })
export const navStop = (id: number) => invoke<void>('nav_stop', { id })
export const navHome = () => invoke<void>('nav_home')
