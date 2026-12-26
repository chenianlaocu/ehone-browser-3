import { describe, it, expect } from 'vitest'
import { actionForChord, canonicalShortcut, chordFromEvent, isReservedChord, normalizeShortcuts } from '../lib/shortcuts'
import { inSchedule, msUntilNextBoundary, parseHHMM, resolveThemeLocal } from '../lib/theme'
import { countMatches, revealDomMatch } from '../lib/find'

describe('shortcut helpers', () => {
  it('canonicalizes modifier order/case and rejects malformed input', () => {
    expect(canonicalShortcut(' shift + ctrl + t ')).toBe('Ctrl+Shift+T')
    expect(canonicalShortcut('alt+f')).toBe('Alt+F')
    expect(canonicalShortcut('Ctrl+')).toBeNull()
    expect(canonicalShortcut('Hyper+X')).toBeNull()
    expect(canonicalShortcut('Win+T')).toBeNull()
    expect(canonicalShortcut('Meta+T')).toBeNull()
  })
  it('reserves fixed browser chords', () => {
    expect(isReservedChord('F11')).toBe(true)
    expect(isReservedChord('Ctrl+Shift+T')).toBe(false)
  })
  it('normalizes partial configs, fills defaults, and ignores reserved overrides', () => {
    const n = normalizeShortcuts({ find: 'alt+f', new_tab: 'F11', bogus: 'Ctrl+Q' })
    expect(n.find).toBe('Alt+F')
    expect(n.new_tab).toBe('Ctrl+T')
    expect(n.close_tab).toBe('Ctrl+W')
    expect((n as any).bogus).toBeUndefined()
  })
  it('maps events and configs to actions and prioritizes reserved shortcuts', () => {
    expect(chordFromEvent({ ctrlKey: true, altKey: false, shiftKey: true, key: 't' })).toBe('Ctrl+Shift+T')
    expect(actionForChord('Alt+F', { find: 'alt+f' })).toBe('find')
    expect(actionForChord('F11', { fullscreen: 'Alt+Z' })).toBe('fullscreen')
    expect(actionForChord('Ctrl+Q', { find: 'Alt+F' })).toBeNull()
  })
})

describe('local theme schedule helpers', () => {
  it('parses and evaluates same-day and cross-midnight ranges', () => {
    expect(parseHHMM('20:00')).toBe(1200)
    expect(parseHHMM('25:00')).toBeNull()
    expect(inSchedule(23 * 60, '20:00', '07:00')).toBe(true)
    expect(inSchedule(6 * 60 + 59, '20:00', '07:00')).toBe(true)
    expect(inSchedule(8 * 60, '20:00', '07:00')).toBe(false)
    expect(inSchedule(12 * 60, '08:00', '18:00')).toBe(true)
    expect(inSchedule(3 * 60, '08:00', '08:00')).toBe(true)
  })
  it('computes the next local boundary in both directions', () => {
    const before = new Date(2026, 0, 1, 19, 59, 50, 0)
    expect(msUntilNextBoundary(before, '20:00', '07:00')).toBe(10_000)
    const night = new Date(2026, 0, 1, 23, 0, 0, 0)
    expect(msUntilNextBoundary(night, '20:00', '07:00')).toBe(8 * 3600_000)
    expect(msUntilNextBoundary(night, '08:00', '08:00')).toBe(24 * 3600_000)
  })
  it('resolves mode against local clock and system flag', () => {
    const at = (h: number, m = 0) => new Date(2026, 0, 1, h, m)
    expect(resolveThemeLocal('schedule', false, at(21), '20:00', '07:00')).toBe('dark')
    expect(resolveThemeLocal('schedule', true, at(12), '20:00', '07:00')).toBe('light')
    expect(resolveThemeLocal('system', true, at(12), '20:00', '07:00')).toBe('dark')
    expect(resolveThemeLocal('light', true, at(12), '20:00', '07:00')).toBe('light')
  })
})

describe('find helpers', () => {
  it('counts non-overlapping matches with optional case sensitivity', () => {
    expect(countMatches('Foo foo FOO', 'foo')).toBe(3)
    expect(countMatches('Foo foo FOO', 'foo', true)).toBe(1)
    expect(countMatches('aaaa', 'aa')).toBe(2)
    expect(countMatches('abc', '')).toBe(0)
  })
  it('selects and reveals a DOM match inside shell-rendered content', () => {
    const root = document.createElement('div')
    root.textContent = 'alpha beta alpha'
    document.body.appendChild(root)
    const total = revealDomMatch(root, 'alpha', false, 1)
    expect(total).toBe(2)
    expect(window.getSelection()?.toString()).toBe('alpha')
    root.remove()
  })
})
