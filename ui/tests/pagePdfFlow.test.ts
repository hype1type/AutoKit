/**
 * 导出 PDF 的编排（`usePagePdf`）：**先铺纸预览，用户点头才落盘**。
 *
 * 守的是三件容易在改动中悄悄丢掉的事：
 *
 * - 点菜单**不许**直接弹保存框（那等于又回到"导完才发现不对"）；
 * - 保存框点取消 → 纸面留在原地，不能收起（收了他还得重新点一遍菜单）；
 * - 生成失败也不收纸，让人看清是哪一版出的问题再重试。
 */
import { beforeAll, beforeEach, describe, expect, it, vi } from 'vitest'

const mocks = vi.hoisted(() => ({
  save: vi.fn(),
  print: vi.fn(),
  toastError: vi.fn(),
  toastOk: vi.fn()
}))

vi.mock('@tauri-apps/plugin-dialog', () => ({ save: mocks.save }))
vi.mock('../src/api/print', () => ({ printPagePdf: mocks.print }))
vi.mock('../src/ui/feedback', () => ({ toastError: mocks.toastError, toastOk: mocks.toastOk }))

import type { Entry, PagePayload } from '../src/api/pages'
import { usePagePdf } from '../src/composables/usePagePdf'

const entry = (id: string, 标题: string): Entry =>
  ({ id, 标题, 块: {}, 更新时间: '2026/11/27 10:00' }) as Entry

function payload(entries: Entry[] = [entry('e1', '门锁'), entry('e2', '铰链')]): PagePayload {
  return {
    page: { 格式版本: 1, 名称: '门总成', 图标: '', 模板: '', 说明: '', 条目: entries },
    template: { 格式版本: 1, 名称: '检查表', 说明: '', 单位: '', 块: [] },
    blocks: [],
    columns: {},
    widths: {},
    orphans: [],
    problems: []
  } as PagePayload
}

/** 两帧 rAF 在 jsdom 里不一定会被调度；直接同步回调，`exportNow` 才测得下去。 */
beforeAll(() => {
  vi.stubGlobal('requestAnimationFrame', (cb: FrameRequestCallback) => {
    cb(0)
    return 1
  })
})

beforeEach(() => {
  mocks.save.mockReset()
  mocks.print.mockReset()
  mocks.toastError.mockReset()
  mocks.toastOk.mockReset()
  mocks.print.mockResolvedValue(undefined)
})

describe('preview', () => {
  it('铺纸之后什么都不落盘 —— 保存框不该弹', () => {
    const pdf = usePagePdf({ payload: () => payload(), pageName: () => '门总成' })
    expect(pdf.preview('page')).toBe(true)
    expect(pdf.sheet.value?.entries).toHaveLength(2)
    expect(mocks.save).not.toHaveBeenCalled()
    expect(mocks.print).not.toHaveBeenCalled()
  })

  it('只导当前条目：纸面只有那一条，且标成单条', () => {
    const pdf = usePagePdf({ payload: () => payload(), pageName: () => '门总成' })
    expect(pdf.preview('entry', 'e2')).toBe(true)
    expect(pdf.sheet.value?.entries.map((item) => item.entry.id)).toEqual(['e2'])
    expect(pdf.sheet.value?.single).toBe(true)
  })

  it('这一页没有条目就不铺纸，给一句提示', () => {
    const pdf = usePagePdf({ payload: () => payload([]), pageName: () => '门总成' })
    expect(pdf.preview('page')).toBe(false)
    expect(pdf.sheet.value).toBeNull()
    expect(mocks.toastError).toHaveBeenCalled()
  })

  it('没选条目就导单条 → 拦下，不当成整页打出去', () => {
    const pdf = usePagePdf({ payload: () => payload(), pageName: () => '门总成' })
    expect(pdf.preview('entry')).toBe(false)
    expect(pdf.sheet.value).toBeNull()
  })

  it('页还没加载完（payload 为空）不铺纸', () => {
    const pdf = usePagePdf({ payload: () => null, pageName: () => '门总成' })
    expect(pdf.preview('page')).toBe(false)
    expect(pdf.sheet.value).toBeNull()
  })

  it('已经在预览里了就不重复铺（返回 false，不重置纸面）', () => {
    const pdf = usePagePdf({ payload: () => payload(), pageName: () => '门总成' })
    pdf.preview('page')
    expect(pdf.preview('entry', 'e1')).toBe(false)
    expect(pdf.sheet.value?.entries).toHaveLength(2)
  })
})

describe('侧边栏勾选「不上纸」', () => {
  const block = (键: string, 类型: string) => ({ 键, 类型, 显示名: 键 }) as PagePayload['blocks'][number]
  const withBlocks = () => ({
    ...payload([entry('e1', '门锁')]),
    blocks: [block('a', '文字'), block('b', '图片'), block('t', '表格')]
  })

  it('默认全部上纸；setHiddenKeys 只重铺这一次预览，时间戳不跳', () => {
    const pdf = usePagePdf({ payload: () => withBlocks(), pageName: () => '门总成' })
    pdf.preview('page')
    expect(pdf.hiddenKeys.value).toEqual([])
    expect(pdf.sheet.value?.blocks.map((b) => b.键)).toEqual(['a', 'b'])
    const time = pdf.sheet.value?.time

    pdf.setHiddenKeys(['b', 'b', 't'])

    expect(pdf.hiddenKeys.value).toEqual(['b', 't'])
    expect(pdf.sheet.value?.blocks.map((b) => b.键)).toEqual(['a'])
    expect(pdf.sheet.value?.time).toBe(time)
  })

  it('重新预览从「全部上纸」开始；关闭预览清空勾选', () => {
    const pdf = usePagePdf({ payload: () => withBlocks(), pageName: () => '门总成' })
    pdf.preview('page')
    pdf.setHiddenKeys(['a'])
    pdf.close()
    expect(pdf.hiddenKeys.value).toEqual([])

    pdf.preview('page')
    expect(pdf.hiddenKeys.value).toEqual([])
    expect(pdf.sheet.value?.blocks.map((b) => b.键)).toEqual(['a', 'b'])
  })

  it('导出成功后隐藏集合一起清空', async () => {
    mocks.save.mockResolvedValue('D:/out/门总成.pdf')
    const pdf = usePagePdf({ payload: () => withBlocks(), pageName: () => '门总成' })
    pdf.preview('page')
    pdf.setHiddenKeys(['a'])
    await pdf.exportNow()
    expect(pdf.hiddenKeys.value).toEqual([])
    expect(pdf.sheet.value).toBeNull()
  })
})

describe('exportNow', () => {
  it('没预览就调 === 什么都不做（不许绕过预览偷偷出文件）', async () => {
    const pdf = usePagePdf({ payload: () => payload(), pageName: () => '门总成' })
    await pdf.exportNow()
    expect(mocks.save).not.toHaveBeenCalled()
    expect(mocks.print).not.toHaveBeenCalled()
  })

  it('确认后：弹保存框 → 出图 → 收纸', async () => {
    mocks.save.mockResolvedValue('D:/out/门总成.pdf')
    const pdf = usePagePdf({ payload: () => payload(), pageName: () => '门总成' })
    pdf.preview('page')

    await pdf.exportNow()

    expect(mocks.save).toHaveBeenCalledTimes(1)
    expect(mocks.print).toHaveBeenCalledWith('D:/out/门总成.pdf')
    expect(pdf.sheet.value).toBeNull()
    expect(pdf.busy.value).toBe(false)
  })

  it('保存框点取消 → 纸面留着，用户能再点一次', async () => {
    mocks.save.mockResolvedValue(null)
    const pdf = usePagePdf({ payload: () => payload(), pageName: () => '门总成' })
    pdf.preview('page')

    await pdf.exportNow()

    expect(mocks.print).not.toHaveBeenCalled()
    expect(pdf.sheet.value).not.toBeNull()
    expect(pdf.busy.value).toBe(false)
  })

  it('出图失败 → 不收纸，错误照报', async () => {
    mocks.save.mockResolvedValue('D:/out/a.pdf')
    mocks.print.mockRejectedValue(new Error('WebView 没响应'))
    const pdf = usePagePdf({ payload: () => payload(), pageName: () => '门总成' })
    pdf.preview('page')

    await pdf.exportNow()

    expect(pdf.sheet.value).not.toBeNull()
    expect(pdf.busy.value).toBe(false)
    expect(mocks.toastError).toHaveBeenCalled()
  })
})

describe('close', () => {
  it('收起纸面', () => {
    const pdf = usePagePdf({ payload: () => payload(), pageName: () => '门总成' })
    pdf.preview('page')
    pdf.close()
    expect(pdf.sheet.value).toBeNull()
  })

  it('生成中不许关（否则留下半截文件）', async () => {
    mocks.save.mockImplementation(() => new Promise(() => {}))
    const pdf = usePagePdf({ payload: () => payload(), pageName: () => '门总成' })
    pdf.preview('page')

    void pdf.exportNow()
    expect(pdf.busy.value).toBe(true)

    pdf.close()
    expect(pdf.sheet.value).not.toBeNull()
  })
})
