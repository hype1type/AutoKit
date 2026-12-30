/**
 * 默认字号滑块：Element Plus 的 change 事件回传的是「还没更新的 modelValue」，
 * 所以必须先在 update:model-value 里更新本地草稿，松手 change 时提交草稿值。
 * 这里直接模拟「拖到 16 再松手（change 仍带旧值 13）」，钉住不会把 13 又存回去。
 */
import ElementPlus, { ElSlider } from 'element-plus'
import { mount } from '@vue/test-utils'
import { describe, expect, it, vi } from 'vitest'

const mocks = vi.hoisted(() => ({
  setDefaultFontSize: vi.fn(),
  setPageFontSize: vi.fn(),
  resetFontSizes: vi.fn()
}))

vi.mock('../src/stores/app', () => ({
  useAppStore: () => ({
    fontSettings: { default: 13, pages: {} },
    setDefaultFontSize: mocks.setDefaultFontSize,
    setPageFontSize: mocks.setPageFontSize,
    resetFontSizes: mocks.resetFontSizes
  })
}))

const { default: FontSizeGroup } = await import('../src/components/settings/FontSizeGroup.vue')

describe('FontSizeGroup · 默认字号滑块', () => {
  it('拖动时数值跟着变，松手提交的是新字号而不是旧 modelValue', async () => {
    const wrapper = mount(FontSizeGroup, { global: { plugins: [ElementPlus] } })
    const slider = wrapper.findComponent(ElSlider)
    expect(slider.exists()).toBe(true)

    slider.vm.$emit('update:modelValue', 16)
    await wrapper.vm.$nextTick()
    expect(wrapper.find('.font-val').text()).toContain('16')

    // 模拟 Element Plus 松手时的 change：它带的是绑定进来的旧值 13
    slider.vm.$emit('change', 13)
    expect(mocks.setDefaultFontSize).toHaveBeenCalledWith(16)
  })

  it('数据模板的两个分区提供「跟随数据模板」选项', () => {
    const wrapper = mount(FontSizeGroup, { global: { plugins: [ElementPlus] } })
    const preview = wrapper.find('[data-page-key="template-preview"]')
    const inspector = wrapper.find('[data-page-key="template-inspector"]')
    expect(preview.exists()).toBe(true)
    expect(inspector.exists()).toBe(true)
    expect(preview.text()).toContain('数据模板 · 字段预览')
    expect(inspector.text()).toContain('数据模板 · 字段属性')
  })

  it('页面字号按页面分组展示，组内顺序与页面清单一致', () => {
    const wrapper = mount(FontSizeGroup, { global: { plugins: [ElementPlus] } })
    const groups = wrapper.findAll('.font-group')
    expect(groups.map((group) => group.attributes('data-group'))).toEqual([
      '数据工具',
      '汽车标准件',
      '电气',
      '其他'
    ])
    expect(groups.map((group) => group.findAll('[data-page-key]').length)).toEqual([6, 6, 9, 1])
    expect(groups[0].find('[data-page-key="page-entry"]').exists()).toBe(true)
  })
})