/**
 * 导线表的草稿 + 撤销重做。
 *
 * 为什么单独成 composable：**会失败 / 会回滚的那一段**（加一行、删一行、改一格）
 * 失败时怎么收场全在它自己的 `catch` 里，不散进视图（AGENTS §1.2 第 2 条）。
 *
 * 撤销栈是**内存里的**，关掉窗口就没了。跨会话的「改坏了想回去」靠后端的
 * 历史快照（`wires/.history/`，留最近 10 份）—— 那是另一件事，别混：
 * 这里撤销的是「我刚打错了一个字」，那边恢复的是「我昨天存错了版本」。
 *
 * 快照用 JSON 字符串存：一行导线是十几个字段的扁平结构，JSON 深拷贝最省事，
 * 也不会出现「撤销回去发现对象还是同一个引用」那种鬼问题。
 */

import { computed, ref } from 'vue'

import type { WireHistoryRow, WireRow, WireStatsRow } from '../api/harness'
import { emptyWire } from '../ui/harnessWire'

/** 撤销栈上限。再多也没人按得回来，只是白占内存。 */
const MAX_STEPS = 100

export function useWireTable() {
  const rows = ref<WireRow[]>([])
  /** 与最近一次「读过 / 存过」的内容不同 = 有未保存改动。 */
  const dirty = ref(false)
  const undoStack = ref<string[]>([])
  const redoStack = ref<string[]>([])
  /** 后端算的统计与历史清单（存过之后才准）。 */
  const stats = ref<WireStatsRow | null>(null)
  const history = ref<WireHistoryRow[]>([])

  /** 存盘那一刻的内容 —— 判断 dirty 的基准。 */
  let baseline = ''

  const canUndo = computed(() => undoStack.value.length > 0)
  const canRedo = computed(() => redoStack.value.length > 0)
  const undoDepth = computed(() => undoStack.value.length)

  function snapshot(): string {
    return JSON.stringify(rows.value)
  }

  function parse(text: string): WireRow[] {
    return JSON.parse(text) as WireRow[]
  }

  function markDirty(): void {
    dirty.value = snapshot() !== baseline
  }

  /** 读进来（或存完回填）：重置基准与撤销栈。 */
  function load(wires: WireRow[], nextStats: WireStatsRow | null, nextHistory: WireHistoryRow[]): void {
    rows.value = wires.map((wire) => ({ ...wire, segments: [...(wire.segments ?? [])] }))
    stats.value = nextStats
    history.value = nextHistory
    baseline = snapshot()
    dirty.value = false
    undoStack.value = []
    redoStack.value = []
  }

  /**
   * 在改动**之前**记一步。
   *
   * 调用时机是「开始编辑这一格」（输入框 focus），不是每次按键 —— 否则撤销
   * 会一个字一个字往回退，比不撤销还烦。
   */
  function checkpoint(): void {
    const current = snapshot()
    // 焦点在格子之间跳来跳去会连着触发，内容没变就不该多占一步 ——
    // 否则按撤销要按好几次才看得见变化。
    if (undoStack.value[undoStack.value.length - 1] === current) return
    undoStack.value.push(current)
    if (undoStack.value.length > MAX_STEPS) undoStack.value.shift()
    redoStack.value = []
  }

  /** 撤销。返回 false = 没得撤（界面据此不弹提示）。 */
  function undo(): boolean {
    const previous = undoStack.value.pop()
    if (previous === undefined) return false
    redoStack.value.push(snapshot())
    rows.value = parse(previous)
    markDirty()
    return true
  }

  function redo(): boolean {
    const next = redoStack.value.pop()
    if (next === undefined) return false
    undoStack.value.push(snapshot())
    rows.value = parse(next)
    markDirty()
    return true
  }

  /** 加一行空的（线号与 id 由后端在保存时分配）。 */
  function add(): void {
    checkpoint()
    rows.value.push(emptyWire())
    markDirty()
  }

  function remove(index: number): void {
    if (index < 0 || index >= rows.value.length) return
    checkpoint()
    rows.value.splice(index, 1)
    markDirty()
  }

  /** 改了一格之后由组件调用（组件就地改的是同一份数组）。 */
  function touch(): void {
    markDirty()
  }

  /** 存完：用后端那份替换（它补了 id 与线号，也可能重排过）。 */
  function commit(wires: WireRow[], nextStats: WireStatsRow, nextHistory: WireHistoryRow[]): void {
    load(wires, nextStats, nextHistory)
  }

  return {
    rows,
    dirty,
    stats,
    history,
    canUndo,
    canRedo,
    undoDepth,
    load,
    checkpoint,
    undo,
    redo,
    add,
    remove,
    touch,
    commit
  }
}
