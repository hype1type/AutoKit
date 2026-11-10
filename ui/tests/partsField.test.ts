/**
 * 「标准件」块（`PartsField.vue`）—— 只测这一轮改的三件事：
 * 1. 输入完整件号（`YQ257B1016TF2`）能解析出来，回车加的是**整串**；
 * 2. 只有一个件时右栏也出图（型号要先去目录换成编号才问得到图）；
 * 3. 输入本身就是目录编号时不额外多一行「整串」。
 */
import ElementPlus from 'element-plus'
import { createPinia } from 'pinia'
import { flushPromises, mount } from '@vue/test-utils'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'

const mocks = vi.hoisted(() => ({
  searchCatalog: vi.fn(),
  partAssist: vi.fn(),
  partsJoinLine: vi.fn(),
  parsePartsText: vi.fn(),
  threadPartName: vi.fn(),
  threadPitches: vi.fn(),
  slotImages: vi.fn(),
  imageBytes: vi.fn(),
  openImageWindow: vi.fn(async () => true),
  copyText: vi.fn(),
  readClipboardText: vi.fn(),
  setStatus: vi.fn(),
  requestNav: vi.fn(),
  toastError: vi.fn(),
  toastOk: vi.fn()
}))

vi.mock('../src/api/catalog', () => ({ searchCatalog: mocks.searchCatalog }))
vi.mock('../src/api/clipboard', () => ({
  copyText: mocks.copyText,
  readClipboardText: mocks.readClipboardText
}))
vi.mock('../src/api/image', () => ({
  slotImages: mocks.slotImages,
  imageBytes: mocks.imageBytes
}))
vi.mock('../src/api/imageWindow', () => ({ openImageWindow: mocks.openImageWindow }))
vi.mock('../src/api/parts', () => ({
  parsePartsText: mocks.parsePartsText,
  partAssist: mocks.partAssist,
  partsJoinLine: mocks.partsJoinLine,
  threadPartName: mocks.threadPartName,
  threadPitches: mocks.threadPitches
}))
vi.mock('../src/stores/app', () => ({
  useAppStore: () => ({ setStatus: mocks.setStatus, requestNav: mocks.requestNav })
}))
vi.mock('../src/ui/feedback', () => ({
  toastError: mocks.toastError,
  toastOk: mocks.toastOk
}))
// 图片字节 → blob URL 这一步和本组件无关，直接给个假 URL，免得依赖 jsdom 的 createObjectURL
vi.mock('../src/ui/blobUrl', () => ({
  makeBlobUrl: () => 'blob:test',
  releaseBlobUrl: vi.fn()
}))

import PartsField from '../src/components/pages/PartsField.vue'

/** 目录信息：只填测试用得到的字段。 */
function assist(code: string, name: string) {
  return { code, name, autoDiameter: null, standard: 'QC/T 864', page: 243 }
}

let wrapper: ReturnType<typeof mount> | null = null

function mountIt(value: string[] = [], readonly = false) {
  wrapper = mount(PartsField, {
    props: { blockKey: '标准件', modelValue: value, readonly },
    global: { plugins: [ElementPlus, createPinia()] }
  })
  return wrapper
}

beforeEach(() => {
  mocks.searchCatalog.mockResolvedValue([])
  mocks.partsJoinLine.mockImplementation(async (model: string, name: string) =>
    name ? `${model}\t${name}` : model
  )
  mocks.parsePartsText.mockResolvedValue([])
  mocks.threadPitches.mockResolvedValue([])
  mocks.threadPartName.mockResolvedValue('')
  mocks.slotImages.mockResolvedValue({ code: '', slots: [] })
  mocks.imageBytes.mockResolvedValue(new ArrayBuffer(4))
})

afterEach(() => {
  wrapper?.unmount()
  wrapper = null
})

describe('PartsField', () => {
  it('输入完整件号：目录搜不到也能解析，点一下加的是整串', async () => {
    mocks.searchCatalog.mockResolvedValue([])
    mocks.partAssist.mockResolvedValue(assist('Q257B', '六角法兰面螺栓'))

    const w = mountIt()
    await w.find('input').setValue('YQ257B1016TF2')
    await flushPromises()

    // 解析走的是 part_assist（和「标准件解析」同一套规则），不是目录搜索
    expect(mocks.searchCatalog).toHaveBeenCalledWith('YQ257B1016TF2', 12)
    expect(mocks.partAssist).toHaveBeenCalledWith('YQ257B1016TF2')

    const hit = w.findAll('.hit')
    expect(hit).toHaveLength(1)
    expect(hit[0].find('.code').text()).toBe('YQ257B1016TF2')
    expect(hit[0].text()).toContain('六角法兰面螺栓')

    await hit[0].trigger('click')
    await flushPromises()
    // 存的是输入的整串（规格后缀不丢），不是目录编号
    expect(w.emitted('update:modelValue')?.at(-1)?.[0]).toEqual(['YQ257B1016TF2'])
  })

  it('回车同样加整串（搜索结果还没回来也不耽误）', async () => {
    mocks.searchCatalog.mockResolvedValue([])
    mocks.partAssist.mockResolvedValue(assist('Q257B', '六角法兰面螺栓'))

    const w = mountIt()
    const input = w.find('input')
    await input.setValue('YQ257B1016TF2')
    await input.trigger('keyup.enter')
    await flushPromises()

    expect(w.emitted('update:modelValue')?.at(-1)?.[0]).toEqual(['YQ257B1016TF2'])
  })

  it('输入就是目录编号时不多出一行「整串」', async () => {
    mocks.searchCatalog.mockResolvedValue([
      { code: 'Q320', name: '六角头螺栓', standard: '', remark: '', page: 1, group: '', category: '3', slots: {} }
    ])

    const w = mountIt()
    await w.find('input').setValue('Q320')
    await flushPromises()

    expect(mocks.partAssist).not.toHaveBeenCalled()
    const hit = w.findAll('.hit')
    expect(hit).toHaveLength(1)
    expect(hit[0].find('.code').text()).toBe('Q320')
  })

  it('只有一个件时右栏也出图（先把型号换成目录编号再问图）', async () => {
    mocks.partAssist.mockResolvedValue(assist('Q320', '六角头螺栓'))
    mocks.slotImages.mockResolvedValue({
      code: 'Q320',
      slots: [
        { slot: '装配图', path: '/img/asm.png', owner: null, bytes: 1, rotation: 0, note: '', page: 1 },
        { slot: '标准件', path: '/img/std.png', owner: null, bytes: 1, rotation: 0, note: '', page: 2 }
      ]
    })

    const w = mountIt(['Q3201016'])
    await flushPromises()

    // 拿目录编号问图，不是拿完整件号
    expect(mocks.slotImages).toHaveBeenCalledWith('Q320')
    const img = w.find('img.thumb-img')
    expect(img.exists()).toBe(true)
    expect(img.attributes('src')).toBe('blob:test')
    // 点缩略图开独立大图窗口，标准件排第一
    await w.find('img.thumb-img').trigger('click')
    await flushPromises()
    expect(mocks.openImageWindow).toHaveBeenCalledWith(['/img/std.png', '/img/asm.png'], 0, 'Q3201016')
  })
})
