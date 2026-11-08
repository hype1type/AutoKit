/**
 * 零件名旁边的「产品」按钮（`KbProductButton.vue`）。
 *
 * 只有两条重要约定，都是「点了没反应」的来源：
 *  * 取图要按**零件编号**（归一在后端，`Q11000` → 品种 `Q110`），前端不许自己猜；
 *  * 一张图都没有时要说清楚，而不是弹一个空白大图框。
 */
import ElementPlus from 'element-plus'
import { flushPromises, mount } from '@vue/test-utils'
import { beforeEach, describe, expect, it, vi } from 'vitest'

const mocks = vi.hoisted(() => ({
  partImages: vi.fn(),
  toast: vi.fn(),
  toastError: vi.fn()
}))

vi.mock('../src/api/image', () => ({ partImages: mocks.partImages }))
vi.mock('../src/ui/feedback', () => ({ toast: mocks.toast, toastError: mocks.toastError }))

import KbProductButton from '../src/components/pages/KbProductButton.vue'

/** 大图框在 jsdom 里画不了（要 createImageBitmap / createObjectURL），这里只看它收到了什么。 */
const PreviewStub = {
  name: 'PreviewDialog',
  props: ['modelValue', 'paths', 'start', 'title'],
  template: '<div class="preview-stub" />'
}

function mountIt(code = 'Q11000') {
  return mount(KbProductButton, {
    props: { code },
    global: { plugins: [ElementPlus], stubs: { PreviewDialog: PreviewStub } },
    attachTo: document.body
  })
}

function bundle(slots: { slot: string; path: string | null }[]) {
  return { code: 'Q110', slots: slots.map((s) => ({ ...s, owner: null, bytes: 1, rotation: 0, note: '', page: 1 })) }
}

beforeEach(() => {
  mocks.partImages.mockReset()
  mocks.toast.mockReset()
  mocks.toastError.mockReset()
})

describe('KbProductButton', () => {
  it('按零件编号取图，把非空的几张交给大图框', async () => {
    mocks.partImages.mockResolvedValue(
      bundle([
        { slot: '标准件', path: 'D:/CarRe/data/specs/images/Q110/a.png' },
        { slot: '产品', path: null },
        { slot: '规格', path: 'D:/CarRe/data/specs/images/Q110/b.png' }
      ])
    )
    const wrapper = mountIt()
    await wrapper.find('button').trigger('click')
    await flushPromises()

    expect(mocks.partImages).toHaveBeenCalledWith('Q11000')
    const preview = wrapper.findComponent(PreviewStub)
    expect(preview.props('paths')).toEqual([
      'D:/CarRe/data/specs/images/Q110/a.png',
      'D:/CarRe/data/specs/images/Q110/b.png'
    ])
    expect(preview.props('modelValue')).toBe(true)
  })

  it('三栏都没图：说明白，不弹空框', async () => {
    mocks.partImages.mockResolvedValue(bundle([{ slot: '标准件', path: null }]))
    const wrapper = mountIt()
    await wrapper.find('button').trigger('click')
    await flushPromises()

    expect(mocks.toast).toHaveBeenCalled()
    expect(String(mocks.toast.mock.calls[0][0])).toContain('还没挂图')
    expect(wrapper.findComponent(PreviewStub).props('modelValue')).toBe(false)
  })

  it('读图失败时报错，界面不崩', async () => {
    mocks.partImages.mockRejectedValue('后端没起')
    const wrapper = mountIt()
    await wrapper.find('button').trigger('click')
    await flushPromises()

    expect(mocks.toastError).toHaveBeenCalled()
    expect(wrapper.findComponent(PreviewStub).props('modelValue')).toBe(false)
  })

  it('没有编号时按钮整个不画（不占位置）', () => {
    const wrapper = mountIt('')
    expect(wrapper.find('button').exists()).toBe(false)
  })
})
