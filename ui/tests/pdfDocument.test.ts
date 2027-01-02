import { beforeEach, describe, expect, it, vi } from 'vitest'
import { ref } from 'vue'

const mocks = vi.hoisted(() => ({
  pdfOpen: vi.fn(),
  pdfRender: vi.fn(),
  pdfPageIndex: vi.fn(),
  pdfSetOffset: vi.fn(),
  stageContentUri: vi.fn(),
  toastError: vi.fn(),
  toastOk: vi.fn()
}))

vi.mock('../src/api/pdf', () => ({
  pdfOpen: mocks.pdfOpen,
  pdfRender: mocks.pdfRender,
  pdfPageIndex: mocks.pdfPageIndex,
  pdfSetOffset: mocks.pdfSetOffset,
  pdfAttachRects: vi.fn()
}))

vi.mock('../src/api/ipc', () => ({
  errorText: (err: unknown) => String(err)
}))

vi.mock('../src/api/system', () => ({
  stageContentUri: mocks.stageContentUri
}))

vi.mock('../src/ui/feedback', () => ({
  toastError: mocks.toastError,
  toastOk: mocks.toastOk
}))

/** 假的位图：只关心「有没有被归还」。 */
function fakeBitmap() {
  return { width: 1240, height: 1754, close: vi.fn() }
}

let bitmaps: ReturnType<typeof fakeBitmap>[] = []

function setup() {
  const status = ref('')
  const pageNo = ref(0)
  const deps = {
    status,
    pageNo,
    resetRects: vi.fn(),
    refit: vi.fn(),
    scheduleDraw: vi.fn(),
    pageLine: () => 'PAGE-LINE',
    fileName: () => 'manual.pdf'
  }
  return { deps, status, pageNo }
}

async function useDoc(overrides: { pageNo?: number } = {}) {
  const { usePdfDocument } = await import('../src/composables/usePdfDocument')
  const ctx = setup()
  if (overrides.pageNo !== undefined) ctx.pageNo.value = overrides.pageNo
  const doc = usePdfDocument(ctx.deps)
  return { doc, ...ctx }
}

beforeEach(() => {
  vi.clearAllMocks()
  bitmaps = []
  vi.stubGlobal(
    'createImageBitmap',
    vi.fn(async () => {
      const bitmap = fakeBitmap()
      bitmaps.push(bitmap)
      return bitmap
    })
  )
  mocks.pdfRender.mockResolvedValue(new Uint8Array([1, 2, 3]))
  mocks.pdfPageIndex.mockResolvedValue(9)
  mocks.pdfSetOffset.mockImplementation(async (_path: string, value: number) => value)
})

describe('打开 PDF', () => {
  it('按页次跳到对应页，并清掉上一份的裁剪框', async () => {
    mocks.pdfOpen.mockResolvedValue({ path: 'D:\\a.pdf', pages: 100, offset: 4, lastPage: 0 })
    const { doc } = await useDoc({ pageNo: 42 })

    await doc.loadPdf('D:\\a.pdf')

    expect(mocks.pdfPageIndex).toHaveBeenCalledWith(42, 4, 100)
    expect(doc.index.value).toBe(9)
    expect(doc.path.value).toBe('D:\\a.pdf')
    expect(doc.pages.value).toBe(100)
  })

  it('Android content:// 先转存成应用私有路径，再交给 PDF 后端', async () => {
    const staged = '/data/user/0/com.carre.toolbox/files/imported-files/abcdef/手册.pdf'
    mocks.stageContentUri.mockResolvedValue(staged)
    mocks.pdfOpen.mockResolvedValue({ path: staged, pages: 12, offset: 0, lastPage: 0 })
    const { doc } = await useDoc()

    await doc.loadPdf('content://com.android.providers.downloads.documents/document/42')

    expect(mocks.stageContentUri).toHaveBeenCalledWith(
      'content://com.android.providers.downloads.documents/document/42'
    )
    expect(mocks.pdfOpen).toHaveBeenCalledWith(staged)
    expect(doc.path.value).toBe(staged)
    expect(doc.pages.value).toBe(12)
  })

  it('没有页次时用上次翻到的那一页', async () => {
    mocks.pdfOpen.mockResolvedValue({ path: 'D:\\a.pdf', pages: 30, offset: 0, lastPage: 7 })
    const { doc } = await useDoc()

    await doc.loadPdf('D:\\a.pdf')

    expect(doc.index.value).toBe(7)
  })

  it('目标页超出文件范围时夹到最后一页（空的 PDF 也不至于变成 -1）', async () => {
    mocks.pdfOpen.mockResolvedValue({ path: 'D:\\a.pdf', pages: 5, offset: 0, lastPage: 99 })
    const { doc } = await useDoc()

    await doc.loadPdf('D:\\a.pdf')

    expect(doc.index.value).toBe(4)
  })

  it('打不开时写错误文案，状态栏提示换一份', async () => {
    mocks.pdfOpen.mockRejectedValue('文件被占用')
    const { doc, status } = await useDoc()

    await doc.loadPdf('D:\\a.pdf')

    expect(doc.errorMessage.value).toContain('PDF 打不开')
    expect(status.value).toContain('换一份 PDF')
    expect(mocks.toastError).toHaveBeenCalled()
  })
})

describe('翻页', () => {
  it('夹在 0 ~ pages-1 之间', async () => {
    mocks.pdfOpen.mockResolvedValue({ path: 'D:\\a.pdf', pages: 3, offset: 0, lastPage: 0 })
    const { doc } = await useDoc()
    await doc.loadPdf('D:\\a.pdf')

    await doc.gotoPage(99)
    expect(doc.index.value).toBe(2)

    await doc.gotoPage(-5)
    expect(doc.index.value).toBe(0)
  })

  it('已经在目标页且位图还在时不重渲（翻页键按到底不该反复渲染同一页）', async () => {
    mocks.pdfOpen.mockResolvedValue({ path: 'D:\\a.pdf', pages: 3, offset: 0, lastPage: 0 })
    const { doc } = await useDoc()
    await doc.loadPdf('D:\\a.pdf')
    const calls = mocks.pdfRender.mock.calls.length

    await doc.gotoPage(0)

    expect(mocks.pdfRender.mock.calls.length).toBe(calls)
  })

  it('还没打开任何 PDF 时翻页是空操作', async () => {
    const { doc } = await useDoc()

    await doc.gotoPage(3)
    doc.go(1)

    expect(doc.index.value).toBe(0)
    expect(mocks.pdfRender).not.toHaveBeenCalled()
  })
})

describe('渲染的请求号', () => {
  it('迟到的结果被丢掉，并且那张位图会被还回去（不还就是每翻一页漏一张）', async () => {
    mocks.pdfOpen.mockResolvedValue({ path: 'D://a.pdf', pages: 9, offset: 0, lastPage: 0 })
    const { doc } = await useDoc()
    await doc.loadPdf('D://a.pdf')

    // 制造真正的竞态：第 1 页的渲染字节先回来，但它解成位图（createImageBitmap）
    // 的时候第 2 页整条链路已经走完。此时第 1 页的结果既不能覆盖画面，也不能漏掉回收。
    let releaseStale: (value: ReturnType<typeof fakeBitmap>) => void = () => {}
    const staleReady = new Promise<ReturnType<typeof fakeBitmap>>((resolve) => {
      releaseStale = resolve
    })
    const create = vi.fn()
    create.mockReturnValueOnce(staleReady) // 第 1 页：卡在这一步
    create.mockResolvedValueOnce(fakeBitmap()) // 第 2 页：正常完成
    vi.stubGlobal('createImageBitmap', create)

    const slow = doc.gotoPage(1)
    // 让第 1 页走到 createImageBitmap 并卡住，再翻到第 2 页
    await new Promise((resolve) => setTimeout(resolve, 0))
    await doc.gotoPage(2)
    const fresh = doc.bitmap.value

    const stale = fakeBitmap()
    releaseStale(stale)
    await slow

    expect(doc.bitmap.value).toBe(fresh)
    expect(stale.close).toHaveBeenCalled()
  })

  it('渲染失败时清掉位图（旧图留在新页上会裁错地方），并写清是第几页', async () => {
    mocks.pdfOpen.mockResolvedValue({ path: 'D:\\a.pdf', pages: 9, offset: 0, lastPage: 0 })
    const { doc } = await useDoc()
    await doc.loadPdf('D:\\a.pdf')

    mocks.pdfRender.mockRejectedValueOnce('渲染超时')
    await doc.gotoPage(2)

    expect(doc.bitmap.value).toBeNull()
    expect(doc.errorMessage.value).toBe('第 3 页渲染失败：渲染超时')
    expect(doc.rendering.value).toBe(false)
  })
})

describe('页次校准', () => {
  it('对齐到本页：偏移 = 当前 PDF 页 - 手册页次', async () => {
    mocks.pdfOpen.mockResolvedValue({ path: 'D:\\a.pdf', pages: 100, offset: 0, lastPage: 0 })
    const { doc, pageNo } = await useDoc()
    pageNo.value = 40
    await doc.loadPdf('D:\\a.pdf')

    await doc.gotoPage(46)
    mocks.pdfPageIndex.mockResolvedValue(46)
    await doc.calibrate()

    expect(mocks.pdfSetOffset).toHaveBeenCalledWith('D:\\a.pdf', 47 - 40)
    expect(doc.offset.value).toBe(7)
  })

  it('没有页次时不去猜偏移，只提示', async () => {
    mocks.pdfOpen.mockResolvedValue({ path: 'D:\\a.pdf', pages: 100, offset: 0, lastPage: 0 })
    const { doc, status } = await useDoc()
    await doc.loadPdf('D:\\a.pdf')

    await doc.calibrate()

    expect(mocks.pdfSetOffset).not.toHaveBeenCalled()
    expect(status.value).toContain('没有页次')
  })

  it('偏移 ±1 之后跳到页次现在指向的那一页', async () => {
    mocks.pdfOpen.mockResolvedValue({ path: 'D:\\a.pdf', pages: 100, offset: 2, lastPage: 0 })
    const { doc, pageNo } = await useDoc()
    pageNo.value = 30
    await doc.loadPdf('D:\\a.pdf')

    mocks.pdfPageIndex.mockResolvedValue(35)
    await doc.nudgeOffset(1)

    expect(doc.offset.value).toBe(3)
    expect(mocks.pdfPageIndex).toHaveBeenCalledWith(30, 3, 100)
    expect(doc.index.value).toBe(35)
  })

  it('偏移后页次落在文件外面时只提示，不乱跳', async () => {
    mocks.pdfOpen.mockResolvedValue({ path: 'D:\\a.pdf', pages: 100, offset: 0, lastPage: 0 })
    const { doc, pageNo, status } = await useDoc()
    pageNo.value = 30
    await doc.loadPdf('D:\\a.pdf')

    mocks.pdfPageIndex.mockResolvedValue(null)
    await doc.nudgeOffset(-1)

    expect(status.value).toContain('落在文件外面')
  })
})
