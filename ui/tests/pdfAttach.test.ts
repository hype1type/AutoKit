import { beforeEach, describe, expect, it, vi } from 'vitest'
import { ref } from 'vue'

import type { BatchRect } from '../src/ui/pdfSlots'

const mocks = vi.hoisted(() => ({
  attach: vi.fn(),
  emit: vi.fn(),
  toastOk: vi.fn(),
  toastError: vi.fn()
}))

vi.mock('../src/api/pdf', () => ({
  pdfAttachRects: mocks.attach
}))

vi.mock('../src/api/ipc', () => ({
  errorText: (err: unknown) => String(err)
}))

vi.mock('../src/ui/feedback', () => ({
  toastOk: mocks.toastOk,
  toastError: mocks.toastError
}))

vi.mock('@tauri-apps/api/event', () => ({
  emit: mocks.emit
}))

const { usePdfAttach } = await import('../src/composables/usePdfAttach')

function rect(slot: BatchRect['slot'], page = 0): BatchRect {
  return { page, x: 0.1, y: 0.1, w: 0.2, h: 0.3, slot }
}

function setup(patch: { code?: string; path?: string; pageNo?: number; rects?: BatchRect[] } = {}) {
  const status = ref('')
  const state = {
    code: ref(patch.code ?? 'Q1001'),
    path: ref(patch.path ?? '/manual/a.pdf'),
    pageNo: ref(patch.pageNo ?? 0),
    rects: ref<BatchRect[]>(patch.rects ?? [rect('标准件'), rect('标准件'), rect('规格')]),
    status,
    scheduleDraw: vi.fn()
  }
  const attach = usePdfAttach(state)
  return { ...state, ...attach }
}

beforeEach(() => {
  mocks.attach.mockReset()
  mocks.emit.mockReset()
  mocks.toastOk.mockReset()
  mocks.toastError.mockReset()
})

describe('attach：先拦住不成立的调用', () => {
  it('没有 PDF 就不发请求，状态栏提示先去打开', async () => {
    const s = setup({ path: '' })
    await s.attach()
    expect(mocks.attach).not.toHaveBeenCalled()
    expect(s.status.value).toContain('还没有打开 PDF')
  })

  it('一个框都没拖过就点「生成」，提示去拖一下', async () => {
    const s = setup({ rects: [] })
    await s.attach()
    expect(mocks.attach).not.toHaveBeenCalled()
    expect(s.status.value).toContain('还没有框任何区域')
  })

  it('编号是空的就不知道该挂给谁', async () => {
    const s = setup({ code: '' })
    await s.attach()
    expect(mocks.attach).not.toHaveBeenCalled()
    expect(s.status.value).toContain('编号是空的')
  })
})

describe('attach：成功', () => {
  it('同一槽位的块合成一批，页次没录就传 null', async () => {
    mocks.attach.mockResolvedValue([{ slot: '标准件', width: 100, height: 200, count: 2 }])
    const s = setup()
    await s.attach()

    const [, path, pageNo, batches] = mocks.attach.mock.calls[0]
    expect(path).toBe('/manual/a.pdf')
    expect(pageNo).toBeNull()
    expect(batches).toHaveLength(2)
    expect(batches[0].rects).toHaveLength(2)
  })

  it('挂上之后清空框，并把每个槽位广播给目录窗口', async () => {
    mocks.attach.mockResolvedValue([
      { slot: '标准件', width: 100, height: 200, count: 2 },
      { slot: '规格', width: 80, height: 60, count: 1 }
    ])
    const s = setup()
    await s.attach()

    expect(s.rects.value).toEqual([])
    expect(s.scheduleDraw).toHaveBeenCalled()
    expect(mocks.emit.mock.calls.map((call) => call[1].slot)).toEqual(['标准件', '规格'])
    expect(mocks.toastOk).toHaveBeenCalled()
    expect(s.attaching.value).toBe(false)
  })

  it('广播挂了不算失败：图已经挂上去了，别提成功为失败', async () => {
    mocks.attach.mockResolvedValue([{ slot: '标准件', width: 100, height: 200, count: 2 }])
    mocks.emit.mockRejectedValue(new Error('no channel'))
    const s = setup()
    await s.attach()

    expect(s.rects.value).toEqual([])
    expect(mocks.toastError).not.toHaveBeenCalled()
    expect(s.status.value).toContain('已挂上')
  })
})

describe('attach：失败', () => {
  it('框必须留着（再框一遍几十秒就没了）', async () => {
    mocks.attach.mockRejectedValue(new Error('磁盘满了'))
    const s = setup()
    const before = s.rects.value.length
    await s.attach()

    expect(s.rects.value).toHaveLength(before)
    expect(s.status.value).toContain('磁盘满了')
    expect(s.status.value).toContain('框还留着')
    expect(s.attaching.value).toBe(false)
  })

  it('合成过程中再点一次不会发第二个请求', async () => {
    let finish: (rows: unknown[]) => void = () => {}
    mocks.attach.mockReturnValue(
      new Promise((resolve) => {
        finish = resolve
      })
    )
    const s = setup()
    const first = s.attach()
    await s.attach()
    expect(mocks.attach).toHaveBeenCalledTimes(1)
    finish([])
    await first
  })
})
