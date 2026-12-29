/**
 * 走向长度建议在导线表里的落点：行内采用 / 锁定 / 过期，以及整表批量填入的边界。
 */
import ElementPlus from 'element-plus'
import { flushPromises, mount } from '@vue/test-utils'
import { describe, expect, it, vi } from 'vitest'
import { reactive } from 'vue'

import type { TreeDoc, WireRow } from '../src/api/harness'
import WireRowCells from '../src/components/harness/WireRowCells.vue'
import WireTable from '../src/components/harness/WireTable.vue'
import { emptyWire } from '../src/ui/harnessWire'
import {
  buildWireLengthContext,
  estimateWireLength,
  type WireLengthEstimate
} from '../src/ui/harnessWireLength'

vi.mock('../src/api/uiExtra', () => ({
  uiExtraGet: vi.fn(async () => null),
  uiExtraSet: vi.fn(async () => null)
}))

const tree: TreeDoc = {
  nodes: [
    { id: 'n1', kind: '接插件', connector: 'c1', name: 'X01', coord: '' },
    { id: 'n2', kind: '分支点', connector: '', name: 'P1', coord: '' },
    { id: 'n3', kind: '接插件', connector: 'c2', name: 'X02', coord: '' }
  ],
  segments: [
    { id: 's1', from: 'n1', to: 'n2', lengthMm: 1000, lengthSrc: '计算', wrap: '' },
    { id: 's2', from: 'n2', to: 'n3', lengthMm: 500, lengthSrc: '计算', wrap: '' }
  ],
  problems: []
}

function wire(id: string, extra: Partial<WireRow> = {}): WireRow {
  return {
    ...emptyWire(),
    id,
    no: id.toUpperCase(),
    fromConnector: 'c1',
    fromPin: '1',
    toConnector: 'c2',
    toPin: '1',
    ...extra
  }
}

const est1500 = (w: WireRow): WireLengthEstimate =>
  estimateWireLength(w, buildWireLengthContext(tree, [w], []), 0)

function mountRow(w: WireRow, estimate?: WireLengthEstimate) {
  return mount(WireRowCells, {
    props: {
      wire: w,
      index: 0,
      options: [],
      treeOptions: [],
      wireGroups: [],
      estimate
    },
    global: { plugins: [ElementPlus] }
  })
}

describe('导线行走向建议', () => {
  it('空白行点「采用」写入建议长度并记为计算，同时记撤销点与脏标记', async () => {
    const w = wire('w1')
    const row = mountRow(w, est1500(w))
    expect(row.find('.len-est .est-num').text()).toBe('1500')
    const button = row.find('.est-btn')
    expect(button.text()).toBe('采用')
    await button.trigger('click')
    expect(w.lengthMm).toBe(1500)
    expect(w.lengthSrc).toBe('计算')
    expect(row.emitted('checkpoint')).toBeTruthy()
    expect(row.emitted('dirty')).toBeTruthy()
  })

  it('实测行只显示建议值，没有采用按钮', () => {
    const w = wire('w1', { lengthMm: 1400, lengthSrc: '实测' })
    const row = mountRow(w, est1500(w))
    expect(row.find('.est-btn').exists()).toBe(false)
    expect(row.find('.est-badge.lock').text()).toBe('实测')
  })

  it('「计算」长度过期时显示已过期并可点更新', async () => {
    const w = reactive(wire('w1', { lengthMm: 1400, lengthSrc: '计算' }))
    const row = mountRow(w, est1500(w))
    expect(row.find('.est-badge.stale').text()).toBe('已过期')
    const button = row.find('.est-btn')
    expect(button.text()).toBe('更新')
    await button.trigger('click')
    expect(w.lengthMm).toBe(1500)
    expect(row.find('.est-badge.ok').text()).toBe('已一致')
  })
})

function mountTable(rows: WireRow[]) {
  return mount(WireTable, {
    props: {
      rows,
      tree,
      splices: [],
      groups: [],
      wireGroups: [],
      options: [],
      history: [],
      issues: [],
      stats: {
        total: rows.length,
        noWire: 0,
        noLength: 0,
        noLengthSrc: 0,
        duplicateNo: 0,
        dangling: 0
      },
      canUndo: false,
      canRedo: false
    },
    global: { plugins: [ElementPlus] }
  })
}

describe('导线表批量按走向填入', () => {
  it('改每根余量后建议值 = 路径 + 余量，整表共用这一份余量', async () => {
    const blank = wire('w-blank')
    const wrapper = mountTable([blank])
    await flushPromises()
    const input = wrapper.find('.len-allow-input input')
    expect(input.exists()).toBe(true)
    await input.setValue('100')
    const row = wrapper.findComponent(WireRowCells)
    expect(row.props('estimate')).toMatchObject({
      status: 'ok',
      pathMm: 1500,
      allowanceMm: 100,
      suggestedMm: 1600
    })
  })

  it('只填空白与重算「计算」行，实测 / 估算 / 手填未标来源都保持不动', async () => {
    const blank = wire('w-blank')
    const stale = wire('w-stale', { lengthMm: 1400, lengthSrc: '计算' })
    const measured = wire('w-measured', { lengthMm: 1200, lengthSrc: '实测' })
    const estimated = wire('w-estimated', { lengthMm: 1300, lengthSrc: '估算' })
    const unsourced = wire('w-unsourced', { lengthMm: 1250, lengthSrc: '' })
    const rows = [blank, stale, measured, estimated, unsourced]
    const wrapper = mountTable(rows)
    const button = wrapper.findAll('button').find((node) => node.text().includes('按走向'))!
    expect(button).toBeTruthy()
    await button.trigger('click')
    expect(blank.lengthMm).toBe(1500)
    expect(blank.lengthSrc).toBe('计算')
    expect(stale.lengthMm).toBe(1500)
    expect(measured).toMatchObject({ lengthMm: 1200, lengthSrc: '实测' })
    expect(estimated).toMatchObject({ lengthMm: 1300, lengthSrc: '估算' })
    expect(unsourced).toMatchObject({ lengthMm: 1250, lengthSrc: '' })
    expect(wrapper.emitted('checkpoint')).toBeTruthy()
    expect(wrapper.emitted('dirty')).toBeTruthy()
  })
})
