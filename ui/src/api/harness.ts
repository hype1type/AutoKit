/**
 * 线束接口（对应 carre-tauri 的 commands/harness.rs）。
 *
 * **业务规则不在这里**：孔号生成、id 与编号分配、三态语义、成环校验全在
 * `carre_core::harness`。前端只负责把「人改了什么」原样传回去 ——
 * 在前端抄一份孔号规则，就会和「以后批量导入走的那条路」算出不同结果。
 */

import { call } from './ipc'

/**
 * 当前项目。**线束命令一律挂在项目下**（`harness/p-0001/…`），项目由这里统一注入。
 *
 * 为什么集中在一处，而不是 28 个函数各加一个参数：
 *
 * 1. 漏一个就静默读写到别的项目 —— 这是最难查的一类（数据看着都在，
 *    只是某一天「B 项目里多了一条我没画过的线束」）；
 * 2. 请求在飞的时候切项目：`harnessCall` 用的是**发起那一刻**的项目，
 *    所以旧请求带的是旧 id，后端还有一道「目录归属」校验兜住（`store::save`）。
 *
 * 空串 = 还没选项目，这时**一个请求都不发**，直接给出人能读懂的拒绝。
 */
let currentProject = ''

/** 选中 / 切换项目时调一次（`stores/app.ts` 的 `pickProject`）。 */
export function setHarnessProject(id: string): void {
  currentProject = id.trim()
}

/** 现在挂的是哪个项目（排查用；不要拿它当业务判据）。 */
export function harnessProject(): string {
  return currentProject
}

function harnessCall<T>(cmd: string, args: Record<string, unknown> = {}): Promise<T> {
  if (!currentProject) {
    return Promise.reject('还没有选中项目：线束、器件、电源分配都挂在项目下，先在标题栏建一个')
  }
  return call<T>(cmd, { project: currentProject, ...args })
}

/** 清单里的一行（读 `harness/index.json`，不碰 meta）。 */
export interface HarnessRow {
  id: string
  code: string
  name: string
  connectorCount: number
  remark: string
}

/** 接插件。`id` 为空表示新加的行（后端会分配 id 与编号）。 */
export interface ConnectorRow {
  id: string
  code: string
  /** 名称：给人看的（「顶灯 1」「行李架总插头」），图纸上写在编号下面；空 = 显示型号。 */
  name: string
  deviceId: string
  role: string
  /** 电器库里的件号 —— 不是自由文本，型号必须能追到库里那条。 */
  model: string
  cavities: number
  mate: string
  pinMap: string
  /** 画在哪几张图上（`图号/页次`）。导线从两端接插件继承，不单独填。 */
  sheets: string[]
  remark: string
}

/** 孔位三态。**「空置」和「预留」不能合并**：只有空置要装盲堵。 */
export type PinState = '已用' | '空置' | '预留'

/** 一个孔。线径是 `mm² × 100` 的整数（150 = 1.5 mm²）。 */
export interface PinRow {
  no: string
  state: string
  /** 信号名：**存用户原文，不回写**（`CAN-H` 就留着 `CAN-H`）。比对用 `code`。 */
  signal: string
  /** 规范代号（`30` / `CAN_H`）：由信号规则解析出的归一键，查重与匹配用；空 = 还没归到规则。 */
  code: string
  desc: string
  /** 描述来源：`规则` / `手动` / `沿用`，空 = 老数据。手动改过的不再自动覆盖。 */
  descSrc: string
  kind: string
  dir: string
  currentMa: number | null
  wire: number | null
  terminal: string
  /** 供电来源：保险丝 id（`f-0001`），空 = 没指定。只有「电源」孔用（§21）。 */
  fuse: string
  /** 接地点 id（`gp-0001`），空 = 没指定。只有「接地」孔用（§21）。 */
  ground: string
  remark: string
}

/** 一个接插件的孔位表：配置名 → 孔位（v1 只有「标准」）。 */
export interface PinSetRow {
  connector: string
  configs: Record<string, PinRow[]>
}

/** 完成度：只统计「缺什么」，不判对错。 */
export interface ProgressRow {
  connectors: number
  missingPins: number
  pinsWithoutSignal: number
  blankPins: number
  reservedPins: number
}

/** 打开一条线束时的全部内容。 */
export interface HarnessDoc {
  id: string
  code: string
  name: string
  remark: string
  drawings: string[]
  connectors: ConnectorRow[]
  pins: PinSetRow[]
  progress: ProgressRow
}

/**
 * 一根导线。`id` / `no` 为空表示新行（后端会一起分配 `w-0001` 与 `W0001`）。
 *
 * 端点是**两段引用**：接插件 id + 孔号。用 id 不用编号 —— 编号会改。
 * 长度是 mm 整数，线径是 `mm² × 100`；**填了长度就必须写来源**，否则图纸上
 * 那条长度看着可信、其实是拍的（`docs/harness-model.md` §3.4.1）。
 */
export interface WireRow {
  id: string
  no: string
  fromConnector: string
  fromPin: string
  /** 起点是并接点时：节点 id（`n-0007`），此时上面两项为空（§23）。 */
  fromNode: string
  toConnector: string
  toPin: string
  /** 终点是并接点时的节点 id。 */
  toNode: string
  wire: number | null
  color: string
  color2: string
  lengthMm: number | null
  lengthSrc: string
  group: string
  segments: string[]
  remark: string
}

/** 导线统计：只统计「缺什么」，不判对错。 */
export interface WireStatsRow {
  total: number
  noWire: number
  noLength: number
  noLengthSrc: number
  dangling: number
  duplicateNo: number
}

/** 一份历史快照的摘要（只要时间与行数，内容在恢复时才取）。 */
export interface WireHistoryRow {
  stamp: string
  at: string
  rows: number
}

/** 导线页要的全部。 */
/** 一个并接点：几根导线在这里是通的（§23）。 */
export interface SpliceRow {
  /** 空的由后端分配（`n-0007`）。 */
  id: string
  /** 图上标的字（`466`）。名称重复会被后端挡住。 */
  name: string
}

export interface WireDoc {
  wires: WireRow[]
  /** 本束的并接点：导线端点可以从里面选。 */
  splices: SpliceRow[]
  stats: WireStatsRow
  history: WireHistoryRow[]
}

/** 一行物料。用量是**从孔位表推出来的**，库里只回答「用哪一个」。 */
export interface MaterialRow {
  /** 护套 / 端子 / 防水栓 / 盲堵 / 导线。 */
  kind: string
  /** 件号；导线这一行是线径标签（它不是库件）。 */
  code: string
  name: string
  qty: number
  unit: string
  /** 长度合计（mm），只有导线填。 */
  lengthMm: number
  /** 用在哪：接插件编号。 */
  usedIn: string[]
  /** 备注：导线行记长度来源。 */
  remark: string[]
}

/** 物料清单。**现算，不落盘** —— 存一份必然和孔位表不同步。 */
export interface BomRow {
  materials: MaterialRow[]
  /** 算不出来 / 算不全的地方。界面上必须显示，不许折叠。 */
  gaps: string[]
  wireCount: number
  wireLengthMm: number
  wireNoLength: number
  wireNoSrc: number
}

export type TreeNodeKind = '接插件' | '分支点' | '过孔' | '固定点'

/**
 * 走向树的一个节点。`id` 为空表示新节点（后端分配 `n-0001`）。
 *
 * **没有坐标**：布局是「树 → 坐标」的纯函数（`ui/src/ui/harnessTree.ts`），
 * 换个画布不该改数据（`docs/harness-model.md` §8 第 3、5 条）。
 */
export interface TreeNodeRow {
  id: string
  kind: string
  /** 接插件 id（只有接插件类节点才有）。 */
  connector: string
  name: string
  /** 备注：分支点等节点的补充说明，图纸上会显示。 */
  remark?: string
  coord: string
}

/** 走向树的一条边。长度 mm 整数；**填了就必须有来源**。 */
export interface TreeSegmentRow {
  id: string
  from: string
  to: string
  lengthMm: number | null
  lengthSrc: string
  wrap: string
  /**
   * 这一段从上级往哪个方向走：`上` / `下` / `右`，空 = 自动。
   *
   * **方向不是坐标**：它只说朝哪边，走多远由 `lengthMm` 定，画在哪仍由布局函数算。
   * 老数据没有这个字段（`undefined`），按自动处理，图与以前完全一致。
   */
  dir?: string
}

/** 走向页要的全部：节点 + 分支段 + 能不能画。 */
export interface TreeDoc {
  nodes: TreeNodeRow[]
  segments: TreeSegmentRow[]
  /** 空 = 能画；有内容时界面必须显示（画不出来就是画不出来）。 */
  problems: string[]
}

/** 器件（全局，跨线束：一个 ECU 的 A/B/C 三个插头可能分属三条线束）。 */export interface DeviceRow {
  id: string
  tag: string
  name: string
  category: string
  systemTag: string
  location: string
  coord: string
  remark: string
}

export const listHarness = () => harnessCall<HarnessRow[]>('harness_list')

export const loadHarness = (id: string) => harnessCall<HarnessDoc>('harness_load', { id })

export const createHarness = (code: string, name: string) =>
  harnessCall<HarnessRow>('harness_create', { code, name })

export const saveHarness = (harness: HarnessDoc) =>
  harnessCall<HarnessRow>('harness_save', { harness })

export const deleteHarness = (id: string) => harnessCall<boolean>('harness_delete', { id })

/** 读孔位；文件不存在时后端会按孔数铺好一张空表返回。 */
export const harnessPins = (harnessId: string, connectorId: string) =>
  harnessCall<PinSetRow>('harness_pins', { harnessId, connectorId })

export const saveHarnessPins = (harnessId: string, pins: PinSetRow) =>
  harnessCall<PinSetRow>('harness_save_pins', { harnessId, pins })

/** 读导线全表（后端按分片拼起来）+ 统计 + 历史清单。 */
export const harnessWires = (harnessId: string) =>
  harnessCall<WireDoc>('harness_wires', { harnessId })

/**
 * 存导线全表（**并接点跟着一次存**）。
 *
 * 分开存会出现「并接点存了、导线没存」或者反过来 —— 而反过来那半，导线指向的
 * 节点根本不存在。后端先补 id / 线号，再校验（端点、线号唯一、长度来源、并接点重名）。
 */
export const saveHarnessWires = (harnessId: string, wires: WireRow[], splices: SpliceRow[]) =>
  harnessCall<WireDoc>('harness_save_wires', { harnessId, wires, splices })

/**
 * 只存并接点（**不看导线表**）。
 *
 * 并接点页改一个名字，不该因为某根导线「终点不在已用孔上」被整表校验挡住 ——
 * 导线的问题留给导线页保存时拦。这里只判并接点自己：重名、删掉还接着线的点。
 */
export const saveHarnessSplices = (harnessId: string, splices: SpliceRow[]) =>
  harnessCall<WireDoc>('harness_save_splices', { harnessId, splices })

/** 恢复到某份历史快照（恢复本身也会留一份快照，恢复错了还能回去）。 */
export const restoreHarnessWires = (harnessId: string, stamp: string) =>
  harnessCall<WireDoc>('harness_restore_wires', { harnessId, stamp })

// ─────────────────────── 整束版本历史与对比 ───────────────────────

/** 整束快照的摘要（清单与对比两端共用）。`stamp` 空 = 当前内容。 */
export interface HarnessVersionInfo {
  stamp: string
  at: string
  code: string
  name: string
  connectors: number
  pins: number
  wires: number
  nodes: number
  segments: number
}

export interface HarnessHistory {
  current: HarnessVersionInfo
  /** 新的在前。 */
  entries: HarnessVersionInfo[]
}

export interface DiffField {
  field: string
  before: string
  after: string
}

export interface DiffRow {
  change: 'added' | 'removed' | 'changed'
  label: string
  note: string
  fields: DiffField[]
}

export interface DiffSection {
  key: string
  title: string
  added: number
  removed: number
  changed: number
  rows: DiffRow[]
}

export interface HarnessDiff {
  left: HarnessVersionInfo
  right: HarnessVersionInfo
  totalChanges: number
  sections: DiffSection[]
}

/** 整束历史清单（当前状态 + 历史快照）。 */
export const harnessHistory = (harnessId: string) =>
  harnessCall<HarnessHistory>('harness_history', { harnessId })

/**
 * 对比两份整束快照；`rightStamp` 为空 = 和当前磁盘内容比。
 * 对比是后端读两份快照现算的，前端不再抄一套差异规则。
 */
export const harnessCompare = (harnessId: string, leftStamp: string, rightStamp: string) =>
  harnessCall<HarnessDiff>('harness_compare', { harnessId, leftStamp, rightStamp })

/** 恢复整束到某份历史快照；恢复前当前状态会先留一份新快照。 */
export const restoreHarnessVersion = (harnessId: string, stamp: string) =>
  harnessCall<HarnessDoc>('harness_restore_version', { harnessId, stamp })

/** 物料清单：从孔位 + 导线 + 电器库现算。 */
export const harnessBom = (harnessId: string) => harnessCall<BomRow>('harness_bom', { harnessId })

/** 物料清单的 CSV 文本（**不由后端写盘**：写哪个目录是用户的决定）。 */
export const harnessBomCsv = (harnessId: string) =>
  harnessCall<string>('harness_bom_csv', { harnessId })

/** 走向树（节点 + 分支段 + 问题清单）。布局在界面层算，后端不管坐标。 */
export const harnessTree = (harnessId: string) => harnessCall<TreeDoc>('harness_tree', { harnessId })

/** 存走向树。后端先补 id（`n-` / `s-`），再校验环、多上级、悬空边。 */
export const saveHarnessTree = (
  harnessId: string,
  nodes: TreeNodeRow[],
  segments: TreeSegmentRow[]
) => harnessCall<TreeDoc>('harness_save_tree', { harnessId, nodes, segments })

/**
 * 「按接插件铺一版」走向（每插件一个节点串成链）。
 *
 * `force = false`：只在还没有走向时可用 —— 它是猜的初版，不该覆盖人改过的那棵。
 * `force = true`：人明确点了「重铺」并确认过。结构节点与段长推倒重来，但**接插件节点的
 * id 由后端沿用**（导线端点存的就是节点 id，换号等于把导线表全弄坏）。
 */
export const seedHarnessTree = (harnessId: string, force = false) =>
  harnessCall<TreeDoc>('harness_seed_tree', { harnessId, force })

export const listDevices = () => harnessCall<DeviceRow[]>('harness_devices')

export const harnessDeviceDoc = () => harnessCall<DeviceDoc>('harness_device_doc')

export const saveDevice = (device: DeviceRow) => harnessCall<DeviceRow>('harness_save_device', { device })

export const removeDevice = (id: string) => harnessCall<boolean>('harness_remove_device', { id })

// ─────────────────────── 配对 / 全路径（跨线束） ───────────────────────

/**
 * 一行配对信息。
 *
 * `key` 是接插件自己的引用（`h-0002/c-0001`），配对下拉的取值就用它 ——
 * **不能只用接插件 id**：接插件 id 只在一条线束里唯一，每条都从 `c-0001` 开始。
 */
export interface MateRow {
  id: string
  key: string
  harnessId: string
  harnessCode: string
  code: string
  /** 接插件名称（图纸上写在编号下面）。 */
  name: string
  role: string
  model: string
  cavities: number
  deviceId: string
  /** 配对件的引用（`h-0002/c-0001`）；空 = 没配。 */
  mate: string
  pinMap: string
  /** 未配对 / 已配对 / 单向 / 悬空（后端算的，前端不自己推）。 */
  state: string
  mateCode: string
  mateHarness: string
}

/** 一个器件 + 它的接插件（跨线束）。 */
export interface DeviceConnRow {
  id: string
  tag: string
  name: string
  category: string
  systemTag: string
  location: string
  coord: string
  remark: string
  connectors: MateRow[]
}

/** 器件页全量：器件 + 跨线束挂接 + 没挂器件/失效引用 + 问题。 */
export interface DeviceDoc {
  devices: DeviceConnRow[]
  orphans: MateRow[]
  problems: string[]
}

/** 全路径上的一站。 */
export interface TraceHopRow {
  harness: string
  connector: string
  pin: string
  signal: string
  /** 到达这一站用的线号；空 = 穿过配对件过来的。 */
  wire: string
  viaMate: boolean
}

export interface TraceDoc {
  hops: TraceHopRow[]
  notes: string[]
}

/** 连接页：配对表 + 配对问题 + 器件视角。 */
export interface ConnectionsDoc {
  mates: MateRow[]
  problems: string[]
  devices: DeviceConnRow[]
  orphans: MateRow[]
}

/** 全部线束的接插件（配对要跨线束选，所以不能只给本束的）。 */
export const harnessCatalog = () => harnessCall<MateRow[]>('harness_catalog')

export const harnessConnections = (harnessId: string) =>
  harnessCall<ConnectionsDoc>('harness_connections', { harnessId })

/** 从一个端子往后追全路径（穿导线、穿配对件）。 */
export const harnessTrace = (harnessId: string, connector: string, pin: string) =>
  harnessCall<TraceDoc>('harness_trace', { harnessId, connector, pin })

/**
 * 反查结果的一行：图纸 / 接插件 / 导线 / 器件。
 *
 * `search` 是后端拼好的小写串：界面只做 `contains`。前端再拼一套就会出现
 * 「这儿能搜到、那儿搜不到」。
 */
export interface IndexEntryRow {
  kind: string
  title: string
  subtitle: string
  harnessId: string
  harnessCode: string
  /** 点一行跳到线束详情并选中它；图纸 / 器件条目为空。 */
  connector: string
  sheets: string[]
  /** 装配位置 / 坐标。 */
  place: string
  search: string
}

/** 一张图的汇总：图上画了谁的什么。 */
export interface SheetStatRow {
  code: string
  harnesses: string[]
  connectors: number
  wires: number
}

export interface IndexDoc {
  entries: IndexEntryRow[]
  sheets: SheetStatRow[]
  problems: string[]
}

/**
 * 全库反查索引。**一次取全量**，界面自己过滤 —— 筛一次就要把导线从盘上再读一遍，
 * 打字时每敲一个字读一遍是几百毫秒起步。
 */
export const harnessIndex = () => harnessCall<IndexDoc>('harness_index')

// ─────────────────────── 变更影响（删之前看引用） ───────────────────────

/** 一条影响。`level`：`断引用`（别处会报红）/ `一起没了`（数据跟着消失）。 */
export interface ImpactItemRow {
  kind: string
  level: string
  place: string
  detail: string
}

export interface ImpactDoc {
  target: string
  items: ImpactItemRow[]
  /** 会留断引用的条数。 */
  broken: number
  /** 不留断引用、但会跟着没的条数。 */
  lost: number
}

/** 查影响的目标：接插件 / 器件 / 线束 / 电器库件。 */
export type ImpactKind = 'connector' | 'device' | 'harness' | 'part'

/**
 * 删之前「谁在用着它」。
 *
 * 接插件和线束必须带 `harnessId`（接插件 id 只在一束里唯一）。**只查询、不拦截**：
 * 删不删由人定，这一层只把「删了会怎样」说清。
 */
export const harnessImpact = (kind: ImpactKind, id: string, harnessId = '') =>
  harnessCall<ImpactDoc>('harness_impact', { kind, id, harnessId })

// ─────────────────────── 线组（双绞 / 屏蔽） ───────────────────────

/**
 * 一个线组。`members` 是**后端从导线表反查出来的线号** —— 线组自己不存成员，
 * 存一份就必然和导线表对不上（和 BOM 不落盘是同一个理由）。
 */
export interface WireGroupRow {
  /** 空的由后端分配（`g-0001`）；导线引用的是它，不是组号。 */
  id: string
  /** 组号（`P1` / `S1`）：图纸上标的就是这个，可改。 */
  code: string
  name: string
  /** 双绞 / 屏蔽 / 双绞屏蔽。 */
  kind: string
  /** 节距 mm（双绞才有；公差写备注）。 */
  pitchMm: number | null
  shield: string
  /** 引出线 `c-0001/3`，空 = 靠屏蔽夹接车身。 */
  drain: string
  remark: string
  members: string[]
}

export interface GroupDoc {
  groups: WireGroupRow[]
  /** 还没分组的导线数。 */
  unassigned: number
  /** 挡保存的问题。 */
  problems: string[]
  /** 只提示的问题（双绞还没成对等）。 */
  notes: string[]
  /** 这次保存把几根线的失效线组清成了未分组。 */
  cleared: number
}

/** 读线组（成员由后端反查）。 */
export const harnessGroups = (harnessId: string) =>
  harnessCall<GroupDoc>('harness_groups', { harnessId })

/**
 * 存线组。删掉的组会把指向它的导线清成未分组 —— 返回的 `cleared` 就是这个数，
 * 必须告诉人（静默改别人的数据比报错更坏）。
 */
export const saveHarnessGroups = (harnessId: string, groups: WireGroupRow[]) =>
  harnessCall<GroupDoc>('harness_save_groups', { harnessId, groups })

// ─────────────────────── 回路图（线维图，§22） ───────────────────────

/** 图上的一侧孔。 */
export interface SchematicPinRow {
  no: string
  signal: string
  /** 功能描述：`车速信号输出(624*8)`。 */
  desc: string
  /** 信号 / 电源 / 接地。 */
  kind: string
}

/** 图上的一根线。 */
export interface SchematicWire {
  id: string
  no: string
  /** 线径 `mm² × 100`；`null` = 没填（图上写 `?`，不是 0）。 */
  size: number | null
  color: string
  color2: string
  /** 线组组号（`P1`），空 = 不在任何组里。 */
  group: string
}

/** 一行 = 一个连了线的孔。 */
export interface SchematicLine {
  near: SchematicPinRow
  far: SchematicPinRow
  farConnector: string
  farCode: string
  wire: SchematicWire
  /** 本端是导线起点（箭头朝外）。 */
  outward: boolean
  /** 对端是并接点（圆点）时非空；此时 `far` 与 `farConnector` 都是空的。 */
  farNode: SchematicSpliceRow | null
}

/** 图上对端的那个圆点。 */
export interface SchematicSpliceRow {
  id: string
  /** 图上标的字（`466`）。 */
  label: string
  /** 这个并接点一共挂了几根线。 */
  wires: number
}

/** 接插件清单里的一行（左上角的选择器）。 */
export interface ConnectorOutlineRow {
  id: string
  code: string
  model: string
  cavities: number
  used: number
  /** 连了线的孔数。和 `used` 差出来的就是数据缺的线。 */
  wired: number
}

/** 一张回路图 + 接插件清单（切接插件时清单不用再取一次）。 */
export interface SchematicDoc {
  connector: string
  code: string
  model: string
  cavities: number
  rows: SchematicLine[]
  /** 预留孔（图上画虚线标「备用」）。 */
  spare: SchematicPinRow[]
  /** 空置孔（要装盲堵，图上不画）。 */
  empty: SchematicPinRow[]
  /** 已用但没接线：图上画不出来，只能列出来。 */
  dangling: SchematicPinRow[]
  notes: string[]
  outline: ConnectorOutlineRow[]
}

/**
 * 画一张回路图。`connector` 空 = 让后端挑一个有线的。
 *
 * 图**不存任何东西**：全是导线表 + 孔位表算出来的，所以这个接口只有读。
 */
export const harnessSchematic = (harnessId: string, connector = '') =>
  harnessCall<SchematicDoc>('harness_schematic', { harnessId, connector })

/**
 * 把画板 canvas 出的 PNG 存到用户选的路径，返回字节数。
 *
 * WebView2 里 `<a download>` 既不弹框也不落盘，出图只能走这条命令。
 */
export const exportBoardPng = (dataBase64: string, path: string) =>
  call<number>('export_png_file', { dataBase64, path })

// ─────────────────────── 电源分配 / 接地（§21） ───────────────────────

/**
 * 一条保险丝。**全局**（`harness/power.json`，跨线束）—— 保险丝盒是整车的一个
 * 零件，一条保险丝下面挂的孔通常跨好几条线束。
 */
export interface FuseRow {
  /** 空的由后端分配（`f-0001`）；孔引用的是它，不是编号。 */
  id: string
  /** 盒子上印的编号（`F01`）。 */
  code: string
  /** 额定电流 mA（与孔的额定电流同一套单位）。`null` = 没填，**不是 0**。 */
  ratingMa: number | null
  /** 片式 / 方体 / MEGA / 主保险。 */
  kind: string
  /** `BAT` / `IG` / `ACC`，或上游保险丝 id。 */
  upstream: string
  place: string
  remark: string
}

/** 一个接地点（全局）。一个搭铁螺柱被几条线束共用是常态。 */
export interface GroundRow {
  id: string
  /** 车身标签上的记号（`G1`）。 */
  code: string
  place: string
  /** 车身搭铁 / 发动机搭铁 / 蓄电池负极 / 模块内部。 */
  kind: string
  /**
   * 固定形式：螺栓搭铁 / 螺纹孔搭铁 / 穿孔螺栓搭铁 / 快插搭铁 / 接地夹 / 编织带。
   * 空 = 没填（按螺栓搭铁的上限判，见 `power.groundCapacity`）。
   */
  mount: string
  remark: string
}

/** 挂在一个保险丝 / 接地点上的孔（跨线束，后端反查出来的）。 */
export interface PinUseRow {
  harnessId: string
  harnessCode: string
  connectorId: string
  connectorCode: string
  pin: string
  signal: string
  desc: string
  /** 电源 / 接地。 */
  kind: string
  currentMa: number | null
  /** 界面上的一行：`HX-0101.C03 的 5 号孔 KL30`。 */
  title: string
}

/** 一条保险丝 + 它下面挂着的孔。 */
export interface FuseUseRow {
  fuse: FuseRow
  members: PinUseRow[]
  /** 下游额定电流之和，mA。 */
  loadMa: number
  /** 上游链路：`[F02, F01, 常电 BAT]`。 */
  chain: string[]
  /** `常电 BAT` / `上游 F01` / `未填`。 */
  sourceText: string
  overload: boolean
}

/** 一个接地点 + 压在它上面的孔。 */
export interface GroundUseRow {
  ground: GroundRow
  members: PinUseRow[]
}

/** 电源分配 / 接地页要的全部。`members` 是后端反查的，传回去时不被使用。 */
export interface PowerDoc {
  fuses: FuseUseRow[]
  grounds: GroundUseRow[]
  /** 类型是「电源」但还没指定保险丝的孔。 */
  barePower: PinUseRow[]
  /** 类型是「接地」但还没指定接地点的孔。 */
  bareGround: PinUseRow[]
  /** **挡保存**的问题。 */
  problems: string[]
  /** **只提示**的问题（还没挂孔、没填额定、负载超过额定）。 */
  notes: string[]
  /** 读某条线束失败时的说明（少一条线束，汇总就不全）。 */
  unreadable: string[]
}

/** 读保险丝 / 接地点与跨线束汇总。 */
export const harnessPower = () => harnessCall<PowerDoc>('harness_power')

/**
 * 存保险丝与接地点。
 *
 * **删掉的保险丝 / 接地点上还挂着孔时会拒存**，并把「谁在用」列出来 ——
 * 悄悄清掉别人的引用，装车时才发现线没保险丝。
 */
export const saveHarnessPower = (fuses: FuseRow[], grounds: GroundRow[]) =>
  harnessCall<PowerDoc>('harness_save_power', { fuses, grounds })
