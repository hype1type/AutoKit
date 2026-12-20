/**
 * 条目页 → PDF 的「纸面内容」：把页面数据整理成只够画纸的结构（纯函数，可单测）。
 *
 * 为什么单独一层：视图里只该出现「怎么画」，而「打印什么 / 按什么顺序 / 哪些块不上纸」
 * 是能写错的判断。写错了界面不会报错，只是打出来少了一行 —— 那种问题只能靠用例钉住。
 *
 * 两个口径：
 * * **块**和界面上查看态一样（顺序、分组都照原样），默认全部上纸；预览侧边栏可以按块键
 *   把这一次不上纸的块挑出来（不改模板、不落盘）；
 * * **表格**按列值拼成二维文本，列宽取 `payload.widths` 折算成百分比，和界面比例一致。
 */
import type { BlockDef, ColumnDef, Entry, PagePayload, TableRow } from '../api/pages'

/**
 * 「按旧规则隐藏」对应的块类型：图片、附件、脚本、CATIA 宏。
 * 旧版 PDF 默认把这四类筛掉；现在它们默认也上纸，只作为侧边栏的一键预设。
 */
export const LEGACY_HIDDEN_KINDS = ['图片', '附件', '脚本', 'CATIA宏'] as const

/** 纸上的一列。宽度是**百分比**（合计 100），这样纸宽变了比例也不变。 */
export interface PrintColumn {
  key: string
  label: string
  unit: string
  /** `left` / `center` / `right` */
  align: string
  width: number
}

/** 纸上的一张表。`rows` 已经是按列顺序取好的文本，空值就是空串。 */
export interface PrintTable {
  /** 表名（表格块用它当小标题；页面那张共用的表留空）。 */
  label?: string
  columns: PrintColumn[]
  rows: string[][]
}

export interface PrintEntry {
  /** 原条目（块值还得交给 `EntryForm` 画，不在这里转文本）。 */
  entry: Entry
  title: string
  /** 页面级那张共用的表（模板的 `表`）。 */
  table: PrintTable | null
  /** 表格块：一条记录里可以有好几张，按模板里的顺序排。没建表时是空的。 */
  tables?: PrintTable[]
}

export interface PrintSheet {
  pageTitle: string
  note: string
  templateName: string
  /** 导出时间（页头一行，让人知道这纸是什么时候打的）。 */
  time: string
  /** 已去掉本次不上纸的块和表格块（表格单独按表排），所有条目共用。 */
  blocks: BlockDef[]
  /** 模板里可上纸的块总数（隐藏前；用来区分「全部被隐藏」和「模板本来就没有块」）。 */
  totalBlocks: number
  entries: PrintEntry[]
  /** 只导了一条（页头就不写「共 N 条」）。 */
  single: boolean
}

/** 侧边栏列出的块：分隔线本来就不参与表单渲染，不列出来免得勾了没反应。 */
export function outlineBlocks(blocks: BlockDef[]): BlockDef[] {
  return blocks.filter((block) => block.类型 !== '分隔线')
}

/** 「按旧规则隐藏」要勾上的块键：图片 / 附件 / 脚本 / CATIA 宏。 */
export function legacyHiddenKeys(blocks: BlockDef[]): string[] {
  return blocks
    .filter((block) => (LEGACY_HIDDEN_KINDS as readonly string[]).includes(block.类型))
    .map((block) => block.键)
}

/** 把数组 / Set 统一成集合；空值当没有隐藏块。 */
function hiddenSetOf(keys?: ReadonlySet<string> | readonly string[] | null): Set<string> {
  if (!keys) return new Set()
  return keys instanceof Set ? new Set(keys) : new Set(keys)
}

/**
 * 交给 `EntryForm` 的块：去掉分隔线（表单不画）、表格块（单独按表排，交给表单会
 * 出现那个虚拟滚动控件被裁掉的一截）和本次勾了「不上纸」的块键。
 */
export function printableBlocks(
  blocks: BlockDef[],
  hiddenKeys: ReadonlySet<string> | readonly string[] = []
): BlockDef[] {
  const hidden = hiddenSetOf(hiddenKeys)
  return blocks.filter(
    (block) => block.类型 !== '分隔线' && block.类型 !== '表格' && !hidden.has(block.键)
  )
}

/** 列的对齐：core 存「左 / 中 / 右」，模板编辑器里是「居左 / 居中 / 居右」，两种都认。 */
export function alignOf(raw: string): string {
  const text = (raw ?? '').trim()
  if (text.includes('中')) return 'center'
  if (text.includes('右')) return 'right'
  return 'left'
}

/** 列宽（像素）→ 百分比。全都没有就均分；个别是 0 的按平均补，免得那一列被挤没。 */
export function widthPercents(widths: number[] | undefined, count: number): number[] {
  if (count <= 0) return []
  const raw = Array.from({ length: count }, (_, index) => {
    const value = Number(widths?.[index] ?? 0)
    return Number.isFinite(value) && value > 0 ? value : 0
  })
  const positive = raw.filter((value) => value > 0)
  if (positive.length === 0) {
    return raw.map(() => Number((100 / count).toFixed(2)))
  }
  const average = positive.reduce((sum, value) => sum + value, 0) / positive.length
  const filled = raw.map((value) => (value > 0 ? value : average))
  const total = filled.reduce((sum, value) => sum + value, 0)
  return filled.map((value) => Number(((value / total) * 100).toFixed(2)))
}

/** 一张表的表头文字：多段表头拼成一行（打印不搞两行表头，纸面没那么多地方）。 */
function labelOf(column: ColumnDef): string {
  const parts = (column.表头 ?? []).map((part) => (part ?? '').trim()).filter(Boolean)
  return parts.length > 0 ? parts.join(' ') : (column.键 ?? '')
}

/**
 * 条目的表格 → 纸面表格。没列、没行就返回 `null`（空表打出来只有一圈框，没意义）。
 *
 * `columns` / `widths` 都由调用方给：列可能来自条目自己（`表列`），也可能是模板定义
 * 算出来的，这一层不猜。
 */
export function printTable(
  entry: Entry,
  columns: ColumnDef[],
  widths?: number[]
): PrintTable | null {
  const cols = (columns ?? []).filter((column) => (column.键 ?? '').trim() !== '')
  const rows: TableRow[] = entry.表?.行 ?? []
  if (cols.length === 0 || rows.length === 0) return null
  const percents = widthPercents(widths, cols.length)
  return {
    columns: cols.map((column, index) => ({
      key: column.键,
      label: labelOf(column),
      unit: (column.单位 ?? '').trim(),
      align: alignOf(column.对齐 ?? ''),
      width: percents[index] ?? 0
    })),
    rows: rows.map((row) => cols.map((column) => textOf(row, column.键)))
  }
}

function textOf(row: TableRow, key: string): string {
  const value = row?.[key]
  if (value === null || value === undefined) return ''
  return String(value)
}

/**
 * 表格块的值 → 纸面表格。值的形状是 `{列, 行}`（列定义跟着这一条走）。
 *
 * 和页面那张表同一个排法：列宽按比例折算、空值留空、多段表头拼一行。
 * 没有列或没有行就返回 `null` —— 空表打在纸上只有一圈框。
 */
export function printBlockTable(block: BlockDef, value: unknown): PrintTable | null {
  const raw = (value ?? {}) as { 列?: ColumnDef[]; 行?: TableRow[] }
  const cols = (raw.列 ?? []).filter((column) => (column.键 ?? '').trim() !== '')
  const rows = raw.行 ?? []
  if (cols.length === 0 || rows.length === 0) return null
  const percents = widthPercents(
    cols.map((column) => Number(column.宽度 ?? 0)),
    cols.length
  )
  return {
    label: block.显示名 || block.键,
    columns: cols.map((column, index) => ({
      key: column.键,
      label: labelOf(column),
      unit: (column.单位 ?? '').trim(),
      align: alignOf(column.对齐 ?? ''),
      width: percents[index] ?? 0
    })),
    rows: rows.map((row) => cols.map((column) => textOf(row, column.键)))
  }
}

/**
 * 整页 / 单条 → 一份纸面。
 *
 * `entryId` 给了就只打那一条（找不到就退化成整页 —— 界面上的按钮只在有选中时可用，
 * 万一并发删掉了，打整页也比打一张空白纸强）。
 *
 * `current` 是编辑态下手上那份草稿：**打出来的必须是屏幕上看到的内容**。用户改完
 * 还没保存就点导出，拿保存态去打等于把改动吞了，而且他很难意识到。所以同 id 的条目
 * 用草稿顶上（列表里没有这个 id 就不动，未保存的新条目不该混进整页）。
 *
 * `hiddenKeys` 是预览侧边栏里勾了「不上纸」的块键。只影响这一次铺纸，不改模板；
 * 表格块也按同一个键过滤 —— 否则勾掉表格块，纸上还会留一张表。
 */
export function buildPrintSheet(
  payload: PagePayload,
  entryId: string | null,
  time: string,
  current?: Entry | null,
  hiddenKeys: ReadonlySet<string> | readonly string[] = []
): PrintSheet {
  const saved = payload.page?.条目 ?? []
  const all =
    current && saved.some((entry) => entry.id === current.id)
      ? saved.map((entry) => (entry.id === current.id ? current : entry))
      : saved
  const picked = entryId ? all.filter((entry) => entry.id === entryId) : all
  const list = picked.length > 0 ? picked : all
  const hidden = hiddenSetOf(hiddenKeys)
  const blocks = printableBlocks(payload.blocks ?? [], hidden)
  // 表格块单独取：不进 EntryForm；隐藏集合里有它的键时整张表都不上纸
  const tableBlocks = (payload.blocks ?? []).filter(
    (block) => block.类型 === '表格' && !hidden.has(block.键)
  )
  const entries = list.map((entry) => ({
    entry,
    title: entry.标题?.trim() || entry.id,
    table: printTable(entry, payload.columns?.[entry.id] ?? entry.表列 ?? [], payload.widths?.[entry.id]),
    tables: tableBlocks
      .map((block) => printBlockTable(block, entry.块?.[block.键]))
      .filter((table): table is PrintTable => table !== null)
  }))
  return {
    pageTitle: payload.page?.名称 ?? '',
    note: (payload.page?.说明 ?? '').trim(),
    templateName: payload.template?.名称 ?? '',
    time,
    blocks,
    totalBlocks: outlineBlocks(payload.blocks ?? []).length,
    entries,
    single: Boolean(entryId) && entries.length === 1
  }
}
