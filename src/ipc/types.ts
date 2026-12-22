export type TabKind = 'web' | 'newtab' | 'internal'

export interface TabSnapshot {
  id: number
  index: number
  kind: TabKind
  page?: string | null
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
