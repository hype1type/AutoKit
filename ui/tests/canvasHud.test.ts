/**
 * 图片 HUD 条的接线冒烟（§5.4：只验 props / 事件 / 插槽）。
 *
 * 五个按钮五条事件，名字对不上编译期查不出来 —— 表现是「点了没反应」，
 * 而这排按钮又小又密，最容易漏。
 */
import ElementPlus from 'element-plus'
import { mount } from '@vue/test-utils'
import { describe, expect, it } from 'vitest'

const { default: CanvasHud } = await import('../src/components/image/CanvasHud.vue')

function mountHud(patch: Record<string, unknown> = {}) {
  return mount(CanvasHud as never, {
    props: {
      title: '标准件',
      zoom: '78%',
      readout: 'x 120  y 340',
      hasImage: true,
      cropMode: false,
      ...patch
    } as never,
    global: { plugins: [ElementPlus] }
  })
}

describe('CanvasHud', () => {
  it('标题 / 缩放 / 读数都显示出来', () => {
    const text = mountHud().text()
    expect(text).toContain('标准件')
    expect(text).toContain('78%')
    expect(text).toContain('x 120  y 340')
  })

  it('没有读数时不占位', () => {
    expect(mountHud({ readout: '' }).find('.readout').exists()).toBe(false)
  })

  it('没图时旋转 / 适应 / 1:1 全禁用（灰着但有说明）', () => {
    const buttons = mountHud({ hasImage: false }).findAll('.hbtn')
    expect(buttons).toHaveLength(6)
    expect(buttons.every((button) => button.attributes('disabled') !== undefined)).toBe(true)
  })

  it('每个按钮抛对应的事件', async () => {
    const wrapper = mountHud()
    const buttons = wrapper.findAll('.hbtn')
    for (const button of buttons) await button.trigger('click')
    expect(wrapper.emitted('rotate')).toEqual([[-90], [90]])
    expect(wrapper.emitted('fit')).toHaveLength(1)
    expect(wrapper.emitted('preview')).toHaveLength(1)
    expect(wrapper.emitted('actual-size')).toHaveLength(1)
    expect(wrapper.emitted('toggle-crop')).toHaveLength(1)
  })

  it('allowCrop=false 时裁剪按钮隐藏，其余按钮不动', () => {
    const wrapper = mountHud({ allowCrop: false })
    expect(wrapper.findAll('.hbtn')).toHaveLength(5)
    expect(wrapper.text()).not.toContain('框选裁剪')
  })

  it('裁剪模式时那颗按钮高亮', () => {
    const buttons = mountHud({ cropMode: true }).findAll('.hbtn')
    expect(buttons[5].classes()).toContain('on')
    expect(buttons[0].classes()).not.toContain('on')
  })

  it('父组件能往右端塞自己的按钮', () => {
    const wrapper = mount(CanvasHud as never, {
      props: { title: 't', zoom: '1%', readout: '', hasImage: true, cropMode: false } as never,
      slots: { tools: '<button class="mine">借用</button>' },
      global: { plugins: [ElementPlus] }
    })
    expect(wrapper.find('.mine').text()).toBe('借用')
  })
})
