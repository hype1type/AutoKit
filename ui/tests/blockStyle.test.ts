/**
 * 块的排版（对齐 / 字号 / 加粗）。
 *
 * 这三项以前在模板编辑器里能配、也一直存在数据里，但录入和查看界面从来没读过
 * ——「改了没反应」是这类配置最伤人的地方。这里钉两件事：
 *
 * 1. 档位 → 像素的换算（和 core 的 `FontScale` 对齐）；
 * 2. `EntryForm` 真的把变量挂到了块上（纯函数测不出「有没有接线」）。
 */
import ElementPlus from 'element-plus'
import { mount } from '@vue/test-utils'
import { describe, expect, it, vi } from 'vitest'

import type { BlockDef } from '../src/api/pages'
import EntryForm from '../src/components/pages/EntryForm.vue'
import { blockStyleVars } from '../src/ui/blockStyle'

vi.mock('@tauri-apps/plugin-dialog', () => ({ open: vi.fn() }))
vi.mock('../src/api/pages', () => ({ importMedia: vi.fn(), resolveMedia: vi.fn() }))
vi.mock('../src/api/clipboard', () => ({ pasteImage: vi.fn() }))
vi.mock('../src/api/uiExtra', () => ({ scriptList: vi.fn(async () => []) }))
vi.mock('../src/api/catia', () => ({ catiaMacroList: vi.fn(async () => []) }))
vi.mock('../src/api/image', () => ({ imageBytes: vi.fn() }))
vi.mock('../src/ui/blobUrl', () => ({ makeBlobUrl: vi.fn(), releaseBlobUrls: vi.fn() }))
vi.mock('../src/ui/feedback', () => ({ toastOk: vi.fn(), toastError: vi.fn() }))
vi.mock('../src/stores/app', () => ({ useAppStore: () => ({ setStatus: vi.fn() }) }))

function block(over: Partial<BlockDef> = {}): BlockDef {
  return {
    键: '名称',
    显示名: '名称',
    类型: '文字',
    分组: '',
    占宽: '半栏',
    必填: false,
    单位: '',
    选项: [],
    说明: '',
    对齐: '居左',
    字号: '正常',
    ...over
  }
}

describe('blockStyleVars', () => {
  it('三种对齐都认（core 存「左/中/右」，编辑器里是「居左/居中/居右」）', () => {
    expect(blockStyleVars(block({ 对齐: '居右' }))['--block-align']).toBe('right')
    expect(blockStyleVars(block({ 对齐: '右' }))['--block-align']).toBe('right')
    expect(blockStyleVars(block({ 对齐: '居中' }))['--block-align']).toBe('center')
    expect(blockStyleVars(block({ 对齐: '中' }))['--block-align']).toBe('center')
  })

  it('认不出的对齐按左对齐（和 Align::parse 的兜底一致）', () => {
    expect(blockStyleVars(block({ 对齐: '' }))['--block-align']).toBe('left')
    expect(blockStyleVars(block({ 对齐: '斜着' }))['--block-align']).toBe('left')
  })

  it('字号档位换算成像素，标签小一档', () => {
    const large = blockStyleVars(block({ 字号: '大' }))
    expect(large['--block-size']).toBe('17px')
    expect(large['--block-label-size']).toBe('14.5px')
    expect(blockStyleVars(block({ 字号: '小' }))['--block-size']).toBe('12px')
    expect(blockStyleVars(block({ 字号: '正常' }))['--block-size']).toBe('13.5px')
  })

  it('空字号当正常，别退回浏览器默认', () => {
    expect(blockStyleVars(block({ 字号: '' }))['--block-size']).toBe('13.5px')
  })

  it('加粗是开关；没表态的小标题按粗体（向导建的块只写字号、不写加粗）', () => {
    expect(blockStyleVars(block({ 加粗: true }))['--block-weight']).toBe('600')
    expect(blockStyleVars(block({ 加粗: false }))['--block-weight']).toBe('400')
    expect(blockStyleVars(block({ 类型: '小标题' }))['--block-weight']).toBe('600')
  })

  it('普通块没写加粗就是常规字重', () => {
    expect(blockStyleVars(block())['--block-weight']).toBe('400')
  })
})

describe('EntryForm 把排版挂到块上', () => {
  function mountForm(blocks: BlockDef[], readonly = false) {
    return mount(EntryForm, {
      props: {
        pageName: '测试页',
        entry: { id: 'e1', 标题: '一条', 块: { 名称: '挡圈' }, 更新时间: '' },
        blocks,
        orphans: [],
        readonly
      },
      global: { plugins: [ElementPlus] }
    })
  }

  it('查看态：变量的值和块上配的一致', () => {
    const wrapper = mountForm([block({ 对齐: '居右', 字号: '大', 加粗: true })], true)
    const style = wrapper.find('.field').attributes('style') ?? ''
    expect(style).toContain('--block-align: right')
    expect(style).toContain('--block-size: 17px')
    expect(style).toContain('--block-weight: 600')
  })

  it('编辑态也挂（只改查看态会变成「预览和录入不一样」）', () => {
    const wrapper = mountForm([block({ 对齐: '居中', 字号: '小' })])
    const style = wrapper.find('.field').attributes('style') ?? ''
    expect(style).toContain('--block-align: center')
    expect(style).toContain('--block-size: 12px')
  })
})
