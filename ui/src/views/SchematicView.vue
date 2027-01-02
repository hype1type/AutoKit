<script setup lang="ts">
/**
 * 图纸工作台（原回路图）：电气图纸统一在这里看、在这里出。
 *
 * 三个板块（顶部切换）：
 * - 原理图：功能原理图 / A3 图纸（含标准横向、四区模块布局预设）/ 泳道（泳道 / 网络优先）/ 接线图；
 * - 线束图：公共画板内核重构的线束图（总图 / 分支 / 功能、走线追踪、导出），
 *   结构编辑（加节点 / 插入分支点 / 改上级 / 改段长）也在这里做；
 * - 出图：图纸文档（图纸 + 孔位表 + 物料 + 件图）预览，勾选块并导出单文件 HTML。
 *
 * 原理图页视图只读；线束图里的结构编辑会写回走向树（仍走 saveHarnessTree）。
 */
import { computed, onBeforeUnmount, onMounted, ref, watch } from 'vue'
import { ElMessageBox } from 'element-plus'
import { Refresh } from '@element-plus/icons-vue'

import {
  harnessLogicalWires,
  harnessPower,
  harnessProject,
  harnessWires,
  listDevices,
  listHarness,
  loadHarness,
  type DeviceRow,
  type HarnessDoc,
  type HarnessRow,
  type LogicalWireRow,
  type PowerDoc,
  type WireDoc
} from '../api/harness'
import { openSchematicWindow, type SchematicWindowMode } from '../api/boardWindow'
import { listCustomSymbols } from '../api/symbols'
import {
  harnessSchematic,
  harnessSchematicLayout,
  saveSchematicLayout,
  type SchematicBoardLayout,
  type SchematicDoc
} from '../api/schematic'
import BoardCanvas from '../components/harness/BoardCanvas.vue'
import HigIcon from '../components/common/HigIcon.vue'
import DrawerPinButton from '../components/common/DrawerPinButton.vue'
import DrawingMetaDialog from '../components/common/DrawingMetaDialog.vue'
import HarnessSheet from '../components/harness/HarnessSheet.vue'
import ConnectorDirectory from '../components/schematic/ConnectorDirectory.vue'
import DeviceCircuitView from '../components/schematic/DeviceCircuitView.vue'
import FunctionalSchematicView from '../components/schematic/FunctionalSchematicView.vue'
import SchematicBoardWorkbench from '../components/schematic/SchematicBoardWorkbench.vue'
import SchematicEditorWorkbench from '../components/schematic-editor/SchematicEditorWorkbench.vue'
import SchematicCanvas from '../components/schematic/SchematicCanvas.vue'
import SchematicInspector from '../components/schematic/SchematicInspector.vue'
import SchematicSearch from '../components/schematic/SchematicSearch.vue'
import PdfReaderWorkbench from '../components/pdf-reader/PdfReaderWorkbench.vue'
import { useMcpRefresh } from '../composables/useMcpRefresh'
import { useAppStore } from '../stores/app'
import { toastError, toastOk } from '../ui/feedback'
import { buildBoardModel, type BoardModel, type SheetLayoutPreset } from '../ui/schematicBoard'
import { buildElectricalModel, type ElectricalModel } from '../ui/electricalModel'
import {
  buildPhysicalPathGraph,
  deriveLogicalWirePaths,
  type LogicalWirePath
} from '../ui/logicalWirePath'
import { buildSchematicProjection } from '../ui/schematicProjection'
import { resolveDrawingMeta } from '../ui/drawingSheet'
import { VIEW_SCOPE_NOTES } from '../ui/schematicBoardCopy'
import type { SchematicEditTarget, SchematicFilters, SchematicSelection } from '../ui/schematic'
import { buildSchematicSearchIndex, type SearchEntry } from '../ui/schematicSearch'
import { BUILTIN_SYMBOLS, mergeSymbols } from '../ui/symbolLibrary'
import { clearLeaveGuard, setLeaveGuard } from '../ui/leaveGuard'
import { isAndroidClient } from '../ui/platform'
import type { ToolbarAction } from '../ui/toolbarActions'

type ViewMode = 'device' | 'functional' | 'sheet' | 'lanes' | 'draw'
type InitialViewMode = ViewMode | 'wire' | 'blocks'
type Section = 'schematic' | 'wire' | 'harness' | 'export' | 'reader'

const props = withDefaults(
  defineProps<{
    initialMode?: InitialViewMode
    /** 原理图独立窗口：用主窗口传来的当前线束启动（不自动选第一条）。 */
    initialHarness?: string
    /** 本页已经跑在独立窗口里：隐藏「独立窗口」按钮，避免自己再开自己。 */
    standalone?: boolean
    /** 独立窗口重新获得焦点时 +1：只重读当前视图数据，不重置缩放。 */
    reloadKey?: number
  }>(),
  { initialMode: 'device', initialHarness: '', standalone: false, reloadKey: 0 }
)

const app = useAppStore()
/** Android 单窗口：没有 multiWindow 能力时不显示 / 不执行独立窗口入口。 */
const allowMultiWindow = computed(() => app.capabilities?.multiWindow !== false)

const sections: { id: Section; label: string; title: string }[] = [
  { id: 'schematic', label: '原理图', title: '原理图：器件原理图 / 功能接口级 / 整束 A3 图纸 / 泳道' },
  { id: 'wire', label: '接线图', title: '接线图：按单只接插件查看孔位 / 线号 / 去向' },
  { id: 'harness', label: '线束图', title: '线束图：总图 / 分支 / 功能、走线追踪与结构编辑' },
  { id: 'reader', label: '读图', title: '读图：导入矢量 PDF，读取 SHX 批注并按分类定位高亮' },
  { id: 'export', label: '出图', title: '出图：图纸文档预览、勾选块、导出单文件 HTML' }
]
/** 安卓 WebView 的 iframe 预览（srcdoc）渲染不出左侧图纸，内嵌文档的孔位表 / 物料清单页签也点不动：
 * 整个「出图」板块在安卓直接屏蔽，桌面端原样保留。 */
const android = isAndroidClient()
const visibleSections = computed(() =>
  android ? sections.filter((item) => item.id !== 'export') : sections
)

const modes: { id: ViewMode; label: string; title: string }[] = [
  { id: 'device', label: '器件原理图', title: '器件级原理图：电源 / 保险丝 / 开关 / 继电器 / 负载按功能端口连通，并显示器件内部导通规则' },
  { id: 'functional', label: '功能接口图', title: '功能接口级原理图：按网络分页，元件只画到端口 / 网络标号，不画器件内部电路' },
  { id: 'sheet', label: 'A3 图纸', title: '整束电气原理图 · A3 图纸工作台（含四区模块布局预设）' },
  { id: 'lanes', label: '泳道', title: '整束电气原理图 · 泳道 / 网络优先' },
  { id: 'draw', label: '绘制', title: '原理图绘制模式：手工放置符号、连线、推导网络并回写器件与逻辑导线' }
]

const startWire = props.initialMode === 'wire'
const section = ref<Section>(startWire ? 'wire' : 'schematic')
const mode = ref<ViewMode>(
  props.initialMode === 'draw'
    ? 'draw'
    : props.initialMode === 'sheet' || props.initialMode === 'lanes' || props.initialMode === 'blocks'
    ? props.initialMode === 'blocks'
      ? 'sheet'
      : props.initialMode
    : props.initialMode === 'functional'
      ? 'functional'
      : 'device'
)
const initialSheetPreset = ref<SheetLayoutPreset>(props.initialMode === 'blocks' ? 'blocks' : 'standard')
const harnesses = ref<HarnessRow[]>([])
const harnessId = ref('')
let committedHarnessId = ''
const doc = ref<SchematicDoc | null>(null)
/** 图纸属性来源：整束 meta（标题栏 / 修订记录）。 */
const boardDoc = ref<HarnessDoc | null>(null)
const metaOpen = ref(false)
const boardKind = computed(() => {
  if (mode.value === 'device') return '线束器件原理图'
  if (mode.value === 'functional') return '线束功能原理图（分页）'
  if (mode.value === 'lanes') return '线束电气原理图（泳道）'
  if (mode.value === 'draw') return '原理图绘制（手绘 A3）'
  return '线束电气原理图（A3 图纸）'
})
const drawingMeta = computed(() => resolveDrawingMeta(boardDoc.value ?? {}, boardKind.value))
const connectorId = ref('')
/** 接线图两侧信息栏：非全屏时也能独立折叠，把宽度让给画布。 */
const wireLeftOpen = ref(true)
const wireRightOpen = ref(true)
/** 安卓平板（方案 B）：接线图左右栏改为浮层抽屉，这里记录当前打开的抽屉；空串表示都收起。 */
const androidDrawer = ref<'left' | 'right' | ''>('')
/** 安卓抽屉置顶：置顶后点画布遮罩或选接插件不再自动收起。 */
const androidDrawerPinned = ref(false)
/** 安卓平板：顶栏只保留一级页签与常用动作，其余动作走「更多」底部面板。 */
const androidMoreOpen = ref(false)
const selection = ref<SchematicSelection>(null)
const filters = ref<SchematicFilters>({ query: '', issueOnly: false, kind: '' })
const history = ref<{ connectorId: string; code: string }[]>([])
const busy = ref(false)
const searchEntries = ref<SearchEntry[]>([])
let indexSeq = 0
// 接线图逻辑投影的数据源：与全束搜索分开加载，失败不影响主图。
const wireHarness = ref<HarnessDoc | null>(null)
const wireDevices = ref<DeviceRow[]>([])
const wirePower = ref<PowerDoc | null>(null)
const wireLogicalWires = ref<LogicalWireRow[]>([])
const wireLogicalPaths = ref<LogicalWirePath[]>([])
const wireProjectionLoaded = ref(false)
/** 投影基础数据是否成功读过（器件 / 供电主数据）；失败时不拿空数组把绑定误报成悬空。 */
const wireProjectionOk = ref(false)
let projectionSeq = 0

// 整束原理图（A3 图纸含四区模块预设 / 泳道共用；泳道里再切网络优先）
const board = ref<BoardModel | null>(null)
const electrical = ref<ElectricalModel | null>(null)
const boardLayout = ref<SchematicBoardLayout>({ sheet: {}, blocks: {}, lanes: {} })
const boardBusy = ref(false)
const boardKey = ref(0)
const layoutSaving = ref(false)
const boardDirty = ref(false)
/** 绘制模式未保存改动；由子工作台通过 dirty-change 回传。 */
const editorDirty = ref(false)
const editorKey = ref(0)
let boardSeq = 0

function isBoardMode(value: ViewMode): value is 'sheet' | 'lanes' {
  return value === 'sheet' || value === 'lanes'
}
async function confirmDiscardEditor(
  message = '原理图绘制有未保存的改动，离开后这些改动会丢失。'
): Promise<boolean> {
  if (!editorDirty.value) return true
  try {
    await ElMessageBox.confirm(message, '未保存的图纸', {
      confirmButtonText: '放弃改动并离开',
      cancelButtonText: '留在这里',
      type: 'warning'
    })
    editorDirty.value = false
    return true
  } catch {
    return false
  }
}
/** A3 / 泳道工作台只吃这两种视图；器件原理图 / 功能接口图不是画板模式。 */
const boardView = computed<'sheet' | 'lanes'>(() => (mode.value === 'lanes' ? 'lanes' : 'sheet'))
async function confirmDiscardBoard(
  message = '原理图版面有未保存的改动，离开后这些改动会丢失。'
): Promise<boolean> {
  if (!boardDirty.value) return true
  try {
    await ElMessageBox.confirm(message, '未保存的版面', {
      confirmButtonText: '放弃改动并离开',
      cancelButtonText: '留在这里',
      type: 'warning'
    })
    return true
  } catch {
    return false
  }
}

// 线束图 / 出图：各自按当前线束读盘，刷新时用计数戳让子组件重读
const harnessBoardKey = ref(0)
const exportKey = ref(0)

const loading = computed(() => {
  if (section.value === 'wire') return busy.value
  if (section.value !== 'schematic') return false
  return boardBusy.value
})
const currentHarness = computed(() => harnesses.value.find((item) => item.id === harnessId.value) ?? null)
const harnessTitle = computed(() => {
  const row = currentHarness.value
  return row ? `${row.code} ${row.name}`.trim() : ''
})
const wireProjection = computed(() => {
  if (section.value !== 'wire' || !doc.value || !wireProjectionOk.value) return null
  return buildSchematicProjection({
    harnessId: harnessId.value,
    connectorId: doc.value.connector,
    harness: wireHarness.value,
    devices: wireDevices.value,
    power: wirePower.value,
    logicalWires: wireLogicalWires.value,
    logicalPaths: wireLogicalPaths.value
  })
})
const scopeNote = computed(() => {
  if (section.value === 'reader') {
    return '读图：只读解析矢量 PDF 的 SHX 批注，自动裁掉空白；左侧按规则链分类（先命中先归类），右侧展示端子代号解析与位置'
  }
  if (section.value === 'wire') {
    return VIEW_SCOPE_NOTES.wire
  }
  if (section.value === 'schematic' && mode.value === 'device') {
    return '器件级原理图：电源 / 保险丝 / 开关 / 继电器 / 负载按功能端口并网，并显示器件内部导通规则；端口未绑定孔位或悬空会在卡片和右侧提示'
  }
  if (section.value === 'schematic' && mode.value === 'functional') {
    return '功能接口级原理图：按网络分页，只表达端口 / 网络连接，不画器件内部电路；物理分支与段长看「线束图」，单插头孔位接线看「接线图」'
  }
  if (section.value === 'schematic' && mode.value === 'draw') {
    return '原理图绘制模式：手工放置符号、连线 / 连接点、加网络标签，结构检查后预览并回写器件与显式逻辑导线；第一版不生成物理线束数据'
  }
  return VIEW_SCOPE_NOTES[section.value]
})
const hintText = computed(() => {
  if (section.value === 'reader') {
    return '只读读图 · 导入矢量 PDF，按 SHX 批注定位；点击左侧条目跳转并高亮，同名多处可切换'
  }
  if (section.value === 'harness') {
    return '线束图 · 拖动节点只改版面（连线实时重算）；加节点 / 插入分支点 / 改上级 / 改段长改走向树，保存后生效'
  }
  if (section.value === 'export') {
    return '以已保存数据为准 · 勾选要包含的图纸块，导出单文件 HTML'
  }
  if (section.value === 'wire') {
    return '只读视图 · 单只接插件的孔位 / 线号 / 去向，改线请回导线表'
  }
  if (mode.value === 'device') {
    return '只读视图 · 器件功能端口并网：电源 / 保险丝 / 开关 / 继电器 / 负载按端口连线，点网络标号高亮相关连接'
  }
  if (mode.value === 'draw') {
    return '编辑视图 · 点引脚连线，R 旋转 / M 镜像 / Delete 删除 / Ctrl+Z 撤销 / Ctrl+S 保存'
  }
  return mode.value === 'functional'
    ? '只读视图 · 功能接口级分页（电源 / 搭铁 / 功能模块 / 针脚表），点网络标号高亮、点 →Pn 跳页'
    : '只读视图 · 整束原理图由导线 / 孔位 / 电源数据自动生成'
})

function freshFilters(): SchematicFilters {
  return { query: '', issueOnly: false, kind: '' }
}

/** 安卓平板顶栏「更多」：把返回、独立窗口、刷新等低频动作收进底部面板。 */
const androidMoreActions = computed<ToolbarAction[]>(() => {
  if (section.value === 'reader') return []
  const list: ToolbarAction[] = [
    {
      key: 'refresh',
      label: loading.value ? '刷新中…' : '刷新当前图',
      disabled: loading.value,
      run: () => void refresh()
    }
  ]
  if (section.value === 'wire' && history.value.length > 0) {
    list.unshift({
      key: 'back',
      label: `返回 ${history.value[history.value.length - 1]?.code || '上一个接插件'}`,
      run: () => back()
    })
  }
  if (
    (section.value === 'schematic' || section.value === 'wire') &&
    !(section.value === 'schematic' && mode.value === 'draw') &&
    !props.standalone &&
    allowMultiWindow.value
  ) {
    list.push({ key: 'window', label: '独立窗口', run: () => void openInWindow() })
  }
  return list
})

/** 安卓平板：接线图左 / 右抽屉互斥，点同一按钮再收起；置顶后只能通过关闭按钮收起。 */
function toggleAndroidDrawer(side: 'left' | 'right'): void {
  if (androidDrawer.value === side) {
    closeAndroidDrawer(true)
    return
  }
  androidDrawer.value = side
  androidDrawerPinned.value = false
}

function closeAndroidDrawer(force = false): void {
  if (!force && androidDrawerPinned.value) return
  androidDrawer.value = ''
  androidDrawerPinned.value = false
}

/** 顶栏右上角三点菜单：执行后立即收起浮层。 */
function runAndroidMore(action: ToolbarAction): void {
  androidMoreOpen.value = false
  action.run()
}

/** 读整条线束的接插件 / 孔位 / 导线，拼出全束搜索索引。失败就空索引，不挡图。 */
async function loadIndex(id: string): Promise<void> {
  const seq = ++indexSeq
  if (!id) {
    searchEntries.value = []
    wireHarness.value = null
    return
  }
  try {
    const [harnessDoc, wireDoc] = await Promise.all([loadHarness(id), harnessWires(id)])
    if (seq !== indexSeq) return
    wireHarness.value = harnessDoc
    searchEntries.value = buildSchematicSearchIndex({
      connectors: harnessDoc.connectors,
      pins: harnessDoc.pins,
      wires: wireDoc.wires,
      splices: wireDoc.splices
    })
  } catch {
    if (seq === indexSeq) {
      searchEntries.value = []
      wireHarness.value = null
    }
  }
}

/**
 * 读逻辑投影所需的只读数据：器件、电源主数据、显式逻辑导线，以及全束物理图。
 * 主图（harnessSchematic）不依赖这里；读不全时只关掉路径投影，不把残缺图当成「仅逻辑连接」。
 */
async function loadWireProjection(id: string): Promise<void> {
  const seq = ++projectionSeq
  wireProjectionLoaded.value = true
  wireProjectionOk.value = false
  if (!id) {
    wireDevices.value = []
    wirePower.value = null
    wireLogicalWires.value = []
    wireLogicalPaths.value = []
    return
  }
  try {
    // 各数据源失败用 null 表示（和「合法为空数组」区分）：读不到时不拿空图硬推
    // 「仅逻辑连接」，只保留已经能确认的孔位绑定小标。
    const [devices, power, logicalWires, harnessRows] = await Promise.all([
      listDevices(),
      harnessPower().catch(() => null),
      harnessLogicalWires().catch(() => null),
      listHarness().catch(() => null)
    ])
    if (seq !== projectionSeq) return
    wireDevices.value = devices
    wirePower.value = power
    wireLogicalWires.value = logicalWires ?? []
    wireLogicalPaths.value = []
    wireProjectionOk.value = true
    if (power === null || logicalWires === null || harnessRows === null) return
    if (logicalWires.length === 0) return
    const loaded = await Promise.all(
      harnessRows.map(async (row): Promise<{ harness: HarnessDoc; wires: WireDoc } | null> => {
        try {
          const [harness, wires] = await Promise.all([loadHarness(row.id), harnessWires(row.id)])
          return { harness, wires }
        } catch {
          return null
        }
      })
    )
    if (seq !== projectionSeq) return
    if (loaded.some((item) => item === null)) return
    const harnesses = loaded.filter((item): item is { harness: HarnessDoc; wires: WireDoc } => item !== null)
    const graph = buildPhysicalPathGraph({ devices, harnesses, power })
    wireLogicalPaths.value = deriveLogicalWirePaths(logicalWires, graph)
  } catch {
    if (seq !== projectionSeq) return
    wireDevices.value = []
    wirePower.value = null
    wireLogicalWires.value = []
    wireLogicalPaths.value = []
    wireProjectionOk.value = false
  }
}

async function load(
  id: string,
  connector = '',
  opts: { keepHistory?: boolean; preserve?: boolean; selection?: SchematicSelection } = {}
): Promise<void> {
  if (!id) {
    doc.value = null
    return
  }
  busy.value = true
  try {
    const res = await harnessSchematic(id, connector)
    doc.value = res
    connectorId.value = res.connector
    if (!opts.preserve) {
      selection.value = opts.selection ?? null
      filters.value = freshFilters()
    }
  } catch (error) {
    toastError(error, '读接线图失败')
    if (opts.keepHistory && history.value.length > 0) history.value.pop()
  } finally {
    busy.value = false
  }
}

/** 读整束原理图数据 + 版面；同一份线束 / 导线顺带刷新全束搜索索引，不重复加载。 */
async function loadBoard(id: string): Promise<void> {
  const seq = ++boardSeq
  if (!id) {
    board.value = null
    return
  }
  boardBusy.value = true
  try {
    const [harnessDoc, wireDoc, power, devices, saved, customSymbols, wires] = await Promise.all([
      loadHarness(id),
      harnessWires(id),
      harnessPower(),
      listDevices(),
      harnessSchematicLayout(id),
      listCustomSymbols().catch(() => []),
      harnessLogicalWires().catch(() => [])
    ])
    if (seq !== boardSeq) return
    searchEntries.value = buildSchematicSearchIndex({
      connectors: harnessDoc.connectors,
      pins: harnessDoc.pins,
      wires: wireDoc.wires,
      splices: wireDoc.splices
    })
    const symbols = mergeSymbols(BUILTIN_SYMBOLS, customSymbols)
    const model = buildElectricalModel({ harness: harnessDoc, wires: wireDoc, power, devices, logicalWires: wires })
    electrical.value = model
    board.value = buildBoardModel({ harness: harnessDoc, wires: wireDoc, power, devices, symbols, electrical: model })
    boardDoc.value = harnessDoc
    boardLayout.value = {
      sheet: saved?.sheet && typeof saved.sheet === 'object' ? saved.sheet : {},
      blocks: saved?.blocks && typeof saved.blocks === 'object' ? saved.blocks : {},
      lanes: saved?.lanes && typeof saved.lanes === 'object' ? saved.lanes : {}
    }
    boardKey.value++
  } catch (error) {
    if (seq === boardSeq) {
      board.value = null
      electrical.value = null
    }
    toastError(error, '读原理图数据失败')
  } finally {
    if (seq === boardSeq) boardBusy.value = false
  }
}

function loadCurrent(id: string): void {
  if (!id) return
  if (section.value === 'wire') {
    void loadIndex(id)
    void loadWireProjection(id)
    void load(id)
  } else if (section.value === 'schematic') {
    void loadBoard(id)
  }
}

async function boot(): Promise<void> {
  try {
    harnesses.value = await listHarness()
  } catch (error) {
    toastError(error, '读线束清单失败')
    return
  }
  if (!harnesses.value.length) return
  const wanted = harnesses.value.find((item) => item.id === props.initialHarness)
  harnessId.value = wanted?.id ?? harnesses.value[0].id
  committedHarnessId = harnessId.value
  loadCurrent(harnessId.value)
}

/**
 * 在单独窗口里打开当前原理图（可拖到副屏，主窗口继续填导线 / 孔位表）。
 * 项目 id 必须显式传过去：独立窗口是新的 JS 上下文，当前项目带不过去。
 */
async function openInWindow(): Promise<void> {
  if (props.standalone || !allowMultiWindow.value) return
  if (section.value === 'schematic' && mode.value === 'draw') {
    toastError('原理图绘制模式暂不支持独立窗口，先切到 A3 图纸再开独立窗口', '打开原理图窗口')
    return
  }
  const project = harnessProject()
  if (project === '') {
    toastError('还没有选中项目：先在标题栏选一个项目', '打开原理图窗口')
    return
  }
  if (!harnessId.value) {
    toastError('先选一条线束', '打开原理图窗口')
    return
  }
  try {
    await openSchematicWindow(
      project,
      harnessId.value,
      harnessTitle.value,
      (section.value === 'wire' ? 'wire' : mode.value) as SchematicWindowMode
    )
  } catch (err) {
    toastError(err, '打开原理图窗口')
  }
}

/** 当前板块需要的数据没读过才补读（在线束图 / 出图之间来回切不重读）。 */
function ensureSchematic(): void {
  const id = harnessId.value
  if (!id) return
  if (section.value === 'wire') {
    if (!doc.value) void load(id)
    if (!searchEntries.value.length) void loadIndex(id)
    if (!wireProjectionLoaded.value) void loadWireProjection(id)
  } else if (section.value === 'schematic' && mode.value !== 'draw' && !board.value) {
    void loadBoard(id)
  }
}

/** 画板全屏开关（原理图 / 接线图的画板工具栏按钮都走这里）。 */
function toggleBoardFullscreen(): void {
  app.setBoardFullscreen(!app.boardFullscreen)
}

/** 切换板块：当前线束不变；切到原理图 / 接线图时按需补读，线束图 / 出图由子组件按 harnessId 自己读。 */
async function setSection(next: Section): Promise<void> {
  if (section.value === next) return
  if (android && next === 'export') return
  // 换板块一定退出全屏（页头隐藏时切不过去，程序化跳转也不能把全屏状态带到别的板块）
  app.setBoardFullscreen(false)
  if (section.value === 'schematic' && isBoardMode(mode.value) && boardDirty.value) {
    if (!(await confirmDiscardBoard())) return
    boardDirty.value = false
  }
  if (section.value === 'schematic' && mode.value === 'draw' && editorDirty.value) {
    if (!(await confirmDiscardEditor())) return
  }
  section.value = next
  androidDrawer.value = ''
  androidDrawerPinned.value = false
  androidMoreOpen.value = false
  if (next === 'schematic' || next === 'wire') ensureSchematic()
}

/** 切换原理图子视图：当前视图数据没读过才补读，重复切换不重读。 */
async function setMode(next: ViewMode): Promise<void> {
  if (mode.value === next) return
  app.setBoardFullscreen(false)
  const leavingBoard = isBoardMode(mode.value) && !isBoardMode(next)
  if (leavingBoard && boardDirty.value) {
    if (!(await confirmDiscardBoard())) return
    boardDirty.value = false
  }
  if (mode.value === 'draw' && next !== 'draw' && editorDirty.value) {
    if (!(await confirmDiscardEditor())) return
  }
  mode.value = next
  androidDrawer.value = ''
  androidDrawerPinned.value = false
  ensureSchematic()
}

/** 换线束：清空下钻栈与原理图缓存；当前板块按需重读（子组件监听 harnessId）。 */
async function onHarness(id: string): Promise<void> {
  if (id === committedHarnessId) return
  if (section.value === 'schematic' && isBoardMode(mode.value) && boardDirty.value) {
    if (!(await confirmDiscardBoard())) {
      harnessId.value = committedHarnessId
      return
    }
    boardDirty.value = false
  }
  committedHarnessId = id
  harnessId.value = id
  history.value = []
  androidDrawer.value = ''
  androidDrawerPinned.value = false
  doc.value = null
  board.value = null
  electrical.value = null
  wireHarness.value = null
  wireDevices.value = []
  wirePower.value = null
  wireLogicalWires.value = []
  wireLogicalPaths.value = []
  wireProjectionLoaded.value = false
  wireProjectionOk.value = false
  loadCurrent(id)
}

/** 左侧目录点选接插件：直接切，不记返回栈；抽屉置顶时保持展开。 */
function pickConnector(id: string): void {
  closeAndroidDrawer()
  if (!doc.value || id === doc.value.connector || busy.value) return
  history.value = []
  void load(harnessId.value, id)
}

/** 对端 / 并接点分支下钻：把当前接插件压栈，返回时回到这里。 */
function drill(connectorIdTarget: string): void {
  if (android) closeAndroidDrawer()
  const current = doc.value
  if (!current || busy.value || connectorIdTarget === current.connector) return
  if (!current.outline.some((item) => item.id === connectorIdTarget)) return
  history.value.push({ connectorId: current.connector, code: current.code })
  void load(harnessId.value, connectorIdTarget, { keepHistory: true })
}

/** 返回上一个接插件（下钻栈为空时按钮不显示）。 */
function back(): void {
  const prev = history.value.pop()
  if (!prev || busy.value) return
  void load(harnessId.value, prev.connectorId, { keepHistory: true })
}

async function reloadCurrent(): Promise<void> {
  if (section.value === 'reader') return
  if (section.value === 'harness') {
    if (harnessId.value) harnessBoardKey.value += 1
    return
  }
  if (section.value === 'export') {
    if (harnessId.value) exportKey.value += 1
    return
  }
  if (section.value === 'wire') {
    void loadIndex(harnessId.value)
    void loadWireProjection(harnessId.value)
    void load(harnessId.value, connectorId.value, { keepHistory: true, preserve: true })
  } else if (section.value === 'schematic' && mode.value === 'draw') {
    editorKey.value += 1
  } else {
    void loadBoard(harnessId.value)
  }
}

async function refresh(): Promise<void> {
  if (section.value === 'schematic' && isBoardMode(mode.value) && boardDirty.value) {
    const ok = await confirmDiscardBoard('刷新会重新读取已保存的版面，未保存的版面改动会丢失。')
    if (!ok) return
    boardDirty.value = false
  }
  if (section.value === 'schematic' && mode.value === 'draw' && editorDirty.value) {
    const ok = await confirmDiscardEditor('刷新会重新读取已保存的图纸，未保存的改动会丢失。')
    if (!ok) return
  }
  await reloadCurrent()
}

/** 当前这张图能不能直接选中这个对象（能就别重读）。 */
function canSelectHere(entry: SearchEntry): boolean {
  const current = doc.value
  if (current === null) return false
  const sel = entry.selection
  if (sel === null) return entry.connectorId === current.connector
  if (sel.kind === 'wire') return current.rows.some((row) => row.wire.id === sel.id)
  if (sel.kind === 'pin') return entry.connectorId === current.connector
  if (sel.kind === 'splice') return current.rows.some((row) => row.farNode?.id === sel.id)
  return false
}

/** 全束搜索结果 → 切到对应接插件并选中对象；跨接插件时压返回栈。 */
async function onSearchPick(entry: SearchEntry): Promise<void> {
  const current = doc.value
  if (current !== null && canSelectHere(entry)) {
    filters.value = freshFilters()
    selection.value = entry.selection
    return
  }
  if (busy.value) return
  if (current !== null) history.value.push({ connectorId: current.connector, code: current.code })
  await load(harnessId.value, entry.connectorId, { keepHistory: true, selection: entry.selection })
}

function onSelect(sel: SchematicSelection): void {
  selection.value = sel
  // 安卓平板：画布上点中导线 / 孔位后直接把右侧信息抽屉呼出来，省一次边缘按钮点击
  if (android && section.value === 'wire' && sel && androidDrawer.value !== 'left') {
    androidDrawer.value = 'right'
  }
}

/**
 * 「去导线 / 孔位表 / 接插件属性修改」：
 * 导线表已搬到电气「导线」模块的物理导线页签；孔位 / 接插件仍回线束清单。
 */
function navigateEdit(target: SchematicEditTarget): void {
  if (target.tab === 'logical') {
    void app.requestNav({ tool: 'wires', harnessId: harnessId.value, tab: 'logical' })
    return
  }
  if (target.tab === 'wires') {
    void app.requestNav({
      tool: 'wires',
      harnessId: harnessId.value,
      tab: 'wires',
      wireId: target.wireId
    })
    return
  }
  void app.requestNav({
    tool: 'harness',
    harnessId: harnessId.value,
    connector: target.connectorId,
    tab: target.tab
  })
}

/** 器件原理图里点配电盒卡片：跳到电源分配页并过滤到那只盒体。 */
function openPowerBox(boxId: string): void {
  if (!boxId) return
  void app.requestNav({ tool: 'power', boxId })
}

/** 显式逻辑导线在独立模块维护，这里只负责跳转。 */
function openLogicalWires(): void {
  void app.requestNav({ tool: 'wires', tab: 'logical' })
}

async function onSaveLayout(layout: SchematicBoardLayout): Promise<void> {
  if (!harnessId.value) return
  layoutSaving.value = true
  try {
    const saved = await saveSchematicLayout(harnessId.value, layout)
    boardLayout.value = {
      sheet: saved?.sheet && typeof saved.sheet === 'object' ? saved.sheet : layout.sheet,
      blocks: saved?.blocks && typeof saved.blocks === 'object' ? saved.blocks : layout.blocks,
      lanes: saved?.lanes && typeof saved.lanes === 'object' ? saved.lanes : layout.lanes
    }
    toastOk('原理图版面已保存')
  } catch (error) {
    toastError(error, '保存原理图版面失败')
  } finally {
    layoutSaving.value = false
  }
}

async function boardLeaveGuard(): Promise<boolean> {
  if (section.value === 'schematic' && mode.value === 'draw' && editorDirty.value) {
    return confirmDiscardEditor()
  }
  if (!boardDirty.value) return true
  const ok = await confirmDiscardBoard()
  if (ok) boardDirty.value = false
  return ok
}

useMcpRefresh(async (event) => {
  const affectsBoard = ['harness', 'device', 'power', 'connector_library', 'symbol'].includes(
    event.scope ?? ''
  )
  if (!affectsBoard) return
  if (event.projectId && event.projectId !== app.projectId) return
  if (event.scope === 'harness' && event.harnessId && event.harnessId !== harnessId.value) {
    try {
      harnesses.value = await listHarness()
    } catch {
      /* 清单刷新失败不挡当前图纸 */
    }
    return
  }
  if (event.scope === 'harness') {
    try {
      harnesses.value = await listHarness()
    } catch {
      /* 同上 */
    }
  }
  if (!harnessId.value) return
  if (boardDirty.value || editorDirty.value) {
    toastOk('MCP 已修改数据；当前图纸有未保存改动，草稿已保留')
    return
  }
  await reloadCurrent()
  toastOk('MCP 已修改数据，图纸已刷新')
})

onMounted(() => {
  setLeaveGuard(boardLeaveGuard)
  void boot()
})
onBeforeUnmount(() => {
  // 离开图纸页别把全屏状态留在外壳上，否则别的页面会看不到侧栏和标题栏
  app.setBoardFullscreen(false)
  clearLeaveGuard(boardLeaveGuard)
})
// 独立窗口：切回窗口时重读当前视图（版面有未保存改动时不覆盖草稿，也不动缩放 / 模式）
watch(
  () => props.reloadKey,
  (next, prev) => {
    if (next === prev || !props.standalone) return
    if (section.value === 'schematic' && isBoardMode(mode.value) && boardDirty.value) return
    void reloadCurrent()
  }
)
</script>

<template>
  <div class="view drawing-view" :class="{ 'is-fullscreen': app.boardFullscreen }">
    <header v-show="!app.boardFullscreen" class="toolbar" :class="{ 'is-android-bar': android }">
      <strong>图纸</strong>
      <div class="mode-switch" role="tablist" aria-label="图纸板块">
        <button
          v-for="item in visibleSections"
          :key="item.id"
          type="button"
          role="tab"
          :aria-selected="section === item.id"
          :class="{ active: section === item.id }"
          :title="item.title"
          @click="setSection(item.id)"
        >{{ item.label }}</button>
      </div>
      <div
        v-if="section === 'schematic' && !android"
        class="sub-mode-switch"
        role="tablist"
        aria-label="原理图视图切换"
      >
        <button
          v-for="item in modes"
          :key="item.id"
          type="button"
          role="tab"
          :aria-selected="mode === item.id"
          :class="{ active: mode === item.id }"
          :title="item.title"
          @click="setMode(item.id)"
        >{{ item.label }}</button>
      </div>
      <span class="hint">{{ hintText }}</span>
      <template v-if="section === 'wire' && doc && !app.boardFullscreen && !android">
        <button
          type="button"
          class="side-toggle"
          :class="{ on: wireLeftOpen }"
          :aria-pressed="wireLeftOpen"
          title="折叠 / 展开左侧接插件目录"
          @click="wireLeftOpen = !wireLeftOpen"
        >
          目录
        </button>
        <button
          type="button"
          class="side-toggle"
          :class="{ on: wireRightOpen }"
          :aria-pressed="wireRightOpen"
          title="折叠 / 展开右侧孔位信息"
          @click="wireRightOpen = !wireRightOpen"
        >
          信息
        </button>
      </template>
      <span class="fill" />
      <SchematicSearch v-if="section === 'wire' && !android" :entries="searchEntries" @pick="onSearchPick" />
      <div id="drawing-topbar-actions" class="tp-actions">
        <template v-if="android && section === 'wire' && doc && !app.boardFullscreen">
          <button
            type="button"
            class="tp-btn"
            :class="{ on: androidDrawer === 'left' }"
            title="打开接插件目录"
            @click="toggleAndroidDrawer('left')"
          >
            <HigIcon name="sidebar" :size="19" />
            <span>目录</span>
          </button>
          <button
            type="button"
            class="tp-btn"
            :class="{ on: androidDrawer === 'right' }"
            title="打开孔位信息"
            @click="toggleAndroidDrawer('right')"
          >
            <HigIcon name="info" :size="19" />
            <span>信息</span>
          </button>
        </template>
      </div>
      <el-button
        v-if="section === 'wire' && history.length > 0 && !android"
        size="small"
        class="back-btn"
        title="回到上一个接插件"
        @click="back"
      >
        ← 返回 {{ history[history.length - 1]?.code }}
      </el-button>
      <el-select
        v-if="section !== 'reader'"
        v-model="harnessId"
        size="small"
        class="pick"
        placeholder="选线束"
        @change="onHarness"
      >
        <el-option
          v-for="item in harnesses"
          :key="item.id"
          :label="`${item.code} ${item.name}`"
          :value="item.id"
        />
      </el-select>
      <el-button
        v-if="(section === 'schematic' || section === 'wire') && !(section === 'schematic' && mode === 'draw') && !standalone && allowMultiWindow && !android"
        size="small"
        title="在单独一个窗口里打开当前图（可拖到副屏，主窗口继续填数据）"
        @click="openInWindow"
      >独立窗口</el-button>
      <el-button
        v-if="!android && section !== 'reader'"
        size="small"
        :icon="Refresh"
        :loading="loading"
        @click="refresh"
      >刷新</el-button>
      <button
        v-if="android && section !== 'reader'"
        type="button"
        class="android-more-btn"
        :class="{ on: androidMoreOpen }"
        title="更多图纸操作"
        aria-label="更多图纸操作"
        :aria-expanded="androidMoreOpen"
        @click="androidMoreOpen = !androidMoreOpen"
      >
        <HigIcon name="more" :size="20" />
      </button>
    </header>
    <template v-if="android">
      <div v-if="androidMoreOpen" class="top-more-mask" @click="androidMoreOpen = false"></div>
      <div v-if="androidMoreOpen" class="top-more-pop" role="menu" aria-label="更多图纸操作">
        <button
          v-for="action in androidMoreActions"
          :key="action.key"
          type="button"
          class="top-more-item"
          role="menuitem"
          :disabled="action.disabled"
          @click="runAndroidMore(action)"
        >
          <HigIcon :name="action.key === 'refresh' ? 'refresh' : 'arrowL'" :size="18" />
          <span>{{ action.label }}</span>
        </button>
        <div class="top-more-sep"></div>
        <p class="top-more-note">图纸数据更新后，点这里重新读取当前图。</p>
      </div>
    </template>

    <p v-show="!app.boardFullscreen" class="scope-note" role="note">{{ scopeNote }}</p>

    <p v-if="!harnesses.length && !busy && !boardBusy && !(section === 'schematic' && mode === 'draw') && section !== 'reader'" class="empty">
      还没有线束。先去「线束清单」建一条，再把导线录进去。
    </p>

    <template v-else-if="section === 'reader'">
      <PdfReaderWorkbench />
    </template>

    <template v-else-if="section === 'wire'">
      <div
        v-if="doc"
        class="workspace"
        :class="{
          'is-full': app.boardFullscreen,
          'is-left-off': !wireLeftOpen,
          'is-right-off': !wireRightOpen,
          'is-android-wire': android
        }"
      >
        <template v-if="android">
          <SchematicCanvas
            v-model:filters="filters"
            :doc="doc"
            :selection="selection"
            :projection="wireProjection"
            :fullscreen="app.boardFullscreen"
            @select="onSelect"
            @drill="drill"
            @toggle-full="toggleBoardFullscreen"
          />
          <template v-if="!app.boardFullscreen">
            <template v-if="androidDrawer">
              <div
                v-if="!androidDrawerPinned"
                class="android-drawer-backdrop"
                @click="closeAndroidDrawer()"
              ></div>
              <aside class="android-drawer" :class="androidDrawer">
                <header class="android-drawer-head">
                  <b>{{ androidDrawer === 'left' ? '接插件目录' : '孔位信息' }}</b>
                  <span class="android-drawer-head-actions">
                    <DrawerPinButton
                      :pinned="androidDrawerPinned"
                      @toggle="androidDrawerPinned = !androidDrawerPinned"
                    />
                    <button type="button" class="android-drawer-close" title="关闭" aria-label="关闭" @click="closeAndroidDrawer(true)"><HigIcon name="close" :size="18" /></button>
                  </span>
                </header>
                <div class="android-drawer-body">
                  <ConnectorDirectory
                    v-if="androidDrawer === 'left'"
                    :outline="doc.outline"
                    :current="doc.connector"
                    :loading="busy"
                    @pick="pickConnector"
                  />
                  <SchematicInspector
                    v-else
                    :doc="doc"
                    :selection="selection"
                    :projection="wireProjection"
                    @select="onSelect"
                    @drill="drill"
                    @navigate="navigateEdit"
                  />
                </div>
              </aside>
            </template>
          </template>
        </template>
        <template v-else>
          <ConnectorDirectory
            v-if="!app.boardFullscreen && wireLeftOpen"
            :outline="doc.outline"
            :current="doc.connector"
            :loading="busy"
            @pick="pickConnector"
          />
          <SchematicCanvas
            v-model:filters="filters"
            :doc="doc"
            :selection="selection"
            :projection="wireProjection"
            :fullscreen="app.boardFullscreen"
            @select="onSelect"
            @drill="drill"
            @toggle-full="toggleBoardFullscreen"
          />
          <SchematicInspector
            v-if="!app.boardFullscreen && wireRightOpen"
            :doc="doc"
            :selection="selection"
            :projection="wireProjection"
            @select="onSelect"
            @drill="drill"
            @navigate="navigateEdit"
          />
        </template>
      </div>
      <p v-else-if="loading" class="empty">读取接线图…</p>
      <p v-else class="empty">这条线束暂时画不出接线图。</p>
    </template>

    <template v-else-if="section === 'schematic'">
      <div class="schematic-stage" :class="{ 'is-android-stage': android }">
        <div v-if="android && !app.boardFullscreen" class="android-sub-float">
          <div class="sub-mode-switch android-sub-pill" role="tablist" aria-label="原理图视图切换">
            <button
              v-for="item in modes"
              :key="item.id"
              type="button"
              role="tab"
              :aria-selected="mode === item.id"
              :class="{ active: mode === item.id }"
              :title="item.title"
              @click="setMode(item.id)"
            >{{ item.label }}</button>
          </div>
        </div>

        <DeviceCircuitView
          v-if="mode === 'device' && electrical"
          :model="electrical"
          @open-box="openPowerBox"
          @manage-wires="openLogicalWires"
        />

        <FunctionalSchematicView
          v-else-if="mode === 'functional' && electrical"
          :model="electrical"
          :meta="drawingMeta"
        />

        <SchematicEditorWorkbench
          v-else-if="mode === 'draw'"
          :key="editorKey"
          :harness-id="harnessId"
          :harnesses="harnesses"
          :fullscreen="app.boardFullscreen"
          @dirty-change="editorDirty = $event"
        />

        <SchematicBoardWorkbench
          v-else-if="board"
          :key="boardKey"
          :model="board"
          :view="boardView"
          :initial-sheet-preset="initialSheetPreset"
          :saved-layout="boardLayout"
          :saving="layoutSaving"
          :meta="drawingMeta"
          :fullscreen="app.boardFullscreen"
          @save-layout="onSaveLayout"
          @dirty-change="boardDirty = $event"
          @navigate="navigateEdit"
          @open-meta="metaOpen = true"
          @toggle-full="toggleBoardFullscreen"
        />
        <p v-else-if="loading" class="empty">读取原理图数据…</p>
        <p v-else class="empty">这条线束暂时画不出整束原理图。</p>
      </div>
      <DrawingMetaDialog
        :open="metaOpen"
        :harness-id="harnessId"
        :code="boardDoc?.code ?? ''"
        :name="boardDoc?.name ?? ''"
        :drawings="boardDoc?.drawings ?? []"
        :drawing-props="boardDoc?.drawingProps"
        :revisions="boardDoc?.revisions"
        @close="metaOpen = false"
        @saved="(next) => (boardDoc = next)"
      />
    </template>

    <div v-else-if="section === 'harness'" class="harness-board">
      <BoardCanvas
        v-if="harnessId"
        :harness-id="harnessId"
        :title="harnessTitle"
        :reload-key="harnessBoardKey"
        :standalone="standalone"
        :allow-multi-window="allowMultiWindow"
      />
      <p v-else class="empty">先选一条线束。</p>
    </div>

    <div v-else class="export-sheet">
      <HarnessSheet v-if="harnessId" :harness-id="harnessId" :reload-key="exportKey" />
      <p v-else class="empty">先选一条线束。</p>
    </div>
  </div>
</template>

<style scoped>
.view {
  display: flex;
  flex-direction: column;
  height: 100%;
  min-height: 0;
  overflow: hidden;
  background: var(--bg);
  color: var(--text);
}
.toolbar {
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 7px 12px;
  border-bottom: 1px solid var(--border);
  background: var(--toolbar-bg);
  flex: 0 0 auto;
  flex-wrap: wrap;
}
.toolbar strong {
  font-size: var(--font-size-lg);
  white-space: nowrap;
}
.mode-switch,
.sub-mode-switch {
  display: inline-flex;
  align-items: center;
  padding: 2px;
  border: 1px solid var(--border);
  border-radius: var(--radius-control);
  background: var(--panel-alt, var(--bg));
  flex: 0 0 auto;
}
.sub-mode-switch {
  background: transparent;
}
.mode-switch button,
.sub-mode-switch button {
  height: 24px;
  padding: 0 11px;
  border: 0;
  border-radius: var(--radius-control);
  background: transparent;
  color: var(--muted);
  font-size: var(--font-size-sm);
  font-family: inherit;
  cursor: pointer;
  white-space: nowrap;
}
.mode-switch button:hover,
.sub-mode-switch button:hover {
  color: var(--text);
}
.mode-switch button.active,
.sub-mode-switch button.active {
  background: var(--panel, #fff);
  color: var(--accent, #4a69bd);
  font-weight: var(--font-weight-bold);
  box-shadow: var(--shadow-sm);
}
.hint {
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  font-size: var(--font-size-xs);
  color: var(--muted, #6b7280);
}
.scope-note {
  margin: 0;
  padding: 5px 14px;
  border-bottom: 1px solid var(--color-border);
  background: var(--color-surface-subtle);
  font-size: var(--font-size-xs);
  line-height: 1.5;
  color: var(--color-text-muted);
}
.fill {
  flex: 1 1 auto;
}
.pick {
  width: 170px;
}
.pick.wide {
  width: 230px;
}
.back-btn {
  font-family: var(--font-mono);
  font-size: var(--font-size-sm);
}
.side-toggle {
  flex: none;
  height: 24px;
  padding: 0 8px;
  border: 1px solid var(--color-border);
  border-radius: var(--radius-control);
  background: var(--color-surface);
  color: var(--color-text-muted);
  font: inherit;
  font-size: var(--font-size-xs);
  cursor: pointer;
}
.side-toggle.on {
  border-color: var(--color-accent);
  background: var(--color-accent-soft);
  color: var(--color-accent-deep);
  font-weight: var(--font-weight-semibold);
}
.workspace {
  --wire-left: 248px;
  --wire-right: 312px;
  flex: 1 1 auto;
  min-height: 0;
  display: grid;
  grid-template-columns: var(--wire-left) minmax(0, 1fr) var(--wire-right);
}
.workspace.is-left-off {
  grid-template-columns: minmax(0, 1fr) var(--wire-right);
}
.workspace.is-right-off {
  grid-template-columns: var(--wire-left) minmax(0, 1fr);
}
.workspace.is-left-off.is-right-off {
  grid-template-columns: minmax(0, 1fr);
}
/* 全屏接线图：左右面板都收起，整块宽度给接线画布 */
.workspace.is-full {
  grid-template-columns: minmax(0, 1fr);
}
.harness-board,
.export-sheet {
  flex: 1 1 auto;
  min-height: 0;
  display: flex;
  flex-direction: column;
}
.harness-board > :first-child,
.export-sheet > :first-child {
  flex: 1 1 auto;
  min-height: 0;
}
.empty {
  margin: 0;
  padding: 32px 20px;
  color: var(--muted);
  font-size: var(--font-size-md);
}
/* Android 平板（Apple HIG）的顶栏 / contextbar / 面板样式统一在 styles/drawing-hig.css */

.schematic-stage {
  position: relative;
  flex: 1 1 auto;
  min-height: 0;
  display: flex;
  flex-direction: column;
}
.schematic-stage > :not(.android-sub-float) {
  flex: 1 1 auto;
  min-height: 0;
}
.android-sub-float {
  position: absolute;
  top: 64px;
  left: 50%;
  transform: translateX(-50%);
  z-index: 29;
  max-width: calc(100% - 20px);
  display: flex;
  align-items: center;
  gap: 6px;
  overflow: visible;
}
.android-sub-pill {
  flex: none;
  background: transparent;
  border: 1px solid transparent;
  box-shadow: none;
  padding: 3px;
}
.android-sub-pill button {
  border-radius: var(--radius-control);
}

/* ---------- 接线图（安卓）：整块画布 + 两侧窄轨 + 浮层抽屉 ---------- */
html.is-android .workspace.is-android-wire {
  position: relative;
  display: block;
  overflow: hidden;
}
html.is-android .workspace.is-android-wire :deep(.schematic-canvas) {
  height: 100%;
}
.android-drawer-backdrop {
  position: absolute;
  inset: 0;
  z-index: 40;
  background: var(--color-backdrop);
}
.android-drawer {
  position: absolute;
  top: 0;
  bottom: 0;
  z-index: 41;
  width: min(310px, 82%);
  display: flex;
  flex-direction: column;
  background: var(--color-popover);
  box-shadow: var(--shadow-lg);
}
.android-drawer.left {
  left: 0;
  border-right: 1px solid var(--color-border);
  border-radius: 0 var(--radius-panel) var(--radius-panel) 0;
}
.android-drawer.right {
  right: 0;
  border-left: 1px solid var(--color-border);
  border-radius: var(--radius-panel) 0 0 var(--radius-panel);
}
.android-drawer-head {
  flex: 0 0 auto;
  height: 44px;
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 0 10px 0 14px;
  border-bottom: 1px solid var(--color-border-subtle);
}
.android-drawer-head b {
  flex: 1;
  font-size: var(--font-size-md);
  font-weight: var(--font-weight-semibold);
}
.android-drawer-head-actions {
  display: inline-flex;
  align-items: center;
  gap: 6px;
}
.android-drawer-close {
  width: 34px;
  height: 34px;
  border: 0;
  border-radius: var(--radius-control);
  background: transparent;
  color: var(--color-text-muted);
  font-size: 16px;
  cursor: pointer;
  display: inline-flex;
  align-items: center;
  justify-content: center;
}
.android-drawer-close:active {
  background: var(--color-surface-hover);
}
.android-drawer-body {
  flex: 1 1 auto;
  min-height: 0;
  overflow: hidden;
  display: flex;
  flex-direction: column;
}
.android-drawer-body > :deep(*) {
  flex: 1 1 auto;
  min-height: 0;
  height: 100%;
  border-left: 0;
  border-right: 0;
  background: transparent;
}

@media (max-width: 1180px) {
  .workspace {
    --wire-left: 216px;
    --wire-right: 272px;
  }
}
</style>

<!-- 安卓平板图纸模块：Apple HIG 风格浮层材质 / 铜色强调 / 紧凑触控尺寸，只在截图页面生效 -->
<style src="../styles/drawing-hig.css"></style>
