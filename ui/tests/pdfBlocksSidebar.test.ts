/**
 * PDF 预览左侧「版面大纲」（方案 B，`PdfBlocksSidebar.vue`）。
 *
 * 这一栏是「哪些块不上纸」的唯一入口：勾选框的语义必须是**勾选 = 不上纸**，
 * 旧规则一键预设只挑旧版默认隐藏的四类，过滤标签只影响列表显示不影响统计。
 * 组件本身不碰纸面，只往上抛 `update:hiddenKeys` / `collapse`。
 */
import { mount } from '@vue/test-utils'
import { describe, expect, it } from 'vitest'

import PdfBlocksSidebar from '../src/components/pages/PdfBlocksSidebar.vue'
import type { BlockDef } from '../src/api/pages'

const block = (键: string, 显示名: string, 类型: string, 分组 = ''): BlockDef =>
  ({ 键, 显示名, 类型, 分组, 占宽: '整栏', 必填: false, 选项: [] }) as unknown as BlockDef

const blocks = [
  block('txt01', '图号', '文字', '基础信息'),
  block('sep01', '分隔线', '分隔线', '基础信息'),
  block('img01', '参考图片', '图片', '现场附件'),
  block('py01', '计算结果', '脚本', '读取'),
  block('mac01', '宏', 'CATIA宏', '读取'),
  block('tbl01', '导线表', '表格', '表格与清单')
]

function mountSide(props: Record<string, unknown> = {}) {
  return mount(PdfBlocksSidebar, {
    props: {
      blocks,
      pageTitle: '线束总成记录单',
      hiddenKeys: [],
      ...props
    }
  })
}

describe('PdfBlocksSidebar', () => {
  it('列出当前页全部可上纸的块（分隔线不列），按分节显示统计', () => {
    const wrapper = mountSide()
    expect(wrapper.text()).toContain('CURRENT PAGE')
    expect(wrapper.text()).toContain('PDF 版面大纲')
    expect(wrapper.find('.page-chip').text()).toContain('线束总成记录单')
    expect(wrapper.find('.stat-card.ok').text()).toContain('5')
    expect(wrapper.find('.stat-card.ok').text()).toContain('/ 5 块')
    expect(wrapper.findAll('.grp-head b').map((n) => n.text())).toEqual([
      '基础信息',
      '现场附件',
      '读取',
      '表格与清单'
    ])
    expect(wrapper.findAll('input[type="checkbox"]')).toHaveLength(5)
    expect(wrapper.text()).not.toContain('分隔线')
  })

  it('勾选 = 该块不上纸：勾上把块键抛出去，取消再拿掉', async () => {
    const wrapper = mountSide({ hiddenKeys: ['img01'] })
    const box = wrapper.find('input[aria-label="不上纸：图号"]')
    await box.setValue(true)
    expect(wrapper.emitted('update:hiddenKeys')?.[0]).toEqual([['img01', 'txt01']])

    const checked = wrapper.find('input[aria-label="不上纸：参考图片"]')
    await checked.setValue(false)
    expect(wrapper.emitted('update:hiddenKeys')?.[1]).toEqual([[]])
  })

  it('已勾选的块带删除线和「不上纸」标签，统计跟着变', () => {
    const wrapper = mountSide({ hiddenKeys: ['img01', 'py01', 'img01', '脏键'] })
    expect(wrapper.find('.stat-card.warn b').text()).toBe('2')
    expect(wrapper.find('.stat-card.ok b').text()).toBe('3')
    const hiddenRows = wrapper.findAll('.row.hidden')
    expect(hiddenRows).toHaveLength(2)
    expect(hiddenRows[0].text()).toContain('不上纸')
    expect(wrapper.findAll('.grp')[1].text()).toContain('1 / 1 不上纸')
    expect(wrapper.findAll('.grp')[2].text()).toContain('1 / 2 不上纸')
  })

  it('「按旧规则隐藏」只勾图片 / 脚本 / CATIA 宏，并标出项数', async () => {
    const wrapper = mountSide()
    const btn = wrapper.findAll('.side-actions button').find((b) => b.text().includes('按旧规则'))
    expect(btn?.text()).toContain('3 项')
    await btn?.trigger('click')
    expect(wrapper.emitted('update:hiddenKeys')?.[0]).toEqual([['img01', 'py01', 'mac01']])
  })

  it('「全部上纸」清空隐藏；没有隐藏时按钮禁用', async () => {
    const none = mountSide()
    expect(none.findAll('.side-actions button')[0].attributes('disabled')).toBeDefined()

    const some = mountSide({ hiddenKeys: ['txt01'] })
    const all = some.findAll('.side-actions button')[0]
    expect(all.attributes('disabled')).toBeUndefined()
    await all.trigger('click')
    expect(some.emitted('update:hiddenKeys')?.[0]).toEqual([[]])
  })

  it('过滤标签只在列表里筛：不上纸只看勾选的，上纸只看剩下的', async () => {
    const wrapper = mountSide({ hiddenKeys: ['img01'] })
    const tabs = wrapper.findAll('.filter-tabs button')
    expect(tabs.map((t) => t.text())).toEqual(['全部5', '上纸4', '不上纸1'])

    await tabs[2].trigger('click')
    expect(wrapper.findAll('.row')).toHaveLength(1)
    expect(wrapper.find('.row').text()).toContain('参考图片')
    // 分节统计仍按全量算：现场附件 1 / 1 不上纸
    expect(wrapper.find('.grp-head').text()).toContain('1 / 1 不上纸')

    await tabs[1].trigger('click')
    expect(wrapper.findAll('.row')).toHaveLength(4)
    expect(wrapper.text()).not.toContain('参考图片')
  })

  it('全部隐藏后切到「上纸」有对应空态；空模板也有提示', async () => {
    const allHidden = mountSide({ hiddenKeys: ['txt01', 'img01', 'py01', 'mac01', 'tbl01'] })
    await allHidden.findAll('.filter-tabs button')[1].trigger('click')
    expect(allHidden.find('.empty-hint').text()).toContain('所有块都已设为不上纸')

    const empty = mountSide({ blocks: [] })
    expect(empty.find('.empty-hint').text()).toContain('模板里还没有可上纸的字段')
    expect(empty.findAll('.side-actions button')[1].attributes('disabled')).toBeDefined()
  })

  it('收起按钮只抛 collapse，不自己改状态', async () => {
    const wrapper = mountSide()
    await wrapper.find('.icon-btn').trigger('click')
    expect(wrapper.emitted('collapse')).toHaveLength(1)
    expect(wrapper.find('.print-side').exists()).toBe(true)
  })
})