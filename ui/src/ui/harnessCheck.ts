/**
 * 电气校验（DRC）：把「人眼在表里对得很累、图上看不出来」的错算出来。
 *
 * 这一层只读数据、不写数据，**纯函数**：界面每次重画都能重算一遍，没有缓存要失效。
 * 五类错，都是线束厂真会碰到的：
 * 1. 导线落在不存在的孔上（孔号超出孔数、接插件被删了）；
 * 2. 「预留」的孔上挂了线（预留是留给以后加装，不是已经用掉）；
 * 3. 同一个孔塞了两根线（一个孔只能压一根）；
 * 4. 断路：同一个信号在两处出现，但两处之间没有一根线连通 —— 装上去不会亮；
 * 5. 短路：同一个连通体里出现两个不同信号名（B+ 和 GND 通了）。
 * 另有两条便宜但常用的：配对件互相对不上、并接点只挂一根线。
 *
 * 判定只认**确定的错**：数据不全（孔位没填、配对件空着）不报，否则界面天天一片红，
 * 人就学会无视它了。
 */
import type { ConnectorRow, PinSetRow, SpliceRow, TreeDoc, WireRow } from '../api/harness'
import { normSignal } from './signalRules'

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

export interface CheckIssue {
  rule: CheckRule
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
  'splice-thin'
]

/** 端点键：孔是 `连接器|孔号`，并接点是 `node:节点 id`。 */
function endKey(connector: string, pin: string, node: string): string {
  if (connector !== '') return `${connector}|${pin}`
  if (node !== '') return `node:${node}`
  return ''
}

export function checkHarness(input: CheckInput): CheckIssue[] {
  const byId = new Map(input.connectors.map((item) => [item.id, item]))
  const byCode = new Map(input.connectors.map((item) => [item.code, item]))
  const rowsOf = new Map(
    input.pins.map((set) => [set.connector, new Map((set.configs['标准'] ?? []).map((row) => [row.no, row]))])
  )
  const issues: CheckIssue[] = []
  const seen = new Set<string>()

  const add = (issue: CheckIssue): void => {
    // 同一件事不重复报（一台设备的同一个孔被两根线各报一次没有意义）
    const key = `${issue.rule}|${issue.connectors.join(',')}|${issue.pins.join(',')}`
    if (seen.has(key)) return
    seen.add(key)
    issues.push(issue)
  }

  const label = (connector: string, pin: string): string => {
    const code = byId.get(connector)?.code ?? connector
    return pin === '' ? code : `${code}-${pin}`
  }

  /* 端点合法 + 连通图 */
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
    union(from, to)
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
  const bySignal = new Map<string, { texts: Set<string>; keys: string[] }>()
  for (const [key, signal] of signalOfKey) {
    if (!touched.has(key)) continue
    const net = normSignal(signal) || signal
    const hit = bySignal.get(net) ?? { texts: new Set<string>(), keys: [] }
    hit.texts.add(signal)
    hit.keys.push(key)
    bySignal.set(net, hit)
  }
  for (const net of bySignal.values()) {
    const roots = new Set(net.keys.map((key) => find(key)))
    if (roots.size <= 1) continue
    const signal = [...net.texts].join(' / ')
    add({
      rule: 'net-open',
      level: 'error',
      title: `信号 ${signal} 断成了 ${roots.size} 段`,
      detail: `${signal} 出现在 ${net.keys.slice(0, 4).map((key) => label(...(key.split('|') as [string, string]))).join('、')}${net.keys.length > 4 ? '…' : ''}，但这几处之间没有任何一根线连通 —— 这个功能装上去不会工作。`,
      connectors: [...new Set(net.keys.map((key) => key.split('|')[0]))],
      pins: net.keys.map((key) => label(...(key.split('|') as [string, string])))
    })
  }

  /* 短路：同一连通体里两个信号名（归一后仍不同才算两个） */
  const sigOfRoot = new Map<string, Map<string, string>>()
  const connOfRoot = new Map<string, Set<string>>()
  for (const [key, signal] of signalOfKey) {
    if (!touched.has(key)) continue
    const root = find(key)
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
