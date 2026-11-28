/**
 * 排版预览的挂载冒烟（`components/template/TemplatePreview.vue`）。
 *
 * 只验**接线**：拖拽的规则（此消彼长、同行判定、分行）都在
 * `blockWidth.test.ts` 里测过了，这里只钉三件事 ——
 *
 * 1. 预览能把 `blocks` 传给 `EntryForm`，且默认只读；
 * 2. `resizable` 能一路传到 `EntryField`（手柄真的画出来了）；
 * 3. `locked` 时不给手柄。
 *
 * 这三条编译期都查不出来：prop 名字拼错只是静默失效。
 */
import ElementPlus from 'element-plus'
import { mount } from '@vue/test-utils'
import { createPinia } from 'pinia'
import { afterEach, beforeAll, describe, expect, it, vi } from 'vitest'
import { nextTick } from 'vue'

import type { BlockDef } from '../src/api/pages'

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
async function mountPreview(blocks: BlockDef[], locked = false) {
  const wrapper = mount(TemplatePreview, {
    props: { modelValue: true, blocks, name: '测试模板', locked },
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
