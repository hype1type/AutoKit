/** 图片接口（对应 carre-tauri 的 commands/image.rs）。 */

import { call } from './ipc'

export interface SlotInfo {
  slot: string
  path: string | null
  owner: string | null
  bytes: number
  rotation: number
  note: string
  page: number
}

export interface SlotBundle {
  code: string
  slots: SlotInfo[]
}

export interface TrashRow {
  file: string
  code: string
  slot: string
  time: string
  original: string
  sizeText: string
  canRestore: boolean
  path: string
}

export interface CropRect {
  x: number
  y: number
  w: number
  h: number
}

/** 取图片原始字节（二进制 IPC，不是 base64）。 */
export async function imageBytes(path: string): Promise<ArrayBuffer> {
  return await call<ArrayBuffer>('read_image', { path })
}

/** 取缩略图字节（96px，core 会缓存到磁盘）。 */
export async function thumbBytes(path: string): Promise<ArrayBuffer> {
  return await call<ArrayBuffer>('thumb_image', { path })
}

/** 把字节变成能画进 canvas 的位图。 */
export async function imageBitmap(path: string): Promise<ImageBitmap> {
  const bytes = await imageBytes(path)
  return await createImageBitmap(new Blob([bytes]))
}

export const slotImages = (code: string) => call<SlotBundle>('slot_images', { code })

/**
 * 按**零件编号**查它在标准件目录里挂的图（知识工程块「产品」按钮用）。
 *
 * 与 `slotImages` 的区别只在于先归一：`Q11000` 会落到品种代号 `Q110`，
 * 图和校核文件都挂在那上面。归一规则在后端（与校核同一个 `key_of`）。
 */
export const partImages = (code: string) => call<SlotBundle>('part_images', { code })

/**
 * 在资源管理器里打开这个编号的图片文件夹（旧版图片工具条的「打开文件夹」）。
 *
 * 返回真正打开的目录路径；这个编号还没有独立目录时后端会退到 `images/`。
 */
export const openImageFolder = (code: string, slot?: string) =>
  call<string>('open_image_folder', { code, slot: slot ?? null })

export const getRotation = (path: string) => call<number>('get_rotation', { path })

export const setRotation = (path: string, degrees: number) =>
  call<number>('set_rotation', { path, degrees })

/** 挂图（可选：文件名 / 页次 / 说明 —— 对应旧版「导入图片」对话框）。 */
export const attachImageFile = (
  code: string,
  slot: string,
  path: string,
  fileName?: string,
  page?: number,
  note?: string
) =>
  call<string>('attach_image_file', {
    code,
    slot,
    path,
    fileName: fileName ?? null,
    page: page ?? null,
    note: note ?? null
  })

/** 默认文件名（对话框预填用，规则在 core 的 `specs::default_image_name`）。 */
export const defaultImageName = (code: string, slot: string, source: string) =>
  call<string>('default_image_name', { code, slot, source })

export const attachImageData = (code: string, slot: string, dataBase64: string, fileName?: string) =>
  call<string>('attach_image_data', {
    code,
    slot,
    dataBase64: dataBase64,
    fileName: fileName ?? null
  })

export const detachImage = (code: string, slot: string) =>
  call<string | null>('detach_image', { code, slot })

export const swapImageSlots = (code: string, a: string, b: string) =>
  call<boolean>('swap_image_slots', { code, a, b })

export const cropToSlot = (
  code: string,
  slot: string,
  source: string,
  rect: CropRect,
  rotation: number,
  note?: string
) =>
  call<string>('crop_to_slot', {
    code,
    slot,
    source,
    rect,
    rotation,
    note: note ?? null
  })

/** 多框裁剪里的一块：自带源图（技术条件 / 规格可能一起裁）。坐标是**转正后**的像素。 */
export interface SourcedCropRect {
  source: string
  rotation: number
  x: number
  y: number
  w: number
  h: number
}

/**
 * 多框裁剪挂图：同一个槽位的几块上下拼成一张（旧版「生成并挂图」）。
 *
 * 文件名固定 `{编号}-{槽位}-裁剪.png`，重裁就是覆盖上一张；挂完把整组的这一槽位
 * 指到这个编号（同组兄弟立刻读到同一张图）。
 */
export const cropRectsToSlot = (code: string, slot: string, rects: SourcedCropRect[]) =>
  call<string>('crop_rects_to_slot', { code, slot, rects })

export const imageTrash = () => call<TrashRow[]>('image_trash')
export const restoreTrashedImage = (file: string) =>
  call<string>('restore_trashed_image', { file })

export const purgeTrashedImage = (file: string) => call<void>('purge_trashed_image', { file })

export const copyImageToClipboard = (path: string) =>
  call<void>('copy_image_to_clipboard', { path })
