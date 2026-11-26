/**
 * 「BOM 清单」块（`BomField.vue` + `ui/bom.ts`）。
 *
 * 守五件事：
 * 1. 合并后的表就四列（序号 / 零件号 / 名称 / 数量），实例名挂在数量悬停上 ——
 *    用户明确要求「不要路径」。多画一列不算 bug，但会挤掉名称；
 * 2. 数量是数字：值被手工改坏（字符串 / 负数）时不能画出 NaN；
 * 3. 名称以标准件目录为准（CATIA 那边常被回填成编号），目录里没有才用 CATIA 的；
 * 4. 读回来要写回整份块值（带读取时间 / 产品 / 零件 / 警告 / 已校对），查看态不给读取按钮；
 * 5. 「产品」按钮只给 YQ 开头的目录件，勾「已校对」只改那一个字段。
 */
import ElementPlus from 'element-plus'
import { flushPromises, mount } from '@vue/test-utils'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'

const mocks = vi.hoisted(() => ({
  bomRead: vi.fn(),
  partInfos: vi.fn(async (_models: string[]) => [] as Array<{ name: string }>),
  toastError: vi.fn(),
  toastOk: vi.fn()
}))

vi.mock('../src/api/bom', () => ({ bomRead: mocks.bomRead }))
vi.mock('../src/api/parts', () => ({ partInfos: mocks.partInfos }))
vi.mock('../src/ui/feedback', () => ({ toastError: mocks.toastError, toastOk: mocks.toastOk }))

const { default: BomField } = await import('../src/components/pages/BomField.vue')
const { bomParts, bomTotals, bomValueFrom, displayName, instanceTitle, needsProductImage } =
  await import('../src/ui/bom')

const value = {
  读取时间: '2026-11-26 19:00:00',
  产品: 'Q320-总成.CATProduct',
  零件: [
    { 零件号: 'Q32005', 名称: '六角法兰面螺栓', 数量: 2, 实例名: ['Q32005.1', 'Q32005.2'] },
    { 零件号: 'Q32010', 名称: '平垫圈', 数量: 4, 实例名: ['Q32010.1'] }
  ]
}

let wrapper: ReturnType<typeof mount> | null = null

function mountIt(props: Record<string, unknown> = {}) {
  wrapper = mount(BomField as never, {
    props: { modelValue: value, readonly: false, ...props } as never,
    global: { plugins: [ElementPlus] }
  })
  return wrapper
}

/** 回传的那份值（最后一个 emit）。 */
function lastValue(): Record<string, any> {
  const events = wrapper!.emitted('update:modelValue') as unknown[][]
  return events[events.length - 1][0] as Record<string, any>
}

beforeEach(() => {
  mocks.bomRead.mockReset()
  mocks.partInfos.mockClear()
  mocks.toastError.mockClear()
  mocks.toastOk.mockClear()
})

afterEach(() => {
  wrapper?.unmount()
  wrapper = null
})

describe('BomField', () => {
  it('没有清单时写一句提示，不摆空表', () => {
    mountIt({ modelValue: null })
    expect(wrapper!.text()).toContain('还没有清单')
    expect(wrapper!.findAll('.rows')).toHaveLength(0)
  })

  it('画出四列和合计，实例名挂在数量上', () => {
    mountIt()
    const rows = wrapper!.findAll('.rows .row')
    // 表头 + 两行数据
    expect(rows).toHaveLength(3)
    const head = rows[0].text()
    expect(head).toContain('序号')
    expect(head).toContain('零件号')
    expect(head).toContain('名称')
    expect(head).toContain('数量')

    expect(rows[1].text()).toContain('Q32005')
    expect(rows[1].text()).toContain('六角法兰面螺栓')
    expect(rows[1].find('.qty').text()).toBe('2')
    expect(rows[1].find('.qty').attributes('title')).toBe('Q32005.1、Q32005.2')

    expect(wrapper!.text()).toContain('共 2 个品种 · 6 件')
    expect(wrapper!.text()).toContain('Q320-总成.CATProduct')
  })

  it('CATIA 没给名称就去目录里找', async () => {
    mocks.partInfos.mockResolvedValueOnce([{ name: '六角螺栓（目录）' }])
    mountIt({
      modelValue: {
        产品: '总成.CATProduct',
        零件: [{ 零件号: 'Q32005', 名称: '', 数量: 1, 实例名: ['Q32005.1'] }]
      }
    })
    await flushPromises()
    expect(mocks.partInfos).toHaveBeenCalledWith(['Q32005'])
    expect(wrapper!.find('.rows .row:nth-child(2) .name').text()).toBe('六角螺栓（目录）')
  })

  it('目录里的名称优先于 CATIA 回填的编号', async () => {
    // 实测踩到的：CATIA 名称字段被回填成零件号，表里两列一模一样
    mocks.partInfos.mockResolvedValueOnce([{ name: '六角法兰面螺栓' }])
    mountIt({
      modelValue: {
        产品: '总成.CATProduct',
        零件: [{ 零件号: 'Q32005', 名称: 'Q32005', 数量: 1, 实例名: ['Q32005.1'] }]
      }
    })
    await flushPromises()
    expect(wrapper!.find('.rows .row:nth-child(2) .name').text()).toBe('六角法兰面螺栓')
  })

  it('只有 YQ 开头的行才挂「产品」按钮', () => {
    mountIt({
      modelValue: {
        产品: '总成.CATProduct',
        零件: [
          { 零件号: 'YQ10086', 名称: '通用件', 数量: 1, 实例名: [] },
          { 零件号: 'Q32005', 名称: '自研件', 数量: 1, 实例名: [] }
        ]
      }
    })
    const rows = wrapper!.findAll('.rows .row')
    expect(rows[1].find('.name-cell .product').exists()).toBe(true)
    expect(rows[2].find('.name-cell .product').exists()).toBe(false)
  })

  it('勾「已校对」整份值回写，别的字段不动', async () => {
    mountIt()
    const box = wrapper!.find('.head .done input')
    await box.setValue(true)
    await flushPromises()
    const written = lastValue()
    expect(written['已校对']).toBe(true)
    expect(written['产品']).toBe('Q320-总成.CATProduct')
    expect(written['零件']).toHaveLength(2)
  })

  it('重新读取会清掉上次的「已校对」', async () => {
    mocks.bomRead.mockResolvedValueOnce({
      product: '总成.CATProduct',
      rows: [{ partNumber: 'Q1', name: '螺栓', quantity: 1, instances: [] }],
      warnings: []
    })
    mountIt({ modelValue: { ...value, 已校对: true } })
    await wrapper!.find('.head button').trigger('click')
    await flushPromises()
    expect(lastValue()['已校对']).toBe(false)
  })

  it('读取写回整份块值，警告一起带上', async () => {
    mocks.bomRead.mockResolvedValueOnce({
      product: 'Q320-总成.CATProduct',
      rows: [
        { partNumber: 'Q32005', name: '六角螺栓', quantity: 3, instances: ['a', 'b', 'c'] }
      ],
      warnings: ['零件号 Q32005 出现了两种名称']
    })
    mountIt({ modelValue: null })
    await wrapper!.find('button').trigger('click')
    await flushPromises()

    const written = lastValue()
    expect(written['产品']).toBe('Q320-总成.CATProduct')
    expect(written['零件']).toHaveLength(1)
    expect(written['零件'][0]['数量']).toBe(3)
    expect(written['警告']).toEqual(['零件号 Q32005 出现了两种名称'])
    expect(String(written['读取时间'])).toMatch(/\d{4}\/\d{1,2}\/\d{1,2}/)
  })

  it('查看态不给读取按钮，表还在', () => {
    mountIt({ readonly: true })
    expect(wrapper!.find('button').exists()).toBe(false)
    expect(wrapper!.findAll('.rows .row')).toHaveLength(3)
  })
})

describe('bom 纯逻辑', () => {
  it('数量坏掉时按 0 算，不铺 NaN', () => {
    const parts = bomParts({
      零件: [
        { 零件号: 'A', 名称: '', 数量: '3' as never, 实例名: [] },
        { 零件号: 'B', 名称: '', 数量: -5, 实例名: [] },
        { 零件号: 'C', 名称: '', 数量: 'x' as never, 实例名: [] }
      ]
    })
    expect(parts.map((part) => part.数量)).toEqual([3, 0, 0])
    expect(bomTotals(parts)).toEqual({ kinds: 3, pieces: 3 })
  })

  it('没有实例名时悬停退回数量本身', () => {
    expect(instanceTitle({ 零件号: 'A', 名称: '', 数量: 2, 实例名: [] })).toBe('数量 2')
  })

  it('没有警告就不写 警告 字段（值要能直接读）', () => {
    const written = bomValueFrom({ product: 'P', rows: [], warnings: [] })
    expect(written).not.toHaveProperty('警告')
  })

  it('名称来源：目录优先，「产品」按钮只认 YQ 开头', () => {
    const part = { 零件号: 'Q1', 名称: 'CATIA 的名', 数量: 1, 实例名: [] }
    expect(displayName(part, '目录的名')).toBe('目录的名')
    expect(displayName(part, undefined)).toBe('CATIA 的名')
    expect(displayName(part, '  ')).toBe('CATIA 的名')
    expect(needsProductImage('YQ10086')).toBe(true)
    expect(needsProductImage(' yq10086 ')).toBe(true)
    expect(needsProductImage('Q32005')).toBe(false)
    expect(needsProductImage('')).toBe(false)
  })
})
