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

import type { SpliceRow, WireHistoryRow, WireRow, WireStatsRow } from '../api/harness'
import { emptyWire, nextSpliceName } from '../ui/harnessWire'

/** 撤销栈上限。再多也没人按得回来，只是白占内存。 */
const MAX_STEPS = 100

export function useWireTable() {
  const rows = ref<WireRow[]>([])
  /**
   * 并接点草稿。和导线一起存（分开存会出现「并接点存了、导线没存」——
   * 反过来那半，导线指向的节点根本不存在）。
   */
  const splices = ref<SpliceRow[]>([])
  /** 与最近一次「读过 / 存过」的内容不同 = 有未保存改动。 */
  const dirty = ref(false)
  const undoStack = ref<string[]>([])
  const redoStack = ref<string[]>([])
  /** 后端算的统计与历史清单（存过之后才准）。 */
  const stats = ref<WireStatsRow | null>(null)
  const history = ref<WireHistoryRow[]>([])

  /** 存盘那一刻的内容 —— 判断 dirty 的基准。导线与并接点**分开记**：
   * 并接点页单独保存之后，只有并接点那一半算落地了，导线草稿的改动还得继续算脏。 */
  let baselineRows = ''
  let baselineSplices = ''

  const canUndo = computed(() => undoStack.value.length > 0)
  const canRedo = computed(() => redoStack.value.length > 0)
  const undoDepth = computed(() => undoStack.value.length)

  /** 撤销单位是**整张表**：导线与并接点一起（并接点改名也要能撤回来）。 */
  function snapshot(): string {
    return JSON.stringify({ rows: rows.value, splices: splices.value })
  }

  function parse(text: string): { rows: WireRow[]; splices: SpliceRow[] } {
    return JSON.parse(text) as { rows: WireRow[]; splices: SpliceRow[] }
  }

  function markDirty(): void {
    dirty.value =
      JSON.stringify(rows.value) !== baselineRows ||
      JSON.stringify(splices.value) !== baselineSplices
  }

  /** 读进来（或存完回填）：重置基准与撤销栈。 */
  function load(
    wires: WireRow[],
    nextSplices: SpliceRow[],
    nextStats: WireStatsRow | null,
    nextHistory: WireHistoryRow[]
  ): void {
    rows.value = wires.map((wire) => ({ ...wire, segments: [...(wire.segments ?? [])] }))
    splices.value = nextSplices.map((row) => ({ ...row }))
    stats.value = nextStats
    history.value = nextHistory
    baselineRows = JSON.stringify(rows.value)
    baselineSplices = JSON.stringify(splices.value)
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
    const state = parse(previous)
    rows.value = state.rows
    splices.value = state.splices
    markDirty()
    return true
  }

  function redo(): boolean {
    const next = redoStack.value.pop()
    if (next === undefined) return false
    undoStack.value.push(snapshot())
    const state = parse(next)
    rows.value = state.rows
    splices.value = state.splices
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

  /** 新建一个并接点（名称先给个 `J1`，建完让人改）。 */
  function addSplice(): void {
    checkpoint()
    splices.value.push({ id: '', name: nextSpliceName(splices.value) })
    markDirty()
  }

  function removeSplice(index: number): void {
    if (index < 0 || index >= splices.value.length) return
    checkpoint()
    splices.value.splice(index, 1)
    markDirty()
  }

  /** 改了一格之后由组件调用（组件就地改的是同一份数组）。 */
  function touch(): void {
    markDirty()
  }

  /** 存完：用后端那份替换（它补了 id 与线号，也可能重排过）。 */
  function commit(
    wires: WireRow[],
    nextSplices: SpliceRow[],
    nextStats: WireStatsRow,
    nextHistory: WireHistoryRow[]
  ): void {
    load(wires, nextSplices, nextStats, nextHistory)
  }

  /**
   * 只有并接点落地了（导线页还有没存的改动）。
   *
   * 换掉并接点、把并接点那一半的基准挪到新的，**导线草稿原样留着**——
   * 否则在并接点页点一下保存，导线页刚改的东西会凭空消失。
   */
  function adoptSplices(
    nextSplices: SpliceRow[],
    nextStats: WireStatsRow | null,
    nextHistory: WireHistoryRow[]
  ): void {
    splices.value = nextSplices.map((row) => ({ ...row }))
    baselineSplices = JSON.stringify(splices.value)
    if (nextStats) stats.value = nextStats
    history.value = nextHistory
    markDirty()
  }

  return {
    rows,
    splices,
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
    addSplice,
    removeSplice,
    touch,
    commit,
    adoptSplices
  }
}
