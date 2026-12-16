/**
 * 线束图 SVG 导出：矢量输出要能拿到与屏幕同一套画法画出来的路径和文字。
 */
import { describe, expect, it } from 'vitest'

import type { ConnectorRow, TreeNodeRow, TreeSegmentRow, WireRow } from '../src/api/harness'
import { buildBoard, type BoardSource } from '../src/ui/harnessBoard/boardModel'
import { boardToSvg } from '../src/ui/harnessBoard/boardSvg'

function conn(id: string, code: string, cavities: number): ConnectorRow {
  return {
    id, code, name: '', deviceId: '', role: '', model: 'DJ7021-6.3-21', cavities, mate: '', pinMap: '', sheets: [], remark: ''
  }
}
function node(id: string, kind: string, connector = '', name = ''): TreeNodeRow {
  return { id, kind, connector, name, coord: '' }
}
function segment(from: string, to: string, lengthMm: number): TreeSegmentRow {
  return { id: `s-${from}-${to}`, from, to, lengthMm, lengthSrc: '估算', wrap: '' }
}
function wire(from: { connector?: string; pin?: string; node?: string }, to: { connector?: string; pin?: string; node?: string }): WireRow {
  return {
    id: `w-${from.connector ?? from.node}-${to.connector ?? to.node}`,
    no: '', fromConnector: from.connector ?? '', fromPin: from.pin ?? '', fromNode: from.node ?? '',
    toConnector: to.connector ?? '', toPin: to.pin ?? '', toNode: to.node ?? '',
    wire: 75, color: '红', color2: '', lengthMm: 300, lengthSrc: '估算', group: '', segments: [], remark: ''
  }
}

function sample(): BoardSource {
  return {
    connectors: [conn('c1', 'CN1', 2), conn('c2', 'CN2', 2), conn('c3', 'CN3', 2)],
    pins: [],
    tree: {
      nodes: [
        node('n1', '接插件', 'c1', 'CN1'),
        node('na', '分支点', '', '分支点 A'),
        node('n2', '接插件', 'c2', 'CN2'),
        node('n3', '接插件', 'c3', 'CN3')
      ],
      segments: [segment('n1', 'na', 500), segment('na', 'n2', 300), segment('na', 'n3', 300)],
      problems: []
    },
    wires: [
      wire({ connector: 'c1', pin: '1' }, { node: 'ns1' }),
      wire({ node: 'ns1' }, { connector: 'c2', pin: '1' }),
      wire({ node: 'ns1' }, { connector: 'c3', pin: '1' })
    ],
    splices: [{ id: 'ns1', name: 'S1' }]
  }
}

describe('boardToSvg', () => {
  it('输出独立 SVG，带 viewBox 和与画布同一套的路径/文字', () => {
    const board = buildBoard(sample(), { kind: 'all' })
    const svg = boardToSvg(board)
    expect(svg.startsWith('<?xml')).toBe(true)
    expect(svg).toContain('<svg xmlns="http://www.w3.org/2000/svg"')
    expect(svg).toContain('viewBox=')
    expect(svg).toContain('<path')
    expect(svg).toContain('<text')
    expect(svg).toContain('>CN1<')
    expect(svg).toContain('S1 1→2')
    expect(svg).not.toContain('NaN')
    expect(svg).not.toContain('undefined')
  })

  it('接插件图上同时写编号、名称和型号', () => {
    const source = sample()
    source.connectors[0].name = '顶灯总插头'
    const board = buildBoard(source, { kind: 'all' })
    const svg = boardToSvg(board)
    expect(svg).toContain('>CN1<')
    expect(svg).toContain('>顶灯总插头<')
    expect(svg).toContain('>DJ7021-6.3-21<')
  })

  it('固定浅色纸：即使传了 dark，导出的底色仍是浅色', () => {
    const board = buildBoard(sample(), { kind: 'all' })
    const svg = boardToSvg(board, { zoom: 1, dark: true })
    expect(svg).toContain('fill="#fbfcfd"')
    expect(svg).not.toContain('fill="#1a1d22"')
  })
})