<script setup lang="ts">
/**
 * 走向画布（结构抽屉里那一块）。
 *
 * 这一版的画法换了：**不再把整棵树缩进一屏**，改成「主线式 + 可缩放视口」。
 *
 * 为什么换：`preserveAspectRatio` 那套会让 16 个节点永远缩到能塞进 560px 抽屉，
 * 每个点只剩二十来像素，名字根本读不出来，也不像一张线束走向。现在按
 * `layoutFlow` 摆（主干沿 x 按段长等比、吊线上下交替），视口自己平移缩放，
 * 默认**原大打开**：一进来读到的是前几段，后面靠二维小地图跳，而不是一团。
 *
 * 三条仍然成立：只画不存（坐标算出来的）、永远等于草稿里的数据、画不出来时不假装能画。
 * 拖拽语义也没变：**拖到一个节点上 = 挂到它下面**，不是「把盒子挪到那儿」。
 */
import { computed, onBeforeUnmount, onMounted, ref, watch } from 'vue'

import type {
  ConnectorRow,
  SpliceRow,
  TreeDoc,
  TreeNodeRow,
  TreeSegmentRow,
  WireRow
} from '../../api/harness'
import {
  attachIssue,
  branchChainOf,
  branchLabels,
  clipText,
  displayName,
  layoutFlow,
  segmentNumbers,
  type FlowEdge,
  type FlowLayoutOptions,
  type Point
} from '../../ui/harnessTree'
import {
  estimateTextWidth,
  layoutRouteLabels,
  routeEdgeBendY,
  routeFontMetrics,
  routeNodeLabelWidth,
  type RouteEdgePlacement
} from '../../ui/routeLabels'
import { readSplices } from '../../ui/harnessBoard/boardFlow'
import type { ContextMenuHeader, ContextMenuRow } from '../../ui/contextMenu'
import type { TreeProblem, TreeProblemTarget } from '../../ui/treeProblems'
import { usePinchZoom } from '../../composables/usePinchZoom'
import ContextMenu from '../common/ContextMenu.vue'
import TreeMinimap from './TreeMinimap.vue'
import { visibleWorldRect, viewIntersectsContent } from '../../ui/treeMinimap'
const props = defineProps<{
  nodes: TreeNodeRow[]
  segments: TreeSegmentRow[]
  /** 后端算的问题 + 本地看出来的问题：非空时头部挂一个胶囊，点开列；带 target 的可点定位。 */
  problems: TreeProblem[]
  /** 接插件：节点上要显示编号与型号。 */
  connectors: ConnectorRow[]
  /** 导线与并接点：并接点按锚点在走向图上只读叠加显示（不参与布局、不可编辑）。 */
  wires?: WireRow[]
  splices?: SpliceRow[]
  /** 正在铺初版（按钮转圈）。 */
  busy?: boolean
  /** 可编辑：能拖、能点选。只读时这些手势全部关掉。 */
  editable?: boolean
  /** 当前选中的节点 / 分支段 id。 */
  selectedId?: string
  /** 切换线束 / 重读时变化，用来把视口复位到合适位置。 */
  resetKey?: string
  /** 属性 / 工艺侧边抽屉是否展开：展开时选中项若被抽屉盖住，自动挪到剩余可见区。 */
  drawerOpen?: boolean
}>()

const emit = defineEmits<{
  seed: []
  /** 点选：节点 / 分支段 / 空白处（null）。 */
  pick: [payload: { kind: 'node' | 'edge'; id: string } | null]
  /** 把 `id` 挂到 `parentId` 下面（拖拽落点）。 */
  move: [payload: { id: string; parentId: string }]
  /** 画布右键 / 长按菜单里选的动作，真正改草稿仍由父组件做。 */
  command: [
    payload: {
      kind: 'props' | 'addChild' | 'remove' | 'removeEdge'
      target: 'node' | 'edge'
      id: string
    }
  ]
}>()

/**
 * 铺走向的按钮**一直留着**，只是文案分两种。
 *
 * 以前是「有节点就藏起来」（`nodes.length === 0`）—— 于是两种人都被卡住：
 * 一种是把节点全删了还没保存（本地空、盘上还有），按钮冒出来，一点就被后端拒；
 * 另一种是改乱了想推倒按接插件重排，根本找不到入口。
 * 现在重铺是一个明确动作：点了先问「现有 N 个节点 / M 段会被清掉」，确认才动手。
 */
const canSeed = computed(() => props.busy !== true)
const seedLabel = computed(() => (props.nodes.length === 0 ? '按接插件铺一版' : '重铺一版'))

const byId = computed(() => new Map(props.nodes.map((node) => [node.id, node])))
/** 名字与段号都是派生的：与画板同一份 `branchLabels` / `segmentNumbers`。 */
const labels = computed(() => branchLabels(props.nodes, props.segments))
const numbers = computed(() => segmentNumbers(props.nodes, props.segments))

/** 触屏端（安卓平板 / 粗指针）：字号、热区和手势阈值都要比桌面大一档。 */
function detectTouchMode(): boolean {
  if (typeof document === 'undefined') return false
  if (document.documentElement.classList.contains('is-android')) return true
  return typeof window !== 'undefined' && window.matchMedia?.('(pointer: coarse)').matches === true
}
const touchMode = ref(detectTouchMode())
const hitRadius = computed(() => (touchMode.value ? 22 : 13))
const metrics = computed(() => routeFontMetrics(touchMode.value))

/** 并接点按锚点只读叠加：锚点复用线束图同一套 `readSplices`，草稿改动时实时重算。 */
const routeSplices = computed(() => {
  const splices = props.splices ?? []
  if (splices.length === 0) return []
  const tree: TreeDoc = { nodes: props.nodes, segments: props.segments, problems: [] }
  const found = readSplices({
    connectors: [],
    pins: [],
    tree,
    wires: props.wires ?? [],
    splices
  })
  return [...found.values()].map((item) => ({ id: item.id, name: item.name, anchor: item.anchor }))
})

/** 把两行节点字与段标签宽度交给布局：撑开同侧档位和主轴间距，平板字号同步放大。 */
const layoutOptions = computed<FlowLayoutOptions>(() => ({
  scale: touchMode.value ? 1.2 : 1,
  nodeWidth: (id) => routeNodeLabelWidth(titleOf(id), subOf(id), metrics.value),
  edgeWidth: (segment) => estimateTextWidth(edgeTextFor(segment), metrics.value.edgeFont, true)
}))

const layout = computed(() => layoutFlow(props.nodes, props.segments, layoutOptions.value))
const points = computed(() => new Map(layout.value.nodes.map((node) => [node.id, node])))
const edgesById = computed(() => new Map(layout.value.edges.map((edge) => [edge.id, edge])))

/** 标签避让：线先画、字后画，段标签避开节点与彼此；并接点标记围绕锚点避让。 */
const labelLayout = computed(() =>
  layoutRouteLabels({
    layout: layout.value,
    nodeText: (id) => ({ title: titleOf(id), sub: subOf(id) }),
    edgeText: (edge) => edgeTextFor(edge),
    touch: touchMode.value,
    splices: routeSplices.value
  })
)

// ───────────────────────────── 视口 ─────────────────────────────

/** 画布那块矩形（不含头部与问题条）：viewBox 必须与它同尺寸，点击才 1:1。 */
const stage = ref<HTMLDivElement | null>(null)
const svg = ref<SVGSVGElement | null>(null)
/** 画布的实际像素尺寸（viewBox 就用它，1:1，不靠 preserveAspectRatio 缩放）。 */
const size = ref({ w: 720, h: 460 })
/** 缩放倍数与平移（屏幕像素，作用在内容的 `<g>` 上）。 */
const k = ref(1)
const tx = ref(22)
const ty = ref(12)
/** 用户动过视口之后就不自动「原大打开」了，免得一改数据把人的视角拽回去。 */
const touched = ref(false)

const MIN_K = 0.3
const MAX_K = 2.6

/** 不再给底部概览条留高度：小地图是浮层，画布整块可用。 */
const usable = computed(() => ({ w: size.value.w, h: Math.max(80, size.value.h) }))

let observer: ResizeObserver | null = null

function home(): void {
  k.value = 1
  tx.value = 22
  ty.value = Math.max(8, (usable.value.h - layout.value.height) / 2)
}

function fit(): void {
  touched.value = true
  const view = usable.value
  const w = layout.value.width || 1
  const h = layout.value.height || 1
  k.value = Math.max(MIN_K, Math.min((view.w - 20) / w, (view.h - 16) / h, 1.5))
  tx.value = (view.w - w * k.value) / 2
  ty.value = (view.h - h * k.value) / 2
}

/** 缩放到绝对值 next，并保持屏幕点 (px, py) 下的内容不动。 */
function zoomTo(next: number, px: number, py: number): void {
  touched.value = true
  const target = Math.min(MAX_K, Math.max(MIN_K, next))
  const cx = (px - tx.value) / k.value
  const cy = (py - ty.value) / k.value
  tx.value = px - cx * target
  ty.value = py - cy * target
  k.value = target
}

function zoomAt(factor: number, atX?: number, atY?: number): void {
  zoomTo(k.value * factor, atX ?? usable.value.w / 2, atY ?? usable.value.h / 2)
}

/** 屏幕 → 内容坐标（`tx` / `ty` 是屏幕像素，先减掉再除以倍数）。 */
function toContent(event: PointerEvent): Point {
  const rect = svg.value?.getBoundingClientRect()
  if (!rect) return { x: 0, y: 0 }
  return {
    x: (event.clientX - rect.left - tx.value) / k.value,
    y: (event.clientY - rect.top - ty.value) / k.value
  }
}

function onWheel(event: WheelEvent): void {
  event.preventDefault()
  const rect = svg.value?.getBoundingClientRect()
  if (!rect) return
  zoomAt(
    event.deltaY < 0 ? 1.14 : 1 / 1.14,
    event.clientX - rect.left,
    event.clientY - rect.top
  )
}

// ───────────────────────────── 悬停 / 压暗 ─────────────────────────────

const hoverId = ref('')

/** 聚焦的那个节点：选中的点优先，其次悬停（选中的是边时不算）。 */
const focusId = computed(() => {
  const selected = props.selectedId ?? ''
  if (selected !== '' && byId.value.has(selected)) return selected
  return hoverId.value
})

/** 只留「祖先 + 自己 + 后代」亮着，其余的压暗 —— 8 米的束一眼看不完，得给一串。 */
const dimmed = computed(() => {
  const focus = focusId.value ?? ''
  if (focus === '') return new Set<string>()
  const keep = branchChainOf(props.segments, focus)
  return new Set(props.nodes.filter((node) => !keep.has(node.id)).map((node) => node.id))
})

// ───────────────────────────── 名字与标签 ─────────────────────────────

/** 无名分支点：图上写的是 id，靠红圈提醒「它还没名字」。 */
function isUnnamed(id: string): boolean {
  const node = byId.value.get(id)
  if (node === undefined || node.kind !== '分支点') return false
  if (labels.value.get(id) !== undefined) return false
  return (node.name ?? '').trim() === ''
}

function kindClass(id: string): string {
  switch (byId.value.get(id)?.kind) {
    case '接插件':
      return 'plug'
    case '过孔':
      return 'grom'
    case '固定点':
      return 'fix'
    default:
      return 'junc'
  }
}

/** 第一行：接插件写编号、分支点写字母（无名点退回 id 末段），其余写名字。 */
function titleOf(id: string): string {
  const node = byId.value.get(id)
  if (!node) return id
  if (node.kind === '分支点') {
    const letter = labels.value.get(id) ?? ''
    if (letter !== '') return letter
    // `?? ''`：老数据可能没有 name 这一栏，节点不该因为少一栏就画不出来
    const name = (node.name ?? '').trim()
    return name === '' ? node.id.replace(/^n-/, '') || '?' : clipText(name, 14)
  }
  return clipText(displayName(node, props.connectors, labels.value), 16)
}

/** 第二行：接插件给型号（对图纸时手里拿的是型号），分支点给 id（认字母，但要能追数据）。 */
function subOf(id: string): string {
  const node = byId.value.get(id)
  if (!node) return ''
  if (node.kind === '接插件') {
    const found = props.connectors.find((item) => item.id === node.connector)
    return clipText(found?.model || found?.remark || '未选接插件', 16)
  }
  if (node.kind === '分支点') return node.id
  return clipText((node.name ?? '').trim() === '' ? node.id : node.name, 14)
}

/**
 * 边上那句话：`L3 1400`（段号 + 毫米数），没量长度写「未填」。
 *
 * 段号是**派生**的（`segmentNumbers`），不写进数据：改结构时跟着重排，
 * 存死一个号的话人一挪节点就要手工重排。
 */
function edgeTextFor(segment: { id: string; lengthMm?: number | null }): string {
  const no = numbers.value.get(segment.id) ?? ''
  const mm = segment.lengthMm
  const len = mm === null || mm === undefined ? '未填' : String(Math.round(mm))
  return no === '' ? len : `${no} ${len}`
}

function isVertical(edge: FlowEdge): boolean {
  const from = points.value.get(edge.from)
  const to = points.value.get(edge.to)
  if (!from || !to) return false
  return Math.abs(to.x - from.x) < 2
}

/**
 * 侧枝为了避开同侧另一支而横向让开时，横段落在哪条 y 上（`null` = 不是这种斜折）。
 *
 * 同一分支点分出两条、又都吊在同一边时，第 2 条在 `x` 上让开一格 —— 这时若照老规矩
 * 画成一条斜线，读起来像「这两个点斜着走」，还会从主干那一横上穿过去。改成
 * 竖 → 横 → 竖：分叉的位置在父节点下方一点点，和图纸的「从这一点分出去」一致。
 */
function legBendY(edge: FlowEdge): number | null {
  const from = points.value.get(edge.from)
  const to = points.value.get(edge.to)
  if (!from || !to) return null
  return routeEdgeBendY(from, to, edge.dir)
}

function edgePath(edge: FlowEdge): string {
  const from = points.value.get(edge.from)
  const to = points.value.get(edge.to)
  if (!from || !to) return ''
  /*
   * `右` 向支：先横再竖（像一段真的横着走出去再下落的束），不要拉成斜线 ——
   * 斜线在结构图里会被读成「这两点之间是斜着走的」，而线束不会斜着长。
   */
  if (edge.dir === '右' && Math.abs(to.x - from.x) > 2 && Math.abs(to.y - from.y) > 2) {
    const vx = to.x
    const step = to.y > from.y ? 1 : -1
    return `M ${from.x + 7} ${from.y} L ${vx} ${from.y} L ${vx} ${to.y - 8 * step}`
  }
  // 同侧多支错开：竖 → 横 → 竖
  const bend = legBendY(edge)
  if (bend !== null) {
    const step = to.y > from.y ? 1 : -1
    return `M ${from.x} ${from.y + 8 * step} L ${from.x} ${bend} L ${to.x} ${bend} L ${to.x} ${to.y - 8 * step}`
  }
  // 端点各自朝「远离自己」的方向让 8px：向上的吊线和向下的吊线不一样，
  // 一律写死 `+8` 会让线头从标记里穿出去
  if (isVertical(edge)) {
    const dir = to.y > from.y ? 1 : -1
    return `M ${from.x} ${from.y + 8 * dir} L ${to.x} ${to.y - 8 * dir}`
  }
  const dir = to.x > from.x ? 1 : -1
  return `M ${from.x + 7 * dir} ${from.y} L ${to.x - 7 * dir} ${to.y}`
}

/** 段标签位置来自避让结果；拿不到时退回边中点。 */
function edgeLabelAt(edge: FlowEdge): RouteEdgePlacement | null {
  return labelLayout.value.edges.get(edge.id) ?? null
}

/** 并接点标记的引线长度：贴着锚点时不画，挪出去才拉一小段，避免看着像另一个节点。 */
function spliceLead(item: { anchorX: number; anchorY: number; x: number; y: number }): boolean {
  return Math.hypot(item.x - item.anchorX, item.y - item.anchorY) > 16
}

// ───────────────────────────── 拖拽 / 平移 ─────────────────────────────

const drag = ref<{ id: string; x: number; y: number; moved: boolean; over: string | null } | null>(
  null
)
const panning = ref(false)
let panStart: { x: number; y: number; tx: number; ty: number; moved: boolean } | null = null

/** 指针落在哪个节点上（标记只有几像素，给 16px 的宽容；触屏放宽）。 */
function hitTest(point: Point, ignore: string): string | null {
  let best: string | null = null
  let bestDist = touchMode.value ? 30 : 16
  for (const node of layout.value.nodes) {
    if (node.id === ignore) continue
    const dist = Math.hypot(point.x - node.x, point.y - node.y)
    if (dist < bestDist) {
      bestDist = dist
      best = node.id
    }
  }
  return best
}

function onNodeDown(event: PointerEvent, id: string): void {
  if (!props.editable || event.button !== 0) return
  const point = toContent(event)
  drag.value = { id, x: point.x, y: point.y, moved: false, over: null }
  svg.value?.setPointerCapture(event.pointerId)
  startLongPress(event, 'node', id)
}

/** 分支段：按下先记着，抬手没长按才选中；触摸按住弹菜单时不抢开属性抽屉。 */
function onEdgeDown(event: PointerEvent, id: string): void {
  if (!props.editable || event.button !== 0) return
  edgePress = {
    id,
    x: event.clientX,
    y: event.clientY,
    pointerId: event.pointerId
  }
  svg.value?.setPointerCapture(event.pointerId)
  startLongPress(event, 'edge', id)
}

/** 空白处按下 = 准备平移（只有落在背景上才算，压到节点 / 边上不能拿走）。 */
function onCanvasDown(event: PointerEvent): void {
  if (event.button !== 0) return
  const target = event.target as Element | null
  if (target?.classList.contains('backdrop') !== true) return
  panStart = { x: event.clientX, y: event.clientY, tx: tx.value, ty: ty.value, moved: false }
  panning.value = true
  svg.value?.setPointerCapture(event.pointerId)
}

// 平板触摸：没有滚轮，双指捏合缩放 / 平移；捏合开始时取消单指的拖节点 / 平移。
function setViewport(nextZoom: number, nextPan: { x: number; y: number }): void {
  touched.value = true
  k.value = nextZoom
  tx.value = nextPan.x
  ty.value = nextPan.y
}

usePinchZoom({
  target: () => svg.value,
  getZoom: () => k.value,
  getPan: () => ({ x: tx.value, y: ty.value }),
  minZoom: MIN_K,
  maxZoom: MAX_K,
  zoomAtPoint: zoomTo,
  setViewport,
  previewEl: () => svg.value?.querySelector('.tree-viewport') ?? null,
  panBy: (dx, dy) => {
    touched.value = true
    tx.value += dx
    ty.value += dy
  },
  onPinchStart: () => {
    cancelLongPress()
    drag.value = null
    edgePress = null
    panStart = null
    panning.value = false
  }
})

function onPointerMove(event: PointerEvent): void {
  maybeCancelLongPress(event)
  const current = drag.value
  if (current) {
    const point = toContent(event)
    const dragThreshold = touchMode.value ? 6 : 4
    if (!current.moved && Math.hypot(point.x - current.x, point.y - current.y) < dragThreshold) return
    current.moved = true
    current.x = point.x
    current.y = point.y
    current.over = hitTest(point, current.id)
    return
  }
  if (panStart === null) return
  const dx = event.clientX - panStart.x
  const dy = event.clientY - panStart.y
  if (!panStart.moved && Math.hypot(dx, dy) < 3) return
  panStart.moved = true
  touched.value = true
  tx.value = panStart.tx + dx
  ty.value = panStart.ty + dy
}

function onPointerCancel(): void {
  cancelLongPress()
  drag.value = null
  edgePress = null
  panStart = null
  panning.value = false
}

function onPointerUp(event: PointerEvent): void {
  cancelLongPress()
  if (edgePress && edgePress.pointerId === event.pointerId) {
    const pressed = edgePress
    edgePress = null
    svg.value?.releasePointerCapture(event.pointerId)
    emit('pick', { kind: 'edge', id: pressed.id })
    return
  }
  const current = drag.value
  if (current) {
    drag.value = null
    svg.value?.releasePointerCapture(event.pointerId)
    if (!current.moved) {
      emit('pick', { kind: 'node', id: current.id })
      return
    }
    if (current.over) emit('move', { id: current.id, parentId: current.over })
    return
  }
  if (panStart !== null) {
    const wasPan = panStart.moved
    panStart = null
    panning.value = false
    svg.value?.releasePointerCapture(event.pointerId)
    // 没拖动就点了一下空白 = 取消选中
    if (!wasPan) emit('pick', null)
  }
}

/** 拖到没有节点的地方 = 什么也不做（松开在原地，数据一点没变）。 */
const dragFrom = computed(() => (drag.value ? points.value.get(drag.value.id) ?? null : null))

/** 拖到某节点上会不会被拒（自己 / 已是下级 / 成环）。先算出来，拖的时候就能标红。 */
const dragIssue = computed(() => {
  const current = drag.value
  if (!current || !current.moved || !current.over) return ''
  return attachIssue(props.nodes, props.segments, current.id, current.over) ?? ''
})

const dragHint = computed(() => {
  const current = drag.value
  if (!current || !current.moved) return ''
  if (!current.over) return '拖到另一个节点上即可改上级'
  if (dragIssue.value) return dragIssue.value
  return `松手挂到「${titleOf(current.over)}」下面`
})

// ───────────────────────────── 右键 / 长按菜单 ─────────────────────────────

type CanvasMenuTarget = 'node' | 'edge'
const menu = ref<{ x: number; y: number; target: CanvasMenuTarget; id: string } | null>(null)

const menuHeader = computed<ContextMenuHeader | null>(() => {
  const current = menu.value
  if (!current) return null
  if (current.target === 'node') {
    return { title: titleOf(current.id), badge: byId.value.get(current.id)?.kind ?? '' }
  }
  const edge = layout.value.edges.find((item) => item.id === current.id)
  return { title: edge ? `分支段 ${edgeTextFor(edge)}` : '分支段', badge: numbers.value.get(current.id) ?? '' }
})

const menuItems = computed<ContextMenuRow[]>(() => {
  const current = menu.value
  if (!current) return []
  if (current.target === 'node') {
    const node = byId.value.get(current.id)
    if (!node) return []
    const isConnector = node.kind === '接插件'
    const rows: ContextMenuRow[] = [
      { kind: 'props', label: '编辑属性' },
      { kind: 'addChild', label: '加下级' },
      { separator: true }
    ]
    if (isConnector) {
      rows.push({ hintText: '接插件节点由线束清单维护，这里只能调走向' })
    } else {
      rows.push({ kind: 'remove', label: '删除节点', danger: true })
    }
    return rows
  }
  return [
    { kind: 'props', label: '编辑分支段' },
    { separator: true },
    { kind: 'removeEdge', label: '删除分支段', danger: true }
  ]
})

function openCanvasMenu(x: number, y: number, target: CanvasMenuTarget, id: string): void {
  menu.value = { x, y, target, id }
}

function onMenuPick(kind: string): void {
  const current = menu.value
  menu.value = null
  if (!current) return
  if (kind !== 'props' && kind !== 'addChild' && kind !== 'remove' && kind !== 'removeEdge') return
  emit('command', { kind, target: current.target, id: current.id })
}

function onCanvasContext(event: MouseEvent): void {
  event.preventDefault()
  if (!props.editable) return
  const el = event.target as Element | null
  const nodeEl = el?.closest?.('[data-node-id]') ?? null
  if (nodeEl) {
    const id = nodeEl.getAttribute('data-node-id') ?? ''
    if (id) openCanvasMenu(event.clientX, event.clientY, 'node', id)
    return
  }
  const edgeEl = el?.closest?.('[data-edge-id]') ?? null
  if (edgeEl) {
    const id = edgeEl.getAttribute('data-edge-id') ?? ''
    if (id) openCanvasMenu(event.clientX, event.clientY, 'edge', id)
    return
  }
  menu.value = null
}

// 触摸长按：按住节点 / 分支段 550ms 弹同一套菜单；动一下就取消，不和拖拽抢。
let edgePress: { id: string; x: number; y: number; pointerId: number } | null = null
let longPress: {
  timer: number
  pointerId: number
  x: number
  y: number
  target: CanvasMenuTarget
  id: string
} | null = null

function cancelLongPress(): void {
  if (!longPress) return
  window.clearTimeout(longPress.timer)
  longPress = null
}

function startLongPress(event: PointerEvent, target: CanvasMenuTarget, id: string): void {
  cancelLongPress()
  if (!touchMode.value || (event.pointerType !== 'touch' && event.pointerType !== 'pen')) return
  const x = event.clientX
  const y = event.clientY
  longPress = {
    timer: window.setTimeout(() => {
      longPress = null
      if (target === 'node') {
        drag.value = null
        panning.value = false
      } else if (target === 'edge') {
        edgePress = null
      }
      openCanvasMenu(x, y, target, id)
    }, 550),
    pointerId: event.pointerId,
    x,
    y,
    target,
    id
  }
}

function maybeCancelLongPress(event: PointerEvent): void {
  if (!longPress) return
  if (Math.hypot(event.clientX - longPress.x, event.clientY - longPress.y) > 8) {
    cancelLongPress()
  }
}

// ───────────────────────────── 小地图 ─────────────────────────────

/** 主画布当前可见的内容区域：横向 + 纵向都算，小地图据此画视口框。 */
const viewport = computed(() =>
  visibleWorldRect(tx.value, ty.value, k.value, usable.value.w, usable.value.h)
)

/** 小地图拖视口：直接改平移，内容不动、只挪视角。 */
function onMiniPan(next: { tx: number; ty: number }): void {
  touched.value = true
  tx.value = next.tx
  ty.value = next.ty
}

const hintText = computed(() => {
  if (!props.editable) return '只读'
  return touchMode.value
    ? '拖节点＝改上级；拖空白平移，双指缩放'
    : '拖节点＝改上级；滚轮缩放，拖空白平移'
})

// ───────────────────────────── 问题胶囊 ─────────────────────────────

const issueOpen = ref(false)

/** 侧边抽屉展开时右侧被盖住的宽度：只有宽画布才让位，窄屏/安卓覆盖抽屉不留一条缝。 */
function drawerReserve(open: boolean): number {
  if (!open) return 0
  const w = usable.value.w
  if (w < 600) return 0
  return Math.min(364, Math.round(w * 0.36))
}

function pointOfTarget(target: TreeProblemTarget | undefined): Point | null {
  if (!target) return null
  if (target.kind === 'node') {
    const p = points.value.get(target.id)
    return p ? { x: p.x, y: p.y } : null
  }
  const edge = edgesById.value.get(target.id)
  if (!edge) return null
  const a = points.value.get(edge.from)
  const b = points.value.get(edge.to)
  if (!a || !b) return a ?? b ?? null
  return { x: (a.x + b.x) / 2, y: (a.y + b.y) / 2 }
}

/** 把某个内容坐标挪到剩余可见区的中心（右边留出抽屉宽度）。 */
function centerOnPoint(p: Point, reserve: number): void {
  touched.value = true
  const cx = Math.max(48, (usable.value.w - reserve) / 2)
  const cy = Math.max(40, usable.value.h / 2)
  tx.value = cx - p.x * k.value
  ty.value = cy - p.y * k.value
}

/** 点问题列表里的一条：选中并把画布挪到出问题的地方。 */
function focusProblem(problem: TreeProblem): void {
  const target = problem.target
  if (!target) return
  const p = pointOfTarget(target)
  issueOpen.value = false
  if (!p) return
  emit('pick', { kind: target.kind, id: target.id })
  centerOnPoint(p, drawerReserve(props.drawerOpen === true))
}

/** 抽屉展开 / 选中项变化：选中目标若压在抽屉下面（或跑出可视区），自动挪回可见区。 */
watch(
  () => [props.selectedId, props.drawerOpen, layout.value] as const,
  () => {
    if (!props.drawerOpen || !props.selectedId || drag.value || panning.value) return
    const id = props.selectedId
    const target: TreeProblemTarget = byId.value.has(id)
      ? { kind: 'node', id }
      : { kind: 'edge', id }
    const p = pointOfTarget(target)
    if (!p) return
    const reserve = drawerReserve(true)
    if (reserve <= 0) return
    const sx = p.x * k.value + tx.value
    const sy = p.y * k.value + ty.value
    const right = usable.value.w - reserve - 18
    if (sx > right || sx < 18 || sy < 18 || sy > usable.value.h - 18) {
      centerOnPoint(p, reserve)
    }
  },
  { flush: 'post' }
)

// ───────────────────────────── 生命周期 ─────────────────────────────

onMounted(() => {
  const el = stage.value
  if (el === null) return
  const measure = (): void => {
    const rect = el.getBoundingClientRect()
    size.value = { w: Math.max(120, rect.width), h: Math.max(120, rect.height) }
  }
  observer = new ResizeObserver(() => {
    measure()
    if (!touched.value) home()
  })
  observer.observe(el)
  measure()
  home()
})
onBeforeUnmount(() => {
  observer?.disconnect()
  cancelLongPress()
  edgePress = null
})

watch(
  stage,
  (el) => {
    if (el === null) return
    const rect = el.getBoundingClientRect()
    size.value = { w: Math.max(120, rect.width), h: Math.max(120, rect.height) }
    if (!touched.value) home()
  }
)

watch(
  () => [layout.value.nodes.length, layout.value.width, layout.value.height],
  () => {
    if (!touched.value) {
      home()
      return
    }
    // 切了线束 / 重铺后内容整个换了：旧视口压在新树上完全看不见，就回默认视角
    if (!viewIntersectsContent(viewport.value, layout.value.width, layout.value.height)) {
      touched.value = false
      home()
    }
  }
)

/** 显式切换线束 / 重读：无论之前有没有动过视口，都回到新线束的默认视角。 */
watch(
  () => props.resetKey,
  () => {
    touched.value = false
    home()
  },
  { flush: 'post' }
)
</script>

<template>
  <div class="panel" :class="{ panning, touch: touchMode }">
    <div class="head">
      <span class="note" :class="{ bad: Boolean(dragIssue) }">{{ dragHint || hintText }}</span>
      <span class="fill" />
      <button
        v-if="problems.length"
        type="button"
        class="pill warn"
        :title="problems.map((item) => item.text).join('\n')"
        :aria-expanded="issueOpen"
        @click="issueOpen = !issueOpen"
      >
        <span class="dot" />{{ problems.length }} 处待核
      </button>
      <button v-else type="button" class="pill"><span class="dot ok" />没有问题</button>
      <el-button
        v-if="canSeed"
        size="small"
        :class="{ subtle: nodes.length > 0 }"
        :loading="busy"
        :title="nodes.length === 0 ? '把接插件按顺序串成一条链，再在上面改' : '清掉现有的分支点与段长，只按接插件重排一条链（接插件节点 id 不变）'"
        @click="emit('seed')"
      >
        {{ seedLabel }}
      </el-button>
    </div>

    <div v-if="issueOpen && problems.length" class="plist">
      <ul>
        <li v-for="(problem, index) in problems" :key="`${problem.text}-${index}`">
          <button
            v-if="problem.target"
            type="button"
            class="plink"
            title="点击定位到画布"
            @click="focusProblem(problem)"
          >
            {{ problem.text }}
            <span class="ploc">定位</span>
          </button>
          <span v-else class="ptext">{{ problem.text }}</span>
        </li>
      </ul>
    </div>

    <div v-if="!layout.nodes.length" class="empty">
      <p>还没有走向。</p>
      <p class="hint">
        走向是「节点 + 分支段」：接插件是一个节点，拐弯 / 过孔 / 固定点各是一个节点，
        中间用分支段连起来。点「按接插件铺一版」可以先得到一条链，再在上面改。
      </p>
    </div>

    <template v-else>
      <div ref="stage" class="stage">
      <svg
        ref="svg"
        class="canvas"
        :class="{ dragging: !!drag }"
        :viewBox="`0 0 ${size.w} ${size.h}`"
        role="img"
        aria-label="线束走向树"
        @pointerdown="onCanvasDown"
        @pointermove="onPointerMove"
        @pointerup="onPointerUp"
        @pointercancel="onPointerCancel"
        @contextmenu.prevent="onCanvasContext"
        @wheel.prevent="onWheel"
      >
        <rect class="backdrop" x="0" y="0" :width="size.w" :height="size.h" />

        <g class="tree-viewport" :transform="`translate(${tx.toFixed(2)} ${ty.toFixed(2)}) scale(${k.toFixed(3)})`">
          <!-- 分支段线：先画所有线，后面的标签 / 节点永远压在线上，线不会盖字 -->
          <g class="seg-lines">
            <g
              v-for="edge in layout.edges"
              :key="`line-${edge.id}`"
              class="seg"
              :data-edge-id="edge.id"
              :class="{
                on: selectedId === edge.id,
                dim: dimmed.has(edge.from) || dimmed.has(edge.to)
              }"
            >
              <path class="line" :class="edge.trunk ? 'trunk' : 'leg'" :d="edgePath(edge)" />
              <path
                v-if="editable"
                class="edge-hit"
                :d="edgePath(edge)"
                @pointerdown.stop="onEdgeDown($event, edge.id)"
              />
            </g>
          </g>

          <!-- 拖着的时候：从原位到指针拉一条虚线，说明「要挂到那儿去」 -->
          <line
            v-if="drag && drag.moved && dragFrom"
            class="ghost"
            :x1="dragFrom.x"
            :y1="dragFrom.y"
            :x2="drag.x"
            :y2="drag.y"
          />
          <circle
            v-if="drag && drag.moved && drag.over"
            class="ghost-ring"
            :class="{ bad: Boolean(dragIssue) }"
            :cx="points.get(drag.over as string)?.x ?? 0"
            :cy="points.get(drag.over as string)?.y ?? 0"
            r="15"
          />

          <!-- 节点：标记 + 两行字 -->
          <g
            v-for="node in layout.nodes"
            :key="node.id"
            class="node"
            :data-node-id="node.id"
            :class="{
              on: selectedId === node.id,
              unnamed: isUnnamed(node.id),
              dimnode: dimmed.has(node.id),
              dragging: drag?.id === node.id && drag.moved,
              over: drag?.over === node.id,
              'over-bad': drag?.over === node.id && Boolean(dragIssue)
            }"
            :transform="`translate(${node.x} ${node.y})`"
            @pointerenter="hoverId = node.id"
            @pointerleave="hoverId = hoverId === node.id ? '' : hoverId"
          >
            <circle class="nh" cx="0" cy="0" r="12" />
            <rect
              v-if="kindClass(node.id) === 'plug'"
              class="mark plug"
              x="-4.5"
              y="-4.5"
              width="9"
              height="9"
              rx="1.5"
            />
            <circle
              v-else-if="kindClass(node.id) === 'grom'"
              class="mark grom"
              cx="0"
              cy="0"
              r="5"
            />
            <rect
              v-else-if="kindClass(node.id) === 'fix'"
              class="mark fix"
              x="-3.5"
              y="-3.5"
              width="7"
              height="7"
              rx="1"
            />
            <circle v-else class="mark junc" cx="0" cy="0" r="5.2" />

            <text class="nlab t" x="0" :y="metrics.titleY">{{ titleOf(node.id) }}</text>
            <text class="nlab s" x="0" :y="metrics.subY">{{ subOf(node.id) }}</text>
          </g>

          <!-- 分支段标签：统一放在所有线、节点之后，位置由避让结果决定 -->
          <g class="seg-labels">
            <template v-for="edge in layout.edges" :key="`lab-${edge.id}`">
              <g
                v-if="edgeLabelAt(edge)"
                class="seg"
                :class="{
                  on: selectedId === edge.id,
                  dim: dimmed.has(edge.from) || dimmed.has(edge.to)
                }"
              >
                <text
                  class="seglab"
                  :x="edgeLabelAt(edge)?.x ?? 0"
                  :y="edgeLabelAt(edge)?.y ?? 0"
                  text-anchor="middle"
                >
                  {{ edgeTextFor(edge) }}
                </text>
              </g>
            </template>
          </g>

          <!-- 并接点：只读标记，按锚点叠加；不参与布局、不可点选 -->
          <g v-if="labelLayout.splices.length" class="splices" pointer-events="none" aria-hidden="true">
            <g
              v-for="item in labelLayout.splices"
              :key="`splice-${item.id}`"
              class="splice-mark"
              :data-splice-id="item.id"
            >
              <line
                v-if="spliceLead(item)"
                class="sp-lead"
                :x1="item.anchorX"
                :y1="item.anchorY"
                :x2="item.x"
                :y2="item.y"
              />
              <rect
                class="sp-dot"
                :x="item.x - 4.5"
                :y="item.y - 4.5"
                width="9"
                height="9"
                :transform="`rotate(45 ${item.x} ${item.y})`"
              />
              <text
                class="splab"
                :x="item.labelX"
                :y="item.labelY"
                :text-anchor="item.labelAnchor"
              >
                {{ item.text }}
              </text>
            </g>
          </g>

          <!-- 命中层：透明圆压在所有线之上，点节点一定先中节点，不会被 15px 宽的线段抢走 -->
          <g v-if="editable">
            <circle
              v-for="node in layout.nodes"
              :key="`hit-${node.id}`"
              class="hit"
              :data-node-id="node.id"
              :cx="node.x"
              :cy="node.y"
              :r="hitRadius"
              @pointerdown.stop="onNodeDown($event, node.id)"
              @pointerenter="hoverId = node.id"
              @pointerleave="hoverId = hoverId === node.id ? '' : hoverId"
            />
          </g>
        </g>
      </svg>

      <!-- 缩放条 -->
      <div class="zoombar">
        <button type="button" title="缩小" @click="zoomAt(1 / 1.18)">−</button>
        <span class="z">{{ Math.round(k * 100) }}%</span>
        <button type="button" title="放大" @click="zoomAt(1.18)">+</button>
        <button type="button" class="fit" title="整棵塞进一屏" @click="fit">适应</button>
      </div>

      <!-- 二维小地图：浮在左下，不占画布高度；可折叠、可点跳、可拖视口 -->
      <TreeMinimap
        :layout="layout"
        :nodes="nodes"
        :selected-id="selectedId"
        :focus-id="focusId"
        :view="viewport"
        :zoom="k"
        :reset-key="resetKey"
        @pan="onMiniPan"
      />
      </div>
    </template>

    <ContextMenu
      :open="Boolean(menu)"
      :x="menu?.x ?? 0"
      :y="menu?.y ?? 0"
      :items="menuItems"
      :header="menuHeader"
      :width="204"
      @pick="onMenuPick"
      @close="menu = null"
    />
  </div>
</template>

<style scoped>
.panel {
  position: relative;
  height: 100%;
  min-height: 0;
  display: flex;
  flex-direction: column;
  overflow: hidden;
}

.panel.panning {
  cursor: grabbing;
}

/* 细头：一句操作提示 + 问题胶囊（问题不再用红框吃掉半屏） */
.head {
  flex: 0 0 auto;
  min-height: calc(var(--control-h-xl) + 8px);
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 4px 10px 4px 12px;
  border-bottom: 1px solid var(--border);
  background: var(--toolbar-bg);
  font-size: var(--font-size-sm);
  box-sizing: border-box;
  z-index: 2;
}

.head :deep(.el-button) {
  height: var(--control-h-xl);
  padding: 0 var(--space-4);
  border-radius: var(--radius-control);
  font-size: var(--font-size-xs);
}

/* 已有节点时「重铺一版」是低频破坏性动作，降到轻量文字按钮，别和问题胶囊抢注意力 */
.head :deep(.el-button.subtle) {
  border-color: transparent;
  background: transparent;
  color: var(--muted);
}

.head :deep(.el-button.subtle:hover) {
  background: var(--accent-soft);
  color: var(--accent-deep);
}

.fill {
  flex: 1;
}

.note.bad {
  color: var(--danger);
  font-weight: 600;
}

.note {
  min-width: 0;
  color: var(--hint-text);
  font-size: var(--font-size-xs);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}

.pill {
  flex: none;
  height: var(--control-h-xl);
  padding: 0 var(--space-3);
  border-radius: var(--radius-pill);
  border: 1px solid var(--border);
  background: var(--panel);
  color: var(--muted);
  font: inherit;
  font-size: var(--font-size-xs);
  display: inline-flex;
  align-items: center;
  gap: 5px;
  cursor: pointer;
}

.pill.warn {
  border-color: rgba(217, 59, 48, 0.5);
  color: var(--danger);
  background: #fdf2f1;
}

.pill .dot {
  width: 6px;
  height: 6px;
  border-radius: 50%;
  background: currentColor;
}

.pill .dot.ok {
  background: var(--ok);
}

.plist {
  position: absolute;
  right: 8px;
  top: calc(var(--control-h-xl) + 14px);
  z-index: 12;
  width: min(340px, calc(100% - 16px));
  max-height: 260px;
  overflow: auto;
  background: var(--panel);
  border: 1px solid var(--border);
  border-radius: var(--radius-panel);
  box-shadow: var(--shadow-overlay);
  padding: 4px 0;
}

.plist ul {
  margin: 0;
  padding: 0;
}

.plist li {
  list-style: none;
  padding: 0;
  font-size: var(--font-size-sm);
  line-height: 1.6;
  color: var(--danger);
}

.plist .ptext {
  display: block;
  padding: 5px 12px;
}

.plist .plink {
  width: 100%;
  display: flex;
  align-items: flex-start;
  gap: 8px;
  padding: 5px 12px;
  border: 0;
  background: transparent;
  color: inherit;
  font: inherit;
  line-height: inherit;
  text-align: left;
  cursor: pointer;
}

.plist .plink:hover,
.plist .plink:focus-visible {
  background: var(--accent-soft);
  outline: none;
}

.plist .ploc {
  flex: none;
  margin-left: auto;
  padding: 0 6px;
  border-radius: var(--radius-pill);
  background: rgba(217, 59, 48, 0.1);
  font-size: var(--font-size-xs);
  white-space: nowrap;
}

.empty {
  padding: 18px 14px;
  font-size: var(--font-size-sm);
  color: var(--muted);
  line-height: 1.8;
}

.empty p {
  margin: 0 0 6px;
}

.hint {
  color: var(--hint-text);
  max-width: 560px;
}

/* 画布那一块：头部以下整块可用，viewBox 与它同尺寸，点击才 1:1 */
.stage {
  position: relative;
  flex: 1;
  min-height: 0;
  overflow: hidden;
}

/* 画布：点阵底；内容靠 `<g>` 自己平移缩放，不再被 viewBox 压扁 */
.canvas {
  display: block;
  width: 100%;
  height: 100%;
  background:
    radial-gradient(circle at 1px 1px, var(--border) 1px, transparent 0) 0 0 / 16px 16px,
    var(--sheet-bg);
  touch-action: none;
  cursor: grab;
}

.canvas.dragging {
  cursor: grabbing;
}

.backdrop {
  fill: transparent;
}

.seg .line {
  fill: none;
  stroke: #2a3040;
}

.seg .line.trunk {
  stroke-width: 2.2;
}

.seg .line.leg {
  stroke-width: 1.7;
}

.seg.on .line {
  stroke: var(--accent);
  stroke-width: 3;
}

.seg.dim {
  opacity: 0.22;
}

.seg .edge-hit {
  fill: none;
  stroke: transparent;
  stroke-width: 15;
  cursor: pointer;
  pointer-events: stroke;
}

.seglab {
  font: 8.5px/1 var(--mono);
  fill: var(--muted);
  paint-order: stroke;
  stroke: var(--sheet-bg);
  stroke-width: 1.6px;
  pointer-events: none;
}

.seg.on .seglab {
  fill: var(--accent-deep);
  font-weight: var(--font-weight-bold);
}

/* 并接点只读标记：菱形压接点 + 带白边的名字，跟着锚点叠加显示 */
.sp-lead {
  stroke: var(--accent);
  stroke-width: 1;
  stroke-dasharray: 2 2;
  opacity: 0.55;
}

.sp-dot {
  fill: var(--sheet-bg);
  stroke: var(--accent);
  stroke-width: 1.5;
}

.splab {
  font: 9px/1 'Segoe UI', 'Microsoft YaHei', sans-serif;
  fill: var(--accent-deep);
  paint-order: stroke;
  stroke: var(--sheet-bg);
  stroke-width: 2.2px;
  pointer-events: none;
}

.ghost {
  stroke: var(--accent);
  stroke-width: 1.2;
  stroke-dasharray: 5 4;
}

.ghost-ring {
  fill: none;
  stroke: var(--accent);
  stroke-width: 2;
  stroke-dasharray: 5 3;
}

.ghost-ring.bad {
  stroke: var(--danger);
}

.node {
  cursor: pointer;
}

/* 命中层：看不见，但把「点节点」这件事排在所有线之上 */
.hit {
  fill: transparent;
  stroke: none;
  pointer-events: all;
  cursor: pointer;
}

.canvas.dragging .node {
  cursor: grabbing;
}

/* 悬停 / 选中的底片：给一个淡色圈，比整块高亮安静 */
.nh {
  fill: var(--accent-soft);
  opacity: 0;
}

.node:hover .nh,
.node.on .nh {
  opacity: 0.75;
}

.mark {
  stroke-width: 1.4;
}

.mark.plug {
  fill: var(--accent);
  stroke: #fff;
  stroke-width: 1;
}

.mark.junc {
  fill: #fff;
  stroke: #2a3040;
  stroke-width: 1.6;
}

.mark.grom {
  fill: #fff;
  stroke: #2a3040;
  stroke-dasharray: 3 2;
}

.mark.fix {
  fill: #fff;
  stroke: #2a3040;
  stroke-width: 1.2;
  stroke-dasharray: 2 2;
}

.node.unnamed .mark.junc {
  stroke: var(--danger);
}

.node:hover .mark,
.node.on .mark {
  stroke: var(--accent-deep);
  stroke-width: 2;
}

.node.dimnode {
  opacity: 0.34;
}

.node.dragging {
  opacity: 0.45;
}

.node.over .nh {
  opacity: 0.9;
  stroke: var(--accent);
  stroke-width: 2;
  stroke-dasharray: 5 3;
}

.node.over-bad .nh {
  stroke: var(--danger);
}

.nlab {
  text-anchor: middle;
  paint-order: stroke;
  stroke: var(--sheet-bg);
  stroke-width: 2.6px;
  pointer-events: none;
}

.nlab.t {
  font: 600 10px/1 'Segoe UI', 'Microsoft YaHei', sans-serif;
  fill: var(--text);
}

.nlab.s {
  font: 8.5px/1 'Microsoft YaHei', sans-serif;
  fill: var(--muted);
}

.node.on .nlab.t {
  fill: var(--accent-deep);
}

/* 缩放条：浮在画布右下，和小地图左右错开 */
.zoombar {
  position: absolute;
  right: 10px;
  bottom: 10px;
  display: flex;
  align-items: center;
  gap: 2px;
  padding: 2px;
  background: rgba(255, 255, 255, 0.93);
  border: 1px solid var(--border);
  border-radius: var(--radius-control);
  box-shadow: var(--shadow-md);
  z-index: 3;
}

.zoombar button {
  width: calc(var(--control-h-xl) - 4px);
  height: calc(var(--control-h-xl) - 4px);
  border: 0;
  border-radius: var(--radius-control);
  background: transparent;
  color: var(--muted);
  font: inherit;
  font-size: var(--font-size-sm);
  line-height: 1;
  cursor: pointer;
}

.zoombar button:hover {
  background: var(--accent-soft);
  color: var(--accent-deep);
}

.zoombar .fit {
  width: auto;
  padding: 0 var(--space-3);
  font-size: var(--font-size-xs);
}

.zoombar .z {
  width: 40px;
  text-align: center;
  font: 11px/1 var(--mono);
  color: var(--muted);
}

/* 触屏端：字与线的命中区都放大一档，别按桌面的像素尺寸硬点 */
.panel.touch .seglab {
  font-size: 10px;
}

.panel.touch .nlab.t {
  font-size: 12px;
}

.panel.touch .nlab.s {
  font-size: 10px;
}

.panel.touch .splab {
  font-size: 10px;
}

.panel.touch .seg .edge-hit {
  stroke-width: 24;
}

.panel.touch .zoombar button {
  width: var(--control-h-xl);
  height: var(--control-h-xl);
}
</style>
