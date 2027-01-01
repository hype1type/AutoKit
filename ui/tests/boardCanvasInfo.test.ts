import { describe, expect, it } from 'vitest'
import type { PinSetRow, TreeDoc } from '../src/api/harness'
import type { Board } from '../src/ui/harnessBoard/boardModel'
import { branchOptionsOf, connectorNameOf, featureOptionsOf, summaryOf } from '../src/ui/harnessBoard/boardCanvasInfo'

describe('boardCanvasInfo', () => {
  it('分支下拉用节点名 + 接插件名，接插件名已在节点名里时不重复拼接', () => {
    const tree = {
      nodes: [
        { id: 'n1', name: '车身', kind: 'root', connector: '' },
        { id: 'n2', name: '前舱', kind: 'node', connector: 'c1' },
        { id: 'n3', name: 'CN1', kind: 'node', connector: 'c1' },
        { id: 'n4', name: '', kind: '分支点', connector: '' }
      ],
      segments: [
        { id: 's1', from: 'n1', to: 'n2', lengthMm: 1200 },
        { id: 's2', from: 'n1', to: 'n3', lengthMm: null },
        { id: 's3', from: 'n4', to: 'n1', lengthMm: 80 }
      ]
    } as unknown as TreeDoc
    expect(connectorNameOf(tree, 'c1')).toBe('前舱')
    expect(connectorNameOf(tree, 'missing')).toBe('missing')
    expect(branchOptionsOf(tree)).toEqual([
      { id: 's1', label: '车身 → 前舱 1200mm' },
      { id: 's2', label: '车身 → CN1 前舱' },
      // 空名称不显示类型名「分支点」，退回节点号 n4
      { id: 's3', label: 'n4 → 车身 80mm' }
    ])
    expect(branchOptionsOf(null)).toEqual([])
  })

  it('功能下拉优先信号名、空信号退回功能描述并去重排序', () => {
    const rows = [
      { configs: { 标准: [{ signal: 'SPD' }, { signal: ' ', desc: '照明' }, { signal: 'SPD' }] } },
      { configs: { 标准: [{ signal: '', desc: '倒车' }, { signal: '', desc: ' ' }] } }
    ] as unknown as PinSetRow[]
    expect(featureOptionsOf(rows)).toEqual(['SPD', '倒车', '照明'].sort((a, b) => a.localeCompare(b, 'zh')))
  })

  it('摘要统计已用端子、待核分支、二级分支、并接、校验与未画入总图的主干', () => {
    const board = {
      houses: [
        { pins: [{ state: '已用' }, { state: '空' }, { state: '已用' }] },
        { pins: [{ state: '空' }] }
      ],
      branches: [
        { id: 'b1', level: 'warn' },
        { id: 'b2', level: 'ok' },
        { id: 'b3', level: 'info' }
      ],
      sideBranches: [{ label: 'A1' }],
      splices: [{ id: 's1' }],
      forks: [{ segments: [{}, {}] }]
    } as unknown as Board
    const text = summaryOf({
      board,
      checked: new Set(['b1']),
      issueCount: 3,
      errorCount: 1,
      kind: 'feature',
      branchId: '',
      featureValue: 'SPD',
      onlyPath: true
    })
    expect(text).toContain('2 台接插件 · 2 根已用端子')
    expect(text).toContain('3 个分支点 · 1 处待核')
    expect(text).toContain('二级 1 处')
    expect(text).toContain('并接 1 处')
    expect(text).toContain('校验 1 错 · 2 提醒')
    expect(text).toContain('另有 2 支主干没画进总图')
    expect(text).toContain('功能：SPD（只看回路）')
    expect(summaryOf({ board: null, checked: new Set(), issueCount: 0, errorCount: 0, kind: 'all', branchId: '', featureValue: '', onlyPath: false })).toBe('线束图')
  })
})