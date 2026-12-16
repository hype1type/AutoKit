/**
 * 整束版本历史弹窗：选版本 → 看差异 → 确认恢复。
 *
 * 差异内容完全来自后端 `harness_compare`，这里钉住三件事：
 * 默认和「当前内容」比（rightStamp 空串）、切版本会重新比、恢复前必须确认且恢复后通知父重读。
 */
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { flushPromises, mount } from '@vue/test-utils'
import ElementPlus from 'element-plus'

vi.mock('../src/api/harness', async (importOriginal) => {
  const actual = await importOriginal<typeof import('../src/api/harness')>()
  return {
    ...actual,
    harnessHistory: vi.fn(),
    harnessCompare: vi.fn(),
    restoreHarnessVersion: vi.fn()
  }
})

vi.mock('../src/ui/feedback', () => ({
  confirmAction: vi.fn(),
  toastError: vi.fn(),
  toastOk: vi.fn()
}))

import HarnessHistoryDialog from '../src/components/harness/HarnessHistoryDialog.vue'
import { harnessCompare, harnessHistory, restoreHarnessVersion } from '../src/api/harness'
import type { HarnessDiff } from '../src/api/harness'
import { confirmAction } from '../src/ui/feedback'

const current = {
  stamp: '',
  at: '2026-12-16 10:30:00',
  code: 'HX-0101',
  name: '前舱线束',
  connectors: 2,
  pins: 12,
  wires: 3,
  nodes: 4,
  segments: 3
}
const first = {
  stamp: '20261216-102000.000',
  at: '2026-12-16 10:20:00',
  code: 'HX-0101',
  name: '前舱线束',
  connectors: 2,
  pins: 12,
  wires: 2,
  nodes: 4,
  segments: 3
}
const second = {
  ...first,
  stamp: '20261216-101000.000',
  at: '2026-12-16 10:10:00',
  wires: 1
}

const diffMixed: HarnessDiff = {
  left: first,
  right: current,
  totalChanges: 3,
  sections: [
    {
      key: 'wires',
      title: '导线',
      added: 1,
      removed: 1,
      changed: 0,
      rows: [
        { change: 'added', label: 'W0003', note: '仅新版本接进来的线', fields: [] },
        { change: 'removed', label: 'W0001', note: '旧版本还有、当前已没有', fields: [] }
      ]
    },
    {
      key: 'meta',
      title: '基本信息',
      added: 0,
      removed: 0,
      changed: 1,
      rows: [
        {
          change: 'changed',
          label: '线束头',
          note: '',
          fields: [{ field: '名称', before: '旧线束名', after: '新线束名' }]
        }
      ]
    }
  ]
}

const history = { current, entries: [first, second] }

const diffWithNewWire: HarnessDiff = {
  left: first,
  right: current,
  totalChanges: 1,
  sections: [
    {
      key: 'wires',
      title: '导线',
      added: 1,
      removed: 0,
      changed: 0,
      rows: [{ change: 'added', label: 'W0003', note: '1.0 mm² 红色', fields: [] }]
    }
  ]
}

beforeEach(() => {
  vi.mocked(harnessHistory).mockResolvedValue(history)
  vi.mocked(harnessCompare).mockResolvedValue(diffWithNewWire)
  vi.mocked(restoreHarnessVersion).mockResolvedValue({} as never)
  vi.mocked(confirmAction).mockResolvedValue(true)
})

afterEach(() => {
  document.body.innerHTML = ''
  vi.clearAllMocks()
})

function mountDialog() {
  return mount(HarnessHistoryDialog, {
    props: { modelValue: true, harnessId: 'h-0001', harnessLabel: 'HX-0101 前舱线束' },
    attachTo: document.body,
    global: { plugins: [ElementPlus] }
  })
}

describe('整束版本历史弹窗', () => {
  it('打开就选最新一份，默认和当前内容比并画出差异', async () => {
    mountDialog()
    await flushPromises()

    expect(harnessHistory).toHaveBeenCalledWith('h-0001')
    expect(harnessCompare).toHaveBeenCalledWith('h-0001', first.stamp, '')
    const items = document.body.querySelectorAll('.ver-item')
    expect(items.length).toBe(2)
    expect(items[0].classList.contains('active')).toBe(true)
    expect(document.body.textContent).toContain('W0003')
    expect(document.body.textContent).toContain('1 处差异')
    expect(document.body.textContent).toContain('仅 B 有 · 新增')
    expect(document.body.textContent).toContain('A · 基准版本（历史）')
    expect(document.body.textContent).toContain('B · 对比版本')
  })

  it('新增/删除/修改都标明归属版本，字段修改分列 A/B', async () => {
    vi.mocked(harnessCompare).mockResolvedValue(diffMixed)
    mountDialog()
    await flushPromises()

    const addedRow = document.body.querySelector('.diff-row.added')
    const removedRow = document.body.querySelector('.diff-row.removed')
    const changedRow = document.body.querySelector('.diff-row.changed')
    expect(addedRow?.textContent).toContain('仅 B 有 · 新增')
    expect(removedRow?.textContent).toContain('仅 A 有 · 删除')
    expect(changedRow?.textContent).toContain('A → B 修改')

    expect(document.body.textContent).toContain('仅 B 有 +1')
    expect(document.body.textContent).toContain('仅 A 有 -1')
    expect(document.body.textContent).toContain('差异方向：A（2026-12-16 10:20:00） → B（当前内容）')

    const head = document.body.querySelector('.field-head')?.textContent ?? ''
    expect(head).toContain('A · 基准（2026-12-16 10:20:00）')
    expect(head).toContain('B · 对比（当前内容）')
    const field = document.body.querySelector('.field-line')?.textContent ?? ''
    expect(field).toContain('名称')
    expect(field).toContain('旧线束名')
    expect(field).toContain('新线束名')
  })

  it('切到另一份历史版本会按新 stamp 重新对比', async () => {
    mountDialog()
    await flushPromises()
    const items = document.body.querySelectorAll<HTMLElement>('.ver-item')
    items[1].click()
    await flushPromises()

    expect(harnessCompare).toHaveBeenLastCalledWith('h-0001', second.stamp, '')
  })

  it('恢复前二次确认，恢复成功后通知父组件重读', async () => {
    const wrapper = mountDialog()
    await flushPromises()
    const restoreBtn = Array.from(document.body.querySelectorAll<HTMLElement>('.cmp-bar button')).find((btn) =>
      btn.textContent?.includes('恢复 A 版本')
    )
    restoreBtn!.click()
    await flushPromises()

    expect(confirmAction).toHaveBeenCalled()
    expect(restoreHarnessVersion).toHaveBeenCalledWith('h-0001', first.stamp)
    expect(wrapper.emitted('restored')).toBeTruthy()
  })

  it('确认框里取消恢复时不调用后端', async () => {
    vi.mocked(confirmAction).mockResolvedValue(false)
    mountDialog()
    await flushPromises()
    const restoreBtn = Array.from(document.body.querySelectorAll<HTMLElement>('.cmp-bar button')).find((btn) =>
      btn.textContent?.includes('恢复 A 版本')
    )
    restoreBtn!.click()
    await flushPromises()

    expect(restoreHarnessVersion).not.toHaveBeenCalled()
  })
})