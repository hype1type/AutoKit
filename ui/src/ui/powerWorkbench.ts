/**
 * 电源分配 / 接地工作台（方案 A）的纯函数。
 *
 * 后端 `harness_power` 给的是**已保存**那一份的汇总（负载、成员、上游链）。
 * 页面上改一个额定值 / 上游 / 位置后要当场变，不能等存盘刷新，所以这里在
 * 本地行上重算那几样显示量；规则与 `carre-core/src/harness/power.rs` 对齐。
 */

import type {
  BoxRow,
  FuseRow,
  FuseUseRow,
  GroundRow,
  GroundUseRow,
  PinUseRow
} from '../api/harness'
import {
  ampText,
  duplicateSlotKeys,
  findFuse,
  fuseTitle,
  groundCapacity,
  groundTitle,
  resolveFuseBoxFeed,
  slotKey,
  sourceText
} from './power'

export type PowerTab = 'fuse' | 'ground' | 'slots' | 'calc'
export type PowerFilter = 'all' | 'warn' | 'empty'

/** 左栏「按配电盒」筛子的固定键。 */
export const NO_BOX = '__none__'
export const UNSAVED_BOX_PREFIX = 'unsaved:'

export interface PowerAlert {
  tone: 'danger' | 'warn'
  text: string
  /** 点这条提示时跳到哪一行（没有对应行就只是显示）。 */
  kind?: PowerTab
  index?: number
}

/** 新加的盒体还没有 id（保存后才有），左栏用一个不会撞上真实 id 的本地键。 */
export function boxFilterKey(box: BoxRow, index: number): string {
  return box.id || `${UNSAVED_BOX_PREFIX}${index}`
}

/**
 * 本地上游链路，和 core 的 `fuse_chain` 同一套算法：
 * `[F02, F01, 常电 BAT]`，第一个是自己；成环就停下并标出来。
 *
 * 用对象集合判重而不是 id：新加的两行 id 都是空串，用 id 会把它们当成同一个。
 */
export function localFuseChain(fuses: FuseRow[], fuse: FuseRow): string[] {
  const chain = [fuseTitle(fuse)]
  const seen = new Set<FuseRow>([fuse])
  let current = fuse
  for (let step = 0; step < 12; step += 1) {
    const next = (current.upstream ?? '').trim()
    if (!next) break
    const constant = next.toUpperCase()
    if (constant === 'BAT' || constant === 'IG' || constant === 'ACC') {
      chain.push(sourceText(next, fuses))
      break
    }
    const up = findFuse(fuses, next)
    if (!up) {
      chain.push(next)
      break
    }
    if (seen.has(up)) {
      chain.push(`${fuseTitle(up)}（成环）`)
      break
    }
    seen.add(up)
    chain.push(fuseTitle(up))
    current = up
  }
  return chain
}

/**
 * 一条本地保险丝 + 后端给的成员汇总 = 当前该显示的样子。
 * 新加还没保存的行没有后端 use，按「0 个孔、负载 0」处理。
 */
export function localFuseUse(
  fuses: FuseRow[],
  fuse: FuseRow,
  base?: FuseUseRow | null
): FuseUseRow {
  const members = base?.members ?? []
  const loadMa = base?.loadMa ?? 0
  const rating = fuse.ratingMa
  return {
    fuse,
    members,
    loadMa,
    chain: localFuseChain(fuses, fuse),
    sourceText: sourceText(fuse.upstream, fuses),
    overload: rating !== null && rating !== undefined && rating > 0 && loadMa > rating
  }
}

/**
 * 顶部提示条的内容：和后端 `power_notes` 同一批口径（没填额定 / 超载 / 没挂孔 /
 * 没写上游 / 接地没接孔 / 空挂的孔），另加接地容量超限（DRC 用的那条规则）。
 * 后端 `notes` 只随保存刷新，这里用本地行算才能边改边变。
 */
export function workbenchAlerts(
  fuses: FuseRow[],
  grounds: GroundRow[],
  baseFuses: FuseUseRow[],
  baseGrounds: GroundUseRow[],
  barePowerCount: number,
  bareGroundCount: number,
  boxes: BoxRow[] = []
): PowerAlert[] {
  const out: PowerAlert[] = []
  const fuseBase = new Map(baseFuses.map((item) => [item.fuse.id, item]))
  const boxById = new Map(boxes.filter((box) => !!box.id).map((box) => [box.id, box]))
  const dupSlots = new Set(duplicateSlotKeys(fuses))

  fuses.forEach((fuse, index) => {
    const base = fuse.id ? fuseBase.get(fuse.id) ?? null : null
    const use = localFuseUse(fuses, fuse, base)
    const label = fuseTitle(fuse)
    const rating = fuse.ratingMa
    if (rating === null || rating === undefined) {
      out.push({ tone: 'warn', text: `${label} 没填额定电流：过载算不出来`, kind: 'fuse', index })
    } else if (use.overload) {
      out.push({
        tone: 'danger',
        text: `${label} 负载合计 ${ampText(use.loadMa)}，超过额定 ${ampText(rating)}`,
        kind: 'fuse',
        index
      })
    }
    if (!use.members.length) {
      out.push({ tone: 'warn', text: `${label} 还没挂孔`, kind: 'fuse', index })
    }
    if (!(fuse.upstream ?? '').trim()) {
      out.push({ tone: 'warn', text: `${label} 没写上游`, kind: 'fuse', index })
    }
    const box = fuse.boxId ? boxById.get(fuse.boxId) : undefined
    if (box && dupSlots.has(slotKey(fuse.boxId, fuse.slot))) {
      out.push({
        tone: 'danger',
        text: `${label} 在配电盒 ${box.code || '未编号'} 里的槽位 ${fuse.slot?.trim() || ''} 重复了：一个槽位只能放一条保险丝`,
        kind: 'fuse',
        index
      })
    }
    if (box && !resolveFuseBoxFeed(fuse, box)) {
      out.push({
        tone: 'warn',
        text: `${label} 在配电盒 ${box.code || '未编号'} 里对不上任何馈电：补一路馈电或指定所属馈电`,
        kind: 'fuse',
        index
      })
    }
  })

  const groundBase = new Map(baseGrounds.map((item) => [item.ground.id, item]))
  grounds.forEach((ground, index) => {
    const base = ground.id ? groundBase.get(ground.id) : undefined
    const count = base?.members.length ?? 0
    const label = groundTitle(ground)
    if (!count) {
      out.push({ tone: 'warn', text: `${label} 还没接孔`, kind: 'ground', index })
      return
    }
    const cap = groundCapacity(ground.mount)
    if (count > cap) {
      out.push({
        tone: 'danger',
        text: `${label} 压了 ${count} 根线，超过「${ground.mount || '螺栓搭铁'}」上限 ${cap} 根`,
        kind: 'ground',
        index
      })
    }
  })

  if (barePowerCount > 0) {
    out.push({ tone: 'warn', text: `还有 ${barePowerCount} 个电源孔没指定保险丝` })
  }
  if (bareGroundCount > 0) {
    out.push({ tone: 'warn', text: `还有 ${bareGroundCount} 个接地孔没指定接地点` })
  }
  return out
}

/** 搜索一条保险丝：编号 / 位置 / 型式 / 上游 / 备注 / 配电盒 / 挂着的孔。 */
export function fuseMatches(
  fuse: FuseRow,
  use: FuseUseRow,
  box: BoxRow | null,
  query: string
): boolean {
  const q = (query ?? '').trim().toLowerCase()
  if (!q) return true
  const text = [
    fuse.code,
    fuse.place,
    fuse.kind,
    fuse.remark,
    fuse.feed,
    sourceText(fuse.upstream, []),
    use.sourceText,
    box ? `${box.code} ${box.name}` : '未进配电盒',
    ...use.members.map(
      (item) => `${item.title} ${item.desc} ${item.harnessCode} ${item.connectorCode}`
    )
  ]
    .join(' ')
    .toLowerCase()
  return text.includes(q)
}

/** 搜索一个接地点：编号 / 位置 / 型式 / 固定形式 / 备注 / 压着的孔。 */
export function groundMatches(
  ground: GroundRow,
  members: PinUseRow[],
  query: string
): boolean {
  const q = (query ?? '').trim().toLowerCase()
  if (!q) return true
  const text = [
    ground.code,
    ground.place,
    ground.kind,
    ground.mount,
    ground.remark,
    ...members.map(
      (item) => `${item.title} ${item.desc} ${item.harnessCode} ${item.connectorCode}`
    )
  ]
    .join(' ')
    .toLowerCase()
  return text.includes(q)
}