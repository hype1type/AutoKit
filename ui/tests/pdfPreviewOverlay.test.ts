/**
 * PDF 预览外壳（`PdfPreviewOverlay.vue`）：接线用例。
 *
 * 大纲在左、纸面在右、底部保存条；收起侧栏后出现展开按钮；勾选变化 / 取消 / 保存
 * 都要原样抛回 `PageView`（最终落到 `usePagePdf`）。这里不测样式（样式源码护栏在
 * `printSheetView.test.ts`）。
 */
import { mount } from '@vue/test-utils'
import { describe, expect, it } from 'vitest'

import PdfPreviewOverlay from '../src/components/pages/PdfPreviewOverlay.vue'
import PdfBlocksSidebar from '../src/components/pages/PdfBlocksSidebar.vue'
import type { BlockDef, Entry } from '../src/api/pages'
import type { PrintSheet } from '../src/ui/printSheet'

const entry = (id: string, 标题: string): Entry => ({ id, 标题, 块: {}, 更新时间: '' }) as Entry

const sheet: PrintSheet = {
  pageTitle: '线束总成记录单',
  note: '',
  templateName: '记录单',
  time: '2026/12/20 10:00',
  blocks: [],
  totalBlocks: 2,
  entries: [
    { entry: entry('e1', '门锁'), title: '门锁', table: null },
    { entry: entry('e2', '铰链'), title: '铰链', table: null }
  ],
  single: false
}

const blocks = [
  { 键: 'a', 显示名: '图号', 类型: '文字' },
  { 键: 'b', 显示名: '参考图', 类型: '图片' }
] as BlockDef[]

function mountOverlay(props: Record<string, unknown> = {}) {
  return mount(PdfPreviewOverlay, {
    props: {
      sheet,
      pageName: '门总成',
      blocks,
      hiddenKeys: [],
      busy: false,
      ...props
    },
    global: {
      stubs: {
        Teleport: true,
        PrintSheet: {
          props: ['sheet', 'pageName'],
          template: '<div class="stub-sheet" :data-page="pageName" />'
        },
        PdfPreviewBar: {
          props: ['count', 'single', 'busy', 'hiddenCount'],
          template:
            '<div class="stub-bar"><span class="bar-hidden">{{ hiddenCount }}</span><button class="bar-save" @click="$emit(\'save\')">保存</button><button class="bar-cancel" @click="$emit(\'cancel\')">取消</button></div>'
        }
      }
    }
  })
}

describe('PdfPreviewOverlay', () => {
  it('左侧大纲 + 右侧纸面（顶部信息条 + PrintSheet）+ 底部预览条', () => {
    const wrapper = mountOverlay({ hiddenKeys: ['b'] })
    expect(wrapper.find('.print-overlay').classes()).not.toContain('side-collapsed')
    expect(wrapper.findComponent(PdfBlocksSidebar).exists()).toBe(true)
    expect(wrapper.find('.print-stage-meta').text()).toContain('线束总成记录单')
    expect(wrapper.find('.print-stage-meta').text()).toContain('共 2 条')
    expect(wrapper.find('.stub-sheet').attributes('data-page')).toBe('门总成')
    expect(wrapper.find('.bar-hidden').text()).toBe('1')
  })

  it('侧栏勾选、取消、保存都原样抛给父组件', async () => {
    const wrapper = mountOverlay()
    await wrapper.findComponent(PdfBlocksSidebar).vm.$emit('update:hiddenKeys', ['a'])
    expect(wrapper.emitted('update:hiddenKeys')?.[0]).toEqual([['a']])

    await wrapper.find('.bar-save').trigger('click')
    await wrapper.find('.bar-cancel').trigger('click')
    expect(wrapper.emitted('save')).toHaveLength(1)
    expect(wrapper.emitted('cancel')).toHaveLength(1)
  })

  it('点收起后大纲隐藏、浮出「PDF 显示内容」按钮，点它重新展开', async () => {
    const wrapper = mountOverlay({ hiddenKeys: ['a', 'b'] })
    expect(wrapper.find('.print-side-fab').exists()).toBe(false)

    await wrapper.findComponent(PdfBlocksSidebar).vm.$emit('collapse')
    expect(wrapper.find('.print-overlay').classes()).toContain('side-collapsed')
    const fab = wrapper.find('.print-side-fab')
    expect(fab.exists()).toBe(true)
    expect(fab.text()).toContain('PDF 显示内容')
    expect(fab.text()).toContain('2')

    await fab.trigger('click')
    expect(wrapper.find('.print-overlay').classes()).not.toContain('side-collapsed')
    expect(wrapper.find('.print-side-fab').exists()).toBe(false)
  })

  it('生成中显示进度提示', () => {
    expect(mountOverlay().find('.print-busy').exists()).toBe(false)
    expect(mountOverlay({ busy: true }).find('.print-busy').text()).toContain('正在生成 PDF')
  })
})