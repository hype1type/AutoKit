/**
 * 条目历史弹窗（`EntryVersionsDialog.vue`）。
 *
 * 四件事：列表列出版本、默认往后一版做对比（看得出那一次保存改了什么）、
 * 能切「对比现在」、还原走 api 并把新内容交给调用方。api 全 mock，只验接线与差异口径。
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

function entry(blocks: Record<string, unknown>) {
  return {
    id: 'e1',
    标题: '螺栓规格',
    块: blocks,
    更新时间: '2026-11-09 18:00:00'
  }
}

/** 两份留档：v1 只有名称，v2 多了「材料」。现在的内容再改成 M12。 */
const VERSIONS: Record<string, ReturnType<typeof entry>> = {
  'v2.json': entry({ 名称: 'M10', 材料: '45#' }),
  'v1.json': entry({ 名称: 'M8' })
}
const CURRENT = entry({ 名称: 'M12', 材料: '45#' })

function mountIt() {
  return mount(EntryVersionsDialog, {
    props: {
      modelValue: true,
      pageName: '测试页',
      entryId: 'e1',
      current: CURRENT
    },
    global: { plugins: [ElementPlus] },
    attachTo: document.body
  })
}

/** 点左边列表里的某一版。 */
async function pick(wrapper: ReturnType<typeof mountIt>, index: number) {
  await wrapper.findAll('.item')[index].trigger('click')
  await flushPromises()
}

beforeEach(() => {
  mocks.confirmAction.mockResolvedValue(true)
  mocks.entryHistory.mockResolvedValue([
    { file: 'v2.json', time: '2026-11-09 18:00:00', title: '螺栓规格', blocks: 2, bytes: 120 },
    { file: 'v1.json', time: '2026-11-08 09:00:00', title: '螺栓规格', blocks: 1, bytes: 110 }
  ])
  mocks.entryHistoryRead.mockImplementation(async (_page: string, _id: string, file: string) =>
    VERSIONS[file] ?? entry({})
  )
  mocks.entryHistoryRestore.mockResolvedValue({
    page: { 名称: '测试页', 条目: [{ ...VERSIONS['v2.json'], 表: { 行: [] } }] }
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

  it('最新一版的「下一状态」就是现在：差异是这一版 → 现在', async () => {
    const wrapper = mountIt()
    await flushPromises()

    // M10 → M12：留「M1」，删 0、增 2
    const rows = wrapper.findAll('.row')
    expect(rows).toHaveLength(1)
    expect(rows[0].find('.key').text()).toContain('名称')
    expect(rows[0].find('.seg.del').text()).toBe('0')
    expect(rows[0].find('.seg.add').text()).toBe('2')
    wrapper.unmount()
  })

  it('选更早的一版时，默认比的是它后面那一版（不是现在）', async () => {
    const wrapper = mountIt()
    await flushPromises()
    await pick(wrapper, 1)

    // v1(M8) → v2(M10)：名称变了，材料在 v2 才有 → 标「新增」
    const rows = wrapper.findAll('.row')
    const name = rows.find((row) => row.find('.key').text().includes('名称'))
    expect(name?.find('.seg.del').text()).toBe('8')
    expect(name?.find('.seg.add').text()).toBe('10')
    const added = rows.find((row) => row.find('.key').text().includes('材料'))
    expect(added?.find('.tag').text()).toBe('新增')
    // 没有跑到「现在」的 M12
    expect(wrapper.text()).not.toContain('M12')
    wrapper.unmount()
  })

  it('切「对比现在」后基准变成当前内容', async () => {
    const wrapper = mountIt()
    await flushPromises()
    await pick(wrapper, 1)
    expect(wrapper.find('.seg.add').text()).toBe('10')

    const now = wrapper
      .findAll('.el-radio-button')
      .find((item) => item.text().includes('对比现在'))
    expect(now).toBeTruthy()
    await now?.find('input').setValue(true)
    await flushPromises()

    // 基准换成现在（M12）之后，新增的那一段就是 12
    expect(wrapper.find('.seg.add').text()).toBe('12')
    wrapper.unmount()
  })

  it('改动的字单独标出来：删掉的、新增的', async () => {
    const wrapper = mountIt()
    await flushPromises()

    // M10 → M12：公共前缀 M1，删 0、增 2
    expect(wrapper.find('.seg.del').text()).toBe('0')
    expect(wrapper.find('.seg.add').text()).toBe('2')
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
    expect((emitted?.[0]?.[0] as { 块: Record<string, string> }).块.名称).toBe('M10')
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
