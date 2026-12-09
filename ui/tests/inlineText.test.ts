/**
 * 就地编辑的那一行文字：点开、改完、提交。
 *
 * 重点钉住「值没变就不 emit」—— 这条决定了草稿的「未保存」标记可不可信：
 * 点进去看一眼就变脏的话，那个标记一出现人就不敢信了。
 */
import { describe, expect, it } from 'vitest'
import { mount } from '@vue/test-utils'

import InlineText from '../src/components/common/InlineText.vue'

describe('就地编辑的一行文字', () => {
  it('平时是文字，点一下变输入框', async () => {
    const wrapper = mount(InlineText, { props: { modelValue: 'HX-0101' } })

    expect(wrapper.find('input').exists()).toBe(false)
    expect(wrapper.text()).toContain('HX-0101')

    await wrapper.find('.inline-text').trigger('click')
    const input = wrapper.find('input')
    expect(input.exists()).toBe(true)
    expect((input.element as HTMLInputElement).value).toBe('HX-0101')
  })

  it('回车提交改动', async () => {
    const wrapper = mount(InlineText, { props: { modelValue: 'HX-0101' } })
    await wrapper.find('.inline-text').trigger('click')
    await wrapper.find('input').setValue('HX-0202')
    await wrapper.find('input').trigger('keyup.enter')

    expect(wrapper.emitted('update:modelValue')?.[0]).toEqual(['HX-0202'])
  })

  it('值没变就不发事件（点进去看一眼不算改动）', async () => {
    const wrapper = mount(InlineText, { props: { modelValue: 'HX-0101' } })
    await wrapper.find('.inline-text').trigger('click')
    await wrapper.find('input').trigger('keyup.enter')

    expect(wrapper.emitted('update:modelValue')).toBeUndefined()
  })

  it('Esc 放弃：改了也不提交', async () => {
    const wrapper = mount(InlineText, { props: { modelValue: 'HX-0101' } })
    await wrapper.find('.inline-text').trigger('click')
    await wrapper.find('input').setValue('HX-9999')
    await wrapper.find('input').trigger('keyup.esc')

    // Esc 之后输入框就该收起，不会再被 blur 补一刀
    expect(wrapper.find('input').exists()).toBe(false)
    expect(wrapper.emitted('update:modelValue')).toBeUndefined()
    expect(wrapper.text()).toContain('HX-0101')
  })

  it('空值显示 placeholder，清空也照样提交', async () => {
    const wrapper = mount(InlineText, {
      props: { modelValue: 'HX-0101', placeholder: '线束号' }
    })
    await wrapper.find('.inline-text').trigger('click')
    await wrapper.find('input').setValue('')
    await wrapper.find('input').trigger('keyup.enter')

    // 清空是一个正当操作，只是显示回 placeholder
    expect(wrapper.emitted('update:modelValue')?.[0]).toEqual([''])

    await wrapper.setProps({ modelValue: '' })
    expect(wrapper.find('.inline-text').classes()).toContain('empty')
    expect(wrapper.text()).toContain('线束号')
  })
})
