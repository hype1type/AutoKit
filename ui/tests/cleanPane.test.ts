/**
 * 清理页（`CleanPane`）的接线。
 *
 * 拆出来之后这一页有了自己的生命周期：进页面读回收站、卸载时把缩略图的 blob URL 还回去。
 * 从前这两件事挂在设置页上 —— 换标签页不会卸载，那张表就一直躺着。所以这里除了验按钮，
 * 还要钉住「卸载会回收」这条，否则下次有人把 `onBeforeUnmount` 顺手删掉不会有人发现。
 */
import ElementPlus from 'element-plus'
import { flushPromises, mount } from '@vue/test-utils'
import { beforeEach, describe, expect, it, vi } from 'vitest'

const mocks = vi.hoisted(() => ({
  imageTrash: vi.fn(),
  thumbBytes: vi.fn(),
  purgeTrashedImage: vi.fn(),
  restoreTrashedImage: vi.fn(),
  imageHistoryUsage: vi.fn(),
  scanOrphans: vi.fn(),
  trashOrphan: vi.fn(),
  trashAllOrphans: vi.fn(),
  makeBlobUrl: vi.fn(),
  releaseBlobUrls: vi.fn(),
  confirmAction: vi.fn(),
  toastOk: vi.fn(),
  toastError: vi.fn(),
  setStatus: vi.fn()
}))

vi.mock('../src/api/image', () => ({
  imageTrash: mocks.imageTrash,
  thumbBytes: mocks.thumbBytes,
  purgeTrashedImage: mocks.purgeTrashedImage,
  restoreTrashedImage: mocks.restoreTrashedImage
}))
vi.mock('../src/api/imageHistory', () => ({ imageHistoryUsage: mocks.imageHistoryUsage }))
vi.mock('../src/api/maintenance', () => ({
  scanOrphans: mocks.scanOrphans,
  trashOrphan: mocks.trashOrphan,
  trashAllOrphans: mocks.trashAllOrphans
}))
vi.mock('../src/ui/blobUrl', () => ({
  makeBlobUrl: mocks.makeBlobUrl,
  releaseBlobUrls: mocks.releaseBlobUrls
}))
vi.mock('../src/ui/feedback', () => ({
  confirmAction: mocks.confirmAction,
  toastOk: mocks.toastOk,
  toastError: mocks.toastError
}))
vi.mock('../src/stores/app', () => ({
  useAppStore: () => ({ setStatus: mocks.setStatus })
}))

import CleanPane from '../src/components/settings/CleanPane.vue'

const TRASH = [
  { file: 'a.png', path: 'C:/t/a.png', code: 'Q1001', slot: '标准件', original: 'a-crop.png', sizeText: '12 KB', time: '今天', canRestore: true },
  { file: 'b.png', path: 'C:/t/b.png', code: 'Q1002', slot: '规格', original: 'b-crop.png', sizeText: '8 KB', time: '昨天', canRestore: false }
]

function mountPane() {
  return mount(CleanPane, { global: { plugins: [ElementPlus] } })
}

beforeEach(() => {
  mocks.imageTrash.mockResolvedValue(TRASH)
  mocks.thumbBytes.mockResolvedValue(new Uint8Array([1, 2, 3]))
  mocks.makeBlobUrl.mockReturnValue('blob:fake')
  mocks.imageHistoryUsage.mockResolvedValue('12 MB')
  mocks.scanOrphans.mockResolvedValue([])
  mocks.confirmAction.mockResolvedValue(true)
})

describe('图片回收站', () => {
  it('进页面就列出回收站里的图，缩略图走 blob URL', async () => {
    const wrapper = mountPane()
    await flushPromises()
    const text = wrapper.text()
    expect(text).toContain('Q1001 · 标准件')
    expect(text).toContain('Q1002 · 规格')
    expect(mocks.thumbBytes).toHaveBeenCalledTimes(2)
    expect(mocks.makeBlobUrl).toHaveBeenCalledTimes(2)
    expect(text).toContain('图片编辑历史占用：12 MB')
  })

  it('第二张不能挂回时按钮是禁用的（后端说那个位置已经被别人占了）', async () => {
    const wrapper = mountPane()
    await flushPromises()
    const rows = wrapper.findAll('.trash-item')
    const restorable = rows[0].findAll('button').filter((b) => b.text() === '挂回')
    const blocked = rows[1].findAll('button').filter((b) => b.text() === '挂回')
    expect(restorable[0].attributes('disabled')).toBeUndefined()
    expect(blocked[0].attributes('disabled')).toBeDefined()
  })

  it('彻底删除要先确认，确认了才调后端', async () => {
    const wrapper = mountPane()
    await flushPromises()
    await wrapper.find('.trash-item').findAll('button')[1].trigger('click')
    await flushPromises()
    expect(mocks.confirmAction).toHaveBeenCalled()
    expect(mocks.purgeTrashedImage).toHaveBeenCalledWith('a.png')
  })

  it('取消确认就什么都不做', async () => {
    mocks.confirmAction.mockResolvedValue(false)
    const wrapper = mountPane()
    await flushPromises()
    await wrapper.find('.trash-item').findAll('button')[1].trigger('click')
    await flushPromises()
    expect(mocks.purgeTrashedImage).not.toHaveBeenCalled()
  })

  it('卸载时把整表 blob URL 还回去（以前挂在设置页上，换标签页不会卸载）', async () => {
    const wrapper = mountPane()
    await flushPromises()
    expect(mocks.releaseBlobUrls).not.toHaveBeenCalled()
    wrapper.unmount()
    expect(mocks.releaseBlobUrls).toHaveBeenCalledTimes(1)
    expect(mocks.releaseBlobUrls.mock.calls[0][0]).toMatchObject({
      'a.png': 'blob:fake',
      'b.png': 'blob:fake'
    })
  })
})

describe('孤儿图片', () => {
  it('还没扫描时「全部移入」是禁用的', async () => {
    const wrapper = mountPane()
    await flushPromises()
    const all = wrapper.findAll('button').filter((b) => b.text() === '全部移入回收站')
    expect(all[0].attributes('disabled')).toBeDefined()
  })

  it('扫出来之后才允许批量清理', async () => {
    mocks.scanOrphans.mockResolvedValue([
      { path: 'C:/d/x.png', rel: 'images/x.png', sizeText: '3 KB' }
    ])
    const wrapper = mountPane()
    await flushPromises()
    await wrapper.findAll('button').filter((b) => b.text() === '扫描')[0].trigger('click')
    await flushPromises()
    expect(mocks.setStatus).toHaveBeenCalledWith('扫到 1 个没人用的图片文件')
    const all = wrapper.findAll('button').filter((b) => b.text() === '全部移入回收站')
    expect(all[0].attributes('disabled')).toBeUndefined()
  })
})
