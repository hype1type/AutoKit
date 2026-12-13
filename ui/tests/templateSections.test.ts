/**
 * 拆分后的两个区块组件（`components/template/BlockSection.vue` / `TableSection.vue`）
 * 的挂载冒烟。
 *
 * 拆分最大的风险不是逻辑（逻辑已经由 `templateForms` / `rowDrag` 的用例钉住），
 * 而是**接线**：props 名字、事件名、v-model 对不上，编译期查不出来，运行时才炸。
 * 所以这里挂真的 Element Plus，只验「能渲染、点的东西能冒出正确的事件」。
 */
import ElementPlus from 'element-plus'
import { mount, type DOMWrapper } from '@vue/test-utils'
import { createPinia } from 'pinia'
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { afterEach, beforeAll, describe, expect, it, vi } from 'vitest'
import { nextTick, reactive } from 'vue'

import type { BlockDef, TableDef } from '../src/api/pages'

const mocks = vi.hoisted(() => ({ confirmAction: vi.fn() }))

vi.mock('../src/ui/feedback', () => ({
  confirmAction: mocks.confirmAction,
  toastError: vi.fn(),
  toastOk: vi.fn(),
  promptText: vi.fn()
}))

const { default: BlockSection } = await import('../src/components/template/BlockSection.vue')
const { default: TableSection } = await import('../src/components/template/TableSection.vue')

beforeAll(() => {
  // Element Plus 的表格用 ResizeObserver 量列宽，jsdom 没有这个 API
  globalThis.ResizeObserver = class {
    observe() {}
    unobserve() {}
    disconnect() {}
  } as unknown as typeof ResizeObserver
})

afterEach(() => {
  mocks.confirmAction.mockReset()
  document.body.innerHTML = ''
})

function block(键: string, 显示名 = 键): BlockDef {
  return {
    键,
    显示名,
    类型: '文字',
    分组: '',
    占宽: '半栏',
    必填: false,
    单位: '',
    选项: [],
    说明: '',
    对齐: '居左',
    字号: '正常'
  }
}

function table(): TableDef {
  return {
    键: '尺寸',
    行键列: '',
    列不固定: false,
    列: [{ 键: '规格', 表头: ['规格'], 单位: '', 类型: '文字', 对齐: '', 宽度: 0 }],
    统一列宽: 0,
    行高: 0,
    显示表格线: true,
    内容对齐: '居中',
    整栏: false
  }
}

function mountBlocks(patch: Record<string, unknown> = {}) {
  return mount(BlockSection, {
    props: {
      blocks: [block('规格'), block('材料')],
      locked: false,
      kinds: ['文字', '长文本', '下拉'],
      scripts: [],
      scriptsLoading: false,
      macros: [],
      macrosLoading: false,
      ...patch
    },
    global: { plugins: [ElementPlus, createPinia()] },
    attachTo: document.body
  })
}

describe('BlockSection', () => {
  it('列出每个块，标题带数量', async () => {
    const wrapper = mountBlocks()
    await vi.waitFor(() => {
      expect(wrapper.text()).toContain('块（表单字段）2')
      expect(wrapper.text()).toContain('规格')
      expect(wrapper.text()).toContain('材料')
    })
  })

  it('锁定模板时「加块」不可点', async () => {
    const wrapper = mountBlocks({ locked: true })
    await nextTick()
    const button = wrapper.findAll('button').find((item) => item.text().includes('加块'))
    expect(button?.attributes('disabled')).toBeDefined()
  })

  it('点「加块」打开弹窗，确定后冒 add 事件', async () => {
    const wrapper = mountBlocks()
    const button = wrapper.findAll('button').find((item) => item.text().includes('加块'))
    await button?.trigger('click')
    // 已有两个块，新块的键按类型编码起（文字 → txt01），显示名按类型填「文字」
    await vi.waitFor(() => {
      // 弹窗里第一个输入框是「显示名」，第二个才是「键」
      const inputs = document.body.querySelectorAll<HTMLInputElement>('.el-dialog input')
      expect(inputs[0]?.value).toBe('文字')
      expect(inputs[1]?.value).toBe('txt01')
    })

    const confirm = Array.from(document.body.querySelectorAll('button')).find(
      (item) => item.textContent?.trim() === '确定'
    )
    confirm?.click()
    await wrapper.vm.$nextTick()

    const added = wrapper.emitted('add')
    expect(added).toBeTruthy()
    expect((added?.[0]?.[0] as BlockDef).键).toBe('txt01')
    expect((added?.[0]?.[0] as BlockDef).显示名).toBe('文字')
    expect(wrapper.emitted('changed')).toBeTruthy()
  })

  it('删块要确认，确认后才冒 remove', async () => {
    const wrapper = mountBlocks()
    mocks.confirmAction.mockResolvedValue(true)

    let removeButton: DOMWrapper<Element> | undefined
    await vi.waitFor(() => {
      removeButton = wrapper.findAll('button').find((item) => item.text() === '×')
      expect(removeButton).toBeTruthy()
    })
    await removeButton?.trigger('click')

    expect(mocks.confirmAction).toHaveBeenCalled()
    expect(wrapper.emitted('remove')?.[0]).toEqual([0])
    expect(wrapper.emitted('changed')).toBeTruthy()
  })

  it('删块时点取消什么都不发', async () => {
    const wrapper = mountBlocks()
    mocks.confirmAction.mockResolvedValue(false)

    let removeButton: DOMWrapper<Element> | undefined
    await vi.waitFor(() => {
      removeButton = wrapper.findAll('button').find((item) => item.text() === '×')
      expect(removeButton).toBeTruthy()
    })
    await removeButton?.trigger('click')

    expect(wrapper.emitted('remove')).toBeFalsy()
    expect(wrapper.emitted('changed')).toBeFalsy()
  })
})

describe('TableSection', () => {
  function mountTable(patch: Record<string, unknown> = {}) {
    return mount(TableSection, {
      props: { table: null, locked: false, ...patch },
      global: { plugins: [ElementPlus, createPinia()] },
      attachTo: document.body
    })
  }

  it('没有表时给提示和「加一张表」，点了冒 create', async () => {
    const wrapper = mountTable()
    expect(wrapper.text()).toContain('这个模板没有表')

    const button = wrapper.findAll('button').find((item) => item.text().includes('加一张表'))
    await button?.trigger('click')

    expect(wrapper.emitted('create')).toBeTruthy()
  })

  it('有表时列出列，「去掉表」确认后冒 remove', async () => {
    const wrapper = mountTable({ table: table() })
    mocks.confirmAction.mockResolvedValue(true)

    await vi.waitFor(() => {
      expect(wrapper.text()).toContain('列 1')
      expect(wrapper.text()).toContain('规格')
    })

    const button = wrapper.findAll('button').find((item) => item.text().includes('去掉表'))
    await button?.trigger('click')

    expect(wrapper.emitted('remove')).toBeTruthy()
  })

  it('改表名是就地写回父给的那个对象（整页靠 dirty 快照判断有没有改动）', async () => {
    const target = reactive(table())
    const wrapper = mountTable({ table: target })
    await nextTick()

    const nameInput = wrapper.findAll('input')[0]
    await nameInput?.setValue('新表名')

    expect(target.键).toBe('新表名')
  })

  it('点「加列」打开弹窗，确定后冒 add-column，表头跟着键走', async () => {
    const wrapper = mountTable({ table: table() })
    await nextTick()

    const button = wrapper.findAll('button').find((item) => item.text().includes('加列'))
    await button?.trigger('click')
    await nextTick()

    const input = document.body.querySelector<HTMLInputElement>('.el-dialog input')
    expect(input?.value).toBe('新列')

    const confirm = Array.from(document.body.querySelectorAll('button')).find(
      (item) => item.textContent?.trim() === '确定'
    )
    confirm?.click()
    await wrapper.vm.$nextTick()

    const added = wrapper.emitted('add-column')?.[0]?.[0] as { 键: string; 表头: string[] }
    expect(added.键).toBe('新列')
    expect(added.表头).toEqual(['新列'])
  })
})

/**
 * 源码护栏：块列表里那个「占宽」控件必须拦住点击冒泡。
 *
 * 它长在 `el-table` 的行里，而 `row-click` 会打开块编辑弹窗。少一个 `.stop`，
 * 用户点一下格子就弹一次窗，宽度还没改完窗口就盖上来了。
 * （原来是 `el-input-number` 的 +/-，现在换成 12 格条，规则不变。）
 *
 * 这条只能用源码断言守：jsdom 里 `el-table` 的 row-click 走的是真实事件委托，
 * 组件测试里点了不一定触发，绿了也不代表真机上没问题（AGENTS §5.5）。
 */
describe('块列表的交互护栏', () => {
  it('「占宽」格子带 @click.stop', () => {
    const source = readFileSync(resolve('src/components/template/BlockSection.vue'), 'utf8')
    const start = source.indexOf('<span class="wbar"')
    expect(start).toBeGreaterThan(-1)
    const tag = source.slice(start, source.indexOf('>', start))
    expect(tag).toContain('@click.stop')

    const cell = source.indexOf('class="wcell"')
    expect(cell).toBeGreaterThan(-1)
    expect(source.slice(cell, source.indexOf('/>', cell))).toContain('@click.stop')
  })
})
