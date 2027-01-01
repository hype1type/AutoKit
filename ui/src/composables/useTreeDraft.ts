/**
 * 走向树的草稿 + 撤销重做。
 *
 * 和 `useWireTable` 一样：**会失败、会回滚的那一段**（拖节点、删节点、改长度）全在这里
 * 收场，视图只发意图、只显示结果（AGENTS §1.2 第 2 条）。
 *
 * 存在的理由很实际：拖一下就得存一次的话，改一棵十来个节点的树要存十几次，
 * 中间任何一次「多个起点」都会把人挡在门外。所以编辑是连续的，**保存只有一次**，
 * 撤销撤销的是「我刚拖错了一下」，不是「我昨天存错了版本」。
 *
 * 快照用 JSON 字符串存：节点和边都是扁平结构，JSON 深拷贝最省事，也不会出现
 * 「撤销回去发现对象还是同一个引用」那种鬼问题。
 */

import { computed, ref } from 'vue'

import type {
  AttachmentRow,
  ConnectorRow,
  FixedPointRow,
  ProtectionRow,
  TreeDoc,
  TreeNodeRow,
  TreeSegmentRow
} from '../api/harness'
import {
  addChild,
  attachIssue,
  detach,
  localTreeIssueItems,
  removeNode,
  reparent,
  setNode,
  setSegmentDir,
  setSegmentLength,
  splitSegment,
  type TreeData
} from '../ui/harnessTree'

/** 撤销栈上限（和导线表一致）。 */
const MAX_STEPS = 100

/** 选中的是节点还是分支段 —— 右侧属性面板据此换内容。 */
export type TreePick = { kind: 'node' | 'edge'; id: string } | null

/**
 * `connectors` 只是给问题清单用的：报「接插件 CN2 被两个节点占用」时得说人话（编号），
 * 而不是内部 id `c-0002`。传的是 getter，接插件表刷完以后不用重建草稿。
 */
export function useTreeDraft(connectors: () => ConnectorRow[] = () => []) {
  const nodes = ref<TreeNodeRow[]>([])
  const segments = ref<TreeSegmentRow[]>([])
  /** 阶段 3：固定点 / 包覆 / 附件，随走向一起保存。 */
  const fixedPoints = ref<FixedPointRow[]>([])
  const protections = ref<ProtectionRow[]>([])
  const attachments = ref<AttachmentRow[]>([])
  /** 后端上一次保存时算的问题清单（改完就旧了，界面上要说明这一点）。 */
  const problems = ref<string[]>([])
  const picked = ref<TreePick>(null)
  const undoStack = ref<string[]>([])
  const redoStack = ref<string[]>([])
  /** 每次改动 +1：视图用它判断「是否要重算布局」这类事，不用 diff 数据。 */
  const revision = ref(0)

  let baseline = ''

  function snapshot(): string {
    return JSON.stringify({
      nodes: nodes.value,
      segments: segments.value,
      fixedPoints: fixedPoints.value,
      protections: protections.value,
      attachments: attachments.value
    })
  }

  const dirty = computed(() => snapshot() !== baseline)
  const canUndo = computed(() => undoStack.value.length > 0)
  const canRedo = computed(() => redoStack.value.length > 0)
  const issueItems = computed(() =>
    localTreeIssueItems({ nodes: nodes.value, segments: segments.value }, connectors())
  )
  const issues = computed(() => issueItems.value.map((item) => item.text))

  function data(): TreeData {
    return { nodes: nodes.value, segments: segments.value }
  }

  function apply(next: TreeData): void {
    undoStack.value.push(snapshot())
    if (undoStack.value.length > MAX_STEPS) undoStack.value.shift()
    redoStack.value = []
    nodes.value = next.nodes
    segments.value = next.segments
    revision.value += 1
  }

  /** 读进来（或存完回填）：重置基准、撤销栈与选中项。 */
  function load(doc: TreeDoc): void {
    nodes.value = doc.nodes
    segments.value = doc.segments
    fixedPoints.value = doc.fixedPoints ?? []
    protections.value = doc.protections ?? []
    attachments.value = doc.attachments ?? []
    problems.value = doc.problems
    picked.value = null
    baseline = snapshot()
    undoStack.value = []
    redoStack.value = []
    revision.value += 1
  }

  function clear(): void {
    load({ nodes: [], segments: [], problems: [] })
  }

  type DraftState = {
    nodes: TreeNodeRow[]
    segments: TreeSegmentRow[]
    fixedPoints?: FixedPointRow[]
    protections?: ProtectionRow[]
    attachments?: AttachmentRow[]
  }

  function restore(state: DraftState): void {
    nodes.value = state.nodes
    segments.value = state.segments
    fixedPoints.value = state.fixedPoints ?? []
    protections.value = state.protections ?? []
    attachments.value = state.attachments ?? []
    revision.value += 1
    picked.value = null
  }

  /** 改整份工艺 / 附件表（撤销栈里只存一份快照；保存时一起交给后端）。 */
  function setExtras(patch: {
    fixedPoints?: FixedPointRow[]
    protections?: ProtectionRow[]
    attachments?: AttachmentRow[]
  }): void {
    undoStack.value.push(snapshot())
    if (undoStack.value.length > MAX_STEPS) undoStack.value.shift()
    redoStack.value = []
    if (patch.fixedPoints) fixedPoints.value = patch.fixedPoints
    if (patch.protections) protections.value = patch.protections
    if (patch.attachments) attachments.value = patch.attachments
    revision.value += 1
  }

  function undo(): void {
    const previous = undoStack.value.pop()
    if (previous === undefined) return
    redoStack.value.push(snapshot())
    restore(JSON.parse(previous) as DraftState)
  }

  function redo(): void {
    const next = redoStack.value.pop()
    if (next === undefined) return
    undoStack.value.push(snapshot())
    restore(JSON.parse(next) as DraftState)
  }

  /** 挂到某个上级下面（拖拽落点 / 面板里选上级都走这里）。返回拒绝理由。 */
  function move(id: string, parentId: string): string | null {
    const issue = attachIssue(nodes.value, segments.value, id, parentId)
    if (issue) return issue
    apply(reparent(data(), id, parentId))
    return null
  }

  function unparent(id: string): void {
    apply(detach(data(), id))
    picked.value = { kind: 'node', id }
  }

  /** 加一个下级并选中它（刚加完就该能改名 / 选接插件）。`name` 用于节点模块一次建好名称。 */
  function add(kind: string, parentId: string | null, name = ''): string {
    const { data: next, id } = addChild(data(), parentId, kind, name)
    apply(next)
    picked.value = { kind: 'node', id }
    return id
  }

  function remove(id: string): void {
    if (!nodes.value.some((node) => node.id === id)) return
    apply(removeNode(data(), id))
    picked.value = null
  }

  /**
   * 在段中间插一个分支点（图上双击主干走这条路）。返回拒绝理由；成功就把新节点选中，
   * 好让人接着改名 / 挂接插件。
   */
  function split(segmentId: string, atMm: number, name = ''): string | null {
    const result = splitSegment(data(), segmentId, atMm, name)
    if (typeof result === 'string') return result
    apply(result.data)
    picked.value = { kind: 'node', id: result.id }
    return null
  }

  function patchNode(
    id: string,
    patch: Partial<Pick<TreeNodeRow, 'kind' | 'connector' | 'name' | 'remark' | 'coord'>>
  ): void {
    apply(setNode(data(), id, patch))
  }

  function patchSegment(id: string, lengthMm: number | null, lengthSrc: string, dir?: string): void {
    const withLength = setSegmentLength(data(), id, lengthMm, lengthSrc)
    apply(dir === undefined ? withLength : setSegmentDir(withLength, id, dir))
  }

  function pick(next: TreePick): void {
    picked.value = next
  }

  return {
    nodes,
    segments,
    fixedPoints,
    protections,
    attachments,
    problems,
    picked,
    dirty,
    canUndo,
    canRedo,
    issueItems,
    issues,
    revision,
    load,
    clear,
    undo,
    redo,
    move,
    unparent,
    add,
    remove,
    split,
    patchNode,
    patchSegment,
    setExtras,
    pick
  }
}

export type TreeDraft = ReturnType<typeof useTreeDraft>
