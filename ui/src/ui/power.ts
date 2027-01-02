/**
 * 电源分配 / 接地的文案与即时提示（纯函数）。
 *
 * 后端管**硬门**（编号重复、上游不存在 / 成环、悬空引用都不让存）；这里只管
 * 「怎么说」和「边打字边能看出来的错」—— 编号重复要在输入框边上就红，等点保存
 * 才弹一句「有 2 条问题」等于让人自己去找。
 *
 * 判断一条规则都不在这里：负载合计、上游链路、谁挂了谁，全在 core
 * （`harness/power.rs`）算好 —— 前端再算一遍就是两个真相。
 */

import type { BoxFeedRow, BoxRow, FuseRow, FuseUseRow, GroundRow, PinUseRow } from '../api/harness'

/** 配电盒槽位键：盒 + 槽位号（大小写 / 空格不敏感），缺一返回空串。 */
export function slotKey(boxId: string | null | undefined, slot: string | null | undefined): string {
  const box = (boxId ?? '').trim().toLowerCase()
  const cell = (slot ?? '').trim().toLowerCase()
  return box && cell ? `${box}|${cell}` : ''
}

/** 同一只配电盒里被两条以上保险丝占用的槽位键（空槽位不算）。 */
export function duplicateSlotKeys(
  fuses: ReadonlyArray<{ boxId?: string | null; slot?: string | null }>
): string[] {
  const counts = new Map<string, number>()
  for (const fuse of fuses) {
    const key = slotKey(fuse.boxId, fuse.slot)
    if (key) counts.set(key, (counts.get(key) ?? 0) + 1)
  }
  return [...counts.entries()].filter(([, count]) => count > 1).map(([key]) => key)
}

/** 保险丝型式。**不是白名单**：盒子里还有 MIDI / 螺栓式，允许自己填。 */
export const FUSE_KINDS = ['片式', '方体', 'MEGA', '主保险']

/** 接地型式。 */
export const GROUND_KINDS = ['车身搭铁', '发动机搭铁', '蓄电池负极', '模块内部']

/**
 * 接地的固定形式（§49）：**怎么把它压到车身上**。
 *
 * 与 `GROUND_KINDS`（哪里的地）是两个问题，不能合并：同一个「发动机搭铁」可能是
 * 螺纹孔、也可能是穿孔螺栓，能叠几根差一倍。
 *
 * 顺序按「工厂里见得多少」排，第一个是默认值。
 */
export const GROUND_MOUNTS = [
  '螺栓搭铁',
  '螺纹孔搭铁',
  '穿孔螺栓搭铁',
  '快插搭铁',
  '接地夹',
  '编织带'
]

/**
 * 一个搭铁点上最多能并几根线。
 *
 * 依据是**这块地怎么固定**，不是「一颗螺栓的统一标准」：
 * - 螺栓搭铁：焊接螺柱能叠 3~6 个线鼻，取 6（和旧上限一致，老数据判出来的结论不变）；
 * - 螺纹孔搭铁：丝牙浅、拧不了太厚，3 根以上最下面那根压不紧；
 * - 穿孔螺栓搭铁：两面各一个线鼻，再多就夹不牢；
 * - 快插搭铁：专用端子座只有 1~2 个孔位，**不是「压几根」而是「几个回路」**；
 * - 接地夹 / 编织带：夹持面积小、每个点各一个端子。
 *
 * 认不出来的形式（自由文本，或者老数据空着）用 6：宁可少报，不要因为没填形式
 * 就把所有螺栓报成拥挤 —— 那会让人直接无视这条规则。
 */
export function groundCapacity(mount: string): number {
  switch ((mount ?? '').trim()) {
    case '螺栓搭铁':
      return 6
    case '螺纹孔搭铁':
      return 3
    case '穿孔螺栓搭铁':
      return 2
    case '快插搭铁':
      return 2
    case '接地夹':
      return 1
    case '编织带':
      return 2
    default:
      return 6
  }
}

/** 上游的三个常量（其余都该是一条保险丝）。 */
export const SOURCE_CONSTANTS = ['BAT', 'IG', 'ACC']

/** 常量的中文写法：`BAT` 对新人不是「常电」。 */
const SOURCE_LABELS: Record<string, string> = {
  BAT: '常电 BAT',
  IG: '点火 IG',
  ACC: '附件 ACC'
}

/** 下一个保险丝编号（`F01`、`F02`…）。按最大值数，不按条数（同 `nextGroupCode`）。 */
export function nextFuseCode(fuses: FuseRow[]): string {
  let max = 0
  for (const fuse of fuses) {
    const code = (fuse.code ?? '').trim()
    if (!code.startsWith('F')) continue
    const number = Number(code.slice(1))
    if (Number.isInteger(number) && number > max) max = number
  }
  return `F${String(max + 1).padStart(2, '0')}`
}

/** 下一个接地点编号（`G1`、`G2`…）。不补零：车身标签上写的就是 `G1`。 */
export function nextGroundCode(grounds: GroundRow[]): string {
  let max = 0
  for (const ground of grounds) {
    const code = (ground.code ?? '').trim()
    if (!code.startsWith('G')) continue
    const number = Number(code.slice(1))
    if (Number.isInteger(number) && number > max) max = number
  }
  return `G${max + 1}`
}

/** 新加一条保险丝：编号自动给，上游默认常电（现场九成是常电）。 */
export function emptyFuse(fuses: FuseRow[]): FuseRow {
  return {
    id: '',
    code: nextFuseCode(fuses),
    ratingMa: null,
    kind: '片式',
    upstream: 'BAT',
    place: '',
    remark: ''
  }
}

/** 新加一个接地点：编号自动给。 */
export function emptyGround(grounds: GroundRow[]): GroundRow {
  return {
    id: '',
    code: nextGroundCode(grounds),
    place: '',
    kind: '车身搭铁',
    // 默认螺栓搭铁：客车线束上最常见的一种，而且新的点多半就是某颗焊接螺柱
    mount: '螺栓搭铁',
    remark: ''
  }
}

/** 界面上怎么称呼：编号优先，没编号退回 id（空着也是能选中的一行）。 */
export function fuseTitle(fuse: FuseRow): string {
  const code = (fuse.code ?? '').trim()
  return code || fuse.id
}

export function groundTitle(ground: GroundRow): string {
  const code = (ground.code ?? '').trim()
  return code || ground.id
}

/** 电流显示：`15 A` / `0.5 A`；`null` 说「未填」而不是「0 A」。 */
export function ampText(ma: number | null | undefined): string {
  if (ma === null || ma === undefined) return '未填'
  if (ma % 1000 === 0) return `${ma / 1000} A`
  return `${(ma / 1000).toFixed(1)} A`
}

/** 输入框里的 A 转回 mA。空串给 `null`（**不给 0**：0 A 和没填是两件事）。 */
export function parseAmp(text: string): number | null {
  const raw = String(text ?? '').trim()
  if (!raw) return null
  const value = Number(raw)
  if (!Number.isFinite(value) || value < 0) return null
  return Math.round(value * 1000)
}

/**
 * 上游的显示写法（与后端 `source_text` 同一套规则）。
 *
 * 前端也算一遍是因为**边打字边要变**：选了别的上游，这一行得立刻跟着改，
 * 等存盘再刷新就太迟了。
 */
export function sourceText(upstream: string, fuses: FuseRow[]): string {
  const raw = (upstream ?? '').trim()
  if (!raw) return '未填'
  const constant = SOURCE_LABELS[raw.toUpperCase()]
  if (constant) return constant
  const hit = findFuse(fuses, raw)
  return hit ? `上游 ${fuseTitle(hit)}` : raw
}

/** 找保险丝：先认 id，再认编号（大小写不敏感）。与后端 `find_fuse` 一致。 */
export function findFuse(fuses: FuseRow[], key: string): FuseRow | null {
  const raw = (key ?? '').trim()
  if (!raw) return null
  const byId = fuses.find((fuse) => fuse.id === raw)
  if (byId) return byId
  const lower = (raw ?? '').toLowerCase()
  return (
    fuses.find((fuse) => (fuse.code ?? '').trim().toLowerCase() === lower) ?? null
  )
}

/** 找接地点：先认 id，再认编号。 */
export function findGround(grounds: GroundRow[], key: string): GroundRow | null {
  const raw = (key ?? '').trim()
  if (!raw) return null
  const byId = grounds.find((ground) => ground.id === raw)
  if (byId) return byId
  const lower = (raw ?? '').toLowerCase()
  return (
    grounds.find((ground) => (ground.code ?? '').trim().toLowerCase() === lower) ?? null
  )
}

/** 上游链路的写法：`F02 → F01 → 常电 BAT`。 */
export function chainText(chain: string[]): string {
  return (chain ?? []).filter((item) => item.trim()).join(' → ') || '—'
}

/**
 * 编号重复的（忽略大小写：盒子上 `f01` 和 `F01` 分不清）。
 * 同名多个时**每个都算**，让它们一起红 —— 只标后一个，人会以为前一个是对的。
 */
export function duplicateCodes(codes: string[]): string[] {
  const seen = new Map<string, number>()
  for (const code of codes) {
    const key = (code ?? '').trim().toLowerCase()
    if (!key) continue
    seen.set(key, (seen.get(key) ?? 0) + 1)
  }
  return codes
    .filter((code) => {
      const key = (code ?? '').trim().toLowerCase()
      return key !== '' && (seen.get(key) ?? 0) > 1
    })
    .map((code) => String(code ?? '').trim().toLowerCase())
}

/** 这条保险丝的负载写法：`12 A / 10 A`（已用 / 额定）。 */
export function loadText(use: FuseUseRow): string {
  return `${ampText(use.loadMa)} / ${ampText(use.fuse.ratingMa)}`
}

/**
 * 负载超出额定 → 要红。没填额定值不算超（算不出来，不是 0 A）。
 *
 * 自己算而不是用后端的 `overload`：在页面上把额定值改小，这一行得**立刻**变红，
 * 等存盘再刷新就太迟了（规则与 `FuseUse::overload` 一致）。
 */
export function overloadTone(use: FuseUseRow): 'ok' | 'warn' {
  const rating = use.fuse.ratingMa
  if (rating === null || rating === undefined || rating <= 0) return 'ok'
  return use.loadMa > rating ? 'warn' : 'ok'
}

/**
 * 成员怎么显示。**只列前几个**：一个接地点上可能压十几根线，列全了撑爆一行，
 * 而人看这一行要的是「挂上了没有」。
 */
export function memberText(members: PinUseRow[], limit = 3): string {
  const list = members ?? []
  if (!list.length) return '还没挂孔'
  const head = list.slice(0, limit).map((item) => item.title).join('、')
  const more = list.length > limit ? `…（共 ${list.length} 个）` : ''
  return `${head}${more}`
}

/**
 * 这个接地点被几条线束用着。
 *
 * 接地点是全局的，一个螺柱上压着三条线束的接地线是常态 —— 「跨了几束」正是
 * 接地策略要看的数：跨束越多，拆装时的相互牵连越大。
 */
export function harnessCount(members: PinUseRow[]): number {
  return new Set((members ?? []).map((item) => item.harnessId)).size
}

/** 接地点的横截面汇总写法：`3 根线（2 条线束）`。 */
export function groundSummary(members: PinUseRow[]): string {
  const count = (members ?? []).length
  if (!count) return '还没接孔'
  return `${count} 根线（${harnessCount(members)} 条线束）`
}

/** 盒体真正生效的馈电列表：显式 `feeds` 优先；老数据为空时把 `supply` 合成一路。 */
export function effectiveBoxFeeds(box: BoxRow | null | undefined): BoxFeedRow[] {
  if (!box) return []
  const feeds = (box.feeds ?? [])
    .map((feed) => ({
      code: (feed.code ?? '').trim(),
      upstream: (feed.upstream ?? '').trim(),
      upstreamPort: (feed.upstreamPort ?? '').trim(),
      ratingMa: feed.ratingMa ?? null
    }))
    .filter((feed) => feed.code || feed.upstream || feed.upstreamPort)
  if (feeds.length) return feeds
  const legacy = (box.supply ?? '').trim()
  return legacy ? [{ code: legacy, upstream: legacy, ratingMa: null }] : []
}

/**
 * 盒内保险丝解析到哪一路馈电（与后端 `resolve_fuse_feed` 同一套规则）：
 * 显式 `fuse.feed` 优先；否则按 `upstream` 匹配馈电代号 / 上游；匹配不到或
 * 命中多路都不猜，返回 null。
 */
export function resolveFuseBoxFeed(
  fuse: FuseRow | null | undefined,
  box: BoxRow | null | undefined
): BoxFeedRow | null {
  if (!fuse || !box) return null
  const feeds = effectiveBoxFeeds(box)
  const explicit = (fuse.feed ?? '').trim().toLowerCase()
  if (explicit) {
    return feeds.find((feed) => String(feed.code ?? '').toLowerCase() === explicit) ?? null
  }
  const upstream = (fuse.upstream ?? '').trim().toLowerCase()
  if (!upstream) return feeds.length === 1 ? feeds[0] : null
  const matches = feeds.filter(
    (feed) =>
      String(feed.code ?? '').toLowerCase() === upstream ||
      (!!feed.upstream && String(feed.upstream).toLowerCase() === upstream)
  )
  return matches.length === 1 ? matches[0] : null
}

/** 一路馈电上游解析后的展示信息。 */
export interface FeedUpstreamRef {
  kind: 'constant' | 'fuse' | 'box' | 'unknown'
  raw: string
  label: string
  fuseId?: string
  fuseCode?: string
  boxId?: string
  boxCode?: string
}

/**
 * 把馈电 / 保险丝的上游写法解析成看得懂的来源，规则与后端一致：
 * 常量优先；否则先认保险丝（id 或编号），再认配电盒（id 或编号）。
 * 上游是别的盒里的保险丝时，同时带上那只盒的 id / 编号，方便界面画出跨盒关系。
 */
export function resolveFeedUpstream(
  raw: string,
  boxes: ReadonlyArray<{ id: string; code: string }>,
  fuses: ReadonlyArray<{ id: string; code: string; boxId?: string; place?: string }>
): FeedUpstreamRef {
  const text = (raw ?? '').trim()
  if (!text) return { kind: 'unknown', raw: '', label: '未填' }
  const upper = text.toUpperCase()
  const constants: Record<string, string> = {
    BAT: '常电 BAT',
    IG: '点火 IG',
    ACC: '附件 ACC'
  }
  if (constants[upper]) {
    return { kind: 'constant', raw: text, label: constants[upper] }
  }
  const fuse = fuses.find((item) => item.id === text) ??
    fuses.find((item) => !!String(item.code ?? '').trim() && String(item.code).trim().toLowerCase() === text.toLowerCase())
  if (fuse) {
    const owner = fuse.boxId
      ? boxes.find((box) => box.id === fuse.boxId)
      : boxes.find((box) => !!String(box.code ?? '').trim() && !!String(fuse.place ?? '').trim() && String(box.code).trim().toLowerCase() === String(fuse.place).trim().toLowerCase())
    const code = String(fuse.code ?? '').trim() || fuse.id
    return {
      kind: 'fuse',
      raw: text,
      label: `上游保险丝 ${code}${owner?.code ? `（${owner.code}）` : ''}`,
      fuseId: fuse.id,
      fuseCode: code,
      boxId: owner?.id,
      boxCode: owner?.code
    }
  }
  const box = boxes.find((item) => item.id === text) ??
    boxes.find((item) => !!String(item.code ?? '').trim() && String(item.code).trim().toLowerCase() === text.toLowerCase())
  if (box) {
    const boxCode = String(box.code ?? '').trim()
    return {
      kind: 'box',
      raw: text,
      label: `上游盒体 ${boxCode || box.id}`,
      boxId: box.id,
      boxCode: boxCode || box.id
    }
  }
  return { kind: 'unknown', raw: text, label: text }
}

/** 一路馈电上游的显示写法。 */
export function feedUpstreamText(
  feed: BoxFeedRow,
  fuses: FuseRow[],
  boxes: BoxRow[] = []
): string {
  return resolveFeedUpstream(feed.upstream ?? '', boxes, fuses).label
}

/**
 * 上游下拉的候选：三个常量 + 别的保险丝。
 *
 * **排除自己**：一条保险丝的上游不可能是它自己（`power_problems` 会挡成环，
 * 但下拉里根本不该出现这个选项）。
 */
export function sourceOptions(fuses: FuseRow[], selfId: string): FuseRow[] {
  const id = (selfId ?? '').trim()
  return fuses.filter((fuse) => fuse.id !== id)
}
