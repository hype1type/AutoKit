/**
 * 整束版本历史弹窗：选历史版本 → 以历史版本为基准看新增/删减两列 → 确认恢复。
 *
 * 差异内容来自后端 `harness_compare(history, '')`，这里钉住：
 * 固定与当前版本比、**基准是选中的历史版本**（后端方向就是历史 → 当前，不反号）、
 * 恢复前确认并通知父重读。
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
  it('打开就选最新一份，以选中的历史版本为基准与当前版本对比', async () => {
    mountDialog()
    await flushPromises()

    expect(harnessHistory).toHaveBeenCalledWith('h-0001')
    expect(harnessCompare).toHaveBeenCalledWith('h-0001', first.stamp, '')
    const items = document.body.querySelectorAll('.ver-item')
    expect(items.length).toBe(2)
    expect(items[0].classList.contains('active')).toBe(true)
    expect(document.body.textContent).toContain('基准 · 历史版本')
    expect(document.body.textContent).toContain('对比 · 当前版本')
    expect(document.body.querySelector('.cmp-bar select')).toBeNull()
    expect(document.body.textContent).toContain('以历史版本为基准')
    // 后端 added = 当前有、历史无 → 这一版之后新增的
    const addedCol = document.body.querySelector('.diff-col.add')?.textContent ?? ''
    expect(addedCol).toContain('W0003')
    expect(addedCol).toContain('新增')
    expect(document.body.querySelector('.diff-col.del')?.textContent).toContain('这一版之后没有删减内容')
    expect(document.body.textContent).toContain('1 处差异')
  })

  it('新增/删减分两列，修改项分别显示现在的值和原来的值', async () => {
    vi.mocked(harnessCompare).mockResolvedValue(diffMixed)
    mountDialog()
    await flushPromises()

    const addCol = document.body.querySelector('.diff-col.add')?.textContent ?? ''
    const delCol = document.body.querySelector('.diff-col.del')?.textContent ?? ''
    // 当前有、历史无 → 这一版之后新增的
    expect(addCol).toContain('当前版本有 · 这一版历史没有（之后新加的）')
    expect(addCol).toContain('W0003')
    expect(addCol).toContain('新增')
    expect(addCol).toContain('修改 · 现在')
    expect(addCol).toContain('新线束名')
    // 历史有、当前无 → 这一版之后删掉的
    expect(delCol).toContain('历史版本有 · 当前版本没有（之后删掉的）')
    expect(delCol).toContain('W0001')
    expect(delCol).toContain('删减')
    expect(delCol).toContain('修改 · 原来')
    expect(delCol).toContain('旧线束名')
    // 现在值进新增列、原值进删减列，不串列
    expect(addCol).not.toContain('旧线束名')
    expect(delCol).not.toContain('新线束名')

    const summary = document.body.querySelector('.diff-summary')?.textContent ?? ''
    expect(summary).toContain('新增 1 项')
    expect(summary).toContain('删减 1 项')
    expect(summary).toContain('修改 1 项')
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
      btn.textContent?.includes('恢复这个历史版本')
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
      btn.textContent?.includes('恢复这个历史版本')
    )
    restoreBtn!.click()
    await flushPromises()

    expect(restoreHarnessVersion).not.toHaveBeenCalled()
  })
})