/**
 * 图片查看器的坐标换算（纯函数）。
 *
 * 三套坐标系混一次，表现就是「框选整体偏一格」「放大镜看的不是光标下那个点」——
 * 都是肉眼不容易发现、但会让裁剪结果错位的毛病。这里按性质钉：
 * 两组换算必须互逆、缩放的锚点必须不动。
 */
import { describe, expect, it } from 'vitest'

import {
  clampPan,
  clampToImage,
  clientToCanvas,
  fitView,
  rectBetween,
  rotatedSize,
  rotatedToScreen,
  screenToRotated,
  screenToSource,
  zoomAt,
  type ViewFrame
} from '../src/ui/imageView'

const frame = (patch: Partial<ViewFrame> = {}): ViewFrame => ({
  cw: 800,
  ch: 600,
  scale: 1,
  tx: 0,
  ty: 0,
  rot: 0,
  ...patch
})

describe('rotatedSize', () => {
  it('0° / 180° 不变，90° / 270° 对调', () => {
    expect(rotatedSize(400, 300, 0)).toEqual({ w: 400, h: 300 })
    expect(rotatedSize(400, 300, 180)).toEqual({ w: 400, h: 300 })
    expect(rotatedSize(400, 300, 90)).toEqual({ w: 300, h: 400 })
    expect(rotatedSize(400, 300, 270)).toEqual({ w: 300, h: 400 })
  })
})

describe('clientToCanvas', () => {
  it('页面字号 CSS zoom 后按缩放比还原到画布本地坐标', () => {
    // 画布本地 500×400，zoom 1.5 后视觉 750×600，左上角在 (100, 80)
    const bounds = { left: 100, top: 80, width: 750, height: 600 }
    expect(clientToCanvas({ x: 400, y: 380 }, bounds, { w: 500, h: 400 })).toEqual({
      x: 200,
      y: 200
    })
  })

  it('没有缩放时与直接相减一致，尺寸为 0 不产生 NaN', () => {
    const bounds = { left: 10, top: 20, width: 500, height: 400 }
    expect(clientToCanvas({ x: 110, y: 120 }, bounds, { w: 500, h: 400 })).toEqual({
      x: 100,
      y: 100
    })
    expect(clientToCanvas({ x: 110, y: 120 }, { ...bounds, width: 0, height: 0 }, { w: 500, h: 400 })).toEqual({
      x: 100,
      y: 100
    })
  })
})

describe('fitView', () => {
  it('竖长条按宽度铺满，且绝不超过 1 倍（撑大只会糊）', () => {
    const tall = fitView(800, 600, { w: 1000, h: 3000 })
    expect(tall.scale).toBeCloseTo(0.784)
    expect(tall.tx).toBe(0)
    // 纵向超出：贴顶（图顶落在 0）
    expect(600 / 2 + tall.ty - (3000 * tall.scale) / 2).toBeCloseTo(0)

    const small = fitView(800, 600, { w: 300, h: 200 })
    expect(small.scale).toBeCloseTo(0.98)
    // 没超出：居中
    expect(small.ty).toBe(0)
  })

  it('空图不除零', () => {
    expect(fitView(800, 600, { w: 0, h: 0 })).toEqual({ scale: 1, tx: 0, ty: 0 })
  })
})

describe('clampPan', () => {
  it('图比画布小时最多拖 40px（留白就留白）', () => {
    expect(clampPan(500, -500, { w: 100, h: 100 }, 1, 800, 600)).toEqual({ tx: 40, ty: -40 })
  })

  it('图比画布大时能拖到边对齐，再放宽 40px', () => {
    // 2000 宽在 800 的画布上：half = 600，上限 640
    expect(clampPan(9999, 0, { w: 2000, h: 100 }, 1, 800, 600).tx).toBe(640)
  })

  it('空图原样返回', () => {
    expect(clampPan(7, 8, { w: 0, h: 0 }, 1, 800, 600)).toEqual({ tx: 7, ty: 8 })
  })
})

describe('zoomAt', () => {
  it('光标下面那个源图像素，缩放前后不动（这是「以光标为中心」的定义）', () => {
    const before = frame({ scale: 0.5, tx: 30, ty: -20 })
    const at = { x: 620, y: 180 }
    const px = screenToSource(before, { w: 4000, h: 3000 }, at)
    const next = zoomAt(before, 1.25, at, { w: 4000, h: 3000 })
    const after = { ...before, ...next }
    const px2 = screenToSource(after, { w: 4000, h: 3000 }, at)
    expect(px2.x).toBeCloseTo(px.x, 6)
    expect(px2.y).toBeCloseTo(px.y, 6)
    expect(next.scale).toBeCloseTo(0.625)
  })

  it('缩放下限 0.05 / 上限 16', () => {
    expect(zoomAt(frame({ scale: 1 }), 1000, { x: 0, y: 0 }, { w: 100, h: 100 }).scale).toBe(16)
    expect(zoomAt(frame({ scale: 1 }), 0.0001, { x: 0, y: 0 }, { w: 100, h: 100 }).scale).toBe(0.05)
  })

  it('缩放之后马上夹一次平移（不然能缩到只剩个角还继续往外拖）', () => {
    const next = zoomAt(frame({ scale: 1, tx: 9999 }), 2, { x: 800, y: 600 }, { w: 100, h: 100 })
    expect(Math.abs(next.tx)).toBeLessThanOrEqual(40)
  })
})

describe('转正后像素 ↔ 屏幕', () => {
  it('中心点互逆（四个旋转角都对）', () => {
    for (const rot of [0, 90, 180, 270]) {
      const f = frame({ rot, scale: 1.7, tx: 12, ty: -9 })
      const size = rotatedSize(400, 300, rot)
      const p = rotatedToScreen(f, size, { x: size.w / 2, y: size.h / 2 })
      // 图心 = 画布中心 + 平移
      expect(p.x).toBeCloseTo(f.cw / 2 + f.tx)
      expect(p.y).toBeCloseTo(f.ch / 2 + f.ty)
      const back = screenToRotated(f, size, p)
      expect(back.x).toBeCloseTo(size.w / 2)
      expect(back.y).toBeCloseTo(size.h / 2)
    }
  })

  it('任意点互逆（带缩放和平移）', () => {
    const f = frame({ rot: 90, scale: 2.5, tx: -40, ty: 33 })
    const size = rotatedSize(1200, 800, 90)
    const p = rotatedToScreen(f, size, { x: 100, y: 700 })
    const back = screenToRotated(f, size, p)
    expect(back.x).toBeCloseTo(100)
    expect(back.y).toBeCloseTo(700)
  })
})

describe('screenToSource', () => {
  it('没转过：中心就是图心', () => {
    const f = frame({ scale: 2 })
    expect(screenToSource(f, { w: 400, h: 300 }, { x: 400, y: 300 })).toEqual({ x: 200, y: 150 })
  })

  it('转了 90°：屏幕右边那一格对应源图的上方', () => {
    const f = frame({ rot: 90, scale: 1 })
    // 屏幕中心右边 10px → 源图中心上方 10px（画布旋转是顺时针）
    const p = screenToSource(f, { w: 400, h: 300 }, { x: f.cw / 2 + 10, y: f.ch / 2 })
    expect(p.x).toBeCloseTo(200)
    expect(p.y).toBeCloseTo(140)
  })
})

describe('clampToImage / rectBetween', () => {
  it('框拖出图外不会出现负坐标', () => {
    expect(clampToImage({ x: -30, y: 999 }, { w: 100, h: 50 })).toEqual({ x: 0, y: 50 })
  })

  it('两个对角点 → 正矩形（反着拖也一样）', () => {
    expect(rectBetween({ x: 90, y: 80 }, { x: 10, y: 20 })).toEqual({ x: 10, y: 20, w: 80, h: 60 })
  })
})
