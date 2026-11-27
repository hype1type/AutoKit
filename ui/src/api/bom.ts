/**
 * 「BOM 清单」：读 CATIA 当前激活产品的件，按零件号合并数量。
 *
 * `expand` 决定读法：`true` 钻到子装配里（默认），`false` 只看顶层一层。
 * 合并规则在后端（`carre_core::bom`，有单测）；前端只负责把结果拼成块值。
 */
import { call } from './ipc'

/** 合并后的一行。 */
export interface BomRow {
  partNumber: string
  name: string
  quantity: number
  /** 这一行由哪些实例合来的（`Q1.1`、`Q1.2`）。 */
  instances: string[]
  /** 这一行是装配（下面还有子件）。界面标「装配」，合计零件数时不算它。 */
  assembly: boolean
}

export interface BomRead {
  /** 读的是哪个产品（激活文档的文件名）。 */
  product: string
  rows: BomRow[]
  warnings: string[]
}

export const bomRead = (expand = true) => call<BomRead>('bom_read', { expand })
