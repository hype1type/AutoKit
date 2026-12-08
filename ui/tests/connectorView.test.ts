/**
 * 接插件解析页的接线冒烟。
 *
 * 分段、查表、置信度全在 core（Rust 那 17 条单测钉着），这里只钉三件
 * 编译期看不出来的事：首屏会自己去解析、没认出的段真的被画成红块、
 * 换规则会**按新规则重算**（不是只改个高亮）。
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
  normalized: 'DJ7021-1.5-11',
  rule: 'dj',
  kind: 'unknown',
  title: '',
  segments: [
    { text: 'DJ', field: '产品代号', meaning: '插接件', ok: true },
    { text: '7', field: '分类号', meaning: '', ok: false }
  ],
  specKey: '',
  confidence: 20,
  notes: ['分类号 7 不在表里（2 圆柱形 / 4 电线接头 / 6 片形 / 8 接线板）']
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

async function mountView() {
  parse.mockResolvedValue([ok, bad])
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

  it('一条一张卡，分段按「代号 / 字段 / 含义」三行画出来', async () => {
    const wrapper = await mountView()
    const cards = wrapper.findAll('.card')
    expect(cards).toHaveLength(2)

    const chips = cards[0].findAll('.chip')
    expect(chips).toHaveLength(3)
    // 含义和字段名都要在，否则人只能看到一串字母
    expect(chips[1].text()).toContain('分类号')
    expect(chips[1].text()).toContain('片形')
    // 结论与去重键
    expect(cards[0].text()).toContain('片形插座')
    expect(cards[0].text()).toContain('DJ-62-E6.3-B')
  })

  it('没认出来的段标红、整条降级，理由写在下面', async () => {
    const wrapper = await mountView()
    const cards = wrapper.findAll('.card')
    expect(cards[0].classes()).not.toContain('bad')
    expect(cards[1].classes()).toContain('bad')

    const red = cards[1].findAll('.chip.bad')
    expect(red).toHaveLength(1)
    expect(red[0].text()).toContain('7')
    expect(cards[1].text()).toContain('分类号 7 不在表里')
  })

  it('换规则是按新规则重算，不是只换个高亮', async () => {
    const wrapper = await mountView()
    parse.mockClear()

    const radios = wrapper.findAll('input[type="radio"]')
    await radios[1].setValue(true)
    await flushPromises()

    expect(parse).toHaveBeenCalledTimes(1)
    expect(parse.mock.calls[0][1]).toBe('dj')
  })

  it('统计条说清「几条认得出」', async () => {
    const wrapper = await mountView()
    expect(wrapper.text()).toContain('2 条')
    expect(wrapper.text()).toContain('认得出 1 条')
  })

  it('护套也是「认得出」，标签写护套而不是待确认', async () => {
    parse.mockResolvedValue([housing])
    const wrapper = mount(ConnectorView, { global: { plugins: [ElementPlus] } })
    await flushPromises()

    const card = wrapper.find('.card')
    expect(card.classes()).not.toContain('bad')
    expect(card.text()).toContain('护套')
    expect(card.text()).not.toContain('待确认')
    expect(wrapper.text()).toContain('认得出 1 条')
  })
})
