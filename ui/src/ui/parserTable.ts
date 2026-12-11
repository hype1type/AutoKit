/**
 * 解析结果表的纯转换：一条 `RecordRow` → 表格里那一行要显示的字。
 *
 * 只做取值和判定，不碰 DOM、不碰 store —— 这样「哪一列取哪个字段」「异常挂什么标签」
 * 都能被单测钉住，改列的时候不会牵动视图。
 *
 * 取值一律从 `record.values` 里拿（后端 `build_record` 把**勾选的输出字段**都放进去了）。
 * 用户如果在「输出字段」里取消了「尺寸规格代号」，那一列就是空的 —— 这跟卡片视图里
 * 少一行是同一件事，所以宁可显示 `—` 也不自己从编号里回推。
 */
import type { RecordRow } from '../api/parser'

/** 表头。列的顺序在这里定，宽度在 `RecordTable.vue` 的 grid 里定，两处要一起改。 */
export const TABLE_COLUMNS = ['#', '编号', '品种名称', '规格', '材料', '表面', '采用标准', '状态'] as const

/** 表格里固定显示的字段（`values` 的键）。名称列单独处理，其余按这个顺序取。 */
export const TABLE_FIELDS = {
  spec: '尺寸规格代号',
  material: '机械性能/材料代号',
  surface: '表面处理代号',
  standard: '采用标准',
  name: '品种名称'
} as const

/** 没取到值时的占位。用一个字符，别用空串 —— 空串会让「这一列没数据」和「列宽塌了」分不清。 */
export const EMPTY_CELL = '—'

export interface TableTag {
  text: string
  /** `dup` / `warn` / `err`，对应三套配色。 */
  cls: 'dup' | 'warn' | 'err'
}

export interface TableRow {
  /** 行的稳定 key：筛选、改标记都不改 `index`，所以展开状态跟着它不会错位。 */
  key: string
  index: number
  code: string
  /** 品种名称；错误行放的是错误原因。 */
  name: string
  /** 错误原因（只有错误行有）。视图靠它决定名称列是否染红。 */
  isError: boolean
  /** 行内空格后的备注，名称列右侧的灰字。 */
  remark: string
  spec: string
  material: string
  surface: string
  standard: string
  /** 行的状态类：`is-dup` / `is-warn` / `is-err` / 空。 */
  rowClass: string
  /** 编号的颜色类：`dup` / `warn` / `bad` / 空。 */
  codeClass: string
  /** 状态列里的文字标签（只表示异常；录入状态由行首圆圈表示，不重复占一格）。 */
  tag: TableTag | null
  /** 行首圆圈：`on` = 已录入、`hist` = 历史已录、空 = 未录入。 */
  mark: 'on' | 'hist' | ''
  /** 展开后要列的全部字段（后端给的 `rows` 原样保留）。 */
  detail: [string, string][]
}

function textOf(value: string | undefined): string {
  const text = (value ?? '').trim()
  return text || EMPTY_CELL
}

/** 错误行的原因：`rows` 里 `✗ 错误` 那一条的值。 */
function errorReason(record: RecordRow): string {
  for (const [label, value] of record.rows) {
    if (label.includes('错误')) return value.trim() || EMPTY_CELL
  }
  return EMPTY_CELL
}

export function tableRowOf(record: RecordRow): TableRow {
  const isError = record.kind === 'error'
  const values = record.values ?? {}
  const tag: TableTag | null =
    record.kind === 'dup'
      ? { text: '重复', cls: 'dup' }
      : record.kind === 'warn'
        ? { text: '告警', cls: 'warn' }
        : isError
          ? { text: '错误', cls: 'err' }
          : null

  const mark: TableRow['mark'] =
    record.batchMarked ? 'on' : record.historyMarked ? 'hist' : ''

  return {
    key: `${record.index}-${record.code}`,
    index: record.index,
    code: record.code,
    name: isError ? errorReason(record) : textOf(values[TABLE_FIELDS.name]),
    isError,
    remark: isError ? '' : (values['备注'] ?? '').trim(),
    spec: textOf(values[TABLE_FIELDS.spec]),
    material: textOf(values[TABLE_FIELDS.material]),
    surface: textOf(values[TABLE_FIELDS.surface]),
    standard: textOf(values[TABLE_FIELDS.standard]),
    rowClass: isError ? 'is-err' : record.kind === 'dup' ? 'is-dup' : record.kind === 'warn' ? 'is-warn' : '',
    codeClass: isError ? 'bad' : record.kind === 'dup' ? 'dup' : record.kind === 'warn' ? 'warn' : '',
    tag,
    mark,
    detail: record.rows
  }
}

export function tableRowsOf(records: readonly RecordRow[]): TableRow[] {
  return records.map(tableRowOf)
}

/**
 * 输入栏底部那行的行数：只数有内容的行。
 *
 * 与解析侧一致 —— 空行会被忽略，所以「共 n 行」如果连空行一起数，
 * 用户会看到「12 行」却只解析出 8 条，反而像丢数据。
 */
export function inputLineCount(text: string): number {
  return text.split('\n').filter((line) => line.trim()).length
}
