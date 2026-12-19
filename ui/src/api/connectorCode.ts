/**
 * 接插件代号书接口（对应 carre-tauri 的 `commands/connector_code.rs`）。
 *
 * 磁盘上的 JSON 是给人改的（中文键 `代号` / `名称` / `备注`）；到前端一律
 * camelCase，翻译在后端做。
 */

import { call } from './ipc'

/** 一条接插件代号（`CA01` / `CA-01` / `EN35`）。 */
export interface ConnectorCodeEntry {
  /** 代号（线束代号 + 序号，允许连接符）：这一册里的唯一键。 */
  code: string
  /** 分组（线束代号或自定义分组名）；空 = 按代号前缀自动识别。 */
  group?: string
  /** 用途 / 连接对象（`发动机控制模块线束连接器`）。 */
  name?: string
  /** 适用车型 / 配置说明（`两厢` / `三厢` / `带天窗`）。 */
  note?: string
}

/** 一册接插件代号书（一家公司 / 一套命名标准）。 */
export interface ConnectorCodeBook {
  id: string
  name?: string
  source?: string
  note?: string
  entries: ConnectorCodeEntry[]
}

/** 列表用的一行。 */
export interface ConnectorCodeBookSummary {
  id: string
  name: string
  source: string
  count: number
  current: boolean
}

export interface ConnectorCodeSaveResult {
  id: string
  warnings: string[]
}

export const books = () => call<ConnectorCodeBookSummary[]>('connector_code_books')
export const book = (id: string) => call<ConnectorCodeBook>('connector_code_book', { id })
export const saveBook = (book: ConnectorCodeBook) =>
  call<ConnectorCodeSaveResult>('connector_code_book_save', { book })
export const deleteBook = (id: string) => call<string>('connector_code_book_delete', { id })
export const importBook = (text: string) =>
  call<ConnectorCodeBook>('connector_code_book_import', { text })
export const currentBook = () => call<string>('connector_code_current')
export const setCurrentBook = (id: string) => call<string>('connector_code_set_current', { id })