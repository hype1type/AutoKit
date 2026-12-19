/**
 * 线束图纸的导出动作（PNG / SVG）：整张图按边界重画，固定浅色纸。
 *
 * 从 BoardCanvas 抽出来的是「出图」这段会失败、需要提示的 IO；视口状态不进这里。
 */
import { save as saveDialog } from '@tauri-apps/plugin-dialog'
import { exportBoardPng } from '../../api/harness'
import { writeTextFile } from '../../api/system'
import { toastError, toastOk } from '../feedback'
import type { Board } from './boardModel'
import { drawBoard, paletteFor } from './boardDraw'
import { chromeExportBounds, drawBoardChrome } from './boardChrome'
import { boardToSvg } from './boardSvg'
import type { DrawingMeta } from '../drawingSheet'

export type ExportScopeKind = 'all' | 'branch' | 'feature'

export interface BoardExportState {
  kind: ExportScopeKind
  /** 标题栏数据（1.1）：给了就出带图框/图例的正式图。 */
  meta?: DrawingMeta
  branchId: string
  featureValue: string
  checked: Set<string>
  sideFocus: string
  spliceFocus: string
  flagged: Set<string>
  hoverBranch: string
  linkStyle: 'elbow' | 'diagonal'
}

/** 导出文件名：总图 / 分支 / 功能。 */
export function boardExportName(state: Pick<BoardExportState, 'kind' | 'branchId' | 'featureValue'>, ext: string): string {
  if (state.kind === 'branch' && state.branchId !== '') return `线束图-分支-${state.branchId}.${ext}`
  if (state.kind === 'feature' && state.featureValue !== '') return `线束图-功能-${state.featureValue}.${ext}`
  return `线束图-总图.${ext}`
}

/** 导出 PNG：固定 2 倍整图，不是截当前视口（截屏会带上看缩放的位置）。 */
export async function exportBoardPngFile(data: Board, state: BoardExportState): Promise<void> {
  if (data.houses.length === 0) return
  const scale = 2
  const frame = state.meta === undefined ? data.bounds : chromeExportBounds(data.bounds, state.meta)
  const w = frame.x2 - frame.x1
  const h = frame.y2 - frame.y1
  const target = document.createElement('canvas')
  target.width = Math.max(1, Math.round(w * scale))
  target.height = Math.max(1, Math.round(h * scale))
  const ctx = target.getContext('2d')
  if (ctx === null) return
  /*
   * 导出永远是**浅色纸**：这张 PNG 是要贴进工艺文件、拿去打印的。
   * 屏幕上是深色纸只因为夜里看着不刺眼，那份文件不该跟着变。
   */
  ctx.fillStyle = paletteFor(false).sheet
  ctx.fillRect(0, 0, target.width, target.height)
  ctx.scale(scale, scale)
  ctx.translate(-frame.x1, -frame.y1)
  if (state.meta !== undefined) drawBoardChrome(ctx, data.bounds, state.meta)
  drawBoard(ctx, data, {
    zoom: scale,
    checked: state.checked,
    sideFocus: state.sideFocus,
    spliceFocus: state.spliceFocus,
    flagged: state.flagged,
    branchFocus: state.hoverBranch
  })
  const name = boardExportName(state, 'png')
  const url = target.toDataURL('image/png')
  try {
    const path = await saveDialog({
      defaultPath: name,
      filters: [{ name: 'PNG 图片', extensions: ['png'] }]
    })
    if (path === null || path === '') return
    const bytes = await exportBoardPng(url.slice(url.indexOf(',') + 1), path)
    toastOk(`已导出 ${Math.round(bytes / 1024)} KB：${path}`)
  } catch (err) {
    toastError(err, '导出 PNG')
  }
}

/**
 * 导出 SVG：矢量图，放大不糊。
 *
 * 和导出 PNG 走同一套 `drawBoard`，只是把绘制指令记成 SVG 路径和文字；
 * 出图范围是当前画板（总图 / 分支 / 功能视图），固定浅色纸。
 */
export async function exportBoardSvgFile(data: Board, state: BoardExportState): Promise<void> {
  if (data.houses.length === 0) return
  const svg = boardToSvg(data, {
    zoom: 1,
    checked: state.checked,
    sideFocus: state.sideFocus,
    spliceFocus: state.spliceFocus,
    flagged: state.flagged,
    branchFocus: state.hoverBranch,
    linkStyle: state.linkStyle
  }, state.meta)
  const name = boardExportName(state, 'svg')
  try {
    const path = await saveDialog({
      defaultPath: name,
      filters: [{ name: 'SVG 矢量图', extensions: ['svg'] }]
    })
    if (path === null || path === '') return
    await writeTextFile(path, svg)
    toastOk(`已导出 SVG 矢量图（可无损放大）：${path}`)
  } catch (err) {
    toastError(err, '导出 SVG')
  }
}