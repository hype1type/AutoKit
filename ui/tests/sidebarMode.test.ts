/**
 * 侧栏两态的纯函数（与 Android 端一致：图标窄轨 ↔ 覆盖式抽屉）。
 *
 * 钉两件会「静默出错」的事：来回切换必须能回到原位，以及模式列表只能有两项。
 */
import { describe, expect, it } from 'vitest'

import { SIDEBAR_MODES, nextSidebarMode, type SidebarMode } from '../src/ui/sidebarLayout'

describe('侧栏两态', () => {
  it('在图标窄轨与覆盖式抽屉之间来回切换', () => {
    expect(nextSidebarMode('full')).toBe('mini')
    expect(nextSidebarMode('mini')).toBe('full')
    expect(SIDEBAR_MODES).toEqual(['full', 'mini'])
  })

  it('来回切两次回到原位', () => {
    const modes: SidebarMode[] = ['full', 'mini']
    for (const start of modes) {
      let at = start
      for (let i = 0; i < 2; i += 1) at = nextSidebarMode(at)
      expect(at).toBe(start)
    }
  })
})
