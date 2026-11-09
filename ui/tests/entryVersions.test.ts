/**
 * 条目历史弹窗（`EntryVersionsDialog.vue`）。
 *
 * 三件事：列表按条目的历史版本列出来、点一版能看到与当前的差异、还原走 api
 * 并把新内容交给调用方。api 全 mock，只验接线与差异口径。
 */
import ElementPlus from 'element-plus'
import { flushPromises, mount } from '@vue/test-utils'
import { beforeEach, describe, expect, it, vi } from 'vitest'

const mocks = vi.hoisted(() => ({
  entryHistory: vi.fn(),
  entryHistoryRead: vi.fn(),
  entryHistoryRestore: vi.fn(),
  confirmAction: vi.fn(),
  toastOk: vi.fn(),
  toastError: vi.fn()
}))

vi.mock('../src/api/pages', () => ({
  entryHistory: mocks.entryHistory,
  entryHistoryRead: mocks.entryHistoryRead,
  entryHistoryRestore: mocks.entryHistoryRestore
}))
vi.mock('../src/api/ipc', () => ({ errorText: (err: unknown) => String(err) }))
vi.mock('../src/ui/feedback', () => ({
  confirmAction: mocks.confirmAction,
  toastOk: mocks.toastOk,
  toastError: mocks.toastError,
  toast: vi.fn()
}))

import EntryVersionsDialog from '../src/components/pages/EntryVersionsDialog.vue'

function entry(value: string) {
  return {
    id: 'e1',
    标题: '螺栓规格',
    块: { 名称: value, 材料: '45#' },
    更新时间: '2026-11-09 18:00:00'
  }
}

function mountIt() {
  return mount(EntryVersionsDialog, {
    props: {
      modelValue: true,
      pageName: '测试页',
      entryId: 'e1',
      current: entry('新值')
    },
    global: { plugins: [ElementPlus] },
    attachTo: document.body
  })
}

beforeEach(() => {
  mocks.confirmAction.mockResolvedValue(true)
  mocks.entryHistory.mockResolvedValue([
    { file: 'v2.json', time: '2026-11-09 18:00:00', title: '螺栓规格', blocks: 2, bytes: 120 },
    { file: 'v1.json', time: '2026-11-08 09:00:00', title: '螺栓规格', blocks: 2, bytes: 110 }
  ])
  mocks.entryHistoryRead.mockResolvedValue(entry('旧值'))
  mocks.entryHistoryRestore.mockResolvedValue({
    page: { 名称: '测试页', 条目: [{ ...entry('旧值'), 表: { 行: [] } }] }
  })
})

describe('EntryVersionsDialog', () => {
  it('打开就列历史，默认选中最新一版并读内容', async () => {
    const wrapper = mountIt()
    await flushPromises()

    expect(mocks.entryHistory).toHaveBeenCalledWith('测试页', 'e1')
    expect(wrapper.findAll('.item')).toHaveLength(2)
    expect(mocks.entryHistoryRead).toHaveBeenCalledWith('测试页', 'e1', 'v2.json')
    wrapper.unmount()
  })

  it('差异只列有变化的块（旧值 → 新值）', async () => {
    const wrapper = mountIt()
    await flushPromises()

    const rows = wrapper.findAll('.row').map((row) => row.text())
    expect(rows).toHaveLength(1)
    expect(rows[0]).toContain('名称')
    expect(rows[0]).toContain('旧值')
    expect(rows[0]).toContain('新值')
    wrapper.unmount()
  })

  it('还原：确认后调 api，并把新的条目交给父组件', async () => {
    const wrapper = mountIt()
    await flushPromises()

    const restore = wrapper
      .findAll('button')
      .find((item) => item.text().includes('还原这一版'))
    expect(restore).toBeTruthy()
    await restore?.trigger('click')
    await flushPromises()

    expect(mocks.confirmAction).toHaveBeenCalled()
    expect(mocks.entryHistoryRestore).toHaveBeenCalledWith('测试页', 'e1', 'v2.json')
    const emitted = wrapper.emitted('restored')
    expect(emitted).toHaveLength(1)
    expect((emitted?.[0]?.[0] as { 块: Record<string, string> }).块.名称).toBe('旧值')
    wrapper.unmount()
  })
})

/** 工具栏那个「历史」按钮：给**当前选中的**那条开弹窗（右键那条路照旧）。 */
describe('usePageHistory', () => {
  it('openActive 打开当前条目；没选中时什么都不做', async () => {
    const { usePageHistory } = await import('../src/composables/usePageHistory')
    const current = { id: 'e9', 标题: 'x', 块: {}, 更新时间: '' }
    let picked: typeof current | null = current
    const history = usePageHistory(async () => {}, () => picked)

    history.openActive()
    expect(history.open.value).toBe(true)
    expect(history.entry.value?.id).toBe('e9')

    history.open.value = false
    picked = null
    history.openActive()
    expect(history.open.value).toBe(false)
  })
})
