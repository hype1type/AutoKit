/**
 * 数据页 / 模板接口（对应 carre-tauri 的 commands/pages.rs）。
 *
 * 注意类型里那些中文键名：core 的 `Page` / `Entry` / `Template` 是直接序列化的
 * （磁盘上就是这个格式，迁移文档 §5.7 明确要求不另造 DTO），所以这里照抄键名。
 * 改一个键 = 改数据格式 = 老数据读不出来，都不要动。
 */

import { call } from './ipc'

export type BlockKind =
  | '文字'
  | '长文本'
  | '数值'
  | '日期'
  | '下拉'
  | '链接'
  | '图片'
  | '附件'
  | '标签'
  | '组合块'
  | '表格'
  | '交叉引用'
  | 'BOM清单'
  | '三维线束'
  | '小标题'
  | '分隔线'
  | string

export interface BlockDef {
  键: string
  显示名: string
  类型: BlockKind
  分组: string
  /**
   * 占几栏（12 栏逻辑栅格）。
   *
   * 磁盘上一直是字符串：老模板写 `"半栏"` / `"整栏"`，新值写 `"7栏"`。
   * core 反序列化也认裸数字，所以这里放宽成 `string | number`——**读的一律走
   * `ui/blockWidth.ts` 的 `widthOf()`，别在别处自己数字符串**。
   */
  占宽: string | number
  必填: boolean
  单位: string
  选项: string[]
  说明: string
  对齐: string
  字号: string
  /** 显示时加粗（旧版块上的「加粗」，小标题常用）。 */
  加粗?: boolean
  /**
   * 组合块里的子字段。
   *
   * 子键只在组内唯一，落点是组值对象里的一个键，和顶层块键不冲突。
   * 只放录入型（文字/长文本/数值/日期/下拉/链接/标签/附件），由 core 校验。
   */
  子块?: BlockDef[]
}

export interface ColumnDef {
  键: string
  表头: string[]
  单位: string
  类型: string
  对齐: string
  宽度: number
}

/**
 * 「表格」块的值：列定义 + 行，都跟着这一条走。
 *
 * 与模板级的 `TableDef` 不同：那是「这一页共用一张表」，这是「这一条里的一张表」，
 * 所以列也存进值里 —— 一条记录可以有好几张互不相干的表（导线表、接插件表…）。
 */
export interface BlockTableValue {
  列?: ColumnDef[]
  行?: TableRow[]
}

export interface TableDef {
  键: string
  行键列: string
  列不固定: boolean
  列: ColumnDef[]
  统一列宽: number
  行高: number
  整栏?: boolean
  显示表格线?: boolean
  内容对齐?: string
  列宽自适应?: boolean
  默认合并单元格?: boolean
}

/** 表里的一行：列键 → 值。 */
export type TableRow = Record<string, string>

export interface Entry {
  id: string
  标题: string
  块: Record<string, unknown>
  表?: { 行?: TableRow[]; 合并相同?: boolean }
  表列?: ColumnDef[]
  行键列?: string
  更新时间: string
  表整栏?: boolean
  表列宽?: number
  表行高?: number
  表对齐?: string
  表自适应列宽?: boolean
}

export interface Page {
  格式版本: number
  名称: string
  /** 引用的模板文件名主干（模板改名后会过期，认模板靠下面的 ID）。 */
  模板: string
  /** 引用的模板稳定 ID：改名不影响。老页面可能没有。 */
  模板ID?: string
  图标: string
  说明: string
  条目: Entry[]
}

export interface Template {
  格式版本: number
  /** 稳定 ID：工具页按它对模板（老文件可能没有，后端会补）。 */
  ID?: string
  名称: string
  说明: string
  单位: string
  块: BlockDef[]
  表?: TableDef
  锁定?: boolean
}

export interface Problem {
  text: string
  error: boolean
}

export interface Orphan {
  entry: string
  title: string
  key: string
}

export interface PageMeta {
  name: string
  title: string
  template: string
  icon: string
  entries: number
  modified: string
  error: string | null
}

export interface PagePayload {
  page: Page
  template: Template | null
  blocks: BlockDef[]
  /** 条目 id → 这一条生效的表列 */
  columns: Record<string, ColumnDef[]>
  /** 条目 id → 表各列最终宽度（core 的 layout::table_widths 算的） */
  widths: Record<string, number[]>
  orphans: Orphan[]
  problems: Problem[]
}

export interface TemplateMeta {
  name: string
  title: string
  blocks: number
  hasTable: boolean
  note: string
  locked: boolean
  error: string | null
}

export interface EntryTrashRow {
  file: string
  note: string
  time: string
  sizeText: string
  path: string
}

export const listPages = () => call<PageMeta[]>('list_pages')
export const pageTitles = () => call<[string, string][]>('page_titles')
export const getPage = (name: string) => call<PagePayload>('get_page', { name })

export const createPage = (name: string, template_name: string, icon?: string, note?: string) =>
  call<PageMeta>('create_page', { name, templateName: template_name, icon: icon ?? null, note: note ?? null })

export const createToolPage = (payload: {
  name: string
  note: string
  blocks: BlockDef[]
  table: TableDef | null
}) =>
  call<string>('create_tool_page', {
    name: payload.name,
    note: payload.note,
    blocks: payload.blocks,
    table: payload.table
  })

export const renamePage = (old_name: string, new_name: string) =>
  call<string>('rename_page', { oldName: old_name, newName: new_name })
export const deletePage = (name: string) => call<string>('delete_page', { name })
export const savePageMeta = (name: string, title?: string, icon?: string, note?: string) =>
  call<PageMeta>('save_page_meta', {
    name,
    title: title ?? null,
    icon: icon ?? null,
    note: note ?? null
  })

export const newEntry = (title?: string) => call<Entry>('new_entry', { title: title ?? null })
/** 编辑态当场重算一条草稿的表列宽（切「列宽自适应」时用）。 */
export const entryWidths = (pageName: string, entry: Entry) =>
  call<number[]>('entry_widths', { pageName, entry })
export const saveEntry = (page_name: string, entry: Entry) =>
  call<PagePayload>('save_entry', { pageName: page_name, entry })
export const removeEntry = (page_name: string, entry_id: string) =>
  call<PagePayload>('remove_entry', { pageName: page_name, entryId: entry_id })

/** 一条条目的历史版本（新的在前）。每次保存前的那一份会留档。 */
export interface EntryHistoryItem {
  /** 取内容用的文件名 */
  file: string
  /** 这份留档对应的时间（那一次保存之前的时刻） */
  time: string
  title: string
  /** 有几个块有值 */
  blocks: number
  bytes: number
}
export const entryHistory = (page_name: string, entry_id: string) =>
  call<EntryHistoryItem[]>('entry_history', { pageName: page_name, entryId: entry_id })
export const entryHistoryRead = (page_name: string, entry_id: string, file: string) =>
  call<Entry>('entry_history_read', { pageName: page_name, entryId: entry_id, file })
export const entryHistoryRestore = (page_name: string, entry_id: string, file: string) =>
  call<PagePayload>('entry_history_restore', { pageName: page_name, entryId: entry_id, file })
/**
 * 复制一条条目（块值 / 表格全带走，标题自动加「副本」）。
 *
 * core 的 `Page::add` 是 push，所以新条目**排在最后**：`条目[length-1]` 就是副本。
 */
export const duplicateEntry = (page_name: string, entry_id: string) =>
  call<PagePayload>('duplicate_entry', { pageName: page_name, entryId: entry_id })
export const moveEntry = (page_name: string, entry_id: string, delta: number) =>
  call<PagePayload>('move_entry', { pageName: page_name, entryId: entry_id, delta })

export const listTemplates = () => call<TemplateMeta[]>('list_templates')
export const getTemplate = (name: string) => call<Template>('get_template', { name })
export const saveTemplate = (template: Template) => call<string>('save_template', { template })
export const newTemplate = (name: string, starter?: string) =>
  call<Template>('new_template', { name, starter: starter ?? null })
export const renameTemplate = (old_name: string, new_name: string) =>
  call<string>('rename_template', { oldName: old_name, newName: new_name })
export const deleteTemplate = (name: string) => call<string>('delete_template', { name })
export const validateTemplate = (template: Template) => call<Problem[]>('validate_template', { template })
export const pagesUsingTemplate = (name: string) => call<string[]>('pages_using_template', { name })

export const exportPageMarkdown = (page_name: string) =>
  call<string>('export_page_markdown', { pageName: page_name })
export const exportPageJson = (page_name: string) => call<string>('export_page_json', { pageName: page_name })
export const exportPageMarkdownFile = (page_name: string, path: string) =>
  call<number>('export_page_markdown_file', { pageName: page_name, path })
export const exportPageJsonFile = (page_name: string, path: string) =>
  call<number>('export_page_json_file', { pageName: page_name, path })
/** 「填写用」JSON：字段/表列说明 + 现有条目（id 原样带），给人工填完再导回。 */
export const exportPageFill = (pageName: string, path: string) =>
  call<number>('export_page_fill', { name: pageName, path })

/** 导入填写结果：按 id（其次标题）就地写回，返回 [改了, 新增, 跳过]。 */
export const importPageFill = (pageName: string, path: string) =>
  call<[number, number, number]>('import_page_fill', { name: pageName, path })

/** 导入一条条目文件（`carre-entry`）：同 id/同内容写回，否则追加。 */
export const importEntryFile = (pageName: string, path: string) =>
  call<string>('import_entry_file', { pageName, path })
export const exportSingleEntry = (page_name: string, entry_id: string, path: string) =>
  call<number>('export_single_entry', { pageName: page_name, entryId: entry_id, path })
export const importPageFile = (path: string) => call<string>('import_page_file', { path })
export const importMedia = (page_name: string, source: string) =>
  call<string>('import_media', { pageName: page_name, source })
export const pageMedia = (page_name: string) => call<string[]>('page_media', { pageName: page_name })
/** 把 media/... 相对路径解析成绝对路径（规则在 core 的 media::resolve）。 */
export const resolveMedia = (stored: string) => call<string>('resolve_media', { stored })

export const entryTrash = () => call<EntryTrashRow[]>('entry_trash')
export const restoreEntry = (file: string) => call<string>('restore_entry', { file })
export const purgeEntry = (path: string) => call<void>('purge_entry', { path })
export const purgeEntryTrash = () => call<number>('purge_entry_trash')
export const blockKinds = () => call<string[]>('block_kinds')
/** 组块的出厂子字段（选型 / 原理图 / 线束）。内容由 core 给，前端不另抄一份。 */
export const blockPresets = () => call<BlockDef[]>('block_presets')

