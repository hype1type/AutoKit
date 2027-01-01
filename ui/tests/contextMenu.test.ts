/**
 * 右键菜单的摆位（纯函数）。
 *
 * 这段以前有两份实现，而且都不完整：数据页只管底边、目录页连底边都不管。
 * 用例里最要紧的是「窗口比菜单还矮」这种极端情况 —— 那时怎么摆都会溢出，
 * 但要保证**菜单头**（第一项）看得见，不能算出个负数把它推到屏幕外。
 */
import { describe, expect, it } from 'vitest'

import {
  TOUCH_MENU_GAP,
  fitMenuForSubmenus,
  placeMenu,
  placeTouchMenu,
  submenuDepth,
  submenuOpensUp
} from '../src/ui/contextMenu'
import type { ContextMenuRow } from '../src/ui/contextMenu'

const SIZE = { width: 200, height: 300 }
const VIEW = { width: 1200, height: 800 }

describe('placeMenu', () => {
  it('放得下就贴着指针', () => {
    expect(placeMenu({ x: 100, y: 100 }, SIZE, VIEW)).toEqual({ x: 100, y: 100 })
  })

  it('底下放不下 → 往上收刚好贴底，不整块翻到鼠标上方', () => {
    const at = placeMenu({ x: 100, y: 760 }, SIZE, VIEW)
    expect(at.y).toBe(492)
    expect(at.x).toBe(100)
    // 鼠标仍在菜单范围内，而不是被甩到菜单外面
    expect(at.y).toBeLessThanOrEqual(760)
    expect(at.y + SIZE.height).toBeLessThanOrEqual(800)
  })

  it('右边放不下 → 往左收，但不越过左边缘', () => {
    expect(placeMenu({ x: 1150, y: 100 }, SIZE, VIEW).x).toBe(992)
    expect(placeMenu({ x: 0, y: 100 }, SIZE, VIEW).x).toBe(8)
  })

  it('窗口比菜单还矮：贴边，至少让第一项露出来', () => {
    const at = placeMenu({ x: 100, y: 200 }, SIZE, { width: 1200, height: 240 })
    expect(at.y).toBe(8)
  })

  it('左上角点右键也留 8px 边距', () => {
    expect(placeMenu({ x: 0, y: 0 }, SIZE, VIEW)).toEqual({ x: 8, y: 8 })
  })
})

describe('submenuDepth / fitMenuForSubmenus（多级子菜单摆位）', () => {
  const rows: ContextMenuRow[] = [
    { kind: 'fit', label: '适应窗口' },
    {
      kind: 'reparent-menu',
      label: '改上级…',
      children: [
        { kind: 'start', label: '作为起点' },
        {
          kind: 'reparent-kind::接插件',
          label: '接插件',
          children: [{ kind: 'reparent::n-1', label: '顶灯 1' }]
        }
      ]
    }
  ]

  it('按 children 层数算子菜单列数', () => {
    expect(submenuDepth(rows)).toBe(2)
    expect(submenuDepth(rows.slice(0, 1))).toBe(0)
  })

  it('窄窗口里把根菜单挪到能放下一整串子菜单的一侧', () => {
    // 800 宽、根宽 214、两列子菜单 404：原位 293 两边都放不下，左右两个合法位等距，取 412（左侧刚好 404）
    expect(fitMenuForSubmenus(293, 214, 404, 800)).toBe(412)
    // 有足够空间时不动
    expect(fitMenuForSubmenus(400, 214, 404, 1280)).toBe(400)
  })

  it('窗口实在放不下整串子菜单时保留原摆位，不把根菜单甩出边界', () => {
    expect(fitMenuForSubmenus(200, 214, 700, 600)).toBe(200)
  })

  it('靠下的菜单项子菜单向上展开，靠上的仍然向下展开', () => {
    expect(submenuOpensUp(0, 6)).toBe(false)
    expect(submenuOpensUp(2, 6)).toBe(false)
    expect(submenuOpensUp(4, 6)).toBe(true)
    expect(submenuOpensUp(5, 6)).toBe(true)
    expect(submenuOpensUp(0, 0)).toBe(false)
  })
})

describe('placeTouchMenu（长按菜单让开触点）', () => {
  it('触点在屏幕上半屏：菜单摆在触点下方 gap 处并水平居中，不与触点重合', () => {
    const at = placeTouchMenu({ x: 600, y: 100 }, SIZE, VIEW)
    expect(at).toEqual({ x: 500, y: 100 + TOUCH_MENU_GAP })
    // 触点不在菜单矩形内：不会压在手指下面，也不会命中圆角外的遮罩
    expect(at.y).toBeGreaterThan(100)
  })

  it('触点在屏幕下半屏：下方放不下就翻到触点上方', () => {
    const at = placeTouchMenu({ x: 600, y: 700 }, SIZE, VIEW)
    expect(at.y).toBe(700 - TOUCH_MENU_GAP - SIZE.height)
    expect(at.y + SIZE.height).toBeLessThan(700)
    expect(at.y).toBeGreaterThanOrEqual(8)
  })

  it('左右边缘夹进窗口内', () => {
    expect(placeTouchMenu({ x: 10, y: 100 }, SIZE, VIEW).x).toBe(8)
    expect(placeTouchMenu({ x: 1190, y: 100 }, SIZE, VIEW).x).toBe(992)
  })

  it('窗口比菜单还矮也至少让菜单头留在窗口里', () => {
    const at = placeTouchMenu({ x: 100, y: 200 }, SIZE, { width: 1200, height: 240 })
    expect(at.y).toBe(8)
  })
})
