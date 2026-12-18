/**
 * 图片区（`SlotPanel`）的组装冒烟 —— 方案 B 单张大画布。
 *
 * 这一层没有业务规则，但**接线**很多：槽位页签 / 缩略图卡切槽位、裁剪条 → 会话、
 * 检查器转过来的动作（裁剪 / 交换 / 打开文件夹）。所以这里挂真的面板（画布和 IPC
 * 都用桩替掉）走一遍。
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

interface PanelApi {
  toggleCrop: () => void
  swap: () => Promise<void>
  openFolder: () => Promise<void>
}

beforeEach(() => {
  mocks.slotImages.mockReset()
  mocks.slotImages.mockResolvedValue(bundle())
  mocks.uiExtraGet.mockReset()
  mocks.uiExtraGet.mockResolvedValue(null)
  mocks.uiExtraSet.mockReset()
  mocks.cropRectsToSlot.mockReset()
  mocks.cropRectsToSlot.mockResolvedValue('Q1001-规格-裁剪.png')
  mocks.swapImageSlots.mockReset()
  mocks.openImageFolder.mockReset()
  mocks.openImageFolder.mockResolvedValue('D:\\pics\\Q1001')
  mocks.confirmAction.mockReset()
  mocks.toastOk.mockReset()
  mocks.toastError.mockReset()
})

afterEach(() => {
  document.body.innerHTML = ''
})

describe('SlotPanel', () => {
  it('读出三个槽位：槽位页签 + 三张缩略图卡 + 一张大画布', async () => {
    const wrapper = mountPanel()
    await vi.waitFor(() => expect(wrapper.findAll('.btab')).toHaveLength(3))
    expect(wrapper.findAllComponents({ name: 'ImageCanvas' })).toHaveLength(1)
    expect(wrapper.findAll('.btab').map((item) => item.text().replace(/\s+/g, ''))).toEqual([
      '标准件已挂',
      '技术条件已挂',
      '规格缺图'
    ])
    expect(wrapper.findAll('.thumb')).toHaveLength(3)
    expect(wrapper.text()).toContain('已挂 2 / 3')
  })

  it('点「框选裁剪」（检查器转进来的 toggleCrop）出现裁剪条，再点退出就收起来', async () => {
    const wrapper = mountPanel()
    await vi.waitFor(() => expect(wrapper.findAll('.btab')).toHaveLength(3))
    const api = wrapper.vm as unknown as PanelApi
    api.toggleCrop()
    await wrapper.vm.$nextTick()
    expect(wrapper.text()).toContain('已框 0 块')
    expect(wrapper.findAll('.group-chip')).toHaveLength(1)
    api.toggleCrop()
    await wrapper.vm.$nextTick()
    expect(wrapper.text()).not.toContain('已框 0 块')
  })

  it('裁剪条上的「生成并挂图」没框东西时禁用（不会发命令）', async () => {
    const wrapper = mountPanel()
    await vi.waitFor(() => expect(wrapper.findAll('.btab')).toHaveLength(3))
    ;(wrapper.vm as unknown as PanelApi).toggleCrop()
    await wrapper.vm.$nextTick()
    const apply = wrapper.findAll('.crop-row .el-button').find((item) => item.text() === '生成并挂图')
    expect(apply?.attributes('disabled')).toBeDefined()
    expect(mocks.cropRectsToSlot).not.toHaveBeenCalled()
  })

  it('点槽位页签 / 缩略图卡：画布 src 跟着换（默认标准件）', async () => {
    const wrapper = mountPanel()
    await vi.waitFor(() => expect(wrapper.findAll('.btab')).toHaveLength(3))
    expect(wrapper.findComponent({ name: 'ImageCanvas' }).props('src')).toBe('a.png')
    await wrapper.findAll('.btab')[1].trigger('click')
    expect(wrapper.findComponent({ name: 'ImageCanvas' }).props('src')).toBe('b.png')
    await wrapper.findAll('.thumb')[2].trigger('click')
    expect(wrapper.findComponent({ name: 'ImageCanvas' }).props('src')).toBe('')
  })

  it('交换槽位（检查器转进来的 swap 方法）调交换命令并重读', async () => {
    mocks.swapImageSlots.mockResolvedValue(true)
    const wrapper = mountPanel()
    await vi.waitFor(() => expect(wrapper.findAll('.btab')).toHaveLength(3))
    await (wrapper.vm as unknown as PanelApi).swap()
    await vi.waitFor(() =>
      expect(mocks.swapImageSlots).toHaveBeenCalledWith('Q1001', '技术条件', '规格')
    )
    await vi.waitFor(() => expect(mocks.slotImages).toHaveBeenCalledTimes(2))
    expect(wrapper.emitted('changed')).toHaveLength(1)
  })

  it('打开文件夹（检查器转进来的 openFolder 方法）', async () => {
    const wrapper = mountPanel()
    await vi.waitFor(() => expect(wrapper.findAll('.btab')).toHaveLength(3))
    await wrapper.findAll('.btab')[1].trigger('click')
    await (wrapper.vm as unknown as PanelApi).openFolder()
    expect(mocks.openImageFolder).toHaveBeenCalledWith('Q1001', '技术条件')
  })

  it('换编号时清掉裁剪会话（上一件的框不能留着）', async () => {
    const wrapper = mountPanel()
    await vi.waitFor(() => expect(wrapper.findAll('.btab')).toHaveLength(3))
    ;(wrapper.vm as unknown as PanelApi).toggleCrop()
    await wrapper.vm.$nextTick()
    expect(wrapper.text()).toContain('已框 0 块')
    await wrapper.setProps({ code: 'Q2002' })
    await vi.waitFor(() => expect(mocks.slotImages).toHaveBeenCalledTimes(2))
    expect(wrapper.text()).not.toContain('已框 0 块')
  })
})