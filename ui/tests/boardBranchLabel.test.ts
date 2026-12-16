/**
 * 分支点标签落位：不许贴着环下方的竖线、不许压着主干，也不许几个标签互相叠住。
 */
import { describe, expect, it } from 'vitest'

import type { ConnectorRow, TreeNodeRow, TreeSegmentRow, WireRow } from '../src/api/harness'
import { buildBoard, TRUNK_Y, type BoardSource } from '../src/ui/harnessBoard/boardModel'

function conn(id: string, code: string): ConnectorRow {
  return {
    id, code, name: '', deviceId: '', role: '', model: '', cavities: 2, mate: '', pinMap: '', sheets: [], remark: ''
  }
}
function node(id: string, kind: string, connector = '', name = '', remark = ''): TreeNodeRow {
  return { id, kind, connector, name, remark, coord: '' }
}
function segment(from: string, to: string, lengthMm: number): TreeSegmentRow {
  return { id: `s-${from}-${to}`, from, to, lengthMm, lengthSrc: '估算', wrap: '' }
}
function wire(from: { connector?: string; pin?: string; node?: string }, to: { connector?: string; pin?: string; node?: string }, id: string): WireRow {
  return {
    id, no: '', fromConnector: from.connector ?? '', fromPin: from.pin ?? '', fromNode: from.node ?? '',
    toConnector: to.connector ?? '', toPin: to.pin ?? '', toNode: to.node ?? '',
    wire: 75, color: '红', color2: '', lengthMm: 300, lengthSrc: '估算', group: '', segments: [], remark: ''
  }
}

function sample(): BoardSource {
  return {
    connectors: [conn('c1', 'CN1'), conn('c2', 'CN2'), conn('c3', 'CN3'), conn('c4', 'CN4')],
    pins: [],
    tree: {
      nodes: [
        node('n1', '接插件', 'c1', 'CN1'),
        node('na', '分支点', '', '分支点 A', '顶棚左路分支'),
        node('nb', '分支点', '', '分支点 B', '后舱灯分支'),
        node('n2', '接插件', 'c2', 'CN2'),
        node('n3', '接插件', 'c3', 'CN3'),
        node('n4', '接插件', 'c4', 'CN4')
      ],
      segments: [
        segment('n1', 'na', 500),
        segment('na', 'nb', 400),
        segment('na', 'n2', 300),
        segment('nb', 'n3', 300),
        segment('nb', 'n4', 300)
      ],
      problems: []
    },
    wires: [
      wire({ connector: 'c1', pin: '1' }, { node: 'ns1' }, 'w1'),
      wire({ node: 'ns1' }, { connector: 'c2', pin: '1' }, 'w2'),
      wire({ node: 'ns1' }, { connector: 'c3', pin: '1' }, 'w3'),
      wire({ node: 'ns1' }, { connector: 'c4', pin: '1' }, 'w4')
    ],
    splices: [{ id: 'ns1', name: 'S1' }]
  }
}

describe('分支点标签避让', () => {
  it('标签不贴环下的竖线、不压主干，也不互相叠住', () => {
    const board = buildBoard(sample(), { kind: 'all' })
    expect(board.branches.length).toBeGreaterThanOrEqual(2)
    const boxes = board.branches.map((item) => {
      const text = `${item.short} ${item.own}\u00b7${item.along}`
      const w = Math.max((text.length + 1) * 5.4 + 2, item.remark.length * 9 + 4)
      const box = { x1: item.labelX, y1: item.labelY, x2: item.labelX + w, y2: item.labelY + (item.remark === '' ? 10 : 21) }
      // 从空心环往下拉的那条竖线在 x = item.x；标签左右都得离它至少 10（旧值 7 贴着线）
      expect(box.x1 - item.x >= 10 || item.x - box.x2 >= 10).toBe(true)
      // 不压主干（主干粗 2.4，给一点余量）
      expect(box.y1 > TRUNK_Y + 2 || box.y2 < TRUNK_Y - 2).toBe(true)
      return box
    })
    // 备注跟着标签一起落到图上，且另起一行不压标签
    for (const item of board.branches) {
      expect(item.remark).toContain('分支')
      expect(item.remarkY).toBeGreaterThan(item.labelY)
    }
    for (let i = 0; i < boxes.length; i += 1) {
      for (let j = i + 1; j < boxes.length; j += 1) {
        const a = boxes[i]
        const b = boxes[j]
        const overlap =
          a.x1 < b.x2 && a.x2 > b.x1 && a.y1 < b.y2 && a.y2 > b.y1
        expect(overlap).toBe(false)
      }
    }
  })
})