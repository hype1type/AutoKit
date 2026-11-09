/**
 * 草稿保存语义：只有三条路 —— 显式保存、离开时问、标脏。
 *
 * 以前还有第四条（查看态静默写盘），这次专门钉住它不许回来：
 * 查看态改内容只能把 `dirty` 置上，一个字节都不许写盘。
 */
import { describe, expect, it, vi, beforeEach } from 'vitest'
import { ref } from 'vue'

import type { Entry, PagePayload } from '../src/api/pages'

const saveEntry = vi.fn()
const askSaveChanges = vi.fn()

vi.mock('../src/api/pages', () => ({
  saveEntry: (...args: unknown[]) => saveEntry(...args)
}))

vi.mock('../src/ui/feedback', () => ({
  askSaveChanges: (...args: unknown[]) => askSaveChanges(...args),
  toastError: vi.fn(),
  toastOk: vi.fn()
}))

const { usePageDraft } = await import('../src/composables/usePageDraft')

function entry(id: string, name: string): Entry {
  return { id, 标题: name, 块: { 名称: name }, 表: [], 表列: [], 更新时间: '2026-11-09 20:00:00' } as Entry
}

async function setup(draftEntry = entry('e1', '甲')) {
  const payload = ref<PagePayload | null>({
    page: { 名称: '页', 条目: [draftEntry] },
    blocks: [],
    orphans: [],
    template: null
  } as unknown as PagePayload)

  const status = vi.fn()
  const api = usePageDraft({
    pageName: () => '页',
    payload,
    entries: () => payload.value?.page.条目 ?? [],
    titleFrom: () => '',
    status
  })
  await api.selectEntry(draftEntry.id)
  return { api, payload, status }
}

beforeEach(() => {
  saveEntry.mockReset()
  askSaveChanges.mockReset()
  saveEntry.mockImplementation(async (pageName: string, next: Entry) => ({
    page: { 名称: pageName, 条目: [next] },
    blocks: [],
    orphans: [],
    template: null
  }))
})

describe('条目草稿的保存语义', () => {
  it('查看态改内容只标脏，绝不写盘', async () => {
    const { api } = await setup()
    expect(api.mode.value).toBe('view')

    api.draft.value!.块 = { 名称: '乙' }
    api.onEntryChange()
    await Promise.resolve()

    expect(api.dirty.value).toBe(true)
    expect(saveEntry).not.toHaveBeenCalled()
  })

  it('离开时选「保存」：先落盘再放行', async () => {
    const { api } = await setup()
    api.onEntryChange()
    askSaveChanges.mockResolvedValue('save')

    const allowed = await api.leaveDraft('切换条目')

    expect(allowed).toBe(true)
    expect(saveEntry).toHaveBeenCalledTimes(1)
    expect(api.dirty.value).toBe(false)
  })

  it('离开时选「不保存」：放行但不写盘', async () => {
    const { api } = await setup()
    api.onEntryChange()
    askSaveChanges.mockResolvedValue('discard')

    expect(await api.leaveDraft('关闭窗口')).toBe(true)
    expect(saveEntry).not.toHaveBeenCalled()
    expect(api.dirty.value).toBe(false)
  })

  it('离开时关掉弹框 = 别走：不切条目、脏标记还在', async () => {
    const { api } = await setup()
    api.onEntryChange()
    askSaveChanges.mockResolvedValue('cancel')

    expect(await api.selectEntry('e2')).toBe(false)
    expect(saveEntry).not.toHaveBeenCalled()
    expect(api.dirty.value).toBe(true)
    expect(api.draft.value?.id).toBe('e1')
  })

  it('没有改动就不问（切条目不该每次都弹框）', async () => {
    const { api } = await setup()
    await api.selectEntry('e2')
    expect(askSaveChanges).not.toHaveBeenCalled()
  })
})
