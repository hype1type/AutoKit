/**
 * 端子代号书接口（对应 carre-tauri 的 `commands/terminal.rs`）。
 *
 * 磁盘上那一份是**给人改的**，键是中文（`代号` / `别名`）；到这里一律 camelCase。
 * 翻译在后端做（`TerminalBookDto`），前端不拼中文键 —— 文件格式不该焊进界面。
 */

import { call } from './ipc'

/** 一条端子代号。 */
export interface TerminalEntry {
  /** 代号（`30` / `15a`）：这一册里的唯一键。 */
  code: string
  /** 功能名称。 */
  name?: string
  /** 别名 / 别的写法（`KL30` / `B+`）：检索与归一都认。 */
  aliases?: string[]
  /** 分组（下拉里按它分段）。 */
  group?: string
  /** 连带填的类型 / 方向 / 线径：**只填空位**。 */
  kind?: string
  dir?: string
  /** 线径 mm²（`1.5`）。 */
  wire?: number | null
  note?: string
}

/** 一册代号书。 */
export interface TerminalBook {
  id: string
  name?: string
  source?: string
  note?: string
  entries: TerminalEntry[]
}

/** 下拉用的一行。 */
export interface TerminalBookSummary {
  id: string
  name: string
  source: string
  count: number
  /** 当前在用的那一册。 */
  current: boolean
}

/** 存一册的结果：存下去了，附几条**不挡保存**的提醒（别名撞车等）。 */
export interface TerminalSaveResult {
  id: string
  warnings: string[]
}

export const books = () => call<TerminalBookSummary[]>('terminal_books')
export const book = (id: string) => call<TerminalBook>('terminal_book', { id })
export const saveBook = (book: TerminalBook) =>
  call<TerminalSaveResult>('terminal_book_save', { book })
/** 返回落进回收站的文件名（`<id>-<时间戳>.json`）。 */
export const deleteBook = (id: string) => call<string>('terminal_book_delete', { id })
export const importBook = (text: string) => call<TerminalBook>('terminal_book_import', { text })
export const currentBook = () => call<string>('terminal_current')
export const setCurrentBook = (id: string) => call<string>('terminal_set_current', { id })