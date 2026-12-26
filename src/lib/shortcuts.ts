export interface ShortcutDef { action: string; label: string; defaultChord: string }

/** Mirrors ehone-core::shortcuts SHORTCUT_LABELS / DEFAULTS (ProjectBrim L1737-1750). */
export const SHORTCUT_DEFS: ShortcutDef[] = [
  { action: 'new_tab', label: '新标签页', defaultChord: 'Ctrl+T' },
  { action: 'close_tab', label: '关闭标签页', defaultChord: 'Ctrl+W' },
  { action: 'reopen_closed', label: '恢复关闭标签页', defaultChord: 'Ctrl+Shift+T' },
  { action: 'find', label: '页内查找', defaultChord: 'Ctrl+F' },
  { action: 'downloads_popup', label: '下载小窗', defaultChord: 'Ctrl+J' },
  { action: 'history_popup', label: '历史小窗', defaultChord: 'Ctrl+H' },
  { action: 'private_tab', label: '私密标签页', defaultChord: 'Ctrl+Shift+N' },
  { action: 'address_focus', label: '聚焦地址栏', defaultChord: 'Ctrl+L' },
  { action: 'tab_search', label: '标签页搜索', defaultChord: 'Ctrl+Shift+A' },
  { action: 'toggle_bookmark_bar', label: '收藏栏显隐', defaultChord: 'Ctrl+Shift+B' },
  { action: 'clear_data', label: '清除浏览数据', defaultChord: 'Ctrl+Shift+Delete' },
]

export const DEFAULT_SHORTCUTS: Record<string, string> = Object.fromEntries(
  SHORTCUT_DEFS.map((d) => [d.action, d.defaultChord]),
)

export const RESERVED_CHORDS: Record<string, string> = {
  F11: 'fullscreen', F12: 'devtools', 'Alt+Home': 'home',
  'Ctrl+0': 'zoom_reset', 'Ctrl+=': 'zoom_in', 'Ctrl++': 'zoom_in', 'Ctrl+-': 'zoom_out',
  'Ctrl+1': 'tab_1', 'Ctrl+2': 'tab_2', 'Ctrl+3': 'tab_3', 'Ctrl+4': 'tab_4', 'Ctrl+5': 'tab_5',
  'Ctrl+6': 'tab_6', 'Ctrl+7': 'tab_7', 'Ctrl+8': 'tab_8', 'Ctrl+9': 'tab_9',
}

export function isReservedChord(canon: string): boolean {
  return Object.prototype.hasOwnProperty.call(RESERVED_CHORDS, canon)
}

/** Canonical form: Ctrl, Alt, Shift, Win order; single-char keys uppercase; e.g. shift+ctrl+t -> Ctrl+Shift+T. */
export function canonicalShortcut(input: string): string | null {
  if (!input || !input.trim()) return null
  const parts = input.split('+').map((x) => x.trim())
  if (parts.length < 1 || parts.some((x) => x.length === 0)) return null
  const keyRaw = parts[parts.length - 1]
  let ctrl = false, alt = false, shift = false
  for (const m of parts.slice(0, -1)) {
    const low = m.toLowerCase()
    if (low === 'ctrl' || low === 'control' || low === 'ctl') { if (ctrl) return null; ctrl = true }
    else if (low === 'alt') { if (alt) return null; alt = true }
    else if (low === 'shift') { if (shift) return null; shift = true }
    // keydown/accelerator only expose Ctrl/Alt/Shift: reject Win/Super/Meta instead of saving a no-op.
    else if (low === 'win' || low === 'super' || low === 'meta') return null
    else return null
  }
  let key: string
  if (keyRaw.length === 1) key = keyRaw.toUpperCase()
  else {
    const low = keyRaw.toLowerCase()
    const map: Record<string, string> = {
      delete: 'Delete', home: 'Home', end: 'End', pageup: 'PageUp', pagedown: 'PageDown',
      arrowup: 'ArrowUp', arrowdown: 'ArrowDown', arrowleft: 'ArrowLeft', arrowright: 'ArrowRight',
      space: 'Space', tab: 'Tab', escape: 'Esc', esc: 'Esc',
    }
    if (map[low]) key = map[low]
    else if (/^f([1-9]|1[0-2])$/i.test(keyRaw)) key = keyRaw.toUpperCase()
    else key = keyRaw
  }
  const out: string[] = []
  if (ctrl) out.push('Ctrl')
  if (alt) out.push('Alt')
  if (shift) out.push('Shift')
  out.push(key)
  return out.join('+')
}

export function chordFromEvent(e: Pick<KeyboardEvent, 'ctrlKey' | 'altKey' | 'shiftKey' | 'key'>): string {
  const out: string[] = []
  if (e.ctrlKey) out.push('Ctrl')
  if (e.altKey) out.push('Alt')
  if (e.shiftKey) out.push('Shift')
  let key = e.key
  if (key === ' ') key = 'Space'
  else if (key === 'Escape') key = 'Esc'
  else if (key.length === 1) key = key.toUpperCase()
  else if (key.length > 1) key = key[0].toUpperCase() + key.slice(1)
  out.push(key)
  return out.join('+')
}

/** Resolve a browser action from a canonical chord. Reserved fixed chords win over custom config. */
export function actionForChord(chord: string, shortcuts: Record<string, string>): string | null {
  if (isReservedChord(chord)) return RESERVED_CHORDS[chord]
  for (const [action, value] of Object.entries(shortcuts)) {
    if (canonicalShortcut(value) === chord) return action
  }
  return null
}

export function normalizeShortcuts(config: Record<string, string> | null | undefined): Record<string, string> {
  const out = { ...DEFAULT_SHORTCUTS }
  if (!config) return out
  for (const [action, value] of Object.entries(config)) {
    if (!SHORTCUT_DEFS.some((d) => d.action === action)) continue
    const canon = canonicalShortcut(String(value ?? ''))
    if (canon && !isReservedChord(canon)) out[action] = canon
  }
  return out
}
