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
  /** 装配（下面还有子件）。展开子件时标出来，合计零件数要跳过它。 */
  装配?: boolean
}

/** 块的值。 */
export interface BomValue {
  读取时间?: string
  产品?: string
  零件?: BomPart[]
  /** 读取 / 合并时发现的问题，界面上单独一行提示。 */
  警告?: string[]
  /** 人工校对标记（和知识工程块一样跟着数据存，换机器 / 重开都在）。 */
  已校对?: boolean
  /** 这次读的是不是展开子件（老数据没有这个字段，按「只看顶层」算）。 */
  含子零件?: boolean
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
    实例名: Array.isArray(part?.实例名) ? part!.实例名.map((name) => String(name ?? '')) : [],
    装配: part?.装配 === true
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
 * 其中有多少个是**子装配**（件数，不是品种数）。
 *
 * 展开子件时，装配行和它的零件会同时出现在表里 —— 「共 N 件」直接加总就把同一批零件
 * 数了两遍。所以界面上写成「X 个零件（另有 Y 个子装配）」：`X = pieces - 本函数`。
 */
export function bomAssemblyPieces(parts: readonly BomPart[]): number {
  return parts.reduce(
    (sum, part) => (part.装配 ? sum + (Number.isFinite(part.数量) ? part.数量 : 0) : sum),
    0
  )
}

/**
 * 数量的悬停提示：`Q1.1、Q1.2`。
 *
 * 合并之后实例名没有单独一列了（用户的要求是「不要路径」），但追溯单个件时它有用 ——
 * 挂在数量上，不占地方。
 *
 * 展开子件后一行可能有上百个实例（一颗螺栓装在几十个子装配里），全列出来悬停框会
 * 铺满整屏，所以只显示前 12 个，其余折成「等 N 个」。
 */
export function instanceTitle(part: BomPart): string {
  const names = part.实例名.filter((name) => name !== '')
  if (names.length === 0) return `数量 ${part.数量}`
  const shown = names.slice(0, 12).join('、')
  return names.length > 12 ? `${shown} 等 ${names.length} 个` : shown
}

/** 上次读取的结果 → 块值。`expand` 记进值里（合计口径要靠它），`at` 只给测试用。 */
export function bomValueFrom(read: BomRead, expand = true, at: Date = new Date()): BomValue {
  const parts: BomPart[] = read.rows.map((row: BomRow) => ({
    零件号: row.partNumber,
    名称: row.name,
    数量: row.quantity,
    实例名: row.instances,
    装配: row.assembly === true
  }))
  const value: BomValue = {
    读取时间: at.toLocaleString('zh-CN', { hour12: false }),
    产品: read.product,
    零件: parts,
    含子零件: expand,
    // 重新读就是另一份清单了：上次的校对标记必须清掉，否则「已校对」会张冠李戴
    已校对: false
  }
  if (read.warnings.length > 0) value.警告 = [...read.warnings]
  return value
}

/**
 * 名称列显示哪个：**能解析成标准件的行用标准件库里的名字**，其余用 CATIA 实例名。
 *
 * 实例名去掉 `.N` 是用户要的「树里那一行」（`支架.1` → `支架`）；但标准件的实例名
 * 就是编号（`Q32005.1` → `Q32005`），直接显示等于只有一列编号。这类行必须换成
 * 标准件库里对应条目的名称（`Q32005` → 六角法兰面螺栓），否则和「知识工程」块对不上账。
 *
 * 判据用 `found`（解析是否落到目录），不是「目录里有没有名字」—— 目录里查不到
 * 名字的自研件不能被当成标准件替换成空。
 */
export function displayName(
  part: BomPart,
  info: { found?: boolean; name?: string } | undefined
): string {
  const catalog = info?.found === true ? (info.name ?? '').trim() : ''
  return catalog || part.名称.trim()
}

/**
 * 这个零件号能不能**解析成某一类标准件** —— 能就在行上挂「产品」按钮。
 *
 * `part_infos` 的 `found` 才是判据：对不上时 `code` 只是型号原样大写，
 * 看着像编号但不是目录里的东西，挂按钮只会弹出「还没挂图」。
 * 返回的是**品种编号**（`Q32005` → `Q320`），点开看的是这一类标准件的图。
 */
export function resolvedCode(info: { found?: boolean; code?: string } | undefined): string {
  return info?.found === true ? (info.code ?? '').trim() : ''
}
