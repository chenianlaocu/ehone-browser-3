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
// S3 Chrome completeness
export const tabsSetPinned = (id: number, pinned: boolean) => invoke<void>('tabs_set_pinned', { id, pinned })
export const tabsToggleMute = (id: number) => invoke<boolean>('tabs_toggle_mute', { id })
export const tabsDuplicate = (id: number) => invoke<number>('tabs_duplicate', { id })
export const tabsReopenClosed = () => invoke<number | null>('tabs_reopen_closed')
export const tabsReorder = (id: number, toIndex: number) => invoke<void>('tabs_reorder', { id, toIndex })
export const tabPreview = (id: number) => invoke<any>('tab_preview', { id })
export const zoomSet = (id: number, factor: number) => invoke<number>('zoom_set', { id, factor })
export const zoomStep = (id: number, dir: number) => invoke<number>('zoom_step', { id, dir })
export const zoomReset = (id: number) => invoke<number>('zoom_reset', { id })
export const bookmarkBarItems = (limit?: number) => invoke<any[]>('bookmark_bar_items', { limit: limit ?? 60 })
export const bookmarkToggleCurrent = () => invoke<boolean>('bookmark_toggle_current')
export const contextMenuModel = (kind: string) => invoke<any>('context_menu_model', { kind })
export const shortcutsCheck = (shortcuts: any) => invoke<any>('shortcuts_check', { shortcuts })
export const shortcutsEffective = () => invoke<any>('shortcuts_effective')
export const introNext = () => invoke<number>('intro_next')
export const introComplete = () => invoke<void>('intro_complete')
export const windowToggleFullscreen = () => invoke<boolean>('window_toggle_fullscreen')
// S3 intro / content visibility
export const setContentHidden = (hidden: boolean) => invoke<boolean>('set_content_hidden', { hidden })
export const introApply = (payload: any) => invoke<any>('intro_apply', { payload })
export const restartIntro = () => invoke<any>('restart_intro')
export const searchEngines = () => invoke<{ key: string; name: string }[]>('search_engines')
// S3 review fixes
export const tabsCreatePrivate = (background = false) => invoke<number>('tabs_create_private', { background })
export const bookmarkUpdate = (id: number, title: string, url: string, folder = '') => invoke<number>('bookmark_update', { id, title, url, folder })
export const findStart = (query: string, caseSensitive = false) => invoke<boolean>('find_start', { query, caseSensitive })
export const findNext = () => invoke<void>('find_next')
export const findPrev = () => invoke<void>('find_prev')
export const findStop = () => invoke<void>('find_stop')
export const setFindbarVisible = (visible: boolean) => invoke<boolean>('set_findbar_visible', { visible })
export const clearBrowsingData = (opts: { history?: boolean; downloads?: boolean; cache?: boolean; cookies?: boolean }) => invoke<any>('clear_browsing_data', opts)
export const openDevtools = () => invoke<void>('open_devtools')
export const clipboardWrite = (text: string) => invoke<void>('clipboard_write', { text })
export const themeResolved = () => invoke<string>('theme_resolved')
export const tabEngineMuted = (id: number) => invoke<boolean | null>('tab_engine_muted', { id })

export const focusShell = () => invoke<void>('focus_shell')
export const permissionList = (origin?: string | null) => invoke<any[]>('permission_list', { origin: origin ?? null })
export const permissionSet = (origin: string, feature: string, decision: string) => invoke<any>('permission_set', { origin, feature, decision })
export const permissionReset = (origin: string, feature: string) => invoke<number>('permission_reset', { origin, feature })

export const ackCrashRecovery = () => invoke<boolean>('ack_crash_recovery')

export const suggestionDismiss = (url: string) => invoke<number>('suggestion_dismiss', { url })

export const bookmarkImportItems = (items: any[]) => invoke<any>('bookmark_import_items', { items })

export const tabsCloseOthers = (id: number) => invoke<number>('tabs_close_others', { id })

export const downloadAction = (id: string, action: 'pause' | 'resume' | 'cancel') => invoke<any>('download_action', { id, action })

export const tabsSetGroup = (id: number, name: string, color: string) => invoke<any>('tabs_set_group', { id, name, color })
export const tabsClearGroup = (id: number) => invoke<void>('tabs_clear_group', { id })

export const printPage = () => invoke<void>('print_page')

export const downloadRetry = (id: string) => invoke<void>('download_retry', { id })
export const downloadOpen = (id: string, reveal = false) => invoke<void>('download_open', { id, reveal })

export const savePdf = (path?: string) => invoke<string>('save_pdf', { path: path ?? null })

export const bookmarkDedupe = () => invoke<number>('bookmark_dedupe')

export const bookmarkReorder = (ids: number[]) => invoke<void>('bookmark_reorder', { ids })
