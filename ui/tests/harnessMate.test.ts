/**
 * 配对与全路径的显示规则。
 *
 * 钉住的都是**会骗人**的那几处：
 * 1. `单向` 不是错（黄），`悬空` 才是坏的（红）—— 混成一个颜色，人会去改本该正确的数据；
 * 2. 路径断了要写在汇总里，只报「4 站」会让人以为追到底了；
 * 3. 穿过配对件的那一站没有线号，不能显示成「导线 （空）」。
 */
import { describe, expect, it } from 'vitest'

import type { MateRow, TraceDoc } from '../src/api/harness'
import {
  connectorPairs,
  connectorPurpose,
  harnessCount,
  hopText,
  hopVia,
  mateOptionLabel,
  matePairLabel,
  mateText,
  mateTone,
  pinMapText,
  traceSummary
} from '../src/ui/harnessMate'

function mate(patch: Partial<MateRow> = {}): MateRow {
  return {
    id: 'c-0001',
    key: 'h-0001/c-0001',
    harnessId: 'h-0001',
    harnessCode: 'HX-0101',
    code: 'HX-0101.C01',
    name: '',
    role: '插座',
    model: 'DJ7021-6.3-21',
    cavities: 2,
    deviceId: '',
    mate: '',
    pinMap: '',
    state: '未配对',
    mateCode: '',
    mateHarness: '',
    ...patch
  }
}

function trace(patch: Partial<TraceDoc> = {}): TraceDoc {
  return {
    hops: [
      { harness: 'HX-0101', connector: 'HX-0101.C01', pin: '1', signal: 'KL30', wire: '', viaMate: false },
      { harness: 'HX-0101', connector: 'HX-0101.C02', pin: '1', signal: 'KL30', wire: 'W0001', viaMate: false },
      { harness: 'HX-0201', connector: 'HX-0201.C01', pin: '1', signal: 'KL30', wire: '', viaMate: true }
    ],
    notes: [],
    ...patch
  }
}

describe('配对', () => {
  it('下拉先给编号再给线束：图纸上认的是编号', () => {
    expect(mateOptionLabel(mate())).toBe('HX-0101.C01 · 线束 HX-0101')
  })

  it('配对件那句话按状态分开说', () => {
    expect(mateText(mate())).toBe('未配对')
    expect(mateText(mate({ state: '已配对', mateCode: 'HX-0201.C01' }))).toBe('HX-0201.C01')
    expect(mateText(mate({ state: '单向', mateCode: 'HX-0201.C01' }))).toContain('只填了一头')
    expect(mateText(mate({ state: '悬空', mate: 'h-9/c-1' }))).toContain('不在任何线束里')
  })

  it('单向是黄的不是红的：只有悬空才是坏数据', () => {
    expect(mateTone('已配对')).toBe('ok')
    expect(mateTone('单向')).toBe('warn')
    expect(mateTone('悬空')).toBe('bad')
    expect(mateTone('未配对')).toBe('muted')
    expect(mateTone('待保存')).toBe('muted')
  })
})

describe('用途与中间对接', () => {
  it('用途由器件 / 配对件派生，不新增落盘字段', () => {
    expect(connectorPurpose({ deviceId: 'd-1', mate: '' })).toEqual({
      key: 'device',
      label: '器件端'
    })
    expect(connectorPurpose({ deviceId: '', mate: 'h-2/c-1' })).toEqual({
      key: 'inline',
      label: '中间对接'
    })
    expect(connectorPurpose({ deviceId: ' ', mate: ' ' })).toEqual({
      key: 'open',
      label: '未挂器件'
    })
  })

  it('互指的一对只输出一次，双方没挂器件才算中间对接', () => {
    const a = mate({
      key: 'h-1/c-2',
      id: 'c-2',
      code: 'HX-0101.C02',
      harnessId: 'h-1',
      harnessCode: 'HX-0101',
      deviceId: '',
      mate: 'h-2/c-3',
      state: '已配对',
      mateCode: 'HX-0102.C01',
      pinMap: '1-2,2-1'
    })
    const b = mate({
      key: 'h-2/c-3',
      id: 'c-3',
      code: 'HX-0102.C01',
      harnessId: 'h-2',
      harnessCode: 'HX-0102',
      deviceId: '',
      mate: 'h-1/c-2',
      state: '已配对',
      mateCode: 'HX-0101.C02',
      pinMap: ''
    })
    const pairs = connectorPairs([b, a])
    expect(pairs).toHaveLength(1)
    expect(pairs[0].a.key).toBe('h-1/c-2')
    expect(pairs[0].b?.key).toBe('h-2/c-3')
    expect(pairs[0].inline).toBe(true)
    expect(pairs[0].pinMap).toBe('1-2,2-1')
    expect(matePairLabel(pairs[0])).toBe('HX-0101.C02 · 线束 HX-0101 ↔ HX-0102.C01 · 线束 HX-0102')

    const hosted = connectorPairs([{ ...a, deviceId: 'd-1' }, b])
    expect(hosted[0].inline).toBe(false)
    expect(pinMapText({ pinMap: '' })).toBe('1-1')
  })

  it('单向、悬空、自指都保留但不算中间对接', () => {
    const oneWay = mate({
      key: 'h-1/c-1',
      id: 'c-1',
      code: 'HX-0101.C01',
      deviceId: '',
      mate: 'h-2/c-9',
      state: '单向'
    })
    const target = mate({
      key: 'h-2/c-9',
      id: 'c-9',
      code: 'HX-0102.C09',
      harnessId: 'h-2',
      harnessCode: 'HX-0102',
      deviceId: '',
      mate: '',
      state: '未配对'
    })
    const missing = mate({
      key: 'h-1/c-2',
      id: 'c-2',
      code: 'HX-0101.C02',
      mate: 'h-9/c-1',
      state: '悬空'
    })
    const self = mate({
      key: 'h-1/c-3',
      id: 'c-3',
      code: 'HX-0101.C03',
      mate: 'h-1/c-3',
      state: '悬空'
    })
    const pairs = connectorPairs([oneWay, target, missing, self])
    expect(pairs).toHaveLength(3)
    expect(pairs.every((item) => !item.inline)).toBe(true)
    expect(pairs.find((item) => item.a.key === 'h-1/c-1')?.state).toBe('单向')
    expect(pairs.find((item) => item.a.key === 'h-1/c-2')?.b).toBeNull()
    expect(matePairLabel(pairs.find((item) => item.a.key === 'h-1/c-2')!)).toContain('h-9/c-1')
  })
})

describe('全路径', () => {
  it('一站写成「接插件 孔 端子代号」', () => {
    expect(hopText(trace().hops[1])).toBe('HX-0101.C02 孔 1 KL30')
  })

  it('没端子代号就直说，不留空白', () => {
    expect(hopText({ ...trace().hops[0], signal: '  ' })).toContain('（无端子代号）')
  })

  it('穿过配对件的那站不写导线（它没有线号）', () => {
    expect(hopVia(trace().hops[0])).toBe('起点')
    expect(hopVia(trace().hops[1])).toBe('导线 W0001')
    expect(hopVia(trace().hops[2])).toBe('配对')
  })

  it('跨几条线束是去重后的数，不是站数', () => {
    expect(harnessCount(trace())).toBe(2)
  })

  it('断了要说在哪儿断的，不能只报站数', () => {
    const broken = trace({ notes: ['HX-0201.C01 没填配对件：这条路径到这条线束为止'] })
    expect(traceSummary(broken)).toContain('3 站 / 跨 2 条线束')
    expect(traceSummary(broken)).toContain('没填配对件')
  })

  it('一站都没有时把原因直接写出来', () => {
    expect(traceSummary(trace({ hops: [], notes: ['接插件 c-9999 不在任何线束里'] }))).toContain(
      '不在任何线束里'
    )
    expect(traceSummary(trace({ hops: [], notes: [] }))).toContain('没有可追的路径')
  })
})
