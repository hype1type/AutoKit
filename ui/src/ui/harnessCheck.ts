/**
 * 电气校验（DRC）：把「人眼在表里对得很累、图上看不出来」的错算出来。
 *
 * 这一层只读数据、不写数据，**纯函数**：界面每次重画都能重算一遍，没有缓存要失效。
 *
 * ## 两套连通关系，不是一个
 *
 * 「电气上通」在不同判断里含义不同，混成一套就会两头出错：
 *
 * - **断路**问的是「这根线接回源了吗」。对**地类网**，搭铁点要可穿透 ——
 *   所有地最终都接车身，两个接地点之间判不通，每条地线都会报「断成 N 段」；
 *   而对**非地类网**，穿地就是错的：一根压到地线上的信号线会被车身「接」到另一处，
 *   报不出「断成两段」，可它其实是**短路到地**，比断路更该报；
 * - **短路**问的是「这两根线碰在一起了吗」。这时搭铁点一律不可穿透 ——
 *   穿过去就等于说「所有地天然短在一起」，还顺手把信号地（31a）和功率地（31）当同一个导体。
 *
 * 所以 `phys`（导线 ∪ 并接点 ∪ 配对件对插）与 `grounded`（`phys` + 车身地）各建一张图，
 * 断路按网的类型选图，短路只看 `phys`。
 *
 * ## 网的闭合域
 *
 * 电源、地、总线本来就跨束分布（一个 `B+` 要穿过每一台接插件、还要接到别的图上），
 * 它们在本束里「不闭合」是常态。所以按信号规则表的 `kind` 分域：
 * `电源 / 接地 / 总线` = `global`（不闭合只报 warn，措辞是「本束内没闭合」），
 * 其余 = `local`（不闭合就是 error，真的装上去不工作）。
 *
 * ## 只报确定的错
 *
 * 数据不全（孔位没填、配对件空着、信号名空）一律不报，否则界面天天一片红，
 * 人就学会无视它了 —— 那比漏报更糟。
 */
import type {
  ConnectorRow,
  FuseRow,
  GroundRow,
  PinRow,
  PinSetRow,
  SpliceRow,
  TreeDoc,
  WireRow
} from '../api/harness'
import type { PartRow } from '../api/connectorLibrary'
import { matchSignal, normSignal } from './signalRules'
import { ampacityOf, ampacityText } from './wireAmpacity'
import { FUSE_PREFIX, GND_PREFIX, externalEndpointLabel, isExternalEndpoint, isGroundEndpoint } from './harnessWire'
import { groundCapacity } from './power'

export type CheckRule =
  | 'pin-missing'
  | 'wire-orphan'
  | 'wire-gauge-mismatch'
  | 'wire-self-loop'
  | 'wire-no-dup'
  | 'wire-length-missing'
  | 'pin-signal-empty'
  | 'fuse-side'
  | 'pin-reserved'
  | 'pin-unwired'
  | 'pin-duplicate'
  | 'net-open'
  | 'net-short'
  | 'mate-mismatch'
  | 'mate-missing'
  | 'splice-thin'
  | 'branch-single'
  | 'branch-dead'
  | 'gnd-crowded'
  | 'gnd-unset'
  | 'pin-terminal-fit'
  | 'pin-terminal-amp'
  | 'pin-wire-amp'
  | 'pin-fanout-amp'
  | 'fuse-match'

/** 这条是「设计错了」还是「工艺上有风险」。界面按它分组，开关也按它。 */
export type CheckFamily = 'electrical' | 'manufacturing'

export interface CheckIssue {
  rule: CheckRule
  family: CheckFamily
  level: 'error' | 'warn'
  /** 一句话结论（列表上就靠它）。 */
  title: string
  /** 为什么、改哪里。 */
  detail: string
  /** 涉及哪几台接插件（画板上标红用）。 */
  connectors: string[]
  /** 涉及的孔，写成 `CN3-4`。 */
  pins: string[]
  /**
   * 涉及的分支段 id。
   *
   * 分支点那两条结论（`branch-single` / `branch-dead`）说的是「这段护套」，
   * 既没有孔也没有台，光靠 `connectors` / `pins` 在图上什么都挑不出来。
   */
  segments?: string[]
  /** 涉及的导线 id（问题中心「定位到导线」直接选中并高亮这几根）。 */
  wires?: string[]
}

export interface CheckInput {
  connectors: ConnectorRow[]
  pins: PinSetRow[]
  wires: WireRow[]
  splices?: SpliceRow[]
  tree?: TreeDoc | null
  /**
   * 接插件库里的端子件。压接范围（`wireLo/wireHi`）与额定电流都在件上，
   * 不在孔上 —— 孔只写系列（`6.3`）。没传 = 这条束没法判压接，不报。
   */
  terminals?: PartRow[]
  /**
   * 本束的搭铁点。导线可以直接以它为端点（`gnd:gp-0001`，§48），
   * 有了它结论里才能写「G1 · 左前轮罩内螺柱」而不是一串内部 id。
   */
  grounds?: GroundRow[]
  /**
   * 本项目的保险丝（全局 `power.json`，跨线束）。`fuse-match` 要拿它的额定电流
   * 去比导线的载流量；没传 = 这条束不判保险丝匹配。
   */
  fuses?: FuseRow[]
}

const RULE_ORDER: CheckRule[] = [
  'wire-orphan',
  'wire-gauge-mismatch',
  'wire-self-loop',
  'wire-no-dup',
  'wire-length-missing',
  'pin-signal-empty',
  'pin-missing',
  'net-short',
  'net-open',
  'pin-duplicate',
  'pin-reserved',
  'pin-unwired',
  'mate-missing',
  'mate-mismatch',
  'splice-thin',
  'branch-single',
  'branch-dead',
  'gnd-crowded',
  'gnd-unset',
  'pin-terminal-fit',
  'pin-terminal-amp',
  'pin-wire-amp',
  'pin-fanout-amp',
  'fuse-side',
  'fuse-match'
]

/**
 * 一个搭铁点上最多能并几根线 —— **按固定形式分档**（§49）。
 *
 * 以前是一刀切 6 根。一刀切两头都错：快插搭铁端子只有 1~2 个孔位，压第 3 根时
 * 判不出来；而接地夹明明只能夹一根，却要等到 7 根才报。
 * 分档表在 `power.groundCapacity`（和「新加一条搭铁点」的默认值放在一起）。
 */
const GND_MOUNT_FALLBACK = '螺栓搭铁'

/** 要跨束分布的网：这几类的「本束内不闭合」只提醒，不当错。 */
const GLOBAL_KINDS = new Set(['电源', '接地', '总线'])

/** 虚拟车身地：所有接地点在判定断路时都接到它上面。 */
const BODY = 'gnd:@body'

/** 端点键：孔是 `连接器|孔号`，并接点是 `node:节点 id`，搭铁点是 `gnd:搭铁点 id`。 */
function endKey(connector: string, pin: string, node: string): string {
  if (connector !== '') return `${connector}|${pin}`
  const text = (node ?? '').trim()
  if (text === '') return ''
  // 搭铁点的键就是 `gnd:gp-0001` 本身 —— 搭铁那一层用的正是这个写法
  // （`grounded.union('gnd:gp-0001', BODY)`），于是「这根线压在哪个螺栓上」
  // 白拿一条到车身的连通，不用再建一张映射表
  if (isExternalEndpoint(text)) return text
  return `node:${text}`
}

/** 端点键 → 给人看的字。搭铁点不带 `|`，不能按 `连接器|孔号` 硬拆。 */
function keyLabel(key: string, label: (connector: string, pin: string) => string, groundName: (id: string) => string): string {
  if (key.startsWith(GND_PREFIX)) return groundName(key.slice(GND_PREFIX.length))
  if (key.startsWith('port:') || key.startsWith('fuse:')) {
    return externalEndpointLabel(key) || key
  }
  if (key.startsWith('node:')) return '并接点'
  const [connector, pin] = key.split('|')
  return label(connector ?? key, pin ?? '')
}

/**
 * 这个孔属于接地网吗。
 *
 * 先按信号规则表认（`GND` / `搭铁` / `负极` 都是 DIN 的 `31`，`kind = 接地`）；
 * 规则表认不出来的再按常见写法兜一道 —— 老数据里常有没进规则表的写法。
 */
export function isGroundSignal(signal: string): boolean {
  if ((signal ?? '').trim() === '') return false
  const hit = matchSignal(signal)
  if (hit !== null) return hit.rule.kind === '接地'
  const key = normSignal(signal)
  return key === '31' || key === '31A' || key === 'GND' || key === 'GROUND' || key === 'EARTH'
}

/** 这个网的闭合域：电源/地/总线跨束，其余要求在本束内闭合。 */
export function netScopeOf(signal: string): 'global' | 'local' {
  const hit = matchSignal(signal)
  return hit !== null && GLOBAL_KINDS.has(hit.rule.kind ?? '') ? 'global' : 'local'
}

/**
 * `1-2,2-1` → `Map(1→2, 2→1)`。没填 = 同号对同号。
 *
 * 格式不对的项直接忽略：一个手误不该把整张校验打崩。
 */
export function parsePinMap(text: string): Map<string, string> {
  const out = new Map<string, string>()
  for (const part of (text ?? '').split(',')) {
    const [a, b] = part.split('-').map((item) => item.trim())
    if (a === undefined || b === undefined || a === '' || b === '') continue
    out.set(a, b)
  }
  return out
}

/** 最小并查集：只要 `find` / `union`，路径压缩够用，不做按秩合并。 */
interface Forest {
  find: (x: string) => string
  union: (a: string, b: string) => void
}

function forest(): Forest {
  const parent = new Map<string, string>()
  const find = (x: string): string => {
    let cur = x
    const path: string[] = []
    while (parent.has(cur) && parent.get(cur) !== cur) {
      path.push(cur)
      cur = parent.get(cur) as string
    }
    for (const id of path) parent.set(id, cur)
    return cur
  }
  const union = (a: string, b: string): void => {
    if (a === '' || b === '') return
    if (!parent.has(a)) parent.set(a, a)
    if (!parent.has(b)) parent.set(b, b)
    const ra = find(a)
    const rb = find(b)
    if (ra !== rb) parent.set(ra, rb)
  }
  return { find, union }
}

export function checkHarness(input: CheckInput): CheckIssue[] {
  const byId = new Map(input.connectors.map((item) => [item.id, item]))
  const byCode = new Map(input.connectors.map((item) => [item.code, item]))
  const rowsOf = new Map(
    input.pins.map((set) => [set.connector, new Map((set.configs['标准'] ?? []).map((row) => [row.no, row]))])
  )
  const issues: CheckIssue[] = []
  const seen = new Set<string>()

  const add = (issue: Omit<CheckIssue, 'family'> & { family?: CheckFamily }): void => {
    // 同一件事不重复报（一台设备的同一个孔被两根线各报一次没有意义）。
    // 带上 title：同一节点可能有好几条「空支」，只靠孔号区分不开。
    const key = `${issue.rule}|${issue.title}|${issue.connectors.join(',')}|${issue.pins.join(',')}`
    if (seen.has(key)) return
    seen.add(key)
    issues.push({ family: 'electrical', ...issue })
  }

  const label = (connector: string, pin: string): string => {
    const code = byId.get(connector)?.code ?? connector
    return pin === '' ? code : `${code}-${pin}`
  }

  /** 搭铁点 id → 图上那串字（`G1 · 左前轮罩内螺柱`）。查不到就说它被删了。 */
  const groundName = (id: string): string => {
    const hit = (input.grounds ?? []).find((item) => item.id === id)
    if (hit === undefined) return `${id}（搭铁点已删除）`
    const code = hit.code.trim() || hit.id
    return hit.place.trim() ? `${code} · ${hit.place.trim()}` : code
  }

  /** 端点键属于哪台接插件；并接点 / 搭铁点 / 线号这类挑不出台，给空串。 */
  const connectorOf = (key: string): string => (key.includes('|') ? key.split('|')[0] : '')

  /*
   * 两套连通关系：
   * - `phys`：物理上任一连接（导线 ∪ 并接点 ∪ 对插）。**短路只能看它**；
   * - `grounded`：`phys` 再加上「所有搭铁点接车身」。**只有地类网才用它**。
   *
   * 为什么地类网才穿透：把「地」当成全局导体之后，任何一根碰到地线的信号都会
   * 顺着车身漂到另一处，于是「IGN 断成两段」会被地悄悄接上、报不出来 ——
   * 而实际情况恰恰是该信号的线压到地线上（短路），不是它通了。
   */
  const phys = forest()
  const grounded = forest()
  const join = (a: string, b: string): void => {
    phys.union(a, b)
    grounded.union(a, b)
  }

  /*
   * 搭铁点：三种来源都算进去 ——
   * 1. 孔上填了「接地点」的地线孔；
   * 2. 导线端点直接写成 `gnd:gp-0001` 的（这根线的另一头就是那颗螺栓，§48）；
   * 3. 所有点再接到虚拟车身地（只走断路判定）。
   *
   * 这一层只解决「这根地线有没有落回地」，不解决「两个搭铁点之间电位差多少」——
   * 后者要车身的焊点连续性数据，图纸给不出来。
   */
  const gndOf = new Map<string, string[]>()
  const press = (id: string, key: string): void => {
    const list = gndOf.get(id) ?? []
    list.push(key)
    gndOf.set(id, list)
  }
  let groundPins = 0
  for (const [connector, rows] of rowsOf) {
    for (const [no, row] of rows) {
      const ground = (row.ground ?? '').trim()
      const key = `${connector}|${no}`
      if (ground !== '') {
        grounded.union(key, `gnd:${ground}`)
        press(ground, key)
      }
      if (ground !== '' || isGroundSignal(row.signal)) groundPins += 1
    }
  }
  // 导线直接压在螺栓上：同样是一根线压在这颗螺栓上，拥挤要一起算
  for (const wire of input.wires) {
    for (const side of ['from', 'to'] as const) {
      const connector = side === 'from' ? wire.fromConnector : wire.toConnector
      const node = (side === 'from' ? wire.fromNode : wire.toNode) ?? ''
      if (connector !== '' || !isGroundEndpoint(node)) continue
      const id = node.trim().slice(GND_PREFIX.length).trim()
      if (id !== '') press(id, `w:${wire.no || wire.id}`)
    }
  }
  for (const id of gndOf.keys()) grounded.union(`gnd:${id}`, BODY)
  /** 搭铁点 id → 它怎么固定在车身上。没填就说「螺栓搭铁」（最常见、上限最宽的一种）。 */
  const mountOf = (id: string): string => {
    const mount = (input.grounds ?? []).find((item) => item.id === id)?.mount ?? ''
    return mount.trim() || GND_MOUNT_FALLBACK
  }

  /*
   * 一个搭铁点上压太多根。
   *
   * 这是**工艺**问题不是电气问题：压 8 根进去，最下面那根压不紧，
   * 一年后就是一条「时通时不通」的怪故障。所以 family 记 manufacturing，
   * 电气那一栏可以关掉它不受干扰。
   *
   * 上限按**固定形式**分档：快插端子只有 1~2 个孔位，用螺栓的 6 根去判就永远
   * 报不出来；接地夹只能夹一根，等到第 7 根才报等于没判（§49）。
   */
  for (const [id, keys] of gndOf) {
    const mount = mountOf(id)
    const limit = groundCapacity(mount)
    if (keys.length <= limit) continue
    add({
      rule: 'gnd-crowded',
      family: 'manufacturing',
      level: 'warn',
      title: `搭铁点 ${groundName(id)} 上压了 ${keys.length} 个孔`,
      detail:
        `这块地是「${mount}」，一个点上最多 ${limit} 根 —— 再多就压不紧（尤其最下面那根）、也难查。` +
        '把一部分挪到第二个搭铁点上，或者在束内并接后再由一根大线径接到车身。' +
        '（导线以搭铁点为端点的那几根也算在这里面。）',
      connectors: [...new Set(keys.map(connectorOf).filter((item) => item !== ''))],
      pins: keys.map((key) =>
        key.startsWith('w:') ? key.slice(2) : keyLabel(key, label, groundName)
      )
    })
  }
  /*
   * 兜底：一个搭铁点都没填时，把「信号是接地类」的孔共用一个虚拟车身地，
   * 否则所有地线会被判成悬空、整张图一片「GND 断成 N 段」。
   * 这不等于搭铁点填好了 —— 所以同时报一条提示，而不是悄悄用这个近似。
   */
  if (gndOf.size === 0 && groundPins > 0) {
    for (const [connector, rows] of rowsOf) {
      for (const [no, row] of rows) {
        if (isGroundSignal(row.signal)) grounded.union(`${connector}|${no}`, BODY)
      }
    }
    add({
      rule: 'gnd-unset',
      level: 'warn',
      title: `有 ${groundPins} 个接地孔，但一个搭铁点都没填`,
      detail:
        '没填搭铁点时，校验只能把所有地当成接在同一处 —— 这样查不出「地线没接回去」，' +
        '也查不出「一个搭铁螺栓上压了太多线」。在孔位表的「接地点」列填上是哪个搭铁点（gp-0001 这种），' +
        '这两条才能真的查。',
      connectors: [],
      pins: []
    })
  }

  /*
   * 配对件对插：整台护套配合，但导通是**逐孔**的。默认同号对同号，
   * 防呆错位时按 `孔号映射`（`1-2,2-1`）。
   *
   * 只连两边都「已用」的孔：空置孔对插后什么都不通。
   */
  for (const a of input.connectors) {
    const mate = (a.mate ?? '').trim()
    if (mate === '') continue
    const b = byCode.get(mate) ?? byId.get(mate)
    if (b === undefined || b.id === a.id) continue
    const map = parsePinMap(a.pinMap)
    for (const [no, row] of rowsOf.get(a.id) ?? []) {
      if (row.state !== '已用') continue
      const peer = map.get(no) ?? no
      const other = rowsOf.get(b.id)?.get(peer)
      if (other === undefined || other.state !== '已用') continue
      join(`${a.id}|${no}`, `${b.id}|${peer}`)
    }
  }

  const touched = new Set<string>()
  /** 孔 → 这根线上标的信号名（取孔位表上那个）。 */
  const signalOfKey = new Map<string, string>()

  for (const wire of input.wires) {
    const from = endKey(wire.fromConnector, wire.fromPin, wire.fromNode)
    const to = endKey(wire.toConnector, wire.toPin, wire.toNode)
    if (from === '' || to === '') {
      add({
        rule: 'wire-orphan',
        level: 'error',
        title: `导线 ${wire.no || wire.id} 有一端是空的`,
        detail: '一根线两端都要有落点：接插件孔、并接点、搭铁点、器件端口或保险丝端子。空着一端它就不算接进任何东西。',
        connectors: [wire.fromConnector, wire.toConnector].filter((id) => id !== ''),
        pins: [],
        wires: [wire.id]
      })
      continue
    }
    join(from, to)
    touched.add(from)
    touched.add(to)

    // 端点合法性：接插件还在不在、孔号超没超、孔位表里有没有这一行
    for (const side of [
      { connector: wire.fromConnector, pin: wire.fromPin, node: wire.fromNode, text: '起点' },
      { connector: wire.toConnector, pin: wire.toPin, node: wire.toNode, text: '终点' }
    ]) {
      if (side.connector === '') continue
      const connector = byId.get(side.connector)
      if (connector === undefined) {
        add({
          rule: 'pin-missing',
          level: 'error',
          title: `导线 ${wire.no || wire.id} 的${side.text}指向不存在的接插件`,
          detail: '这台接插件可能被删了，或者导线表里存的是旧 id。',
          connectors: [side.connector],
          pins: []
        })
        continue
      }
      const numeric = Number(side.pin)
      if (side.pin.trim() === '' || (!Number.isNaN(numeric) && numeric > connector.cavities)) {
        add({
          rule: 'pin-missing',
          level: 'error',
          title: `${connector.code} 没有 ${side.pin || '(空)'} 号孔`,
          detail: `这台是 ${connector.cavities} 孔。孔号超了就是画在一张不存在的护套上。`,
          connectors: [side.connector],
          pins: [label(side.connector, side.pin)]
        })
        continue
      }
      const row = rowsOf.get(side.connector)?.get(side.pin)
      if (row === undefined) {
        add({
          rule: 'pin-missing',
          level: 'warn',
          title: `${connector.code}-${side.pin} 在孔位表里没有这一行`,
          detail: '孔号在孔数范围内，但孔位表没有这一行（可能是后加的孔）。图上画得出，物料算不出。',
          connectors: [side.connector],
          pins: [label(side.connector, side.pin)]
        })
        continue
      }
      if (row.signal !== '') signalOfKey.set(`${side.connector}|${side.pin}`, row.signal)
    }
  }

  /* 一个孔塞两根线 */
  const pinUse = new Map<string, string[]>()
  for (const wire of input.wires) {
    for (const side of [
      { connector: wire.fromConnector, pin: wire.fromPin },
      { connector: wire.toConnector, pin: wire.toPin }
    ]) {
      if (side.connector === '') continue
      const key = `${side.connector}|${side.pin}`
      const list = pinUse.get(key) ?? []
      list.push(wire.no || wire.id)
      pinUse.set(key, list)
    }
  }
  for (const [key, list] of pinUse) {
    if (list.length <= 1) continue
    const [connector, pin] = key.split('|')
    // 「同一根线两端落到同一个孔」是数据错，但那属于自环；这里只说两根不同的线
    if (new Set(list).size <= 1) continue
    add({
      rule: 'pin-duplicate',
      level: 'error',
      title: `${label(connector, pin)} 上压了 ${new Set(list).size} 根线`,
      detail: `一个孔只能压一根线（${[...new Set(list)].slice(0, 4).join('、')}${list.length > 4 ? '…' : ''}）。真实护套里第二根压不进去。`,
      connectors: [connector],
      pins: [label(connector, pin)]
    })
  }

  /* 预留孔上有线 */
  for (const [key] of pinUse) {
    const [connector, pin] = key.split('|')
    const row = rowsOf.get(connector)?.get(pin)
    if (row?.state !== '预留') continue
    add({
      rule: 'pin-reserved',
      level: 'warn',
      title: `${label(connector, pin)} 标着「预留」，却接了线`,
      detail: '预留是留给以后加装的孔：现在接上就是既占了位、又没在图纸上说明它已用。要么改成「已用」，要么把线挪走。',
      connectors: [connector],
      pins: [label(connector, pin)]
    })
  }

  /*
   * 同一根线的线径有两份：导线表一格，两端的孔位表各一格。
   *
   * 两边都是手填的、后端不回写 —— 但同一条线只能有一个规格：`pin-terminal-fit` /
   * `pin-wire-amp` 看的是孔位表那格，`fuse-match` 看的是导线表那格，对不上就等于
   * 同一条线在两类校核里是两个规格，哪边的结论都不算数。
   *
   * 只判「两边都填了且不相等」：哪边没填不报（没填 ≠ 填错），孔位行不存在也不报
   * （`pin-missing` 已经说过）。
   */
  for (const wire of input.wires) {
    const gauge = wire.wire ?? null
    if (gauge === null || gauge <= 0) continue
    const ends: { connector: string; pin: string; wire: number }[] = []
    for (const side of [
      { connector: wire.fromConnector, pin: wire.fromPin },
      { connector: wire.toConnector, pin: wire.toPin }
    ]) {
      if (side.connector === '') continue
      const row = rowsOf.get(side.connector)?.get(side.pin)
      if (row === undefined) continue
      const pinWire = row.wire ?? null
      if (pinWire === null || pinWire <= 0) continue
      if (pinWire === gauge) continue
      ends.push({ connector: side.connector, pin: side.pin, wire: pinWire })
    }
    if (ends.length === 0) continue
    const endText = ends
      .map((end) => `${label(end.connector, end.pin)} 填的是 ${(end.wire / 100).toFixed(2)} mm²`)
      .join('、')
    add({
      rule: 'wire-gauge-mismatch',
      level: 'warn',
      title: `导线 ${wire.no || wire.id} 的线径对不上：导线表 ${(gauge / 100).toFixed(2)} mm²，${endText}`,
      detail:
        `导线表写 ${(gauge / 100).toFixed(2)} mm²，${endText}。` +
        '端子压接、孔载流那几条看孔位表，保险丝匹配看导线表 —— 对不上等于同一条线在两处是两个规格，结论各算各的。' +
        '以实际下料的线径为准，把两处改成一致。',
      connectors: [...new Set(ends.map((end) => end.connector))],
      pins: ends.map((end) => label(end.connector, end.pin)),
      wires: [wire.id]
    })
  }

  /*
   * 导线表自身的三件小事（§54）：
   * - 自环：起点终点是同一个落点 —— `pin-duplicate` 特意跳过这种情况，得有人管；
   * - 重号：两根线同一个线号 —— 装车查线会认错；
   * - 缺线长：下料单按线长裁线，空着就没法开单。
   */
  for (const wire of input.wires) {
    const from = endKey(wire.fromConnector, wire.fromPin, wire.fromNode)
    const to = endKey(wire.toConnector, wire.toPin, wire.toNode)
    const name = wire.no || wire.id
    if (from !== '' && from === to) {
      add({
        rule: 'wire-self-loop',
        level: 'warn',
        title: `导线 ${name} 的两端是同一个${from.startsWith('node:') ? '并接点' : from.startsWith('port:') ? '器件端口' : from.startsWith('fuse:') ? '保险丝端子' : from.startsWith('gnd:') ? '搭铁点' : '孔'}`,
        detail:
          '一根线的起点和终点落在同一个落点上：电气上它不接通任何东西，装车时却多占一个端子、多压一根线。' +
          '要么另一端接错了，要么这根线该删。',
        connectors: wire.fromConnector === '' ? [] : [wire.fromConnector],
        pins: wire.fromConnector === '' ? [] : [label(wire.fromConnector, wire.fromPin)],
        wires: [wire.id]
      })
    }
    const len = wire.lengthMm ?? null
    if (len === null || len <= 0) {
      add({
        rule: 'wire-length-missing',
        family: 'manufacturing',
        level: 'warn',
        title: `导线 ${name} 没填线长`,
        detail:
          '下料单按线长裁线：这一根空着，到了下料这一步要么手工补、要么整张单子停在这里。' +
          '长度来源（实测 / 估算）也一起填上，别让人分不清哪个数是量过的。',
        connectors: [...new Set([wire.fromConnector, wire.toConnector].filter((id) => id !== ''))],
        pins: [],
        wires: [wire.id]
      })
    }
  }
  const wiresByNo = new Map<string, WireRow[]>()
  for (const wire of input.wires) {
    const no = (wire.no ?? '').trim()
    if (no === '') continue
    const key = no.toLowerCase()
    const list = wiresByNo.get(key) ?? []
    list.push(wire)
    wiresByNo.set(key, list)
  }
  for (const list of wiresByNo.values()) {
    if (list.length <= 1) continue
    const no = list[0].no.trim()
    add({
      rule: 'wire-no-dup',
      level: 'warn',
      title: `线号 ${no} 用了 ${list.length} 次`,
      detail:
        `同一束里 ${list.length} 根线的线号都是 ${no}（${list.map((wire) => wire.id).join('、')}）。` +
        '线号是装车查线的唯一凭据，重号了两根线会被当成同一根。改成各自不重复的线号。',
      connectors: [...new Set(list.flatMap((wire) => [wire.fromConnector, wire.toConnector]).filter((id) => id !== ''))],
      pins: [],
      wires: list.map((wire) => wire.id)
    })
  }

  /*
   * 接了线、孔位表里信号名却空着：断路 / 短路只按信号名归网，
   * 这个孔进不了 `signalOfKey`，整条回路会绕过电气校验。
   */
  for (const key of pinUse.keys()) {
    const [connector, pin] = key.split('|')
    const row = rowsOf.get(connector)?.get(pin)
    if (row === undefined) continue
    if ((row.signal ?? '').trim() !== '') continue
    add({
      rule: 'pin-signal-empty',
      level: 'warn',
      title: `${label(connector, pin)} 接了线，但端子代号空着`,
      detail:
        '断路 / 短路（net-open / net-short）只按端子代号归网：这个孔没有端子代号就进不了网分析，' +
        '整条回路会悄悄绕过电气校验。把端子代号补上，或者把这根线挪走。',
      connectors: [connector],
      pins: [label(connector, pin)]
    })
  }

  /*
   * 标了「已用」却没接线：孔位表说这个孔要接东西，图上却一根线都没到它。
   *
   * 两道门槛，都是为了不制造噪声：
   * - **本束一根导线都没有** → 这是还没开始画，不是错；
   * - **这台整台一根线都没有** → 同理，整台还没排。这时候只报一条「整台没接线」，
   *   而不是按孔报 N 条 —— 一台 24 孔的设备能把清单直接刷满。
   */
  if (input.wires.length > 0) {
    const wiredConns = new Set<string>()
    for (const wire of input.wires) {
      if (wire.fromConnector !== '') wiredConns.add(wire.fromConnector)
      if (wire.toConnector !== '') wiredConns.add(wire.toConnector)
    }
    for (const [connector, rows] of rowsOf) {
      const entity = byId.get(connector)
      if (entity === undefined) continue
      const used = [...rows.values()].filter((row) => row.state === '已用' && (row.signal ?? '').trim() !== '')
      if (used.length === 0) continue
      if (!wiredConns.has(connector)) {
        add({
          rule: 'pin-unwired',
          level: 'warn',
          title: `${entity.code} 排了 ${used.length} 个已用孔，一根线都没接`,
          detail:
            '孔位表给这台排了信号和线径，导线表里却没有任何一根线以它为端点 —— ' +
            '整台还没排，或者这台已经从图上撤了但孔位表还留着。',
          connectors: [connector],
          pins: []
        })
        continue
      }
      for (const [no, row] of rows) {
        if (row.state !== '已用') continue
        const signal = (row.signal ?? '').trim()
        if (signal === '') continue
        if (pinUse.has(`${connector}|${no}`)) continue
        add({
          rule: 'pin-unwired',
          level: 'warn',
          title: `${label(connector, no)} 标着「已用」（${signal}），却没有一根线接到它`,
          detail:
            `孔位表把 ${signal} 排在这个孔上，导线表里却没有任何一根线的端点落在这里 —— ` +
            '要么是漏排了线，要么这个孔其实还没用。物料会按「已用」备端子，装车时却接不上。',
          connectors: [connector],
          pins: [label(connector, no)]
        })
      }
    }
  }

  /* 断路：同一信号分属两个连通体。
     信号名先归一（`CAN-H` = `CAN_H` = `CANH`）：两种写法在电气上就是一个网络，
     不归一的话同一个网络会被认成两个，报出一条「断成 2 段」的假错，人爬半天图找不到断点。 */
  const bySignal = new Map<
    string,
    { texts: Set<string>; keys: string[]; scope: 'global' | 'local'; ground: boolean }
  >()
  for (const [key, signal] of signalOfKey) {
    if (!touched.has(key)) continue
    const net = normSignal(signal) || signal
    const hit =
      bySignal.get(net) ?? {
        texts: new Set<string>(),
        keys: [],
        scope: netScopeOf(signal),
        ground: isGroundSignal(signal)
      }
    hit.texts.add(signal)
    hit.keys.push(key)
    bySignal.set(net, hit)
  }
  for (const net of bySignal.values()) {
    // 地类网才允许「经车身」穿透；别的网只看物理连通（穿过去等于给短路打掩护）
    const find = net.ground ? grounded.find : phys.find
    const roots = new Set(net.keys.map((key) => find(key)))
    if (roots.size <= 1) continue
    const signal = [...net.texts].join(' / ')
    const places = net.keys.slice(0, 4).map((key) => keyLabel(key, label, groundName)).join('、')
    const more = net.keys.length > 4 ? '…' : ''
    if (net.scope === 'global') {
      add({
        rule: 'net-open',
        level: 'warn',
        title: `信号 ${signal} 在本束内没闭合（${roots.size} 处）`,
        detail:
          `${signal} 是电源 / 地 / 总线这类要跨束分布的网，${places}${more} 这 ${net.keys.length} 处在本束里没有线连通。` +
          '它很可能走另一张图、经配对件对插、或者直接搭铁过去 —— 确认没有漏线就把它当正常。',
        connectors: [...new Set(net.keys.map(connectorOf).filter((item) => item !== ''))],
        pins: net.keys.map((key) => keyLabel(key, label, groundName))
      })
      continue
    }
    add({
      rule: 'net-open',
      level: 'error',
      title: `信号 ${signal} 断成了 ${roots.size} 段`,
      detail: `${signal} 出现在 ${places}${more}，但这几处之间没有任何一根线连通 —— 这个功能装上去不会工作。`,
      connectors: [...new Set(net.keys.map(connectorOf).filter((item) => item !== ''))],
      pins: net.keys.map((key) => keyLabel(key, label, groundName))
    })
  }

  /* 短路：同一连通体里两个信号名（归一后仍不同才算两个）。
     这里用 `phys`：搭铁点不穿透 —— 两个接地点之间不是「碰在一起」。 */
  const sigOfRoot = new Map<string, Map<string, string>>()
  const connOfRoot = new Map<string, Set<string>>()
  /*
   * 连通体里的孔要逐个列出来，不能留空。
   * `pins` 一空，图纸聚焦就会退回「这台所有已用孔全挑出来」——一个跨到全束的
   * B+ 短到别的信号上，等于把每台的所有端子线又全亮一遍，看着像校验没生效。
   * 列的只是真正落在这个连通体里的孔：电源网短了，只亮它自己那排孔和它走过的线。
   */
  const keysOfRoot = new Map<string, string[]>()
  for (const [key, signal] of signalOfKey) {
    if (!touched.has(key)) continue
    const root = phys.find(key)
    const inner = sigOfRoot.get(root) ?? new Map<string, string>()
    inner.set(normSignal(signal) || signal, signal)
    sigOfRoot.set(root, inner)
    const conns = connOfRoot.get(root) ?? new Set<string>()
    conns.add(key.split('|')[0])
    connOfRoot.set(root, conns)
    const keys = keysOfRoot.get(root) ?? []
    keys.push(key)
    keysOfRoot.set(root, keys)
  }
  for (const [root, inner] of sigOfRoot) {
    if (inner.size <= 1) continue
    const names = [...inner.values()]
    const keys = keysOfRoot.get(root) ?? []
    add({
      rule: 'net-short',
      level: 'error',
      title: `${names.join(' 与 ')} 短在一起了`,
      detail:
        '同一个连通体里出现两个不同的端子代号：要么是接线错了（两头接在同一处），要么是并接点把不同端子压在了一起。' +
        '电源和地短在一起会烧保险。',
      connectors: [...(connOfRoot.get(root) ?? [])],
      pins: keys.map((key) => keyLabel(key, label, groundName))
    })
  }

  /* 配对件 */
  for (const connector of input.connectors) {
    const mate = connector.mate.trim()
    if (mate === '') continue
    const other = byCode.get(mate) ?? byId.get(mate)
    if (other === undefined) {
      add({
        rule: 'mate-missing',
        level: 'warn',
        title: `${connector.code} 的配对件写着「${mate}」，本束里没有这台`,
        detail: '配对件可以写本束之外的件（比如车身侧的接插件），但如果它在本束里，写错了就插不上。',
        connectors: [connector.id],
        pins: []
      })
      continue
    }
    const back = other.mate.trim()
    if (back !== connector.code && back !== connector.id) {
      add({
        rule: 'mate-mismatch',
        level: 'warn',
        title: `${connector.code} 说配 ${other.code}，${other.code} 说配「${back || '空'}」`,
        detail: '配对是双向的：一边写了、另一边没写或写了别人，装配时会拿错护套。',
        connectors: [connector.id, other.id],
        pins: []
      })
    }
  }

  /* 并接点只挂一根（比不挂还可疑） */
  const outOf = new Map<string, number>()
  for (const wire of input.wires) {
    if (wire.fromConnector !== '' || wire.fromNode === '') continue
    // 搭铁点 / 器件端口 / 保险丝端子也走 `fromNode`，但它们不是并接点，别算进并接点的挂线数
    if (isExternalEndpoint(wire.fromNode)) continue
    outOf.set(wire.fromNode, (outOf.get(wire.fromNode) ?? 0) + 1)
  }
  for (const splice of input.splices ?? []) {
    const count = outOf.get(splice.id) ?? 0
    if (count > 1) continue
    add({
      rule: 'splice-thin',
      level: 'warn',
      title: `并接点 ${splice.name || splice.id} ${count === 0 ? '一根线都没接' : '只接了 1 根线'}`,
      detail:
        '并接点的意义是「几根线在这里是通的」。一根线不该有并接点：要么还有几根没连进来，要么这个点可以删掉。',
      connectors: [],
      pins: []
    })
  }

  /*
   * 分支点：分出去的每一支都得走到东西上。
   *
   * 分支点不是电气点（§44），它只是「护套在这里分开走」。所以这里查的不是
   * 「电气上通不通」，而是**结构上成不成立**：
   * - 少于两条下级去向 → 一进一出只是过道（或空点），图上却画了个分支环，多半漏了一段；
   * - 某一支走到头一个接插件都没有 → 空管，那段护套、那个分支点都是白做的。
   *
   * 两种都只 warn：可能人就是先放个点占位，还没排到那儿。
   */
  const treeNodes = input.tree?.nodes ?? []
  const treeSegments = input.tree?.segments ?? []
  if (treeNodes.length > 0) {
    const kindOf = new Map(treeNodes.map((node) => [node.id, node.kind]))
    const nameOf = new Map(treeNodes.map((node) => [node.id, (node.name ?? '').trim() || node.id]))
    const around = new Map<string, { to: string; seg: string }[]>()
    const kids = new Map<string, { to: string; seg: string }[]>()
    for (const segment of treeSegments) {
      if (segment.from === '' || segment.to === '' || segment.from === segment.to) continue
      around.set(segment.from, [...(around.get(segment.from) ?? []), { to: segment.to, seg: segment.id }])
      around.set(segment.to, [...(around.get(segment.to) ?? []), { to: segment.from, seg: segment.id }])
      kids.set(segment.from, [...(kids.get(segment.from) ?? []), { to: segment.to, seg: segment.id }])
    }
    for (const node of treeNodes) {
      if (node.kind !== '分支点') continue
      const raw = around.get(node.id) ?? []
      const arms = raw.filter(
        (arm, index) => raw.findIndex((other) => other.to === arm.to) === index
      )
      const rawKids = kids.get(node.id) ?? []
      const children = rawKids.filter(
        (arm, index) => rawKids.findIndex((other) => other.to === arm.to) === index
      )
      const name = nameOf.get(node.id) ?? node.id
      /*
       * 分支点的「分叉」看的是**直接下级数量**，不是无向连接数：
       * 非根分支点「上级 + 一个下级」有两条连接，却只是一进一出的过道。
       * 分支点下挂分支点合法（主干继续前行后再次分叉），但每个分支点至少要分出
       * 两条下级去向；少于两条就不成立。
       */
      if (children.length < 2) {
        add({
          rule: 'branch-single',
          level: 'warn',
          title: `分支点 ${name} 只有 ${children.length} 条下级去向`,
          detail:
            children.length === 0
              ? '这个分支点还没有下级去向：要么是刚建的还没铺，要么该删掉。'
              : '只有一条下级去向，加上上级就是一进一出的过道，不构成分叉。要么再挂一条去向，要么和相邻分支点合并。',
          connectors: [],
          pins: [],
          segments: children.map((arm) => arm.seg)
        })
      }
      for (const arm of arms) {
        // 从这一支往里走，不回头经过自己，看能不能落在一台接插件上
        const seen = new Set<string>([node.id])
        const walked: string[] = [arm.seg]
        const stack = [arm.to]
        let lands = false
        while (stack.length > 0 && !lands) {
          const cur = stack.pop() as string
          if (seen.has(cur)) continue
          seen.add(cur)
          if (kindOf.get(cur) === '接插件') {
            lands = true
            break
          }
          for (const next of around.get(cur) ?? []) {
            if (seen.has(next.to)) continue
            walked.push(next.seg)
            stack.push(next.to)
          }
        }
        if (lands) continue
        add({
          rule: 'branch-dead',
          level: 'warn',
          title: `分支点 ${name} 朝 ${nameOf.get(arm.to) ?? arm.to} 的那一支，走到头没有接插件`,
          detail:
            '这一段护套走到底什么也没接：可能是接插件还没摆上去，可能是这段多画了。' +
            '空支现场会做成一根空管，既浪费长度，又让人误以为这束还带负载。',
          connectors: [],
          pins: [],
          segments: walked
        })
      }
    }
  }

  /*
   * ── 工艺（DFM）：能不能真做出来 ──────────────────────────────────
   *
   * 这几条都不进连通图：端子压不进线、线带不动负载，断了电也照样存在。
   * 所以 family 一律 manufacturing —— 电气那一栏可以关掉它们不受干扰。
   *
   * 端子件按**系列**分组：孔上只写系列（`6.3`），压接范围与额定电流在件上。
   * 系列在库里一件都没有（还没录）→ 跳过：那是库的事，不是这个孔的错，
   * 报出来只会逼人改系列名去凑。
   */
  const terminalsOf = new Map<string, PartRow[]>()
  for (const part of input.terminals ?? []) {
    const series = (part.series ?? '').trim()
    if (series === '' || (part.kind ?? '').trim() !== '端子') continue
    const list = terminalsOf.get(series) ?? []
    list.push(part)
    terminalsOf.set(series, list)
  }

  for (const [connector, rows] of rowsOf) {
    for (const [no, row] of rows) {
      const series = (row.terminal ?? '').trim()
      const wire = row.wire ?? null
      const loadMa = row.currentMa ?? null
      const parts = series === '' ? undefined : terminalsOf.get(series)
      const ampText = ampacityText(wire, 'loom')

      // ① 线径压不进这个系列的端子
      if (parts && parts.length > 0 && wire !== null && wire > 0) {
        const fit = parts.some((part) => {
          const lo = part.wireLo ?? 0
          const hi = part.wireHi ?? 0
          return hi > 0 && wire >= lo && wire <= hi
        })
        if (!fit) {
          const spans = parts
            .map((part) => {
              const lo = part.wireLo ?? 0
              const hi = part.wireHi ?? 0
              return `${part.code} ${(lo / 100).toFixed(2)}~${(hi / 100).toFixed(2)} mm²`
            })
            .join('、')
          add({
            rule: 'pin-terminal-fit',
            family: 'manufacturing',
            level: 'error',
            title: `${label(connector, no)} 的 ${(wire / 100).toFixed(2)} mm² 压不进 ${series} 系列的端子`,
            detail:
              `库里这一系列能压的范围是：${spans}。` +
              '压接范围之外压出来的就是虚接：拉拔力不够、电阻偏大，跑一段时间发热。' +
              '要么换端子系列，要么改线径，要么库里补一条能覆盖这个线径的端子件。',
            connectors: [connector],
            pins: [label(connector, no)]
          })
        }
      }

      // ② 端子额定电流扛不住这个孔声明的负载
      if (parts && loadMa !== null && loadMa > 0) {
        const rated = parts
          .map((part) => part.currentMa ?? null)
          .filter((value): value is number => value !== null && value > 0)
          .sort((a, b) => b - a)[0] ?? null
        if (rated !== null && loadMa > rated) {
          add({
            rule: 'pin-terminal-amp',
            family: 'manufacturing',
            level: 'warn',
            title: `${label(connector, no)} 的 ${(loadMa / 1000).toFixed(1)} A 超过 ${series} 系列端子的 ${(rated / 1000).toFixed(1)} A`,
            detail:
              '端子本身会发热，长期过流会把护套烤软、把弹片退火。' +
              '换更大电流的端子系列（或者这个孔拆成两个孔分流）。' +
              '注意这条只在库里填了额定电流时才判 —— 没填不等于扛得住。',
            connectors: [connector],
            pins: [label(connector, no)]
          })
        }
      }

      // ③ 线径带不动这个孔声明的负载（成束降额之后）
      if (loadMa !== null && loadMa > 0 && wire !== null && wire > 0) {
        const can = ampacityOf(wire, 'loom')
        if (can !== null && can * 1000 < loadMa) {
          add({
            rule: 'pin-wire-amp',
            family: 'manufacturing',
            level: 'warn',
            title: `${label(connector, no)} 的 ${(loadMa / 1000).toFixed(1)} A 超过 ${ampText} 的载流量`,
            detail:
              '载流表按 ISO 6722 薄壁单根 30 ℃，再乘成束系数 0.7（线束里几十根挤在一起，热量出不去）。' +
              '这根线长期满负荷会在束内热点处先坏 —— 加粗一档，或者把负载分到两个孔。',
            connectors: [connector],
            pins: [label(connector, no)]
          })
        }
      }
    }
  }

  /*
   * ── 扇出汇总：一个孔带好几条支路时，干线上流的是下游之和 ─────────────
   *
   * 上面的载流三条只看「这个孔自己填的额定电流」。可主干孔上填的常常只是它自己
   * 那一支的负载：一个 2 孔件各引一根线，每根线再分成两支去带 4 个母件 ——
   * 主干里流过的是下游各支路之和，孔上那一格却只写了一个分支的数。
   *
   * 汇总按连通体（`phys`：导线 ∪ 并接点 ∪ 对插）做：
   *
   * - **根孔** = 填了保险丝的那个孔；没有的话 = 连通体里唯一一个方向标「出」的孔。
   *   两个都定不下来（0 个 / 多个）就不判 —— 那是方向没说清，不是错。
   * - **扇出合计** = 同一连通体里、除根自己以外所有孔声明的额定电流之和。
   *   根上那一格不参与相加（它要么空着，要么只写了单支）。
   * - 只有「合计 > 线径成束载流量」或「合计 > 端子额定电流」才报，warn。
   */
  const rowAt = (key: string): PinRow | undefined => {
    const [connector, pin] = key.split('|')
    return rowsOf.get(connector ?? '')?.get(pin ?? '')
  }
  const pinsByRoot = new Map<string, string[]>()
  for (const [connector, rows] of rowsOf) {
    for (const [no] of rows) {
      const key = `${connector}|${no}`
      const root = phys.find(key)
      const list = pinsByRoot.get(root) ?? []
      list.push(key)
      pinsByRoot.set(root, list)
    }
  }

  /*
   * 保险丝位置（fuse-side，§54）：保险丝该装在电源这一头。
   *
   * **不是**「挂了保险丝的孔必须标「入」」：配电盒那一侧的输出孔本来就是「出」
   * （HX-0102 的 c-0001 全排「出」、保险丝就挂在 1 号孔上，是对的）。
   * 真出错的样子是：挂保险丝的孔标着「入」（说明电流从别处流进来），
   * 同一连通体里却又有一个没挂保险丝的「出」孔 —— 源端在那边，保险丝挂在它下游。
   */
  const fuseNameOf = (raw: string): string => {
    const hit = (input.fuses ?? []).find(
      (fuse) => fuse.id === raw || String(fuse.code ?? '').trim().toLowerCase() === String(raw ?? '').toLowerCase()
    )
    return hit === undefined ? raw : hit.code.trim() || hit.id
  }
  for (const keys of pinsByRoot.values()) {
    const sources = keys.filter((key) => {
      const row = rowAt(key)
      return (row?.dir ?? '').trim() === '出' && (row?.fuse ?? '').trim() === ''
    })
    if (sources.length === 0) continue
    for (const key of keys) {
      const row = rowAt(key)
      const fuseId = (row?.fuse ?? '').trim()
      if (fuseId === '') continue
      if ((row?.dir ?? '').trim() !== '入') continue
      const [connector, pin] = key.split('|')
      const others = sources.map((other) => {
        const [c, p] = other.split('|')
        return label(c ?? '', p ?? '')
      })
      add({
        rule: 'fuse-side',
        level: 'warn',
        title: `${label(connector ?? '', pin ?? '')} 挂了保险丝 ${fuseNameOf(fuseId)}，标着「入」，源端却在${others.slice(0, 2).join('、')}`,
        detail:
          `同一回路里还有一个没挂保险丝的「出」孔（${others.join('、')}）—— 电流从那边进束，` +
          '保险丝却记在下游这个「入」孔上：保险丝到源端之间的那一段线没有保护。把保险丝挪记到源端那个出孔上。',
        connectors: connector === undefined || connector === '' ? [] : [connector],
        pins: [label(connector ?? '', pin ?? '')]
      })
    }
  }

  /** 下游各孔报成一串：`CN2-1 3.0 A、CN3-1 3.0 A…`。 */
  const loadText = (items: { key: string; ma: number }[]): string => {
    const list = items.map((item) => {
      const [connector, pin] = item.key.split('|')
      return `${label(connector ?? '', pin ?? '')} ${(item.ma / 1000).toFixed(1)} A`
    })
    return list.length <= 5 ? list.join('、') : `${list.slice(0, 5).join('、')} 等 ${list.length} 个孔`
  }

  /** 端子系列的额定电流：同系列取最大那一件的（和压接范围那条一样的宽容口径）。 */
  const terminalRated = (series: string): number | null => {
    const parts = terminalsOf.get(series)
    if (parts === undefined || parts.length === 0) return null
    const rated = parts
      .map((part) => part.currentMa ?? null)
      .filter((value): value is number => value !== null && value > 0)
      .sort((a, b) => b - a)
    return rated[0] ?? null
  }

  for (const keys of pinsByRoot.values()) {
    if (keys.length < 2) continue
    const fused = keys.filter((key) => (rowAt(key)?.fuse ?? '').trim() !== '')
    const outgoing = keys.filter((key) => (rowAt(key)?.dir ?? '').trim() === '出')
    const rootKey = fused.length === 1 ? fused[0] : fused.length === 0 && outgoing.length === 1 ? outgoing[0] : ''
    if (rootKey === '') continue
    const root = rowAt(rootKey)
    if (root === undefined) continue
    const loads = keys
      .filter((key) => key !== rootKey)
      .map((key) => ({ key, ma: rowAt(key)?.currentMa ?? 0 }))
      .filter((item) => item.ma > 0)
    const totalMa = loads.reduce((sum, item) => sum + item.ma, 0)
    if (totalMa <= 0) continue

    const [connector, pin] = rootKey.split('|')
    const name = label(connector ?? '', pin ?? '')
    const totalA = (totalMa / 1000).toFixed(1)
    const wire = root.wire ?? null
    const can = ampacityOf(wire, 'loom')
    const series = (root.terminal ?? '').trim()
    const rated = series === '' ? null : terminalRated(series)
    const declared = root.currentMa ?? null
    // 孔上自己填的值已经把这条线 / 这个端子报过了（pin-wire-amp / pin-terminal-amp）：
    // 同一件事不报两遍 —— 只有「填的值没超、下游合计却超了」才是新发现。
    const alreadyWire = declared !== null && can !== null && declared > can * 1000
    const alreadyTerm = declared !== null && rated !== null && declared > rated
    const wireOver = can !== null && totalMa > can * 1000 && !alreadyWire
    const termOver = rated !== null && totalMa > rated && !alreadyTerm
    if (!wireOver && !termOver) continue

    const partial = declared !== null && declared > 0 && declared < totalMa
    const lines: string[] = [
      `${name} 自己连着 ${loads.length} 个孔，它们声明的负载合计 ${totalA} A：${loadText(loads)}。` +
        (partial ? `孔上填的 ${(declared / 1000).toFixed(1)} A 只算了单支。` : '')
    ]
    if (wireOver) {
      lines.push(
        `这根线压的是 ${ampacityText(wire)} —— 真正流的是 ${totalA} A，线先发热，保险丝是在它后面才看的。`
      )
    }
    if (termOver) {
      lines.push(`这个孔的 ${series} 系列端子额定只有 ${((rated ?? 0) / 1000).toFixed(1)} A，端子先退火。`)
    }
    lines.push('把主干这一段的线径加粗一档，或者把负载拆到两个孔上分流；孔上的额定电流也应改成下游之和。')
    add({
      rule: 'pin-fanout-amp',
      family: 'manufacturing',
      level: 'warn',
      title: wireOver
        ? `${name} 的下游合计 ${totalA} A 超过 ${ampacityText(wire)} 的载流量`
        : `${name} 的下游合计 ${totalA} A 超过 ${series} 系列端子的 ${((rated ?? 0) / 1000).toFixed(1)} A`,
      detail: lines.join(''),
      connectors: connector === undefined || connector === '' ? [] : [connector],
      pins: [name]
    })
  }

  /*
   * ── 保险丝匹配：额定值要落在「负载」和「它保护的最细导线」之间 ──────────
   *
   * 两头各一条：太大 → 线烧了保险还没断；太小（对满载余量不足 1.25 倍）→ 满载就熔。
   * 都按挂在这条保险丝上的电源孔所在的连通体来算：
   *
   * - 保护范围 = 那个孔的连通体里的全部导线（剪断任意一根都该由这条保险丝来护）；
   * - 负载合计 = 同一连通体里除这个孔以外各孔声明的额定电流之和（就是上面的扇出汇总）；
   * - 额定电流没填、或者一根线都没有 → 不判（数据不全）。
   *
   * 1.25 倍写死，不做界面可填：和降额系数一样，留个空格没人知道该填几倍。
   */
  const FUSE_MARGIN = 1.25
  for (const fuse of input.fuses ?? []) {
    const rating = fuse.ratingMa ?? null
    if (rating === null || rating <= 0) continue
    const code = String(fuse.code ?? '').trim()
    const name = code || fuse.id
    // 认得宽一点：旧数据里孔上写的是编号（`F1`），新的是 id（`f-0001`）
    const feeds: string[] = []
    for (const [connector, rows] of rowsOf) {
      for (const [no, row] of rows) {
        const ref = (row.fuse ?? '').trim()
        if (ref === '') continue
        const hit = ref === fuse.id || (code !== '' && ref.toLowerCase() === code.toLowerCase())
        if (hit) feeds.push(`${connector}|${no}`)
      }
    }
    // 物理导线可以直接落在保险丝端子上（`fuse:<id>:IN|OUT`），这时没有孔位 fuse 绑定可认，
    // 但这条线同样属于该保险丝的保护范围，必须一起参与判线径。
    for (const wire of input.wires) {
      for (const node of [wire.fromNode, wire.toNode]) {
        const text = (node ?? '').trim()
        if (!text.startsWith(FUSE_PREFIX)) continue
        const rest = text.slice(FUSE_PREFIX.length)
        const at = rest.indexOf(':')
        if (at <= 0 || at === rest.length - 1) continue
        const id = rest.slice(0, at).trim()
        const terminal = rest.slice(at + 1).trim()
        if (id === fuse.id && (terminal === 'IN' || terminal === 'OUT')) feeds.push(text)
      }
    }
    const doneRoots = new Set<string>()
    for (const feedKey of feeds) {
      const root = phys.find(feedKey)
      if (doneRoots.has(root)) continue
      doneRoots.add(root)
      const external = isExternalEndpoint(feedKey)
      const [connector, pin] = external ? ['', ''] : feedKey.split('|')
      const pinName = external ? externalEndpointLabel(feedKey) || feedKey : label(connector ?? '', pin ?? '')
      const feedWhere = external ? `从 ${pinName} 出线` : `挂在 ${pinName} 上`

      // 保护范围：两端都落在这个连通体里的导线
      let thinnest: { no: string; gauge: number; amp: number } | null = null
      let wires = 0
      for (const wire of input.wires) {
        const from = endKey(wire.fromConnector, wire.fromPin, wire.fromNode)
        const to = endKey(wire.toConnector, wire.toPin, wire.toNode)
        if (from === '' || to === '' || phys.find(from) !== root) continue
        wires += 1
        const amp = ampacityOf(wire.wire, 'loom')
        if (amp === null || wire.wire === null || wire.wire === undefined) continue
        if (thinnest === null || amp < thinnest.amp) {
          thinnest = { no: wire.no || wire.id, gauge: wire.wire, amp }
        }
      }
      if (wires === 0) continue

      if (thinnest !== null && rating > thinnest.amp * 1000) {
        add({
          rule: 'fuse-match',
          family: 'manufacturing',
          level: 'warn',
          title: `保险丝 ${name} 的 ${(rating / 1000).toFixed(1)} A 比它保护的最细导线还大（${thinnest.no} ${ampacityText(thinnest.gauge)}）`,
          detail:
            `保险丝${feedWhere}，它保护的回路里最细的一根是 ${thinnest.no}（${ampacityText(thinnest.gauge)}）—— ` +
            `短路时这根线先烧，${name} 还没熔断。要么换小一档保险丝，要么把这一段线加粗。` +
            '载流按 ISO 6722 薄壁单根 30 ℃ 再乘成束系数 0.7，是保守口径；对不上时以人对图确认为准。',
          connectors: external || connector === undefined || connector === '' ? [] : [connector],
          pins: [pinName]
        })
      }

      const totalMa = (pinsByRoot.get(root) ?? [])
        .filter((key) => key !== feedKey)
        .reduce((sum, key) => sum + (rowAt(key)?.currentMa ?? 0), 0)
      if (totalMa > 0 && rating < totalMa * FUSE_MARGIN) {
        const needA = ((totalMa * FUSE_MARGIN) / 1000).toFixed(1)
        add({
          rule: 'fuse-match',
          family: 'manufacturing',
          level: 'warn',
          title: `保险丝 ${name} 的 ${(rating / 1000).toFixed(1)} A 对下游合计 ${(totalMa / 1000).toFixed(1)} A 余量不够（至少 ${needA} A）`,
          detail:
            `这条保险丝下游各孔声明的负载合计 ${(totalMa / 1000).toFixed(1)} A，` +
            `按 1.25 倍余量要 ${needA} A 才不熔断；现在 ${(rating / 1000).toFixed(1)} A 满载就贴着它。` +
            '换大一档的保险丝（同时确认它保护的导线扛得住），或者把一部分负载分到另一条保险丝上。',
          connectors: external || connector === undefined || connector === '' ? [] : [connector],
          pins: [pinName]
        })
      }
    }
  }

  issues.sort((a, b) => {
    if (a.level !== b.level) return a.level === 'error' ? -1 : 1
    return RULE_ORDER.indexOf(a.rule) - RULE_ORDER.indexOf(b.rule)
  })
  return issues
}