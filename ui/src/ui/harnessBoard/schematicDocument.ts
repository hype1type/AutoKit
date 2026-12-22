/** 渲染原理图式线束图为独立 SVG 字符串（出图 / 文档导出共用）。 */
import { createApp, h, nextTick } from 'vue'

import type { DrawingMeta } from '../drawingSheet'
import type { HarnessSchematicBoard } from './schematicModel'
import { diagramFrameOf } from './diagramDocument'
import HarnessSchematicDocument from './HarnessSchematicDocument.vue'

export async function renderHarnessSchematicSvg(
  board: HarnessSchematicBoard,
  meta: DrawingMeta,
  title: string,
  subtitle: string
): Promise<string> {
  if (typeof document === 'undefined') return ''
  const frame = diagramFrameOf(board.bounds)
  const host = document.createElement('div')
  const app = createApp({
    render: () =>
      h(HarnessSchematicDocument, {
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