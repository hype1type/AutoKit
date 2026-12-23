/**
 * 「BOM 清单」块（`BomField.vue` + `ui/bom.ts`）。
 *
 * 守五件事：
 * 1. 合并后的表就四列（序号 / 零件号 / 名称 / 数量），实例名挂在数量悬停上 ——
 *    用户明确要求「不要路径」。多画一列不算 bug，但会挤掉名称；
 * 2. 数量是数字：值被手工改坏（字符串 / 负数）时不能画出 NaN；
 * 3. 标准件行的名称换成标准件库里的名字，其余用 CATIA 实例名（去 `.N`）；
 * 4. 读回来要写回整份块值（带读取时间 / 产品 / 零件 / 警告 / 已校对），查看态不给读取按钮；
 * 5. 「产品」按钮只看标准件解析结果（给品种编号），勾「已校对」只改那一个字段；
 * 6. 图纸 / 数模两列只在结构页有，按**零件号**记（一个件多处出现只勾一次），
 *    汇总页不给这两列。
 */
import ElementPlus from 'element-plus'
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { flushPromises, mount } from '@vue/test-utils'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'

// 只借类型（运行时会被擦掉），值仍走下面的动态 import
import type { BomValue } from '../src/ui/bom'

const mocks = vi.hoisted(() => ({
  bomRead: vi.fn(),
  bomOpenDir: vi.fn(async (_path: string) => undefined),
  partInfos: vi.fn(async (_models: string[]) => [] as Array<Record<string, unknown>>),
  toastError: vi.fn(),
  toastOk: vi.fn()
}))

vi.mock('../src/api/bom', () => ({ bomRead: mocks.bomRead, bomOpenDir: mocks.bomOpenDir }))
vi.mock('../src/api/parts', () => ({ partInfos: mocks.partInfos }))
vi.mock('../src/ui/feedback', () => ({ toastError: mocks.toastError, toastOk: mocks.toastOk }))

const { default: BomField } = await import('../src/components/pages/BomField.vue')
const { bomParts, bomTotals, bomValueFrom, displayName, instanceTitle, resolvedCode } =
  await import('../src/ui/bom')
const { allOpen, bomNodes, defaultOpen, visibleTree } = await import('../src/ui/bom')
const { bomMarkSets, carryMarks, markProgress, toggleMark, treeCodes } = await import('../src/ui/bom')
const { bomHasPaths, pathRows } = await import('../src/ui/bom')
const { bomLevelOf, withBomLevel } = await import('../src/ui/bom')
const { bomTagConfig, bomTagMap, bomTagValues, setTagValues } = await import('../src/ui/bom')
const { clearBomViewStates } = await import('../src/ui/bomViewState')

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
  clearBomViewStates()
  mocks.bomRead.mockReset()
  mocks.bomOpenDir.mockClear()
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

  it('警告多了先折成一行，点开才逐条列', async () => {
    mountIt({
      modelValue: { ...value, 警告: ['零件号 Q32005 出现了两种名称', '实例 Q32005.9 读不到零件号'] }
    })
    // 折起时不占地方：列表留在 DOM 里（打印要能把折起的重新显示出来），只是带着 folded
    expect(wrapper!.find('.warn-list').classes()).toContain('folded')
    const toggle = wrapper!.find('.warn-toggle')
    expect(toggle.text()).toContain('2 条提示')
    expect(toggle.attributes('title')).toContain('读不到零件号')

    await toggle.trigger('click')
    expect(wrapper!.find('.warn-list').classes()).not.toContain('folded')
    expect(wrapper!.findAll('.warn')).toHaveLength(2)
    expect(wrapper!.find('.warn-toggle').text()).toContain('收起提示')
  })

  it('只有一条警告就直接显示，不折', () => {
    mountIt({ modelValue: { ...value, 警告: ['实例 Q32005.9 读不到零件号'] } })
    expect(wrapper!.find('.warn-toggle').exists()).toBe(false)
    expect(wrapper!.find('.warn-list').classes()).not.toContain('folded')
    expect(wrapper!.findAll('.warn')).toHaveLength(1)
  })

  it('查看态也能折：默认折起，点开能看全', async () => {
    mountIt({ readonly: true, modelValue: { ...value, 警告: ['第一条', '第二条'] } })
    const toggle = wrapper!.find('.warn-toggle')
    expect(toggle.exists()).toBe(true)
    expect(toggle.text()).toContain('2 条提示')
    expect(wrapper!.find('.warn-list').classes()).toContain('folded')

    await toggle.trigger('click')
    expect(wrapper!.find('.warn-list').classes()).not.toContain('folded')
    expect(wrapper!.findAll('.warn')).toHaveLength(2)
  })

  /**
   * PDF 导出（`print`）时读取警告是排查信息，不是清单内容：一条都不渲染。
   * 否则长警告既会把纸面撑出空白，还会被当成清单正文读进 PDF。
   */
  it('打印稿忽略读取警告（一条也不渲染）', () => {
    mountIt({
      print: true,
      readonly: true,
      modelValue: { ...value, 警告: ['第一条', '第二条'] }
    })
    expect(wrapper!.find('.warn-toggle').exists()).toBe(false)
    expect(wrapper!.find('.warn-list').exists()).toBe(false)
    expect(wrapper!.findAll('.warn')).toHaveLength(0)

    const sheet = readFileSync(resolve('src/components/pages/PrintSheet.vue'), 'utf8')
    expect(sheet).toContain(':printing="true"')
  })

  it('查看态不给读取按钮，表还在', () => {
    mountIt({ readonly: true })
    expect(wrapper!.find('button').exists()).toBe(false)
    expect(wrapper!.findAll('.rows .row')).toHaveLength(3)
  })
})

describe('结构树', () => {
  /**
   * A 装 2 个 B，B 里 3 个螺栓 —— 也就是用户要的口径：
   * **本层**（一个 B 装 3 个）/ **累计**（整台 A 要 6 个），两个数都在。
   */
  const treeValue = {
    产品: '总成.CATProduct',
    含子零件: true,
    零件: [
      { 零件号: 'A', 名称: '支架总成', 数量: 1, 实例名: ['支架总成.1'], 装配: true },
      { 零件号: 'B', 名称: '分总成', 数量: 2, 实例名: ['分总成.1', '分总成.2'], 装配: true },
      { 零件号: 'Q1', 名称: '螺栓', 数量: 6, 实例名: [] }
    ],
    结构: [
      {
        零件号: 'A',
        名称: '支架总成',
        本层: 1,
        累计: 1,
        实例名: ['支架总成.1'],
        装配: true,
        子件: [
          {
            零件号: 'B',
            名称: '分总成',
            本层: 2,
            累计: 2,
            实例名: ['分总成.1', '分总成.2'],
            装配: true,
            子件: [{ 零件号: 'Q1', 名称: '螺栓', 本层: 3, 累计: 6, 实例名: [] }]
          }
        ]
      }
    ]
  }

  it('默认只展开根层：看到直接子件，再深要自己点开', async () => {
    mountIt({ modelValue: treeValue })
    await flushPromises()
    const rows = wrapper!.findAll('.tree .trow')
    // 表头 + A + B（B 的螺栓还没展开）
    expect(rows).toHaveLength(3)
    expect(rows[0].text()).toContain('本层')
    expect(rows[0].text()).toContain('累计')
    expect(rows[1].text()).toContain('支架总成')
    expect(rows[2].text()).toContain('分总成')
    expect(rows[2].text()).not.toContain('螺栓')
    // 步进控件显示当前层级与总层数
    expect(wrapper!.find('.expand-level .step-caption').text()).toBe('层级 2 / 共 3 层')
    expect(wrapper!.find('.expand-level .level-dots').findAll('button')).toHaveLength(3)
  })

  it('方案 C 步进：层级点 / + − 改变展开，并把展开级别写回块值（不丢别的字段）', async () => {
    mountIt({ modelValue: { ...treeValue, 已校对: true, 有图纸: ['A'] } })
    await flushPromises()
    const dots = () => wrapper!.findAll('.expand-level .level-dots button')

    await dots()[0].trigger('click') // 层级 1：只看 A
    expect(wrapper!.findAll('.tree .trow')).toHaveLength(2)
    expect(wrapper!.find('.expand-level .step-caption').text()).toBe('层级 1 / 共 3 层')
    let written = lastValue()
    expect(written['展开级别']).toBe(1)
    expect(written['已校对']).toBe(true)
    expect(written['有图纸']).toEqual(['A'])
    expect(written['结构']).toHaveLength(1)

    await dots()[2].trigger('click') // 层级 3：铺到 Q1
    expect(wrapper!.findAll('.tree .trow')).toHaveLength(4)
    expect(wrapper!.text()).toContain('Q1')
    expect(wrapper!.find('.expand-level .step-caption').text()).toBe('层级 3 / 共 3 层')
    expect(lastValue()['展开级别']).toBe(3)

    // + / − 逐级调节，首尾禁用
    const stepBtns = wrapper!.findAll('.expand-level .step-btn')
    expect(stepBtns[1].attributes('disabled')).toBeDefined() // 已在最高层
    await stepBtns[0].trigger('click')
    expect(lastValue()['展开级别']).toBe(2)
    expect(wrapper!.findAll('.tree .trow')).toHaveLength(3)
  })

  it('老数据没有展开级别按 2 算；带展开级别的值按保存的层级展开', async () => {
    expect(bomLevelOf({})).toBe(2)
    expect(bomLevelOf({ 展开级别: 99 })).toBe(99)
    expect(bomLevelOf({ 展开级别: -1 })).toBe(1)
    const next = withBomLevel({ 产品: 'P', 已校对: true }, 3)
    expect(next).toEqual({ 产品: 'P', 已校对: true, 展开级别: 3 })
    expect(next.已校对).toBe(true)

    mountIt({ modelValue: { ...treeValue, 展开级别: 3 } })
    await flushPromises()
    expect(wrapper!.findAll('.tree .trow')).toHaveLength(4)
    expect(wrapper!.find('.expand-level .step-caption').text()).toBe('层级 3 / 共 3 层')
  })

  it('PDF 导出沿用界面折叠状态：没展开的层不擅自展开，展开过的层照原样导', async () => {
    const stateKey = 'p::e1::bom01'
    mountIt({ modelValue: treeValue, readonly: true, stateKey })
    await flushPromises()
    // 屏幕默认只到 B（Q1 收着）
    expect(wrapper!.findAll('.tree .trow')).toHaveLength(3)
    wrapper!.unmount()
    wrapper = null

    mountIt({ print: true, readonly: true, modelValue: treeValue, stateKey })
    await flushPromises()
    expect(wrapper!.findAll('.tree .trow')).toHaveLength(3)
    expect(wrapper!.text()).not.toContain('Q1')
    wrapper!.unmount()
    wrapper = null

    // 界面上手动展开 B 后再导：纸面跟着展开到 Q1
    mountIt({ modelValue: treeValue, readonly: true, stateKey })
    await flushPromises()
    await wrapper!.findAll('.tree .trow')[2].find('.caret').trigger('click')
    expect(wrapper!.findAll('.tree .trow')).toHaveLength(4)
    wrapper!.unmount()
    wrapper = null

    mountIt({ print: true, readonly: true, modelValue: treeValue, stateKey })
    await flushPromises()
    const rows = wrapper!.findAll('.tree .trow')
    expect(rows).toHaveLength(4)
    expect(rows[3].text()).toContain('Q1')
    expect(rows[3].findAll('.qty').map((cell) => cell.text())).toEqual(['3', '6'])
  })

  it('PDF 导出沿用界面当前页签：选的是汇总页就导汇总，不是结构页', async () => {
    const stateKey = 'p::e2::bom01'
    mountIt({ modelValue: treeValue, readonly: true, stateKey })
    await flushPromises()
    await wrapper!.findAll('.seg button')[1].trigger('click')
    expect(wrapper!.find('.tree').exists()).toBe(false)
    expect(wrapper!.findAll('.rows .row')).toHaveLength(4)
    wrapper!.unmount()
    wrapper = null

    mountIt({ print: true, readonly: true, modelValue: treeValue, stateKey })
    await flushPromises()
    expect(wrapper!.find('.tree').exists()).toBe(false)
    expect(wrapper!.findAll('.rows .row')).toHaveLength(4)
  })

  it('本层和累计分两列：B 是 2/2，点开后的螺栓是 3/6', async () => {
    mountIt({ modelValue: treeValue })
    await flushPromises()
    const b = wrapper!.findAll('.tree .trow')[2]
    expect(b.findAll('.qty').map((cell) => cell.text())).toEqual(['2', '2'])

    // 点 B 的 caret 展开
    await b.find('.caret').trigger('click')
    const bolt = wrapper!.findAll('.tree .trow')[3]
    expect(bolt.text()).toContain('Q1')
    expect(bolt.findAll('.qty').map((cell) => cell.text())).toEqual(['3', '6'])
  })

  it('缩进按层数加深（层级要看得出来）', async () => {
    mountIt({ modelValue: treeValue })
    await flushPromises()
    const rows = wrapper!.findAll('.tree .trow')
    expect(rows[1].find('.pcode').attributes('style')).toContain('padding-left: 10px')
    await rows[2].find('.caret').trigger('click')
    const bolt = wrapper!.findAll('.tree .trow')[3]
    expect(bolt.find('.pcode').attributes('style')).toContain('padding-left: 42px')
  })

  it('点当前层级点可重置手动折叠：先手动展开，再点层级 2 回到默认两层', async () => {
    mountIt({ modelValue: treeValue })
    await flushPromises()
    await wrapper!.findAll('.tree .trow')[2].find('.caret').trigger('click')
    expect(wrapper!.findAll('.tree .trow')).toHaveLength(4)

    await wrapper!.findAll('.expand-level .level-dots button')[1].trigger('click')
    expect(wrapper!.findAll('.tree .trow')).toHaveLength(3)
  })

  it('切到汇总就回到平表（按零件号合并）', async () => {
    mountIt({ modelValue: treeValue })
    await flushPromises()
    expect(wrapper!.findAll('.rows')).toHaveLength(0)

    await wrapper!.findAll('.seg button')[1].trigger('click')
    expect(wrapper!.find('.tree').exists()).toBe(false)
    expect(wrapper!.findAll('.rows .row')).toHaveLength(4) // 表头 + 3 行
  })

  it('老清单没有结构：不给切换，提示重读一次', async () => {
    mountIt()
    await flushPromises()
    expect(wrapper!.find('.seg').exists()).toBe(false)
    expect(wrapper!.text()).toContain('重读一次')
    expect(wrapper!.findAll('.rows .row')).toHaveLength(3)
  })

  it('读回来的树写进块值（中文键，下次打开还看得到结构）', async () => {
    mocks.bomRead.mockResolvedValueOnce({
      product: '总成.CATProduct',
      tree: [
        {
          partNumber: 'A',
          name: '支架总成',
          quantity: 1,
          total: 1,
          assembly: true,
          instances: ['支架总成.1'],
          children: [
            { partNumber: 'Q1', name: '螺栓', quantity: 3, total: 3, assembly: false, instances: [], children: [] }
          ]
        }
      ],
      rows: [{ partNumber: 'Q1', name: '螺栓', quantity: 3, instances: [], assembly: false }],
      warnings: []
    })
    mountIt({ modelValue: null })
    await wrapper!.find('.head button').trigger('click')
    await flushPromises()

    const written = lastValue()
    expect(written['结构']).toHaveLength(1)
    expect(written['结构'][0]['本层']).toBe(1)
    expect(written['结构'][0]['累计']).toBe(1)
    expect(written['结构'][0]['子件'][0]['本层']).toBe(3)
    expect(written['结构'][0]['子件'][0]['累计']).toBe(3)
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
    const written = bomValueFrom({ product: 'P', rows: [], warnings: [], tree: [] })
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

  it('结构树会递归清洗：坏掉的子件不会在渲染里炸', () => {
    // 手工改坏的块值（TS 类型挡不住，这里显式绕过）
    const nodes = bomNodes({
      结构: [
        {
          零件号: ' A ',
          名称: '',
          本层: '2',
          累计: -1,
          实例名: ['x'],
          子件: [{ 零件号: 'Q1', 本层: undefined, 累计: undefined, 子件: '坏' }]
        }
      ] as never
    })
    expect(nodes[0].零件号).toBe('A')
    expect(nodes[0].本层).toBe(2)
    expect(nodes[0].累计).toBe(0)
    expect(nodes[0].实例名).toEqual(['x'])
    expect(nodes[0].子件).toHaveLength(1)
    expect(nodes[0].子件![0].本层).toBe(0)
    expect(nodes[0].子件![0].子件).toEqual([])
  })

  it('树按折叠状态摊平：收起的分支真的不在列表里', () => {
    const nodes = bomNodes({
      结构: [
        { 零件号: 'A', 本层: 1, 累计: 1, 子件: [{ 零件号: 'B', 本层: 1, 累计: 1 }] },
        { 零件号: 'C', 本层: 1, 累计: 1 }
      ] as never
    })
    // 默认：根层的 A 展开（有子件），C 是叶子
    expect(defaultOpen(nodes)).toEqual({ '0': true })
    expect(visibleTree(nodes, {}).map((row) => row.node.零件号)).toEqual(['A', 'C'])
    expect(visibleTree(nodes, { '0': true }).map((row) => row.node.零件号)).toEqual(['A', 'B', 'C'])
    expect(allOpen(nodes)).toEqual({ '0': true })
    // 路径是位置链，节点没有稳定 id
    expect(visibleTree(nodes, { '0': true })[1].path).toBe('0/0')
    expect(visibleTree(nodes, { '0': true })[1].depth).toBe(1)
  })
})

describe('图纸 / 数模核对（只在结构页）', () => {
  /** 同一个零件号 Q1 出现在两个子装配下面：勾一次就两边都算已上传。 */
  const twice = {
    产品: '总成.CATProduct',
    含子零件: true,
    零件: [
      { 零件号: 'A', 名称: '支架总成', 数量: 1, 实例名: [], 装配: true },
      { 零件号: 'B', 名称: '门总成', 数量: 1, 实例名: [], 装配: true },
      { 零件号: 'Q1', 名称: '螺栓', 数量: 5, 实例名: [] }
    ],
    结构: [
      {
        零件号: 'A',
        名称: '支架总成',
        本层: 1,
        累计: 1,
        实例名: [],
        装配: true,
        子件: [{ 零件号: 'Q1', 名称: '螺栓', 本层: 2, 累计: 2, 实例名: [] }]
      },
      {
        零件号: 'B',
        名称: '门总成',
        本层: 1,
        累计: 1,
        实例名: [],
        装配: true,
        子件: [{ 零件号: 'Q1', 名称: '螺栓', 本层: 3, 累计: 3, 实例名: [] }]
      }
    ]
  }

  it('结构页多出图纸 / 数模两列，汇总页没有', async () => {
    mountIt({ modelValue: treeValueForMarks() })
    await flushPromises()
    const head = wrapper!.findAll('.tree .trow')[0]
    expect(head.text()).toContain('图纸')
    expect(head.text()).toContain('数模')
    // 每行两个勾选框（表头那行是文字，不算勾选框）
    expect(wrapper!.findAll('.tree .trow')[1].findAll('.el-checkbox')).toHaveLength(2)

    await wrapper!.findAll('.seg button')[1].trigger('click') // 切汇总
    expect(wrapper!.find('.tree').exists()).toBe(false)
    expect(wrapper!.find('.rows').text()).not.toContain('图纸')
    expect(wrapper!.find('.rows').text()).not.toContain('数模')
  })

  it('勾一下只改「有图纸」，别的字段原样带回去', async () => {
    mountIt({ modelValue: treeValueForMarks() })
    await flushPromises()
    const box = wrapper!.findAll('.tree .trow')[1].findAll('.el-checkbox')[0]
    await box.find('input').setValue(true)

    const next = lastValue()
    expect(next.有图纸).toEqual(['A'])
    expect(next.有数模).toBeUndefined()
    expect(next.产品).toBe('总成.CATProduct')
    expect(next.结构).toHaveLength(1)
    expect(next.已校对).toBeUndefined()
  })

  it('同一个零件号挂在两处：勾一次两边都算已上传（按号记，不按行记）', async () => {
    mountIt({ modelValue: { ...twice, 有图纸: ['Q1'] } })
    await flushPromises()
    await wrapper!.findAll('.view-bar .level-dots button').slice(-1)[0].trigger('click') // 全展开
    const rows = wrapper!.findAll('.tree .trow')
    const bolts = rows.filter((row) => row.text().includes('Q1'))
    expect(bolts).toHaveLength(2)
    for (const row of bolts) {
      expect(row.findAll('.el-checkbox')[0].classes()).toContain('is-checked')
    }
  })

  it('没有零件号的行没地方挂标记：给横杠，不给勾选框', async () => {
    mountIt({
      modelValue: {
        产品: 'X',
        含子零件: true,
        零件: [],
        结构: [{ 零件号: '', 名称: '无编号件', 本层: 1, 累计: 1, 实例名: [] }]
      }
    })
    await flushPromises()
    const row = wrapper!.findAll('.tree .trow')[1]
    expect(row.findAll('.el-checkbox')).toHaveLength(0)
    expect(row.findAll('.mark .dash')).toHaveLength(2)
  })

  it('进度条说清还有几个没核', async () => {
    mountIt({ modelValue: { ...treeValueForMarks(), 有图纸: ['A'] } })
    await flushPromises()
    const text = wrapper!.find('.marks-progress').text()
    expect(text).toContain('图纸 1/2')
    expect(text).toContain('数模 0/2')
  })

  it('重新读取按零件号把勾选带过来，已经不在这份清单里的丢掉', () => {
    const prev = { ...treeValueForMarks(), 有图纸: ['A', '旧件'], 有数模: ['旧件'] }
    const next = carryMarks(treeValueForMarks(), prev)
    expect(next.有图纸).toEqual(['A'])
    // 全部消失的字段不写进文件（免得攒一串看不见的编号）
    expect(next.有数模).toBeUndefined()
  })

  it('勾 / 取消是纯函数：不就地改老值，重复勾不会出现两份', () => {
    const before = treeValueForMarks()
    const once = toggleMark(before, '数模', 'A', true)
    const twice = toggleMark(once, '数模', 'A', true)
    expect(before.有数模).toBeUndefined()
    expect(twice.有数模).toEqual(['A'])

    const off = toggleMark(twice, '数模', 'A', false)
    expect(off.有数模).toEqual([])
    expect(bomMarkSets(off).数模.size).toBe(0)
  })

  it('进度与去重按树算：装配也算一个号，重复出现的只算一次', () => {
    const nodes = bomNodes({ 结构: twice.结构 } as never)
    // 深度优先 = 界面上的行顺序（A 的子件排在 B 前面）
    expect(treeCodes(nodes)).toEqual(['A', 'Q1', 'B'])
    expect(markProgress(nodes, new Set(['Q1']))).toEqual({ done: 1, total: 3 })
  })
})

describe('模板下拉多选列（只在结构页）', () => {
  it('老模板没配候选值：不显示这一列，表头和几何保持原样', async () => {
    mountIt({ modelValue: treeValueForMarks(), options: [] })
    await flushPromises()
    expect(wrapper!.find('.tag-col').exists()).toBe(false)
    expect(wrapper!.find('.tree').classes()).not.toContain('has-tag')
    expect(wrapper!.find('.tree .trow').text()).not.toContain('类别')
  })

  it('配了列标题与候选值：结构页显示多选下拉，汇总/路径页不显示', async () => {
    mountIt({ modelValue: treeValueForMarks(), options: ['类别', '自制', '外购'] })
    await flushPromises()
    expect(wrapper!.find('.tree .trow.head .tag-col').text()).toContain('类别')
    const first = wrapper!.findAll('.tree .trow')[1]
    const select = first.findComponent({ name: 'BomTagSelect' })
    expect(select.exists()).toBe(true)
    expect(select.props('options')).toEqual(['自制', '外购'])
    expect(select.props('modelValue')).toEqual([])

    await wrapper!.findAll('.seg button')[1].trigger('click') // 汇总
    expect(wrapper!.find('.tree').exists()).toBe(false)
    expect(wrapper!.find('.rows').text()).not.toContain('类别')

    await wrapper!.findAll('.seg button')[2].trigger('click') // 路径
    expect(wrapper!.find('.tree').exists()).toBe(false)
    expect(wrapper!.text()).not.toContain('类别')
  })

  it('多选写回按零件号记，只收候选值；清空后把字段收掉', async () => {
    mountIt({ modelValue: treeValueForMarks(), options: ['类别', '自制', '外购', '借用'] })
    await flushPromises()
    const select = wrapper!.findAll('.tree .trow')[1].findComponent({ name: 'BomTagSelect' })
    select.vm.$emit('update:modelValue', ['外购', '自制', '乱填的'])
    await flushPromises()
    let next = lastValue()
    expect(next.标签).toEqual({ A: ['自制', '外购'] })
    expect(next.产品).toBe('总成.CATProduct')
    expect(next.结构).toHaveLength(1)

    select.vm.$emit('update:modelValue', [])
    await flushPromises()
    next = lastValue()
    expect(next.标签).toBeUndefined()
    expect(next.产品).toBe('总成.CATProduct')
  })

  it('没有零件号的行没地方挂标签：给横杠，不画下拉', async () => {
    mountIt({
      options: ['类别', '自制', '外购'],
      modelValue: {
        产品: 'X',
        含子零件: true,
        零件: [],
        结构: [{ 零件号: '', 名称: '无编号件', 本层: 1, 累计: 1, 实例名: [] }]
      }
    })
    await flushPromises()
    const row = wrapper!.findAll('.tree .trow')[1]
    expect(row.findComponent({ name: 'BomTagSelect' }).exists()).toBe(false)
    expect(row.find('.tag-col .dash').exists()).toBe(true)
  })

  it('重新读取按零件号保留标签，已经不在新清单里的丢掉', () => {
    const prev = { ...treeValueForMarks(), 标签: { A: ['自制'], 旧件: ['外购'] } }
    const next = carryMarks(treeValueForMarks(), prev)
    expect(next.标签).toEqual({ A: ['自制'] })
  })

  it('配置与写回是纯函数：默认标题、去重、按候选顺序存、非法值不落盘', () => {
    expect(bomTagConfig([])).toBeNull()
    expect(bomTagConfig(['只有标题'])).toBeNull()
    expect(bomTagConfig(['', '自制', '外购', '自制'])).toEqual({
      title: '分类',
      options: ['自制', '外购']
    })
    expect(bomTagConfig(['类别', '自制'])).toEqual({ title: '类别', options: ['自制'] })

    const before: BomValue = { 产品: 'P', 标签: { A: ['自制'] } }
    const after = setTagValues(before, 'B', ['外购', '自制', '乱填'], ['自制', '外购'])
    expect(before.标签).toEqual({ A: ['自制'] })
    expect(after.标签).toEqual({ A: ['自制'], B: ['自制', '外购'] })
    expect(bomTagValues(after, 'B')).toEqual(['自制', '外购'])
    expect(bomTagValues(after, '不存在')).toEqual([])
    expect(bomTagMap(after)).toEqual({ A: ['自制'], B: ['自制', '外购'] })

    const cleared = setTagValues({ 标签: { A: ['自制'] } }, 'A', [], ['自制', '外购'])
    expect(cleared.标签).toBeUndefined()
  })
})

/** 一张带路径的结构值（路径页用）：A → B → Q1/Q2，Q1 指到两个不同文件。 */
function pathValue(): BomValue {
  return {
    产品: '总成.CATProduct',
    含子零件: true,
    零件: [
      { 零件号: 'A', 名称: '支架总成', 数量: 1, 实例名: [], 装配: true },
      { 零件号: 'B', 名称: '分总成', 数量: 2, 实例名: [], 装配: true },
      { 零件号: 'Q1', 名称: '螺栓', 数量: 6, 实例名: [] }
    ],
    结构: [
      {
        零件号: 'A',
        名称: '支架总成',
        本层: 1,
        累计: 1,
        实例名: [],
        路径: ['D:\\PJ\\A.CATProduct'],
        装配: true,
        子件: [
          {
            零件号: 'B',
            名称: '分总成',
            本层: 2,
            累计: 2,
            实例名: ['分总成.1', '分总成.2'],
            路径: ['D:\\PJ\\B.CATProduct'],
            装配: true,
            子件: [
              {
                零件号: 'Q1',
                名称: '螺栓',
                本层: 3,
                累计: 6,
                实例名: [],
                路径: ['D:\\PJ\\A\\Q1.CATPart', 'D:\\PJ\\B\\Q1.CATPart']
              },
              { 零件号: 'Q2', 名称: '没读到路径的件', 本层: 1, 累计: 2, 实例名: [] }
            ]
          }
        ]
      }
    ]
  }
}

describe('路径页', () => {
  it('结构 / 汇总之外多一个「路径」按钮', async () => {
    mountIt({ modelValue: pathValue() })
    await flushPromises()
    expect(wrapper!.findAll('.seg button').map((tab) => tab.text())).toEqual(['结构', '汇总', '路径'])
  })

  it('整棵树摊平：行序照结构页（装配在前、零件紧随其后），折叠不影响', async () => {
    mountIt({ modelValue: pathValue() })
    await flushPromises()
    // 结构页默认只到 B（Q1/Q2 收着），路径页要一次全铺出来
    expect(wrapper!.findAll('.tree .trow')).toHaveLength(3)
    await wrapper!.findAll('.seg button')[2].trigger('click')

    const rows = wrapper!.findAll('.paths .prow')
    expect(rows).toHaveLength(5) // 表头 + A + B + Q1 + Q2
    expect(rows[0].text()).toContain('序号')
    expect(rows[0].text()).toContain('零件号')
    expect(rows[0].text()).toContain('名称')
    expect(rows[0].text()).toContain('路径')
    expect(rows[1].text()).toContain('支架总成')
    expect(rows[2].text()).toContain('分总成')
    expect(rows[3].text()).toContain('Q1')
    expect(rows[4].text()).toContain('Q2')
    // 序号按摊平顺序连号
    expect(rows.map((row) => row.find('.no').text())).toEqual(['序号', '1', '2', '3', '4'])
  })

  it('路径列给完整文件路径，而且**没有**图纸 / 数模两列（用户明说的）', async () => {
    mountIt({ modelValue: pathValue() })
    await flushPromises()
    await wrapper!.findAll('.seg button')[2].trigger('click')

    const table = wrapper!.find('.paths')
    const text = table.text()
    expect(text).not.toContain('图纸')
    expect(text).not.toContain('数模')
    expect(table.findAll('.el-checkbox')).toHaveLength(0)

    const rows = wrapper!.findAll('.paths .prow')
    expect(rows[1].find('.path').text()).toBe('D:\\PJ\\A.CATProduct')
    // 悬停仍给出整行所有路径（同号多文件时用来核对）
    expect(rows[1].find('.path-cell').attributes('title')).toBe('D:\\PJ\\A.CATProduct')
  })

  it('结构 / 汇总 / 路径三页统一宽纸面，路径完整折行显示而不是省略号截断', () => {
    const sheetCss = readFileSync(resolve('src/styles/data-sheet-d.css'), 'utf8')
    expect(sheetCss).toMatch(/\.dw-paper\.entry-paper\.sheet\[data-scheme="D"\]\.sheet:has\(\.bom\)\s*\{[^}]*max-width:\s*1120px/)
    // 路径页要跟着结构 / 汇总一起套 D 方案的实线表：28px 行高、透明底、无圆角外框
    expect(sheetCss).toMatch(/\.bom \.paths \.prow\s*\{[^}]*min-height:\s*28px/)
    expect(sheetCss).toMatch(/\.bom \.paths \.prow:first-child\s*\{[^}]*border-top:\s*1\.4px solid/)
    const sheet = readFileSync(resolve('src/components/pages/BomField.vue'), 'utf8')
    expect(sheet).not.toContain('wide: view')
    const source = readFileSync(resolve('src/components/pages/BomPathTable.vue'), 'utf8')
    expect(source).toMatch(/\.path-cell \.path\s*\{[^}]*overflow-wrap:\s*anywhere/)
    expect(source).not.toMatch(/\.path-cell \.path\s*\{[^}]*text-overflow:\s*ellipsis/)
  })

  it('点「打开」把这条路径交给后端（去开所在文件夹）', async () => {
    mountIt({ modelValue: pathValue() })
    await flushPromises()
    await wrapper!.findAll('.seg button')[2].trigger('click')

    await wrapper!.findAll('.paths .prow')[3].find('.act button').trigger('click')
    await flushPromises()
    expect(mocks.bomOpenDir).toHaveBeenCalledWith('D:\\PJ\\A\\Q1.CATPart')
  })

  it('同一零件号指到两个文件：显示第一条，角标 +1，悬停看全部', async () => {
    mountIt({ modelValue: pathValue() })
    await flushPromises()
    await wrapper!.findAll('.seg button')[2].trigger('click')

    const row = wrapper!.findAll('.paths .prow')[3]
    expect(row.find('.path').text()).toBe('D:\\PJ\\A\\Q1.CATPart')
    expect(row.find('.more').text()).toBe('+1')
    expect(row.find('.more').attributes('title')).toContain('D:\\PJ\\B\\Q1.CATPart')
  })

  it('没读到路径的行给横杠，不挂按钮（点了也没地方去）', async () => {
    mountIt({ modelValue: pathValue() })
    await flushPromises()
    await wrapper!.findAll('.seg button')[2].trigger('click')

    const row = wrapper!.findAll('.paths .prow')[4]
    expect(row.find('.path-cell .dash').exists()).toBe(true)
    expect(row.find('.act button').exists()).toBe(false)
  })

  it('老清单没读到过路径：路径页照常打开，但提示重读一次', async () => {
    const old = pathValue()
    // 老清单是**整棵树**都没有路径（后端那时还没读），不只是顶层
    const strip = (list: NonNullable<BomValue['结构']>) => {
      for (const node of list) {
        delete node.路径
        strip(node.子件 ?? [])
      }
    }
    strip(old.结构 ?? [])
    mountIt({ modelValue: old })
    await flushPromises()
    await wrapper!.findAll('.seg button')[2].trigger('click')
    expect(wrapper!.find('.view-bar').text()).toContain('没有路径')
    expect(wrapper!.findAll('.paths .prow')).toHaveLength(5)
  })

  it('纯逻辑：摊平按深度优先、路径清洗去空白与重复（忽略大小写），有没有路径能判', () => {
    const nodes = bomNodes({
      结构: [
        {
          零件号: 'A',
          本层: 1,
          累计: 1,
          路径: ['D:\\PJ\\A.CATProduct'],
          子件: [
            {
              零件号: 'Q1',
              本层: 1,
              累计: 1,
              路径: [' D:\\PJ\\Q1.CATPart ', 'd:\\pj\\q1.catpart', ''],
              子件: [{ 零件号: 'Q9', 本层: 1, 累计: 1 }]
            }
          ]
        },
        { 零件号: 'C', 本层: 1, 累计: 1 }
      ] as never
    })
    expect(pathRows(nodes).map((row) => row.node.零件号)).toEqual(['A', 'Q1', 'Q9', 'C'])
    expect(pathRows(nodes).map((row) => row.depth)).toEqual([0, 1, 2, 0])
    // 空白 + 空串 + 同一条（大小写不同）只留一条
    expect(pathRows(nodes)[1].node.路径).toEqual(['D:\\PJ\\Q1.CATPart'])
    expect(bomHasPaths(nodes)).toBe(true)
    expect(bomHasPaths(bomNodes({ 结构: [{ 零件号: 'A', 本层: 1, 累计: 1 }] } as never))).toBe(false)
  })
})

/** 一张最小的结构值（A 装 1 个 B，B 里 3 个螺栓）。 */
function treeValueForMarks(): BomValue {
  return {
    产品: '总成.CATProduct',
    含子零件: true,
    零件: [
      { 零件号: 'A', 名称: '支架总成', 数量: 1, 实例名: [], 装配: true },
      { 零件号: 'B', 名称: '分总成', 数量: 1, 实例名: [], 装配: true }
    ],
    结构: [
      {
        零件号: 'A',
        名称: '支架总成',
        本层: 1,
        累计: 1,
        实例名: [],
        装配: true,
        子件: [
          { 零件号: 'B', 名称: '分总成', 本层: 1, 累计: 1, 实例名: [], 装配: true }
        ]
      }
    ]
  }
}
