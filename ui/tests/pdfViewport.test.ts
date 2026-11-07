import { beforeEach, describe, expect, it, vi } from 'vitest'
import { defineComponent, h, ref } from 'vue'
import { mount } from '@vue/test-utils'

import { usePdfViewport } from '../src/composables/usePdfViewport'
import type { RatioRect } from '../src/ui/pdfGeometry'
import type { SceneRect } from '../src/ui/pdfDraw'

/**
 * 视口是纯计算的，但它自己装 ResizeObserver、自己申请 rAF，所以得挂在组件里跑。
 * 画布元素故意不给：没有 canvas 时 `applySize` 直接返回，`draw` 也没有 ctx —— 正好
 * 把「只关心坐标」的这部分单独测掉。
 */

const SIZE = { width: 4000, height: 3000 }

function harness(options: { bitmap?: { width: number; height: number } | null } = {}) {
  const bmp = ref(options.bitmap === undefined ? SIZE : options.bitmap)
  let api: ReturnType<typeof usePdfViewport> | null = null

  const Comp = defineComponent({
    setup() {
      api = usePdfViewport({
        bitmap: () => bmp.value as unknown as ImageBitmap | null,
        rects: () => [] as SceneRect[],
        live: () => null as RatioRect | null
      })
      return () => h('div')
    }
  })

  const wrapper = mount(Comp)
  // 画布尺寸正常由 ResizeObserver 量，这里直接给：只测坐标
  api!.cw.value = 800
  api!.ch.value = 600
  return { wrapper, viewport: api!, bmp }
}

beforeEach(() => {
  vi.stubGlobal(
    'ResizeObserver',
    class {
      observe() {}
      unobserve() {}
      disconnect() {}
    }
  )
})

describe('整页适应', () => {
  it('进来就是整页：zoom = 1、没有平移', () => {
    const { viewport } = harness()
    expect(viewport.fitMode.value).toBe(true)
    expect(viewport.pan.x).toBe(0)
    expect(viewport.pan.y).toBe(0)
  })

  it('位图 4:3、画布 4:3 → 整页时正好铺满，也没有可滚的余量', () => {
    const { viewport } = harness()
    expect(viewport.geometry.value.dw).toBeCloseTo(800)
    expect(viewport.geometry.value.dh).toBeCloseTo(600)
    expect(viewport.overflow.value).toEqual({ x: 0, y: 0 })
    void SIZE
  })

  it('没有位图时几何是空的，缩放请求直接忽略', () => {
    const { viewport } = harness({ bitmap: null })
    expect(viewport.geometry.value.scale).toBe(0)
    viewport.zoomAt(2, 400, 300)
    expect(viewport.fitMode.value).toBe(true)
  })
})

describe('以光标为锚点缩放', () => {
  it('放大之后，锚点底下还是同一处页面内容', () => {
    const { viewport } = harness()
    const before = viewport.screenToPage(600, 400)
    viewport.zoomAt(2, 600, 400)
    const after = viewport.screenToPage(600, 400)

    expect(viewport.fitMode.value).toBe(false)
    expect(after.x).toBeCloseTo(before.x, 6)
    expect(after.y).toBeCloseTo(before.y, 6)
    // 放大 2 倍，可滚余量跟着出来（800*2 - 800)/2 = 400
    expect(viewport.overflow.value.x).toBeCloseTo(400)
  })

  it('缩到很小也夹在上下限里，不会缩成看不见', () => {
    const { viewport } = harness()
    for (let i = 0; i < 40; i += 1) viewport.zoomStep(-1)
    const scale = viewport.geometry.value.scale
    expect(scale).toBeGreaterThan(0)
    expect(scale).toBeCloseTo(0.2 * 0.2) // fitScale 0.2 × ZOOM_MIN 0.2
  })

  it('fitPage 把放大过的状态整个还原', () => {
    const { viewport } = harness()
    viewport.zoomAt(3, 700, 500)
    viewport.fitPage()
    expect(viewport.fitMode.value).toBe(true)
    expect(viewport.pan.x).toBe(0)
    expect(viewport.geometry.value.dw).toBeCloseTo(800)
  })
})

describe('旋转', () => {
  it('转 90° 之后重新整页：宽高对调，仍然整页可见', () => {
    const { viewport } = harness()
    viewport.zoomAt(2, 600, 400)
    viewport.turn()

    expect(viewport.fitMode.value).toBe(true)
    // 4000×3000 转 90° 变成 3000×4000，按高度撑满：600/4000 = 0.15
    expect(viewport.geometry.value.dh).toBeCloseTo(600)
    expect(viewport.geometry.value.dw).toBeCloseTo(450)
  })

  it('转四次回到原样', () => {
    const { viewport } = harness()
    const before = viewport.geometry.value.dw
    for (let i = 0; i < 4; i += 1) viewport.turn()
    expect(viewport.geometry.value.dw).toBeCloseTo(before)
  })
})

describe('平移', () => {
  it('clampPan 不让页面被推出视野：超出部分的一半，再留页面 40% 让人能拖偏看边角', () => {
    const { viewport } = harness()
    viewport.zoomAt(2, 400, 300)
    viewport.pan.x = 9999
    viewport.pan.y = -9999
    viewport.clampPan()
    // 放大 2 倍：dw=1600，超出 (1600-800)/2 = 400，再留 1600*0.4 = 640
    expect(viewport.pan.x).toBeCloseTo(1040)
    expect(viewport.pan.y).toBeCloseTo(-780)
  })

  it('整页时只允许拖偏一点点（有余量，但不至于把页面拖没）', () => {
    const { viewport } = harness()
    viewport.pan.x = 9999
    viewport.pan.y = 9999
    viewport.clampPan()
    expect(viewport.pan.x).toBeCloseTo(320)
    expect(viewport.pan.y).toBeCloseTo(240)
  })

  it('页面还没量出来时不动平移（geometry 全 0）', () => {
    const { viewport } = harness({ bitmap: null })
    viewport.pan.x = 120
    viewport.clampPan()
    expect(viewport.pan.x).toBe(120)
  })
})
