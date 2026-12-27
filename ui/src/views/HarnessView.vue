<script setup lang="ts">
/**
 * 线束清单 + 详情（电气组的主入口）。
 *
 * **一个入口、多个分区**：孔位 / 导线 / 物料 / 完成度都围绕同一条线束，拆成平级
 * 页面会让人来回跳，跳过去还得重建「在看哪条线束」的上下文（`docs/harness-model.md` §4）。
 *
 * 状态归属（AGENTS §1.2 的口径）：
 * - 这份视图持**草稿**（`draft`）与当前选中的接插件 —— 它们是唯一的持有者；
 * - 孔位表交给 `PinTable` 就地改（保存单位就是整张表，子组件再持副本必然漏）；
 * - 孔号、id、编号**一个都不在这里生成**，全在 `carre_core::harness`。
 */
import { computed, onMounted, ref, watch } from 'vue'
import { save as saveDialogFn } from '@tauri-apps/plugin-dialog'

import { listElectric, type PartRow } from '../api/electric'
import {
  deleteHarness,
  harnessBom,
  harnessBomCsv,
  harnessGroups,
  harnessImpact,
  harnessPins,
  harnessTree,
  harnessWires,
  listHarness,
  loadHarness,
  restoreHarnessWires,
  saveHarness,
  saveHarnessPins,
  saveHarnessSplices,
  saveHarnessWires,
  type BomRow,
  type ConnectorRow,
  type HarnessDoc,
  type HarnessRow,
  type PinRow,
  type PinSetRow,
  type TreeDoc,
  type WireGroupRow
} from '../api/harness'
import BomTable from '../components/harness/BomTable.vue'
import ConnectionPanel from '../components/harness/ConnectionPanel.vue'
import ConnectorDialog from '../components/harness/ConnectorDialog.vue'
import ConnectorNav from '../components/harness/ConnectorNav.vue'
import GroupPanel from '../components/harness/GroupPanel.vue'
import HarnessConnectorStrip from '../components/harness/HarnessConnectorStrip.vue'
import HarnessHead from '../components/harness/HarnessHead.vue'
import HarnessHistoryDialog from '../components/harness/HarnessHistoryDialog.vue'
import HarnessInspector from '../components/harness/HarnessInspector.vue'
import HarnessNav from '../components/harness/HarnessNav.vue'
import HarnessTabletSheets from '../components/harness/HarnessTabletSheets.vue'
import HarnessTabs from '../components/harness/HarnessTabs.vue'
import PinTable from '../components/harness/PinTable.vue'
import PinTableView from '../components/harness/PinTableView.vue'
import ProgressPanel from '../components/harness/ProgressPanel.vue'
import SplicePanel from '../components/harness/SplicePanel.vue'
import TreeEditor from '../components/harness/TreeEditor.vue'
import WireTable from '../components/harness/WireTable.vue'
import { useHarnessPickers } from '../composables/useHarnessPickers'
import { useHarnessHistory } from '../composables/useHarnessHistory'
import { usePowerOptions } from '../composables/usePowerOptions'
import { useWireEndpoints } from '../composables/useWireEndpoints'
import { useWireTable } from '../composables/useWireTable'
import { writeTextFile } from '../api/system'
import { confirmAction, toastError, toastOk } from '../ui/feedback'
import { impactMessage, needsImpactConfirm } from '../ui/harnessImpact'
import { harnessScore, harnessTodos } from '../ui/harnessScore'
import { metersText } from '../ui/harnessWire'
import { signalUsageOf } from '../ui/signalRules'
import { isAndroidClient } from '../ui/platform'
import { useAppStore } from '../stores/app'

const app = useAppStore()
/** Android 单窗口：没有 multiWindow 能力时不显示 / 不执行独立窗口入口。 */
const allowMultiWindow = computed(() => app.capabilities?.multiWindow !== false)
/**
 * 方案 A：平板端不再常驻三栏，而是单栏详情 + 按需浮层（线束清单 / 接插件管理 / 检查器）。
 * 桌面端仍是左清单 + 详情 + 右检查器的三栏工作台。
 */
const tablet = isAndroidClient()

const rows = ref<HarnessRow[]>([])
/** 打开着的那条线束（草稿；`baseline` 是它的原样，用来判断有没有改动）。 */
const draft = ref<HarnessDoc | null>(null)
const baseline = ref('')
/**
 * 走向树的只读副本（导线长度对账用）。
 *
 * 为什么在这里再读一份：导线表要知道「这根线走了哪几段、合计多少毫米」，那是树的事；
 * 走向分区自持一份草稿，但那是**人在改的**那份，不能拿来判导线的账。
 */
const treeDoc = ref<TreeDoc | null>(null)
/** 当前选中的接插件**下标**（-1 = 没选）。 */
const activeIndex = ref(-1)
const pinSet = ref<PinSetRow | null>(null)
const pinDirty = ref(false)
const pinBusy = ref(false)
/** 这一次读进来的孔位补了几个缺字段（老数据）：提示条上说一句，保存一次就齐了。 */
const pinPadded = ref(0)
const busy = ref(false)
const wireBusy = ref(false)
const bomBusy = ref(false)
/** 物料清单：后端现算的，改完孔位 / 导线要重算（不会自己变）。 */
const bom = ref<BomRow | null>(null)
/**
 * 子面板的重读计数戳。
 *
 * 走向树与连接页各自从磁盘读（它们要跨线束看），线束存过一次就得让它们重读：
 * 接插件被删了，树上会悬空、配对会变成空的。
 */
const reloadKey = ref(0)
// 默认进「接插件 / 孔位」：线束清单只做前期数据准备，图纸统一去「图纸」工作台
const tab = ref('pins')
/**
 * 接插件 / 孔位分区：默认展示只读「孔位表视图」，只有点「编辑孔位」才进入
 * `PinTable` 编辑态；保存、取消或切换接插件后都回到只读态。
 */
const pinEditing = ref(false)

/**
 * 导线草稿 + 撤销栈。**只有它持导线**，视图和 `WireTable` 都用这一份
 * （保存单位是整张表，再持副本必然漏）。
 */
const wires = useWireTable()
/** 孔位表的两个下拉（保险丝 / 接地点）：全局的，在电源分配页维护。 */
const power = usePowerOptions()
/**
 * 接插件弹窗的两个下拉（器件 / 配对件）：都要跨线束看，且不能在开弹窗时现读 ——
 * `harness_catalog` 会把全部线束的孔位与导线读一遍，所以它跟着 `reloadKey` 重读。
 */
const pickers = useHarnessPickers(() => reloadKey.value)

/**
 * 线组清单（导线页那一列的下拉选项 + 「线组」分区的角标）。
 *
 * 和导线分开取：线组存在 meta.json 里，导线在分片里，**改一组的类型不该
 * 把整张导线表重读一遍**。编辑框存过之后（`@saved`）才重取，那边可能顺手
 * 清掉了指向被删组的引用。
 */
const groupRows = ref<WireGroupRow[]>([])

/** 电器库里的护套（加接插件时选型号用）。 */
const housings = ref<PartRow[]>([])

/** 接插件属性弹窗开在哪一条（-1 = 没开）。 */
const editIndex = ref(-1)
const showConnector = ref(false)
/** 整束版本历史弹窗。 */
const showHistory = ref(false)
/** 桌面端检查器收起（把右栏宽度还给表格）；展开入口是右边缘那条窄轨。 */
const inspFold = ref(false)
/** 平板端按需浮层：同一时刻只开一个，点击空白处全部收起。 */
const navOpen = ref(false)
const inspOpen = ref(false)
const connManageOpen = ref(false)

function closeOverlays(): void {
  navOpen.value = false
  inspOpen.value = false
  connManageOpen.value = false
}

function openNav(): void {
  inspOpen.value = false
  connManageOpen.value = false
  navOpen.value = true
}

function openInspect(): void {
  navOpen.value = false
  connManageOpen.value = false
  inspOpen.value = true
}

function openConnManage(): void {
  navOpen.value = false
  inspOpen.value = false
  connManageOpen.value = true
}

/** 浮层里切分区：切完收起检查器，让内容直接露出来。 */
function goTabFromSheet(id: string): void {
  tab.value = id
  inspOpen.value = false
}

/** 检查器里的历史入口：先收起浮层，避免历史弹窗和浮层叠在一起。 */
function openHistory(): void {
  inspOpen.value = false
  showHistory.value = true
}

/** 检查器右栏那几条历史摘要（完整列表 / 对比 / 恢复在弹窗里）。 */
const history = useHarnessHistory(() => draft.value?.id ?? '', () => showHistory.value)

/** 检查器里点分区：与标签条 / 完成度页同一个落点（只切分区，不动草稿）。 */
function goTab(id: string): void {
  tab.value = id
}

/**
 * 三个分区自己算出来的「有多少、有几处事」。
 *
 * 标签角标与页头指标要的数字，有的父手里就有（接插件数、导线数、物料数），
 * 有的只在子组件里（走向节点、配对、待办项）—— 那三个在加载后各发一次摘要，
 * 父只负责显示，不复制它们的判定规则。
 */
const treeSummary = ref({ nodes: 0, segments: 0, problems: 0 })
const mateSummary = ref({ total: 0, open: 0 })
const todoCount = ref<number | null>(null)

const editTarget = computed<ConnectorRow | null>(() =>
  editIndex.value >= 0 ? draft.value?.connectors[editIndex.value] ?? null : null
)

/** 打开属性弹窗：记**下标**不记对象 —— 中途存盘会整份替换，拿着旧对象就改丢了。 */
function openConnector(index: number): void {
  editIndex.value = index
  showConnector.value = true
}

/**
 * 属性弹窗确定：按下标替换草稿里那一条。
 *
 * 这里**不重读孔位**：还没保存，磁盘上仍是旧的孔数。孔数若改了，`PinTable`
 * 会拿新孔数和旧行数比对，自己报「保存时按孔数重铺」—— 比静默重读诚实。
 */
function applyConnector(row: ConnectorRow): void {
  if (!draft.value || editIndex.value < 0) return
  draft.value.connectors[editIndex.value] = row
}

const docDirty = computed(
  () => !!draft.value && JSON.stringify(draft.value) !== baseline.value
)

/**
 * 当前选中的接插件（草稿里那份）。
 *
 * 按**下标**而不是 id 取：新加的接插件 id 是空串（编号要保存后后端才分配），
 * 按 id 匹配永远找不到它 —— 加完选不上，界面停在「还没保存过」。
 */
const connector = computed<ConnectorRow | undefined>(
  () => draft.value?.connectors[activeIndex.value]
)

/**
 * 当前接插件的「身份」：孔位页顶部那条上下文用。
 *
 * 新加的接插件编号是空的（后端保存时才分配），这里按显示口径补一句话，
 * 不要留空白让人以为界面坏了。
 */
const connectorCtx = computed(() =>
  connector.value
    ? {
        code: connector.value.code || '新接插件',
        name: connector.value.name || '',
        model: connector.value.model || '未绑定型号',
        cavities: connector.value.cavities,
        role: connector.value.role,
        sheets: connector.value.sheets,
        remark: connector.value.remark
      }
    : null
)

/** 当前接插件用的护套（孔位表视图要显示性别）。 */
const connectorHousing = computed<PartRow | null>(() => {
  const model = connector.value?.model ?? ''
  if (model === '') return null
  return housings.value.find((item) => item.code === model) ?? null
})

/** 孔总数：`draft.pins` 里每张表的行数之和（后端存的就是这么多孔）。 */
const pinCount = computed(() =>
  (draft.value?.pins ?? []).reduce((sum, set) => {
    const config = Object.keys(set.configs)[0] ?? '标准'
    return sum + (set.configs[config]?.length ?? 0)
  }, 0)
)

/** 页头带的四个指标。米数来自物料清单（现算的），没有就不显示。 */
const headStats = computed(() => ({
  connectors: draft.value?.connectors.length ?? 0,
  pins: pinCount.value,
  wires: wires.stats.value?.total ?? wires.rows.value.length,
  meters: metersText(bom.value?.wireLengthMm ?? 0)
}))

/**
 * 平板页头第二行的完成度胶囊。
 *
 * 与检查器 / 完成度页完全同一份口径（`harnessScore` 四项均值 + `harnessTodos`），
 * 这里只是提前算好给页头用，不另写一套判定。
 */
const headScore = computed(() => {
  const doc = draft.value
  if (!doc) return { pct: 0, todos: 0 }
  const extra = {
    pins: pinCount.value,
    matesOpen: mateSummary.value.open,
    matesTotal: mateSummary.value.total,
    treeNodes: treeSummary.value.nodes,
    treeConnectors: doc.connectors.length
  }
  return {
    pct: harnessScore(doc.progress, wires.stats.value, extra).pct,
    todos: harnessTodos(doc.progress, wires.stats.value, extra).length + (bom.value?.gaps.length ?? 0)
  }
})

/**
 * 标签条的计数与角标色。
 *
 * 角标回答的是「哪个分区里还有事」：`bad` 挡事（导线端点失效 / 线号重复 / 缺线径），
 * `warn` 缺东西但存得下（缺长度、配对只填一头、物料没算全、待办）。
 * **计数的来源各不相同，一律取各分区自己的口径**，不在这里重算。
 */
const tabs = computed(() => {
  const wire = wires.stats.value
  const wireBad = !!wire && wire.dangling + wire.duplicateNo + wire.noWire > 0
  const wireBits = wire
    ? [
        `共 ${wire.total} 根`,
        ...(wire.dangling > 0 ? [`端点失效 ${wire.dangling}`] : []),
        ...(wire.duplicateNo > 0 ? [`线号重复 ${wire.duplicateNo}`] : []),
        ...(wire.noWire > 0 ? [`缺线径 ${wire.noWire}`] : []),
        ...(wire.noLength > 0 ? [`缺长度 ${wire.noLength}`] : []),
        ...(wire.noLengthSrc > 0 ? [`有长度没来源 ${wire.noLengthSrc}`] : [])
      ]
    : []
  const wireHint = wire
    ? `导线：${wireBits.join('，')}${wireBad ? '（红色角标只表示有挡保存的问题，数字仍是导线总根数）' : ''}`
    : '导线'
  return [
    { id: 'pins', label: '接插件 / 孔位', count: draft.value?.connectors.length ?? null, tone: '' },
    {
      id: 'wires',
      label: '导线',
      count: wire?.total ?? wires.rows.value.length,
      tone: wireBad ? 'bad' : (wire?.noLength ?? 0) > 0 ? 'warn' : '',
      hint: wireHint
    },
    {
      // 并接点是「几根线在这里是通的」，和导线是一份数据（一起存），
      // 但看它的角度完全不同：导线表一行是一根线，这一页一行是一个压接点。
      id: 'splices',
      label: '并接点',
      count: wires.splices.value.length,
      tone: '',
    },
    {
      id: 'groups',
      label: '线组',
      count: groupRows.value.length,
      tone: '',
    },
    {
      id: 'link',
      label: '连接',
      count: mateSummary.value.total,
      tone: mateSummary.value.open ? 'warn' : ''
    },
    {
      id: 'bom',
      label: '物料',
      count: bom.value?.materials.length ?? null,
      tone: bom.value?.gaps.length ? 'warn' : ''
    },
    {
      id: 'progress',
      label: '完成度',
      count: todoCount.value,
      tone: todoCount.value ? 'bad' : ''
    },
    {
      // 走向排在最后：它是线长与路径的输入数据编辑（分支点 / 段长 / 方向），
      // 不再是「看图」的地方；整束线束图与出图都在「图纸」工作台。
      id: 'tree',
      label: '走向',
      count: treeSummary.value.nodes,
      tone: treeSummary.value.problems ? 'warn' : '',
      hint: '走向：分支点、段长与方向（线长与路径的输入数据）；线束图与出图去「图纸」'
    }
  ]
})

async function loadList(): Promise<void> {
  try {
    rows.value = await listHarness()
  } catch (err) {
    toastError(err, '读线束清单')
  }
}

/**
 * 新建完一条线束：**先重读清单，再打开它**。
 *
 * 只 `open` 不重读的话，草稿换成了新的那条，左侧清单还是建之前那份 —— 新建
 * 的线束要等下次保存才出现在列表里，看着像「没建成」。
 */
async function created(id: string): Promise<void> {
  await loadList()
  await open(id)
}

async function open(id: string): Promise<void> {
  if (!id || id === draft.value?.id) return
  if (docDirty.value && !(await confirmAction('当前线束有未保存的改动，换一条就丢了。继续吗？', { danger: true }))) {
    return
  }
  try {
    const doc = await loadHarness(id)
    draft.value = doc
    baseline.value = JSON.stringify(doc)
    activeIndex.value = doc.connectors.length ? 0 : -1
    pinEditing.value = false
    closeOverlays()
    // 并行取：这五项各自 try/catch，互不依赖，串行等只是白等一圈 IPC
    await Promise.all([loadPins(), loadWires(), loadGroups(), loadBom(), history.load()])
    // 子面板（走向 / 配对 / 线组）靠 `harnessId` 变化或挂载时自己读盘，
    // 这里不再 `reloadKey++`：以前那一下会让它们刚挂载读完又整份重读一遍。
    // 配对候选（`harness_catalog`）不是子面板管的，照旧刷新一次。
    void pickers.reload()
  } catch (err) {
    toastError(err, '打开线束')
  }
}

async function loadPins(): Promise<void> {
  pinSet.value = null
  pinDirty.value = false
  pinPadded.value = 0
  const connectorId = connector.value?.id ?? ''
  if (!connectorId || !draft.value) return
  try {
    const set = await harnessPins(draft.value.id, connectorId)
    // 老版本存的文件少几个键（`代号`/`描述来源`，个别手改过的连 `类型` 都没）：
    // 就地补空串再交给界面 —— 一个缺键不该让整张表白屏。
    let padded = 0
    for (const rows of Object.values(set.configs ?? {})) {
      for (const row of rows) padded += fillPinRow(row)
    }
    pinPadded.value = padded
    pinSet.value = set
  } catch (err) {
    toastError(err, '读孔位')
  }
}

const PIN_TEXT_KEYS = [
  'no',
  'state',
  'signal',
  'code',
  'desc',
  'descSrc',
  'kind',
  'dir',
  'terminal',
  'fuse',
  'ground',
  'remark'
] as const

/**
 * 把一行孔位缺的键补成空串，返回补了几个。
 *
 * **就地改同一个对象**，不能 map 成新行：界面上的编辑写的就是这份引用，
 * 换了对象，用户改完保存下去的是旧值（踩过一次这个坑）。
 */
function fillPinRow(row: PinRow): number {
  const view = row as unknown as Record<string, unknown>
  let fixed = 0
  for (const key of PIN_TEXT_KEYS) {
    if (typeof view[key] !== 'string') {
      view[key] = ''
      fixed += 1
    }
  }
  for (const key of ['currentMa', 'wire']) {
    const value = view[key]
    if (value !== null && value !== undefined && typeof value !== 'number') {
      view[key] = null
      fixed += 1
    }
  }
  return fixed
}

function rowsOfPinSet(set: PinSetRow | null | undefined): PinRow[] {
  if (!set) return []
  const config = Object.keys(set.configs)[0] ?? '标准'
  return set.configs[config] ?? []
}

/** 当前配置的孔位行（v1 只有「标准」，但取法按结构来，不写死）。 */
const pins = computed(() => rowsOfPinSet(pinSet.value))

/**
 * 属性弹窗要检查的那条接插件的孔位行。
 *
 * 正在编辑的可能是非当前选中的接插件（点目录行的铅笔不会切选中）：
 * 当前选中的用内存里的 `pinSet`（可能有未保存改动），否则用 `draft.pins` 里那条。
 */
const editTargetPins = computed<PinRow[]>(() => {
  const target = editTarget.value
  if (!target?.id) return []
  if (editIndex.value === activeIndex.value && pinSet.value?.connector === target.id) return pins.value
  return rowsOfPinSet(draft.value?.pins.find((row) => row.connector === target.id))
})

/**
 * 本束各信号名 / 代号落在哪些孔：孔位表用它标「×32」并列出都在哪。
 *
 * 按**代号**统计而不是信号名：同一台接插件上 `B+` 和 `KL30` 是同一个网络，
 * 分两次数就永远对不上「这个代号用了多少遍」。
 */
const pinUsage = computed(() => {
  const doc = draft.value
  if (!doc) return []
  const codeOf = (id: string): string =>
    doc.connectors.find((item) => item.id === id)?.code ?? id
  return [...signalUsageOf(doc.pins, codeOf).values()]
})

/** 端点候选、即时提示与统计：四样都是同一份输入的投影，见那个 composable。 */
const wireView = useWireEndpoints(
  () => draft.value?.connectors ?? [],
  () => draft.value?.pins ?? [],
  () => wires.splices.value,
  () => wires.rows.value,
  // 走向树：导线长度要和它走的路径对账（填的比路径短、同路径长度不一致都要报）
  () => treeDoc.value,
  // 搭铁点也能当端点：线鼻压在车身螺栓上，那头不是一个孔（§48）
  () => power.grounds.value
)
const endpointGroupList = wireView.groups
const endpointList = wireView.options
const wireIssues = wireView.issues
const wireRowIssues = wireView.rowIssues
const wireStat = wireView.stats

async function saveDoc(): Promise<void> {
  if (!draft.value || busy.value) return
  busy.value = true
  try {
    await saveHarness(draft.value)
    // 重新读：接插件的新 id / 编号是后端分配的，不重读界面上的还是空的
    const doc = await loadHarness(draft.value.id)
    draft.value = doc
    baseline.value = JSON.stringify(doc)
    // 重读后接插件顺序不变，下标还能用；只有越界（删空了）才归位
    if (activeIndex.value >= doc.connectors.length) {
      activeIndex.value = doc.connectors.length ? 0 : -1
    }
    // 六项互不依赖：并行读，别一行一行等（每项各自 try/catch）
    await Promise.all([loadList(), loadPins(), loadWires(), loadGroups(), loadBom(), history.load()])
    reloadKey.value += 1
    toastOk('线束已保存')
  } catch (err) {
    toastError(err, '保存线束')
  } finally {
    busy.value = false
  }
}

/**
 * 整束恢复到某份历史版本后：整份重读（接插件 / 孔位 / 导线 / 走向 / 线组 / 物料）。
 * 恢复弹窗里已经确认过「未保存的改动会被覆盖」，这里直接以磁盘为准刷新。
 */
async function onVersionRestored(): Promise<void> {
  if (!draft.value || busy.value) return
  const id = draft.value.id
  busy.value = true
  try {
    const fresh = await loadHarness(id)
    draft.value = fresh
    baseline.value = JSON.stringify(fresh)
    if (activeIndex.value >= fresh.connectors.length) {
      activeIndex.value = fresh.connectors.length ? 0 : -1
    }
    pinEditing.value = false
    await Promise.all([loadPins(), loadWires(), loadGroups(), loadBom(), loadList(), history.load()])
    reloadKey.value += 1
  } catch (err) {
    toastError(err, '刷新整束')
  } finally {
    busy.value = false
  }
}

async function remove(): Promise<void> {
  const doc = draft.value
  if (!doc) return
  // 别的线束可能配对到本束的接插件：删完整条线束一身干净，对端红一片
  const impact = await harnessImpact('harness', doc.id, doc.id).catch(() => null)
  const warned = needsImpactConfirm(impact)
  const message = warned
    ? `${impactMessage(impact!, '删除线束')}\n\n整条线束进回收站（不是真删）。`
    : `删除线束「${doc.code}」？整条线束会进回收站（不是真删）。`
  if (
    !(await confirmAction(message, {
      danger: true,
      confirmText: '删除',
      preformatted: warned
    }))
  ) {
    return
  }
  try {
    await deleteHarness(doc.id)
    draft.value = null
    baseline.value = ''
    pinSet.value = null
    activeIndex.value = -1
    closeOverlays()
    wires.load([], [], null, [])
    bom.value = null
    history.clear()
    reloadKey.value += 1
    await loadList()
    toastOk('已移入回收站')
  } catch (err) {
    toastError(err, '删除线束')
  }
}

/**
 * 加一个接插件：先定孔数，护套型号可选。
 *
 * 不选型号时建的是「未绑定型号」的占位接插件，孔位仍按孔数铺；
 * 之后在属性弹窗里绑定护套型号，孔数会按型号的孔数保留同号孔并追加 / 裁掉多余孔。
 */
function addConnector(model: string, cavities: number): void {
  if (!draft.value) return
  const count = Math.floor(Number(cavities))
  if (!(count > 0)) {
    toastError('孔数必须大于 0', '加接插件')
    return
  }
  const part = model.trim() ? housings.value.find((item) => item.code === model) : null
  if (model.trim() && !part) {
    toastError('电器库里没有这个护套：先录进去，或者暂不绑定型号', '加接插件')
    return
  }
  const row: ConnectorRow = {
    id: '',
    code: '',
    name: '',
    deviceId: '',
    role: part?.gender || '',
    model: part?.code ?? '',
    cavities: count,
    mate: '',
    pinMap: '',
    sheets: [],
    remark: ''
  }
  draft.value.connectors.push(row)
  // 加完就选中它：以前只 push 不选，新的一条 id 为空、按 id 选不上，
  // 界面停在「这个接插件还没保存过」，看着像没加成功
  activeIndex.value = draft.value.connectors.length - 1
  pinSet.value = null
  pinDirty.value = false
  pinEditing.value = false
}

/**
 * 删一个接插件。
 *
 * 先查它被谁用着（导线 / 配对件 / 走向节点 / 孔位）：这三类断引用都在别的分区里，
 * 删的当下看不见 —— 等打印图纸才发现「线还画着、头没了」。
 *
 * 草稿里刚加的（id 为空）没人引用得到，直接删；查不出来也不拦（删还是要能删）。
 */
async function removeConnector(index: number): Promise<void> {
  const doc = draft.value
  if (!doc) return
  const target = doc.connectors[index]
  if (!target) return
  const impact = target.id.trim()
    ? await harnessImpact('connector', target.id, doc.id).catch(() => null)
    : null
  const warned = needsImpactConfirm(impact)
  const label = target.code.trim() || target.name.trim() || target.model.trim() || '（未保存）'
  const message = warned ? impactMessage(impact!, '删接插件') : `删除接插件「${label}」？`
  if (
    !(await confirmAction(message, {
      danger: true,
      confirmText: '删除',
      preformatted: warned
    }))
  ) {
    return
  }
  doc.connectors = doc.connectors.filter((item) => item !== target)
  if (index === activeIndex.value) {
    // 删的是当前这条：落到它前一条；删最后一条就落到新的最后一条
    activeIndex.value = doc.connectors.length ? Math.min(index, doc.connectors.length - 1) : -1
    pinEditing.value = false
    void loadPins()
  } else if (index < activeIndex.value) {
    // 删的是它前面那条：后面全往前挪一位，下标不跟着减，选中的人会悄悄换掉
    activeIndex.value -= 1
  }
}

/** 从只读孔位表进入编辑：先清掉上一轮残留的脏标记。 */
function startPinEdit(): void {
  pinDirty.value = false
  pinEditing.value = true
}

/** 退出编辑并丢弃改动：编辑是就地改 `pins`，必须重读磁盘那份才会真的还原。 */
async function discardPinEdit(): Promise<void> {
  pinEditing.value = false
  if (pinDirty.value) await loadPins()
  pinDirty.value = false
}

/** 取消编辑：有改动先确认，确认后回到只读并重新读盘。 */
async function cancelPins(): Promise<void> {
  if (pinBusy.value) return
  if (pinDirty.value) {
    const ok = await confirmAction('孔位有未保存的改动，返回只读视图后这些改动会丢失。继续吗？', {
      danger: true,
      confirmText: '放弃修改'
    })
    if (!ok) return
  }
  await discardPinEdit()
}

async function pickConnector(index: number): Promise<void> {
  if (index < 0 || index === activeIndex.value) return
  if (pinEditing.value && pinDirty.value) {
    const ok = await confirmAction('孔位有未保存的改动，换一个接插件就丢了。继续吗？', {
      danger: true,
      confirmText: '放弃修改'
    })
    if (!ok) return
  }
  // 切换接插件统一回到只读视图：另一条默认先看孔位表，再决定要不要编辑。
  pinEditing.value = false
  activeIndex.value = index
  await loadPins()
}

async function openFromDrawer(id: string): Promise<void> {
  navOpen.value = false
  await open(id)
}

async function createdFromDrawer(id: string): Promise<void> {
  navOpen.value = false
  await created(id)
}

async function pickFromConnManage(index: number): Promise<void> {
  connManageOpen.value = false
  await pickConnector(index)
}

function editFromConnManage(index: number): void {
  connManageOpen.value = false
  openConnector(index)
}

/**
 * 重算物料清单。
 *
 * **必须显式重算**：物料是孔位表 + 导线 + 电器库的函数，后端不缓存，
 * 界面也不该假装它会自己更新 —— 改了孔位不重算，看到的就是上一版。
 */
async function loadBom(): Promise<void> {
  if (!draft.value) {
    bom.value = null
    return
  }
  bomBusy.value = true
  try {
    bom.value = await harnessBom(draft.value.id)
  } catch (err) {
    toastError(err, '算物料')
  } finally {
    bomBusy.value = false
  }
}

/**
 * 导出物料清单 CSV。
 *
 * 后端只给文本、不写盘：写哪个目录、叫什么名是用户的决定（与表格块导出同一套）。
 */
async function exportBom(): Promise<void> {
  if (!draft.value || !bom.value?.materials.length) return
  const name = (draft.value.code || '线束').replace(/[\\/:*?"<>|]/g, '')
  try {
    const path = await saveDialogFn({
      defaultPath: `${name}-物料.csv`,
      filters: [{ name: 'CSV', extensions: ['csv'] }]
    })
    if (!path) return
    await writeTextFile(path, await harnessBomCsv(draft.value.id))
    toastOk(`已导出：${path}`)
  } catch (err) {
    toastError(err, '导出物料清单')
  }
}

/** 读导线全表 + 统计 + 历史清单。打开线束、存完孔位之后都要重读。 */
async function loadGroups(): Promise<void> {
  if (!draft.value) {
    groupRows.value = []
    return
  }
  try {
    groupRows.value = (await harnessGroups(draft.value.id)).groups
  } catch (err) {
    toastError(err, '读线组')
  }
}

/**
 * 线组存过了：删组会把指向它的导线清成未分组（后端做的），这里要跟上。
 *
 * 导线表**有未保存改动时不能重读** —— 那会把草稿冲掉。改成把草稿里已经失效的
 * 线组清掉：不重读、也不让草稿带着一个不存在的组往下存。
 */
async function onGroupsSaved(): Promise<void> {
  await loadGroups()
  if (!wires.dirty.value) {
    await loadWires()
    return
  }
  const alive = new Set(groupRows.value.map((item) => item.id))
  for (const row of wires.rows.value) {
    if (row.group && !alive.has(row.group)) row.group = ''
  }
  wires.touch()
}

async function loadWires(): Promise<void> {
  if (!draft.value) {
    wires.load([], [], null, [])
    treeDoc.value = null
    return
  }
  try {
    // 导线全表与走向树互不依赖：一起发，不再串着等
    const [doc, tree] = await Promise.all([
      harnessWires(draft.value.id),
      // 树是加分项：读不到只是不做「长度 vs 路径」那两条对账，不该连导线都读不出来
      harnessTree(draft.value.id).catch(() => null)
    ])
    wires.load(doc.wires, doc.splices, doc.stats, doc.history)
    treeDoc.value = tree
  } catch (err) {
    toastError(err, '读导线')
  }
}

/**
 * 存导线。
 *
 * 前端先按同一套规则查一遍（`wireIssues`）：能在本地拦住就不必跑一趟后端，
 * 而且提示是逐条列的。后端**仍会再校验**，它才是门。
 */
async function saveWires(): Promise<void> {
  if (!draft.value || wireBusy.value) return
  if (wireIssues.value.length) {
    toastError(wireIssues.value[0], `导线有 ${wireIssues.value.length} 处问题`)
    return
  }
  wireBusy.value = true
  try {
    const doc = await saveHarnessWires(draft.value.id, wires.rows.value, wires.splices.value)
    // 后端补了 id 与线号，必须用它那份替换（自己留着旧的，下次保存会重复分配）
    wires.commit(doc.wires, doc.splices, doc.stats, doc.history)
    // 完成度里包含导线统计，重读一次线束头才准
    const fresh = await loadHarness(draft.value.id)
    draft.value = { ...fresh, connectors: draft.value.connectors }
    baseline.value = JSON.stringify(draft.value)
    await Promise.all([loadBom(), history.load()])
    toastOk(`导线已保存（${doc.wires.length} 根）`)
  } catch (err) {
    toastError(err, '保存导线')
  } finally {
    wireBusy.value = false
  }
}

/**
 * 只存并接点。
 *
 * **不走 `wireIssues`**：并接点页只该为并接点自己的错负责。导线那半（孔不在已用、
 * 线号重复、填了长度没写来源）留给导线页保存时拦 —— 人在修压接点，报「W0003 终点
 * 不在已用孔上」这种话，只会让人以为保存坏了。
 */
async function saveSplices(): Promise<void> {
  if (!draft.value || wireBusy.value) return
  wireBusy.value = true
  try {
    const doc = await saveHarnessSplices(draft.value.id, wires.splices.value)
    if (wires.dirty.value) {
      // 导线页还有没存的改动：只把并接点这一半换成后端那份
      wires.adoptSplices(doc.splices, doc.stats, doc.history)
    } else {
      wires.commit(doc.wires, doc.splices, doc.stats, doc.history)
    }
    const fresh = await loadHarness(draft.value.id)
    draft.value = { ...fresh, connectors: draft.value.connectors }
    baseline.value = JSON.stringify(draft.value)
    await Promise.all([loadBom(), history.load()])
    toastOk(`并接点已保存（${doc.splices.length} 个）`)
  } catch (err) {
    toastError(err, '保存并接点')
  } finally {
    wireBusy.value = false
  }
}

/** 恢复到某份历史快照。恢复本身也会留一份快照，恢复错了还能回去。 */
async function restoreWires(stamp: string): Promise<void> {
  if (!draft.value || wireBusy.value) return
  const ok = await confirmAction(
    `把导线恢复到这个时间点？当前内容会先存成一份新的历史，不会丢。`,
    { danger: true, confirmText: '恢复' }
  )
  if (!ok) return
  wireBusy.value = true
  try {
    const doc = await restoreHarnessWires(draft.value.id, stamp)
    wires.commit(doc.wires, doc.splices, doc.stats, doc.history)
    const fresh = await loadHarness(draft.value.id)
    draft.value = { ...fresh, connectors: draft.value.connectors }
    baseline.value = JSON.stringify(draft.value)
    await Promise.all([loadBom(), history.load()])
    toastOk(`已恢复（${doc.wires.length} 根）`)
  } catch (err) {
    toastError(err, '恢复导线')
  } finally {
    wireBusy.value = false
  }
}

async function savePins(): Promise<void> {
  if (!pinSet.value || !draft.value || pinBusy.value) return
  pinBusy.value = true
  try {
    await saveHarnessPins(draft.value.id, pinSet.value)
    pinDirty.value = false
    pinEditing.value = false
    // 完成度是后端算的，存完重读一次才准
    const doc = await loadHarness(draft.value.id)
    draft.value = { ...doc, connectors: draft.value.connectors }
    baseline.value = JSON.stringify(draft.value)
    await Promise.all([loadBom(), history.load()])
    toastOk('孔位已保存')
  } catch (err) {
    toastError(err, '保存孔位')
  } finally {
    pinBusy.value = false
  }
}

const terminalSeries = ref<string[]>([])

onMounted(async () => {
  await loadList()
  try {
    // 只要护套：接插件 = 护套 + 里面的端子
    housings.value = await listElectric(undefined, '护套')
  } catch (err) {
    toastError(err, '读电器库')
  }
  try {
    // 端子系列只作孔位表的候选；读不到就当空，那一格仍可手写
    const parts = await listElectric(undefined, '端子')
    terminalSeries.value = [...new Set(parts.map((part) => part.series.trim()).filter((series) => series !== ''))].sort(
      (a, b) => a.localeCompare(b, 'zh')
    )
  } catch {
    terminalSeries.value = []
  }
  await applyNav()
})

/**
 * 从反查页跳过来：「打开这条线束 + 选中这个接插件」。
 *
 * 意图由 `app.requestNav` 留下、这里取走。**没选中就跳过来等于没跳** ——
 * 人点的是某个接插件，落到第一条接插件上会以为数据错了。
 */
async function applyNav(): Promise<void> {
  const intent = app.consumeNav('harness')
  if (!intent?.harnessId) return
  await open(intent.harnessId)
  const target = intent.connector
  const at = target ? draft.value?.connectors.findIndex((item) => item.id === target) ?? -1 : -1
  if (at >= 0) {
    activeIndex.value = at
    pinEditing.value = false
    // 原理图跳过来会带 `wires` / `pins` / `connectors`：落到对应分区；
    // 没带或带了不存在的页签仍按老习惯落到「接插件 / 孔位」。
    const wants = intent.tab === 'connectors' ? 'pins' : (intent.tab ?? 'pins')
    tab.value = tabs.value.some((item) => item.id === wants) ? wants : 'pins'
    await loadPins()
    if (tab.value === 'wires' || tab.value === 'splices') await loadWires()
  }
}

// 已经在本页时再跳一次也要动（工具页没换，onMounted 不会再跑）
watch(
  () => app.pendingNav,
  (intent) => {
    if (intent?.tool === 'harness') void applyNav()
  }
)
</script>

<template>
  <div class="view" :class="{ tablet }">
    <div class="body">
      <HarnessNav
        v-if="!tablet"
        :rows="rows"
        :active-id="draft?.id ?? ''"
        @open="open"
        @refresh="loadList"
        @created="created"
      />

      <section class="pane detail-pane">
        <template v-if="draft">
          <HarnessHead
            :doc="draft"
            :dirty="docDirty"
            :busy="busy"
            :stats="headStats"
            :tablet="tablet"
            :score="headScore"
            @save="saveDoc"
            @remove="remove"
            @history="openHistory"
            @nav="openNav"
            @inspect="openInspect"
          />

          <HarnessTabs :tabs="tabs" :active="tab" @pick="tab = $event" />

          <div class="tabbody">
            <div v-show="tab === 'pins'" class="tabpanel pins" :class="{ 'pins-tablet': tablet }">
              <!-- 平板：接插件目录压成横向胶囊条，宽度还给孔位表；新增 / 编辑 / 删除进「管理」浮层 -->
              <HarnessConnectorStrip
                v-if="tablet"
                :connectors="draft.connectors"
                :active="activeIndex"
                @pick="pickConnector"
                @manage="openConnManage"
              />

              <ConnectorNav
                v-if="!tablet"
                :connectors="draft.connectors"
                :active="activeIndex"
                :housings="housings"
                :pin-sets="draft.pins"
                @pick="pickConnector"
                @add="addConnector"
                @remove="removeConnector"
                @edit="openConnector"
              />

              <div class="pin-pane">
                <PinTable
                  v-if="pinEditing && connector && connector.id && pins.length"
                  :pins="pins"
                  :cavities="connector.cavities"
                  :ctx="connectorCtx"
                  :fuses="power.fuses.value"
                  :grounds="power.grounds.value"
                  :devices="pickers.devices.value"
                  :series="terminalSeries"
                  :usage="pinUsage"
                  :padded="pinPadded"
                  :busy="pinBusy"
                  :dirty="pinDirty"
                  @dirty="pinDirty = true"
                  @save="savePins"
                  @cancel="cancelPins"
                />
                <PinTableView
                  v-else-if="connector && connector.id && pins.length"
                  :connector="connector"
                  :pins="pins"
                  :wires="wires.rows.value"
                  :connectors="draft.connectors"
                  :splices="wires.splices.value"
                  :pin-sets="draft.pins"
                  :housing="connectorHousing"
                  @edit="startPinEdit"
                />
                <el-empty
                  v-else-if="draft.connectors.length"
                  description="这个接插件还没保存过：先点上面的「保存」，孔位会按孔数自动铺好"
                  :image-size="70"
                />
                <el-empty
                  v-else
                  description="先加一个接插件，孔位表按它的孔数生成"
                  :image-size="70"
                />
              </div>
            </div>

            <div v-show="tab === 'wires'" class="tabpanel">
              <WireTable
                :rows="wires.rows.value"
                :splices="wires.splices.value"
                :groups="endpointGroupList"
                :wire-groups="groupRows"
                :options="endpointList"
                :history="wires.history.value"
                :issues="wireIssues"
                :row-issues="wireRowIssues"
                :stats="wireStat"
                :busy="wireBusy"
                :dirty="wires.dirty.value"
                :can-undo="wires.canUndo.value"
                :can-redo="wires.canRedo.value"
                @checkpoint="wires.checkpoint()"
                @dirty="wires.touch()"
                @add="wires.add()"
                @remove="wires.remove($event)"
                @add-splice="wires.addSplice()"
                @remove-splice="wires.removeSplice($event)"
                @undo="wires.undo()"
                @redo="wires.redo()"
                @save="saveWires"
                @restore="restoreWires"
                @groups="tab = 'groups'"
                @splices="tab = 'splices'"
              />
            </div>

            <!-- 并接点：一行一个压接点，进几根 / 出几根 / 具体哪几根线 -->
            <div v-show="tab === 'splices'" class="tabpanel">
              <SplicePanel
                :splices="wires.splices.value"
                :wires="wires.rows.value"
                :connectors="draft.connectors"
                :dirty="wires.dirty.value"
                :busy="wireBusy"
                @add="wires.addSplice()"
                @remove="wires.removeSplice($event)"
                @dirty="wires.touch()"
                @checkpoint="wires.checkpoint()"
                @save="saveSplices"
              />
            </div>

            <!-- 线组：原来是导线页工具条上的弹窗，现在和连接 / 物料同级 -->
            <div v-show="tab === 'groups'" class="tabpanel">
              <GroupPanel
                :harness-id="draft.id"
                :connectors="draft.connectors"
                :reload-key="reloadKey"
                @saved="onGroupsSaved"
              />
            </div>

            <div v-show="tab === 'tree'" class="tabpanel">
              <TreeEditor
                :harness-id="draft.id"
                :title="`${draft.code} ${draft.name}`.trim()"
                :connectors="draft.connectors"
                :reload-key="reloadKey"
                :active="tab === 'tree'"
                :allow-multi-window="allowMultiWindow"
                @summary="treeSummary = $event"
              />
            </div>

            <div v-show="tab === 'link'" class="tabpanel">
              <ConnectionPanel
                :harness-id="draft.id"
                :connectors="draft.connectors"
                :wires="wires.rows.value"
                :reload-key="reloadKey"
                @summary="mateSummary = $event"
              />
            </div>

            <div v-show="tab === 'bom'" class="tabpanel">
              <BomTable :bom="bom" :busy="bomBusy" @refresh="loadBom" @export="exportBom" />
            </div>

            <div v-show="tab === 'progress'" class="tabpanel">
              <ProgressPanel
                :progress="draft.progress"
                :wires="wires.stats.value"
                :extra="{
                  pins: pinCount,
                  matesOpen: mateSummary.open,
                  matesTotal: mateSummary.total,
                  treeNodes: treeSummary.nodes,
                  treeConnectors: draft.connectors.length
                }"
                @badge="todoCount = $event"
                @goto="tab = $event"
              />
            </div>
          </div>
        </template>

        <template v-else>
          <div v-if="tablet" class="empty-tablet">
            <el-empty description="打开线束清单，选一条或新建一条" :image-size="80" />
            <button type="button" class="empty-action" @click="openNav">打开线束清单</button>
          </div>
          <el-empty v-else description="左边选一条线束，或者新建一条" :image-size="80" />
        </template>

        <!-- 平板按需浮层（方案 A）：不遮整屏蒙层，只放一层点击空白收起的透明层 -->
        <div
          v-if="tablet && (navOpen || inspOpen || connManageOpen)"
          class="pop-catch"
          @click="closeOverlays"
        />

        <HarnessTabletSheets
          v-if="tablet"
          :rows="rows"
          :active-id="draft?.id ?? ''"
          :connectors="draft?.connectors ?? []"
          :active="activeIndex"
          :housings="housings"
          :pin-sets="draft?.pins ?? []"
          :nav-open="navOpen"
          :conn-open="connManageOpen && !!draft"
          @close="closeOverlays"
          @refresh="loadList"
          @open="openFromDrawer"
          @created="createdFromDrawer"
          @pick="pickFromConnManage"
          @add="addConnector"
          @remove="removeConnector"
          @edit="editFromConnManage"
        />

        <HarnessInspector
          v-if="tablet && draft && inspOpen"
          sheet
          :doc="draft"
          :stats="headStats"
          :tabs="tabs"
          :active-tab="tab"
          :wires="wires.stats.value"
          :tree="treeSummary"
          :mates="mateSummary"
          :bom="bom"
          :history="history.entries.value"
          :history-loading="history.loading.value"
          @goto="goTabFromSheet"
          @history="openHistory"
          @close="inspOpen = false"
        />
      </section>

      <!-- 桌面端第三栏：线束检查器（方案 A 仍保留三栏，收起是独立圆角窄轨） -->
      <HarnessInspector
        v-if="!tablet && draft"
        v-model:folded="inspFold"
        :doc="draft"
        :stats="headStats"
        :tabs="tabs"
        :active-tab="tab"
        :wires="wires.stats.value"
        :tree="treeSummary"
        :mates="mateSummary"
        :bom="bom"
        :history="history.entries.value"
        :history-loading="history.loading.value"
        @goto="goTab"
        @history="openHistory"
      />
    </div>

    <ConnectorDialog
      v-model="showConnector"
      :connector="editTarget"
      :housings="housings"
      :harness-id="draft?.id ?? ''"
      :devices="pickers.devices.value"
      :mates="pickers.mates.value"
      :pins="editTargetPins"
      :wires="wires.rows.value"
      :create-device="pickers.createDevice"
      @save="applyConnector"
    />

    <HarnessHistoryDialog
      v-if="draft"
      v-model="showHistory"
      :harness-id="draft.id"
      :harness-label="`${draft.code} ${draft.name}`.trim()"
      @restored="onVersionRestored"
    />
  </div>
</template>

<style scoped>
/*
 * 方案 A · 清爽工作台
 * 桌面：保留三栏（左清单卡片 + 中央详情卡片 + 右检查器卡片），卡片之间露出工作区底色；
 * 平板：单栏详情铺满宽度，线束清单 / 接插件管理 / 检查器都改成卡片内按需浮层。
 */
.view {
  flex: 1;
  min-height: 0;
  display: flex;
  flex-direction: column;
  padding: 8px 10px;
  gap: var(--space-3);
  background: var(--color-bg);
  box-sizing: border-box;
}

.body {
  flex: 1;
  min-height: 0;
  display: flex;
  align-items: stretch;
  gap: var(--space-3);
}

.pane {
  display: flex;
  flex-direction: column;
  min-height: 0;
}

/* 桌面端接插件目录：贴在详情卡片左侧，保留细分隔线，不再自己套一层圆角 */
.cnav {
  background: var(--color-surface-subtle);
  border-right: 1px solid var(--color-border-subtle);
}

.detail-pane {
  position: relative;
  flex: 1;
  min-width: 0;
  overflow: hidden;
  background: var(--color-surface);
  border: 1px solid var(--color-border-subtle);
  border-radius: var(--radius-panel);
  box-shadow: var(--shadow-sm);
}

/*
 * 分区内容：一次全部挂上，用 `v-show` 切换。
 *
 * 不用 `v-if`：走向与连接各自持草稿（没存就换回来会丢），挂掉再挂就白改了；
 * 而且每次切回来都要把全部线束的孔位重读一遍。
 */
.tabbody {
  flex: 1;
  min-height: 0;
  display: flex;
}

.tabpanel {
  flex: 1;
  min-width: 0;
  min-height: 0;
  display: flex;
  flex-direction: column;
  overflow: hidden;
}

.tabpanel.pins {
  flex-direction: row;
}

/* 平板：接插件横条在上、孔位表在下，目录宽度全还给表 */
.tabpanel.pins-tablet {
  flex-direction: column;
}

/* 左：接插件目录（可收起）；右：孔位表（默认只读，编辑入口在只读页右上） */
.pin-pane {
  flex: 1;
  min-width: 0;
  min-height: 0;
  display: flex;
  flex-direction: column;
}

/* 平板按需浮层的透明点击层：清单 / 接插件管理 / 检查器共用，其余浮层样式在各自组件 */
.pop-catch {
  position: absolute;
  inset: 0;
  z-index: 30;
  background: transparent;
}

/* ── 平板空态：没有常驻清单时，给一个明确的打开入口 ─────────────────── */
.empty-tablet {
  flex: 1;
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  gap: 4px;
  padding: 20px;
}

.empty-action {
  height: 40px;
  padding: 0 16px;
  border: 0;
  border-radius: var(--radius-control);
  background: var(--color-accent);
  color: var(--color-text-on-accent);
  font: inherit;
  font-size: var(--font-size-md);
  font-weight: var(--font-weight-medium);
  cursor: pointer;
}
</style>
