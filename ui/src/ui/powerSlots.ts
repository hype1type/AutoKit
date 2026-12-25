/**
 * 配电盒槽位占用模型（纯函数）。
 *
 * 输入是页面上正在编辑的 `boxes` / `fuses`，所以边改槽位总数、边挪槽位、
 * 边改馈电都能当场重排，不用等存盘。口径与后端 `power_box_problems` 一致：
 *  - 槽位号只认数字 `1..=slotCount`；`slotCount = 0` 表示没设槽位总数，不排空槽；
 *  - 同盒同槽位两条以上 = 重复占用（冲突）；
 *  - 设了槽位总数，数字槽位 `< 1` 或 `> slotCount` = 越界；
 *  - 盒内保险丝对不上任何馈电 = 未归属馈电（`resolveFuseBoxFeed` 返回空）。
 *
 * 这里只管展示模型，不改数据。
 */
import type { BoxRow, FuseRow } from '../api/harness'
import { fuseTitle, resolveFuseBoxFeed } from './power'

export interface SlotFuse {
  /** 在 `fuses` 里的下标，点它跳回保险丝详情。 */
  index: number
  fuse: FuseRow
  label: string
  /** 解析到的盒内馈电代号；对不上时是填写的馈电 / 上游原值。 */
  feed: string
  /** 盒内保险丝对不上任何一路馈电。 */
  feedMissing: boolean
}

export interface BoxSlotCell {
  slot: number
  /** 格子里的人读标签，`09` 这种补零按槽位位数对齐。 */
  label: string
  fuses: SlotFuse[]
  status: 'empty' | 'used' | 'conflict' | 'out'
  feedMissing: boolean
}

export interface ExtraSlot {
  /** 非数字槽位号（如 `A1`）或越界的数字槽位原值。 */
  slot: string
  fuses: SlotFuse[]
  outOfRange: boolean
  feedMissing: boolean
}

export interface BoxSlotBoard {
  key: string
  box: BoxRow
  boxId: string
  code: string
  name: string
  slotCount: number
  /** 1..slotCount 的格位；没用槽位总数时为空。 */
  cells: BoxSlotCell[]
  /** 非数字槽位 / 越界数字槽位 / 没设槽位总数时的已用槽位。 */
  extras: ExtraSlot[]
  /** 盒内没填槽位的保险丝。 */
  unassigned: SlotFuse[]
  occupiedCells: number
  emptyCells: number
  conflictSlots: number
  outOfRangeSlots: number
  unassignedCount: number
  feedMissingCount: number
  totalFuses: number
}

export interface SlotBoardModel {
  boxes: BoxSlotBoard[]
  /** 没进配电盒，或 `boxId` 指向已不存在的盒体。 */
  loose: SlotFuse[]
  totals: {
    boxes: number
    occupied: number
    capacity: number
    empty: number
    conflicts: number
    outOfRange: number
    unassigned: number
    feedMissing: number
    loose: number
  }
}

function boxKey(box: BoxRow, index: number): string {
  return box.id || `unsaved:${index}`
}

function slotSortKey(slot: string): [number, string] {
  const text = slot.trim()
  if (/^\d+$/.test(text)) return [Number(text), '']
  return [Number.POSITIVE_INFINITY, text.toLowerCase()]
}

function compareSlots(a: string, b: string): number {
  const [an, at] = slotSortKey(a)
  const [bn, bt] = slotSortKey(b)
  if (an !== bn) return an - bn
  return at.localeCompare(bt)
}

function padWidth(count: number): number {
  return Math.max(2, String(Math.max(count, 0)).length)
}

function padSlot(value: number, width: number): string {
  return String(value).padStart(width, '0')
}

/** 给盒内保险丝算槽位模型；`box` 是它指向的盒（已知存在）。 */
export function buildBoxSlots(
  box: BoxRow,
  boxIndex: number,
  fuses: FuseRow[]
): BoxSlotBoard {
  const boxId = box.id ?? ''
  const slotCount = Math.max(0, Math.floor(Number(box.slotCount ?? 0) || 0))
  const inBox: SlotFuse[] = []
  fuses.forEach((fuse, index) => {
    if (boxId && fuse.boxId === boxId) {
      const resolved = resolveFuseBoxFeed(fuse, box)
      const rawFeed = (fuse.feed ?? '').trim()
      inBox.push({
        index,
        fuse,
        label: fuseTitle(fuse),
        feed: resolved ? resolved.code : rawFeed || (fuse.upstream ?? '').trim(),
        feedMissing: !resolved
      })
    }
  })

  const bySlot = new Map<string, { slot: string; fuses: SlotFuse[] }>()
  const unassigned: SlotFuse[] = []
  for (const item of inBox) {
    const slot = (item.fuse.slot ?? '').trim()
    if (!slot) {
      unassigned.push(item)
      continue
    }
    const key = slot.toLowerCase()
    const bucket = bySlot.get(key)
    if (bucket) bucket.fuses.push(item)
    else bySlot.set(key, { slot, fuses: [item] })
  }

  const width = padWidth(slotCount)
  const cells: BoxSlotCell[] = []
  if (slotCount > 0) {
    for (let number = 1; number <= slotCount; number += 1) {
      const bucket = bySlot.get(String(number))
      cells.push({
        slot: number,
        label: padSlot(number, width),
        fuses: bucket?.fuses ?? [],
        status: !bucket || bucket.fuses.length === 0
          ? 'empty'
          : bucket.fuses.length > 1
            ? 'conflict'
            : 'used',
        feedMissing: Boolean(bucket?.fuses.some((item) => item.feedMissing))
      })
      if (bucket) bySlot.delete(String(number))
    }
  }

  const extras: ExtraSlot[] = [...bySlot.values()]
    .sort((a, b) => compareSlots(a.slot, b.slot))
    .map((bucket) => {
      const numeric = /^-?\d+$/.test(bucket.slot)
      const outOfRange =
        slotCount > 0 &&
        numeric &&
        (Number(bucket.slot) < 1 || Number(bucket.slot) > slotCount)
      return {
        slot: bucket.slot,
        fuses: bucket.fuses,
        outOfRange,
        feedMissing: bucket.fuses.some((item) => item.feedMissing)
      }
    })

  const occupiedCells = cells.filter((cell) => cell.fuses.length > 0).length
  const conflictSlots =
    cells.filter((cell) => cell.status === 'conflict').length +
    extras.filter((item) => item.fuses.length > 1).length
  const outOfRangeSlots = extras.filter((item) => item.outOfRange).length
  const feedMissingCount = inBox.filter((item) => item.feedMissing).length

  return {
    key: boxKey(box, boxIndex),
    box,
    boxId,
    code: box.code || '未编号',
    name: box.name || (boxId ? '未命名盒体' : '新盒体（未保存）'),
    slotCount,
    cells,
    extras,
    unassigned,
    occupiedCells,
    emptyCells: cells.length - occupiedCells,
    conflictSlots,
    outOfRangeSlots,
    unassignedCount: unassigned.length,
    feedMissingCount,
    totalFuses: inBox.length
  }
}

/** 整页模型：每只盒的槽位状态 + 没进盒的保险丝 + 汇总。 */
export function buildSlotBoard(boxes: BoxRow[], fuses: FuseRow[]): SlotBoardModel {
  const known = new Set(boxes.map((box) => box.id).filter((id): id is string => Boolean(id)))
  const loose: SlotFuse[] = []
  fuses.forEach((fuse, index) => {
    if (fuse.boxId && known.has(fuse.boxId)) return
    loose.push({
      index,
      fuse,
      label: fuseTitle(fuse),
      feed: (fuse.feed ?? '').trim() || (fuse.upstream ?? '').trim(),
      feedMissing: false
    })
  })

  const models = boxes.map((box, index) => buildBoxSlots(box, index, fuses))
  const totals = {
    boxes: models.length,
    occupied: models.reduce((sum, item) => sum + item.occupiedCells, 0),
    capacity: models.reduce((sum, item) => sum + item.slotCount, 0),
    empty: models.reduce((sum, item) => sum + item.emptyCells, 0),
    conflicts: models.reduce((sum, item) => sum + item.conflictSlots, 0),
    outOfRange: models.reduce((sum, item) => sum + item.outOfRangeSlots, 0),
    unassigned: models.reduce((sum, item) => sum + item.unassignedCount, 0),
    feedMissing: models.reduce((sum, item) => sum + item.feedMissingCount, 0),
    loose: loose.length
  }
  return { boxes: models, loose, totals }
}