/**
 * 目录图片区的裁剪规则（从 `SlotPanel.vue` 抽出来的纯函数）。
 *
 * 旧版 `tools/catalog/crop.rs` 的行为：进裁剪模式后可以框很多块，每块归一个「组」，
 * 组再指派到槽位，最后按**目标槽位**把块上下拼成一张。这里只负责那套「块 ↔ 组 ↔ 槽位」
 * 的换算，真正的裁剪是后端命令。
 *
 * 三个容易错的地方（都写过用例）：
 *  - 画在同一张图上的框，标号按**组的顺序**编（不是按画框先后），换了组号不会跳；
 *  - 合并成图时按**槽位**分组（不是按组）：同一个槽位的几组本来就该拼成一张；
 *  - 组内按画框顺序、组与组之间按组号顺序（旧版就是这两级）。
 */
import type { CropMark } from '../components/ImageCanvas.vue'

/** 三个槽位的固定顺序（左栏是第一个）。 */
export const SLOT_NAMES = ['标准件', '技术条件', '规格'] as const

/** 三个槽位的标记色：框、徽章、组标签都用它，一眼看出这块要挂哪。 */
export const SLOT_COLORS: Record<string, string> = {
  标准件: '#4a69bd',
  技术条件: '#2f9e6f',
  规格: '#c8863c'
}

/** 裁剪会话里的一块（坐标是**转正后**源图的像素，后端按同一坐标系裁）。 */
export interface CropBox {
  id: number
  /** 这块来自哪个槽位的那张图（技术条件 / 规格可以一起裁）。 */
  srcSlot: string
  /** 目标组号。 */
  group: number
  x: number
  y: number
  w: number
  h: number
}

export interface CropGroup {
  id: number
  /** 这一组挂到哪个槽位。 */
  slot: string
}

export function slotColor(slot: string): string {
  return SLOT_COLORS[slot] ?? SLOT_COLORS['标准件']
}

/** 组号：现有最大值 + 1（不重用已删的号，免得同一会话里两块同号）。 */
export function nextGroupId(groups: readonly CropGroup[]): number {
  return groups.reduce((max, group) => Math.max(max, group.id), 0) + 1
}

/** 新组的默认槽位跟上一组错开，少改一次下拉。 */
export function alternateSlot(previous: string): string {
  return previous === '技术条件' ? '规格' : '技术条件'
}

export function groupSlotOf(groups: readonly CropGroup[], id: number): string {
  return groups.find((group) => group.id === id)?.slot ?? '标准件'
}

export function boxesOf(boxes: readonly CropBox[], id: number): number {
  return boxes.filter((box) => box.group === id).length
}

/** 某个槽位的图上有几块（「哪张图」标签上显示，切过去不会漏）。 */
export function boxesFrom(boxes: readonly CropBox[], slot: string): number {
  return boxes.filter((box) => box.srcSlot === slot).length
}

/** 当前这张图上该画的框（别的图上的框不画，免得串位）。 */
export function marksFor(
  boxes: readonly CropBox[],
  groups: readonly CropGroup[],
  slot: string
): CropMark[] {
  const order = new Map(groups.map((group, index) => [group.id, index + 1]))
  return boxes
    .filter((box) => box.srcSlot === slot)
    .map((box) => ({
      x: box.x,
      y: box.y,
      w: box.w,
      h: box.h,
      color: slotColor(groupSlotOf(groups, box.group)),
      label: String(order.get(box.group) ?? box.group)
    }))
}

/**
 * 生成挂图时按目标槽位分批：`[槽位, 该槽位的块]`，槽位按下单顺序。
 *
 * 传进去的数组不会被改动（调用方可能还要留着让用户撤回）。
 */
export function mergeBySlot(
  boxes: readonly CropBox[],
  groups: readonly CropGroup[]
): { slot: string; boxes: CropBox[] }[] {
  const bySlot = new Map<string, CropBox[]>()
  for (const box of [...boxes].sort((a, b) => a.group - b.group)) {
    const slot = groupSlotOf(groups, box.group)
    const list = bySlot.get(slot) ?? []
    list.push(box)
    bySlot.set(slot, list)
  }
  return [...bySlot.entries()].map(([slot, list]) => ({ slot, boxes: list }))
}
