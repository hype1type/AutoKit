/**
 * 「标签」块（`TagsField.vue`）。
 *
 * 守三件事：
 * 1. 空格（含全角空格）分隔 → 一个标签一个按钮；
 * 2. 点某个标签只复制**那一个**（不能连着前后空格一起复制）；
 * 3. 查看态也能点（复制是只读动作），但不给输入框。
 */
import ElementPlus from 'element-plus'
import { flushPromises, mount } from '@vue/test-utils'
import { afterEach, describe, expect, it, vi } from 'vitest'

const mocks = vi.hoisted(() => ({
  copyText: vi.fn(),
  toastOk: vi.fn(),
  toastError: vi.fn(),
  toast: vi.fn()
}))

vi.mock('../src/api/clipboard', () => ({ copyText: mocks.copyText }))
vi.mock('../src/ui/feedback', () => ({
  toastOk: mocks.toastOk,
  toastError: mocks.toastError,
  toast: mocks.toast
}))

import TagsField from '../src/components/pages/TagsField.vue'

let wrapper: ReturnType<typeof mount> | null = null

function mountIt(props: Record<string, unknown> = {}) {
  wrapper = mount(TagsField, {
    props: { value: 'A型 B型　加长', readonly: true, onChange: vi.fn(), ...props },
    global: { plugins: [ElementPlus] }
  })
  return wrapper
}

afterEach(() => {
  wrapper?.unmount()
  wrapper = null
  vi.clearAllMocks()
})

describe('标签块', () => {
  it('空格和全角空格都算分隔符', () => {
    const el = mountIt()
    const tags = el.findAll('.tag').map((tag) => tag.find('.text').text())
    expect(tags).toEqual(['A型', 'B型', '加长'])
  })

  it('点标签只复制这一条', async () => {
    mocks.copyText.mockResolvedValue(undefined)
    const el = mountIt()
    await el.findAll('.tag')[1]?.trigger('click')
    await flushPromises()
    expect(mocks.copyText).toHaveBeenCalledWith('B型')
    expect(mocks.toastOk).toHaveBeenCalledWith('已复制「B型」')
  })

  it('空值不给按钮，只给一个破折号', () => {
    const el = mountIt({ value: '   ' })
    expect(el.findAll('.tag')).toHaveLength(0)
    expect(el.find('.value').text()).toBe('—')
  })

  it('查看态没有输入框，编辑态有（且改值走 onChange）', async () => {
    const view = mountIt({ readonly: true })
    expect(view.find('.editor').exists()).toBe(false)

    const onChange = vi.fn()
    const edit = mountIt({ readonly: false, onChange })
    const input = edit.find('.editor input')
    expect(input.exists()).toBe(true)
    await input.setValue('A型 B型 C型')
    expect(onChange).toHaveBeenCalled()
    expect(String(onChange.mock.calls.at(-1)?.[0])).toContain('C型')
  })
})
