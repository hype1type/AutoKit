/**
 * 排版预览的挂载冒烟（`components/template/TemplatePreview.vue`）。
 *
 * 只验**接线**：拖拽的规则（此消彼长、同行判定、分行）都在
 * `blockWidth.test.ts` 里测过了，这里只钉这些事 ——
 *
 * 1. 排版预览与「导出 PDF」共用 `PrintSheet`（同一张方案 D 技术数据单纸面）；
 * 2. 预览能把 `blocks` / 模板表传进去，且默认只读（字段值显示「—」）；
 * 3. `resizable` 能一路传到纸面（手柄真的画出来了）；
 * 4. `locked` 时不给手柄。
 *
 * 这几条编译期都查不出来：prop 名字拼错只是静默失效。
 */
import ElementPlus from 'element-plus'
import { mount } from '@vue/test-utils'
import { createPinia } from 'pinia'
import { afterEach, beforeAll, describe, expect, it, vi } from 'vitest'
import { nextTick } from 'vue'

import type { BlockDef, TableDef } from '../src/api/pages'

// `EntryForm` 挂载时会去列脚本 / 宏目录，这里一律挡掉
vi.mock('../src/api/uiExtra', () => ({ scriptList: vi.fn(async () => []) }))
vi.mock('../src/api/catia', () => ({ catiaMacroList: vi.fn(async () => []) }))

const { default: TemplatePreview } = await import('../src/components/template/TemplatePreview.vue')

beforeAll(() => {
  globalThis.ResizeObserver = class {
    observe() {}
    unobserve() {}
    disconnect() {}
  } as unknown as typeof ResizeObserver
})

afterEach(() => {
  document.body.innerHTML = ''
})

function block(键: string, 占宽: string): BlockDef {
  return {
    键,
    显示名: 键,
    类型: '文字',
    分组: '',
    占宽,
    必填: false,
    单位: '',
    选项: [],
    说明: '',
    对齐: '居左',
    字号: '正常'
  }
}

/**
 * 挂一份预览。`el-dialog` 的内容是挂载后一拍才渲染的（它内部有 transition +
 * 首次打开才创建），所以这里必须等一拍 —— 不等的话所有 DOM 查询都是空的，
 * 「一个手柄都没有」那条会**假绿**（见 AGENTS §5.5）。
 */
async function mountPreview(blocks: BlockDef[], locked = false, table: TableDef | null = null) {
  const wrapper = mount(TemplatePreview, {
    props: { modelValue: true, blocks, table, name: '测试模板', locked },
    global: { plugins: [ElementPlus, createPinia()] },
    attachTo: document.body
  })
  await nextTick()
  await nextTick()
  return wrapper
}

/** 手柄都在弹窗里（el-dialog 会 teleport 到 body）。 */
const resizers = () => document.body.querySelectorAll('.resizer')
/** 画出来的块（`EntryField` 根元素带 `data-block`）。 */
const fields = () => [...document.body.querySelectorAll<HTMLElement>('[data-block]')]

describe('TemplatePreview', () => {
  it('和导出 PDF 共用 PrintSheet（方案 D 纸面），不是模板工作区的预览纸', async () => {
    await mountPreview([block('a', '半栏'), block('b', '半栏')])
    expect(document.body.querySelector('.print-overlay.pp-embed .sheet[data-scheme="D"]')).not.toBeNull()
    expect(document.body.querySelector('.sheet .head h1')?.textContent).toContain('测试模板')
    // 模板工作区那张编辑预览纸不应再出现
    expect(document.body.querySelector('.dw-paper.form-sheet')).toBeNull()
  })

  it('空条目只读渲染：字段与「—」占位都在，但不出输入框', async () => {
    await mountPreview([block('a', '半栏')])
    expect(fields()).toHaveLength(1)
    expect(fields()[0].textContent).toContain('—')
    expect(document.body.querySelector('.sheet input, .sheet textarea, .sheet .el-select')).toBeNull()
  })

  it('模板级的表按 PDF 的表格渲染出来', async () => {
    const table: TableDef = {
      键: 't',
      行键列: 'a',
      列不固定: false,
      统一列宽: 0,
      行高: 0,
      列: [
        { 键: 'a', 表头: ['名称'], 单位: '', 类型: '文字', 对齐: '居左', 宽度: 0 },
        { 键: 'b', 表头: ['数量'], 单位: '个', 类型: '数值', 对齐: '居右', 宽度: 0 }
      ]
    }
    await mountPreview([block('a', '整栏')], false, table)
    expect(document.body.querySelector('.sheet .tbl')).not.toBeNull()
    expect(document.body.querySelector('.sheet .tbl thead')?.textContent).toContain('名称')
    expect(document.body.querySelectorAll('.sheet .tbl tbody tr')).toHaveLength(2)
  })

  it('两个半栏块：只有前一块右边有手柄（后一块没有下一块）', async () => {
    await mountPreview([block('a', '半栏'), block('b', '半栏')])
    // 先确认真画出来了，再数手柄 —— 否则「0 个手柄」也可能是「什么都没画」的假绿
    expect(fields()).toHaveLength(2)
    expect(resizers()).toHaveLength(1)
  })

  it('整栏块自己占满一行，右边不给手柄', async () => {
    await mountPreview([block('a', '整栏'), block('b', '整栏')])
    expect(fields()).toHaveLength(2)
    // 两块各自独占一行，右边的"下一块"都在下一行 —— 不算相邻
    expect(resizers()).toHaveLength(0)
  })

  it('半栏 + 半栏 + 半栏：第一、三块是行尾，第二块不是', async () => {
    await mountPreview([block('a', '半栏'), block('b', '半栏'), block('c', '半栏')])
    expect(fields()).toHaveLength(3)
    // a 有下一块(b) → 手柄；b 的下一块(c) 在下一行 → 不给；c 是最后一块 → 不给
    expect(resizers()).toHaveLength(1)
  })

  it('锁定时一个手柄都不给', async () => {
    await mountPreview([block('a', '半栏'), block('b', '半栏')], true)
    expect(fields()).toHaveLength(2)
    expect(resizers()).toHaveLength(0)
  })

  it('块按 12 栏栅格渲染（span 写在行内样式里）', async () => {
    await mountPreview([block('a', '半栏'), block('b', '8栏')])
    expect(fields().map((el) => el.style.gridColumn)).toEqual(['span 6', 'span 8'])
  })

  it('全是分隔线时给空态，不去画表单', async () => {
    const divider: BlockDef = { ...block('线', '整栏'), 类型: '分隔线' }
    await mountPreview([divider])
    expect(fields()).toHaveLength(0)
    expect(resizers()).toHaveLength(0)
    expect(document.body.querySelector('.el-empty')).not.toBeNull()
  })
})