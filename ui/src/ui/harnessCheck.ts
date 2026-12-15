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
import type { ConnectorRow, PinSetRow, SpliceRow, TreeDoc, WireRow } from '../api/harness'
import { matchSignal, normSignal } from './signalRules'

export type CheckRule =
  | 'pin-missing'
  | 'wire-orphan'
  | 'pin-reserved'
  | 'pin-duplicate'
  | 'net-open'
  | 'net-short'
  | 'mate-mismatch'
  | 'mate-missing'
  | 'splice-thin'
  | 'gnd-unset'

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
}

export interface CheckInput {
  connectors: ConnectorRow[]
  pins: PinSetRow[]
  wires: WireRow[]
  splices?: SpliceRow[]
  tree?: TreeDoc | null
}

const RULE_ORDER: CheckRule[] = [
  'wire-orphan',
  'pin-missing',
  'net-short',
  'net-open',
  'pin-duplicate',
  'pin-reserved',
  'mate-missing',
  'mate-mismatch',
  'splice-thin',
  'gnd-unset'
]

/** 要跨束分布的网：这几类的「本束内不闭合」只提醒，不当错。 */
const GLOBAL_KINDS = new Set(['电源', '接地', '总线'])

/** 虚拟车身地：所有接地点在判定断路时都接到它上面。 */
const BODY = 'gnd:@body'

/** 端点键：孔是 `连接器|孔号`，并接点是 `node:节点 id`，搭铁点是 `gnd:接地点 id`。 */
function endKey(connector: string, pin: string, node: string): string {
  if (connector !== '') return `${connector}|${pin}`
  if (node !== '') return `node:${node}`
  return ''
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
    // 同一件事不重复报（一台设备的同一个孔被两根线各报一次没有意义）
    const key = `${issue.rule}|${issue.connectors.join(',')}|${issue.pins.join(',')}`
    if (seen.has(key)) return
    seen.add(key)
    issues.push({ family: 'electrical', ...issue })
  }

  const label = (connector: string, pin: string): string => {
    const code = byId.get(connector)?.code ?? connector
    return pin === '' ? code : `${code}-${pin}`
  }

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
   * 搭铁点：填了 `接地点` 的孔，接到那个点上；所有点再接到虚拟车身地（只走 `openNet`）。
   *
   * 这一层只解决「这根地线有没有落回地」，不解决「两个搭铁点之间电位差多少」——
   * 后者要车身的焊点连续性数据，图纸给不出来。
   */
  const gndOf = new Map<string, string[]>()
  let groundPins = 0
  for (const [connector, rows] of rowsOf) {
    for (const [no, row] of rows) {
      const ground = (row.ground ?? '').trim()
      const key = `${connector}|${no}`
      if (ground !== '') {
        grounded.union(key, `gnd:${ground}`)
        const list = gndOf.get(ground) ?? []
        list.push(key)
        gndOf.set(ground, list)
      }
      if (ground !== '' || isGroundSignal(row.signal)) groundPins += 1
    }
  }
  for (const id of gndOf.keys()) grounded.union(`gnd:${id}`, BODY)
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
        detail: '一根线两端都要有落点：接插件的某个孔，或者一个并接点。空着一端它就不算接进任何东西。',
        connectors: [wire.fromConnector, wire.toConnector].filter((id) => id !== ''),
        pins: []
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
    const places = net.keys.slice(0, 4).map((key) => label(...(key.split('|') as [string, string]))).join('、')
    const more = net.keys.length > 4 ? '…' : ''
    if (net.scope === 'global') {
      add({
        rule: 'net-open',
        level: 'warn',
        title: `信号 ${signal} 在本束内没闭合（${roots.size} 处）`,
        detail:
          `${signal} 是电源 / 地 / 总线这类要跨束分布的网，${places}${more} 这 ${net.keys.length} 处在本束里没有线连通。` +
          '它很可能走另一张图、经配对件对插、或者直接搭铁过去 —— 确认没有漏线就把它当正常。',
        connectors: [...new Set(net.keys.map((key) => key.split('|')[0]))],
        pins: net.keys.map((key) => label(...(key.split('|') as [string, string])))
      })
      continue
    }
    add({
      rule: 'net-open',
      level: 'error',
      title: `信号 ${signal} 断成了 ${roots.size} 段`,
      detail: `${signal} 出现在 ${places}${more}，但这几处之间没有任何一根线连通 —— 这个功能装上去不会工作。`,
      connectors: [...new Set(net.keys.map((key) => key.split('|')[0]))],
      pins: net.keys.map((key) => label(...(key.split('|') as [string, string])))
    })
  }

  /* 短路：同一连通体里两个信号名（归一后仍不同才算两个）。
     这里用 `phys`：搭铁点不穿透 —— 两个接地点之间不是「碰在一起」。 */
  const sigOfRoot = new Map<string, Map<string, string>>()
  const connOfRoot = new Map<string, Set<string>>()
  for (const [key, signal] of signalOfKey) {
    if (!touched.has(key)) continue
    const root = phys.find(key)
    const inner = sigOfRoot.get(root) ?? new Map<string, string>()
    inner.set(normSignal(signal) || signal, signal)
    sigOfRoot.set(root, inner)
    const conns = connOfRoot.get(root) ?? new Set<string>()
    conns.add(key.split('|')[0])
    connOfRoot.set(root, conns)
  }
  for (const [root, inner] of sigOfRoot) {
    if (inner.size <= 1) continue
    const names = [...inner.values()]
    add({
      rule: 'net-short',
      level: 'error',
      title: `${names.join(' 与 ')} 短在一起了`,
      detail:
        '同一个连通体里出现两个不同的信号名：要么是接线错了（两头接在同一处），要么是并接点把不同信号压在了一起。' +
        '电源和地短在一起会烧保险。',
      connectors: [...(connOfRoot.get(root) ?? [])],
      pins: []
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

  issues.sort((a, b) => {
    if (a.level !== b.level) return a.level === 'error' ? -1 : 1
    return RULE_ORDER.indexOf(a.rule) - RULE_ORDER.indexOf(b.rule)
  })
  return issues
}