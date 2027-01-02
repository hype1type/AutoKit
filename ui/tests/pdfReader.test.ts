import { describe, expect, it } from 'vitest'

import type { PdfReaderPage, PdfReaderText } from '../src/api/pdf'
import {
  classifyReaderTexts,
  compilePattern,
  defaultReaderConfig,
  holdZoomOnResize,
  normalizeReaderConfig,
  splitPatterns,
  tightenShxRect,
  validateReaderConfig,
  type ReaderCategory,
  type ReaderConfig
} from '../src/ui/pdfReader'
import type { SignalRule } from '../src/ui/signalRules'
import {
  computeDetailRectFor,
  detailCoversViewport,
  minimapGrabOffset,
  minimapMarkersFor,
  minimapPanForPoint,
  normalizeRecentPdfs,
  recentPdfName,
  rememberRecentPdf,
  removeRecentPdf
} from '../src/ui/pdfReaderDisplay'
import { resolvePdfSource } from '../src/ui/pdfSource'

function text(id: number, content: string, x = id * 10): PdfReaderText {
  return {
    id,
    text: content,
    rect: { x, y: 20 + id, w: 30, h: 10 },
    rotation: 0,
    subtype: 'FreeText'
  }
}

function rule(code: string, extra: Partial<SignalRule> = {}): SignalRule {
  return { code, standard: '测试', aliases: [], desc: code, ...extra }
}

describe('读图分类：有序规则链、互斥归类、同文本聚合', () => {
  it('默认分类顺序是 线号（端子）→ 方位 → 器件名称 → 其他', () => {
    const cfg = defaultReaderConfig()
    expect(cfg.categories.map((c) => c.kind)).toEqual(['terminal', 'regex', 'regex', 'fallback'])
    expect(cfg.categories[0].name).toBe('线号')
    expect(cfg.categories[0].patterns.length).toBeGreaterThan(0)
    expect(cfg.categories[cfg.categories.length - 1].name).toBe('其他')
  })

  it('端子号先经过正则粗筛：正则不通过时不做端子匹配，落入后面的分类', () => {
    const cats: ReaderCategory[] = [
      { id: 'wire', name: '线号', kind: 'terminal', patterns: ['^[0-9]+$'] },
      { id: 'other', name: '其他', kind: 'fallback', patterns: [] }
    ]
    // 12-345 归一化后本来能按 12 + 345 命中的；但正则 ^[0-9]+$ 先把它挡掉
    const buckets = classifyReaderTexts([text(1, '12-345')], cats, [rule('12')], 'exact-then-prefix')
    expect(buckets.find((b) => b.category.kind === 'terminal')!.groups).toHaveLength(0)
    expect(buckets.find((b) => b.category.kind === 'fallback')!.groups.map((g) => g.text)).toEqual([
      '12-345'
    ])
  })

  it('端子号正则通过后才查端子代号册：过了正则但册里认不出仍不算线号', () => {
    const cats: ReaderCategory[] = [
      { id: 'wire', name: '线号', kind: 'terminal', patterns: ['^[0-9]+$'] },
      { id: 'other', name: '其他', kind: 'fallback', patterns: [] }
    ]
    const buckets = classifyReaderTexts([text(1, '99999')], cats, [rule('12')], 'exact-then-prefix')
    expect(buckets.find((b) => b.category.kind === 'terminal')!.groups).toHaveLength(0)
    expect(buckets.find((b) => b.category.kind === 'fallback')!.groups.map((g) => g.text)).toEqual([
      '99999'
    ])
  })

  it('先命中先归类：左前归方位，不再被后面的中文器件正则抢走', () => {
    const cfg = defaultReaderConfig()
    const rules = [rule('12')]
    const buckets = classifyReaderTexts(
      [text(1, '左前'), text(2, '左前门控模块'), text(3, '12345'), text(4, 'ABC')],
      cfg.categories,
      rules,
      'exact-then-prefix'
    )
    const byName = Object.fromEntries(buckets.map((b) => [b.category.name, b.groups.map((g) => g.text)]))
    expect(byName['方位']).toEqual(['左前'])
    expect(byName['器件名称']).toEqual(['左前门控模块'])
    expect(byName['线号']).toEqual(['12345'])
    expect(byName['其他']).toEqual(['ABC'])
  })

  it('同一文字在多处出现时聚合为一个组，按出现顺序保留所有位置', () => {
    const cfg = defaultReaderConfig()
    const buckets = classifyReaderTexts(
      [text(1, '左前', 10), text(2, '左前', 100), text(3, '左前', 200)],
      cfg.categories,
      [],
      'exact-then-prefix'
    )
    const orient = buckets.find((b) => b.category.name === '方位')!
    expect(orient.groups).toHaveLength(1)
    expect(orient.groups[0].text).toBe('左前')
    expect(orient.groups[0].occurrences.map((o) => o.item.id)).toEqual([1, 2, 3])
    expect(orient.total).toBe(3)
  })

  it('线号分类走端子代号解析：12345 带出 12 前缀解析结果', () => {
    const cfg = defaultReaderConfig()
    const buckets = classifyReaderTexts([text(1, '12345')], cfg.categories, [rule('12')], 'exact-then-prefix')
    const wire = buckets.find((b) => b.category.kind === 'terminal')!
    expect(wire.groups).toHaveLength(1)
    expect(wire.groups[0].terminal?.rule.code).toBe('12')
    expect(wire.groups[0].terminal?.mode).toBe('prefix')
    expect(wire.groups[0].terminal?.serial).toBe('345')
  })

  it('仅全匹配模式下 12345 不算线号，落入其他兜底', () => {
    const cfg = defaultReaderConfig()
    const buckets = classifyReaderTexts([text(1, '12345')], cfg.categories, [rule('12')], 'exact-only')
    expect(buckets.find((b) => b.category.kind === 'terminal')!.groups).toHaveLength(0)
    expect(buckets.find((b) => b.category.kind === 'fallback')!.groups.map((g) => g.text)).toEqual([
      '12345'
    ])
  })

  it('分类顺序可调整：把器件名称挪到方位前面后，左前会被器件名称命中', () => {
    const cfg = defaultReaderConfig()
    const cats = cfg.categories.map((c) => ({ ...c, patterns: [...c.patterns] }))
    const orientation = cats.find((c) => c.id === 'orientation')!
    const device = cats.find((c) => c.id === 'device')!
    const reordered: ReaderCategory[] = [
      cats[0],
      device,
      orientation,
      cats[3]
    ]
    const buckets = classifyReaderTexts([text(1, '左前')], reordered, [], 'exact-then-prefix')
    const nonEmpty = buckets.filter((b) => b.groups.length)
    expect(nonEmpty).toHaveLength(1)
    expect(nonEmpty[0].category.name).toBe('器件名称')
  })

  it('非法正则不匹配但不崩，文字落入其他', () => {
    const cats: ReaderCategory[] = [
      { id: 'wire', name: '线号', kind: 'terminal', patterns: [] },
      { id: 'broken', name: '坏规则', kind: 'regex', patterns: ['[', '另一条坏规则('] },
      { id: 'other', name: '其他', kind: 'fallback', patterns: [] }
    ]
    const buckets = classifyReaderTexts([text(1, 'ABC')], cats, [], 'exact-then-prefix')
    expect(buckets.find((b) => b.category.id === 'broken')!.groups).toHaveLength(0)
    expect(buckets.find((b) => b.category.id === 'other')!.groups.map((g) => g.text)).toEqual(['ABC'])
  })

  it('空文本直接忽略，不进入任何分类', () => {
    const cfg = defaultReaderConfig()
    const buckets = classifyReaderTexts([text(1, '   ')], cfg.categories, [], 'exact-then-prefix')
    expect(buckets.every((b) => b.total === 0)).toBe(true)
  })
})

describe('分类配置校验与归一', () => {
  it('空表达式 / 非法正则 / 兜底不在最后 都会报错', () => {
    const cfg: ReaderConfig = {
      matchMode: 'exact-then-prefix',
      marginMm: 4,
      categories: [
        { id: 'wire', name: '线号', kind: 'terminal', patterns: [] },
        { id: 'bad', name: '坏', kind: 'regex', patterns: [''] },
        { id: 'bad2', name: '非法', kind: 'regex', patterns: ['['] },
        { id: 'other', name: '其他', kind: 'fallback', patterns: [] }
      ]
    }
    const errors = validateReaderConfig(cfg)
    expect(errors.some((e) => e.includes('为空'))).toBe(true)
    expect(errors.some((e) => e.includes('不合法'))).toBe(true)
  })

  it('线号正则也参与校验：空表达式或非法正则拦保存', () => {
    const empty: ReaderConfig = {
      matchMode: 'exact-then-prefix',
      marginMm: 4,
      categories: [
        { id: 'wire', name: '线号', kind: 'terminal', patterns: [] },
        { id: 'other', name: '其他', kind: 'fallback', patterns: [] }
      ]
    }
    expect(validateReaderConfig(empty).some((e) => e.includes('线号') && e.includes('至少写一条'))).toBe(true)
    const bad: ReaderConfig = {
      ...empty,
      categories: [
        { id: 'wire', name: '线号', kind: 'terminal', patterns: ['['] },
        { id: 'other', name: '其他', kind: 'fallback', patterns: [] }
      ]
    }
    expect(validateReaderConfig(bad).some((e) => e.includes('线号') && e.includes('不合法'))).toBe(true)
  })

  it('正则分类必须有名称且至少一条表达式', () => {
    const cfg: ReaderConfig = {
      matchMode: 'exact-only',
      marginMm: 4,
      categories: [
        { id: 'wire', name: '线号', kind: 'terminal', patterns: [] },
        { id: 'x', name: '  ', kind: 'regex', patterns: [] },
        { id: 'other', name: '其他', kind: 'fallback', patterns: [] }
      ]
    }
    const errors = validateReaderConfig(cfg)
    expect(errors.some((e) => e.includes('缺少名称'))).toBe(true)
    expect(errors.some((e) => e.includes('至少写一条'))).toBe(true)
  })

  it('归一化保证线号与兜底存在，并把兜底挪到最后', () => {
    const raw = {
      matchMode: 'exact-only',
      marginMm: 8,
      categories: [
        { id: 'other', name: '其他', kind: 'fallback', patterns: [] },
        { id: 'foo', name: '器件', kind: 'regex', patterns: ['^X'] }
      ]
    }
    const cfg = normalizeReaderConfig(raw)
    expect(cfg.matchMode).toBe('exact-only')
    expect(cfg.marginMm).toBe(8)
    expect(cfg.categories[0].kind).toBe('terminal')
    expect(cfg.categories[0].patterns.length).toBeGreaterThan(0)
    expect(cfg.categories[cfg.categories.length - 1].kind).toBe('fallback')
    expect(cfg.categories.some((c) => c.id === 'foo')).toBe(true)
  })

  it('损坏的本地配置退回默认值', () => {
    const cfg = normalizeReaderConfig('not-an-object')
    expect(cfg.categories).toHaveLength(4)
  })

  it('splitPatterns 去空行并 trim，compilePattern 非法时返回错误', () => {
    expect(splitPatterns('  ^A$ \n\n ^B$ ')).toEqual(['^A$', '^B$'])
    expect(compilePattern('^A$').ok).toBe(true)
    const bad = compilePattern('[')
    expect(bad.ok).toBe(false)
  })
})

describe('读图小地图：选中文本的全部位置用圆点标出', () => {
  const meta = {
    index: 0,
    width: 100,
    height: 100,
    rotation: 0,
    view: { x: 0, y: 0, w: 100, h: 100 },
    content: { x: 0, y: 0, w: 100, h: 100 },
    trimmed: false,
    texts: [],
    annotationTotal: 0,
    annotationSubtypes: []
  }

  function occurrence(id: number, x: number) {
    const item = text(id, '左前', x)
    return { item, text: item.text, terminal: null }
  }

  it('全部出现位置都生成标记，只有当前项是 active', () => {
    const marks = minimapMarkersFor(meta, [occurrence(1, 10), occurrence(2, 50), occurrence(3, 80)], 2)
    expect(marks.map((m) => m.id)).toEqual([1, 2, 3])
    expect(marks.filter((m) => m.active).map((m) => m.id)).toEqual([2])
    // 框中心 = x + inset 2.4 + (30 - inset*2)/2 = x + 15
    expect(marks[0].left).toBe('25%')
    expect(marks[1].left).toBe('65%')
  })

  it('当前项为空时没有红色标记，但浅色位置仍然保留', () => {
    const marks = minimapMarkersFor(meta, [occurrence(1, 10)], null)
    expect(marks).toHaveLength(1)
    expect(marks[0].active).toBe(false)
  })

  it('拖动小地图按指针位置换算平移量', () => {
    const next = minimapPanForPoint(meta, 4, 2, 400, 300, 0.25, 0.75)
    expect(next).toEqual({ panX: 200, panY: -200 })
  })

  it('从当前视野框内按下时保留抓取偏移，不跳到手指中心', () => {
    const offset = minimapGrabOffset(meta, 4, 2, 400, 300, 0, 0, 0.62, 0.5)
    expect(offset.dx).toBeCloseTo(0.12)
    expect(offset.dy).toBeCloseTo(0)
    const next = minimapPanForPoint(meta, 4, 2, 400, 300, 0.72, 0.5, offset.dx, offset.dy)
    expect(next?.panX).toBeCloseTo(-80)
    expect(next?.panY).toBeCloseTo(0)
  })

  it('从视野框外按下时直接以指针位置居中', () => {
    const offset = minimapGrabOffset(meta, 4, 2, 400, 300, 0, 0, 0.95, 0.95)
    expect(offset).toEqual({ dx: 0, dy: 0 })
    const next = minimapPanForPoint(meta, 4, 2, 400, 300, 0.95, 0.95, offset.dx, offset.dy)
    expect(next?.panX).toBeCloseTo(-360)
    expect(next?.panY).toBeCloseTo(-360)
  })
})

describe('读图历史：最近打开记录归一与排序', () => {
  it('去掉空值 / 非字符串 / 重复项，并限制条数', () => {
    expect(normalizeRecentPdfs(['a.pdf', '', 'a.pdf', 3, 'b.pdf'], 2)).toEqual(['a.pdf', 'b.pdf'])
    expect(normalizeRecentPdfs('bad')).toEqual([])
  })

  it('重新打开已存在路径时挪到最前，不重复', () => {
    expect(rememberRecentPdf(['a.pdf', 'b.pdf', 'c.pdf'], 'b.pdf')).toEqual([
      'b.pdf',
      'a.pdf',
      'c.pdf'
    ])
    expect(rememberRecentPdf(['a.pdf', 'b.pdf'], 'c.pdf', 2)).toEqual(['c.pdf', 'a.pdf'])
  })

  it('移除一条记录，文件名取路径最后一段', () => {
    expect(removeRecentPdf(['a.pdf', 'b.pdf'], 'a.pdf')).toEqual(['b.pdf'])
    expect(recentPdfName('E:\\Software\\pdf\\drawing.pdf')).toBe('drawing.pdf')
    expect(recentPdfName('/storage/emulated/0/drawing.pdf')).toBe('drawing.pdf')
  })
})

describe('安卓 content:// PDF 路径转存', () => {
  it('content:// 先交给 stageContentUri 转成真实路径再返回', async () => {
    const stage = async (uri: string) => `/data/user/0/app/files/imported-files/${uri.length}/手册.pdf`
    const uri = 'content://com.android.providers.downloads.documents/document/1'
    await expect(resolvePdfSource(uri, stage)).resolves.toBe(
      `/data/user/0/app/files/imported-files/${uri.length}/手册.pdf`
    )
  })

  it('桌面真实路径 / 已转存的历史路径原样返回，不触发转存', async () => {
    const stage = async () => {
      throw new Error('不该调用转存')
    }
    await expect(resolvePdfSource('D:\\手册\\图纸.pdf', stage)).resolves.toBe('D:\\手册\\图纸.pdf')
    await expect(
      resolvePdfSource('/data/user/0/app/files/imported-files/abc/a.pdf', stage)
    ).resolves.toBe('/data/user/0/app/files/imported-files/abc/a.pdf')
  })

  it('转存失败时把错误抛给调用方，不拿 content:// 去开后端', async () => {
    const stage = async () => {
      throw new Error('打不开所选文件')
    }
    await expect(resolvePdfSource('content://x', stage)).rejects.toThrow('打不开所选文件')
  })
})

describe('读图高亮框：Square 批注收紧到文字外一点点', () => {
  it('大标题：剪掉批注外框四周的固定留白，只往外留约 1.1pt', () => {
    const r = tightenShxRect({ x: 100, y: 50, w: 53, h: 26 })
    expect(r.x).toBeCloseTo(102.5)
    expect(r.y).toBeCloseTo(51.15)
    expect(r.w).toBeCloseTo(49.1)
    expect(r.h).toBeCloseTo(22.1)
  })

  it('小数字框：按比例封顶，不会把自己剪穿', () => {
    const r = tightenShxRect({ x: 10, y: 20, w: 7, h: 8 })
    expect(r.x).toBeCloseTo(12.38)
    expect(r.y).toBeCloseTo(21.15)
    expect(r.w).toBeCloseTo(3.22)
    expect(r.h).toBeCloseTo(4.13)
    expect(r.w).toBeGreaterThan(0.5)
    expect(r.h).toBeGreaterThan(0.5)
  })

  it('极小框保留最小尺寸，不出现负宽高', () => {
    const r = tightenShxRect({ x: 0, y: 0, w: 1, h: 1 })
    expect(r.w).toBeGreaterThanOrEqual(0.5)
    expect(r.h).toBeGreaterThanOrEqual(0.5)
  })
})

describe('高清层覆盖范围：缩小 / 小幅平移时不露出模糊底图', () => {
  const meta = {
    index: 0,
    view: { x: 0, y: 0, w: 2384, h: 1684 }
  } as unknown as PdfReaderPage
  const fitScale = 0.23
  const dpr = 1.5
  const rect = computeDetailRectFor(meta, 4, 0, 0, fitScale, 800, 420)
  const targetW = Math.round(rect!.w * fitScale * 4 * dpr)
  const density = targetW / rect!.w

  it('在 4 倍下渲染的高清层，缩到 3 倍仍然盖满整个视口', () => {
    expect(rect).not.toBeNull()
    expect(detailCoversViewport(meta, 3, rect, density, fitScale, 800, 420, 0, 0, dpr)).toBe(true)
  })

  it('左右平移 0.4 屏仍在覆盖范围内，平移 1 屏则需要重绘', () => {
    expect(detailCoversViewport(meta, 4, rect, density, fitScale, 800, 420, 320, 0, dpr)).toBe(true)
    expect(detailCoversViewport(meta, 4, rect, density, fitScale, 800, 420, 800, 0, dpr)).toBe(false)
  })

  it('大窗口高 DPI 时自动收窄余量，输出仍不超过 4200 像素且保持物理像素密度', () => {
    const large = computeDetailRectFor(meta, 2, 0, 0, 0.6, 1600, 900, 2)!
    const screenW = large.w * 0.6 * 2
    expect(Math.round(screenW * 2)).toBe(4200)
    expect(screenW).toBeGreaterThan(1600)
  })
})

describe('侧栏开合改变画布尺寸时，保持页面实际显示比例', () => {
  it('收起侧栏后 fit 变大，zoom 相应调小，显示比例不变', () => {
    const next = holdZoomOnResize(1, 0.5, 0.6, 0.35, 40)
    expect(next * 0.6).toBeCloseTo(1 * 0.5)
    expect(next).toBeCloseTo(0.8333, 3)
  })

  it('展开侧栏后 fit 变小，zoom 相应调大，显示比例不变', () => {
    const next = holdZoomOnResize(1.8, 0.6, 0.45, 0.35, 40)
    expect(next * 0.45).toBeCloseTo(1.8 * 0.6)
    expect(next).toBeCloseTo(2.4)
  })

  it('换算超出缩放上下限时按边界收敛，非法输入保持原值', () => {
    expect(holdZoomOnResize(20, 0.8, 0.4, 0.35, 40)).toBe(40)
    expect(holdZoomOnResize(1, 0, 0.5, 0.35, 40)).toBe(1)
  })
})

