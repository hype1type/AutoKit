/**
 * 图纸文档的件图：从标准件目录里按件号取已挂的图，压成内联 data URL。
 *
 * 单文件导出要能离线打开，所以图片必须内联；原图可能几 MB，按 280×220 缩成 JPEG，
 * 一份文档里十几张图也不会把 HTML 撑到几十兆。读不到图（目录里没挂 / 文件坏了）
 * 返回 null，文档里画「无图」占位，不让整份导出失败。
 */
import { imageBytes, partImages } from '../../api/image'

export async function loadPartImage(code: string, maxW = 280, maxH = 220): Promise<string | null> {
  try {
    const bundle = await partImages(code)
    const slot = bundle.slots.find((item) => item.path !== null && item.path !== '')
    if (slot?.path == null) return null
    const bytes = await imageBytes(slot.path)
    const bitmap = await createImageBitmap(new Blob([bytes]))
    const scale = Math.min(1, maxW / bitmap.width, maxH / bitmap.height)
    const w = Math.max(1, Math.round(bitmap.width * scale))
    const h = Math.max(1, Math.round(bitmap.height * scale))
    const canvas = document.createElement('canvas')
    canvas.width = w
    canvas.height = h
    const ctx = canvas.getContext('2d')
    if (ctx === null) {
      bitmap.close()
      return null
    }
    ctx.fillStyle = '#ffffff'
    ctx.fillRect(0, 0, w, h)
    ctx.drawImage(bitmap, 0, 0, w, h)
    bitmap.close()
    return canvas.toDataURL('image/jpeg', 0.85)
  } catch {
    return null
  }
}