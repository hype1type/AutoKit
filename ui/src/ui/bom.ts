/**
 * BOM 清单块的纯逻辑：值的形状、合计、读取结果 → 块值。
 *
 * 为什么单独一个文件：`BomField.vue` 只该管画和点，而「数量是不是数字」「产品名
 * 该不该显示」这类判断在组件里算错不会报错，只表现为「看着差一点」。放这儿能单测。
 */
import type { BomRead, BomRow } from '../api/bom'

/** 合并后的一行（存进条目里的形状，中文键，人改文件也读得懂）。 */
export interface BomPart {
  零件号: string
  名称: string
  数量: number
  实例名: string[]
}

/** 块的值。 */
export interface BomValue {
  读取时间?: string
  产品?: string
  零件?: BomPart[]
  /** 读取 / 合并时发现的问题，界面上单独一行提示。 */
  警告?: string[]
}

/** 把块值收成能用的形状（老数据 / 手工改坏的字段都不让它炸）。 */
export function bomValueOf(raw: unknown): BomValue {
  if (!raw || typeof raw !== 'object' || Array.isArray(raw)) return {}
  return raw as BomValue
}

/** 零件行；数量非数字按 0 算（宁可显示 0，也不要 NaN 铺满整列）。 */
export function bomParts(value: BomValue): BomPart[] {
  const list = value.零件
  if (!Array.isArray(list)) return []
  return list.map((part) => ({
    零件号: String(part?.零件号 ?? '').trim(),
    名称: String(part?.名称 ?? '').trim(),
    数量: Number.isFinite(Number(part?.数量)) ? Math.max(0, Math.trunc(Number(part?.数量))) : 0,
    实例名: Array.isArray(part?.实例名) ? part!.实例名.map((name) => String(name ?? '')) : []
  }))
}

/** 合计：品种数 + 总件数。 */
export function bomTotals(parts: readonly BomPart[]): { kinds: number; pieces: number } {
  return {
    kinds: parts.length,
    pieces: parts.reduce((sum, part) => sum + (Number.isFinite(part.数量) ? part.数量 : 0), 0)
  }
}

/**
 * 数量的悬停提示：`Q1.1、Q1.2`。
 *
 * 合并之后实例名没有单独一列了（用户的要求是「不要路径」），但追溯单个件时它有用 ——
 * 挂在数量上，不占地方。
 */
export function instanceTitle(part: BomPart): string {
  const names = part.实例名.filter((name) => name !== '')
  return names.length > 0 ? names.join('、') : `数量 ${part.数量}`
}

/** 上次读取的结果 → 块值。`at` 只给测试用。 */
export function bomValueFrom(read: BomRead, at: Date = new Date()): BomValue {
  const parts: BomPart[] = read.rows.map((row: BomRow) => ({
    零件号: row.partNumber,
    名称: row.name,
    数量: row.quantity,
    实例名: row.instances
  }))
  const value: BomValue = {
    读取时间: at.toLocaleString('zh-CN', { hour12: false }),
    产品: read.product,
    零件: parts
  }
  if (read.warnings.length > 0) value.警告 = [...read.warnings]
  return value
}
