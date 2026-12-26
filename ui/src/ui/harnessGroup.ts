/**
 * 线组（双绞 / 屏蔽）的文案与即时提示（纯函数）。
 *
 * 后端管**硬门**（组号重复、类型看不懂、引出线指错孔都不让存）；这里只管
 * 「怎么说」和「边打字边能看出来的错」—— 组号重复要在输入框边上就标出来，
 * 等到点保存才弹一句红字，人得回头找是哪一组。
 */

import type { WireGroupRow } from '../api/harness'

/** 三种形态。**「双绞屏蔽」单独一档**：屏蔽层包在绞好的那对外面，顺序有意义。 */
export const GROUP_KINDS = ['双绞', '屏蔽', '双绞屏蔽']

/** 屏蔽方式的候选（不是白名单：热缩管 + 编织这类写法允许自己填）。 */
export const SHIELD_MATERIALS = ['编织', '铝箔', '缠绕']

export function isTwisted(kind: string): boolean {
  return kind === '双绞' || kind === '双绞屏蔽'
}

export function isShielded(kind: string): boolean {
  return kind === '屏蔽' || kind === '双绞屏蔽'
}

/** 组号前缀：双绞 `P`、屏蔽 `S`、双绞屏蔽 `PS`。 */
export function codePrefix(kind: string): string {
  if (kind === '屏蔽') return 'S'
  if (kind === '双绞屏蔽') return 'PS'
  return 'P'
}

/**
 * 下一个组号（`P1`、`P2`…）。按**最大值**数，不按组数 —— 删掉 `P2` 再新建，
 * 不该又生出 `P2`（图纸上已经有人认这个号了）。
 */
export function nextGroupCode(groups: WireGroupRow[], kind: string): string {
  const prefix = codePrefix(kind)
  let max = 0
  for (const group of groups) {
    const code = (group.code ?? '').trim()
    if (!code.startsWith(prefix)) continue
    const number = Number(code.slice(prefix.length))
    if (Number.isInteger(number) && number > max) max = number
  }
  return `${prefix}${max + 1}`
}

/** 新加一个组：组号自动给，类型默认双绞（现场九成是双绞）。 */
export function emptyGroup(groups: WireGroupRow[], kind = '双绞'): WireGroupRow {
  return {
    id: '',
    code: nextGroupCode(groups, kind),
    name: '',
    kind,
    pitchMm: null,
    shield: '',
    drain: '',
    remark: '',
    members: []
  }
}

/** 界面上怎么称呼它：`P1 双绞`（和图纸上标的那几个字一致）。 */
export function groupTitle(group: WireGroupRow): string {
  const code = (group.code ?? '').trim()
  const kind = (group.kind ?? '').trim()
  if (!code) return group.id
  return kind ? `${code} ${kind}` : code
}

/**
 * 成员怎么显示。**线号只列前几个**：一对绞线可能挂十几根，列全了弹框就撑爆了，
 * 而人看这一行要的是「挂上了没有」。
 */
export function memberText(group: WireGroupRow, limit = 6): string {
  const members = group.members ?? []
  if (!members.length) return '还没有线'
  const head = members.slice(0, limit).join('、')
  const more = members.length > limit ? `…（共 ${members.length} 根）` : ''
  return `${members.length} 根：${head}${more}`
}

/**
 * 引出线怎么读。空着不是错：两端靠屏蔽夹接车身是常规做法 ——
 * 所以写「靠屏蔽夹接车身」，不写「未填」（「未填」看着像漏了一格）。
 */
export function drainText(drain: string): string {
  const raw = (drain ?? '').trim()
  if (!raw) return '靠屏蔽夹接车身'
  const [connector, pin] = raw.split('/')
  if (!connector || !pin) return raw
  return `${connector.trim()} 的 ${pin.trim()} 号孔`
}

/**
 * 组号重复的组 id（忽略大小写：图纸上 `p1` 和 `P1` 分不清）。
 * 同名多个时**每个都算**，界面上让它们一起红 —— 只标后一个，人会以为前一个是对的。
 */
export function duplicateCodes(groups: WireGroupRow[]): string[] {
  const seen = new Map<string, number>()
  for (const group of groups) {
    const code = (group.code ?? '').trim().toLowerCase()
    if (!code) continue
    seen.set(code, (seen.get(code) ?? 0) + 1)
  }
  return groups
    .filter((group) => {
      const code = (group.code ?? '').trim().toLowerCase()
      return code !== '' && (seen.get(code) ?? 0) > 1
    })
    .map((group) => String(group.code ?? '').trim().toLowerCase())
}

/** 这个组能删吗：删了成员线会变成未分组，得先问一句。 */
export function removeWarning(group: WireGroupRow): string {
  const count = (group.members ?? []).length
  if (!count) return `删除线组「${groupTitle(group)}」？`
  return `删除线组「${groupTitle(group)}」？这组里的 ${count} 根线会变成未分组（线本身不删）。`
}
