/**
 * 把新画板引擎的物理线束图渲染成独立 SVG 字符串（供文档导出 / HTML 预览）。
 *
 * 只挂载 `HarnessDiagramDocument`（内部就是 `HarnessDiagramLayer`），
 * 与工作台共用同一套绘制规则，不调用旧 Canvas 渲染器。
 */
import { createApp, h, nextTick } from 'vue'

import type { DrawingMeta } from '../drawingSheet'
import type { Board } from './boardModel'
import HarnessDiagramDocument from './HarnessDiagramDocument.vue'

export interface DiagramFrame {
  x1: number
  y1: number
  x2: number
  y2: number
}

const PAD_SIDE = 32
const PAD_TOP = 64
const PAD_BOTTOM = 76
const MIN_W = 900
const MIN_H = 540

/** 现代线束图图框：与工作台同一套页边距（页眉 64 / 标题栏与图例 76 / 左右 32）。 */
export function diagramFrameOf(bounds: Board['bounds']): DiagramFrame {
  const cw = Math.max(1, bounds.x2 - bounds.x1)
  const ch = Math.max(1, bounds.y2 - bounds.y1)
  const w = Math.max(cw + PAD_SIDE * 2, MIN_W)
  const h = Math.max(ch + PAD_TOP + PAD_BOTTOM, MIN_H)
  const x1 = bounds.x1 - (w - cw) / 2
  const y1 = bounds.y1 - PAD_TOP
  return { x1, y1, x2: x1 + w, y2: y1 + h }
}

export async function renderHarnessDiagramSvg(
  board: Board,
  meta: DrawingMeta,
  title: string,
  subtitle: string
): Promise<string> {
  if (typeof document === 'undefined') return ''
  const frame = diagramFrameOf(board.bounds)
  const host = document.createElement('div')
  const app = createApp({
    render: () =>
      h(HarnessDiagramDocument, {
        board,
        frame,
        meta,
        title,
        subtitle
      })
  })
  app.mount(host)
  await nextTick()
  const svg = host.querySelector('svg')?.outerHTML ?? ''
  app.unmount()
  return svg
}