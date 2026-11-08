/**
 * 校核文件（按品种保存的标准尺寸表）与参数校核。
 *
 * 文件格式见仓库根的 `prompt.md`：`{ meta, columns[{key,label,kind,unit}], rows[...] }`，
 * 存放 `carre/data/checks/<组键>.json`（同一组共用一份）。
 */
import { call } from './ipc'

/** 列表里的一份校核文件。 */
export interface CheckRow {
  file: string
  variety: string
  group: string
  partName: string
  standard: string
  columns: number
  rows: number
  ok: boolean
  error: string
}

/** 单个参数的校核结论。 */
export interface ParamVerdict {
  name: string
  /** 校核文件里这一项的参数名（`label`），界面上悬停「范围」时用它对照 */
  label: string
  status: 'ok' | 'bad' | 'unknown'
  /** 期望值说明（`9.64~10` / `≤6.9`） */
  expected: string
  actual: string
}

export interface CheckResult {
  found: boolean
  /** 命中的规格行（`6` / `ST2.9`） */
  row: string
  standard: string
  partName: string
  verified: ParamVerdict[]
  /** 校核表里没有的参数名 */
  skipped: string[]
  /** 这次用哪个参数去对规格行（空 = 没有可比的值） */
  matchParam: string
  /** 匹配说明：`按参数 D = 6 匹配第 2 行` / `按参数 D = 7 没找到规格行；表里有的规格：…` */
  matchNote: string
}

export const checkList = () => call<CheckRow[]>('check_list')

/** 导入一份校核 JSON（按这个编号的组存，整组共用）。 */
export const checkImport = (code: string, path: string) =>
  call<CheckRow>('check_import', { code, path })

export const checkDelete = (file: string) => call<void>('check_delete', { file })

/**
 * 这个编号指定了哪个参数去对规格行（没指定返回空串）。
 *
 * **按编号**存，不是按零件：同一个编号下的零件属性名一致，换编号才需要重新指定。
 */
export const checkMatchParam = (code: string) => call<string>('check_match_param', { code })

/** 指定（`param` 传空串 = 取消指定，回到按 D / d / da 猜）。 */
export const checkSetMatchParam = (code: string, param: string) =>
  call<string>('check_set_match_param', { code, param })

/** 拿一组参数去校核（参数名 → 实际值）。 */
export const checkVerify = (code: string, params: Record<string, string>) =>
  call<CheckResult>('check_verify', { code, params })

/** 资料进度里的一行：某个品种有没有校核文件。 */
export interface CheckOverview {
  variety: string
  group: string
  name: string
  codes: number
  /** 组里第一个编号：AI 识别拿它去取槽位图 */
  sample: string
  hasFile: boolean
  file: string
}

/** 按品种列出「有 / 缺校核文件」。 */
export const checkOverview = () => call<CheckOverview[]>('check_overview')
/** 校核文件里的一列。 */
export interface CheckColumn {
  key: string
  label: string
  /** key / value / range / text */
  kind: string
  unit: string
}

/** 一份校核文件（目录页预览用；`file` 是文件名）。 */
export interface CheckDoc {
  meta: {
    standard: string
    part_name: string
    table_title: string
    default_unit: string
    notes: string
  }
  columns: CheckColumn[]
  rows: Record<string, unknown>[]
  file: string
}

/** 读某个编号对应的校核文件（没有返回 null）。 */
export const checkRead = (code: string) =>
  call<CheckDoc | null>('check_read', { code })