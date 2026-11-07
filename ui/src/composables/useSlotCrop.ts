/**
 * 目录图片区的「裁剪会话」（从 `SlotPanel.vue` 拆出来的）。
 *
 * 它只管一件事：用户框了哪些块、每块归哪一组、每组挂到哪个槽位，以及「生成并挂图」
 * 那次调用。左右两栏的画布、当前栏是哪一栏、换编号时的清理，都留给面板。
 *
 * 「哪一栏有图」这种判断不在这里：进裁剪模式时如果当前栏是空的，面板自己把当前栏
 * 挪到有图的那一栏，挪完再 `start(slotName)`。
 */
import { ref } from 'vue'

import { cropRectsToSlot, type SlotInfo } from '../api/image'
import { useAppStore } from '../stores/app'
import { toastError, toastOk } from '../ui/feedback'
import {
  alternateSlot,
  groupSlotOf,
  mergeBySlot,
  nextGroupId,
  type CropBox,
  type CropGroup
} from '../ui/slotCrop'

export function useSlotCrop(options: {
  /** 当前编号（用 getter：换一条之后要裁的是新的那件）。 */
  code: () => string
  /** 三个槽位的最新信息（取源图路径和旋转角）。 */
  slots: () => SlotInfo[]
  reload: () => Promise<void>
  /** 挂完图通知父组件（它要重读详情和列表）。 */
  changed: () => void
}) {
  const app = useAppStore()
  const on = ref(false)
  const boxes = ref<CropBox[]>([])
  const groups = ref<CropGroup[]>([])
  const activeGroup = ref(1)
  const busy = ref(false)
  let seed = 0

  function reset() {
    on.value = false
    boxes.value = []
    groups.value = []
    activeGroup.value = 1
  }

  /** 进裁剪模式：第一组默认挂到当前栏那个槽位。 */
  function start(slotName: string) {
    on.value = true
    boxes.value = []
    groups.value = [{ id: 1, slot: slotName }]
    activeGroup.value = 1
    app.setStatus(`裁剪模式：在「${slotName}」上左键拖出要裁的区域，可以拖很多块`)
  }

  function stop() {
    reset()
    app.setStatus('已退出裁剪模式')
  }

  /** 拖完一块：按当前组号记下来（组号由「＋ 新组」推进）。 */
  function addRect(slot: string, rect: { x: number; y: number; w: number; h: number }) {
    if (!options.slots().find((item) => item.slot === slot)?.path) return
    boxes.value.push({ id: ++seed, srcSlot: slot, group: activeGroup.value, ...rect })
    app.setStatus(
      `第 ${boxes.value.length} 块 → 组 ${activeGroup.value}（${groupSlotOf(groups.value, activeGroup.value)}）· ` +
        `${Math.round(rect.w)}×${Math.round(rect.h)} · 同一槽位的多块会上下拼成一张`
    )
  }

  function newGroup() {
    const id = nextGroupId(groups.value)
    const slot = alternateSlot(groupSlotOf(groups.value, activeGroup.value))
    groups.value.push({ id, slot })
    activeGroup.value = id
    app.setStatus(`新组 ${id} → ${slot}（之后画的框归这一组）`)
  }

  function focusGroup(id: number) {
    activeGroup.value = id
    app.setStatus(`之后画的框归组 ${id}（${groupSlotOf(groups.value, id)}）`)
  }

  function setGroupSlot(id: number, slot: string) {
    const group = groups.value.find((item) => item.id === id)
    if (!group) return
    group.slot = slot
    app.setStatus(`组 ${id} → ${slot}`)
  }

  /** 点框上的组号徽章：在几组之间循环（区域归错组时不用重画）。 */
  function cycleBox(index: number) {
    const box = boxes.value[index]
    if (!box || groups.value.length < 2) return
    const ids = groups.value.map((group) => group.id)
    const next = ids[(ids.indexOf(box.group) + 1) % ids.length]
    box.group = next
    app.setStatus(`第 ${index + 1} 块 → 组 ${next}（${groupSlotOf(groups.value, next)}）`)
  }

  function undoBox() {
    const removed = boxes.value.pop()
    app.setStatus(removed ? `已撤回最后一块（${removed.srcSlot}）` : '还没有框过区域')
  }

  function clearBoxes() {
    boxes.value = []
    app.setStatus('已清空裁剪框')
  }

  /** 把框出来的区域合并成图，挂到各自的槽位（旧版 apply_crops）。 */
  async function apply() {
    if (boxes.value.length === 0) {
      app.setStatus('还没有框任何区域：在图上拖一下', 'error')
      return
    }
    busy.value = true
    try {
      const done: string[] = []
      for (const { slot, boxes: list } of mergeBySlot(boxes.value, groups.value)) {
        const rects = list.map((box) => {
          const source = options.slots().find((item) => item.slot === box.srcSlot)
          return {
            source: source?.path ?? '',
            rotation: source?.rotation ?? 0,
            x: box.x,
            y: box.y,
            w: box.w,
            h: box.h
          }
        })
        const name = await cropRectsToSlot(options.code(), slot, rects)
        done.push(`${slot} ← ${name}（${list.length} 块）`)
      }
      toastOk(`裁剪完成：${done.join(' · ')}`)
      reset()
      await options.reload()
      options.changed()
    } catch (err) {
      toastError(err, '裁剪挂图失败')
    } finally {
      busy.value = false
    }
  }

  return {
    on,
    boxes,
    groups,
    activeGroup,
    busy,
    start,
    stop,
    reset,
    addRect,
    newGroup,
    focusGroup,
    setGroupSlot,
    cycleBox,
    undoBox,
    clearBoxes,
    apply
  }
}
