/** 目录条目编辑历史（对应 carre-tauri 的 commands/catalog_edits.rs）。 */

import { call } from './ipc'

export interface EntryFieldChange {
  field: string
  from: string
  to: string
}

export interface EntrySnapshot {
  name: string
  standard: string
  remark: string
  page: number
}

export interface EntryEditRow {
  /** 在记录列表里的下标（0 = 最新），还原时用它。 */
  index: number
  at: string
  code: string
  name: string
  changes: EntryFieldChange[]
  before: EntrySnapshot
  /** 这条编号现在还在目录里吗（不在就还原不了）。 */
  exists: boolean
}

/** 读编辑历史；`code` 给定时只看这一条编号。 */
export const catalogEdits = (code?: string | null) =>
  call<EntryEditRow[]>('catalog_edits', { code: code || null })

/** 还原到某条记录「改动前」的样子（本身也记一条）。返回编号。 */
export const revertCatalogEdit = (index: number) =>
  call<string>('revert_catalog_edit', { index })

export const clearCatalogEdits = () => call<number>('clear_catalog_edits')
