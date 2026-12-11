/**
 * 接插件解析页的接线冒烟。
 *
 * 分段、查表、置信度全在 core（Rust 那 17 条单测钉着），这里只钉几件
 * 编译期看不出来的事：首屏会自己去解析、一行一条且分段默认收起、
 * 点开能看到字段名与含义、换规则会**按新规则重算**（不是只改个高亮）。
 */
import ElementPlus from 'element-plus'
import { flushPromises, mount } from '@vue/test-utils'
import { afterEach, describe, expect, it, vi } from 'vitest'

import type { ParsedConnector } from '../src/api/connector'

const ok: ParsedConnector = {
  input: 'DJ621—E6.3B/BS2—H',
  normalized: 'DJ621-E6.3B/BS2-H',
  rule: 'dj',
  kind: 'term',
  title: '片形插座 · E 型 · 6.3 · 黄铜',
  segments: [
    { text: 'DJ', field: '产品代号', meaning: '插接件', ok: true },
    { text: '6', field: '分类号', meaning: '片形', ok: true },
    { text: '6.3', field: '规格代号', meaning: '', ok: true }
  ],
  specKey: 'DJ-62-E6.3-B',
  confidence: 90,
  notes: []
}

const housing: ParsedConnector = {
  input: 'DJ7021-1.5-11',
  normalized: 'DJ7021-1.5-11',
  rule: 'dj',
  kind: 'housing',
  title: '扁平护套 · 2 孔 · 1.5 mm · 插头护套（公端）',
  segments: [
    { text: 'DJ', field: '产品代号', meaning: '插接件（护套 / 端子）', ok: true },
    { text: '7', field: '分类号', meaning: '扁平护套', ok: true },
    { text: '02', field: '孔数', meaning: '2 孔', ok: true },
    { text: '1.5', field: '规格', meaning: '060 系列', ok: true }
  ],
  specKey: 'DJH-702-1-1.5-11',
  confidence: 90,
  notes: []
}

const bad: ParsedConnector = {
  input: 'DJ7021-1.5-11',
  normalized: 'DJ9999-XX',
  rule: 'dj',
  kind: 'unknown',
  title: '',
  segments: [
    { text: 'DJ', field: '产品代号', meaning: '插接件', ok: true },
    { text: '9', field: '分类号', meaning: '', ok: false }
  ],
  specKey: '',
  confidence: 20,
  notes: ['分类号 9 不在表里（2 圆柱形 / 4 电线接头 / 6 片形 / 8 接线板）']
}

/** `parseConnectors` 换成假数据：不 mock 的话组件会真去调 Tauri IPC。 */
const parse = vi.hoisted(() => vi.fn(async (_text: string, _rule: string) => [] as ParsedConnector[]))
vi.mock('../src/api/connector', () => ({
  parseConnectors: (text: string, rule: string) => parse(text, rule)
}))

const { default: ConnectorView } = await import('../src/views/ConnectorView.vue')

afterEach(() => {
  parse.mockClear()
  document.body.innerHTML = ''
})

async function mountView(items: ParsedConnector[] = [ok, bad]) {
  parse.mockResolvedValue(items)
  const wrapper = mount(ConnectorView, { global: { plugins: [ElementPlus] } })
  await flushPromises()
  return wrapper
}

describe('ConnectorView', () => {
  it('挂上就解析一次，按「自动」规则 —— 空页面没有意义', async () => {
    await mountView()
    expect(parse).toHaveBeenCalledTimes(1)
    expect(parse.mock.calls[0][1]).toBe('auto')
    expect(String(parse.mock.calls[0][0])).toContain('DJ621')
  })

  it('一条一行：型号、类型、一句话结论都在行上，分段默认收起', async () => {
    const wrapper = await mountView()
    const rows = wrapper.findAll('.crow')
    expect(rows).toHaveLength(2)

    // 收起状态下没有碎片：分段不占常驻高度，这是这一版的核心
    expect(wrapper.findAll('.pill')).toHaveLength(0)

    expect(rows[0].text()).toContain('DJ621-E6.3B/BS2-H')
    expect(rows[0].text()).toContain('端子')
    expect(rows[0].text()).toContain('片形插座')
    // 段命中是能核对的数字，不再是 90% 这种解释不了的百分比
    expect(rows[0].find('.seg').text()).toBe('3/3')
    expect(rows[1].find('.seg').text()).toBe('1/2')
  })

  it('点一行才铺开分段，字段名与含义都要在', async () => {
    const wrapper = await mountView()
    await wrapper.findAll('.crow')[0].trigger('click')

    const pills = wrapper.findAll('.pill')
    expect(pills).toHaveLength(3)
    expect(pills[1].text()).toContain('分类号')
    expect(pills[1].text()).toContain('片形')
    // 去重键也在展开区里，不再每张卡底重复印一行
    expect(wrapper.text()).toContain('DJ-62-E6.3-B')

    await wrapper.findAll('.crow')[0].trigger('click')
    expect(wrapper.findAll('.pill')).toHaveLength(0)
  })

  it('认不出的行：整行降级，结论写「哪一段没对上」，展开后那段标红', async () => {
    const wrapper = await mountView()
    const rows = wrapper.findAll('.crow')
    expect(rows[0].classes()).not.toContain('bad')
    expect(rows[1].classes()).toContain('bad')
    expect(rows[1].find('.concl').text()).toBe('分类号 9 没对上')

    await rows[1].trigger('click')
    const red = wrapper.findAll('.pill.bad')
    expect(red).toHaveLength(1)
    expect(red[0].text()).toContain('9')
    expect(wrapper.text()).toContain('分类号 9 不在表里')
  })

  it('筛选按类型过滤，徽标计数始终按整批算', async () => {
    const wrapper = await mountView([ok, housing, bad])
    const badges = wrapper.findAll('.fbadge').map((node) => node.text())
    expect(badges).toEqual(['3', '1', '1', '1'])

    const radios = wrapper.find('.result-head').findAll('input[type="radio"]')
    await radios[1].setValue(true) // 待确认
    await flushPromises()

    const rows = wrapper.findAll('.crow')
    expect(rows).toHaveLength(1)
    expect(rows[0].text()).toContain('DJ9999-XX')
    // 筛选没改坏计数
    expect(wrapper.findAll('.fbadge').map((node) => node.text())).toEqual(['3', '1', '1', '1'])
  })

  it('换规则是按新规则重算，不是只换个高亮', async () => {
    const wrapper = await mountView()
    parse.mockClear()

    const radios = wrapper.findAll('.toolbar input[type="radio"]')
    await radios[1].setValue(true)
    await flushPromises()

    expect(parse).toHaveBeenCalledTimes(1)
    expect(parse.mock.calls[0][1]).toBe('dj')
  })

  it('统计条说清「几条认得出」', async () => {
    const wrapper = await mountView()
    expect(wrapper.text()).toContain('2 条 · 认得出 1 条')
  })

  it('护套也是「认得出」，类型写护套而不是待确认', async () => {
    const wrapper = await mountView([housing])
    const row = wrapper.find('.crow')
    expect(row.classes()).not.toContain('bad')
    expect(row.text()).toContain('护套')
    expect(row.text()).not.toContain('待确认')
    expect(wrapper.text()).toContain('1 条 · 认得出 1 条')
  })
})
