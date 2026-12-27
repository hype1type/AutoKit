/**
 * Android 原生 select 替代表层（ui/androidSelect.ts）。
 */
import { afterEach, describe, expect, it } from 'vitest'

import { installAndroidSelectMenu, layoutSelectMenu } from '../src/ui/androidSelect'

afterEach(() => {
  document.body.innerHTML = ''
})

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

describe('installAndroidSelectMenu', () => {
  it('触摸按下阶段就拦截原生 select，并打开页面内浅色面板', () => {
    document.body.innerHTML =
      '<select><option value="text">中文</option><option value="code">代号</option></select>'
    const select = document.querySelector('select') as HTMLSelectElement
    const uninstall = installAndroidSelectMenu(document)
    const event = new Event('touchstart', { bubbles: true, cancelable: true })
    select.dispatchEvent(event)
    expect(event.defaultPrevented).toBe(true)
    const panel = document.querySelector('.asel-panel') as HTMLElement
    expect(panel).not.toBeNull()
    expect(panel.style.display).toBe('block')
    expect(Array.from(panel.querySelectorAll('.asel-item')).map((item) => item.textContent)).toEqual([
      '中文',
      '代号'
    ])
    uninstall()
  })
})