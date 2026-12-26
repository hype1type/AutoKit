/**
 * Android 原生 select 替代表层（ui/androidSelect.ts）。
 */
import { describe, expect, it } from 'vitest'

import { layoutSelectMenu } from '../src/ui/androidSelect'

describe('layoutSelectMenu', () => {
  const viewport = { width: 1000, height: 800 }

  it('下方空间足够时向下展开，宽度至少 180', () => {
    const layout = layoutSelectMenu({ top: 100, bottom: 132, left: 40, width: 120 }, viewport, 200)
    expect(layout.above).toBe(false)
    expect(layout.top).toBe(136)
    expect(layout.width).toBe(180)
    expect(layout.left).toBe(40)
    expect(layout.maxHeight).toBe(200)
  })

  it('下方不够且上方更宽裕时向上展开并贴着锚点上方', () => {
    const layout = layoutSelectMenu({ top: 640, bottom: 672, left: 40, width: 200 }, viewport, 300)
    expect(layout.above).toBe(true)
    expect(layout.top).toBe(336)
    expect(layout.top + layout.maxHeight).toBe(636)
  })

  it('靠右边缘时向左收进视口', () => {
    const layout = layoutSelectMenu({ top: 100, bottom: 132, left: 900, width: 240 }, viewport, 120)
    expect(layout.width).toBe(240)
    expect(layout.left).toBe(1000 - 8 - 240)
  })

  it('内容短于空间时按内容高度收紧', () => {
    const layout = layoutSelectMenu({ top: 100, bottom: 132, left: 40, width: 180 }, viewport, 88)
    expect(layout.maxHeight).toBe(88)
  })
})