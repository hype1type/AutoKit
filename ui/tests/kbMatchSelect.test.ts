/**
 * 「匹配」下拉（`KbMatchSelect.vue`）。
 *
 * 这个组件只有一条重要约定：**存的时候带的是编号**，不是零件名 ——
 * 存错了，同页另一个零件的指定就会被覆盖，而且「按编号记住」这件事就没意义了。
 */
import ElementPlus from 'element-plus'
import { flushPromises, mount } from '@vue/test-utils'
import { beforeEach, describe, expect, it, vi } from 'vitest'

const mocks = vi.hoisted(() => ({
  checkMatchParam: vi.fn(),
  checkSetMatchParam: vi.fn(),
  toastError: vi.fn()
}))

vi.mock('../src/api/checks', () => ({
  checkMatchParam: mocks.checkMatchParam,
  checkSetMatchParam: mocks.checkSetMatchParam
}))
vi.mock('../src/ui/feedback', () => ({ toastError: mocks.toastError }))

import KbMatchSelect from '../src/components/pages/KbMatchSelect.vue'

const params = { 零件编号: 'Q32005', D: '6', 规格: 'M6', 材料: '钢' }

function mountIt(code = 'Q32005') {
  return mount(KbMatchSelect, {
    props: { code, params },
    global: { plugins: [ElementPlus] },
    attachTo: document.body
  })
}

beforeEach(() => {
  mocks.checkMatchParam.mockResolvedValue('')
  mocks.checkSetMatchParam.mockResolvedValue('规格')
})

describe('KbMatchSelect', () => {
  it('按编号读回上次的指定；没有参数时整个下拉不出现', async () => {
    mocks.checkMatchParam.mockResolvedValue('D')
    const wrapper = mountIt()
    await flushPromises()

    expect(mocks.checkMatchParam).toHaveBeenCalledWith('Q32005')
    // 下拉只有一条（参数选项在下拉展开时才渲染），显示的是读回来的那个参数
    expect(wrapper.findAll('.el-select__wrapper')).toHaveLength(1)
    expect(wrapper.text()).toContain('匹配')
    expect(wrapper.text()).toContain('D')

    const empty = mount(KbMatchSelect, {
      props: { code: 'Q32005', params: {} },
      global: { plugins: [ElementPlus] },
    attachTo: document.body
    })
    await flushPromises()
    expect(empty.find('.match-row').exists()).toBe(false)
  })

  it('换编号会重新读（不是沿用上一个编号的选择）', async () => {
    const wrapper = mountIt()
    await flushPromises()
    mocks.checkMatchParam.mockResolvedValue('规格')

    await wrapper.setProps({ code: 'Q32105', params })
    await flushPromises()

    expect(mocks.checkMatchParam).toHaveBeenLastCalledWith('Q32105')
  })

  it('选完之后用**编号**存，并通知父级重算', async () => {
    const wrapper = mountIt()
    await flushPromises()

    // 直接调组件上的选择处理（el-select 的展开再点选项在 jsdom 里不稳）
    await (wrapper.vm as unknown as { pick: (value: string) => Promise<void> }).pick('规格')
    await flushPromises()

    expect(mocks.checkSetMatchParam).toHaveBeenCalledWith('Q32005', '规格')
    expect(wrapper.emitted('changed')?.[0]).toEqual(['规格'])
  })

  it('存不下时报错，但界面不崩', async () => {
    mocks.checkSetMatchParam.mockRejectedValue('编号不能为空')
    const wrapper = mountIt()
    await flushPromises()

    await (wrapper.vm as unknown as { pick: (value: string) => Promise<void> }).pick('规格')
    await flushPromises()

    expect(mocks.toastError).toHaveBeenCalled()
    expect(wrapper.emitted('changed')).toBeUndefined()
  })
})
