/** 标准件目录接口（对应 carre-tauri 的 commands/catalog.rs）。 */

import { call } from './ipc'

/** 三个图片槽位：标准件 / 技术条件 / 规格。 */
export type SlotFlags = [boolean, boolean, boolean]

/** 目录条目本体（core 的 `CatalogEntry` 直接序列化）。 */
export interface CatalogEntry {
  code: string
  name: string
  standard: string
  remark: string
  page: number
}

export interface CatalogRow {
  code: string
  name: string
  standard: string
  remark: string
  page: number
  group: string
  /** 类别：编号第 2 个字符（Q1xx → 1） */
  category: string
  slots: SlotFlags
}

export interface GroupRow {
  key: string
  codes: string[]
  page: number
  manual: boolean
  title: string
}

/** 类别（编号第 2 个字符）：旧版目录页那一排「Q1 / Q2 …」筛选。 */
export interface CategoryRow {
  key: string
  label: string
  name: string
  count: number
}

export interface CatalogListing {
  total: number
  slotNames: string[]
  rows: CatalogRow[]
  groups: GroupRow[]
}

export interface SpecView {
  partKey: string
  sizeCode: string
  segments: Record<string, string>
  summary: string
  checkStatus: string
  checkText: string
  found: boolean
  empty: boolean
}

export interface CatalogDetail {
  row: CatalogRow
  spec: SpecView | null
  /** 槽位 → 实际读的是谁的图（同组/同标准借用）。 */
  sources: Record<string, string>
  hasFile: SlotFlags
  /** 表 / 图是从哪些编号借来的（旧版「借用来源：表/图借自 X、Y」）。 */
  borrowed: string[]
  /** 这一条用的规格表实际来自哪个编号。 */
  tableSource: string | null
}

export interface Issue {
  code: string
  title: string
  detail: string
  fix: string | null
}

export const listCatalog = () => call<CatalogListing>('list_catalog')
export const catalogCategories = () => call<CategoryRow[]>('catalog_categories')

/** 选型夹里一格的候选（规格 / 机械性能 / 表面处理）。 */
export interface PickOption {
  value: string
  note: string
}

export interface PickOptions {
  sizes: PickOption[]
  materials: PickOption[]
  surfaces: PickOption[]
}

export const pickOptions = (code: string) => call<PickOptions>('pick_options', { code })

export const searchCatalog = (keyword: string, limit?: number) =>
  call<CatalogRow[]>('search_catalog', { keyword, limit: limit ?? null })

export const catalogDetail = (code: string) => call<CatalogDetail>('get_catalog_detail', { code })

export const catalogAudit = () => call<Issue[]>('catalog_audit')
