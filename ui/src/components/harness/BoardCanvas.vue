<script setup lang="ts">
/**
 * 线束图画布：一台接插件一个块，孔上是什么线什么颜色画在旁边，汇总到主干。
 *
 * 这一版只负责「看」：不拖块、不存坐标。坐标要存的时候才落 `ui_extra.json`
 * （`docs/harness-board.md` §4），在那之前图上的一切都由数据现算 —— 所以不存在
 * 「图上的样子和表里的数据不一致」这种状态。
 *
 * 三档范围是**同一条数据的三种取法**，不是三张图：总图整棵树，分支切子树，
 * 功能不切结构、只把这条信号走过的线挑亮。切法在 `buildBoard` 里，这里只管选。
 */
import { computed, nextTick, onBeforeUnmount, onMounted, reactive, ref, watch } from 'vue'
import { save as saveDialog } from '@tauri-apps/plugin-dialog'

import {
  exportBoardPng,
  harnessPower,
  harnessProject,
  harnessTree,
  harnessWires,
  loadHarness,
  type ConnectorRow,
  type FuseRow,
  type GroundRow,
  type PinSetRow,
  type SpliceRow,
  type TreeDoc,
  type TreeNodeRow,
  type WireRow
} from '../../api/harness'
import { toastError, toastOk } from '../../ui/feedback'
import { openBoardWindow } from '../../api/boardWindow'
import { listElectric, type PartRow } from '../../api/electric'
import { buildBoard, TRUNK_Y, type Board, type BoardBranch, type BoardHouse, type BoardScope } from '../../ui/harnessBoard/boardModel'
import { checkHarness, type CheckIssue } from '../../ui/harnessCheck'
import { pinFocusOf } from '../../ui/harnessBoard/issueFocus'
import { writeTextFile } from '../../api/system'
import { boardToSvg } from '../../ui/harnessBoard/boardSvg'
import { drawBoard, hitBranch, hitFork, hitHouse, hitRun, hitSideBranch, hitSplice, paletteFor } from '../../ui/harnessBoard/boardDraw'
import WireTracePanel from './WireTracePanel.vue'
import type { WireTrace } from '../../ui/harnessBoard/wireTrace'

const props = defineProps<{
  harnessId: string
  /** 线束「编号 + 名称」：独立窗口的标题用它，空就只写「线束图」。 */
  title?: string
  /** 本画板已经跑在独立窗口里：不再显示「独立窗口」按钮（避免自己再开自己）。 */
  standalone?: boolean
  /** 只读：关掉「双击 / 右键主干插分支点」，结构编辑回线束清单的「走向」。 */
  readonly?: boolean
  /** 线束存过一次就 +1：接插件可能被删了，图要重读。 */
  reloadKey?: number
}>()

const emit = defineEmits<{
  pick: [id: string]
  /** 双击主干：要在这一段中间插一个分支点。`at` 是离段起点的 mm。 */
  split: [payload: { segmentId: string; atMm: number }]
}>()

const canvas = ref<HTMLCanvasElement | null>(null)
const board = ref<Board | null>(null)
/**
 * 电器库里的端子件：压接范围与额定电流都在件上。
 *
 * 只取一次（库很小），随线束一起读；读不到就当没库，压接那条规则不报 ——
 * 别让「库打不开」变成一屏红三角。
 */
const terminals = ref<PartRow[]>([])
/**
 * 本项目的搭铁点：导线可以直接以它为端点（`gnd:gp-0001`，§48），
 * 校验结论里要写「G1 · 左前轮罩内螺柱」，光有内部 id 人对着图纸找不到。
 */
const grounds = ref<GroundRow[]>([])
/**
 * 本项目的保险丝（全局 `power.json`）：`fuse-match` 要拿它的额定电流
 * 去比导线的载流量。读不到就当没填额定，那条规则不报。
 */
const fuses = ref<FuseRow[]>([])
const loading = ref(false)
const hovered = ref<BoardHouse | null>(null)
/** 点开的分支点（右下那张卡）。 */
const picked = ref<BoardBranch | null>(null)
/** 本会话核对过的分支点：只活在内存里，不写数据 —— 核对是人的动作，不是数据的字段。 */
const checked = ref<Set<string>>(new Set())
/** 已经聚焦过的分支点 id：同一个点再点一次就退回全图。 */
const focusedId = ref('')
/** 正在看的二级（及以下）分支点 label：图上那个环画成强调色。 */
const sideFocus = ref('')
/** 走线追踪浮层：选中的单线 / 信号。`null` = 没在追踪。 */
const trace = ref<WireTrace | null>(null)
const traceOpen = ref(false)

function toggleTrace(): void {
  traceOpen.value = !traceOpen.value
  if (!traceOpen.value && trace.value !== null) {
    trace.value = null
    paint()
  }
}

function onTracePick(next: WireTrace | null): void {
  trace.value = next
  if (next !== null) {
    // 走线追踪和分支/校验聚焦是两套高亮，同时开会互相盖住：选走线时清掉别的
    issueFocus.value = null
    picked.value = null
    focusedId.value = ''
    sideFocus.value = ''
    spliceFocus.value = ''
  }
  paint()
}

function closeTrace(): void {
  traceOpen.value = false
  if (trace.value !== null) {
    trace.value = null
    paint()
  }
}

/** 正在看的并接点 id：图上那个实心点画大一圈、强调色。 */
const spliceFocus = ref('')
/** 分支点面板：图上环太小的时候，先在这里看清有哪几处、各自什么账。 */
const listOpen = ref(false)
/** 鼠标停在哪个分支点上：它的名称写在环上方（图上的 `A` 只是位置记号）。 */
const hoverBranch = ref('')
/**
 * 当前是不是暗色主题。
 *
 * 图纸有自己的两套纸（见 `boardDraw` 的 `paletteFor`）：浅色纸是给人打印的，暗色纸是给夜里看屏幕的。
 * 这里只负责问「现在是哪套」，不在组件里再定义一套颜色 —— 同一个色值写两处，早晚会不一致。
 */
const dark = ref(false)
const view = reactive({ zoom: 1, panX: 0, panY: 0 })
const full = ref(false)

/** 读回来的原始数据：切范围时在内存里重算，不再走一次 IPC。 */
const tree = ref<TreeDoc | null>(null)
const pinRows = ref<PinSetRow[]>([])
let source: Parameters<typeof buildBoard>[0] | null = null
/** 走线面板要读的几份数据：和 `source` 是同一批对象（不复制数据），只是让模板能响应更新。 */
const traceData = reactive({
  wires: [] as WireRow[],
  splices: [] as SpliceRow[],
  connectors: [] as ConnectorRow[]
})

const kind = ref<'all' | 'branch' | 'feature'>('all')
const branchId = ref('')
const featureValue = ref('')
/**
 * 分支点分线的画法：`elbow` = 折线（山型），`diagonal` = 斜线（扇形）。
 *
 * 纯画法开关，不落数据：同一份结构切过去再切回来，节点位置一个也不变。
 */
const linkStyle = ref<'elbow' | 'diagonal'>('elbow')
/**
 * 功能视图下是否把「整台都不沾这条信号」的接插件也藏掉。
 *
 * 默认不藏：只把不相关的孔线淡下去，护套、吊线、位置全留着 —— 这样还能看出
 * 命中的那几根线挂在哪一支上、跟谁在一根束里。打开之后图上只剩这条回路走到的台，
 * 布局跟着重算（主干、画幅一起收），才是干净的「顺着一条信号走一遍」。
 */
const onlyPath = ref(false)

const scope = computed<BoardScope>(() => {
  if (kind.value === 'branch' && branchId.value !== '') return { kind: 'branch', segment: branchId.value }
  if (kind.value === 'feature' && featureValue.value !== '') {
    return onlyPath.value
      ? { kind: 'feature', value: featureValue.value, only: true }
      : { kind: 'feature', value: featureValue.value }
  }
  return { kind: 'all' }
})

const nodeById = computed(() => new Map((tree.value?.nodes ?? []).map((node) => [node.id, node])))

/** 分支下拉：每一条分支段都是一个可切的子树。 */
const branchOptions = computed(() => {
  const doc = tree.value
  if (doc === null) return []
  const name = (node: TreeNodeRow | undefined): string => {
    if (node === undefined) return '（未知节点）'
    const base = node.name !== '' ? node.name : node.kind
    if (node.connector === '') return base
    const other = nodeByConnector(node.connector)
    // 演示数据里节点名本身就是「项目.接插件」，再接一遍就成「CN1 CN1」了
    if (other === '' || base === other || base.includes(other) || other.includes(base)) return base
    return `${base} ${other}`
  }
  return doc.segments.map((segment) => ({
    id: segment.id,
    label: `${name(nodeById.value.get(segment.from))} → ${name(nodeById.value.get(segment.to))}${
      segment.lengthMm === null ? '' : ` ${segment.lengthMm}mm`
    }`
  }))
})

function nodeByConnector(id: string): string {
  const doc = tree.value
  if (doc === null) return ''
  const node = doc.nodes.find((item) => item.connector === id)
  return node === undefined ? id : node.name !== '' ? node.name : id
}

/** 功能下拉：优先信号名（`SPD`），没填才退到功能描述；两者混排会出一堆重复项。 */
const featureOptions = computed(() => {
  const seen = new Set<string>()
  for (const set of pinRows.value) {
    for (const row of set.configs['标准'] ?? []) {
      const signal = (row.signal ?? '').trim()
      const pick = signal !== '' ? signal : (row.desc ?? '').trim()
      if (pick !== '') seen.add(pick)
    }
  }
  return [...seen].sort((a, b) => a.localeCompare(b, 'zh'))
})

const zoomText = computed(() => `${Math.round(view.zoom * 100)}%`)

/** 电气校验：每次重建图都重算一遍，不缓存（它只读数据，没有状态要失效）。 */
const issues = computed<CheckIssue[]>(() => {
  if (board.value === null || source === null) return []
  return checkHarness({
    connectors: source.connectors,
    pins: source.pins,
    wires: source.wires,
    splices: source.splices,
    tree: source.tree,
    terminals: terminals.value,
    grounds: grounds.value,
    fuses: fuses.value
  })
})

/** 有**错**（不是提醒）的接插件：图上标红三角。 */
const flagged = computed(() => {
  const set = new Set<string>()
  for (const issue of issues.value) {
    if (issue.level !== 'error') continue
    for (const id of issue.connectors) set.add(id)
  }
  return set
})

const errorCount = computed(() => issues.value.filter((issue) => issue.level === 'error').length)

const summary = computed(() => {
  const data = board.value
  if (data === null) return '线束图'
  const pins = data.houses.reduce((sum, house) => sum + house.pins.filter((pin) => pin.state === '已用').length, 0)
  const parts = [`${data.houses.length} 台接插件`, `${pins} 根已用端子`]
  if (data.branches.length > 0) {
    const open = data.branches.filter((item) => item.level !== 'ok' && !checked.value.has(item.id)).length
    parts.push(`${data.branches.length} 个分支点${open === 0 ? '' : ` · ${open} 处待核`}`)
  }
  if (data.sideBranches.length > 0) {
    // 二级及以下的分支点不在这本断面账上，但图上画着，标题栏要说清有几处
    parts.push(`二级 ${data.sideBranches.length} 处`)
  }
  if (data.splices.length > 0) {
    // 并接点让「分出」比「进入」多，不写清数量，人一对断面数字就会以为算错了
    parts.push(`并接 ${data.splices.length} 处`)
  }
  if (issues.value.length > 0) {
    parts.push(`校验 ${errorCount.value} 错 · ${issues.value.length - errorCount.value} 提醒`)
  }
  if (data.forks.length > 0) {
    // 总图只有一条横轴：多出来的主干支画不下，但必须写在标题栏里，不能让人以为「数据丢了」
    const off = data.forks.reduce((sum, item) => sum + item.segments.length, 0)
    parts.push(`另有 ${off} 支主干没画进总图（点分叉标记看）`)
  }
  if (kind.value === 'branch' && branchId.value !== '') parts.push('分支图')
  if (kind.value === 'feature' && featureValue.value !== '') {
    parts.push(`功能：${featureValue.value}${onlyPath.value ? '（只看回路）' : ''}`)
  }
  return parts.join(' · ')
})

function context(): CanvasRenderingContext2D | null {
  const element = canvas.value
  if (element === null) return null
  return element.getContext('2d')
}

function paint(): void {
  const element = canvas.value
  const ctx = context()
  if (element === null || ctx === null) return
  const dpr = window.devicePixelRatio || 1
  const w = element.clientWidth
  const h = element.clientHeight
  ctx.setTransform(dpr, 0, 0, dpr, 0, 0)
  ctx.clearRect(0, 0, w, h)
  ctx.fillStyle = paletteFor(dark.value).sheet
  ctx.fillRect(0, 0, w, h)
  if (board.value === null) return
  ctx.save()
  ctx.translate(view.panX, view.panY)
  ctx.scale(view.zoom, view.zoom)
  drawBoard(ctx, board.value, { zoom: view.zoom, checked: checked.value, sideFocus: sideFocus.value, spliceFocus: spliceFocus.value, flagged: flagged.value, branchFocus: hoverBranch.value, dark: dark.value, linkStyle: linkStyle.value, pinFocus: pinFocus.value, trace: trace.value === null ? undefined : { focus: trace.value.focus, color: trace.value.color, splices: trace.value.splices } })
  ctx.restore()
}

let rafId = 0

/**
 * 合帧重画：拖拽 / 滚轮 / 悬停每次 pointermove 都全量 `drawBoard` 太费，统一压到下一帧画一次。
 * 同一帧里连着改了几次状态（拖完紧跟着悬停变化），也只画最后那一份。
 */
function schedulePaint(): void {
  if (rafId !== 0) return
  rafId = requestAnimationFrame(() => {
    rafId = 0
    paint()
  })
}

function fit(): void {
  const element = canvas.value
  const data = board.value
  if (element === null || data === null) return
  const w = element.clientWidth
  const h = element.clientHeight
  if (w === 0 || h === 0) return
  const bw = Math.max(data.bounds.x2 - data.bounds.x1, 40)
  const bh = Math.max(data.bounds.y2 - data.bounds.y1, 40)
  const zoom = Math.min((w - 56) / bw, (h - 56) / bh, 2.2)
  view.zoom = Math.max(zoom, 0.06)
  view.panX = (w - bw * view.zoom) / 2 - data.bounds.x1 * view.zoom
  view.panY = (h - bh * view.zoom) / 2 - data.bounds.y1 * view.zoom
  paint()
}

/** 全屏 / 退出全屏：布局落定后再 fit，否则还是原来那一版缩放（全屏了图还是小的一坨）。 */
async function toggleFull(): Promise<void> {
  full.value = !full.value
  await nextTick()
  fit()
}

/**
 * 在独立窗口里打开这张图（可拖到副屏，主窗口继续翻数据表）。
 * 项目 id 必须显式传过去：独立窗口是新的 JS 上下文，`api/harness.ts` 里的当前项目带不过去。
 */
async function openInWindow(): Promise<void> {
  if (props.standalone) return
  const project = harnessProject()
  if (project === '') {
    toastError('还没有选中项目：先在标题栏选一个项目', '打开线束图窗口')
    return
  }
  try {
    await openBoardWindow(project, props.harnessId, props.title ?? '')
  } catch (err) {
    toastError(err, '打开线束图窗口')
  }
}

/**
 * 画布尺寸变了（窗口缩放、结构抽屉占一列、进出全屏）：重设位图，并且**重新适应**。
 *
 * 结构抽屉以前是压在画板上的浮层，画板宽度不变、图也不会动；现在它占一列，
 * 画板真的会变窄 —— 不重新适应的话 8 米的主干右半截就被裁在视口外，看起来像图缺了。
 * 只在幅度超过 8% 时重适应：一两像素的抖动不该把人手动缩放的视角洗掉。
 */
let lastSize = { w: 0, h: 0 }

function syncSize(): void {
  const element = canvas.value
  if (element === null) return
  const dpr = window.devicePixelRatio || 1
  const w = element.clientWidth
  const h = element.clientHeight
  if (w === 0 || h === 0) return
  const changed =
    lastSize.w > 0 && Math.abs(w - lastSize.w) / lastSize.w > 0.08
  element.width = Math.round(w * dpr)
  element.height = Math.round(h * dpr)
  lastSize = { w, h }
  if (changed) {
    fit()
    return
  }
  // 窗口拖动时 ResizeObserver 会连发好几次，合帧
  schedulePaint()
}

/** 用内存里的数据重算一张图（切范围用，不再读盘）。 */
function rebuild(fitAfter = true): void {
  // 换了范围 / 重读了数据：之前点开的那张卡说的是旧图上的事
  picked.value = null
  focusedId.value = ''
  sideFocus.value = ''
  spliceFocus.value = ''
  issueFocus.value = null
  trace.value = null
  if (source === null) {
    board.value = null
    paint()
    return
  }
  board.value = buildBoard(source, scope.value)
  if (fitAfter) fit()
  else paint()
}

/** 读盘请求序号：切线束快于读盘完成时，迟到的旧结果必须丢掉（不许把新图盖成旧图）。 */
let loadSeq = 0

async function load(): Promise<void> {
  const seq = ++loadSeq
  if (props.harnessId === '') {
    board.value = null
    source = null
    traceData.wires = []
    traceData.splices = []
    traceData.connectors = []
    trace.value = null
    paint()
    return
  }
  loading.value = true
  try {
    // 五份数据互不依赖：一起发（以前电器库与电源是串在前三项后面等的）
    const [doc, treeDoc, wireDoc, terminalList, power] = await Promise.all([
      loadHarness(props.harnessId),
      harnessTree(props.harnessId),
      harnessWires(props.harnessId),
      // 电器库读失败不该拖垮整张图：压接那两条规则没库就不判
      listElectric('', '端子').catch(() => []),
      harnessPower().catch(() => null)
    ])
    if (seq !== loadSeq) return
    terminals.value = terminalList
    grounds.value = power === null ? [] : power.grounds.map((item) => ({ ...item.ground }))
    fuses.value = power === null ? [] : power.fuses.map((item) => ({ ...item.fuse }))
    tree.value = treeDoc
    pinRows.value = doc.pins
    source = { connectors: doc.connectors, pins: doc.pins, tree: treeDoc, wires: wireDoc.wires, splices: wireDoc.splices }
    traceData.wires = wireDoc.wires
    traceData.splices = wireDoc.splices
    traceData.connectors = doc.connectors
    const lost =
      (kind.value === 'branch' && branchId.value !== '' && !treeDoc.segments.some((s) => s.id === branchId.value)) ||
      (kind.value === 'feature' && featureValue.value !== '' && !featureOptions.value.includes(featureValue.value))
    if (lost) {
      kind.value = 'all'
      branchId.value = ''
      featureValue.value = ''
    }
    rebuild()
  } catch (err) {
    if (seq !== loadSeq) return
    board.value = null
    source = null
    trace.value = null
    toastError(err, '读线束图')
    paint()
  } finally {
    if (seq === loadSeq) loading.value = false
  }
}

function onKind(): void {
  branchId.value = ''
  featureValue.value = ''
  rebuild()
}

/** 从下拉选一个分支点开卡片：缩到 18% 时图上那个环只有几个像素，光靠点不够用。 */
function onPickBranch(event: Event): void {
  const raw = (event.target as HTMLSelectElement).value
  const data = board.value
  if (data === null) return
  // 二级分支点的选项带 `side:` 前缀：它们没有断面账，只聚焦 + 染色
  if (raw.startsWith('side:')) {
    const label = raw.slice('side:'.length)
    const side = data.sideBranches.find((row) => row.label === label)
    if (side !== undefined) openSide(side)
    return
  }
  const item = data.branches.find((row) => row.id === raw)
  if (item === undefined) {
    picked.value = null
    focusedId.value = ''
    sideFocus.value = ''
    return
  }
  openSide(null)
  openBranch(item)
}

/**
 * 把某个点搬到视口中间，并把缩放推到能看清标签的级别。
 *
 * 全图适配只有 18~26%：这时候环和断面字是「知道有、但看不清」的状态。点这一下
 * 就是为了核对这一处的账，所以至少 70% —— 但不再放大已经更大的人手调过的缩放。
 */
function focusOn(x: number, y: number): void {
  const element = canvas.value
  if (element === null) return
  const w = element.clientWidth
  const h = element.clientHeight
  if (w === 0 || h === 0) return
  if (view.zoom < 0.7) view.zoom = 0.7
  view.panX = w / 2 - x * view.zoom
  view.panY = h / 2 - y * view.zoom
  paint()
}

/** 打开一个分支点：第一次点=聚焦，同一个点再点一次=退回全图。 */
function openBranch(item: BoardBranch): void {
  sideFocus.value = ''
  spliceFocus.value = ''
  issueFocus.value = null
  trace.value = null
  if (picked.value?.id === item.id && focusedId.value === item.id) {
    picked.value = null
    focusedId.value = ''
    fit()
    return
  }
  picked.value = item
  focusedId.value = item.id
  focusOn(item.x, TRUNK_Y)
}

/** 校验清单开没开。 */
const checkOpen = ref(false)

/**
 * 正在看的是哪一条校验结论（存快照，不存对象 —— `issues` 是 computed，
 * 每次重建都是新对象，存引用会立刻失效）。
 */
const issueFocus = ref<{ key: string; connectors: string[]; pins: string[]; segments: string[] } | null>(
  null
)

/**
 * 把一条校验结论翻译成图上要挑出来的东西：
 * - `pins`：接插件 id → 孔号。只用 `code-孔号` **正向比对**，不反解字符串 ——
 *   接插件编号里本身带 `-`（`HX-0101.CN1`），反解会切错位。
 * - `segments`：这些孔的导线在 `经过分支` 里填的分支段，就是「这根线从哪几段束里过」。
 *
 * 没有孔信息的提醒（比如缺配对件）就把这台所有已用孔都挑出来，至少框住是哪台。
 */
const pinFocus = computed(() => {
  const issue = issueFocus.value
  const data = board.value
  if (issue === null || data === null || source === null) return undefined
  return pinFocusOf(issue, data.houses, source.wires, source.tree)
})

/** 从一条校验结论跳到图上：选中的孔、经过的束段各自挑出来，其余淡下去。 */
function issueKey(issue: CheckIssue): string {
  return `${issue.rule}|${issue.pins.join(',')}|${issue.connectors.join(',')}|${issue.title}`
}

/** 这一条现在是不是正被聚焦（清单里高亮、再点一次就取消）。 */
function isFocused(issue: CheckIssue): boolean {
  const cur = issueFocus.value
  return cur !== null && cur.key === issueKey(issue)
}

function focusIssue(issue: CheckIssue): void {
  const data = board.value
  if (data === null) return
  // 再点一次同一条 = 取消聚焦
  if (isFocused(issue)) {
    issueFocus.value = null
    paint()
    return
  }
  const id = issue.connectors[0] ?? ''
  /*
   * 分支点那两条结论没有台也没有孔（说的是「这一段护套」）：
   * 这时候不搬视图，只把结论挂上去 —— `focusCutsOf` 按 `segments` 裁，
   * 图上就只剩那几段。
   */
  const house = id === '' ? undefined : data.houses.find((item) => item.id === id)
  picked.value = null
  focusedId.value = ''
  sideFocus.value = ''
  spliceFocus.value = ''
  issueFocus.value = null
  trace.value = null
  issueFocus.value = {
    key: issueKey(issue),
    connectors: [...issue.connectors],
    pins: [...issue.pins],
    segments: [...(issue.segments ?? [])]
  }
  // 先跳到第一台，再看孔在哪一行
  if (house !== undefined) focusOn(house.x + house.w / 2, house.y + house.h / 2)
  paint()
}

/**
 * 看一处并接点。
 *
 * 它和二级分支点一样没有自己的断面账可算（断面是分支点的账），所以也不弹卡片：
 * 把视图搬过去、把那个实心点画大一圈。看图的只要知道「这里不是几个孔，是一个孔压接」。
 */
function openSplice(item: Board['splices'][number] | null): void {
  if (item === null) {
    spliceFocus.value = ''
    return
  }
  picked.value = null
  focusedId.value = ''
  sideFocus.value = ''
  issueFocus.value = null
  trace.value = null
  spliceFocus.value = item.id
  if (item.placed) focusOn(item.x, item.y)
}

/**
 * 看一处二级（及以下）分支点。
 *
 * 它没有断面账可算（主干断面只在横轴的分叉点上成立），所以不弹卡片：**只把视图搬过去、
 * 把那个环染成强调色**。缩到全图时那个环只有两三个像素，点不到也看不清，这一下就是
 * 为了让它「能点、能看清」。
 */
function openSide(item: Board['sideBranches'][number] | null): void {
  if (item === null) {
    sideFocus.value = ''
    return
  }
  picked.value = null
  focusedId.value = ''
  spliceFocus.value = ''
  issueFocus.value = null
  trace.value = null
  sideFocus.value = item.label
  focusOn(item.x, item.y)
}

function zoomAt(sx: number, sy: number, factor: number): void {
  const next = Math.min(Math.max(view.zoom * factor, 0.06), 8)
  const k = next / view.zoom
  view.panX = sx - (sx - view.panX) * k
  view.panY = sy - (sy - view.panY) * k
  view.zoom = next
  // 滚轮每格都触发一次，走合帧：一帧最多重画一次
  schedulePaint()
}

function zoomBy(factor: number): void {
  const element = canvas.value
  if (element === null) return
  zoomAt(element.clientWidth / 2, element.clientHeight / 2, factor)
}

function onWheel(event: WheelEvent): void {
  const element = canvas.value
  if (element === null) return
  const rect = element.getBoundingClientRect()
  zoomAt(event.clientX - rect.left, event.clientY - rect.top, event.deltaY < 0 ? 1.15 : 1 / 1.15)
}

/** 出图：按整张图的边界重画一张，不是截当前视口 —— 截屏会带上看缩放的位置。 */
async function exportPng(): Promise<void> {
  const data = board.value
  if (data === null || data.houses.length === 0) return
  const scale = 2
  const w = data.bounds.x2 - data.bounds.x1
  const h = data.bounds.y2 - data.bounds.y1
  const target = document.createElement('canvas')
  target.width = Math.max(1, Math.round(w * scale))
  target.height = Math.max(1, Math.round(h * scale))
  const ctx = target.getContext('2d')
  if (ctx === null) return
  /*
   * 导出永远是**浅色纸**：这张 PNG 是要贴进工艺文件、拿去打印的。
   * 屏幕上是深色纸只因为夜里看着不刺眼，那份文件不该跟着变。
   */
  ctx.fillStyle = paletteFor(false).sheet
  ctx.fillRect(0, 0, target.width, target.height)
  ctx.scale(scale, scale)
  ctx.translate(-data.bounds.x1, -data.bounds.y1)
  drawBoard(ctx, data, { zoom: scale, checked: checked.value, sideFocus: sideFocus.value, spliceFocus: spliceFocus.value, flagged: flagged.value, branchFocus: hoverBranch.value })
  const name =
    kind.value === 'branch' && branchId.value !== ''
      ? `线束图-分支-${branchId.value}.png`
      : kind.value === 'feature' && featureValue.value !== ''
        ? `线束图-功能-${featureValue.value}.png`
        : '线束图-总图.png'
  const url = target.toDataURL('image/png')
  try {
    const path = await saveDialog({
      defaultPath: name,
      filters: [{ name: 'PNG 图片', extensions: ['png'] }]
    })
    if (path === null || path === '') return
    const bytes = await exportBoardPng(url.slice(url.indexOf(',') + 1), path)
    toastOk(`已导出 ${Math.round(bytes / 1024)} KB：${path}`)
  } catch (err) {
    toastError(err, '导出 PNG')
  }
}

/**
 * 导出 SVG：矢量图，放大不糊。
 *
 * 和导出 PNG 走同一套 `drawBoard`，只是把绘制指令记成 SVG 路径和文字；
 * 出图范围是当前画板（总图 / 分支 / 功能视图），固定浅色纸。
 */
async function exportSvg(): Promise<void> {
  const data = board.value
  if (data === null || data.houses.length === 0) return
  const svg = boardToSvg(data, {
    zoom: 1,
    checked: checked.value,
    sideFocus: sideFocus.value,
    spliceFocus: spliceFocus.value,
    flagged: flagged.value,
    branchFocus: hoverBranch.value,
    linkStyle: linkStyle.value
  })
  const name =
    kind.value === 'branch' && branchId.value !== ''
      ? `线束图-分支-${branchId.value}.svg`
      : kind.value === 'feature' && featureValue.value !== ''
        ? `线束图-功能-${featureValue.value}.svg`
        : '线束图-总图.svg'
  try {
    const path = await saveDialog({
      defaultPath: name,
      filters: [{ name: 'SVG 矢量图', extensions: ['svg'] }]
    })
    if (path === null || path === '') return
    await writeTextFile(path, svg)
    toastOk(`已导出 SVG 矢量图（可无损放大）：${path}`)
  } catch (err) {
    toastError(err, '导出 SVG')
  }
}

/** 核对：把分支点标成已看过。**只改图上的一圈颜色，不写任何数据** —— 这一步是人在看，不是软件在下结论。 */
function confirmBranch(): void {
  const item = picked.value
  if (item === null) return
  const next = new Set(checked.value)
  if (next.has(item.id)) next.delete(item.id)
  else next.add(item.id)
  checked.value = next
  paint()
}

/** 拖拽 = 平移。这一版没有「拖块」这个手势，块的坐标还不落在任何地方。 */
let drag: { x: number; y: number } | null = null

function onDown(event: PointerEvent): void {
  drag = { x: event.clientX, y: event.clientY }
  const element = canvas.value
  if (element !== null) element.setPointerCapture(event.pointerId)
}

function worldAt(event: PointerEvent): { x: number; y: number } | null {
  const element = canvas.value
  if (element === null) return null
  const rect = element.getBoundingClientRect()
  return {
    x: (event.clientX - rect.left - view.panX) / view.zoom,
    y: (event.clientY - rect.top - view.panY) / view.zoom
  }
}

/** 分支点的命中容差按缩放放大：屏幕上至少留 7 像素，否则缩到 20% 就点不中了。 */
function branchTol(): number {
  return Math.max(8, 7 / view.zoom)
}

function onMove(event: PointerEvent): void {
  if (drag === null) {
    // 没在拖时只看悬停：分支点优先（它在主干的细线上，比护套小得多）
    const element = canvas.value
    if (element === null || board.value === null) return
    const at = worldAt(event)
    if (at === null) return
    if (hitFork(board.value, at.x, at.y, branchTol()) !== null) {
      hovered.value = null
      if (hoverBranch.value !== '') {
        hoverBranch.value = ''
        schedulePaint()
      }
      element.style.cursor = 'pointer'
      return
    }
    const near = hitBranch(board.value, at.x, at.y, branchTol())
    if (near !== null) {
      hovered.value = null
      if (hoverBranch.value !== near.id) {
        hoverBranch.value = near.id
        schedulePaint()
      }
      element.style.cursor = 'pointer'
      return
    }
    // 二级分支点的环更小，也在「能点」的名单里
    if (hitSideBranch(board.value, at.x, at.y, branchTol()) !== null) {
      hovered.value = null
      if (hoverBranch.value !== '') {
        hoverBranch.value = ''
        schedulePaint()
      }
      element.style.cursor = 'pointer'
      return
    }
    if (hitSplice(board.value, at.x, at.y, branchTol()) !== null) {
      hovered.value = null
      if (hoverBranch.value !== '') {
        hoverBranch.value = ''
        schedulePaint()
      }
      element.style.cursor = 'pointer'
      return
    }
    const hit = hitHouse(board.value, at.x, at.y)
    hovered.value = hit
    if (hoverBranch.value !== '') {
      hoverBranch.value = ''
      schedulePaint()
    }
    element.style.cursor = hit === null ? 'grab' : 'pointer'
    return
  }
  view.panX += event.clientX - drag.x
  view.panY += event.clientY - drag.y
  drag = { x: event.clientX, y: event.clientY }
  // 拖拽时 pointermove 一帧可能来好几次：合帧，一帧只重画一次
  schedulePaint()
}

function onUp(event: PointerEvent): void {
  const element = canvas.value
  if (element !== null && drag !== null) {
    // 按下没怎么动 = 点选，不是平移
    const moved = Math.abs(event.clientX - drag.x) > 2 || Math.abs(event.clientY - drag.y) > 2
    if (!moved && board.value !== null) {
      const at = worldAt(event)
      if (at !== null) {
        /*
         * 主干分叉里没画的那几支：点一下就切到「那一支的分支图」。
         * 总图只有一条横轴，画不下两路主干；但数据是全的，分支图就是这条子树的切片 ——
         * 所以这里不是「将就看一眼」，是真的能看到那一支的每一段和每一台。
         */
        const fork = hitFork(board.value, at.x, at.y, branchTol())
        if (fork !== null && fork.segments.length > 0) {
          kind.value = 'branch'
          branchId.value = fork.segments[0]
          picked.value = null
          focusedId.value = ''
          rebuild()
          return
        }
        const spot = hitBranch(board.value, at.x, at.y, branchTol())
        if (spot !== null) {
          openBranch(spot)
        } else if (hitSideBranch(board.value, at.x, at.y, branchTol()) !== null) {
          // 二级（及以下）分支点：只聚焦 + 染色，不弹卡片（它没有断面账）
          openSide(hitSideBranch(board.value, at.x, at.y, branchTol()))
        } else if (hitSplice(board.value, at.x, at.y, branchTol()) !== null) {
          // 并接点：同样只聚焦 + 把点画大，说明在清单里看「进几根出几根」
          openSplice(hitSplice(board.value, at.x, at.y, branchTol()))
        } else {
          const hit = hitHouse(board.value, at.x, at.y)
          picked.value = null
          focusedId.value = ''
          sideFocus.value = ''
          spliceFocus.value = ''
          if (hit !== null) emit('pick', hit.id)
        }
      }
    }
    element.releasePointerCapture(event.pointerId)
  }
  drag = null
}

let observer: ResizeObserver | null = null
/** 盯着 `document.documentElement` 的 `data-theme`：主题切了，图要重画。 */
let themeObserver: MutationObserver | null = null

/** 主题变了就同步一次（属性没变不动，免得每次观察回调都重画一遍）。 */
function syncTheme(): void {
  const next = document.documentElement.dataset.theme === 'dark'
  if (next === dark.value) return
  dark.value = next
  paint()
}

/**
 * 在主干上插入分支点：双击，或者右键（右键更稳 —— 双击在缩到 18% 时手一晃就变成
 * 两次点选）。两个手势走同一段代码。
 */
function splitAtPointer(event: MouseEvent): void {
  const element = canvas.value
  const data = board.value
  if (element === null || data === null) return
  const rect = element.getBoundingClientRect()
  const at = {
    x: (event.clientX - rect.left - view.panX) / view.zoom,
    y: (event.clientY - rect.top - view.panY) / view.zoom
  }
  // 容差按屏幕像素给（至少 10px）：缩到 18% 时主干只有一两个像素宽，写死世界坐标就点不中
  const hit = hitRun(data, at.x, at.y, Math.max(10, 10 / view.zoom))
  if (hit === null) return
  emit('split', { segmentId: hit.run.id, atMm: hit.at })
}

function onDblClick(event: MouseEvent): void {
  if (props.readonly) {
    fit()
    return
  }
  const data = board.value
  if (data === null) {
    fit()
    return
  }
  const element = canvas.value
  if (element === null) {
    fit()
    return
  }
  const rect = element.getBoundingClientRect()
  const at = {
    x: (event.clientX - rect.left - view.panX) / view.zoom,
    y: (event.clientY - rect.top - view.panY) / view.zoom
  }
  if (hitRun(data, at.x, at.y, Math.max(10, 10 / view.zoom)) === null) {
    fit()
    return
  }
  splitAtPointer(event)
}

function onContext(event: MouseEvent): void {
  if (props.readonly) return
  event.preventDefault()
  splitAtPointer(event)
}

onMounted(() => {
  syncTheme()
  syncSize()
  const element = canvas.value
  if (element !== null) {
    observer = new ResizeObserver(() => syncSize())
    observer.observe(element)
  }
  // 主题是 `document.documentElement` 上的一个属性（见 `stores/app.ts` 的 applyTheme）：
  // 它变了就得重画，canvas 里的像素不会自己跟着 CSS 变量走。
  themeObserver = new MutationObserver(() => syncTheme())
  themeObserver.observe(document.documentElement, { attributes: true, attributeFilter: ['data-theme'] })
  void load()
})

onBeforeUnmount(() => {
  if (rafId !== 0) {
    cancelAnimationFrame(rafId)
    rafId = 0
  }
  observer?.disconnect()
  observer = null
  themeObserver?.disconnect()
  themeObserver = null
})

watch(() => [props.harnessId, props.reloadKey], () => void load())
</script>

<template>
  <div class="board" :class="{ full }">
    <div class="bar">
      <div class="scope">
        <select v-model="kind" @change="onKind">
          <option value="all">总图</option>
          <option value="branch">分支</option>
          <option value="feature">功能</option>
        </select>
        <select v-if="kind === 'branch'" v-model="branchId" @change="rebuild()">
          <option value="" disabled>选一段分支</option>
          <option v-for="item in branchOptions" :key="item.id" :value="item.id">{{ item.label }}</option>
        </select>
        <select v-if="kind === 'feature'" v-model="featureValue" @change="rebuild()">
          <option value="" disabled>选一个功能 / 信号</option>
          <option v-for="item in featureOptions" :key="item" :value="item">{{ item }}</option>
        </select>
        <label
          v-if="kind === 'feature' && featureValue !== ''"
          class="only"
          title="勾上：整台都不沾这条信号的接插件连护套、吊线一起藏掉，只留这条回路；不勾：只淡孔线，结构全留"
        >
          <input v-model="onlyPath" type="checkbox" @change="rebuild()" />
          只看这条回路
        </label>
        <select
          v-if="board !== null && board.branches.length > 0"
          :value="picked?.id ?? (sideFocus === '' ? '' : `side:${sideFocus}`)"
          title="分支点清单（缩小时直接从这里挑）"
          @change="onPickBranch"
        >
          <option value="">分支点</option>
          <option v-for="item in board.branches" :key="item.id" :value="item.id">
            {{ item.short }} 分{{ item.own }}·过{{ item.along }}
          </option>
          <optgroup v-if="board.sideBranches.length > 0" label="二级分支">
            <option
              v-for="item in board.sideBranches"
              :key="`side-${item.label}`"
              :value="`side:${item.label}`"
            >
              {{ item.label }}{{ item.mm === null ? '' : ` ${item.mm}mm` }}
            </option>
          </optgroup>
        </select>
        <select
          v-model="linkStyle"
          title="分支点分线怎么画：折线（先横再竖，像山字）或斜线（从分支点直插汇总线，像扇子）"
          @change="paint()"
        >
          <option value="elbow">分线：折线</option>
          <option value="diagonal">分线：斜线</option>
        </select>
      </div>
      <span class="ctx">{{ summary }}</span>
      <div class="ops">
        <button type="button" class="btn" title="缩小" @click="zoomBy(1 / 1.2)">−</button>
        <span class="zval">{{ zoomText }}</span>
        <button type="button" class="btn" title="放大" @click="zoomBy(1.2)">＋</button>
        <button
          v-if="board !== null && board.branches.length > 0"
          type="button"
          class="btn wide"
          :class="{ on: listOpen }"
          :title="`分支点：${board.branches.length} 处`"
          @click="listOpen = !listOpen"
        >
          分支点 {{ board.branches.length }}
        </button>
        <button
          v-if="issues.length > 0"
          type="button"
          class="btn wide"
          :class="{ on: checkOpen, bad: errorCount > 0 }"
          :title="`电气校验：${errorCount} 处错、${issues.length - errorCount} 处提醒`"
          @click="checkOpen = !checkOpen"
        >
          校验 {{ issues.length }}
        </button>
        <button
          type="button"
          class="btn wide"
          :class="{ on: traceOpen || trace !== null }"
          title="走线追踪：选一根导线或一条信号，图上只亮它走过的束段和两端孔"
          @click="toggleTrace"
        >
          走线
        </button>
        <button type="button" class="btn wide" title="适应窗口" @click="fit">适应</button>
        <button type="button" class="btn wide" title="导出 PNG 位图（固定 2 倍，整张图）" :disabled="board === null || board.houses.length === 0" @click="exportPng">
          导出 PNG
        </button>
        <button type="button" class="btn wide" title="导出 SVG 矢量图：放大不糊，适合打印 / 贴工艺文件" :disabled="board === null || board.houses.length === 0" @click="exportSvg">
          导出 SVG
        </button>
        <button
          v-if="!standalone"
          type="button"
          class="btn wide"
          title="在单独一个窗口里打开这张图（可以拖到副屏，主窗口继续看数据）"
          @click="openInWindow"
        >
          独立窗口
        </button>
        <button type="button" class="btn wide" @click="toggleFull">{{ full ? '退出全屏' : '全屏' }}</button>
      </div>
    </div>
    <div class="stage" :class="{ 'trace-on': traceOpen }">
      <canvas
        ref="canvas"
        @wheel.prevent="onWheel"
        @pointerdown="onDown"
        @pointermove="onMove"
        @pointerup="onUp"
        @pointercancel="onUp"
        @dblclick="onDblClick"
        @contextmenu="onContext"
      />
      <div v-if="loading" class="mask">正在读线束…</div>
      <div v-else-if="board !== null && board.houses.length === 0" class="mask">
        {{ kind === 'branch' || kind === 'feature' ? '这个范围里没有可画的接插件' : '这条线束还没有接插件，先加接插件再来画' }}
      </div>
      <div v-if="listOpen && board !== null" class="branch-panel">
        <div class="bp-head">
          <b>分支点</b>
          <span class="em">{{ board.branches.length }} 处</span>
          <button type="button" class="x" title="关闭" @click="listOpen = false">×</button>
        </div>
        <p v-if="!readonly" class="bp-tip">在主干上右键（或双击）= 在这里插一个分支点</p>
        <p v-else class="bp-tip">只读视图 · 要改分支点请到线束清单的「走向」</p>
        <ul>
          <li
            v-for="item in board.branches"
            :key="item.id"
            :class="{ on: picked?.id === item.id, warn: item.level === 'warn' }"
            @click="openBranch(item)"
          >
            <span class="bp-name">{{ checked.has(item.id) ? '✓' : '' }}{{ item.short }}</span>
            <span class="bp-mm">{{ item.mm }}mm</span>
            <span class="bp-flow">分{{ item.own }} · 过{{ item.along }}</span>
            <span class="bp-dia">{{ item.diaMm === null ? '—' : `${item.diaMm.toFixed(1)}mm` }}</span>
          </li>
        </ul>
        <div v-if="board.sideBranches.length > 0" class="bp-head sub">
          <b>二级分支</b>
          <span class="em">{{ board.sideBranches.length }} 处</span>
        </div>
        <p v-if="board.sideBranches.length > 0" class="bp-tip">
          吊线接插件脚下再分出来的那一层：只有环、段长和母件，没有断面账
        </p>
        <ul v-if="board.sideBranches.length > 0">
          <li
            v-for="item in board.sideBranches"
            :key="`s-${item.label}`"
            :class="{ on: sideFocus === item.label }"
            @click="openSide(item)"
          >
            <span class="bp-name">{{ item.label }}</span>
            <span class="bp-mm">{{ item.mm ?? '—' }}mm</span>
            <span class="bp-flow">{{ nodeByConnector(item.parent) }}</span>
          </li>
        </ul>
        <div v-if="board.splices.length > 0" class="bp-head sub">
          <b>并接点</b>
          <span class="em">{{ board.splices.length }} 处</span>
        </div>
        <p v-if="board.splices.length > 0" class="bp-tip">
          几根线在这里压在一起：进得少、出得多，所以断面数字会多出来，不是算错
        </p>
        <ul v-if="board.splices.length > 0">
          <li
            v-for="item in board.splices"
            :key="`sp-${item.id}`"
            :title="item.name || item.id"
            @click="openSplice(item)"
          >
            <span class="bp-name">{{ item.name || item.id }}</span>
            <span class="bp-mm">{{ item.placed ? item.at : '定位不到' }}</span>
            <span class="bp-flow">{{ item.incoming }}→{{ item.outgoing }}</span>
            <span class="bp-dia">{{ item.gain > 0 ? `多 ${item.gain}` : '' }}</span>
          </li>
        </ul>
      </div>
      <div v-if="checkOpen" class="branch-panel check">
        <div class="bp-head">
          <b>校验</b>
          <span class="em">{{ errorCount }} 错 · {{ issues.length - errorCount }} 提醒</span>
          <button type="button" class="x" title="关闭" @click="checkOpen = false">×</button>
        </div>
        <p v-if="issues.length === 0" class="bp-tip">没有查出问题。孔位没填、配对件空着的项不在这里报。</p>
        <p v-else class="bp-tip">点一条 → 图上只挑出这条涉及的孔和它经过的束段，其余淡下去；再点一次取消</p>
        <ul v-if="issues.length > 0">
          <li
            v-for="(item, index) in issues"
            :key="`is-${index}`"
            :class="{ bad: item.level === 'error', on: isFocused(item) }"
            :title="item.detail"
            @click="focusIssue(item)"
          >
            <span class="bp-name"
              ><span v-if="item.family === 'manufacturing'" class="bp-tag">工艺</span>{{ item.level === 'error' ? '✕ ' : '! ' }}{{ item.title }}</span
            >
          </li>
        </ul>
      </div>
      <WireTracePanel
        v-if="traceOpen && board !== null"
        :wires="traceData.wires"
        :pin-sets="pinRows"
        :connectors="traceData.connectors"
        :splices="traceData.splices"
        :tree="tree"
        :active-key="trace?.key ?? ''"
        :dark="dark"
        @pick="onTracePick"
        @close="closeTrace"
      />
      <div v-if="picked !== null" class="spot">
        <div class="spot-head">
          <b>{{ picked.name }}</b>
          <span class="chip" :class="picked.level">
            {{ picked.level === 'warn' ? '断面不对' : picked.level === 'info' ? '可合并' : '断面闭合' }}
          </span>
          <button type="button" class="x" title="关闭" @click="picked = null">×</button>
        </div>
        <dl class="spot-body">
          <div><dt>距根</dt><dd>{{ picked.mm }} mm</dd></div>
          <div v-if="picked.diaMm !== null">
            <dt>束径</dt>
            <dd>{{ picked.diaMm.toFixed(1) }} mm <span class="em">截面算</span></dd>
          </div>
          <div><dt>进入</dt><dd>{{ picked.pass }} 根</dd></div>
          <div>
            <dt>分出</dt>
            <dd>{{ picked.own }} 根 <span class="em">{{ picked.devices.join(' / ') || '没挂设备' }}</span></dd>
          </div>
          <div><dt>继续</dt><dd>{{ picked.along }} 根</dd></div>
          <div v-if="picked.signals.length > 0">
            <dt>信号</dt>
            <dd class="em">{{ picked.signals.join(' / ') }}</dd>
          </div>
        </dl>
        <p v-if="picked.note !== ''" class="spot-note">{{ picked.note }}</p>
        <div class="spot-foot">
          <button type="button" class="btn" @click="confirmBranch">
            {{ checked.has(picked.id) ? '取消核对' : '标为已核对' }}
          </button>
        </div>
      </div>
    </div>
  </div>
</template>

<style scoped>
.board {
  height: 100%;
  min-height: 0;
  display: flex;
  flex-direction: column;
  flex: 1;
  background: var(--sheet-bg, #fbfcfd);
}

.board.full {
  position: fixed;
  inset: 0;
  z-index: 60;
  height: auto;
}

.bar {
  flex: 0 0 auto;
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 6px 8px;
  min-height: 36px;
  padding: 4px 12px;
  border-bottom: 1px solid var(--border, #d9dee5);
  background: var(--panel, #fff);
}

.scope {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 4px;
  min-width: 0;
}

.scope select {
  height: 24px;
  padding: 0 6px;
  border: 1px solid var(--border, #d9dee5);
  border-radius: 4px;
  background: var(--panel, #fff);
  color: var(--text, #1f2430);
  font: inherit;
  font-size: 12px;
  max-width: 150px;
}

.only {
  display: flex;
  align-items: center;
  gap: 4px;
  font-size: 12px;
  color: var(--muted, #6b7280);
  cursor: pointer;
  white-space: nowrap;
  user-select: none;
}

.only input {
  margin: 0;
  cursor: pointer;
}

.ctx {
  flex: 1 1 100px;
  font-size: 12px;
  color: var(--muted, #6b7280);
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.ops {
  margin-left: auto;
  flex: 0 0 auto;
  display: flex;
  align-items: center;
  gap: 4px;
}

.btn {
  height: 24px;
  min-width: 24px;
  padding: 0 6px;
  border: 1px solid var(--border, #d9dee5);
  border-radius: 4px;
  background: var(--panel, #fff);
  color: var(--text, #1f2430);
  font: inherit;
  font-size: 12px;
  cursor: pointer;
}

.btn:hover {
  border-color: var(--accent, #4a69bd);
  color: var(--accent, #4a69bd);
}

.btn:disabled {
  opacity: 0.45;
  cursor: default;
  border-color: var(--border, #d9dee5);
  color: var(--muted, #6b7280);
}

.btn.wide {
  padding: 0 10px;
}

.btn.on {
  border-color: var(--accent, #4a69bd);
  color: var(--accent, #4a69bd);
  background: var(--accent-soft, #eef2fb);
}

/*
 * 分支点面板。不是「树」也不是「图」，是这两者之间那张**账本**：
 * 哪几处、距根多少、分出几根、留下的束有多粗。
 * 缩到 18% 时图上环只有两三像素，人得先能在这儿看清有几处，再决定去图上核哪一处。
 */
.branch-panel {
  position: absolute;
  top: 12px;
  left: 12px;
  width: 268px;
  max-height: calc(100% - 24px);
  display: flex;
  flex-direction: column;
  border: 1px solid var(--border, #d9dee5);
  border-radius: 6px;
  background: var(--panel, #fff);
  box-shadow: 0 6px 20px var(--shadow, rgba(31, 36, 48, 0.12));
  font-size: 11.5px;
  overflow: hidden;
}

.bp-head {
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 7px 10px;
  border-bottom: 1px solid var(--border, #d9dee5);
}

.bp-head .em {
  color: var(--muted, #6b7280);
  font-size: 11px;
}

/* 「二级分支」这一节和上面的主干分支点分开：它不算断面账 */
.bp-head.sub {
  margin-top: 6px;
  border-top: 1px solid var(--border, #d9dee5);
}

.bp-head .x {
  margin-left: auto;
  width: 20px;
  height: 20px;
  border: 0;
  background: transparent;
  color: var(--muted, #6b7280);
  cursor: pointer;
  font-size: 14px;
}

.bp-tip {
  margin: 0;
  padding: 6px 10px;
  border-bottom: 1px solid var(--border, #d9dee5);
  color: var(--muted, #6b7280);
  font-size: 11px;
}

.branch-panel ul {
  margin: 0;
  padding: 4px 0;
  list-style: none;
  overflow-y: auto;
}

.branch-panel li {
  display: grid;
  grid-template-columns: 34px 1fr auto auto;
  align-items: center;
  gap: 6px;
  padding: 5px 10px;
  cursor: pointer;
  font-variant-numeric: tabular-nums;
}

.branch-panel li:hover {
  background: var(--row-hover, #f3f6fb);
}

.branch-panel li.on {
  background: var(--accent-soft, #eef2fb);
  box-shadow: inset 2px 0 0 var(--accent, #4a69bd);
}

.branch-panel li.warn {
  color: var(--danger, #d93b30);
}

/* 校验清单是「一句话一条」，不是四列表：单列 + 省略号，长标题不换行 */
.branch-panel.check li {
  grid-template-columns: 1fr;
}

.branch-panel.check li .bp-name {
  font-weight: 500;
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}

/* 工艺类提醒（压接根数、包扎这类「装得出来但装不好」）单独标一下：
   它和电气错的处理方式不一样 —— 电气错要改接线，工艺的改施工。 */
.bp-tag {
  display: inline-block;
  margin-right: 4px;
  padding: 0 3px;
  border-radius: 2px;
  background: rgba(140, 160, 190, 0.18);
  color: var(--muted, #6b7280);
  font-size: 9px;
  font-weight: 500;
  vertical-align: 1px;
}

.branch-panel li.bad {
  color: var(--danger, #d93b30);
}

.btn.bad {
  border-color: var(--danger, #d93b30);
  color: var(--danger, #d93b30);
}

.bp-name {
  font-weight: 600;
}

.bp-mm,
.bp-dia {
  color: var(--muted, #6b7280);
}

.bp-dia {
  text-align: right;
  min-width: 46px;
}

.zval {
  min-width: 40px;
  text-align: center;
  font-size: 11.5px;
  color: var(--muted, #6b7280);
  font-variant-numeric: tabular-nums;
}

.stage {
  position: relative;
  flex: 1;
  min-height: 0;
  background: var(--sheet-bg, #fbfcfd);
}

canvas {
  display: block;
  width: 100%;
  height: 100%;
  touch-action: none;
}

.mask {
  position: absolute;
  inset: 0;
  display: flex;
  align-items: center;
  justify-content: center;
  font-size: 13px;
  color: var(--muted, #6b7280);
  background: rgba(251, 252, 253, 0.86);
  pointer-events: none;
}

/* 走线面板打开时，右下角的断面卡往左让一让，别把面板压住 */
.stage.trace-on .spot {
  right: 324px;
}

/* 分支点卡片：点主干上的环弹出来，说的是这一点的断面账 */
.spot {
  position: absolute;
  right: 12px;
  bottom: 12px;
  width: 272px;
  padding: 10px 12px;
  border: 1px solid var(--border, #d9dee5);
  border-radius: 8px;
  background: var(--panel, #fff);
  box-shadow: 0 6px 18px var(--shadow, rgba(31, 36, 48, 0.1));
  font-size: 12px;
  color: var(--text, #1f2430);
}

.spot-head {
  display: flex;
  align-items: center;
  gap: 6px;
  margin-bottom: 8px;
}

.spot-head b {
  font-size: 12.5px;
}

.chip {
  padding: 1px 6px;
  border-radius: 9px;
  font-size: 11px;
  background: #eef2f8;
  color: #4a5568;
}

.chip.warn {
  background: #fdecea;
  color: #c62828;
}

.chip.info {
  background: #fff4e5;
  color: #e65100;
}

.spot-head .x {
  margin-left: auto;
  border: 0;
  background: none;
  font-size: 15px;
  line-height: 1;
  cursor: pointer;
  color: var(--muted, #6b7280);
}

.spot-body {
  margin: 0;
  display: grid;
  gap: 4px;
}

.spot-body > div {
  display: grid;
  grid-template-columns: 44px 1fr;
  gap: 6px;
  align-items: baseline;
}

dl dt {
  color: var(--muted, #6b7280);
  font-size: 11.5px;
}

dl dd {
  margin: 0;
  font-variant-numeric: tabular-nums;
}

.em {
  color: var(--muted, #6b7280);
}

.spot-note {
  margin: 8px 0 0;
  font-size: 11.5px;
  color: var(--danger, #c62828);
}

.spot-foot {
  margin-top: 8px;
  display: flex;
  justify-content: flex-end;
}

/*
 * 暗色主题里还剩下的几处「浅底」：芯片底、遮罩、面板阴影。
 * 别的都走 `--panel/--sheet-bg/--row-hover/--accent-soft/--danger` 这些变量了，
 * 只有这几块是**语义色**（好/提醒/出错），浅色纸上是淡底 + 深字，深色纸上必须反过来 ——
 * 淡底 #fdecea 放在 #1a1d22 上会亮得刺眼，而且和旁边的图不是一套。
 */
:root[data-theme='dark'] .chip {
  background: #2b3038;
  color: #c8d0dc;
}

:root[data-theme='dark'] .chip.warn {
  background: #3b2224;
  color: #ff9c98;
}

:root[data-theme='dark'] .chip.info {
  background: #3a2c1b;
  color: #ffbe7a;
}

:root[data-theme='dark'] .mask {
  background: rgba(22, 25, 30, 0.86);
  color: var(--muted, #9aa3b2);
}
</style>
