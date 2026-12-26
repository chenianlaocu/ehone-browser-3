import { describe, it, expect, afterEach } from 'vitest'
import { installMiddleClickGuard } from '../lib/middleClickGuard'

let uninstall: (() => void) | undefined
afterEach(() => { uninstall?.(); uninstall = undefined })

describe('installMiddleClickGuard (main webview middle-click autoscroll)', () => {
  it('default-prevents middle-button mousedown so Blink never starts MiddleClickAutoscroll', () => {
    uninstall = installMiddleClickGuard(window)
    const ev = new MouseEvent('mousedown', { button: 1, bubbles: true, cancelable: true })
    document.body.dispatchEvent(ev)
    expect(ev.defaultPrevented).toBe(true)
  })

  it('leaves left and right button mousedown default actions intact', () => {
    uninstall = installMiddleClickGuard(window)
    for (const button of [0, 2]) {
      const ev = new MouseEvent('mousedown', { button, bubbles: true, cancelable: true })
      document.body.dispatchEvent(ev)
      expect(ev.defaultPrevented).toBe(false)
    }
  })

  it('stops guarding after uninstall', () => {
    const off = installMiddleClickGuard(window)
    off()
    const ev = new MouseEvent('mousedown', { button: 1, bubbles: true, cancelable: true })
    document.body.dispatchEvent(ev)
    expect(ev.defaultPrevented).toBe(false)
  })
})
