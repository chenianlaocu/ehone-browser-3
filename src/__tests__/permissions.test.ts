import { describe, it, expect } from 'vitest'
import { PERMISSION_DEFS, decisionLabel, originOfUrl, permissionLabel } from '../lib/permissions'

describe('site permission helpers', () => {
  it('normalises origins and labels decisions', () => {
    expect(originOfUrl('https://Example.com:8443/a?b=1')).toBe('https://example.com:8443')
    expect(originOfUrl('not a url')).toBe('')
    expect(decisionLabel('allow')).toBe('允许')
    expect(decisionLabel('deny')).toBe('拒绝')
    expect(decisionLabel('ask')).toContain('默认拒绝')
    expect(permissionLabel('camera')).toBe('摄像头')
    expect(PERMISSION_DEFS.length).toBeGreaterThanOrEqual(6)
  })
})
