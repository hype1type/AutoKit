/**
 * BOM 清单块里「按零件号记」的几列：图纸 / 数模勾选 + 模板配置的下拉多选列。
 *
 * 键都是**零件号**而不是行、不是路径：这些属性属于件本身，一个件装在三个子装配里
 * 也只该记一次；按位置记的话，重新读一次指向就错了。
 *
 * 独立于 `bom.ts`：那边已经超过 400 行上限（§1.2），新功能不再往里面塞；
 * `bom.ts` 仍 `export *` 这里的东西，旧的 import 路径不用改。
 */
import type { BomNodeItem, BomValue } from './bom'

/**
 * 人工核对的两列：图纸 / 数模。
 */
export type MarkKind = '图纸' | '数模'

/** 值里的字段名。 */
const MARK_FIELD: Record<MarkKind, '有图纸' | '有数模'> = {
  图纸: '有图纸',
  数模: '有数模'
}

/** 两种勾选各自命中的零件号（老数据 / 手工改坏的都不让它炸）。 */
export interface BomMarkSets {
  图纸: Set<string>
  数模: Set<string>
}

function markSet(raw: unknown): Set<string> {
  if (!Array.isArray(raw)) return new Set()
  const codes = raw.map((code) => String(code ?? '').trim()).filter((code) => code !== '')
  return new Set(codes)
}

export function bomMarkSets(value: BomValue): BomMarkSets {
  return { 图纸: markSet(value.有图纸), 数模: markSet(value.有数模) }
}

/** 勾 / 取消一格 → 新的块值（别的字段一个都不动）。 */
export function toggleMark(value: BomValue, kind: MarkKind, code: string, next: boolean): BomValue {
  if (code === '') return value
  const list = [...markSet(value[MARK_FIELD[kind]])]
  const at = list.indexOf(code)
  if (next && at < 0) list.push(code)
  if (!next && at >= 0) list.splice(at, 1)
  return { ...value, [MARK_FIELD[kind]]: list }
}

/** 树里能勾的零件号（空编号的行没有可挂的键，界面也不给勾选框）。 */
export function treeCodes(nodes: readonly BomNodeItem[]): string[] {
  const seen = new Set<string>()
  walk(nodes)
  return [...seen]

  function walk(list: readonly BomNodeItem[]) {
    for (const node of list) {
      if (node.零件号 !== '') seen.add(node.零件号)
      walk(node.子件 ?? [])
    }
  }
}

/** 进度：`3/8` —— 「还有几个没核」。total 是树里去重后的零件号数量。 */
export function markProgress(
  nodes: readonly BomNodeItem[],
  marks: ReadonlySet<string>
): { done: number; total: number } {
  const codes = treeCodes(nodes)
  return { done: codes.filter((code) => marks.has(code)).length, total: codes.length }
}

/**
 * 重新读一份清单时，把上一份的勾选按零件号带过来。
 *
 * 别的校对标记（`已校对`）重读就清，这一组不清：勾的是「这个件在系统里有没有图纸」，
 * 是**件本身的属性**，不是这次快照的属性 —— 重读一次就清空，等于让人从头点一遍。
 * 已经不在树里的件顺手丢掉，免得文件里攒一串看不见的编号。
 * 模板配置的下拉列同理，一起按零件号带过来。
 */
export function carryMarks(next: BomValue, prev: BomValue): BomValue {
  const codes = new Set(treeCodes(next.结构 ?? []))
  const keep = (kind: MarkKind) => [...markSet(prev[MARK_FIELD[kind]])].filter((code) => codes.has(code))
  const out: BomValue = { ...next }
  const drawings = keep('图纸')
  const models = keep('数模')
  if (drawings.length > 0) out.有图纸 = drawings
  if (models.length > 0) out.有数模 = models
  const tags = carryTags(prev.标签, codes)
  if (tags) out.标签 = tags
  return out
}

// ---------------------------------------------------------------------------
// 模板配置的下拉多选列
// ---------------------------------------------------------------------------

/**
 * 模板里 BOM 块的 `选项` 约定（位置即语义，和判断 / 脚本块一致）：
 * `[列标题, 候选值1, 候选值2, ...]`。
 *
 * 老模板没有候选项 → 返回 `null`，结构页不显示这一列（保持原样）。
 * 标题留空时给默认名「分类」，免得表头空着看不出来是什么。
 */
export interface BomTagConfig {
  title: string
  options: string[]
}

export function bomTagConfig(raw: readonly string[] | null | undefined): BomTagConfig | null {
  if (!Array.isArray(raw)) return null
  const title = String(raw[0] ?? '').trim() || '分类'
  const seen = new Set<string>()
  const options: string[] = []
  for (const item of raw.slice(1)) {
    const text = String(item ?? '').trim()
    if (text === '' || seen.has(text)) continue
    seen.add(text)
    options.push(text)
  }
  return options.length > 0 ? { title, options } : null
}

/** 块值里按零件号存的下拉选择（清洗坏数据，空数组不占位）。 */
export function bomTagMap(value: BomValue): Record<string, string[]> {
  const raw = value.标签
  if (!raw || typeof raw !== 'object' || Array.isArray(raw)) return {}
  const out: Record<string, string[]> = {}
  for (const [rawCode, rawValues] of Object.entries(raw)) {
    const code = rawCode.trim()
    if (code === '' || !Array.isArray(rawValues)) continue
    const picked = [...new Set(rawValues.map((item) => String(item ?? '').trim()).filter(Boolean))]
    if (picked.length > 0) out[code] = picked
  }
  return out
}

/** 某个零件号已选中的值（没有就是空数组）。 */
export function bomTagValues(value: BomValue, code: string): string[] {
  if (code === '') return []
  return [...(bomTagMap(value)[code] ?? [])]
}

/**
 * 改一个零件号的下拉多选 → 新的块值（别的字段一个都不动）。
 *
 * 只收模板候选值里的项（「只允许候选选择」在纯函数里也守一道）；清空时把该零件号的
 * 记录删掉，整张表都空时连 `标签` 字段都不写进文件 —— 和 `carryMarks` 一个口径。
 */
export function setTagValues(
  value: BomValue,
  code: string,
  values: readonly string[],
  allowed: readonly string[]
): BomValue {
  if (code === '') return value
  const allow = new Set(allowed.map((item) => String(item ?? '').trim()).filter(Boolean))
  const picked = [...new Set(values.map((item) => String(item ?? '').trim()).filter((item) => allow.has(item)))]
  // 按候选值顺序存，数据稳定：同一组选择不管点选顺序如何都得到同一份 JSON
  const ordered = allowed.filter((item) => picked.includes(item))
  const next = { ...bomTagMap(value) }
  if (ordered.length > 0) next[code] = ordered
  else delete next[code]
  const out: BomValue = { ...value }
  if (Object.keys(next).length > 0) out.标签 = next
  else delete out.标签
  return out
}

/** 重读时按零件号保留标签，丢掉已经不在新树里的件。 */
function carryTags(raw: unknown, codes: ReadonlySet<string>): Record<string, string[]> | null {
  const map = bomTagMap({ 标签: raw as Record<string, string[]> | undefined })
  const out: Record<string, string[]> = {}
  for (const [code, values] of Object.entries(map)) {
    if (codes.has(code)) out[code] = values
  }
  return Object.keys(out).length > 0 ? out : null
}