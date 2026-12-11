/** 编号解析接口（对应 carre-tauri 的 commands/parser.rs）。 */

import { call } from './ipc'

export interface RecordRow {
  index: number
  code: string
  kind: 'normal' | 'dup' | 'warn' | 'error'
  title: string
  rows: [string, string][]
  plain: string
  values: Record<string, string>
  markText: string
  historyMarked: boolean
  batchMarked: boolean
}

export interface ParseBatch {
  total: number
  success: number
  fail: number
  dup: number
  newCount: number
  summary: string
  fields: string[]
  records: RecordRow[]
}

export interface ParserConfig {
  all: string[]
  defaults: string[]
  order: string[]
  checked: Record<string, boolean>
  selected: string[]
  enableDupCheck: boolean
  autoAddHistory: boolean
}

export interface HistoryRow {
  code: string
  count: number
  first: string
  last: string
}

export interface QuickResult {
  code: string
  kind: 'normal' | 'dup' | 'warn' | 'error'
  text: string
  title: string
  rows: [string, string][]
}

export interface ImportedEntry {
  code: string
  remark: string
}

export interface GroupCoverage {
  key: string
  title: string
  page: number
  codes: string[]
  total: number
  slotHave: number[]
  missing: number
  /** 这一组的图**实际存在哪个编号的目录里**（卡片上写「图来自 X」）。 */
  source: string | null
  /** 手动并出来的组（不是按页次自动分的）。 */
  manual: boolean
}

export interface CoverageBoard {
  total: number
  slotNames: string[]
  slotHave: number[]
  any: number
  missing: number
  ratio: number
  groups: GroupCoverage[]
}

export type RecordFilter = 'all' | 'dup' | 'warn' | 'error' | 'unmarked' | 'marked'

/** 六个筛子各有多少条（工具栏徽标）。判定在后端，与行数同源。 */
export interface RecordCounts {
  all: number
  dup: number
  warn: number
  error: number
  unmarked: number
  marked: number
}

/** 筛选结果和计数一起回来：徽标和行数不会来自两次不同的读取。 */
export interface FilteredRows {
  rows: RecordRow[]
  counts: RecordCounts
}

export const emptyCounts = (): RecordCounts => ({
  all: 0,
  dup: 0,
  warn: 0,
  error: 0,
  unmarked: 0,
  marked: 0
})

export const parseCodes = (text: string) => call<ParseBatch>('parse_codes', { text })
export const parserBatch = () => call<ParseBatch>('parser_batch')
export const parserClear = () => call<void>('parser_clear')

export const parserConfig = () => call<ParserConfig>('parser_config')

export const saveParserConfig = (input: {
  order: string[]
  checked: Record<string, boolean>
  enableDupCheck: boolean
  autoAddHistory: boolean
}) =>
  call<string[]>('save_parser_config', {
    order: input.order,
    checked: input.checked,
    enableDupCheck: input.enableDupCheck,
    autoAddHistory: input.autoAddHistory
  })

export const parserHistory = () => call<HistoryRow[]>('parser_history')
export const removeHistory = (code: string) => call<boolean>('remove_history', { code })
export const clearHistory = () => call<void>('clear_history')

/** 历史库回收站里的一行（删掉的历史记录，能还原 / 彻底删）。 */
export interface HistoryTrashRow {
  code: string
  count: number
  first: string
  last: string
  /** 删除时间。 */
  at: string
}

export const historyTrash = () => call<HistoryTrashRow[]>('history_trash')
export const restoreHistoryTrash = (code: string) =>
  call<void>('restore_history_trash', { code })
export const purgeHistoryTrash = (code: string) => call<boolean>('purge_history_trash', { code })
export const purgeAllHistoryTrash = () => call<number>('purge_all_history_trash')

export const markedCodes = () => call<string[]>('marked_codes')
export const setMarked = (codes: string[], marked: boolean) =>
  call<void>('set_marked', { codes, marked })
export const undoMarks = () => call<string | null>('undo_marks')
export const clearMarks = () => call<void>('clear_marks')

export const filterRecords = (filter: RecordFilter, keyword: string) =>
  call<FilteredRows>('filter_records', { filter, keyword })

export const exportText = (filter: RecordFilter, keyword: string, columns: string[] = []) =>
  call<string>('export_text_columns', { filter, keyword, columns })

/** 不传 columns = 老行为（整段卡片文本）。传了只输出这些项。 */
export const exportXlsx = (
  path: string,
  filter: RecordFilter,
  keyword: string,
  columns: string[] = []
) => call<number>('export_xlsx', { path, filter, keyword, columns })
export const exportTextFile = (
  path: string,
  filter: RecordFilter,
  keyword: string,
  columns: string[] = []
) => call<number>('export_text_file', { path, filter, keyword, columns })

export const exportCsv = (
  path: string,
  filter: RecordFilter,
  keyword: string,
  columns: string[] = []
) => call<number>('export_csv', { path, filter, keyword, columns })

export const quickLookup = (code: string) => call<QuickResult>('quick_lookup', { code })

export const importEntries = (path: string) => call<ImportedEntry[]>('import_entries', { path })

export const coverageBoard = () => call<CoverageBoard>('coverage_board')
export const missingListText = () => call<string>('missing_list_text')
export const exportMissingList = (path: string) =>
  call<number>('export_missing_list', { path })
