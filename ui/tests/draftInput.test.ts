/**
 * 受控输入框的「中间态」：`0.` / `1.` 不能被规范值顶回去。
 *
 * Element Plus 的 `el-input` 每次 input 后都会把 DOM 值重置成 `:model-value`；
 * 只要父组件顺手把输入解析成数字再格式化回来，小数点 / 分隔符就会当场消失，
 * `0.5` 变成 `05`、`12.5` 变成 `125`。这里钉住几个同源入口都改走 `DraftInput`。
 */
import { defineComponent, nextTick, ref } from 'vue'
import { mount } from '@vue/test-utils'
import ElementPlus from 'element-plus'
import { createPinia } from 'pinia'
import { afterEach, describe, expect, it } from 'vitest'

import DraftInput from '../src/components/common/DraftInput.vue'
import BlockEditDialog from '../src/components/template/BlockEditDialog.vue'
import EntryField from '../src/components/pages/EntryField.vue'
import PinTable from '../src/components/harness/PinTable.vue'
import TerminalEntryInspector from '../src/components/settings/TerminalEntryInspector.vue'
import type { PinRow } from '../src/api/harness'
import type { TerminalEntry } from '../src/api/terminal'
import type { BlockDef } from '../src/api/pages'
import type { EntryFieldApi } from '../src/components/pages/entryFieldApi'

afterEach(() => {
  document.body.innerHTML = ''
})

/**
 * 模拟真人逐字敲：每次只在**输入框当前剩下的值**后面接一个字，并等 Element Plus
 * 的 nextTick 重置跑完。不能一次性把 `0.5` 塞进去 —— 那样绕过「小数点被抹掉」。
 */
async function typeChars(input: HTMLInputElement, text: string, focus = true): Promise<void> {
  if (focus) {
    input.focus()
    input.dispatchEvent(new FocusEvent('focus'))
  }
  for (const ch of text) {
    input.value += ch
    input.dispatchEvent(new Event('input', { bubbles: true }))
    await nextTick()
    await nextTick()
  }
}

describe('DraftInput', () => {
  it('聚焦输入期间保留 `0.` 这类半截字，失焦才回到规范文本', async () => {
    const Host = defineComponent({
      components: { DraftInput },
      setup() {
        const ma = ref<number | null>(null)
        const canonical = () => (ma.value === null ? '' : String(ma.value / 1000))
        const onInput = (text: string) => {
          const trimmed = text.trim()
          if (!trimmed) {
            ma.value = null
            return
          }
          const n = Number(trimmed)
          if (Number.isFinite(n)) ma.value = Math.round(n * 1000)
        }
        return { canonical, onInput, ma }
      },
      template: `<DraftInput :model-value="canonical()" @update:model-value="onInput" />`
    })
    const wrapper = mount(Host, {
      global: { plugins: [ElementPlus] },
      attachTo: document.body
    })
    const input = wrapper.find('input').element as HTMLInputElement

    await typeChars(input, '0.5')
    expect(input.value).toBe('0.5')
    expect((wrapper.vm as unknown as { ma: number | null }).ma).toBe(500)

    // 失焦后回到规范文本
    input.value = ''
    input.dispatchEvent(new Event('input', { bubbles: true }))
    await nextTick()
    await typeChars(input, '1.')
    expect(input.value).toBe('1.')
    input.dispatchEvent(new FocusEvent('blur'))
    await nextTick()
    await nextTick()
    expect(input.value).toBe('1')
  })
})

describe('孔位表 · 额定电流（mA 换算）', () => {
  function pin(no: string): PinRow {
    return {
      no,
      state: '空置',
      signal: '',
      code: '',
      desc: '',
      descSrc: '',
      kind: '',
      dir: '',
      currentMa: null,
      wire: null,
      terminal: '',
      fuse: '',
      ground: '',
      remark: ''
    }
  }

  it('输入 0.5 时保留小数点，落盘值是 500 mA', async () => {
    const pins = [pin('1')]
    const wrapper = mount(PinTable, {
      props: { pins, cavities: 1 },
      global: { plugins: [ElementPlus] },
      attachTo: document.body
    })
    const input = wrapper.find('td.c-amp input').element as HTMLInputElement

    await typeChars(input, '0.5')
    expect(input.value).toBe('0.5')
    expect(pins[0].currentMa).toBe(500)
  })
})

describe('端子代号 · 线径', () => {
  it('输入 0.5 mm² 时不被 `0.` 的归一结果清空', async () => {
    const entry: TerminalEntry = {
      code: '15a',
      name: '',
      aliases: [],
      group: '',
      wire: null,
      kind: '',
      dir: '',
      note: ''
    }
    const wrapper = mount(TerminalEntryInspector, {
      props: { entry, pos: 0, total: 1 },
      global: { plugins: [ElementPlus] },
      attachTo: document.body
    })
    const label = wrapper.findAll('label.fld').find((item) => item.text().includes('线径'))!
    const input = label.find('input').element as HTMLInputElement

    await typeChars(input, '0.5')
    expect(input.value).toBe('0.5')
    expect(entry.wire).toBe(0.5)
  })
})

describe('数据页 · 数值块', () => {
  it('输入 12.5 时保留小数点，数值按 12.5 存', async () => {
    const state = ref<Record<string, unknown>>({ 电压: '' })
    const block: BlockDef = { 键: '电压', 显示名: '电压', 类型: '数值', 占宽: '半栏' } as BlockDef
    const api: EntryFieldApi = {
      textOf: (key) => {
        const raw = state.value[key]
        return raw === null || raw === undefined ? '' : String(raw)
      },
      setText: (key, text) => {
        state.value[key] = text
      },
      setNumber: (key, text) => {
        const trimmed = text.trim()
        if (!trimmed) {
          state.value[key] = ''
        } else {
          const n = Number(trimmed)
          state.value[key] = Number.isFinite(n) ? n : trimmed
        }
      },
      listOf: () => [],
      specialProps: () => ({}),
      addImage: () => undefined,
      pasteImageInto: () => undefined,
      removeImage: () => undefined
    } as EntryFieldApi

    const wrapper = mount(EntryField, {
      props: { block, readonly: false, thumbs: {}, api },
      global: { plugins: [ElementPlus] },
      attachTo: document.body
    })
    const input = wrapper.find('input').element as HTMLInputElement

    await typeChars(input, '12.5')
    expect(input.value).toBe('12.5')
    expect(state.value['电压']).toBe(12.5)
  })
})

describe('模板弹窗 · 顿号分隔的列表输入', () => {
  it('表格块初始列：敲下顿号不会被立刻吞掉，能接着写下一列', async () => {
    const block = {
      键: 'tbl01',
      显示名: '明细表',
      类型: '表格',
      分组: '',
      占宽: '整栏',
      必填: false,
      单位: '',
      选项: ['序号', '项目'],
      说明: '',
      对齐: '居左',
      字号: '正常',
      加粗: false
    } as BlockDef
    const wrapper = mount(BlockEditDialog, {
      props: {
        modelValue: true,
        block,
        takenKeys: [],
        kinds: ['表格'],
        candidates: [],
        scripts: [],
        scriptsLoading: false,
        macros: [],
        macrosLoading: false
      },
      global: { plugins: [ElementPlus, createPinia()] },
      attachTo: document.body
    })
    await nextTick()
    await nextTick()
    const input = document.body.querySelector('input[placeholder^="顿号分隔"]') as HTMLInputElement
    expect(input).toBeTruthy()

    // jsdom 里 Dialog 的焦点陷阱会把「不可见」的输入框焦点挪回弹窗本身，
    // 这里不调用 focus()，直接模拟逐字输入事件。
    await typeChars(input, '、备注', false)
    expect(input.value).toBe('序号、项目、备注')

    const confirm = [...document.body.querySelectorAll('.el-dialog__footer button')].find((btn) =>
      btn.textContent?.includes('确定')
    ) as HTMLButtonElement
    confirm.click()
    await nextTick()
    const saved = wrapper.emitted('confirm')?.[0]?.[0] as BlockDef
    expect(saved.选项).toEqual(['序号', '项目', '备注'])
    wrapper.unmount()
  })
})
