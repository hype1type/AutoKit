/**
 * 接插件解析页的接线冒烟（方案 B 三栏工作台）。
 *
 * 分段、查表、置信度全在 core（Rust 那 17 条单测钉着），这里只钉几件
 * 编译期看不出来的事：首屏会自己去解析、中栏一行一条、点一条右栏检查器跟着换
 * （分段竖排、没对上的标红、备注与去重键在右栏）、筛选计数按整批算、
 * 搜索框能筛、换规则会**按新规则重算**（不是只改个高亮）。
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
vi.mock('../src/api/clipboard', () => ({
  copyText: vi.fn(async () => undefined)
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

  it('中栏一条一行：型号、类型、一句话结论、段命中都在行上', async () => {
    const wrapper = await mountView()
    const rows = wrapper.findAll('.list-row')
    expect(rows).toHaveLength(2)

    expect(rows[0].text()).toContain('DJ621-E6.3B/BS2-H')
    expect(rows[0].text()).toContain('端子')
    expect(rows[0].text()).toContain('片形插座')
    // 段命中是能核对的数字，不再是 90% 这种解释不了的百分比
    expect(rows[0].find('.seg').text()).toBe('3/3')
    expect(rows[1].find('.seg').text()).toBe('1/2')
  })

  it('首条自动选中：右栏检查器把分段竖排成「字段 / 原文 / 含义」', async () => {
    const wrapper = await mountView()
    expect(wrapper.find('.hero-model').text()).toBe('DJ621-E6.3B/BS2-H')
    // 第一行是表头，后面是 3 段
    const segRows = wrapper.findAll('.seg-tr')
    expect(segRows).toHaveLength(4)
    expect(segRows[1].text()).toContain('产品代号')
    expect(segRows[1].text()).toContain('DJ')
    expect(segRows[1].text()).toContain('插接件')
    // 空含义给占位，不留一格空白
    expect(segRows[3].find('.m').text()).toBe('—')
    // 原文和归一化不同时补「原文 …」
    expect(wrapper.find('.crumbs').text()).toContain('原文 DJ621—E6.3B/BS2—H')
    // 去重键在右栏单独的块里
    expect(wrapper.find('.spec-box').text()).toContain('DJ-62-E6.3-B')
  })

  it('点中栏另一条，检查器跟着换；没对上的段标红，备注进备注块', async () => {
    const wrapper = await mountView()
    const rows = wrapper.findAll('.list-row')
    // 首条自动选中，点在第二条上就换成第二条
    expect(rows[0].classes()).toContain('on')
    expect(rows[1].classes()).not.toContain('on')
    expect(rows[1].classes()).toContain('bad')

    await rows[1].trigger('click')
    expect(wrapper.findAll('.list-row')[0].classes()).not.toContain('on')
    expect(wrapper.findAll('.list-row')[1].classes()).toContain('on')
    expect(wrapper.find('.hero-model').text()).toBe('DJ9999-XX')
    expect(wrapper.find('.title-line').text()).toBe('分类号 9 没对上')
    expect(wrapper.find('.title-line').classes()).toContain('bad')

    const red = wrapper.findAll('.seg-tr.bad')
    expect(red).toHaveLength(1)
    expect(red[0].text()).toContain('9')
    expect(wrapper.find('.note-list').text()).toContain('分类号 9 不在表里')
    // 没有可靠规格时明说不能拿它去合并
    expect(wrapper.find('.spec-box').text()).toContain('没有可靠的规格')
    // 一条坏型号也如实写出它试过哪套规则（fixture 里是 dj）
    expect(wrapper.find('.stat-grid').text()).toContain('识别规则DJ')
  })

  it('筛选按类型过滤，chip 计数始终按整批算', async () => {
    const wrapper = await mountView([ok, housing, bad])
    const badges = wrapper.findAll('.chip-btn .cn').map((node) => node.text())
    expect(badges).toEqual(['3', '1', '1', '1'])

    // 全部 / 端子 / 护套 / 待确认
    await wrapper.findAll('.chip-btn')[3].trigger('click')
    await flushPromises()

    const rows = wrapper.findAll('.list-row')
    expect(rows).toHaveLength(1)
    expect(rows[0].text()).toContain('DJ9999-XX')
    // 筛选没改坏计数
    expect(wrapper.findAll('.chip-btn .cn').map((node) => node.text())).toEqual(['3', '1', '1', '1'])
  })

  it('搜索框按型号或结论筛；筛没了给「查不到」+ 重置筛选', async () => {
    const wrapper = await mountView()
    const input = wrapper.find('.searchbox input')
    await input.setValue('片形')
    await flushPromises()
    expect(wrapper.findAll('.list-row')).toHaveLength(1)
    expect(wrapper.findAll('.list-row')[0].text()).toContain('DJ621-E6.3B/BS2-H')
    expect(wrapper.find('.count').text()).toBe('1 / 2')

    await wrapper.find('.searchbox input').setValue('zzz')
    await flushPromises()
    expect(wrapper.findAll('.list-row')).toHaveLength(0)
    expect(wrapper.find('.empty').text()).toContain('查不到「zzz」')

    await wrapper.find('.reset-btn').trigger('click')
    await flushPromises()
    expect(wrapper.findAll('.list-row')).toHaveLength(2)
    expect((wrapper.find('.searchbox input').element as HTMLInputElement).value).toBe('')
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
    expect(wrapper.find('.rule-sum').text()).toBe('2 条 · 认得出 1 条')
  })

  it('护套也是「认得出」，类型写护套而不是待确认', async () => {
    const wrapper = await mountView([housing])
    const row = wrapper.find('.list-row')
    expect(row.classes()).not.toContain('bad')
    expect(row.text()).toContain('护套')
    expect(row.text()).not.toContain('待确认')
    expect(wrapper.find('.stat-grid').text()).toContain('DJ')
    expect(wrapper.text()).toContain('1 条 · 认得出 1 条')
  })
})