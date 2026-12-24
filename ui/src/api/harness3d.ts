/**
 * 「三维线束」：读 CATIA 当前激活产品里的电气线束结构树。
 *
 * 后端按 CATIA EHI 的固定四层（几何线束 → 多分支 → 分支 → 束段）返回节点，
 * 只有束段带电气属性、父级长度由后端逐级汇总；前端只负责展示与折叠。
 */
import { call } from './ipc'

export type Harness3DLevel = 'geometricalBundle' | 'multiBranch' | 'branch' | 'segment'

export interface Harness3DNode {
  level: Harness3DLevel
  partNumber: string
  name: string
  /** 显示名：有零件号时「零件号 名称」，否则示例名称。 */
  title: string
  diameterMm: number | null
  creationMode: string | null
  bendRadiusMm: number | null
  lengthMm: number | null
  flexibility: string | null
  children: Harness3DNode[]
}

export interface Harness3DRead {
  product: string
  tree: Harness3DNode[]
  warnings: string[]
  /** 整棵树 / 选中分支的合计长度（mm）。 */
  totalLengthMm?: number | null
}

export const harness3dRead = () => call<Harness3DRead>('harness3d_read')

/** 点选读取：读 CATIA 当前选择集里选中的分支 / 束段。 */
export const harness3dReadSelected = () => call<Harness3DRead>('harness3d_read_selected')