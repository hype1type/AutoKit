/**
 * 接插件库接口（对应 carre-tauri 的 commands/connector_library.rs）。
 *
 * **适配判据不在这里**：系列匹配、覆盖优先、最窄线径区间优先，全在
 * `carre_core::connector_library` 里跑。前端只把后端算出来的候选画出来 —— 这段逻辑一旦
 * 在前端抄一份，就会和「以后批量导入走的那条路」算出不同结果。
 */

import { call } from './ipc'
import { harnessCall } from './harness'

/** 类别。与 core 的 `PartKind::as_str()` 一一对应。 */
export type PartKind = '护套' | '端子' | '防水栓' | '盲堵' | '其它'

/** 一条接插件物料。线径是 `mm² × 100` 的整数（75 = 0.75 mm²）。 */
export interface PartRow {
  code: string
  name: string
  /** 分组：区分 DG / 安普 等不同厂家接插件体系。必填。 */
  group: string
  kind: PartKind | string
  series: string
  /** 孔数：护套必填，孔位定义的行数按它生成。 */
  cavities: number | null
  gender: string
  wireLo: number | null
  wireHi: number | null
  /**
   * 端子的额定电流（mA）。只对端子有意义，其它类别由后端置空。
   *
   * 可选：老库 / 老进程里可能没有该字段，缺字段与 `null` 同一个意思
   * （**没录**，校验跳过），所以不要在这里逼出 `0`：0 A 的端子不存在。
   */
  currentMa?: number | null
  sealing: string
  /** 显式适配覆盖：点名这个宿主件号就一定算，跨系列也认。 */
  fits: string[]
  remark: string
}

/**
 * 按件号猜出来的字段（`connector_library_guess`）。规则在 `carre_core::connector_library::guess_part`。
 *
 * `kind` 为 `null` = 这条件号不归 DJ 规则管（扎带 / 熔断器盒 / 认不出的分类号），
 * 界面此时**一个字都不改**。猜出来的只是「件号里写着的那几项」：防水等级、适配覆盖
 * 这些件号里没有的东西永远是空的，得人填。
 */
export interface GuessRow {
  code: string
  kind: PartKind | null
  name: string
  series: string
  cavities: number | null
  gender: string
  wireLo: number | null
  wireHi: number | null
  rule: string
  title: string
  confidence: number
  notes: string[]
}

/** 列表 / 搜索。`kind` 空串或省略 = 不限类别。 */
export const listConnectorParts = (keyword?: string, kind?: string) =>
  call<PartRow[]>('connector_library_list', { keyword: keyword ?? null, kind: kind ?? null })

/** 一个类别的条数。 */
export interface KindCount {
  kind: string
  count: number
}

/**
 * 各类别的条数（按关键字过滤之后，不含类别条件）。
 *
 * **必须单独取一次**：`connector_library_list` 已经按类别筛过了，拿它去数别的类别永远是 0
 * —— 那就成了「当前筛选的条数」，人看不出切过去还有几条。后端返回的是固定全集，
 * 没命中的类别给 0（「盲堵 0」本身是信息），而不是从列表里消失。
 */
export const connectorLibraryCounts = (keyword?: string) =>
  call<KindCount[]>('connector_library_counts', { keyword: keyword ?? null })

/** 库里出现过的分组（下拉 / 筛选候选）。 */
export const connectorLibraryGroups = () => call<string[]>('connector_library_groups')

/** 库里出现过的系列（下拉候选）。 */
export const connectorLibrarySeries = () => call<string[]>('connector_library_series')

/** 给一个护套列能配的某一类件（候选，给人挑）。 */
export const connectorLibraryMates = (code: string, kind: string) =>
  call<PartRow[]>('connector_library_mates', { code, kind })

/** 给一个孔（护套 + 线径）直接判用哪个型号；判不出来返回 null。 */
export const connectorLibraryPick = (code: string, kind: string, wire?: number | null) =>
  call<PartRow | null>('connector_library_pick', { code, kind, wire: wire ?? null })

/** 反向：这个件能装进哪些护套。 */
export const connectorLibraryHosts = (code: string) => call<PartRow[]>('connector_library_hosts', { code })

/** 新增或覆盖一条（键是件号）。 */
export const saveConnectorPart = (part: PartRow) => call<PartRow>('connector_library_save', { part })

/**
 * 批量导入 / 批量补齐的一行结果。
 *
 * `status`：`新增` / `覆盖` / `无变化` / `已存在` / `重复` / `未识别`。
 * `note`：改动了哪几项，或者为什么跳过。
 */
export interface ImportRow {
  code: string
  kind: string
  name: string
  note: string
  status: string
}

export interface ImportResult {
  rows: ImportRow[]
  added: number
  updated: number
  skipped: number
}

/**
 * 按件号把一份草稿补齐（不读库、不落盘：新增时库里还没有这条也能填）。
 *
 * 合并规则在 core 的 `apply_guess` 里 —— 界面上的「解析」和批量导入走同一个函数，
 * 否则两边迟早算出不同结果。认不出时 `guess.kind` 为 `null`、`part` 原样返回。
 */
export const connectorLibraryGuessFill = (part: PartRow, code: string) =>
  call<GuessFill>('connector_library_guess_fill', { part, code })

/** 一次「按件号补齐」的结果。 */
export interface GuessFill {
  guess: GuessRow
  part: PartRow
  /** 实际改动了哪几项（中文名）。 */
  filled: string[]
}

/**
 * 批量导入：一行一个件号。
 *
 * `overwrite` 关着时库里已有的跳过；开着时按件号重算那几项。
 * `dryRun` 只算不写 —— 批量写入不该是「点了才知道」。
 */
export const connectorLibraryImport = (
  text: string,
  overwrite: boolean,
  dryRun: boolean,
  group: string
) => call<ImportResult>('connector_library_import', { text, overwrite, dryRun, group })

/** 批量补齐：库里每一条都按件号重算（覆盖已有值，人的判断不动）。 */
export const connectorLibraryFillAll = (dryRun = false) => call<ImportResult>('connector_library_fill_all', { dryRun })

/** 删一条。返回「原来有没有」。 */
export const removeConnectorPart = (code: string) => call<boolean>('connector_library_remove', { code })

// ─────────────────────── 使用关系 / 变更影响预览 ───────────────────────

/** 一条使用关系：护套直接引用，或端子/防水栓/盲堵的 BOM 推导使用。 */
export interface PartUsageRow {
  role: string
  harness: string
  harnessCode: string
  place: string
  qty: number
  detail: string
}

export interface PartUsageDoc {
  code: string
  kind: string
  name: string
  direct: PartUsageRow[]
  derived: PartUsageRow[]
  harnessCount: number
  connectorCount: number
  totalQty: number
  notes: string[]
}

export interface PartHarnessChange {
  harness: string
  harnessCode: string
  lines: string[]
}

export interface PartChangePreview {
  code: string
  references: PartUsageRow[]
  changes: PartHarnessChange[]
  changeCount: number
  notes: string[]
}

export const connectorLibraryUsage = (code: string) =>
  harnessCall<PartUsageDoc>('connector_library_usage', { code })

export const connectorLibraryChangePreview = (part: PartRow) =>
  harnessCall<PartChangePreview>('connector_library_change_preview', { part })
