/**
 * 打印纸面（`PrintSheet.vue`）。
 *
 * 组件本身只画「页头 / 条目标题 / 表格」三样，块交给 `EntryForm` 的只读态。
 * 守的是纸面上一眼能看出来的错：序号从 1 开始、表头带单位、列宽是百分比、
 * 全部块被隐藏时给空态、单条导出时不写「共 N 条」。
 * 隐藏哪些块由 `ui/printSheet.ts` 算好（用例在 `printSheet.test.ts`）。
 *
 * `EntryForm` 用 stub 替掉：这里验的是「传下去的块已经筛过 / 只读」，不是块怎么画
 * （那条链在 `blockKinds` 与各 Field 的用例里）。
 */
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'

import { mount } from '@vue/test-utils'
import { describe, expect, it } from 'vitest'

import PrintSheet from '../src/components/pages/PrintSheet.vue'
import type { PrintSheet as Sheet } from '../src/ui/printSheet'
import type { Entry } from '../src/api/pages'

const entry = (id: string, 标题: string): Entry => ({ id, 标题, 块: {}, 更新时间: '' }) as Entry

function sheet(overrides: Partial<Sheet> = {}): Sheet {
  return {
    pageTitle: '门总成检查表',
    note: '',
    templateName: '检查表模板',
    time: '2026/11/27 17:40',
    blocks: [],
    totalBlocks: 0,
    entries: [{ entry: entry('e1', '门锁'), title: '门锁', table: null }],
    single: false,
    ...overrides
  }
}

function mountIt(props: Sheet) {
  return mount(PrintSheet, {
    props: { sheet: props, pageName: '门总成' },
    global: {
      stubs: {
        // stub 没有 name，props 打到 DOM 属性上取（比 findComponent 稳）
        EntryForm: {
          props: ['pageName', 'entry', 'blocks', 'orphans', 'readonly', 'sectioned'],
          template:
            '<div class="stub-form" :data-readonly="String(readonly)" :data-sectioned="String(sectioned)" :data-keys="(blocks || []).map((b) => b.键).join(\',\')" />'
        }
      }
    }
  })
}

describe('PrintSheet', () => {
  it('页头写页名、模板、导出时间、条数', () => {
    const wrapper = mountIt(sheet())
    const head = wrapper.find('.head').text()
    expect(head).toContain('门总成检查表')
    expect(head).toContain('检查表模板')
    expect(head).toContain('2026/11/27 17:40')
    expect(head).toContain('共 1 条')
  })

  it('只导一条时不写「共 N 条」', () => {
    const wrapper = mountIt(sheet({ single: true }))
    expect(wrapper.find('.head').text()).not.toContain('共')
  })

  it('条目带序号，从 1 开始', () => {
    const wrapper = mountIt(
      sheet({
        entries: [
          { entry: entry('e1', '门锁'), title: '门锁', table: null },
          { entry: entry('e2', '门铰链'), title: '门铰链', table: null }
        ]
      })
    )
    const titles = wrapper.findAll('.entry h2 .no').map((node) => node.text())
    expect(titles).toEqual(['1', '2'])
    expect(wrapper.findAll('.entry h2 .name').map((node) => node.text())).toEqual(['门锁', '门铰链'])
  })

  it('没标题的条目退到 id 时也不出错（标题由 printSheet 兜）', () => {
    const wrapper = mountIt(
      sheet({ entries: [{ entry: entry('e9', ''), title: 'e9', table: null }] })
    )
    expect(wrapper.find('.entry h2 .name').text()).toBe('e9')
  })

  it('块以只读方式交给 EntryForm，并且已经是筛过的', () => {
    const wrapper = mountIt(
      sheet({ blocks: [{ 键: 'a', 类型: '文字', 显示名: 'A' }] as Sheet['blocks'] })
    )
    const form = wrapper.find('.stub-form')
    expect(form.attributes('data-readonly')).toBe('true')
    expect(form.attributes('data-keys')).toBe('a')
  })

  it('纸面按方案 D 排：根节点带 data-scheme="D"，EntryForm 开启分节', () => {
    const wrapper = mountIt(sheet())
    expect(wrapper.find('.sheet').attributes('data-scheme')).toBe('D')
    expect(wrapper.find('.stub-form').attributes('data-sectioned')).toBe('true')
  })

  it('表格：列宽是百分比、表头带单位、单元格按列对齐', () => {
    const wrapper = mountIt(
      sheet({
        entries: [
          {
            entry: entry('e1', '门锁'),
            title: '门锁',
            table: {
              columns: [
                { key: 'a', label: '名称', unit: '', align: 'left', width: 40 },
                { key: 'b', label: '数量', unit: '个', align: 'right', width: 60 }
              ],
              rows: [['螺栓', '2']]
            }
          }
        ]
      })
    )
    const cols = wrapper.findAll('.tbl col')
    expect(cols.map((col) => col.attributes('style'))).toEqual([
      'width: 40%;',
      'width: 60%;'
    ])
    const heads = wrapper.findAll('.tbl th')
    expect(heads[1].text()).toBe('数量（个）')
    expect(heads[1].attributes('style')).toContain('text-align: right')
    const cells = wrapper.findAll('.tbl tbody td')
    expect(cells.map((cell) => cell.text())).toEqual(['螺栓', '2'])
    expect(cells[1].attributes('style')).toContain('text-align: right')
  })

  it('没有表格数据就不画表（空白表只有一圈框）', () => {
    const wrapper = mountIt(sheet())
    expect(wrapper.find('.tbl').exists()).toBe(false)
  })

  it('一页没有条目时说一句，而不是留一张白纸', () => {
    const wrapper = mountIt(sheet({ entries: [] }))
    expect(wrapper.find('.empty').text()).toContain('还没有条目')
  })

  it('块全被隐藏且没有表格时，纸面给一句空态，不再画空条目', () => {
    const wrapper = mountIt(sheet({ blocks: [], totalBlocks: 2 }))
    expect(wrapper.find('.empty').text()).toContain('没有可上纸的块')
    expect(wrapper.find('.entry').exists()).toBe(false)
  })

  it('块全隐藏但还有页面表格时，纸面照样画表和条目', () => {
    const wrapper = mountIt(
      sheet({
        blocks: [],
        entries: [
          {
            entry: entry('e1', '门锁'),
            title: '门锁',
            table: {
              columns: [{ key: 'a', label: '名称', unit: '', align: 'left', width: 100 }],
              rows: [['螺栓']]
            }
          }
        ]
      })
    )
    expect(wrapper.find('.empty').exists()).toBe(false)
    expect(wrapper.find('.tbl').exists()).toBe(true)
  })

  it('页说明有才显示', () => {
    expect(mountIt(sheet({ note: '含左右两侧' })).find('.note').text()).toBe('含左右两侧')
    expect(mountIt(sheet()).find('.note').exists()).toBe(false)
  })
})

/**
 * 打印样式的源码护栏。
 *
 * 这两条一漏，PDF 就不是「少一点样式」而是**多出来一堆东西**：
 * 不藏 `#app` → 标题栏、侧栏、工具栏全打进纸里；不藏按钮 → 每个块上的
 * 「结构 / 汇总」「复制」「打开链接」排成一片灰框。样式错了用例不会红，
 * 只有拿到 PDF 的人看得出来，所以在这里钉一下。
 */
describe('PrintSheet 的打印样式', () => {
  it('必须藏掉应用外壳、侧边栏、纸面信息条和按钮', () => {
    const src = readFileSync(
      resolve(process.cwd(), 'src/components/pages/PrintSheet.vue'),
      'utf8'
    )
    expect(src).toContain('@media print')
    expect(src).toContain('#app')
    expect(src).toContain('.print-overlay button')
    // 新增的左侧大纲、纸面顶部信息条和收起后的悬浮按钮都是屏幕外壳，不许进 PDF
    expect(src).toContain('.print-side,')
    expect(src).toContain('.print-stage-meta,')
    expect(src).toContain('.print-side-fab')
    // 附件块的文件名是 button，藏操作按钮时不能把它一起藏掉
    expect(src).toContain('.attach button.name')
  })

  it('BOM 块在纸面上整行宽、允许按行跨页（避免整块被推到下一页留白）', () => {
    const css = readFileSync(
      resolve(process.cwd(), 'src/styles/data-sheet-d.css'),
      'utf8'
    )
    expect(css).toContain('.field[data-kind="BOM清单"]')
    expect(css).toContain('grid-column: 1 / -1 !important')
    expect(css).toContain('break-inside: auto')
    expect(css).toContain('overflow: visible !important')
  })

  it('BOM 标签下拉列在纸面上收进纸宽，且只留已选标签（预览与导出同一套）', () => {
    const css = readFileSync(
      resolve(process.cwd(), 'src/styles/data-sheet-d.css'),
      'utf8'
    )
    // 界面的 has-tag 表格是 850px，纸面必须覆盖列宽并去掉最小宽度，否则右侧标签列顶出纸边
    expect(css).toContain('.bom .tree.has-tag .trow')
    expect(css).toMatch(/\.tree\.has-tag \.trow\s*\{[^}]*min-width:\s*0/s)
    // 下拉箭头 / 移除 / 添加提示不上纸，避免预览里看着像还在等用户点
    expect(css).toContain('.tag-trigger .chevron')
    expect(css).toContain('.tag-trigger .placeholder')
  })
})
