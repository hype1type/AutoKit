/**
 * 表格显示参数（composable）。
 *
 * 这一块的坑只有一条，但很容易踩：**编辑态要看草稿，查看态看 payload**。
 * 刚拨「列宽自适应」还没保存时 `payload.widths` 还是旧的那份，界面上就像开关没反应。
 */
import { describe, expect, it, vi } from 'vitest'
import { ref } from 'vue'

import type { ColumnDef, Entry, PagePayload } from '../src/api/pages'

// `entryWidths` 要过 IPC，这里只关心「有没有拿草稿去算」
const entryWidths = vi.fn(async (_pageName: string, _entry: Entry) => [11, 22])
vi.mock('../src/api/pages', async (importOriginal) => {
  const mod = await importOriginal<typeof import('../src/api/pages')>()
  return {
    ...mod,
    entryWidths: (pageName: string, entry: Entry) => entryWidths(pageName, entry)
  }
})

const { useTableLayout } = await import('../src/composables/useTableLayout')

function column(key: string): ColumnDef {
  return { 键: key, 表头: [key], 单位: '', 类型: '文字', 对齐: '', 宽度: 0 }
}

function entry(patch: Partial<Entry> = {}): Entry {
  return { id: 'e1', 标题: '条', 块: {}, 更新时间: '', ...patch }
}

function payload(entryOf: Entry): PagePayload {
  return {
    page: {
      格式版本: 1,
      名称: '页',
      模板: '模',
      图标: '',
      说明: '',
      条目: [entryOf]
    },
    template: {
      格式版本: 1,
      名称: '模',
      说明: '',
      单位: 'mm',
      块: [],
      表: {
        键: 't',
        行键列: '序号',
        列不固定: true,
        列: [],
        统一列宽: 120,
        行高: 22,
        显示表格线: true,
        内容对齐: '居中'
      }
    },
    blocks: [],
    columns: { e1: [column('payload列')] },
    widths: { e1: [80, 80] },
    orphans: [],
    problems: []
  }
}

function setup(draftOf: Entry, mode: 'view' | 'edit' = 'view') {
  const draft = ref<Entry | null>(draftOf)
  const modeRef = ref<'view' | 'edit'>(mode)
  const dirty = vi.fn()
  const layout = useTableLayout({
    pageName: () => '页',
    payload: () => payload(draftOf),
    draft: () => draft.value,
    mode: () => modeRef.value,
    markDirty: dirty
  })
  return { draft, modeRef, dirty, ...layout }
}

describe('useTableLayout', () => {
  it('查看态用 payload 算好的列，编辑态且列不固定时用草稿自己的列', () => {
    const withCols = entry({ 表列: [column('草稿列')] })
    const view = setup(withCols, 'view')
    expect(view.columns.value.map((item) => item.键)).toEqual(['payload列'])

    const edit = setup(withCols, 'edit')
    expect(edit.columns.value.map((item) => item.键)).toEqual(['草稿列'])
  })

  it('模板没开「列不固定」时，编辑态也还是用 payload 的列', () => {
    const s = setup(entry({ 表列: [column('草稿列')] }), 'edit')
    // 换掉模板：列不固定 = false
    const layout = useTableLayout({
      pageName: () => '页',
      payload: () => {
        const base = payload(entry({ 表列: [column('草稿列')] }))
        if (base.template?.表) base.template.表.列不固定 = false
        return base
      },
      draft: () => s.draft.value,
      mode: () => s.modeRef.value,
      markDirty: () => {}
    })
    expect(layout.columns.value.map((item) => item.键)).toEqual(['payload列'])
  })

  it('查看态用 payload 的宽度；编辑态算完之后用自己的', async () => {
    const s = setup(entry(), 'edit')
    expect(s.widths.value).toEqual([80, 80])
    await s.refreshDraftWidths()
    expect(s.widths.value).toEqual([11, 22])
    expect(entryWidths).toHaveBeenCalledTimes(1)
  })

  it('算列宽失败就退回 payload 那份（不能把表格弄空）', async () => {
    entryWidths.mockRejectedValueOnce(new Error('boom'))
    const s = setup(entry(), 'edit')
    await s.refreshDraftWidths()
    expect(s.widths.value).toEqual([80, 80])
  })

  it('查看态调重算直接清空，不去打 IPC', async () => {
    entryWidths.mockClear()
    const s = setup(entry(), 'view')
    await s.refreshDraftWidths()
    expect(entryWidths).not.toHaveBeenCalled()
    expect(s.widths.value).toEqual([80, 80])
  })

  it('草稿优先于模板：列宽 / 行高 / 对齐都有自己的一份', () => {
    const s = setup(entry({ 表列宽: 90, 表行高: 30, 表对齐: '居右' }))
    expect(s.colWidth.value).toBe(90)
    expect(s.rowHeight.value).toBe(30)
    expect(s.tableAlign.value).toBe('居右')
  })

  it('草稿没填就吃模板的默认值', () => {
    const s = setup(entry())
    expect(s.colWidth.value).toBe(120)
    expect(s.rowHeight.value).toBe(22)
    expect(s.tableAlign.value).toBe('居中')
    expect(s.showBorders.value).toBe(true)
    // 列宽自适应**默认开**：只有条目显式存了 false 才按固定列宽走
    expect(s.autoWidth.value).toBe(true)
    s.draft.value!.表自适应列宽 = false
    expect(s.autoWidth.value).toBe(false)
  })

  it('没有任何列 → 不出表格（canTable 为假）', () => {
    const s = setup(entry(), 'view')
    s.draft.value = null
    expect(s.canTable.value).toBe(false)
  })

  it('拨「合并相同」写进草稿的 table 里并标脏（跟着条目一起导出）', () => {
    const s = setup(entry(), 'edit')
    s.toggleMerge(false)
    expect(s.draft.value?.表?.合并相同).toBe(false)
    expect(s.mergeSame.value).toBe(false)
    expect(s.dirty).toHaveBeenCalled()
  })

  it('拨「列宽自适应」写进条目并当场重算列宽', async () => {
    entryWidths.mockClear()
    const s = setup(entry(), 'edit')
    s.toggleAutoWidth(true)
    expect(s.draft.value?.表自适应列宽).toBe(true)
    expect(s.autoWidth.value).toBe(true)
    await Promise.resolve()
    expect(entryWidths).toHaveBeenCalledTimes(1)
  })

  it('没有草稿时拨开关什么都不做', () => {
    const s = setup(entry())
    s.draft.value = null
    s.toggleMerge(false)
    s.toggleAutoWidth(true)
    expect(s.dirty).not.toHaveBeenCalled()
  })
})
