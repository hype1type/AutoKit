/** 目录分组 / 条目编辑接口（对应 carre-tauri 的 commands/catalog_group.rs）。 */

import { call } from './ipc'
import type { CatalogEntry } from './catalog'

export interface GroupContext {
  code: string
  group: string
  members: string[]
  manual: boolean
  shares: Record<string, string>
}

export const groupContext = (code: string) => call<GroupContext>('group_context', { code })
export const mergeGroup = (codes: string[]) => call<string>('merge_group', { codes })
export const splitGroup = (codes: string[]) => call<void>('split_group', { codes })
export const clearGroup = (codes: string[]) => call<void>('clear_group', { codes })
export const setGroupShare = (source: string, purpose: string) =>
  call<void>('set_group_share', { source, purpose })
export const clearGroupShare = (code: string, purpose?: string) =>
  call<void>('clear_group_share', { code, purpose: purpose ?? null })

export const catalogEntry = (code: string) => call<CatalogEntry>('catalog_entry', { code })

export const updateCatalogEntry = (input: {
  code: string
  name: string
  standard: string
  remark: string
  page: number
}) =>
  call<void>('update_catalog_entry', {
    code: input.code,
    name: input.name,
    standard: input.standard,
    remark: input.remark,
    page: input.page
  })
