/**
 * 电器库表单的纯换算（可单测的那一半）。
 *
 * 组件里算错不会报错，只表现为「看起来差一点」——线径显示成 0.35000000000000003
 * 就是典型。所以换算全部放这里，组件只调用。
 *
 * 线径的内部存法是 `mm² × 100` 的整数（`35` = 0.35 mm²），与
 * `carre_core::electric` 一致；显示时除以 100，录进来时乘回去。
 */

import type { GuessRow, PartKind, PartRow } from '../api/electric'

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

/** 新建一条时的初始值。件号留空，由用户填。 */
export function emptyPart(kind: PartKind = '护套'): PartRow {
  return {
    code: '',
    name: '',
    kind,
    series: '',
    cavities: kind === '护套' ? 1 : null,
    gender: '',
    wireLo: null,
    wireHi: null,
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
 * 与后端 `commands/electric.rs` 的校验**故意重复**：后端那道是底线（任何入口
 * 都得守），这道是为了不用等一次 IPC 往返就能红在输入框旁边。
 */
export function validatePart(part: PartRow): string {
  if (!part.code.trim()) return '件号不能空——它就是这个件在库里的身份'
  if (part.kind === '护套' && (part.cavities === null || part.cavities < 1)) {
    return '护套必须填孔数：孔位定义的行数按它生成，缺了就没法建孔位'
  }
  if (part.wireLo !== null && part.wireHi !== null && part.wireLo > part.wireHi) {
    return '线径下限比上限大，两个值写反了'
  }
  return ''
}

/** 列表行右边那句摘要：护套看孔数，其余看适配线径。 */
export function partSummary(part: PartRow): string {
  const bits: string[] = []
  if (part.kind === '护套' && part.cavities) bits.push(`${part.cavities} 孔`)
  if (part.series) bits.push(part.series)
  const wire = wireRangeText(part.wireLo, part.wireHi)
  if (wire) bits.push(wire)
  if (part.gender) bits.push(part.gender)
  if (part.sealing) bits.push(part.sealing)
  return bits.join(' · ')
}

/**
 * 把「按件号猜出来的字段」并进草稿，返回**实际填了哪几项**（中文名，给提示行用）。
 *
 * 两条规矩：
 *
 * 1. **只动件号直读的那几项**：类别 / 名称 / 系列 / 孔数 / 公母 / 线径。
 *    防护、适配覆盖、备注是人的判断（件号里没写），一个字符都不碰。
 * 2. **这几项每次解析都重算**，包括「这次读不出来就清空」。不做「只填空着的」——
 *    改完件号再解析却留着上一个件号的系列，是这里最危险的一种脏数据：
 *    它看着有值，适配却全错，而且没人会再去核。人的手改在提示行里看得见。
 */
export function fillGuess(draft: PartRow, guess: GuessRow): string[] {
  // 认不出就一个字都不改：空白会提醒人补，编一个值不会
  if (!guess.kind) return []
  const filled: string[] = []

  if (draft.kind !== guess.kind) {
    draft.kind = guess.kind
    filled.push('类别')
  }
  if (draft.name !== guess.name) {
    draft.name = guess.name
    if (guess.name) filled.push('名称')
  }
  if (draft.series !== guess.series) {
    draft.series = guess.series
    if (guess.series) filled.push('系列')
  }
  // 孔数只有护套有：猜成端子就清空（端子上带孔数是脏数据）
  const cavities = guess.kind === '护套' ? guess.cavities : null
  if (draft.cavities !== cavities) {
    draft.cavities = cavities
    if (cavities !== null) filled.push('孔数')
  }
  if (draft.gender !== guess.gender) {
    draft.gender = guess.gender
    if (guess.gender) filled.push('公母')
  }
  if (draft.wireLo !== guess.wireLo) {
    draft.wireLo = guess.wireLo
    if (guess.wireLo !== null) filled.push('线径下限')
  }
  if (draft.wireHi !== guess.wireHi) {
    draft.wireHi = guess.wireHi
    if (guess.wireHi !== null) filled.push('线径上限')
  }
  return filled
}
