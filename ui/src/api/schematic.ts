/**
 * 回路图（线维图，§22）接口。
 *
 * 单独成文件而不是继续堆在 `harness.ts`：那个文件已经贴着 800 行上限，而回路图
 * 这一块还会长大（分支、校核问题、跨接插件跳转）。
 *
 * 图**不存任何东西**：全是导线表 + 孔位表算出来的，所以这里只有读。
 */

import { harnessCall } from './harness'

/** 图上的一侧孔。 */
export interface SchematicPinRow {
  no: string
  signal: string
  /** 功能描述：`车速信号输出(624*8)`。 */
  desc: string
  /** 信号 / 电源 / 接地。 */
  kind: string
  /** 孔位表要求的线径 `mm² × 100`；`null` = 没要求。 */
  wireReq?: number | null
}

/** 图上的一根线。 */
export interface SchematicWire {
  id: string
  no: string
  /** 线径 `mm² × 100`；`null` = 没填（图上写 `?`，不是 0）。 */
  size: number | null
  color: string
  color2: string
  /** 线组组号（`P1`），空 = 不在任何组里。 */
  group: string
  lengthMm?: number | null
  lengthSrc?: string
  remark?: string
  groupName?: string
  groupKind?: string
  groupPitchMm?: number | null
  groupShield?: string
}

/** 并接点的一个分支。 */
export interface SchematicSpliceBranchRow {
  /** 另一端接插件 id；另一端也是并接点 / 搭铁点时为空。 */
  connector: string
  /** 另一端编号（接插件编号 / 并接点名 / 搭铁点）。 */
  code: string
  pin: string
  wire: string
  wireId: string
}

/** 图上对端的那个圆点（并接点）。 */
export interface SchematicSpliceRow {
  id: string
  /** 图上标的字（`466`）。 */
  label: string
  /** 这个并接点一共挂了几根线。 */
  wires: number
  branches?: SchematicSpliceBranchRow[]
}

/** 一行 = 一个连了线的孔。 */
export interface SchematicLine {
  near: SchematicPinRow
  far: SchematicPinRow
  farConnector: string
  farCode: string
  wire: SchematicWire
  /** 本端是导线起点（箭头朝外）。 */
  outward: boolean
  /** 对端是并接点（圆点）时非空；此时 `far` 与 `farConnector` 都是空的。 */
  farNode: SchematicSpliceRow | null
}

/** 结构化校核问题。 */
export interface SchematicIssueRow {
  id: string
  /** `error` / `warn`。 */
  severity: string
  /** `wire` / `pin` / `connector`。 */
  targetKind: string
  target: string
  title: string
  detail: string
}

/** 接插件清单里的一行（左侧目录）。 */
export interface ConnectorOutlineRow {
  id: string
  code: string
  name?: string
  model: string
  role?: string
  cavities: number
  used: number
  /** 连了线的孔数。和 `used` 差出来的就是数据缺的线。 */
  wired: number
  spare?: number
  empty?: number
  dangling?: number
  issues?: number
}

/** 一张回路图 + 接插件清单（切接插件时清单不用再取一次）。 */
export interface SchematicDoc {
  connector: string
  code: string
  name?: string
  model: string
  role?: string
  /** 挂载器件显示名（`A1 组合仪表`）。 */
  device?: string
  /** 配对件（同线束内是编号）。 */
  mate?: string
  cavities: number
  rows: SchematicLine[]
  /** 预留孔（图上画虚线标「备用」）。 */
  spare: SchematicPinRow[]
  /** 空置孔（要装盲堵，图上不画）。 */
  empty: SchematicPinRow[]
  /** 已用但没接线：图上画不出来，只能列出来。 */
  dangling: SchematicPinRow[]
  /** 兼容旧版的纯文本提示。 */
  notes: string[]
  /** 结构化问题；缺省时由前端把 `notes` 兜底显示。 */
  issues?: SchematicIssueRow[]
  outline: ConnectorOutlineRow[]
}

/**
 * 画一张回路图。`connector` 空 = 让后端挑一个有线的。
 */
export const harnessSchematic = (harnessId: string, connector = '') =>
  harnessCall<SchematicDoc>('harness_schematic', { harnessId, connector })
/** 单个元件的版面坐标（世界坐标，单位 px）。 */
export interface SchematicBoardPoint {
  x: number
  y: number
}

/** 原理图版面：图纸（含标准 / 四区模块预设）与泳道各存一份，互不影响。 */
export interface SchematicBoardLayout {
  sheet: Record<string, SchematicBoardPoint>
  blocks: Record<string, SchematicBoardPoint>
  lanes: Record<string, SchematicBoardPoint>
  /** 与 A3 版面同记录保存的线束图版面（后端原样保留，前端一般不直接读）。 */
  harnessBoard?: unknown
}

/** 读一条线束的原理图版面（没有文件时返回空版面）。 */
export const harnessSchematicLayout = (harnessId: string) =>
  harnessCall<SchematicBoardLayout>('harness_schematic_layout', { harnessId })

/** 保存原理图版面；返回后端清洗后的版面（非法坐标会被丢掉）。 */
export const saveSchematicLayout = (harnessId: string, layout: SchematicBoardLayout) =>
  harnessCall<SchematicBoardLayout>('harness_save_schematic_layout', { harnessId, layout })

/** 读线束图版面（与 A3 版面同存于 harness_layout，随项目派生 / 导出 / 删除自动迁移）。 */
export const getHarnessBoardLayout = (harnessId: string) =>
  harnessCall<unknown>('harness_get_board_layout', { harnessId })

/** 保存线束图版面；传 null 清空。 */
export const saveHarnessBoardLayout = (harnessId: string, layout: unknown) =>
  harnessCall<unknown>('harness_save_board_layout', { harnessId, layout })
