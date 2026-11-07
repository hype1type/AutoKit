import { describe, expect, it } from 'vitest'

import {
  clampPan,
  clampToPage,
  clampZoom,
  computeGeometry,
  fitScale,
  hexToRgba,
  pageToScreen,
  panLimit,
  panOverflow,
  rectBetween,
  screenToPage,
  ZOOM_MAX,
  ZOOM_MIN
} from '../src/ui/pdfGeometry'

/** 一张竖版 A4 比例的「源图」（后端 2.6 倍渲染出来的像素）。 */
const SRC_W = 1240
const SRC_H = 1754
const CW = 800
const CH = 1000

function geom(overrides: Partial<Parameters<typeof computeGeometry>[0]> = {}) {
  return computeGeometry({
    cw: CW,
    ch: CH,
    zoom: 1,
    panX: 0,
    panY: 0,
    rotation: 0,
    srcW: SRC_W,
    srcH: SRC_H,
    ...overrides
  })
}

describe('fitScale', () => {
  it('整页适应是宽高同时装得下，取小的那个', () => {
    // 竖版页面放进更「矮胖」的画布：宽度不是瓶颈，高度才是
    expect(fitScale(CW, CH, SRC_W, SRC_H, 0)).toBeCloseTo(CH / SRC_H, 10)
  })

  it('旋转 90° 后按对调后的宽高算', () => {
    expect(fitScale(CW, CH, SRC_W, SRC_H, 90)).toBeCloseTo(CW / SRC_H, 10)
    expect(fitScale(CW, CH, SRC_W, SRC_H, 270)).toBeCloseTo(CW / SRC_H, 10)
  })

  it('180° 不改变宽高关系', () => {
    expect(fitScale(CW, CH, SRC_W, SRC_H, 180)).toBeCloseTo(fitScale(CW, CH, SRC_W, SRC_H, 0), 10)
  })

  it('没有位图时返回 0（调用方据此跳过绘制）', () => {
    expect(fitScale(CW, CH, 0, 0, 0)).toBe(0)
  })
})

describe('computeGeometry', () => {
  it('不平移时页面居中', () => {
    const g = geom()
    expect(g.cx).toBe(CW / 2)
    expect(g.cy).toBe(CH / 2)
  })

  it('平移量直接叠到中心上', () => {
    const g = geom({ panX: 30, panY: -20 })
    expect(g.cx).toBe(CW / 2 + 30)
    expect(g.cy).toBe(CH / 2 - 20)
  })

  it('显示宽高按缩放放大，不按画布', () => {
    const g = geom()
    expect(g.dw).toBeCloseTo(SRC_W * fitScale(CW, CH, SRC_W, SRC_H, 0), 6)
    expect(g.dh).toBeCloseTo(SRC_H * fitScale(CW, CH, SRC_W, SRC_H, 0), 6)
  })

  it('旋转 90° 后改成受画布宽度约束（竖版页转过来就变扁了）', () => {
    // 未旋转：竖版页顶满高度、左右留白；旋转后：顶满宽度、上下留白。
    // 注意 dw/dh 不能简单对调 —— 适应倍率本身也跟着变了。
    const g0 = geom()
    const g90 = geom({ rotation: 90 })
    expect(g0.dh).toBeCloseTo(CH, 6)
    expect(g0.dw).toBeLessThan(CW)
    expect(g90.dw).toBeCloseTo(CW, 6)
    expect(g90.dh).toBeLessThan(CH)
  })

  it('旋转角度换成弧度', () => {
    expect(geom({ rotation: 90 }).rad).toBeCloseTo(Math.PI / 2, 10)
    expect(geom({ rotation: 180 }).rad).toBeCloseTo(Math.PI, 10)
  })
})

describe('pageToScreen / screenToPage', () => {
  it('页面中心映射到画布中心', () => {
    const g = geom()
    const p = pageToScreen(0.5, 0.5, g, SRC_W, SRC_H)
    expect(p.x).toBeCloseTo(CW / 2, 6)
    expect(p.y).toBeCloseTo(CH / 2, 6)
  })

  it('来回换算能原样回到起点（0° / 90° / 180° / 270°）', () => {
    for (const rotation of [0, 90, 180, 270]) {
      const g = geom({ rotation, zoom: 1.7, panX: 45, panY: -33 })
      for (const [u, v] of [
        [0, 0],
        [1, 1],
        [0.25, 0.8],
        [0.5, 0.5]
      ]) {
        const screen = pageToScreen(u, v, g, SRC_W, SRC_H)
        const back = screenToPage(screen.x, screen.y, g, SRC_W, SRC_H)
        expect(back.x, `rotation=${rotation} u=${u}`).toBeCloseTo(u, 8)
        expect(back.y, `rotation=${rotation} v=${v}`).toBeCloseTo(v, 8)
      }
    }
  })

  it('旋转 90° 后页面左上角落在画布右上侧（不是左上）', () => {
    // 这条是「旋转后框和画面错位」的典型症状：坐标系没有跟着转
    const g = geom({ rotation: 90 })
    const corner = pageToScreen(0, 0, g, SRC_W, SRC_H)
    expect(corner.x).toBeGreaterThan(g.cx)
    expect(corner.y).toBeLessThan(g.cy)
  })

  it('没有位图时返回原点，不抛错', () => {
    const g = geom({ srcW: 0, srcH: 0 })
    expect(pageToScreen(0.5, 0.5, g, 0, 0)).toEqual({ x: CW / 2, y: CH / 2 })
    expect(screenToPage(10, 10, g, 0, 0)).toEqual({ x: 0, y: 0 })
  })

  it('越界坐标也照算（拖动时要把框夹回页面要用）', () => {
    const g = geom()
    const p = pageToScreen(-0.2, 1.3, g, SRC_W, SRC_H)
    const back = screenToPage(p.x, p.y, g, SRC_W, SRC_H)
    expect(back.x).toBeCloseTo(-0.2, 8)
    expect(back.y).toBeCloseTo(1.3, 8)
  })
})

describe('clampToPage', () => {
  it('夹到 0~1', () => {
    expect(clampToPage({ x: -0.5, y: 1.5 })).toEqual({ x: 0, y: 1 })
    expect(clampToPage({ x: 0.3, y: 0.7 })).toEqual({ x: 0.3, y: 0.7 })
  })
})

describe('平移范围', () => {
  it('整页适应时滚不动（没有可滚的部分）', () => {
    const g = geom()
    expect(panOverflow(g, CW, CH)).toEqual({ x: 0, y: 0 })
  })

  it('放大之后能滚出「超出画布的那一半」', () => {
    const g = geom({ zoom: 3 })
    const over = panOverflow(g, CW, CH)
    expect(over.x).toBeCloseTo((g.dw - CW) / 2, 6)
    expect(over.y).toBeCloseTo((g.dh - CH) / 2, 6)
  })

  it('平移上限比可滚范围还宽一点（能拖到边缘外看边角）', () => {
    const g = geom({ zoom: 3 })
    const limit = panLimit(g, CW, CH)
    const over = panOverflow(g, CW, CH)
    expect(limit.x).toBeGreaterThan(over.x)
    expect(limit.y).toBeGreaterThan(over.y)
  })

  it('clampPan 把页面拉回视野内', () => {
    const g = geom({ zoom: 2 })
    const pan = { x: 1e6, y: -1e6 }
    clampPan(pan, g, CW, CH)
    const limit = panLimit(g, CW, CH)
    expect(pan.x).toBeCloseTo(limit.x, 6)
    expect(pan.y).toBeCloseTo(-limit.y, 6)
  })

  it('没有位图时不动平移量（保持原样，免得来回抖）', () => {
    const g = geom({ srcW: 0, srcH: 0 })
    const pan = { x: 12, y: 34 }
    clampPan(pan, g, CW, CH)
    expect(pan).toEqual({ x: 12, y: 34 })
  })
})

describe('clampZoom', () => {
  it('夹在上下限之间', () => {
    expect(clampZoom(0.001)).toBe(ZOOM_MIN)
    expect(clampZoom(1000)).toBe(ZOOM_MAX)
    expect(clampZoom(1.5)).toBe(1.5)
  })
})

describe('rectBetween', () => {
  it('从右下往左上拖也得到正的宽高', () => {
    expect(rectBetween({ x: 0.8, y: 0.9 }, { x: 0.2, y: 0.4 })).toEqual({
      x: 0.2,
      y: 0.4,
      w: 0.6000000000000001,
      h: 0.5
    })
  })

  it('点一下（没有拖动）得到零尺寸', () => {
    expect(rectBetween({ x: 0.3, y: 0.3 }, { x: 0.3, y: 0.3 })).toEqual({ x: 0.3, y: 0.3, w: 0, h: 0 })
  })
})

describe('hexToRgba', () => {
  it('六位色值', () => {
    expect(hexToRgba('#4a69bd', 0.5)).toBe('rgba(74, 105, 189, 0.5)')
  })

  it('三位色值展开', () => {
    expect(hexToRgba('#abc', 1)).toBe('rgba(170, 187, 204, 1)')
  })

  it('认不出来的色值原样返回（画布至少还是那个色，不是透明）', () => {
    expect(hexToRgba('var(--accent)', 0.5)).toBe('var(--accent)')
    expect(hexToRgba('#12345', 0.5)).toBe('#12345')
  })
})
