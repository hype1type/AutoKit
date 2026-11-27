/**
 * 「BOM 清单」块（`BomField.vue` + `ui/bom.ts`）。
 *
 * 守五件事：
 * 1. 合并后的表就四列（序号 / 零件号 / 名称 / 数量），实例名挂在数量悬停上 ——
 *    用户明确要求「不要路径」。多画一列不算 bug，但会挤掉名称；
 * 2. 数量是数字：值被手工改坏（字符串 / 负数）时不能画出 NaN；
 * 3. 标准件行的名称换成标准件库里的名字，其余用 CATIA 实例名（去 `.N`）；
 * 4. 读回来要写回整份块值（带读取时间 / 产品 / 零件 / 警告 / 已校对），查看态不给读取按钮；
 * 5. 「产品」按钮只看标准件解析结果（给品种编号），勾「已校对」只改那一个字段。
 */
import ElementPlus from 'element-plus'
import { flushPromises, mount } from '@vue/test-utils'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'

const mocks = vi.hoisted(() => ({
  bomRead: vi.fn(),
  partInfos: vi.fn(async (_models: string[]) => [] as Array<Record<string, unknown>>),
  toastError: vi.fn(),
  toastOk: vi.fn()
}))

vi.mock('../src/api/bom', () => ({ bomRead: mocks.bomRead }))
vi.mock('../src/api/parts', () => ({ partInfos: mocks.partInfos }))
vi.mock('../src/ui/feedback', () => ({ toastError: mocks.toastError, toastOk: mocks.toastOk }))

const { default: BomField } = await import('../src/components/pages/BomField.vue')
const { bomParts, bomTotals, bomValueFrom, displayName, instanceTitle, resolvedCode } =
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

    expect(wrapper!.text()).toContain('共 2 个品种 · 6 个零件')
    expect(wrapper!.text()).toContain('Q320-总成.CATProduct')
  })

  it('含子零件时扣掉装配：装配下面还有零件，不能算两遍', () => {
    mountIt({
      modelValue: {
        ...value,
        含子零件: true,
        零件: [
          { 零件号: 'Q100', 名称: '支架总成', 数量: 1, 实例名: ['支架总成.1'], 装配: true },
          { 零件号: 'Q32005', 名称: '六角法兰面螺栓', 数量: 6, 实例名: ['Q32005.1'] }
        ]
      }
    })
    expect(wrapper!.text()).toContain('共 2 个品种 · 6 个零件')
    expect(wrapper!.text()).toContain('另有 1 个子装配')
    expect(wrapper!.findAll('.asm')).toHaveLength(1)
  })

  it('只看顶层时不扣装配：子装配本身就是顶层装的件', () => {
    mountIt({
      modelValue: {
        ...value,
        含子零件: false,
        零件: [
          { 零件号: 'Q100', 名称: '支架总成', 数量: 2, 实例名: [], 装配: true },
          { 零件号: 'Q32005', 名称: '六角法兰面螺栓', 数量: 6, 实例名: [] }
        ]
      }
    })
    expect(wrapper!.text()).toContain('共 2 个品种 · 8 个零件')
    expect(wrapper!.text()).not.toContain('另有')
  })

  it('标准件行的名称换成标准件库里的名字（不是光秃秃的编号）', async () => {
    // 实测踩到的：标准件的实例名就是编号，直接显示等于名称列写了两遍零件号
    mocks.partInfos.mockResolvedValueOnce([
      { found: true, code: 'Q320', name: '六角法兰面螺栓 M8×20' }
    ])
    mountIt({
      modelValue: {
        产品: '总成.CATProduct',
        零件: [{ 零件号: 'Q32005', 名称: 'Q32005', 数量: 1, 实例名: ['Q32005.1'] }]
      }
    })
    await flushPromises()
    expect(mocks.partInfos).toHaveBeenCalledWith(['Q32005'])
    expect(wrapper!.find('.rows .row:nth-child(2) .name').text()).toBe('六角法兰面螺栓 M8×20')
  })

  it('自研件保留 CATIA 实例名，不被目录里的空值顶掉', async () => {
    mocks.partInfos.mockResolvedValueOnce([{ found: false, code: 'Q90001', name: '目录里不该用的名' }])
    mountIt({
      modelValue: {
        产品: '总成.CATProduct',
        零件: [{ 零件号: 'Q90001', 名称: '支架', 数量: 1, 实例名: ['支架.1'] }]
      }
    })
    await flushPromises()
    expect(wrapper!.find('.rows .row:nth-child(2) .name').text()).toBe('支架')
  })

  it('能解析成标准件的行才挂「产品」按钮，且指向品种', async () => {
    mocks.partInfos.mockResolvedValueOnce([
      { found: true, code: 'Q320', name: '六角螺栓' },
      { found: false, code: 'Q90001', name: '' }
    ])
    mountIt({
      modelValue: {
        产品: '总成.CATProduct',
        零件: [
          { 零件号: 'Q32005', 名称: '六角螺栓', 数量: 1, 实例名: [] },
          { 零件号: 'Q90001', 名称: '支架', 数量: 1, 实例名: [] }
        ]
      }
    })
    await flushPromises()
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
      rows: [{ partNumber: 'Q1', name: '螺栓', quantity: 1, instances: [], assembly: false }],
      warnings: []
    })
    mountIt({ modelValue: { ...value, 已校对: true } })
    await wrapper!.find('.head button').trigger('click')
    await flushPromises()
    expect(lastValue()['已校对']).toBe(false)
    // 默认含子零件（用户要的是「这个总成里到底有哪些零件」）
    expect(mocks.bomRead).toHaveBeenCalledWith(true)
    expect(lastValue()['含子零件']).toBe(true)
  })

  it('取消「含子零件」后读顶层，并把读法记进值里', async () => {
    mocks.bomRead.mockResolvedValueOnce({
      product: '总成.CATProduct',
      rows: [{ partNumber: 'Q100', name: '支架总成', quantity: 1, instances: [], assembly: true }],
      warnings: []
    })
    mountIt({ modelValue: null })
    const box = wrapper!.find('.head .expand input')
    await box.setValue(false)
    await wrapper!.find('.head button').trigger('click')
    await flushPromises()

    expect(mocks.bomRead).toHaveBeenCalledWith(false)
    const written = lastValue()
    expect(written['含子零件']).toBe(false)
    // 装配标记一路带进值里（界面据此标「装配」、合计时跳过）
    expect(written['零件'][0]['装配']).toBe(true)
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

  it('实例名很多时悬停只列前 12 个（展开子件后一行可能上百个）', () => {
    const many = Array.from({ length: 20 }, (_, i) => `Q1.${i + 1}`)
    const title = instanceTitle({ 零件号: 'Q1', 名称: '', 数量: 20, 实例名: many })
    expect(title).toContain('Q1.1')
    expect(title).toContain('等 20 个')
    expect(title).not.toContain('Q1.14')
  })

  it('没有警告就不写 警告 字段（值要能直接读）', () => {
    const written = bomValueFrom({ product: 'P', rows: [], warnings: [] })
    expect(written).not.toHaveProperty('警告')
  })

  it('名称来源判据：解析成标准件就用库名，否则用实例名', () => {
    const part = { 零件号: 'Q1', 名称: '实例名', 数量: 1, 实例名: [] }
    expect(displayName(part, { found: true, name: '库里的名' })).toBe('库里的名')
    // 解析不到目录：不能被目录名（或空值）顶掉实例名
    expect(displayName(part, { found: false, name: '别的名' })).toBe('实例名')
    expect(displayName(part, undefined)).toBe('实例名')
    // 解析到了但库里没名字：退回实例名
    expect(displayName(part, { found: true, name: '  ' })).toBe('实例名')
    expect(resolvedCode({ found: true, code: 'Q320' })).toBe('Q320')
    expect(resolvedCode({ found: false, code: 'Q90001' })).toBe('')
    expect(resolvedCode(undefined)).toBe('')
  })
})
