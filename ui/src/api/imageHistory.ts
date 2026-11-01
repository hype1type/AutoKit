/** 图片编辑历史接口（对应 carre-tauri 的 commands/image_history.rs）。 */

import { call } from './ipc'

export interface ImageEditRow {
  index: number
  time: string
  code: string
  slot: string
  action: string
  note: string
  before: string | null
  after: string | null
  delta: string
  hasBackup: boolean
  thumb: string | null
}

export const imageHistory = () => call<ImageEditRow[]>('image_history')
export const imageHistoryStats = () => call<[number, number]>('image_history_stats')
export const imageHistoryUsage = () => call<string>('image_history_usage')
export const imageHistoryDir = () => call<string>('image_history_dir')
export const imageHistoryBackup = (index: number) =>
  call<string | null>('image_history_backup', { index })
export const rollbackImage = (index: number) => call<string>('rollback_image', { index })
export const undoLastImageEdit = () => call<string | null>('undo_last_image_edit')
export const forgetImage = (index: number) => call<string>('forget_image', { index })
export const forgetAllImages = () => call<number>('forget_all_images')
