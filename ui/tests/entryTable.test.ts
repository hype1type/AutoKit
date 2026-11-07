import { afterEach, beforeAll, describe, expect, it, vi } from 'vitest'
import { mount } from '@vue/test-utils'
import { createPinia } from 'pinia'
import ElementPlus from 'element-plus'

import type { ColumnDef, Entry } from '../src/api/pages'

// 表格组件要把单元格编辑 / 右键转到 VirtTable 上，jsdom 里没有布局算不出来，
// 这里只验「接线」：按钮点了有没有落到 draft 上、事件有没有冒出去。
vi.mock('../src/components/DataTable.vue', () => ({
  default: {
    name: 'DataTable',
    props: ['columns', 'rows', 'keyColumn', 'colWidth', 'rowHeight', 'align', 'showBorders', 'autoWidth', 'readonly', 'widths', 'mergeByValue'],
    emits: ['edit', 'cell-context'],
    template: '<div class="fake-table">{{ rows.length }}</div>',
    methods: {
      selectionText() {
        return ''
      },
      rowText() {
        return ''
      }
    }
  }
}))

const { default: EntryTable } = await import('../src/components/pages/EntryTable.vue')

beforeAll(() => {
  // Element Plus 的弹层要它
  Object.defineProperty(window, 'ResizeObserver', {
    writable: true,
    value: class {
      observe() {}
      unobserve() {}
      disconnect() {}
    }
  })
})

afterEach(() => {
  vi.restoreAllMocks()
})

function columns(): ColumnDef[] {
  return [
    { 键: '规格', 表头: ['规格'], 单位: '', 类型: '文字', 对齐: '', 宽度: 0 },
    { 键: '材料', 表头: ['材料'], 单位: '', 类型: '文字', 对齐: '', 宽度: 0 }
  ]
}

function entry(rows: Record<string, string>[] = []): Entry {
  return {
    id: 'e1',
    标题: '条目',
    更新时间: '2026-01-01',
    块: {},
    表: { 行: rows },
    表列: columns()
  } as unknown as Entry
}

function mountTable(options: { draft?: Entry; mode?: 'view' | 'edit'; openColumns?: boolean } = {}) {
  const draft = options.draft ?? entry()
  const wrapper = mount(EntryTable, {
    props: {
      draft,
      columns: columns(),
      mode: options.mode ?? 'edit',
      keyColumn: '',
      colWidth: 0,
      rowHeight: 0,
      align: '居左',
      showBorders: true,
      autoWidth: false,
      widths: [],
      mergeByValue: true,
      openColumns: options.openColumns ?? false,
      pageName: '测试页'
    },
    global: { plugins: [ElementPlus, createPinia()] }
  })
  return { wrapper, draft }
}

function button(wrapper: ReturnType<typeof mountTable>['wrapper'], text: string) {
  return wrapper.findAll('button').find((item) => item.text() === text)
}

describe('EntryTable 接线', () => {
  it('表格里显示行数', async () => {
    const { wrapper } = mountTable({ draft: entry([{ 规格: 'A' }, { 规格: 'B' }]) })
    await wrapper.vm.$nextTick()
    expect(wrapper.find('.fake-table').text()).toBe('2')
  })

  it('「＋行」往草稿里加一行，每列都有键，并标脏', async () => {
    const { wrapper, draft } = mountTable()
    await wrapper.vm.$nextTick()
    await button(wrapper, '＋行')?.trigger('click')

    expect(draft.表?.行).toEqual([{ 规格: '', 材料: '' }])
    expect(wrapper.emitted('dirty')).toHaveLength(1)
  })

  it('「－行」删掉最后一行', async () => {
    const { wrapper, draft } = mountTable({ draft: entry([{ 规格: 'A' }, { 规格: 'B' }]) })
    await wrapper.vm.$nextTick()
    await button(wrapper, '－行')?.trigger('click')

    expect(draft.表?.行).toEqual([{ 规格: 'A' }])
  })

  it('没有行时「－行」不可点', async () => {
    const { wrapper } = mountTable()
    await wrapper.vm.$nextTick()
    expect(button(wrapper, '－行')?.attributes('disabled')).toBeDefined()
  })

  it('查看态没有行 / 列按钮', async () => {
    const { wrapper } = mountTable({ mode: 'view' })
    await wrapper.vm.$nextTick()
    expect(button(wrapper, '＋行')).toBeUndefined()
    expect(wrapper.text()).not.toContain('双击单元格改')
  })

  it('模板不允许改列时不出现「＋列」', async () => {
    const { wrapper } = mountTable({ openColumns: false })
    await wrapper.vm.$nextTick()
    expect(button(wrapper, '＋列')).toBeUndefined()

    const other = mountTable({ openColumns: true })
    await other.wrapper.vm.$nextTick()
    expect(button(other.wrapper, '＋列')).toBeDefined()
  })

  it('改单元格写回草稿那一行', async () => {
    const { wrapper, draft } = mountTable({ draft: entry([{ 规格: 'A' }]) })
    await wrapper.vm.$nextTick()
    wrapper.findComponent({ name: 'DataTable' }).vm.$emit('edit', {
      rowIndex: 0,
      key: '材料',
      value: '45#'
    })
    await wrapper.vm.$nextTick()

    expect(draft.表?.行?.[0]).toEqual({ 规格: 'A', 材料: '45#' })
    expect(wrapper.emitted('dirty')).toHaveLength(1)
  })

  it('查看态纵容不了的编辑：不写回（表格重建后的兜底）', async () => {
    const { wrapper, draft } = mountTable({ mode: 'view', draft: entry([{ 规格: 'A' }]) })
    await wrapper.vm.$nextTick()
    wrapper.findComponent({ name: 'DataTable' }).vm.$emit('edit', {
      rowIndex: 0,
      key: '材料',
      value: '不该写进去'
    })

    expect(draft.表?.行?.[0]).toEqual({ 规格: 'A' })
    expect(wrapper.emitted('dirty')).toBeUndefined()
  })
})
