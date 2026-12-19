/**
 * 线束代号书的纯逻辑：排序、校验、中文键 JSON 导出 / 最小示例。
 */
import type { HarnessCodeBook, HarnessCodeEntry } from '../api/harnessCode'

/** 排过序的一份副本（按代号字母序，不动入参）。 */
export function sortedEntries(book: HarnessCodeBook | null): HarnessCodeEntry[] {
  return [...(book?.entries ?? [])].sort((a, b) =>
    a.code.localeCompare(b.code, 'zh-Hans-CN', { sensitivity: 'base' })
  )
}

/** 条目里有没有空代号（保存前挡一下）。 */
export function blankCodeOf(entries: HarnessCodeEntry[]): number {
  return entries.findIndex((e) => !(e.code ?? '').trim())
}

/** 一条空条目。 */
export function blankEntry(): HarnessCodeEntry {
  return { code: '', name: '', note: '' }
}

/** 新建一册的本地草稿：填好第一条代号再保存才落盘。 */
export function newBookDraft(name = '新公司'): HarnessCodeBook {
  return { id: '', name, source: '自定义', note: '', entries: [blankEntry()] }
}

/** 接插件编号示例：线束代号 + 两位序号（`EN` + 3 → `EN03`）。 */
export function connectorCodeSample(code: string, serial: number): string {
  const base = (code ?? '').trim() || 'EN'
  return `${base}${String(Math.max(0, Math.trunc(serial))).padStart(2, '0')}`
}

/** 最小可导入示例（设置页「复制最小示例」用）。 */
export function minimalBookJson(): string {
  return JSON.stringify(
    {
      名称: 'XX 公司线束代号表',
      条目: [
        { 代号: 'EN', 名称: '发动机线束', 备注: '' },
        { 代号: 'CA', 名称: '发动机舱线束', 备注: '' }
      ]
    },
    null,
    2
  )
}

/** 导出成磁盘同款中文键 JSON（能直接再导入）。 */
export function bookToJson(book: HarnessCodeBook): string {
  return JSON.stringify(
    {
      格式版本: 1,
      id: book.id,
      名称: book.name ?? book.id,
      来源: book.source ?? '',
      备注: book.note ?? '',
      条目: (book.entries ?? []).map((entry) => ({
        代号: entry.code ?? '',
        名称: entry.name ?? '',
        备注: entry.note ?? ''
      }))
    },
    null,
    2
  )
}