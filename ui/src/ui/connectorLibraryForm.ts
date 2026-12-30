/**
 * 接插件库表单的纯换算（可单测的那一半）。
 *
 * 组件里算错不会报错，只表现为「看起来差一点」——线径显示成 0.35000000000000003
 * 就是典型。所以换算全部放这里，组件只调用。
 *
 * 线径的内部存法是 `mm² × 100` 的整数（`35` = 0.35 mm²），与
 * `carre_core::connector_library` 一致；显示时除以 100，录进来时乘回去。
 */

import type { PartKind, PartRow } from '../api/connectorLibrary'

/** 类别，顺序就是界面上按钮的顺序。与 core 的 `PartKind::as_str()` 一一对应。 */
export const PART_KINDS: PartKind[] = ['护套', '端子', '防水栓', '盲堵', '其它']

/** 类别 → 中文说明（鼠标悬停看）。 */
export const KIND_HINTS: Record<string, string> = {
  护套: '装端子的外壳。孔数必填——孔位定义的行数按它生成',
  端子: '压在导线上的金属件。系列（2.8 / 4.8 / 6.3 …）决定能装进哪个护套',
  防水栓: '一个孔一个，按线径分型号。同一护套里不同线径要用不同的防水栓',
  盲堵: '空置的孔要堵上。**预留孔不装盲堵**，所以两者不能混',
  其它: '以上都不是（支架、卡扣、密封圈 …）'
}

/** 当前接插件库只有 DG 一套；老数据与新建默认都归这里，新增其它体系时显式填写。 */
export const DEFAULT_GROUP = 'DG'

/** 新建一条时的初始值。件号留空，由用户填；分组默认 DG（可改 / 可新建）。 */
export function emptyPart(kind: PartKind = '护套', group: string = DEFAULT_GROUP): PartRow {
  return {
    code: '',
    name: '',
    group,
    kind,
    series: '',
    cavities: kind === '护套' ? 1 : null,
    gender: '',
    wireLo: null,
    wireHi: null,
    currentMa: null,
    sealing: '',
    fits: [],
    remark: ''
  }
}

/** `mm² × 100` 的整数 → 显示文本。`null` 显示空串（不是 0）。 */
export function mm2Text(value: number | null | undefined): string {
  if (value === null || value === undefined) return ''
  return (value / 100).toFixed(2).replace(/\.?0+$/, '')
}

/**
 * 显示文本 → `mm² × 100` 的整数。
 *
 * 认不出 / 空串都返回 `null`：**不许默认成 0**，0 mm² 的线不存在，
 * 默认成 0 会让后面的「适配区间」判断悄悄错掉。
 */
export function parseMm2(text: string): number | null {
  const trimmed = text.trim().replace(/mm2|mm²/gi, '')
  if (!trimmed) return null
  const value = Number(trimmed)
  if (!Number.isFinite(value) || value < 0) return null
  return Math.round(value * 100)
}

/** 线径区间的显示：`0.35~0.75 mm²` / `≥0.5 mm²` / `≤2 mm²` / 空。 */
export function wireRangeText(lo: number | null, hi: number | null): string {
  if (lo === null && hi === null) return ''
  if (lo !== null && hi !== null) return `${mm2Text(lo)}~${mm2Text(hi)} mm²`
  if (lo !== null) return `≥${mm2Text(lo)} mm²`
  return `≤${mm2Text(hi)} mm²`
}

/** 适配件号的输入文本 → 数组。中英文逗号、顿号、空格都当分隔符。 */
export function parseFits(text: string): string[] {
  return text
    .split(/[,，、;；\s]+/)
    .map((item) => item.trim())
    .filter(Boolean)
}

/**
 * 保存前的检查。返回给人看的错误文案，通过返回空串。
 *
 * 与后端 `commands/connector_library.rs` 的校验**故意重复**：后端那道是底线（任何入口
 * 都得守），这道是为了不用等一次 IPC 往返就能红在输入框旁边。
 */
export function validatePart(part: PartRow): string {
  if (!part.code.trim()) return '件号不能空——它就是这个件在库里的身份'
  if (!part.group.trim()) return '分组不能空——用来区分 DG / 安普等接插件体系'
  if (part.kind === '护套' && (part.cavities === null || part.cavities < 1)) {
    return '护套必须填孔数：孔位定义的行数按它生成，缺了就没法建孔位'
  }
  if (part.wireLo !== null && part.wireHi !== null && part.wireLo > part.wireHi) {
    return '线径下限比上限大，两个值写反了'
  }
  return ''
}

/** 列表行右边那句摘要，按段拆开：护套看孔数，其余看适配线径。 */
function summaryBits(part: PartRow): string[] {
  const bits: string[] = []
  if (part.kind === '护套' && part.cavities) bits.push(`${part.cavities} 孔`)
  if (part.series) bits.push(part.series)
  const wire = wireRangeText(part.wireLo, part.wireHi)
  if (wire) bits.push(wire)
  if (part.gender) bits.push(part.gender)
  if (part.sealing) bits.push(part.sealing)
  return bits
}

/** 整句摘要（`6 孔 · 6.3 · 插座`）。 */
export function partSummary(part: PartRow): string {
  return summaryBits(part).join(' · ')
}

/**
 * 摘要里**名称没说过的**那几段 —— 列表行右边只显示这些。
 *
 * 名称是自由文本，实际录进来的是「2 孔 6.3 扁平护套（插座）」这种自带孔数、系列、
 * 公母的写法，右边再印一遍「2 孔 · 6.3 · 插座」是纯重复，还占掉 77px。
 * 但名称也是可以随便改的 —— 改成「护套 A」之后这些段就都不在名称里了，
 * 规则会自动把它们补回右边，不需要谁记得去改摘要。
 *
 * 端子这类名称里没有线径的，`1~1.5 mm²` 会照常留下。
 */
export function extraSummary(part: PartRow): string {
  const name = part.name ?? ''
  return summaryBits(part)
    .filter((bit) => !name.includes(bit))
    .join(' · ')
}

/**
 * 类别 → 章的颜色类。
 *
 * 四类各一色：护套蓝 / 端子青 / 防水栓紫 / 盲堵与其它灰。以前只有「护套蓝、其余灰」
 * 两档，端子和盲堵挤在一起，扫一眼分不出这个件是护套还是端子。
 */
export function kindChipClass(kind: string): string {
  switch (kind) {
    case '护套':
      return 'k-shield'
    case '端子':
      return 'k-term'
    case '防水栓':
      return 'k-seal'
    default:
      return 'k-plug'
  }
}
