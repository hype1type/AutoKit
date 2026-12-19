import { describe, expect, it } from 'vitest'

import {
  checkHarnessConsistency,
  consistencySummary,
  type ConsistencyInput
} from '../src/ui/harnessBoard/drawingConsistency'
import {
  buildExpandedReportHtml,
  buildExpandedSvg,
  branchReportRows,
  escapeXml
} from '../src/ui/harnessBoard/expandedExport'
import { layoutExpanded, type ExpandedInput } from '../src/ui/harnessBoard/expandedBoard'

const connector = { id: 'c-1', code: 'P1', name: '主插头' } as never
const pinSet = {
  connector: 'c-1',
  configs: {
    default: [
      { no: '1', name: '', signal: 'B+', desc: '', terminal: '', seal: '', blank: false, reserved: false },
      { no: '2', name: '', signal: 'GND', desc: '', terminal: '', seal: '', blank: false, reserved: false }
    ]
  }
} as never

function base(): ConsistencyInput {
  return {
    connectors: [connector],
    pins: [pinSet],
    wires: {
      wires: [
        {
          id: 'w-1',
          no: 'W0001',
          fromConnector: 'c-1',
          fromPin: '1',
          fromNode: '',
          toConnector: 'c-1',
          toPin: '2',
          toNode: '',
          wire: 100,
          color: '红',
          color2: '',
          lengthMm: 500,
          lengthSrc: '实测',
          group: '',
          segments: ['s-1'],
          remark: ''
        }
      ],
      splices: [{ id: 'j-1' } as never]
    },
    nodes: [
      { id: 'n-1', kind: '接插件', connector: 'c-1', name: '主插头', remark: '', coord: '' },
      { id: 'n-2', kind: '分支点', connector: '', name: '分支点 A', remark: '', coord: '' }
    ],
    segments: [{ id: 's-1', from: 'n-1', to: 'n-2', lengthMm: 500, lengthSrc: '实测', wrap: '', dir: 'right' }],
    fixedPoints: [],
    protections: [],
    attachments: []
  }
}

describe('drawingConsistency 跨图一致性 / DFM', () => {
  it('一致的样例没有问题', () => {
    expect(checkHarnessConsistency(base())).toEqual([])
  })

  it('导线孔号在孔位表不存在、接插件悬空都报错', () => {
    const input = base()
    input.wires.wires[0].toPin = '99'
    input.nodes[0].connector = 'c-404'
    const issues = checkHarnessConsistency(input)
    expect(issues.some((i) => i.text.includes('孔号 P1-99'))).toBe(true)
    expect(issues.some((i) => i.text.includes('悬空引用'))).toBe(true)
  })

  it('同一孔位被两根线占用属于电气错误', () => {
    const input = base()
    input.wires.wires.push({ ...input.wires.wires[0], id: 'w-2', no: 'W0002', toPin: '1' })
    const issues = checkHarnessConsistency(input)
    expect(issues.some((i) => i.kind === 'electrical' && i.text.includes('孔位 P1-1 被'))).toBe(true)
  })

  it('导线经过的分支段已删除、固定点越界、包覆超段长都能定位', () => {
    const input = base()
    input.wires.wires[0].segments = ['s-gone']
    input.fixedPoints = [
      { id: 'fp-1', segmentId: 's-1', positionMm: 800, kind: '卡扣', code: 'CL-1', name: '', orientation: '', remark: '' }
    ]
    input.protections = [
      { id: 'pr-1', segmentId: 's-1', startMm: 0, endMm: 900, material: '波纹管', spec: '', color: '', overlapPct: 120, remark: '' }
    ]
    const issues = checkHarnessConsistency(input)
    expect(issues.some((i) => i.text.includes('s-gone'))).toBe(true)
    expect(issues.some((i) => i.text.includes('超出分支段'))).toBe(true)
    expect(issues.some((i) => i.text.includes('搭接率'))).toBe(true)
    const summary = consistencySummary(issues)
    expect(summary.errors + summary.warnings).toBe(issues.length)
    expect(summary.bySource.展开图).toBeGreaterThan(0)
  })
})

describe('expandedExport 正式导出与报表', () => {
  const tree: ExpandedInput = {
    nodes: [
      { id: 'n-1', kind: '接插件', connector: 'c-1', name: '插头 <P1>', remark: '', coord: '' },
      { id: 'n-2', kind: '分支点', connector: '', name: '分支点 A', remark: '', coord: '' }
    ],
    segments: [{ id: 's-1', from: 'n-1', to: 'n-2', lengthMm: 800, lengthSrc: '实测', wrap: '', dir: 'right' }],
    fixedPoints: [
      { id: 'fp-1', segmentId: 's-1', positionMm: 400, kind: '卡扣', code: 'CL-01', name: '', orientation: '', remark: '' }
    ],
    protections: []
  }
  const meta = {
    harnessCode: 'HX-001',
    harnessName: '主<线束>',
    drawingNo: 'DWG-01',
    revision: 'A',
    date: '2026-12-19'
  }

  it('SVG 带图框、标题栏、比例声明，并转义特殊字符', () => {
    const layout = layoutExpanded(tree, 'proportional')
    const svg = buildExpandedSvg(layout, meta)
    expect(svg.startsWith('<svg')).toBe(true)
    expect(svg).toContain('HX-001')
    expect(svg).toContain('线束展开图（按长度比例）')
    expect(svg).toContain('按段长比例')
    expect(svg).toContain('单位')
    expect(svg).toContain('插头 &lt;P1&gt;')
    expect(svg).toContain('主&lt;线束&gt;')
    expect(svg).not.toContain('插头 <P1>')
  })

  it('等长示意导出明确写不按比例', () => {
    const layout = layoutExpanded(tree, 'equal')
    const svg = buildExpandedSvg(layout, meta)
    expect(svg).toContain('不按比例')
    expect(svg).toContain('等长示意')
  })

  it('报表含段表、分支表、附件、工艺提示并转义', () => {
    const layout = layoutExpanded(tree, 'proportional')
    const html = buildExpandedReportHtml({
      layout,
      meta,
      segmentTable: [
        {
          id: 's-1',
          from: 'n-1',
          to: 'n-2',
          fromLabel: '插头<P1>',
          toLabel: '分支点 A',
          lengthMm: 800,
          lengthSrc: '实测',
          wrap: '',
          wireCount: 2,
          fixedSummary: '卡扣@400',
          protectionSummary: ''
        }
      ],
      attachments: [{ id: 'at-1', kind: '支架', code: 'BR-1', name: '固定支架', qty: 2, unit: '个', remark: '' }]
    })
    expect(html).toContain('线束段表')
    expect(html).toContain('分支表')
    expect(html).toContain('手工附件物料')
    expect(html).toContain('工艺与数据提示')
    expect(html).toContain('插头&lt;P1&gt;')
    expect(html).toContain('固定支架')
    expect(html).toContain('HX-001')
    expect(branchReportRows(layout)[0].lengthText).toBe('800 mm')
    expect(escapeXml(`a & "b"`)).toBe('a &amp; &quot;b&quot;')
  })
})