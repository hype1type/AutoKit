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

/**
 * 表头。列的顺序在这里定，宽度在 `RecordTable.vue` 的 grid 里定，两处要一起改。
 *
 * `key` 除了给 `v-for` 当 key，还生成表头与单元格共用的 `col-<key>` 类 ——
 * 窄窗口靠这个类整列收掉（表头和格子必须同时收，否则列宽会整体错一格）。
 */
export const TABLE_COLUMNS = [
  { key: 'idx', label: '#' },
  { key: 'code', label: '编号' },
  { key: 'name', label: '品种名称' },
  { key: 'spec', label: '规格' },
  { key: 'material', label: '材料' },
  { key: 'surface', label: '表面' },
  { key: 'standard', label: '采用标准' },
  { key: 'state', label: '状态' }
] as const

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

export interface CodeNote {
  /** 「 - 」前面那段代号，等宽字体显示，永远不截断。 */
  code: string
  /** 「 - 」后面的中文解释，灰字，放不下就省略号（完整值在悬停和展开区里）。 */
  note: string
}

/**
 * 把 `T13 - 钢 10` 拆成代号 + 解释。
 *
 * 后端给的材料/表面是「代号 - 中文名」，整串最长到 194px（`F39 - 镀锌 漂白钝化（三价铬钝化）`），
 * 一行里塞不下。整串截断的话看到的只是 `F39 - 镀…`，代号还有，解释全没了；
 * 拆开后代号一定读得到，解释按剩余宽度给 —— 这才是这两列该有的取舍。
 */
export function splitCode(text: string): CodeNote {
  const at = text.indexOf(' - ')
  if (at < 0) return { code: text, note: '' }
  return { code: text.slice(0, at).trim(), note: text.slice(at + 3).trim() }
}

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
