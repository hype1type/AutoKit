/**
 * 图片区拆出来的两个组件的接线冒烟（`SlotPane` / `CropBar`）。
 *
 * 画布本身（`ImageCanvas`）在 jsdom 里加载不了图，这里用桩替掉，只验：
 * 面板传下去的 props 对不对、画布冒上来的事件有没有原样转给父组件、
 * 工具条上那三个小按钮发的是不是一个不差。
 */
import ElementPlus from 'element-plus'
import { mount } from '@vue/test-utils'
import { createPinia } from 'pinia'
import { afterEach, describe, expect, it, vi } from 'vitest'

import type { SlotInfo } from '../src/api/image'
import type { CropMark } from '../src/ui/imageDraw'

const mocks = vi.hoisted(() => ({
  rotateBy: vi.fn(),
  zoomBy: vi.fn(),
  fit: vi.fn()
}))

vi.mock('../src/components/ImageCanvas.vue', () => ({
  default: {
    name: 'ImageCanvas',
    props: ['src', 'rotation', 'title', 'cropMode', 'cropMarks', 'revision', 'stateKey'],
    emits: ['rotate', 'crop', 'crop-badge', 'toggle-crop', 'preview', 'status', 'error'],
    template: '<div class="fake-canvas"><slot name="empty" /><slot name="tools" /></div>',
    methods: {
      rotateBy: mocks.rotateBy,
      zoomBy: mocks.zoomBy,
      fit: mocks.fit
    }
  }
}))

const { default: SlotPane } = await import('../src/components/catalog/SlotPane.vue')
const { default: CropBar } = await import('../src/components/catalog/CropBar.vue')

afterEach(() => {
  mocks.rotateBy.mockReset()
  mocks.zoomBy.mockReset()
  mocks.fit.mockReset()
})

function slot(patch: Partial<SlotInfo> = {}): SlotInfo {
  return {
    slot: '标准件',
    path: 'Q1001-标准件-裁剪.png',
    rotation: 0,
    page: 0,
    note: '',
    owner: '',
    bytes: 1024,
    ...patch
  }
}

function mountPane(patch: Partial<SlotInfo> = {}, extra: Record<string, unknown> = {}) {
  return mount(SlotPane, {
    props: {
      slot: slot(patch),
      fallbackName: '标准件',
      active: false,
      cropOn: false,
      cropMarks: [] as CropMark[],
      revision: 1,
      code: 'Q1001',
      ...extra
    },
    global: { plugins: [ElementPlus, createPinia()] }
  })
}

describe('SlotPane', () => {
  it('标题用槽位名，有说明就拼在后面', () => {
    const canvas = mountPane({ note: 'P12 表' }).findComponent({ name: 'ImageCanvas' })
    expect(canvas.props('title')).toBe('标准件 · P12 表')
    expect(mountPane().findComponent({ name: 'ImageCanvas' }).props('title')).toBe('标准件')
  })

  it('槽位还没读到信息时用 fallbackName（右栏切换时会短暂出现）', () => {
    const wrapper = mountPane({}, { slot: null, fallbackName: '技术条件' })
    expect(wrapper.find('.label').exists() || wrapper.text()).toBeTruthy()
    expect(wrapper.findComponent({ name: 'ImageCanvas' }).props('src')).toBeNull()
    expect(wrapper.findComponent({ name: 'ImageCanvas' }).props('stateKey')).toBe('Q1001/技术条件')
  })

  it('每个槽位带自己的光标状态键（不共用同一槽位）', () => {
    expect(mountPane().findComponent({ name: 'ImageCanvas' }).props('stateKey')).toBe(
      'Q1001/标准件'
    )
    expect(
      mountPane({ slot: '规格' }).findComponent({ name: 'ImageCanvas' }).props('stateKey')
    ).toBe('Q1001/规格')
  })

  it('画布的事件原样冒出去（旋转 / 拖框 / 换组 / 状态）', async () => {
    const wrapper = mountPane()
    const canvas = wrapper.findComponent({ name: 'ImageCanvas' })
    canvas.vm.$emit('rotate', 90)
    canvas.vm.$emit('crop', { x: 1, y: 2, w: 3, h: 4 })
    canvas.vm.$emit('crop-badge', 2)
    canvas.vm.$emit('status', '已保存')
    await wrapper.vm.$nextTick()
    expect(wrapper.emitted('rotate')?.[0]).toEqual([90])
    expect(wrapper.emitted('crop')?.[0]).toEqual([{ x: 1, y: 2, w: 3, h: 4 }])
    expect(wrapper.emitted('crop-badge')?.[0]).toEqual([2])
    expect(wrapper.emitted('status')?.[0]).toEqual(['已保存'])
  })

  it('工具条三个按钮：复制 / 换一张 / 摘图', async () => {
    const wrapper = mountPane()
    const tools = wrapper.findAll('.hbtn')
    expect(tools).toHaveLength(3)
    await tools[0].trigger('click')
    await tools[1].trigger('click')
    await tools[2].trigger('click')
    expect(wrapper.emitted('copy')).toHaveLength(1)
    expect(wrapper.emitted('pick')).toHaveLength(1)
    expect(wrapper.emitted('detach')).toHaveLength(1)
  })

  it('空态两个按钮：选文件挂图 / 粘贴', async () => {
    const wrapper = mountPane()
    const actions = wrapper.findAll('.empty-actions .el-button')
    expect(actions.map((item) => item.text())).toEqual(['选文件挂图', '粘贴'])
    await actions[0].trigger('click')
    await actions[1].trigger('click')
    expect(wrapper.emitted('pick')).toHaveLength(1)
    expect(wrapper.emitted('paste')).toHaveLength(1)
  })

  it('借用别人的图时挂一条提示（自己的图不提示）', () => {
    expect(mountPane({ owner: 'Q2001' }).text()).toContain('借用 Q2001 的图')
    expect(mountPane({ owner: 'Q1001' }).text()).not.toContain('借用')
  })

  it('对外暴露的 rotateBy / zoomBy / fit 转给画布', () => {
    const wrapper = mountPane()
    const api = wrapper.vm as unknown as {
      rotateBy: (d: number) => void
      zoomBy: (s: number) => void
      fit: () => void
    }
    api.rotateBy(90)
    api.zoomBy(1)
    api.fit()
    expect(mocks.rotateBy).toHaveBeenCalledWith(90)
    expect(mocks.zoomBy).toHaveBeenCalledWith(1)
    expect(mocks.fit).toHaveBeenCalled()
  })

  it('点一栏的空白处发 focus（父组件据此把这一栏设成当前栏）', async () => {
    const wrapper = mountPane()
    await wrapper.find('.cell').trigger('click')
    expect(wrapper.emitted('focus')).toHaveLength(1)
  })
})

describe('CropBar', () => {
  const boxes = [
    { id: 1, group: 1, srcSlot: '技术条件', x: 0, y: 0, w: 10, h: 10 },
    { id: 2, group: 1, srcSlot: '技术条件', x: 0, y: 20, w: 10, h: 10 },
    { id: 3, group: 2, srcSlot: '规格', x: 0, y: 0, w: 10, h: 10 }
  ]
  const groups = [
    { id: 1, slot: '技术条件' },
    { id: 2, slot: '规格' }
  ]

  function mountBar() {
    return mount(CropBar, {
      props: { boxes, groups, activeGroup: 1, busy: false, activePane: 1, rightSlot: '规格' },
      global: { plugins: [ElementPlus, createPinia()] }
    })
  }

  it('块数、每组块数、各图块数都显示出来', () => {
    const wrapper = mountBar()
    const text = wrapper.text()
    expect(text).toContain('已框 3 块')
    expect(text).toContain('组 1')
    expect(text).toContain('2 块')
    // 「哪张图」两个按钮上带各自图上的块数
    const sourceButtons = wrapper
      .findAll('.crop-row .el-button')
      .filter((item) => /技术条件|规格/.test(item.text()))
      // 按钮里的块数是插值出来的，空白会被 Element Plus 折掉，这里按去掉空白比对
      .map((item) => item.text().replace(/\s+/g, ''))
    expect(sourceButtons).toEqual(['技术条件2', '规格1'])
  })

  it('点头部几个按钮发对应事件', async () => {
    const wrapper = mountBar()
    const buttons = wrapper.findAll('.crop-row .el-button')
    const byText = (label: string) => buttons.find((item) => item.text() === label)
    await byText('＋ 新组')?.trigger('click')
    await byText('撤回一块')?.trigger('click')
    await byText('清空')?.trigger('click')
    await byText('生成并挂图')?.trigger('click')
    await byText('退出裁剪')?.trigger('click')
    expect(wrapper.emitted('new-group')).toHaveLength(1)
    expect(wrapper.emitted('undo-box')).toHaveLength(1)
    expect(wrapper.emitted('clear')).toHaveLength(1)
    expect(wrapper.emitted('apply')).toHaveLength(1)
    expect(wrapper.emitted('exit')).toHaveLength(1)
  })

  it('点组 chip 切当前组，改下拉是 set-slot', async () => {
    const wrapper = mountBar()
    await wrapper.findAll('.group-chip')[1].trigger('click')
    expect(wrapper.emitted('focus-group')?.[0]).toEqual([2])
    wrapper.findComponent({ name: 'ElSelect' }).vm.$emit('update:modelValue', '标准件')
    await wrapper.vm.$nextTick()
    expect(wrapper.emitted('set-slot')?.[0]).toEqual([1, '标准件'])
  })

  it('没框任何块时「撤回 / 清空 / 生成」是禁用的', () => {
    const wrapper = mount(CropBar, {
      props: { boxes: [], groups, activeGroup: 1, busy: false, activePane: 0, rightSlot: '规格' },
      global: { plugins: [ElementPlus, createPinia()] }
    })
    const disabled = wrapper
      .findAll('.crop-row .el-button')
      .filter((item) => item.attributes('disabled') !== undefined)
      .map((item) => item.text())
    expect(disabled).toEqual(['撤回一块', '清空', '生成并挂图'])
  })

  it('「哪张图」按钮发 switch-source（右栏当前是哪张由图决定高亮）', async () => {
    const wrapper = mountBar()
    const buttons = wrapper.findAll('.crop-row .el-button')
    await buttons.find((item) => item.text().startsWith('技术条件'))?.trigger('click')
    expect(wrapper.emitted('switch-source')?.[0]).toEqual(['技术条件'])
  })
})
