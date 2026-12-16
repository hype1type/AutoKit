/**
 * 回路图导出：SVG（矢量，放大不糊）与 2× PNG（贴工艺文件 / 打印）。
 *
 * 画布上的每个图形都用内联属性着色，所以直接把当前 `<svg>` 序列化就是完整文件；
 * 导出前由画布把配色临时切到浅色纸（屏幕深色只是看着不刺眼，文件该是白纸），
 * 序列化完成马上恢复，不等保存对话框。
 */

import { save as saveDialog } from '@tauri-apps/plugin-dialog'

import { exportBoardPng } from '../api/harness'
import { writeTextFile } from '../api/system'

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

/** 导出 SVG；返回保存路径（用户取消返回 null）。 */
export async function exportSchematicSvg(markup: string, filename: string): Promise<string | null> {
  const path = await saveDialog({
    defaultPath: filename.endsWith('.svg') ? filename : `${filename}.svg`,
    filters: [{ name: 'SVG 矢量图', extensions: ['svg'] }]
  })
  if (path === null || path === '') return null
  await writeTextFile(path, markup)
  return path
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