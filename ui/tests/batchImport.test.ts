/**
 * 批量导入弹窗：**先预览、再写入**。
 *
 * 这里只钉三件编译期看不出来的事：
 * 1. 预览走的是 `dryRun = true`，写入走 `dryRun = false` —— 两个不能串；
 * 2. 预览没出来之前，「导入」是灰的（否则等于闭着眼睛往用户库里灌数据）；
 * 3. 写完之后发 `imported` 让父组件刷新，并把按钮锁住（防重复写）。
 *
 * 解析规则本身在 core（`connector_library/guess.rs`）与命令层测过了，这里不重测。
 */
import ElementPlus from 'element-plus'
import { flushPromises, mount } from '@vue/test-utils'
import { beforeEach, describe, expect, it, vi } from 'vitest'

import type { ImportResult } from '../src/api/connectorLibrary'

const mocks = vi.hoisted(() => ({
  connectorLibraryImport: vi.fn(),
  toastOk: vi.fn(),
  toastError: vi.fn()
}))

vi.mock('../src/api/connectorLibrary', () => ({ connectorLibraryImport: mocks.connectorLibraryImport }))
vi.mock('../src/ui/feedback', () => ({
  toastOk: mocks.toastOk,
  toastError: mocks.toastError
}))

import BatchImportDialog from '../src/components/connector-library/BatchImportDialog.vue'

function result(over: Partial<ImportResult> = {}): ImportResult {
  return {
    rows: [
      { code: 'DJ7021-6.3-21', kind: '护套', name: '2 孔 6.3 扁平护套（插座）', note: '名称、系列、孔数', status: '新增' },
      { code: 'ZD1', kind: '', name: '', note: 'DJ 以外暂不解析', status: '未识别' }
    ],
    added: 1,
    updated: 0,
    skipped: 1,
    ...over
  }
}

/** 弹窗是 teleport 到 body 的，按钮得从 document 里找。 */
function button(text: string): HTMLButtonElement | undefined {
  return [...document.querySelectorAll('button')].find((item) =>
    item.textContent?.replace(/\s/g, '').includes(text)
  ) as HTMLButtonElement | undefined
}

async function open(): Promise<ReturnType<typeof mount>> {
  const wrapper = mount(BatchImportDialog, {
    props: { modelValue: true },
    global: { plugins: [ElementPlus] }
  })
  await flushPromises()
  return wrapper
}

async function fill(text: string): Promise<void> {
  const area = document.querySelector('textarea')
  expect(area).toBeTruthy()
  ;(area as HTMLTextAreaElement).value = text
  ;(area as HTMLTextAreaElement).dispatchEvent(new Event('input'))
  await flushPromises()
}

describe('批量导入弹窗', () => {
  beforeEach(() => {
    mocks.connectorLibraryImport.mockReset()
    mocks.toastOk.mockReset()
    mocks.toastError.mockReset()
    document.body.innerHTML = ''
  })

  it('预览只算不写，导入才落库', async () => {
    mocks.connectorLibraryImport.mockResolvedValueOnce(result()).mockResolvedValueOnce(result({ skipped: 0 }))
    await open()
    await fill('DJ7021-6.3-21\nZD1')

    button('预览')?.click()
    await flushPromises()
    expect(mocks.connectorLibraryImport).toHaveBeenCalledWith('DJ7021-6.3-21\nZD1', false, true, 'DG')
    // 预览结果里认不出的那行也要露出来
    expect(document.body.textContent).toContain('未识别')

    button('导入1条')?.click()
    await flushPromises()
    expect(mocks.connectorLibraryImport).toHaveBeenLastCalledWith('DJ7021-6.3-21\nZD1', false, false, 'DG')
    expect(mocks.toastOk).toHaveBeenCalled()
  })

  it('没预览之前「导入」是禁用的（不许闭着眼睛写）', async () => {
    await open()
    await fill('DJ7021-6.3-21')

    const commit = button('导入0条')
    expect(commit?.disabled).toBe(true)
    expect(mocks.connectorLibraryImport).not.toHaveBeenCalled()
  })

  it('写完之后发 imported，并把按钮锁住（防重复写）', async () => {
    mocks.connectorLibraryImport.mockResolvedValue(result())
    const wrapper = await open()
    await fill('DJ7021-6.3-21')

    button('预览')?.click()
    await flushPromises()
    button('导入1条')?.click()
    await flushPromises()

    expect(wrapper.emitted('imported')).toHaveLength(1)
    expect(button('导入1条')?.disabled).toBe(true)
  })

  it('勾了「覆盖已存在」就把它传给后端', async () => {
    mocks.connectorLibraryImport.mockResolvedValue(result())
    await open()
    await fill('DJ7021-6.3-21')

    const box = document.querySelector('input[type="checkbox"]') as HTMLInputElement
    box.click()
    await flushPromises()
    button('预览')?.click()
    await flushPromises()

    expect(mocks.connectorLibraryImport).toHaveBeenCalledWith('DJ7021-6.3-21', true, true, 'DG')
  })
})
