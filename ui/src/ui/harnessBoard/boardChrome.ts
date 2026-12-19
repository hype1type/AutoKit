/**
 * 线束拓扑图的图框 / 标题栏 / 图例（1.1–1.3）。
 *
 * 只吃 Canvas 2D 指令（`SvgRecorder` 实现了其中用到的那部分），所以屏幕画布、
 * PNG 导出、SVG 导出走的是**同一套** chrome —— 不会出现「屏幕上有图框，导出来没有」。
 *
 * 图框画在内容 bounds 之外，不改 `boardLayout` 的坐标：内容本体一点不动，命中 /
 * 漫游仍按内容 bounds 算；只有 fit 与导出换用 `boardChromeLayout(...).frame`。
 */

import type { Board } from './boardModel'
import { DRAWING_COLORS, LEGEND_ITEMS, fitDrawingText, type DrawingMeta, type LegendItem } from '../drawingSheet'
import { domainColors } from '../domainColors'

type ChromeColors = Record<keyof typeof DRAWING_COLORS, string>

function chromeColors(dark: boolean): ChromeColors {
  return { ...domainColors.chrome[dark ? 'dark' : 'light'] }
}

export interface Rect {
  x: number
  y: number
  w: number
  h: number
}

export interface BoardChromeLayout {
  frame: Rect
  headerY: number
  bodyTop: number
  title: Rect
  legend: Rect
  legendCols: number
  legendRowH: number
}

const PAD_SIDE = 32
const PAD_TOP = 64
const MIN_FRAME_W = 900
const MIN_FRAME_H = 540
const GAP = 12

/**
 * 根据内容范围算整张图（含图框）的外框与底部两个面板的位置。
 * 纯几何，不依赖 ctx，可被 fit / 导出 / 测试共用。
 */
export function boardChromeLayout(content: Board['bounds'], _meta: DrawingMeta): BoardChromeLayout {
  const cw = Math.max(1, content.x2 - content.x1)
  const ch = Math.max(1, content.y2 - content.y1)
  const frameW = Math.max(cw + PAD_SIDE * 2, MIN_FRAME_W)
  const titleW = Math.min(620, Math.max(420, Math.floor(frameW * 0.46)))
  const legendW = frameW - PAD_SIDE * 2 - titleW - GAP
  const legendCols = legendW >= 560 ? 4 : legendW >= 380 ? 3 : 2
  const legendRows = Math.ceil(LEGEND_ITEMS.length / legendCols)
  const legendRowH = 21
  const legendNeeded = 34 + legendRows * legendRowH + 10
  const bottomH = Math.max(136, legendNeeded)
  const frameH = Math.max(ch + PAD_TOP + bottomH + 24, MIN_FRAME_H)
  const frame: Rect = {
    x: content.x1 - PAD_SIDE,
    y: content.y1 - PAD_TOP,
    w: frameW,
    h: frameH
  }
  // 内容在保证最小尺寸后若小于外框，水平居中；正常大图时正好等于左留白
  if (frameW > cw + PAD_SIDE * 2) frame.x = content.x1 - (frameW - cw) / 2
  const bodyBottom = frame.y + frame.h - 16
  const panelY = bodyBottom - bottomH
  return {
    frame,
    headerY: frame.y + 54,
    bodyTop: frame.y + PAD_TOP,
    title: { x: frame.x + frame.w - PAD_SIDE - titleW, y: panelY, w: titleW, h: bottomH },
    legend: { x: frame.x + PAD_SIDE, y: panelY, w: legendW, h: bottomH },
    legendCols,
    legendRowH
  }
}

/** 内容外框到图框外框的变换：导出时把整张纸（含边距）摆进图片。 */
export function chromeExportBounds(content: Board['bounds'], meta: DrawingMeta): Board['bounds'] {
  const { frame } = boardChromeLayout(content, meta)
  return { x1: frame.x, y1: frame.y, x2: frame.x + frame.w, y2: frame.y + frame.h }
}

function line(c: CanvasRenderingContext2D, x1: number, y1: number, x2: number, y2: number): void {
  c.beginPath()
  c.moveTo(x1, y1)
  c.lineTo(x2, y2)
  c.stroke()
}

function rectPath(c: CanvasRenderingContext2D, r: Rect): void {
  c.beginPath()
  c.moveTo(r.x, r.y)
  c.lineTo(r.x + r.w, r.y)
  c.lineTo(r.x + r.w, r.y + r.h)
  c.lineTo(r.x, r.y + r.h)
  c.closePath()
}

/** 圆角矩形路径，只用 boardSvg 已实现的 moveTo/lineTo/quadraticCurveTo。 */
function roundRectPath(c: CanvasRenderingContext2D, r: Rect, radius: number): void {
  const rad = Math.min(radius, r.w / 2, r.h / 2)
  c.beginPath()
  c.moveTo(r.x + rad, r.y)
  c.lineTo(r.x + r.w - rad, r.y)
  c.quadraticCurveTo(r.x + r.w, r.y, r.x + r.w, r.y + rad)
  c.lineTo(r.x + r.w, r.y + r.h - rad)
  c.quadraticCurveTo(r.x + r.w, r.y + r.h, r.x + r.w - rad, r.y + r.h)
  c.lineTo(r.x + rad, r.y + r.h)
  c.quadraticCurveTo(r.x, r.y + r.h, r.x, r.y + r.h - rad)
  c.lineTo(r.x, r.y + rad)
  c.quadraticCurveTo(r.x, r.y, r.x + rad, r.y)
  c.closePath()
}

function cell(c: CanvasRenderingContext2D, x: number, y: number, w: number, h: number, text: string, C: ChromeColors, fontPx = 8.8, bold = false): void {
  const label = fitDrawingText(text, w - 12, fontPx)
  c.font = `${bold ? '600 ' : ''}${fontPx}px Consolas, "Microsoft YaHei", monospace`
  c.fillStyle = C.ink
  c.textAlign = 'left'
  c.textBaseline = 'middle'
  c.fillText(label, x + 6, y + h / 2 + 0.5)
}

function drawLegendIcon(c: CanvasRenderingContext2D, key: LegendItem['key'], x: number, y: number, C: ChromeColors): void {
  c.save()
  c.lineWidth = 1.2
  c.setLineDash([])
  const ink = C.ink
  if (key === 'joint') {
    c.strokeStyle = ink
    line(c, x - 8, y, x + 8, y)
    line(c, x, y - 7, x, y + 7)
    c.beginPath()
    c.arc(x, y, 2.6, 0, Math.PI * 2)
    c.fillStyle = ink
    c.fill()
  } else if (key === 'cross') {
    c.strokeStyle = ink
    line(c, x - 8, y, x - 3, y)
    c.beginPath()
    c.arc(x, y, 3.2, Math.PI, 0)
    c.stroke()
    line(c, x + 3, y, x + 8, y)
    line(c, x, y - 7, x, y + 7)
  } else if (key === 'splice') {
    c.strokeStyle = C.splice
    c.lineWidth = 1.4
    c.beginPath()
    c.arc(x, y, 4.2, 0, Math.PI * 2)
    c.stroke()
    c.beginPath()
    c.arc(x, y, 1.9, 0, Math.PI * 2)
    c.fillStyle = C.splice
    c.fill()
    c.font = '7px Consolas, monospace'
    c.fillStyle = C.muted
    c.textAlign = 'left'
    c.textBaseline = 'middle'
    c.fillText('S1', x + 6, y - 4)
  } else if (key === 'ground') {
    c.strokeStyle = C.ground
    c.lineWidth = 1.3
    line(c, x, y - 7, x, y)
    line(c, x - 7, y, x + 7, y)
    line(c, x - 4.6, y + 2.4, x + 4.6, y + 2.4)
    line(c, x - 2.2, y + 4.8, x + 2.2, y + 4.8)
  } else if (key === 'branch') {
    c.strokeStyle = ink
    c.beginPath()
    c.arc(x, y, 3.8, 0, Math.PI * 2)
    c.fillStyle = C.paper
    c.fill()
    c.stroke()
    c.font = '7px Consolas, monospace'
    c.fillStyle = C.ink
    c.textAlign = 'center'
    c.textBaseline = 'middle'
    c.fillText('A', x, y + 0.5)
  } else if (key === 'openBranch') {
    c.strokeStyle = C.info
    c.setLineDash([3, 2.4])
    line(c, x - 8, y + 4, x + 2, y - 4)
    c.setLineDash([])
    c.beginPath()
    c.arc(x + 3.6, y - 5, 2.6, 0, Math.PI * 2)
    c.fillStyle = C.paper
    c.fill()
    c.stroke()
  } else if (key === 'male' || key === 'female') {
    c.strokeStyle = ink
    c.lineWidth = key === 'male' ? 1.6 : 1.3
    roundRectPath(c, { x: x - 8, y: y - 5, w: 16, h: 10 }, 3)
    c.stroke()
    if (key === 'male') {
      roundRectPath(c, { x: x - 3, y: y + 5, w: 6, h: 3.6 }, 1.2)
      c.fillStyle = ink
      c.fill()
    } else {
      roundRectPath(c, { x: x - 3, y: y + 2.2, w: 6, h: 3.6 }, 1)
      c.fillStyle = C.paper
      c.fill()
      c.stroke()
    }
  } else if (key === 'blank') {
    const g = C.muted
    c.strokeStyle = g
    line(c, x - 7, y - 1, x + 3, y - 1)
    line(c, x - 2, y - 6, x - 2, y + 4)
    c.fillStyle = g
    roundRectPath(c, { x: x + 2, y: y - 6, w: 5, h: 5 }, 1)
    c.fill()
  } else if (key === 'reserved') {
    c.strokeStyle = C.muted
    c.setLineDash([2.4, 2])
    c.beginPath()
    c.arc(x, y, 5, 0, Math.PI * 2)
    c.stroke()
    c.setLineDash([])
    c.font = '7px Consolas, monospace'
    c.fillStyle = C.muted
    c.textAlign = 'center'
    c.textBaseline = 'middle'
    c.fillText('1', x, y + 0.5)
  } else {
    c.lineWidth = 2.2
    c.strokeStyle = C.accent
    line(c, x - 8, y - 3, x + 8, y - 3)
    c.strokeStyle = C.danger
    line(c, x - 8, y + 4, x + 8, y + 4)
  }
  c.restore()
}

function drawLegend(c: CanvasRenderingContext2D, layout: BoardChromeLayout, C: ChromeColors): void {
  const r = layout.legend
  rectPath(c, r)
  c.fillStyle = C.panel
  c.fill()
  c.strokeStyle = C.border
  c.lineWidth = 1
  c.stroke()

  c.font = '600 9.5px Consolas, "Microsoft YaHei", monospace'
  c.fillStyle = C.ink
  c.textAlign = 'left'
  c.textBaseline = 'middle'
  c.fillText('图例 · 图纸符号（0.2 冻结版）', r.x + 10, r.y + 15)
  c.strokeStyle = C.border
  line(c, r.x, r.y + 26, r.x + r.w, r.y + 26)

  const colW = (r.w - 10) / layout.legendCols
  for (let i = 0; i < LEGEND_ITEMS.length; i += 1) {
    const col = i % layout.legendCols
    const row = Math.floor(i / layout.legendCols)
    const x = r.x + 10 + col * colW
    const y = r.y + 36 + row * layout.legendRowH + layout.legendRowH / 2
    drawLegendIcon(c, LEGEND_ITEMS[i].key, x + 10, y, C)
    c.font = '8.4px "Microsoft YaHei", sans-serif'
    c.fillStyle = C.ink
    c.textAlign = 'left'
    c.textBaseline = 'middle'
    c.fillText(fitDrawingText(LEGEND_ITEMS[i].label, colW - 30, 8.4), x + 24, y + 0.5)
  }
}

function drawTitleBlock(c: CanvasRenderingContext2D, r: Rect, meta: DrawingMeta, C: ChromeColors): void {
  rectPath(c, r)
  c.fillStyle = C.panel
  c.fill()
  c.strokeStyle = C.border
  c.lineWidth = 1
  c.stroke()

  const rows = [28, 22, 22, 22, 22]
  const total = rows.reduce((sum, h) => sum + h, 0)
  const scale = r.h / total
  const ys: number[] = [r.y]
  for (const h of rows) ys.push(ys[ys.length - 1] + h * scale)
  for (let i = 1; i < ys.length - 1; i += 1) {
    c.strokeStyle = C.border
    line(c, r.x, ys[i], r.x + r.w, ys[i])
  }

  // 行 0：图名 + 版本 + 图号
  const row0 = ys[1] - ys[0]
  c.font = '600 11px "Microsoft YaHei", sans-serif'
  c.fillStyle = C.ink
  c.textAlign = 'left'
  c.textBaseline = 'middle'
  const titleText = fitDrawingText(`图名  ${meta.title}`, r.w - 120, 11)
  c.fillText(titleText, r.x + 8, ys[0] + row0 / 2 + 0.5)
  c.font = '600 9.5px Consolas, monospace'
  c.fillStyle = C.accent
  c.textAlign = 'right'
  c.fillText(`版本 ${meta.version}`, r.x + r.w - 8, ys[0] + row0 / 2 + 0.5)

  // 行 1：图号 | 线束号
  const split2 = (ratio: number): number => r.x + r.w * ratio
  c.strokeStyle = C.border
  line(c, split2(0.52), ys[1], split2(0.52), ys[2])
  cell(c, r.x, ys[1], r.w * 0.52, ys[2] - ys[1], `图号  ${meta.number}`, C)
  cell(c, split2(0.52), ys[1], r.w * 0.48, ys[2] - ys[1], `线束号  ${meta.code}`, C)

  // 行 2：图幅 | 比例 | 单位 | 页次
  const c2 = [0, 0.22, 0.48, 0.7, 1]
  for (let i = 1; i < c2.length - 1; i += 1) line(c, split2(c2[i]), ys[2], split2(c2[i]), ys[3])
  const labels2 = [`图幅 ${meta.sheetSize}`, `比例 ${meta.scale}`, `单位 ${meta.unit}`, `页次 ${meta.page}/${meta.pages}`]
  for (let i = 0; i < labels2.length; i += 1) {
    cell(c, split2(c2[i]), ys[2], r.w * (c2[i + 1] - c2[i]), ys[3] - ys[2], labels2[i], C, 8.4)
  }

  // 行 3：设计 | 审核 | 批准
  const c3 = [0, 0.34, 0.67, 1]
  for (let i = 1; i < c3.length - 1; i += 1) line(c, split2(c3[i]), ys[3], split2(c3[i]), ys[4])
  const labels3 = [`设计 ${meta.designer || '—'}`, `审核 ${meta.checker || '—'}`, `批准 ${meta.approver || '—'}`]
  for (let i = 0; i < labels3.length; i += 1) {
    cell(c, split2(c3[i]), ys[3], r.w * (c3[i + 1] - c3[i]), ys[4] - ys[3], labels3[i], C, 8.4)
  }

  // 行 4：状态 | 修订摘要
  const c4 = [0, 0.58, 1]
  line(c, split2(c4[1]), ys[4], split2(c4[1]), ys[5])
  cell(c, r.x, ys[4], r.w * 0.58, ys[5] - ys[4], `状态 ${meta.status}`, C, 8.4, true)
  const rev = meta.latestRevision !== '' ? `最近修订 ${meta.date} · ${meta.latestRevision}` : `日期 ${meta.date}`
  cell(c, split2(c4[1]), ys[4], r.w * 0.42, ys[5] - ys[4], rev, C, 8.2)
}

/**
 * 画整张图框：纸底 → 外框 → 页眉 → 底部图例 + 标题栏。
 * 调用方先按 layout.frame 清屏/铺底，再画内容，再调这里（半透明填充不遮内容）。
 */
export function drawBoardChrome(ctx: CanvasRenderingContext2D, content: Board['bounds'], meta: DrawingMeta, dark = false): BoardChromeLayout {
  const C = chromeColors(dark)
  const layout = boardChromeLayout(content, meta)
  const f = layout.frame
  ctx.save()
  ctx.setLineDash([])
  ctx.globalAlpha = 1

  // 外框底纸（盖住内容之外的画布，但内容已在里面，这里先画的话不会压内容）
  rectPath(ctx, f)
  ctx.fillStyle = C.paper
  ctx.fill()

  // 双层边框
  ctx.strokeStyle = C.ink
  ctx.lineWidth = 1.8
  rectPath(ctx, f)
  ctx.stroke()
  ctx.strokeStyle = C.border
  ctx.lineWidth = 1
  rectPath(ctx, { x: f.x + 6, y: f.y + 6, w: f.w - 12, h: f.h - 12 })
  ctx.stroke()

  // 页眉
  ctx.fillStyle = C.ink
  ctx.font = '600 14px "Microsoft YaHei", sans-serif'
  ctx.textAlign = 'left'
  ctx.textBaseline = 'middle'
  ctx.fillText(fitDrawingText(`${meta.code}  ${meta.name}`, f.w * 0.56, 14), f.x + 18, f.y + 23)
  ctx.font = '9px "Microsoft YaHei", sans-serif'
  ctx.fillStyle = C.muted
  ctx.fillText(fitDrawingText(`${meta.kind} · ${meta.status}`, f.w * 0.56, 9), f.x + 18, f.y + 41)
  ctx.textAlign = 'right'
  ctx.font = '600 9.5px Consolas, "Microsoft YaHei", monospace'
  ctx.fillStyle = C.ink
  ctx.fillText(`图号 ${meta.number}  ·  第 ${meta.page} 页 / 共 ${meta.pages} 页`, f.x + f.w - 18, f.y + 23)
  ctx.font = '8.8px "Microsoft YaHei", monospace'
  ctx.fillStyle = C.muted
  ctx.fillText(`版本 ${meta.version} · ${meta.date}`, f.x + f.w - 18, f.y + 41)

  ctx.strokeStyle = C.border
  ctx.lineWidth = 1
  line(ctx, f.x + 12, layout.headerY, f.x + f.w - 12, layout.headerY)

  drawLegend(ctx, layout, C)
  drawTitleBlock(ctx, layout.title, meta, C)
  ctx.restore()
  return layout
}