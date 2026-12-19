/**
 * 回路图导出：SVG（矢量，放大不糊）与 2× PNG（贴工艺文件 / 打印）。
 *
 * 画布上的每个图形都用内联属性着色，所以直接把当前 `<svg>` 序列化就是完整文件；
 * 导出前由画布把配色临时切到浅色纸（屏幕深色只是看着不刺眼，文件该是白纸），
 * 序列化完成马上恢复，不等保存对话框。
 */

import { open, save as saveDialog } from '@tauri-apps/plugin-dialog'

import { exportBoardPng } from '../api/harness'
import { writeTextFile } from '../api/system'
import { LEGEND_ITEMS, type DrawingMeta } from './drawingSheet'
import { domainColors } from './domainColors'

/** 把屏幕上的 `<svg>` 序列化成独立文件（补 xmlns、宽高，去掉仅屏幕用的样式）。 */
export function schematicSvgMarkup(svg: SVGSVGElement, width: number, height: number): string {
  const clone = svg.cloneNode(true) as SVGSVGElement
  clone.setAttribute('xmlns', 'http://www.w3.org/2000/svg')
  clone.setAttribute('width', String(width))
  clone.setAttribute('height', String(height))
  clone.removeAttribute('style')
  const serializer = new XMLSerializer()
  return `<?xml version="1.0" encoding="UTF-8"?>\n${serializer.serializeToString(clone)}`
}

function xmlEsc(text: string): string {
  return String(text ?? '')
    .replace(/&/g, '&amp;')
    .replace(/</g, '&lt;')
    .replace(/>/g, '&gt;')
    .replace(/"/g, '&quot;')
}

function fitText(text: string, maxPx: number, fontPx: number): string {
  const unit = fontPx * 0.86
  const maxChars = Math.max(1, Math.floor(maxPx / unit))
  return [...text].length > maxChars ? `${[...text].slice(0, Math.max(1, maxChars - 1)).join('')}…` : text
}

/**
 * 给**工作视图**（模块 / 泳道）导出物补上正式图框页脚（1.1 / 1.3）。
 *
 * A3 图纸视图的 chrome 是 Vue 组件画在 svg 里的；模块/泳道视图屏幕上不放图框（会挡节点），
 * 但导出件不能是没有标题栏和图例的裸图。这里用纯字符串在 svg 下方拼一条页脚：
 * 图例 11 项 + 标题栏（图名/图号/版本/图幅/比例/单位/页次/设计/审核/批准/状态/修订）。
 * 纯函数，不依赖 DOM，可单测；返回的宽高给 PNG 导出用。
 */
export function withDrawingFrame(
  markup: string,
  width: number,
  height: number,
  meta: DrawingMeta
): { markup: string; width: number; height: number } {
  const chrome = domainColors.chrome.light
  const footerH = 252
  const pad = 20
  const totalH = height + footerH
  const body = markup.replace(/^<\?xml[^>]*>\s*/, '')
  const openEnd = body.indexOf('>')
  const openTag = body.slice(0, openEnd + 1)
  const closeAt = body.lastIndexOf('</svg>')
  const inner = closeAt >= 0 ? body.slice(openEnd + 1, closeAt) : body.slice(openEnd + 1)
  const viewBox = /viewBox="([^"]+)"/.exec(openTag)?.[1] ?? `0 0 ${width} ${height}`
  const legendCols = 2
  const rowH = 21
  const items = LEGEND_ITEMS.map((item, i) => {
    const col = i % legendCols
    const row = Math.floor(i / legendCols)
    const x = pad + 8 + col * 250
    const y = pad + 32 + row * rowH
    return `<circle cx="${x + 6}" cy="${y - 3}" r="3" fill="${item.key === 'splice' ? chrome.splice : chrome.ink}"/><text x="${x + 18}" y="${y}" font-size="10.5" fill="${chrome.ink}">${xmlEsc(item.label)}</text>`
  }).join('')

  const tbW = 560
  const tbX = width - pad - tbW
  const tbY = 28
  const tbH = footerH - tbY - pad
  const colA = tbX + 76
  const colB = tbX + tbW * 0.5 + 42
  const lineH = (tbH - 34) / 6
  const rows: [string, string, string, string][] = [
    ['图名', meta.title, '版本', meta.version],
    ['图号', meta.number, '图幅', meta.sheetSize],
    ['比例', meta.scale, '单位', meta.unit],
    ['页次', `${meta.page}/${meta.pages}`, '日期', meta.date],
    ['设计', meta.designer || '—', '审核', meta.checker || '—'],
    ['批准', meta.approver || '—', '状态', meta.status]
  ]
  const tbRows = rows
    .map(([k1, v1, k2, v2], i) => {
      const y = tbY + 26 + i * lineH
      return `<text x="${tbX + 6}" y="${y}" font-size="9" fill="${chrome.muted}">${xmlEsc(k1)}</text><text x="${colA}" y="${y}" font-size="9.5" fill="${chrome.ink}">${xmlEsc(fitText(v1, tbW * 0.5 - 48, 9.5))}</text><text x="${colB}" y="${y}" font-size="9" fill="${chrome.muted}">${xmlEsc(k2)}</text><text x="${colB + 30}" y="${y}" font-size="9.5" fill="${chrome.ink}">${xmlEsc(fitText(v2, tbW * 0.5 - 40, 9.5))}</text>`
    })
    .join('')
  const rev = meta.latestRevision !== '' ? ` · 最近修订：${meta.latestRevision}` : ''
  const footer = `<g transform="translate(0 ${height})">
<rect x="0" y="0" width="${width}" height="${footerH}" fill="${chrome.panel}"/>
<rect x="${pad}" y="${pad}" width="${width - pad * 2}" height="${footerH - pad * 2}" fill="none" stroke="${chrome.border}" stroke-width="1"/>
<text x="${pad + 12}" y="${pad + 16}" font-size="11" font-weight="600" fill="${chrome.ink}">图例 · 图纸符号（0.2 冻结版）${xmlEsc(rev)}</text>
${items}
<rect x="${tbX}" y="${tbY}" width="${tbW}" height="${tbH}" fill="none" stroke="${chrome.border}" stroke-width="1"/>
${tbRows}
</g>`
  const out = `<?xml version="1.0" encoding="UTF-8"?>\n<svg xmlns="http://www.w3.org/2000/svg" width="${width}" height="${totalH}" viewBox="0 0 ${width} ${totalH}" font-family="Microsoft YaHei, Consolas, sans-serif">${body.startsWith('<svg') ? `<svg x="0" y="0" width="${width}" height="${height}" viewBox="${viewBox}">${inner}</svg>` : `<g>${inner}</g>`}${footer}</svg>`
  return { markup: out, width, height: totalH }
}
export async function exportSchematicSvg(markup: string, filename: string): Promise<string | null> {
  const path = await saveDialog({
    defaultPath: filename.endsWith('.svg') ? filename : `${filename}.svg`,
    filters: [{ name: 'SVG 矢量图', extensions: ['svg'] }]
  })
  if (path === null || path === '') return null
  await writeTextFile(path, markup)
  return path
}

/** 把 SVG 光栅化成 2× PNG 写到指定路径（2.7 分页导出复用，不再弹单个保存框）。 */
export async function exportSchematicPngTo(
  markup: string,
  path: string,
  width: number,
  height: number,
  scale = 2
): Promise<{ path: string; bytes: number }> {
  const url = `data:image/svg+xml;charset=utf-8,${encodeURIComponent(markup)}`
  const image = new Image()
  await new Promise<void>((resolve, reject) => {
    image.onload = () => resolve()
    image.onerror = () => reject(new Error('SVG 转 PNG 失败'))
    image.src = url
  })
  const canvas = document.createElement('canvas')
  canvas.width = Math.max(1, Math.round(width * scale))
  canvas.height = Math.max(1, Math.round(height * scale))
  const ctx = canvas.getContext('2d')
  if (ctx === null) throw new Error('浏览器不支持 Canvas 2D')
  ctx.fillStyle = '#ffffff'
  ctx.fillRect(0, 0, canvas.width, canvas.height)
  ctx.drawImage(image, 0, 0, canvas.width, canvas.height)
  const dataUrl = canvas.toDataURL('image/png')
  const bytes = await exportBoardPng(dataUrl.slice(dataUrl.indexOf(',') + 1), path)
  return { path, bytes }
}

/** 导出 2× PNG；返回 `{ path, bytes }`（用户取消返回 null）。 */
export async function exportSchematicPng(
  markup: string,
  filename: string,
  width: number,
  height: number,
  scale = 2
): Promise<{ path: string; bytes: number } | null> {
  const path = await saveDialog({
    defaultPath: filename.endsWith('.png') ? filename : `${filename}.png`,
    filters: [{ name: 'PNG 图片', extensions: ['png'] }]
  })
  if (path === null || path === '') return null
  return exportSchematicPngTo(markup, path, width, height, scale)
}

/** 2.7 分页出图：选一个文件夹，一次写入全部页的 SVG / PNG。取消返回 null。 */
export async function pickExportDirectory(): Promise<string | null> {
  const picked = await open({
    directory: true,
    multiple: false,
    title: '选择分页导出文件夹'
  })
  return typeof picked === 'string' && picked !== '' ? picked : null
}