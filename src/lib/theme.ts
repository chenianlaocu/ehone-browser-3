export type Theme = 'light' | 'dark'

export function parseHHMM(s: string | undefined): number | null {
  const m = /^(\d{1,2}):(\d{2})$/.exec(String(s ?? '').trim())
  if (!m) return null
  const h = Number(m[1]), min = Number(m[2])
  if (h < 0 || h >= 24 || min < 0 || min >= 60) return null
  return h * 60 + min
}

/** Whether local minute-of-day is in [start, end); supports crossing midnight and start==end => always. */
export function inSchedule(nowMin: number, start: string, end: string): boolean {
  const s = parseHHMM(start), e = parseHHMM(end)
  if (s == null || e == null) return false
  if (s === e) return true
  return s < e ? (nowMin >= s && nowMin < e) : (nowMin >= s || nowMin < e)
}

export function resolveThemeLocal(mode: string, systemDark: boolean, now: Date, start: string, end: string): Theme {
  if (mode === 'light') return 'light'
  if (mode === 'dark') return 'dark'
  if (mode === 'schedule') {
    return inSchedule(now.getHours() * 60 + now.getMinutes(), start, end) ? 'dark' : 'light'
  }
  return systemDark ? 'dark' : 'light'
}

/** Milliseconds from `now` to the next schedule boundary (local wall clock, handles cross-midnight). */
export function msUntilNextBoundary(now: Date, start: string, end: string): number {
  const s = parseHHMM(start), e = parseHHMM(end)
  const day = 24 * 60 * 60 * 1000
  if (s == null || e == null || s === e) return day
  const nowMs = now.getHours() * 3600_000 + now.getMinutes() * 60_000 + now.getSeconds() * 1000 + now.getMilliseconds()
  const candidates: number[] = []
  for (const off of [0, day]) {
    for (const m of [s, e]) {
      const t = off + m * 60_000
      if (t > nowMs) candidates.push(t - nowMs)
    }
  }
  return candidates.length ? Math.min(...candidates) : day
}
