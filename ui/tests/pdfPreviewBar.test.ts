/**
 * 预览层底部的工具条（`PdfPreviewBar.vue`）。
 *
 * 它只有三个输入、两个输出，但它是**唯一的决策口**：按钮接错一根线，
 * 用户就再也导不出文件（或者点「取消」反而落盘）。所以按 §5.4 补接线用例。
 */
import { mount } from '@vue/test-utils'
import ElementPlus from 'element-plus'
import { describe, expect, it } from 'vitest'

import PdfPreviewBar from '../src/components/pages/PdfPreviewBar.vue'

const mountBar = (props: Record<string, unknown> = {}) =>
  mount(PdfPreviewBar, {
    props: { count: 3, single: false, busy: false, ...props },
    global: { plugins: [ElementPlus] }
  })

describe('PdfPreviewBar', () => {
  it('整页导出时提示断页由打印引擎决定', () => {
    expect(mountBar().text()).toContain('断页由打印引擎决定')
  })

  it('单条导出不提示断页（就一条，断什么）', () => {
    expect(mountBar({ single: true }).text()).not.toContain('断页')
  })

  it('显示条目数，让人先确认没漏', () => {
    expect(mountBar({ count: 12 }).text()).toContain('12 条')
    expect(mountBar({ count: 12, hiddenCount: 3 }).text()).toContain('不上纸 3 块')
    expect(mountBar({ count: 12, hiddenCount: 0 }).text()).not.toContain('不上纸')
  })

  it('点「保存为 PDF…」冒 save，点「取消」冒 cancel', async () => {
    const wrapper = mountBar()
    const buttons = wrapper.findAll('button')
    await buttons.find((item) => item.text().includes('保存为 PDF'))?.trigger('click')
    await buttons.find((item) => item.text().includes('取消'))?.trigger('click')

    expect(wrapper.emitted('save')).toHaveLength(1)
    expect(wrapper.emitted('cancel')).toHaveLength(1)
  })

  it('生成中「取消」禁用（避免留下半截文件）', () => {
    const wrapper = mountBar({ busy: true })
    const cancel = wrapper.findAll('button').find((item) => item.text().includes('取消'))
    expect(cancel?.attributes('disabled')).toBeDefined()
  })
})
