import { describe, expect, it } from 'vitest'
import { mount } from '@vue/test-utils'

import HarnessTabs from '../src/components/harness/HarnessTabs.vue'

describe('分区标签条的提示', () => {
  it('有 hint 时悬停显示 hint，不再只给一个裸数字', () => {
    const wrapper = mount(HarnessTabs, {
      props: {
        tabs: [
          {
            id: 'wires',
            label: '导线',
            count: 41,
            tone: 'bad',
            hint: '导线：共 41 根，端点失效 1（红色角标只表示有挡保存的问题，数字仍是导线总根数）'
          }
        ],
        active: 'wires'
      }
    })
    expect(wrapper.find('button.tab').attributes('title')).toContain('端点失效 1')
    expect(wrapper.find('button.tab').attributes('title')).toContain('数字仍是导线总根数')
  })

  it('没有 hint 时退回「标签：数量」', () => {
    const wrapper = mount(HarnessTabs, {
      props: {
        tabs: [{ id: 'pins', label: '接插件 / 孔位', count: 12, tone: '' }],
        active: 'pins'
      }
    })
    expect(wrapper.find('button.tab').attributes('title')).toBe('接插件 / 孔位：12 项')
  })

  it('传 actionLabel 时右侧显示跳转动作并发出 action', async () => {
    const wrapper = mount(HarnessTabs, {
      props: {
        tabs: [{ id: 'pins', label: '接插件 / 孔位', count: 2, tone: '' }],
        active: 'pins',
        actionLabel: '管理导线'
      }
    })
    const action = wrapper.find('button.tab-action')
    expect(action.exists()).toBe(true)
    expect(action.text()).toContain('管理导线')
    await action.trigger('click')
    expect(wrapper.emitted('action')).toHaveLength(1)
  })
})