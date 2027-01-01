/**
 * 线束检查器（右栏）+ 共用口径的完成度 / 待办纯函数。
 *
 * 检查器只是把完成度页已经算好的数换个位置常驻：它和完成度页必须用**同一份**
 * 待办口径（`harnessTodos`），否则两处显示的问题数会对不上。
 */
import { describe, expect, it } from 'vitest'
import { mount } from '@vue/test-utils'

import HarnessInspector from '../src/components/harness/HarnessInspector.vue'
import type {
  BomRow,
  HarnessDoc,
  HarnessVersionInfo,
  ProgressRow,
  WireStatsRow
} from '../src/api/harness'
import { harnessScore, harnessTodos } from '../src/ui/harnessScore'

function progress(patch: Partial<ProgressRow> = {}): ProgressRow {
  return { connectors: 3, missingPins: 0, pinsWithoutSignal: 0, blankPins: 2, reservedPins: 1, ...patch }
}
function wireStats(patch: Partial<WireStatsRow> = {}): WireStatsRow {
  return { total: 10, noWire: 1, noLength: 2, noLengthSrc: 1, dangling: 0, duplicateNo: 0, ...patch }
}
function extra(patch: Partial<{ pins: number; matesOpen: number; matesTotal: number; treeNodes: number; treeConnectors: number }> = {}) {
  return { pins: 8, matesOpen: 1, matesTotal: 5, treeNodes: 2, treeConnectors: 3, ...patch }
}
function doc(patch: Partial<HarnessDoc> = {}): HarnessDoc {
  return {
    id: 'h-0001',
    code: 'HX-0101',
    name: '前舱线束',
    remark: '',
    drawings: [],
    connectors: [{ id: 'c1' }, { id: 'c2' }, { id: 'c3' }] as HarnessDoc['connectors'],
    pins: [],
    progress: progress(),
    ...patch
  }
}
function bom(patch: Partial<BomRow> = {}): BomRow {
  return {
    materials: [],
    gaps: ['缺线径的导线算不进物料'],
    wireCount: 10,
    wireLengthMm: 12000,
    wireNoLength: 2,
    wireNoSrc: 1,
    ...patch
  }
}
function version(stamp: string, at: string): HarnessVersionInfo {
  return { stamp, at, code: 'HX-0101', name: '前舱线束', connectors: 3, pins: 62, wires: 48, nodes: 3, segments: 2 }
}
const TABS = [
  { id: 'tree', label: '走向', count: 3, tone: '' },
  { id: 'pins', label: '接插件 / 孔位', count: 3, tone: '' },
  { id: 'wires', label: '导线', count: 10, tone: 'bad' },
  { id: 'bom', label: '物料', count: 4, tone: 'warn' }
]

function mountInsp(
  overrides: Partial<{
    doc: HarnessDoc
    wires: WireStatsRow | null
    tree: { nodes: number; segments: number; problems: number }
    mates: { total: number; open: number }
    history: HarnessVersionInfo[]
    bom: BomRow | null
  }> = {}
) {
  return mount(HarnessInspector, {
    props: {
      doc: doc(),
      stats: { connectors: 3, pins: 8, wires: 10, length: '12450' },
      tabs: TABS,
      activeTab: 'wires',
      wires: wireStats(),
      tree: { nodes: 2, segments: 1, problems: 0 },
      mates: { total: 5, open: 1 },
      ...overrides,
      bom: overrides.bom === undefined ? bom() : overrides.bom,
      history: overrides.history ?? [version('s2', '2026-12-18 10:24'), version('s1', '2026-12-17 16:08')]
    }
  })
}

describe('harnessTodos（与完成度页共用）', () => {
  it('挡事的算 bad，提示类算 warn，顺序与口径固定', () => {
    const list = harnessTodos(progress(), wireStats(), extra())
    expect(list.map((item) => item.text)).toEqual([
      '1 根缺线径',
      '1 根有长度没写来源',
      '1 个接插件没配对或只填了一头'
    ])
    expect(list.map((item) => item.tone)).toEqual(['bad', 'warn', 'warn'])
    expect(list.map((item) => item.tab)).toEqual(['wires', 'wires', 'link'])
  })

  it('端点失效 / 线号重复 / 缺孔位表都归到挡事那一档', () => {
    const list = harnessTodos(
      progress({ missingPins: 1 }),
      wireStats({ dangling: 2, duplicateNo: 1 }),
      extra()
    )
    expect(list.filter((item) => item.tone === 'bad').map((item) => item.tab)).toEqual(['pins', 'wires', 'wires', 'wires'])
  })

  it('全都齐了就是空清单', () => {
    const calm = harnessTodos(
      progress({ connectors: 2, missingPins: 0, pinsWithoutSignal: 0 }),
      wireStats({ noWire: 0, noLengthSrc: 0 }),
      extra({ matesOpen: 0, treeNodes: 3 })
    )
    expect(calm).toEqual([])
  })
})

describe('harnessScore（完成度环）', () => {
  it('四项各算占比再取均值，分母为 0 的项不参与', () => {
    // 孔 (8-2-1)/8 = 0.625；导线 (10-1)/10 = 0.9；走向 2/3；配对 (5-1)/5 = 0.8
    const { pct, parts } = harnessScore(progress(), wireStats(), extra())
    expect(parts.map((part) => part.label)).toEqual(['孔', '导线', '走向', '配对'])
    // 均值 = (0.625 + 0.9 + 0.6667 + 0.8) / 4 = 0.7479
    expect(pct).toBe(75)
  })

  it('还没有导线时，导线项不把完成度拉成 0', () => {
    const { pct, parts } = harnessScore(
      progress({ blankPins: 0, reservedPins: 0 }),
      wireStats({ total: 0 }),
      extra({ treeNodes: 3, matesOpen: 0 })
    )
    expect(parts.find((part) => part.label === '导线')?.ratio).toBeNull()
    expect(pct).toBe(100)
  })

  it('什么都没有时给 0，不是 NaN', () => {
    const { pct } = harnessScore(
      progress({ connectors: 0 }),
      null,
      { pins: 0, matesOpen: 0, matesTotal: 0, treeNodes: 0, treeConnectors: 0 }
    )
    expect(pct).toBe(0)
  })
})

describe('线束检查器（三栏右栏）', () => {
  it('显示完成度环、四项摘要与计数', () => {
    const wrapper = mountInsp()
    expect(wrapper.find('.pct').text()).toContain('75')
    expect(wrapper.find('.brief').text()).toContain('3 接插件 · 8 孔')
    expect(wrapper.find('.brief').text()).toContain('10 根导线 · 12450 mm')
    expect(wrapper.find('.parts').text()).toContain('孔 5/8')
  })

  it('待处理把待办与物料缺口并在一起，点一条发 goto 到对应分区', async () => {
    const wrapper = mountInsp()
    const todoSec = wrapper.findAll('.sec')[1]
    const buttons = todoSec.findAll('.todo')
    // 3 条待办 + 1 条物料缺口
    expect(buttons.length).toBe(4)
    expect(wrapper.text()).toContain('待处理 · 4')
    await buttons[0].trigger('click')
    await buttons[3].trigger('click')
    expect(wrapper.emitted('goto')).toEqual([['wires'], ['bom']])
  })

  it('没有待办时显示绿色放行条', () => {
    const wrapper = mountInsp({
      doc: doc({ connectors: [], progress: progress({ connectors: 0, missingPins: 0, pinsWithoutSignal: 0 }) }),
      wires: wireStats({ total: 0, noWire: 0, noLengthSrc: 0 }),
      tree: { nodes: 0, segments: 0, problems: 0 },
      mates: { total: 0, open: 0 },
      bom: bom({ gaps: [] })
    })
    expect(wrapper.findAll('.sec')[1].findAll('.todo').length).toBe(0)
    expect(wrapper.find('.calm.ok').text()).toContain('没有待处理的问题')
    expect(wrapper.text()).toContain('待处理 · 0')
  })

  it('分区状态用父给的 tabs（不自己判定），点一行发 goto', async () => {
    const wrapper = mountInsp()
    const rows = wrapper.findAll('.srow')
    expect(rows.map((row) => row.find('.nm').text())).toEqual(['走向', '接插件 / 孔位', '导线', '物料'])
    expect(rows[0].find('.dot').classes()).toContain('ok')
    expect(rows[2].find('.dot').classes()).toContain('bad')
    expect(wrapper.find('.srow.on').text()).toContain('导线')
    await rows[0].trigger('click')
    expect(wrapper.emitted('goto')?.[0]).toEqual(['tree'])
  })

  it('版本历史列最近几条，点任意一条 / 底部按钮都开历史弹窗', async () => {
    const wrapper = mountInsp()
    const items = wrapper.findAll('.todo.plain')
    expect(items.length).toBe(2)
    expect(items[0].text()).toContain('2026-12-18 10:24')
    expect(items[0].text()).toContain('3 接插件 · 48 导线')
    await items[0].trigger('click')
    await wrapper.find('.all-history').trigger('click')
    expect(wrapper.emitted('history')?.length).toBe(2)
  })

  it('没有历史快照时给一句说明，入口按钮仍在', async () => {
    const wrapper = mountInsp({ history: [] })
    expect(wrapper.text()).toContain('还没有历史快照')
    await wrapper.find('.all-history').trigger('click')
    expect(wrapper.emitted('history')?.length).toBe(1)
  })

  it('收起按钮发 update:folded(true)（把宽度还给表格）', async () => {
    const wrapper = mountInsp()
    await wrapper.find('.fold').trigger('click')
    expect(wrapper.emitted('update:folded')).toEqual([[true]])
  })

  it('收起后只画一条窄轨，点一下发 update:folded(false)', async () => {
    const wrapper = mount(HarnessInspector, {
      props: {
        doc: doc(),
        stats: { connectors: 3, pins: 8, wires: 10, length: '' },
        tabs: TABS,
        activeTab: 'tree',
        wires: wireStats(),
        tree: { nodes: 2, segments: 1, problems: 0 },
        mates: { total: 5, open: 1 },
        bom: bom(),
        history: [],
        folded: true
      }
    })
    expect(wrapper.find('.insp').exists()).toBe(false)
    const rail = wrapper.find('.rail')
    expect(rail.exists()).toBe(true)
    expect(rail.text()).toContain('检查器')
    await rail.trigger('click')
    expect(wrapper.emitted('update:folded')).toEqual([[false]])
  })
})