/**
 * 线束代号书接口（对应 carre-tauri 的 `commands/harness_code.rs`）。
 *
 * 磁盘上的 JSON 是给人改的（中文键 `代号` / `名称` / `备注`）；到前端一律
 * camelCase，翻译在后端做。
 */

import { call } from './ipc'

/** 一条线束代号。 */
export interface HarnessCodeEntry {
  /** 线束代号（`EN` / `CA` / `IP`）：这一册里的唯一键。 */
  code: string
  /** 线束名称（`发动机线束`）。 */
  name?: string
  /** 说明（机型限制 / 包含哪些门线束等）。 */
  note?: string
}

/** 一册线束代号书（一家公司 / 一套标准）。 */
export interface HarnessCodeBook {
  id: string
  name?: string
  source?: string
  note?: string
  entries: HarnessCodeEntry[]
}

/** 列表用的一行。 */
export interface HarnessCodeBookSummary {
  id: string
  name: string
  source: string
  count: number
  current: boolean
}

export interface HarnessCodeSaveResult {
  id: string
  warnings: string[]
}

export const books = () => call<HarnessCodeBookSummary[]>('harness_code_books')
export const book = (id: string) => call<HarnessCodeBook>('harness_code_book', { id })
export const saveBook = (book: HarnessCodeBook) =>
  call<HarnessCodeSaveResult>('harness_code_book_save', { book })
export const deleteBook = (id: string) => call<string>('harness_code_book_delete', { id })
export const importBook = (text: string) => call<HarnessCodeBook>('harness_code_book_import', { text })
export const currentBook = () => call<string>('harness_code_current')
export const setCurrentBook = (id: string) => call<string>('harness_code_set_current', { id })