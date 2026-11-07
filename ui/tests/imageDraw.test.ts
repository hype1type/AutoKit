/**
 * 图片查看器的画法（用假的 2D 上下文记账）。
 *
 * 画出来的东西没法在 jsdom 里比对像素，但可以钉住「画了几笔、画在哪儿」——
 * 组号徽章的位置（点它要能换组）、放大镜该不该出现、太小的框要不要跳过，
 * 这些都是出错了会变成「点了没反应」的地方。
 */
import { beforeEach, describe, expect, it, vi } from 'vitest'

import {
  badgeAt,
  drawCropSelection,
  drawCrosshair,
  drawMagnifier,
  drawMarks,
  type CropMark
} from '../src/ui/imageDraw'
import type { ViewFrame } from '../src/ui/imageView'

interface Call {
  fn: string
  args: unknown[]
}

/** 只记我们关心的那几个调用，其余是空实现。 */
function fakeCtx() {
  const calls: Call[] = []
  const record =
    (fn: string) =>
    (...args: unknown[]) => {
      calls.push({ fn, args })
    }
  const ctx = {
    save: () => calls.push({ fn: 'save', args: [] }),
    restore: () => calls.push({ fn: 'restore', args: [] }),
    fillRect: record('fillRect'),
    strokeRect: record('strokeRect'),
    drawImage: record('drawImage'),
    rect: record('rect'),
    clip: () => calls.push({ fn: 'clip', args: [] }),
    beginPath: () => calls.push({ fn: 'beginPath', args: [] }),
    moveTo: record('moveTo'),
    lineTo: record('lineTo'),
    stroke: () => calls.push({ fn: 'stroke', args: [] }),
    fillText: record('fillText'),
    setLineDash: record('setLineDash'),
    translate: record('translate'),
    rotate: record('rotate'),
    scale: record('scale'),
    measureText: (text: string) => ({ width: text.length * 6 }),
    fillStyle: '',
    strokeStyle: '',
    lineWidth: 0,
    font: '',
    textBaseline: '',
    imageSmoothingEnabled: true
  }
  return { ctx: ctx as unknown as CanvasRenderingContext2D, calls }
}

const frame = (patch: Partial<ViewFrame> = {}): ViewFrame => ({
  cw: 800,
  ch: 600,
  scale: 1,
  tx: 0,
  ty: 0,
  rot: 0,
  ...patch
})

const SIZE = { w: 1000, h: 800 }

function mark(patch: Partial<CropMark> = {}): CropMark {
  return { x: 100, y: 100, w: 200, h: 100, color: '#4a69bd', label: '1', ...patch }
}

beforeEach(() => {
  // 让 cssVar 有确定的值（jsdom 里没有样式表）
  vi.spyOn(window, 'getComputedStyle').mockReturnValue({
    getPropertyValue: (name: string) => (name === '--accent' ? '#111111' : '#222222')
  } as unknown as CSSStyleDeclaration)
})

describe('drawMarks', () => {
  it('没有框就什么都不画', () => {
    const { ctx, calls } = fakeCtx()
    expect(drawMarks(ctx, frame(), SIZE, [])).toEqual([])
    expect(calls).toHaveLength(0)
  })

  it('一个框：填充 + 虚线边框 + 组号徽章，徽章框能点中', () => {
    const { ctx, calls } = fakeCtx()
    const boxes = drawMarks(ctx, frame(), SIZE, [mark()])
    expect(boxes).toHaveLength(1)
    // 像素 (100,100) 在 1:1、800x600 画布上：图心在 (400,300)，图尺寸 1000x800
    expect(boxes[0].x).toBeCloseTo(400 + (100 - 500))
    expect(boxes[0].y).toBeCloseTo(300 + (100 - 400))
    expect(calls.filter((call) => call.fn === 'fillRect').length).toBe(2)
    const dashed = calls.find((call) => call.fn === 'setLineDash')
    expect(dashed?.args[0]).toEqual([5, 3])
    expect(badgeAt(boxes, { x: boxes[0].x + 2, y: boxes[0].y + 2 })).toBe(0)
    expect(badgeAt(boxes, { x: 600, y: 500 })).toBe(-1)
  })

  it('缩到看不见的框直接跳过（不然一堆一像素的方框糊在图上）', () => {
    const { ctx } = fakeCtx()
    expect(drawMarks(ctx, frame({ scale: 0.001 }), SIZE, [mark()])).toEqual([])
  })

  it('徽章的序号跟着 marks 的下标（点它换组要换成这一块）', () => {
    const { ctx } = fakeCtx()
    const boxes = drawMarks(ctx, frame(), SIZE, [mark(), mark({ label: '2', y: 400 })])
    expect(boxes.map((box) => box.index)).toEqual([0, 1])
  })
})

describe('drawCrosshair', () => {
  it('没钉住：用主题色，画两条带 + 定位框', () => {
    const { ctx, calls } = fakeCtx()
    drawCrosshair(ctx, frame(), { x: 400, y: 300 }, false)
    const rects = calls.filter((call) => call.fn === 'fillRect')
    // 横带 + 竖带 + 两条实心细线
    expect(rects).toHaveLength(4)
    expect(rects[0].args[2]).toBe(800)
    expect(calls.filter((call) => call.fn === 'strokeRect')).toHaveLength(1)
  })

  it('钉住了：换成提醒色，并多画四个小刻度', () => {
    const { ctx, calls } = fakeCtx()
    drawCrosshair(ctx, frame(), { x: 400, y: 300 }, true)
    expect(ctx.fillStyle).toBe('#222222')
    expect(calls.filter((call) => call.fn === 'fillRect')).toHaveLength(8)
  })
})

describe('drawCropSelection', () => {
  it('按像素坐标换回屏幕，框在正确位置', () => {
    const { ctx, calls } = fakeCtx()
    drawCropSelection(ctx, frame(), SIZE, { x: 500, y: 400, w: 100, h: 50 })
    const [fill] = calls.filter((call) => call.fn === 'fillRect')
    // 像素 (500,400) → 屏幕 (400, 300)（图心处）
    expect(fill.args).toEqual([400, 300, 100, 50])
  })
})

describe('drawMagnifier', () => {
  const bitmap = { width: 1000, height: 800 } as unknown as CanvasImageSource

  it('光标在画布外 / 在原图外都不画', () => {
    const out = fakeCtx()
    drawMagnifier(out.ctx, frame(), bitmap, SIZE, { x: -5, y: 10 })
    expect(out.calls.some((call) => call.fn === 'drawImage')).toBe(false)

    const outside = fakeCtx()
    // 缩到 0.2 倍时图只占中间一小块：光标在画布右下角已经落在图外
    drawMagnifier(outside.ctx, frame({ scale: 0.2 }), bitmap, SIZE, { x: 780, y: 580 })
    expect(outside.calls.some((call) => call.fn === 'drawImage')).toBe(false)
  })

  it('正常位置：白底 + 放大的图 + 中心十字', () => {
    const { ctx, calls } = fakeCtx()
    drawMagnifier(ctx, frame(), bitmap, SIZE, { x: 400, y: 300 })
    expect(calls.filter((call) => call.fn === 'drawImage')).toHaveLength(1)
    // 中心十字 = 两条线
    expect(calls.filter((call) => call.fn === 'moveTo')).toHaveLength(2)
  })

  it('贴着右下角时放大镜往里收，不越出画布', () => {
    const { ctx, calls } = fakeCtx()
    drawMagnifier(ctx, frame({ scale: 4, tx: 0, ty: 0 }), bitmap, SIZE, { x: 780, y: 580 })
    const [clipRect] = calls.filter((call) => call.fn === 'rect')
    // 128 见方，右边最多到 800-2，左边 = 800-128-2
    expect(clipRect.args[0]).toBe(800 - 128 - 2)
    expect(clipRect.args[1]).toBe(600 - 128 - 2)
  })
})
