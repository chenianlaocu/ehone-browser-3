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
  zoom: number
  groupName?: string | null
  groupColor?: string | null
  duplicate?: boolean
}

export interface BrowserSnapshot {
  tabs: TabSnapshot[]
  active: number | null
  windowId: number
  runtimeVersion: string
  settings: Record<string, any>
  theme: string
  fullscreen: boolean
  findNative?: boolean
  crashedLastRun?: boolean
}
