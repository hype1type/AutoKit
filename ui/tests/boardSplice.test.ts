/**
 * 并接点：几根线在这里压在一起（`§23`），图上是一个实心点，断面会「进得少、出得多」。
 *
 * 钉三件事：
 * 1. 一根 B+ 主线从 CN1 到 A、在 A 压成三根给三个灯：A 的断面**不是**「断面不闭合」，
 *    而是「并接 S1：进 1 出 3，多的 2 根是同一根铜压接分出去的」；
 * 2. 并接点画在 A 上（锚点 = 三台灯与 CN1 的共同祖先），不是随便找个接插件；
 * 3. 端点被删掉的并接点（定位不到）不画在图上，但清单里必须点名。
 */
import { describe, expect, it } from 'vitest'

import type { ConnectorRow, TreeNodeRow, TreeSegmentRow, WireRow } from '../src/api/harness'
import { buildBoard, type BoardSource } from '../src/ui/harnessBoard/boardModel'

function conn(id: string, code: string, cavities: number): ConnectorRow {
return {
    id,
    code,
    name: '',
    deviceId: '',
    role: '',
    model: '',
    cavities,
    mate: '',
    pinMap: '',
    sheets: [],
    remark: ''
  }
}

function node(id: string, kind: string, connector = '', name = ''): TreeNodeRow {
  return { id, kind, connector, name, coord: '' }
}

function segment(from: string, to: string, lengthMm: number | null): TreeSegmentRow {
  return { id: `s-${from}-${to}`, from, to, lengthMm, lengthSrc: '估算', wrap: '' }
}

function wire(
  from: { connector?: string; pin?: string; node?: string },
  to: { connector?: string; pin?: string; node?: string }
): WireRow {
  return {
    id: `w-${from.connector ?? from.node}-${to.connector ?? to.node}`,
    no: '',
    fromConnector: from.connector ?? '',
    fromPin: from.pin ?? '',
    fromNode: from.node ?? '',
    toConnector: to.connector ?? '',
    toPin: to.pin ?? '',
    toNode: to.node ?? '',
    wire: 150,
    color: '红',
    color2: '',
    lengthMm: 300,
    lengthSrc: '估算',
    group: '',
    segments: [],
    remark: ''
  }
}

/**
 * 主干：CN1 —800→ A —700→ B —900→ CN6（B 用来让 A 不是最后一支）
 * A 下挂三台灯 CN2 / CN3 / CN4，三台的 B+ 都由并接点 S1 供：
 *   CN1-1 → S1（进 1 根）
 *   S1 → CN2-1 / CN3-1 / CN4-1（出 3 根）
 */
function source(withSplice: boolean): BoardSource {
  const connectors = [
    conn('c1', 'CN1', 4),
    conn('c2', 'CN2', 4),
    conn('c3', 'CN3', 4),
    conn('c4', 'CN4', 4),
    conn('c6', 'CN6', 4),
    conn('c7', 'CN7', 4)
  ]
  const nodes = [
    node('n1', '接插件', 'c1', 'HX.CN1'),
    node('na', '分支点', '', '分支点 A'),
    node('n2', '接插件', 'c2', 'HX.CN2'),
    node('n3', '接插件', 'c3', 'HX.CN3'),
    node('n4', '接插件', 'c4', 'HX.CN4'),
    node('nb', '分支点', '', '分支点 B'),
    node('n7', '接插件', 'c7', 'HX.CN7'),
    node('n6', '接插件', 'c6', 'HX.CN6'),
    node('ns1', '并接点', '', 'S1')
  ]
  const segments = [
    segment('n1', 'na', 800),
    segment('na', 'nb', 700),
    segment('nb', 'n6', 900),
    segment('na', 'n2', 250),
    segment('na', 'n3', 250),
    segment('na', 'n4', 250),
    segment('nb', 'n7', 220)
  ]
  const wires = withSplice
    ? [
        wire({ connector: 'c1', pin: '1' }, { node: 'ns1' }),
        wire({ node: 'ns1' }, { connector: 'c2', pin: '1' }),
        wire({ node: 'ns1' }, { connector: 'c3', pin: '1' }),
        wire({ node: 'ns1' }, { connector: 'c4', pin: '1' })
      ]
    : []
  return {
    connectors,
    pins: [],
    wires,
    tree: { nodes, segments, problems: [] },
    splices: [{ id: 'ns1', name: 'S1' }]
  }
}

function branchOf(sourceData: BoardSource, short: string): ReturnType<typeof buildBoard>['branches'][number] | undefined {
  return buildBoard(sourceData, { kind: 'all' }).branches.find((item) => item.short === short)
}

describe('并接点', () => {
  it('A 的断面是「并接增殖」，不是断面不闭合', () => {
    const board = buildBoard(source(true), { kind: 'all' })
    const a = board.branches.find((item) => item.short === 'A')
    expect(a).toBeDefined()
    expect(a!.pass).toBe(1)
    expect(a!.own).toBe(3)
    expect(a!.level).toBe('info')
    expect(a!.note).toContain('并接')
    expect(a!.note).toContain('S1')
  })

  it('并接点画在 A 上，进 1 出 3', () => {
    const board = buildBoard(source(true), { kind: 'all' })
    expect(board.splices.length).toBe(1)
    const s = board.splices[0]
    expect(s.placed).toBe(true)
    expect(s.at).toBe('A')
    expect(s.incoming).toBe(1)
    expect(s.outgoing).toBe(3)
    expect(s.gain).toBe(2)
    const a = board.branches.find((item) => item.short === 'A')
    expect(s.x).toBe(a!.x)
  })

  it('同一锚点上的多个并接点各自成条：名字不合并、根数不混算、上下错开', () => {
    const base = source(true)
    const nodes = [
      ...base.tree!.nodes,
      node('ns2', '并接点', '', 'J2'),
      node('ns3', '并接点', '', 'J3')
    ]
    const wires = [
      ...(base.wires ?? []),
      wire({ connector: 'c1', pin: '2' }, { node: 'ns2' }),
      wire({ node: 'ns2' }, { connector: 'c2', pin: '2' }),
      wire({ node: 'ns2' }, { connector: 'c3', pin: '2' }),
      wire({ connector: 'c1', pin: '3' }, { node: 'ns3' }),
      wire({ node: 'ns3' }, { connector: 'c2', pin: '3' }),
      wire({ node: 'ns3' }, { connector: 'c3', pin: '3' })
    ]
    const board = buildBoard(
      {
        ...base,
        tree: { ...base.tree!, nodes },
        wires,
        splices: [
          ...(base.splices ?? []),
          { id: 'ns2', name: 'J2' },
          { id: 'ns3', name: 'J3' }
        ]
      },
      { kind: 'all' }
    )
    expect(board.splices.map((item) => item.name)).toEqual(['S1', 'J2', 'J3'])
    expect(board.splices.map((item) => `${item.incoming}→${item.outgoing}`)).toEqual(['1→3', '1→2', '1→2'])
    expect(new Set(board.splices.map((item) => item.y)).size).toBe(1)
    // 点在线上（同一个 y），沿导线左右错开；名字行各自抬高一行
    expect(new Set(board.splices.map((item) => item.x)).size).toBe(3)
    expect(new Set(board.splices.map((item) => item.labelY)).size).toBe(3)
  })

  it('端点被删的并接点不画图，但清单里点名（placed=false）', () => {
    const board = buildBoard(source(false), { kind: 'all' })
    expect(board.splices.length).toBe(1)
    expect(board.splices[0].placed).toBe(false)
    // 没有线经过时 A 是「没有任何导线经过这里」
    const a = branchOf(source(false), 'A')
    expect(a!.level).toBe('warn')
    expect(board.splices[0].gain).toBe(0)
  })
})
