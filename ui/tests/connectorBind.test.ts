/**
 * 接插件缩孔 / 绑定更少孔型号时的孔位安全检查。
 *
 * 空置 / 预留且无导线引用可以裁；填过内容、状态已用、或被导线指着必须拦下，
 * 并点名是哪一孔。和核心层 `pin_trim_problems` 同一套口径。
 */
import { describe, expect, it } from 'vitest'

import { checkPinTrim } from '../src/ui/connectorBind'
import type { PinRow, WireRow } from '../src/api/harness'

function pin(no: string, patch: Partial<PinRow> = {}): PinRow {
  return {
    no,
    state: '空置',
    signal: '',
    code: '',
    desc: '',
    descSrc: '',
    kind: '',
    dir: '',
    currentMa: null,
    wire: null,
    terminal: '',
    fuse: '',
    ground: '',
    deviceId: '',
    devicePort: '',
    remark: '',
    ...patch
  }
}

function wire(no: string, patch: Partial<WireRow> = {}): WireRow {
  return {
    id: `w-${no}`,
    no,
    fromConnector: 'c-0002',
    fromPin: '1',
    fromNode: '',
    toConnector: 'c-0003',
    toPin: '1',
    toNode: '',
    wire: null,
    color: '',
    color2: '',
    lengthMm: null,
    lengthSrc: '',
    group: '',
    segments: [],
    remark: '',
    ...patch
  }
}

describe('缩孔前的孔位检查', () => {
  it('没有裁孔时不报任何问题', () => {
    const result = checkPinTrim('c-0001', [pin('1'), pin('2')], [], 2)
    expect(result).toEqual({ removed: [], problems: [] })
  })

  it('空置 / 预留且没有导线引用：可以裁，只列出要裁的孔号', () => {
    const pins = [pin('1'), pin('2', { state: '预留' }), pin('3')]
    const result = checkPinTrim('c-0001', pins, [], 2)
    expect(result.removed).toEqual(['3'])
    expect(result.problems).toEqual([])
  })

  it('已用或填过内容的孔必须拦下并点名', () => {
    const pins = [pin('1'), pin('2', { state: '已用', signal: 'GND' }), pin('3', { remark: '备用' })]
    const result = checkPinTrim('c-0001', pins, [], 1)
    expect(result.removed).toEqual(['2', '3'])
    expect(result.problems).toHaveLength(2)
    expect(result.problems[0]).toContain('2 号孔')
    expect(result.problems[0]).toContain('已用')
    expect(result.problems[1]).toContain('3 号孔')
  })

  it('孔本身是空的，但有导线引用：同样拦下并带上线号', () => {
    const pins = [pin('1'), pin('2')]
    const wires = [wire('W0007', { fromConnector: 'c-0001', fromPin: '2' })]
    const result = checkPinTrim('c-0001', pins, wires, 1)
    expect(result.problems).toHaveLength(1)
    expect(result.problems[0]).toContain('2 号孔')
    expect(result.problems[0]).toContain('W0007')
  })

  it('别的接插件或别的孔上的导线不算引用', () => {
    const pins = [pin('1'), pin('2')]
    const wires = [
      wire('W0001', { fromConnector: 'c-0009', fromPin: '2' }),
      wire('W0002', { fromConnector: 'c-0001', fromPin: '1' }),
      wire('W0003', { toConnector: 'c-0001', toPin: '1' })
    ]
    const result = checkPinTrim('c-0001', pins, wires, 1)
    expect(result.problems).toEqual([])
  })
})