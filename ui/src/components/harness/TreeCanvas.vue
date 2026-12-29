<script setup lang="ts">
/**
 * 走向画布（结构抽屉里那一块）。
 *
 * 这一版的画法换了：**不再把整棵树缩进一屏**，改成「主线式 + 可缩放视口」。
 *
 * 为什么换：`preserveAspectRatio` 那套会让 16 个节点永远缩到能塞进 560px 抽屉，
 * 每个点只剩二十来像素，名字根本读不出来，也不像一张线束走向。现在按
 * `layoutFlow` 摆（主干沿 x 按段长等比、吊线往下排），视口自己平移缩放，
 * 默认**原大打开**：一进来读到的是前几段，后面靠底部概览条跳，而不是一团。
 *
 * 三条仍然成立：只画不存（坐标算出来的）、永远等于草稿里的数据、画不出来时不假装能画。
 * 拖拽语义也没变：**拖到一个节点上 = 挂到它下面**，不是「把盒子挪到那儿」。
 */
import { computed, onBeforeUnmount, onMounted, ref, watch } from 'vue'

import type { ConnectorRow, TreeNodeRow, TreeSegmentRow } from '../../api/harness'
import {
  branchChainOf,
  branchLabels,
  clipText,
  displayName,
  layoutFlow,
  segmentNumbers,
  type FlowEdge,
  type Point
} from '../../ui/harnessTree'
import { usePinchZoom } from '../../composables/usePinchZoom'
const props = defineProps<{
  nodes: TreeNodeRow[]
  segments: TreeSegmentRow[]
  /** 后端算的问题 + 本地看出来的问题：非空时头部挂一个胶囊，点开列。 */
  problems: string[]
  /** 接插件：节点上要显示编号与型号。 */
  connectors: ConnectorRow[]
  /** 正在铺初版（按钮转圈）。 */
  busy?: boolean
  /** 可编辑：能拖、能点选。只读时这些手势全部关掉。 */
  editable?: boolean
  /** 当前选中的节点 / 分支段 id。 */
  selectedId?: string
}>()

const emit = defineEmits<{
  seed: []
  /** 点选：节点 / 分支段 / 空白处（null）。 */
  pick: [payload: { kind: 'node' | 'edge'; id: string } | null]
  /** 把 `id` 挂到 `parentId` 下面（拖拽落点）。 */
  move: [payload: { id: string; parentId: string }]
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

const layout = computed(() => layoutFlow(props.nodes, props.segments))
const byId = computed(() => new Map(props.nodes.map((node) => [node.id, node])))
const points = computed(() => new Map(layout.value.nodes.map((node) => [node.id, node])))

/** 名字与段号都是派生的：与画板同一份 `branchLabels` / `segmentNumbers`。 */
const labels = computed(() => branchLabels(props.nodes, props.segments))
const numbers = computed(() => segmentNumbers(props.nodes, props.segments))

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
/** 底部概览条占的高度：内容不许躲到它后面。 */
const MINI_H = 52

const usable = computed(() => ({ w: size.value.w, h: Math.max(80, size.value.h - MINI_H) }))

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

function isPlug(id: string): boolean {
  return byId.value.get(id)?.kind === '接插件'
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
 * 边上那句话：`L3 1.40`（段号 + 米数），没量长度写「未填」。
 *
 * 段号是**派生**的（`segmentNumbers`），不写进数据：改结构时跟着重排，
 * 存死一个号的话人一挪节点就要手工重排。
 */
function edgeText(edge: FlowEdge): string {
  const no = numbers.value.get(edge.id) ?? ''
  const mm = edge.lengthMm
  const len = mm === null ? '未填' : (mm / 1000).toFixed(2)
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
  if (edge.dir === '右') return null
  const from = points.value.get(edge.from)
  const to = points.value.get(edge.to)
  if (!from || !to) return null
  if (Math.abs(to.x - from.x) < 2 || Math.abs(to.y - from.y) < 2) return null
  const d = to.y - from.y
  return from.y + Math.max(18, Math.min(Math.abs(d) * 0.35, 44)) * Math.sign(d)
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

/** 标签位置：主干压在线上方居中；吊线摆到线右侧，别盖住线。 */
function edgeLabelAt(edge: FlowEdge): { x: number; y: number; anchor: 'middle' | 'start' } {
  const from = points.value.get(edge.from)
  const to = points.value.get(edge.to)
  if (!from || !to) return { x: 0, y: 0, anchor: 'middle' }
  if (isVertical(edge)) {
    return { x: from.x + 9, y: (from.y + to.y) / 2 + 3, anchor: 'start' }
  }
  // 斜折的侧枝：字压在横段上（摆在父节点正下方那条竖线外侧会盖住别的支）
  const bend = legBendY(edge)
  if (bend !== null) {
    return { x: (from.x + to.x) / 2, y: bend - 5, anchor: 'middle' }
  }
  return { x: (from.x + to.x) / 2, y: from.y - 9, anchor: 'middle' }
}

// ───────────────────────────── 拖拽 / 平移 ─────────────────────────────

const drag = ref<{ id: string; x: number; y: number; moved: boolean; over: string | null } | null>(
  null
)
const panning = ref(false)
let panStart: { x: number; y: number; tx: number; ty: number; moved: boolean } | null = null

/** 指针落在哪个节点上（标记只有几像素，给 16px 的宽容）。 */
function hitTest(point: Point, ignore: string): string | null {
  let best: string | null = null
  let bestDist = 16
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
  if (!props.editable) return
  const point = toContent(event)
  drag.value = { id, x: point.x, y: point.y, moved: false, over: null }
  svg.value?.setPointerCapture(event.pointerId)
}

/** 空白处按下 = 准备平移（只有落在背景上才算，压到节点 / 边上不能拿走）。 */
function onCanvasDown(event: PointerEvent): void {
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
    drag.value = null
    panStart = null
    panning.value = false
  }
})

function onPointerMove(event: PointerEvent): void {
  const current = drag.value
  if (current) {
    const point = toContent(event)
    if (!current.moved && Math.hypot(point.x - current.x, point.y - current.y) < 4) return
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

function onPointerUp(event: PointerEvent): void {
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

// ───────────────────────────── 概览条 ─────────────────────────────

const miniDots = computed(() =>
  layout.value.nodes.map((node) => ({
    id: node.id,
    left: (node.x / (layout.value.width || 1)) * 100,
    plug: isPlug(node.id),
    trunk: layout.value.trunkOrder.includes(node.id),
    hi: node.id === focusId.value
  }))
)

/** 当前视口在整条上的位置（百分比），概览条那个框。 */
const viewRect = computed(() => {
  const w = layout.value.width || 1
  const left = (0 - tx.value) / k.value / w * 100
  const right = (size.value.w - tx.value) / k.value / w * 100
  const L = Math.max(-1, Math.min(100, left))
  const R = Math.max(L, Math.min(101, right))
  return { left: L, width: Math.max(0.6, R - L) }
})

/** 点概览条哪儿，就把视口中心挪到哪一段（8 米的束靠它跳）。 */
function jumpMini(event: PointerEvent): void {
  const bar = (event.currentTarget as HTMLElement).getBoundingClientRect()
  const pct = Math.min(1, Math.max(0, (event.clientX - bar.left) / bar.width))
  touched.value = true
  tx.value = usable.value.w / 2 - pct * layout.value.width * k.value
}

// ───────────────────────────── 问题胶囊 ─────────────────────────────

const issueOpen = ref(false)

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
onBeforeUnmount(() => observer?.disconnect())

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
  () => [layout.value.nodes.length, layout.value.width],
  () => {
    if (!touched.value) home()
  }
)
</script>

<template>
  <div class="panel" :class="{ panning }">
    <div class="head">
      <span class="note">{{ editable ? '拖节点＝挂到它下面；滚轮缩放，拖空白平移' : '只读' }}</span>
      <span class="fill" />
      <button
        v-if="problems.length"
        type="button"
        class="pill warn"
        :title="problems.join('\n')"
        @click="issueOpen = !issueOpen"
      >
        <span class="dot" />{{ problems.length }} 处待核
      </button>
      <button v-else type="button" class="pill"><span class="dot ok" />没有问题</button>
      <el-button
        v-if="canSeed"
        size="small"
        :loading="busy"
        :title="nodes.length === 0 ? '把接插件按顺序串成一条链，再在上面改' : '清掉现有的分支点与段长，只按接插件重排一条链（接插件节点 id 不变）'"
        @click="emit('seed')"
      >
        {{ seedLabel }}
      </el-button>
    </div>

    <div v-if="issueOpen && problems.length" class="plist">
      <ul>
        <li v-for="(text, index) in problems" :key="index">{{ text }}</li>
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
        @pointercancel="onPointerUp"
        @wheel.prevent="onWheel"
      >
        <rect class="backdrop" x="0" y="0" :width="size.w" :height="size.h" />

        <g class="tree-viewport" :transform="`translate(${tx.toFixed(2)} ${ty.toFixed(2)}) scale(${k.toFixed(3)})`">
          <!-- 分支段：主干画粗、吊线画细 -->
          <g
            v-for="edge in layout.edges"
            :key="edge.id"
            class="seg"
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
              @pointerdown.stop="emit('pick', { kind: 'edge', id: edge.id })"
            />
            <text
              class="seglab"
              :x="edgeLabelAt(edge).x"
              :y="edgeLabelAt(edge).y"
              :text-anchor="edgeLabelAt(edge).anchor"
            >
              {{ edgeText(edge) }}
            </text>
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
            :cx="points.get(drag.over as string)?.x ?? 0"
            :cy="points.get(drag.over as string)?.y ?? 0"
            r="15"
          />

          <!-- 节点：标记 + 两行字 -->
          <g
            v-for="node in layout.nodes"
            :key="node.id"
            class="node"
            :class="{
              on: selectedId === node.id,
              unnamed: isUnnamed(node.id),
              dimnode: dimmed.has(node.id),
              dragging: drag?.id === node.id && drag.moved,
              over: drag?.over === node.id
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

            <text class="nlab t" x="0" y="18">{{ titleOf(node.id) }}</text>
            <text class="nlab s" x="0" y="29">{{ subOf(node.id) }}</text>
          </g>

          <!-- 命中层：透明圆压在所有线之上，点节点一定先中节点，不会被 15px 宽的线段抢走 -->
          <g v-if="editable">
            <circle
              v-for="node in layout.nodes"
              :key="`hit-${node.id}`"
              class="hit"
              :cx="node.x"
              :cy="node.y"
              r="13"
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

      <!-- 概览条：整条按 x 比例摊成一轨，框是当前视口，点哪儿跳哪儿 -->
      <div class="mini" title="点一下把视口移到这一段" @pointerdown="jumpMini">
        <div class="mline" />
        <span
          v-for="dot in miniDots"
          :key="dot.id"
          class="mdot"
          :class="{ c: dot.plug, t: dot.trunk, hi: dot.hi }"
          :style="{ left: `${dot.left.toFixed(3)}%` }"
        />
        <div class="mvp" :style="{ left: `${viewRect.left}%`, width: `${viewRect.width}%` }" />
        <span class="mlab">整条 · 点这里跳</span>
      </div>
      </div>
    </template>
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

.fill {
  flex: 1;
}

.note {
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
  padding: 5px 12px;
  font-size: var(--font-size-sm);
  line-height: 1.6;
  color: var(--danger);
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

/* 画布那一块：头部以下、概览条以上，viewBox 与它同尺寸，点击才 1:1 */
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

/* 缩放条：浮在画布右下，概览条上方 */
.zoombar {
  position: absolute;
  right: 10px;
  bottom: 60px;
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

/* 概览条 */
.mini {
  position: absolute;
  left: 0;
  right: 0;
  bottom: 0;
  height: 52px;
  overflow: hidden;
  background: rgba(255, 255, 255, 0.95);
  border-top: 1px solid var(--border);
  cursor: crosshair;
  z-index: 2;
}

.mline {
  position: absolute;
  left: 0;
  right: 0;
  top: 27px;
  height: 2px;
  background: #dfe4eb;
}

.mdot {
  position: absolute;
  top: 23px;
  width: 6px;
  height: 6px;
  margin-left: -3px;
  border-radius: 50%;
  background: #98a1b0;
}

.mdot.c {
  width: 7px;
  height: 7px;
  margin-left: -3.5px;
  top: 22.5px;
  border-radius: var(--radius-micro);
  background: var(--accent);
}

.mdot.t {
  background: var(--text);
}

.mdot.hi {
  background: var(--accent-deep);
  box-shadow: 0 0 0 2px rgba(74, 105, 189, 0.22);
}

.mvp {
  position: absolute;
  top: 0;
  bottom: 0;
  border: 1px solid var(--accent);
  background: rgba(74, 105, 189, 0.1);
}

.mlab {
  position: absolute;
  left: 8px;
  bottom: 4px;
  font-size: 9.5px;
  color: var(--hint-text);
  pointer-events: none;
}
</style>
