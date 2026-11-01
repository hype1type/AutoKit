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
    file_name: fileName ?? null,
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
    data_base64: dataBase64,
    file_name: fileName ?? null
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

export const imageTrash = () => call<TrashRow[]>('image_trash')

export const restoreTrashedImage = (file: string) =>
  call<string>('restore_trashed_image', { file })

export const purgeTrashedImage = (file: string) => call<void>('purge_trashed_image', { file })

export const copyImageToClipboard = (path: string) =>
  call<void>('copy_image_to_clipboard', { path })
