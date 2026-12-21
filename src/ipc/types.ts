export type TabKind = 'web' | 'newtab'

export interface TabSnapshot {
  id: number
  index: number
  kind: TabKind
  url: string
  title: string
  loading: boolean
  canGoBack: boolean
  canGoForward: boolean
  private: boolean
  favicon: string | null
  pinned: boolean
  muted: boolean
}

export interface BrowserSnapshot {
  tabs: TabSnapshot[]
  active: number | null
  windowId: number
  runtimeVersion: string
}
