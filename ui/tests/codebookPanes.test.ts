/**
 * 代号册设置页（方案 A：左册架 + 右工作台）的界面冒烟。
 *
 * 三页共用同一套骨架，但各自的条目字段 / 筛子不同：
 * - 端子：分组胶囊筛 + 别名输入保留正在输入的尾逗号；
 * - 线束：只维护线束代号本身，不显示接插件编号预览；
 * - 接插件：点左侧非当前册「设为当前」走 setCurrentBook，分组胶囊能筛条目。
 */
import ElementPlus from 'element-plus'
import { flushPromises, mount } from '@vue/test-utils'
import { beforeEach, describe, expect, it, vi } from 'vitest'

const mocks = vi.hoisted(() => {
  const terminalBooks = [
    { id: 't1', name: 'YX', source: '内置', count: 2, current: true },
    { id: 't2', name: '吉利', source: '自定义', count: 1, current: false }
  ]
  const terminalData: Record<string, unknown> = {
    t1: {
      id: 't1',
      name: 'YX',
      source: '内置',
      note: '客车线号表',
      entries: [
        { code: '30', name: '点火线圈', group: 'YX', aliases: ['点火'] },
        { code: '15', name: '电源', group: 'DIN', aliases: [] }
      ]
    },
    t2: {
      id: 't2',
      name: '吉利',
      source: '自定义',
      entries: [{ code: '30', name: '吉利 30', group: '吉利', aliases: [] }]
    }
  }

  const harnessBooks = [
    { id: 'h1', name: '吉利线束', source: '内置', count: 2, current: true },
    { id: 'h2', name: '备用线束', source: '自定义', count: 1, current: false }
  ]
  const harnessData: Record<string, unknown> = {
    h1: {
      id: 'h1',
      name: '吉利线束',
      source: '内置',
      entries: [
        { code: 'EN', name: '发动机线束', note: '机型 A' },
        { code: 'CA', name: '底盘线束' }
      ]
    },
    h2: {
      id: 'h2',
      name: '备用线束',
      source: '自定义',
      entries: [{ code: 'IP', name: '仪表线束' }]
    }
  }

  const connectorBooks = [
    { id: 'c1', name: '吉利接插件', source: '内置', count: 3, current: true },
    { id: 'c2', name: '备用接插件', source: '自定义', count: 1, current: false }
  ]
  const connectorData: Record<string, unknown> = {
    c1: {
      id: 'c1',
      name: '吉利接插件',
      source: '内置',
      entries: [
        { code: 'CA-01', group: 'CA', name: '左前门', note: '两厢' },
        { code: 'CA02', group: 'CA', name: '右前门' },
        { code: 'EN01', name: '发动机' }
      ]
    },
    c2: {
      id: 'c2',
      name: '备用接插件',
      source: '自定义',
      entries: [{ code: 'CA-09', group: 'CA', name: '备件' }]
    }
  }

  return {
    terminalBooks,
    terminalData,
    harnessBooks,
    harnessData,
    connectorBooks,
    connectorData,
    setTerminalCurrent: vi.fn(async (id: string) => id),
    setHarnessCurrent: vi.fn(async (id: string) => id),
    setConnectorCurrent: vi.fn(async (id: string) => id),
    toastOk: vi.fn(),
    toastError: vi.fn()
  }
})

vi.mock('../src/api/terminal', () => ({
  books: vi.fn(async () => mocks.terminalBooks),
  book: vi.fn(async (id: string) => mocks.terminalData[id]),
  saveBook: vi.fn(async (book: { id: string; warnings?: string[] }) => ({
    id: book.id || 't-new',
    warnings: []
  })),
  deleteBook: vi.fn(async () => 'carre/data/terminal-codes/.trash/t2.json'),
  importBook: vi.fn(),
  currentBook: vi.fn(async () => 't1'),
  setCurrentBook: mocks.setTerminalCurrent
}))

vi.mock('../src/api/harnessCode', () => ({
  books: vi.fn(async () => mocks.harnessBooks),
  book: vi.fn(async (id: string) => mocks.harnessData[id]),
  saveBook: vi.fn(async (book: { id: string }) => ({ id: book.id || 'h-new', warnings: [] })),
  deleteBook: vi.fn(async () => 'carre/data/harness-codes/.trash/h2.json'),
  importBook: vi.fn(),
  currentBook: vi.fn(async () => 'h1'),
  setCurrentBook: mocks.setHarnessCurrent
}))

vi.mock('../src/api/connectorCode', () => ({
  books: vi.fn(async () => mocks.connectorBooks),
  book: vi.fn(async (id: string) => mocks.connectorData[id]),
  saveBook: vi.fn(async (book: { id: string }) => ({ id: book.id || 'c-new', warnings: [] })),
  deleteBook: vi.fn(async () => 'carre/data/connector-codes/.trash/c2.json'),
  importBook: vi.fn(),
  currentBook: vi.fn(async () => 'c1'),
  setCurrentBook: mocks.setConnectorCurrent
}))

vi.mock('../src/api/clipboard', () => ({ copyText: vi.fn(async () => undefined) }))
vi.mock('../src/api/system', () => ({
  readTextFile: vi.fn(),
  writeTextFile: vi.fn()
}))
vi.mock('../src/ui/feedback', () => ({
  confirmAction: vi.fn(async () => true),
  toastOk: mocks.toastOk,
  toastError: mocks.toastError
}))
vi.mock('@tauri-apps/plugin-dialog', () => ({
  open: vi.fn(),
  save: vi.fn()
}))

import ConnectorCodePane from '../src/components/settings/ConnectorCodePane.vue'
import HarnessCodePane from '../src/components/settings/HarnessCodePane.vue'
import TerminalPane from '../src/components/settings/TerminalPane.vue'

function mountPane(component: object) {
  return mount(component, { global: { plugins: [ElementPlus] } })
}

beforeEach(() => {
  HTMLElement.prototype.scrollIntoView = vi.fn()
  mocks.setTerminalCurrent.mockClear()
  mocks.setHarnessCurrent.mockClear()
  mocks.setConnectorCurrent.mockClear()
  mocks.toastError.mockClear()
})

describe('代号册工作台（方案 A）', () => {
  it('端子：分组胶囊能筛行，加一条会标脏，别名输入保留尾逗号', async () => {
    const wrapper = mountPane(TerminalPane)
    await flushPromises()

    expect(wrapper.text()).toContain('代号册')
    expect(wrapper.text()).toContain('2 册')
    expect((wrapper.find('.cb-title-input').element as HTMLInputElement).value).toBe('YX')
    expect(wrapper.findAll('tbody tr')).toHaveLength(2)

    const chips = wrapper.findAll('.cb-chip')
    const dinChip = chips.find((chip) => chip.text().includes('DIN'))
    expect(dinChip).toBeTruthy()
    await dinChip!.trigger('click')
    expect(wrapper.findAll('tbody tr')).toHaveLength(1)
    expect(wrapper.text()).toContain('筛出 1 / 共 2 条')

    // 别名输入：敲到一半的尾逗号不能被受控值吞掉，失焦后才归一
    await wrapper.find('.cb-chip').trigger('click')
    const alias = wrapper.find('.cb-alias-input')
    await alias.setValue('点火, 起动, ')
    expect((alias.element as HTMLInputElement).value).toBe('点火, 起动, ')
    await alias.trigger('blur')
    expect((alias.element as HTMLInputElement).value).toBe('点火, 起动')

    await wrapper
      .findAll('button')
      .find((button) => button.text().includes('加一条'))!
      .trigger('click')
    await flushPromises()
    expect(wrapper.findAll('tbody tr')).toHaveLength(3)
    expect(wrapper.find('.cb-dirty').exists()).toBe(true)
  })

  it('线束：只维护线束代号本身，不带接插件编号预览，点卡片会切册', async () => {
    const wrapper = mountPane(HarnessCodePane)
    await flushPromises()

    expect((wrapper.find('.cb-title-input').element as HTMLInputElement).value).toBe('吉利线束')
    const heads = wrapper.findAll('thead th').map((th) => th.text().trim())
    expect(heads).toEqual(['#', '代号', '线束名称', '备注', '删'])
    expect(wrapper.text()).not.toContain('接插件编号预览')
    expect(wrapper.text()).not.toContain('EN03')
    expect(wrapper.text()).not.toContain('EN35')

    await wrapper.findAll('.book-card')[1].trigger('click')
    await flushPromises()
    expect((wrapper.find('.cb-title-input').element as HTMLInputElement).value).toBe('备用线束')
    expect(wrapper.text()).not.toContain('IP03')
  })

  it('接插件：左栏「设为当前」走接口，分组胶囊按显式分组筛', async () => {
    const wrapper = mountPane(ConnectorCodePane)
    await flushPromises()

    expect((wrapper.find('.cb-title-input').element as HTMLInputElement).value).toBe('吉利接插件')
    expect(wrapper.findAll('tbody tr')).toHaveLength(3)

    const enChip = wrapper.findAll('.cb-chip').find((chip) => chip.text().startsWith('EN'))
    expect(enChip).toBeTruthy()
    await enChip!.trigger('click')
    expect(wrapper.findAll('tbody tr')).toHaveLength(1)
    expect((wrapper.findAll('tbody input')[2].element as HTMLInputElement).value).toContain('发动机')

    await wrapper
      .findAll('.book-card')[1]
      .find('.bc-link.primary')
      .trigger('click')
    await flushPromises()
    expect(mocks.setConnectorCurrent).toHaveBeenCalledWith('c2')
  })
})