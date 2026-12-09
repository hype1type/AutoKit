/**
 * 侧栏三档的纯函数。
 *
 * 钉两件会「静默出错」的事：循环必须一圈回到原位（漏一档就变成点不回来），
 * 以及启动时 `hidden` 必须降级 —— 否则用户下次开机看到一片空白只会以为程序坏了。
 */
import { describe, expect, it } from 'vitest'

import { SIDEBAR_MODES, nextSidebarMode, restoreSidebarMode, type SidebarMode } from '../src/ui/sidebarLayout'

describe('侧栏三档', () => {
  it('按 展开 → 图标 → 隐藏 → 展开 循环', () => {
    expect(nextSidebarMode('full')).toBe('mini')
    expect(nextSidebarMode('mini')).toBe('hidden')
    expect(nextSidebarMode('hidden')).toBe('full')
  })

  it('转三圈回到原位（点三次按钮一定能回来）', () => {
    const modes: SidebarMode[] = ['full', 'mini', 'hidden']
    for (const start of modes) {
      let at = start
      for (let i = 0; i < 3; i += 1) at = nextSidebarMode(at)
      expect(at).toBe(start)
    }
    expect(SIDEBAR_MODES).toEqual(['full', 'mini', 'hidden'])
  })

  it('启动时 hidden 降级成图标档（侧栏不会开机就消失）', () => {
    expect(restoreSidebarMode('hidden')).toBe('mini')
    expect(restoreSidebarMode('mini')).toBe('mini')
    expect(restoreSidebarMode('full')).toBe('full')
  })

  it('没存过 / 存坏了都回展开', () => {
    expect(restoreSidebarMode(null)).toBe('full')
    expect(restoreSidebarMode(undefined)).toBe('full')
    expect(restoreSidebarMode('')).toBe('full')
    expect(restoreSidebarMode('collapsed')).toBe('full')
    expect(restoreSidebarMode(2)).toBe('full')
  })
})
