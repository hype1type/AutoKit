/**
 * 导线行里的端点格：**二级菜单（接插件 → 孔）**。
 *
 * 钉的是「选完之后落下去的值对不对」：二级菜单中间多做了一层路径，
 * 这里把它拼回 `c-0001|3` / `node:n-0003` 时最容易多拼一个前缀或少拼一个分隔符 ——
 * 那种错不会报错，只会让图纸上这根线连到别的孔。
 */
import ElementPlus from 'element-plus'
import { describe, expect, it } from 'vitest'
import { mount } from '@vue/test-utils'

import type { WireRow } from '../src/api/harness'
import WireRowCells from '../src/components/harness/WireRowCells.vue'
import {
  emptyWire,
  endpointGroups,
  flattenOptions,
  type EndpointOption
} from '../src/ui/harnessWire'
import { endpointTree } from '../src/ui/harnessWire'

const connectors = [
  {
    id: 'c-0001',
    code: 'HX-0101.C01',
    name: '',
    deviceId: '',
    role: '插座',
    model: 'DJ7021-6.3-21',
    cavities: 3,
    mate: '',
    pinMap: '',
    sheets: [],
    remark: ''
  }
]

const sets = [
  {
    connector: 'c-0001',
    configs: {
      标准: ['1', '2'].map((no, index) => ({
        no,
        state: '已用',
        signal: index === 0 ? 'KL30' : 'GND',
        code: '',
        desc: '',
        descSrc: '',
        kind: '',
        dir: '',
        currentMa: null,
        wire: null,
        terminal: '',
        seal: '',
        cavity: '',
        remark: ''
      }))
    }
  }
]

const groups = endpointGroups(connectors as never, sets as never, [{ id: 'n-0003', name: 'J1' }])
const options: EndpointOption[] = flattenOptions(groups)
const treeOptions = endpointTree(groups)

function mountRow(wire: WireRow = emptyWire(), join = false, issues: import('../src/ui/harnessWire').WireRowIssue[] = []) {
  return mount(WireRowCells, {
    props: { wire, index: 0, options, treeOptions, wireGroups: [], join, issues },
    global: { plugins: [ElementPlus] }
  })
}

/** 找到第 `index` 个端点格里的二级菜单（起点是 0，终点是 1）。 */
function cascader(wrapper: ReturnType<typeof mountRow>, index: number) {
  const all = wrapper.findAllComponents({ name: 'ElCascader' })
  return all[index]
}

describe('端点二级菜单', () => {
  it('两个端点格都是二级菜单，不再是平铺下拉', () => {
    const row = mountRow()
    expect(row.findAllComponents({ name: 'ElCascader' })).toHaveLength(2)
    // 端点格里只剩 cascader（颜色 / 条色 / 来源 / 线组那几格仍是普通下拉）
    for (const cell of row.findAll('td.c-end')) {
      expect(cell.find('.el-cascader').exists()).toBe(true)
      expect(cell.find('.el-select').exists()).toBe(false)
    }
  })

  it('选「接插件 + 孔」之后落成 `接插件id|孔号`', async () => {
    const row = mountRow()
    cascader(row, 0).vm.$emit('update:modelValue', ['c-0001', '2'])
    await row.vm.$nextTick()
    expect(row.props('wire').fromConnector).toBe('c-0001')
    expect(row.props('wire').fromPin).toBe('2')
    // 选了孔就不能再指并接点
    expect(row.props('wire').fromNode).toBe('')
    expect(row.emitted('dirty')).toBeTruthy()
  })

  it('选并接点之后落成节点 id，且清掉接插件那一侧', async () => {
    const wire = emptyWire()
    wire.fromConnector = 'c-0001'
    wire.fromPin = '1'
    const row = mountRow(wire)
    cascader(row, 0).vm.$emit('update:modelValue', ['node:', 'n-0003'])
    await row.vm.$nextTick()
    expect(row.props('wire').fromNode).toBe('n-0003')
    expect(row.props('wire').fromConnector).toBe('')
    expect(row.props('wire').fromPin).toBe('')
  })

  it('清空（null / []）落成空端点，不拼出半个值', async () => {
    const wire = emptyWire()
    wire.toConnector = 'c-0001'
    wire.toPin = '2'
    const row = mountRow(wire)
    cascader(row, 1).vm.$emit('update:modelValue', null)
    await row.vm.$nextTick()
    expect(row.props('wire').toConnector).toBe('')
    expect(row.props('wire').toPin).toBe('')

    cascader(row, 1).vm.$emit('update:modelValue', [])
    await row.vm.$nextTick()
    expect(row.props('wire').toPin).toBe('')
  })

  it('接在并接点上的行，线号格悬停说明 ◇ 是什么', () => {
    const row = mountRow(emptyWire(), true)
    expect(row.find('td.c-no').attributes('title')).toContain('并接点')
    expect(row.find('td.c-no').attributes('title')).toContain('◇')
    // 普通行的线号格不加多余提示
    expect(mountRow().find('td.c-no').attributes('title')).toBeUndefined()
  })

  it('有问题的线在问题列有角标，对应格子和悬停说明也能指出原因', () => {
    const row = mountRow(emptyWire(), false, [
      { field: 'no', level: 'bad', text: '线号 W0001 在本表出现 2 次' },
      { field: 'length', level: 'warn', text: '还没填长度（mm）' }
    ])
    expect(row.find('td.c-flag .flag.bad').text()).toContain('!2')
    expect(row.find('td.c-flag').attributes('title')).toContain('线号 W0001')
    expect(row.find('td.c-no').classes()).toContain('cell-bad')
    expect(row.findAll('td.c-num2')[1].classes()).toContain('cell-warn')
  })

  it('已选的值在格子里显示完整名字（悬停也看得到）', () => {
    const wire = emptyWire()
    wire.fromConnector = 'c-0001'
    wire.fromPin = '1'
    const row = mountRow(wire)
    // 起点那一格的 title 是端点全名，格子里是二级菜单当前选中的叶子
    expect(row.findAll('td.c-end')[0].attributes('title')).toContain('KL30')
  })
})

describe('导线颜色下拉：英文代号 + 中文色名', () => {
  it('颜色与条色下拉的选项都带英文代号（字母在前），值仍是中文色名', () => {
    const row = mountRow()
    const selects = row.findAllComponents({ name: 'ElSelectV2' })
    const colorOptions = selects[0].props('options') as { value: string; label: string }[]
    expect(colorOptions.find((item) => item.value === '黄')).toEqual({ value: '黄', label: 'Y 黄色' })
    expect(colorOptions.find((item) => item.value === '红')).toEqual({ value: '红', label: 'R 红色' })
    // 第二个下拉是条色，共用同一张表
    expect(selects[1].props('options')).toEqual(colorOptions)
  })
})