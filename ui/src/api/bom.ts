/**
 * 「BOM 清单」：读 CATIA 当前激活产品的件。
 *
 * `expand` 决定读法：`true` 钻到子装配里（默认），`false` 只看顶层一层。
 * 合并规则在后端（`carre_core::bom`，有单测）；前端只负责把结果拼成块值。
 *
 * 后端一次给两份东西：**结构树**（按父装配分组）和**汇总表**（按零件号合并）。
 * 汇总表是从树推出来的，所以两边的数字一定对得上，前端只切换显示。
 */
import { call } from './ipc'

/** 结构树的一个节点（同一父装配下同零件号的实例已合并）。 */
export interface BomNode {
  partNumber: string
  name: string
  /** 本层用量：一个父件下装几个。 */
  quantity: number
  /** 累计用量：乘上祖先链上每一层的用量（整台总成实际要几个）。 */
  total: number
  /** 下面还有子件。界面标「装配」，合计零件数时不算它。 */
  assembly: boolean
  /** 这一行由哪些实例合来的（`Q1.1`、`Q1.2`）。 */
  instances: string[]
  /**
   * 这些实例指向的磁盘文件全路径（去重、保序）。
   *
   * 正常一条；同一零件号指向两个不同文件时才会有多条 —— 路径页就是拿它核对的。
   * 老版本后端不给这个字段，前端按空数组算。
   */
  paths: string[]
  children: BomNode[]
}

/** 汇总表的一行（全树按零件号合并，`quantity` 是整台总成的总用量）。 */
export interface BomRow {
  partNumber: string
  name: string
  quantity: number
  instances: string[]
  assembly: boolean
}

export interface BomRead {
  /** 读的是哪个产品（激活文档的文件名）。 */
  product: string
  tree: BomNode[]
  rows: BomRow[]
  warnings: string[]
}

export const bomRead = (expand = true) => call<BomRead>('bom_read', { expand })

/**
 * 在资源管理器里打开这个零件**所在的文件夹**（路径页每行右边那个按钮）。
 *
 * 只给目录、不要求文件还在：路径页就是用来核对「件指到哪个目录」的，
 * 文件不在了也该能打开文件夹看看那一层到底有什么。
 */
export const bomOpenDir = (path: string) => call<void>('bom_open_dir', { path })
