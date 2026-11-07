/**
 * 图片区（`SlotPanel`）的组装冒烟。
 *
 * 这一层没有业务规则，但**接线**很多：工具栏按钮 → `useSlotCrop` / 命令接口、
 * 裁剪条 → 会话、两栏 → 当前栏。拆完之后最容易出的是「按钮点了没反应」和
 * 「裁剪条不出现」，所以这里挂真的面板（画布和 IPC 都用桩替掉）走一遍。
 */
import ElementPlus from 'element-plus'
import { mount } from '@vue/test-utils'
import { createPinia } from 'pinia'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'

const mocks = vi.hoisted(() => ({
  slotImages: vi.fn(),
  uiExtraGet: vi.fn(),
  uiExtraSet: vi.fn(),
  setRotation: vi.fn(),
  detachImage: vi.fn(),
  swapImageSlots: vi.fn(),
  openImageFolder: vi.fn(),
  copyImageToClipboard: vi.fn(),
  cropRectsToSlot: vi.fn(),
  undoLastImageEdit: vi.fn(),
  attachClipboardImage: vi.fn(),
  confirmAction: vi.fn(),
  toastOk: vi.fn(),
  toastError: vi.fn()
}))

vi.mock('../src/api/image', () => ({
  slotImages: mocks.slotImages,
  setRotation: mocks.setRotation,
  detachImage: mocks.detachImage,
  swapImageSlots: mocks.swapImageSlots,
  openImageFolder: mocks.openImageFolder,
  copyImageToClipboard: mocks.copyImageToClipboard,
  cropRectsToSlot: mocks.cropRectsToSlot,
  imageBytes: vi.fn()
}))
vi.mock('../src/api/uiExtra', () => ({
  uiExtraGet: mocks.uiExtraGet,
  uiExtraSet: mocks.uiExtraSet
}))
vi.mock('../src/api/clipboard', () => ({
  attachClipboardImage: mocks.attachClipboardImage,
  copyText: vi.fn()
}))
vi.mock('../src/api/imageHistory', () => ({ undoLastImageEdit: mocks.undoLastImageEdit }))
vi.mock('../src/ui/feedback', () => ({
  confirmAction: mocks.confirmAction,
  toastOk: mocks.toastOk,
  toastError: mocks.toastError
}))
// 画布会去读盘解码，jsdom 里没有 CanvasBitmap；这里只留一个能接事件的外壳
vi.mock('../src/components/ImageCanvas.vue', () => ({
  default: {
    name: 'ImageCanvas',
    props: ['src', 'rotation', 'title', 'cropMode', 'cropMarks', 'revision'],
    emits: ['rotate', 'crop', 'crop-badge', 'toggle-crop', 'preview', 'status', 'error'],
    template: '<div class="fake-canvas" />',
    methods: { rotateBy: vi.fn(), zoomBy: vi.fn(), fit: vi.fn() }
  }
}))

const { default: SlotPanel } = await import('../src/components/catalog/SlotPanel.vue')

function bundle() {
  return {
    slots: [
      { slot: '标准件', path: 'a.png', rotation: 0, page: 0, note: '', owner: '' },
      { slot: '技术条件', path: 'b.png', rotation: 0, page: 0, note: '', owner: '' },
      { slot: '规格', path: '', rotation: 0, page: 0, note: '', owner: '' }
    ]
  }
}

function mountPanel() {
  return mount(SlotPanel, {
    props: { code: 'Q1001' },
    global: { plugins: [ElementPlus, createPinia()] }
  })
}

beforeEach(() => {
  mocks.slotImages.mockReset()
  mocks.slotImages.mockResolvedValue(bundle())
  mocks.uiExtraGet.mockReset()
  mocks.uiExtraGet.mockResolvedValue(null)
  mocks.uiExtraSet.mockReset()
  mocks.cropRectsToSlot.mockReset()
  mocks.cropRectsToSlot.mockResolvedValue('Q1001-规格-裁剪.png')
  mocks.confirmAction.mockReset()
  mocks.toastOk.mockReset()
  mocks.toastError.mockReset()
})

afterEach(() => {
  document.body.innerHTML = ''
})

describe('SlotPanel', () => {
  it('读出三个槽位：标题栏计数、两栏各有画布', async () => {
    const wrapper = mountPanel()
    await vi.waitFor(() => expect(wrapper.text()).toContain('图片 2 / 3'))
    expect(wrapper.findAllComponents({ name: 'ImageCanvas' })).toHaveLength(2)
    // 左栏是标准件，右栏默认规格（规格没图，但标题仍在）
    expect(wrapper.text()).toContain('标准件')
    expect(wrapper.text()).toContain('规格')
  })

  it('点「框选裁剪」出现裁剪条，再点退出就收起来', async () => {
    const wrapper = mountPanel()
    await vi.waitFor(() => expect(wrapper.text()).toContain('图片 2 / 3'))
    const toolbar = wrapper.findAll('.head .el-button')
    const cropButton = toolbar.find((item) => item.text() === '框选裁剪')
    await cropButton?.trigger('click')
    expect(wrapper.text()).toContain('已框 0 块')
    expect(wrapper.findAll('.group-chip')).toHaveLength(1)
    await toolbar.find((item) => item.text() === '退出裁剪')?.trigger('click')
    expect(wrapper.text()).not.toContain('已框 0 块')
  })

  it('裁剪条上的「生成并挂图」没框东西时禁用（不会发命令）', async () => {
    const wrapper = mountPanel()
    await vi.waitFor(() => expect(wrapper.text()).toContain('图片 2 / 3'))
    await wrapper.findAll('.head .el-button').find((item) => item.text() === '框选裁剪')?.trigger('click')
    const apply = wrapper.findAll('.crop-row .el-button').find((item) => item.text() === '生成并挂图')
    expect(apply?.attributes('disabled')).toBeDefined()
    expect(mocks.cropRectsToSlot).not.toHaveBeenCalled()
  })

  it('右栏切到技术条件：标题和画布的 src 都跟着换', async () => {
    const wrapper = mountPanel()
    await vi.waitFor(() => expect(wrapper.text()).toContain('图片 2 / 3'))
    // 规格这一栏没挂图，src 是空串
    expect(wrapper.findAllComponents({ name: 'ImageCanvas' })[1].props('src')).toBe('')
    await wrapper.findAll('.switch input[type="radio"]')[0].setValue(true)
    await vi.waitFor(() =>
      expect(wrapper.findAllComponents({ name: 'ImageCanvas' })[1].props('src')).toBe('b.png')
    )
  })

  it('交换按钮调交换命令并重读（修好之后挂图标记要变）', async () => {
    mocks.swapImageSlots.mockResolvedValue(true)
    const wrapper = mountPanel()
    await vi.waitFor(() => expect(wrapper.text()).toContain('图片 2 / 3'))
    await wrapper.findAll('.head .el-button').find((item) => item.text() === '交换')?.trigger('click')
    await vi.waitFor(() => expect(mocks.swapImageSlots).toHaveBeenCalledWith('Q1001', '技术条件', '规格'))
    await vi.waitFor(() => expect(mocks.slotImages).toHaveBeenCalledTimes(2))
    expect(wrapper.emitted('changed')).toHaveLength(1)
  })

  it('换编号时清掉裁剪会话（上一件的框不能留着）', async () => {
    const wrapper = mountPanel()
    await vi.waitFor(() => expect(wrapper.text()).toContain('图片 2 / 3'))
    await wrapper.findAll('.head .el-button').find((item) => item.text() === '框选裁剪')?.trigger('click')
    expect(wrapper.text()).toContain('已框 0 块')
    await wrapper.setProps({ code: 'Q2002' })
    await vi.waitFor(() => expect(mocks.slotImages).toHaveBeenCalledTimes(2))
    expect(wrapper.text()).not.toContain('已框 0 块')
  })
})
