/**
 * 图纸文档单文件 HTML：勾选块开关、隐藏空孔、图片内联、动态文本转义。
 */
import { describe, expect, it } from 'vitest'

import type { BomRow, ConnectorRow } from '../src/api/harness'
import { buildSheetHtml, type SheetInput, type SheetPinTable } from '../src/ui/harnessBoard/sheetHtml'

function connector(): ConnectorRow {
  return {
    id: 'c1',
    code: 'CN1',
    name: '总插头',
    deviceId: '',
    role: '主插件',
    model: 'DJ7021-6.3',
    cavities: 2,
    mate: '',
    pinMap: '',
    sheets: ['01/1'],
    remark: ''
  }
}

function tables(): SheetPinTable[] {
  return [
    {
      connector: connector(),
      rows: [
        {
          no: '1',
          state: '已用',
          signal: 'KL15',
          code: '',
          desc: '点火',
          kind: '',
          dir: '',
          wire: 150,
          terminal: 'T1',
          color: '红',
          color2: '白',
          wireNo: 'W01',
          depart: 'CN2-2 KL15'
        },
        {
          no: '2',
          state: '空置',
          signal: '',
          code: '',
          desc: '',
          kind: '',
          dir: '',
          wire: null,
          terminal: '',
          color: '',
          color2: '',
          wireNo: '',
          depart: ''
        }
      ]
    }
  ]
}

function bom(): BomRow {
  return {
    materials: [
      {
        kind: '护套',
        code: 'DJ7021',
        name: '护套 2 孔',
        qty: 1,
        unit: '个',
        lengthMm: 0,
        usedIn: ['CN1'],
        remark: []
      }
    ],
    gaps: ['CN2 的型号没进接插件库'],
    wireCount: 1,
    wireLengthMm: 1250,
    wireNoLength: 0,
    wireNoSrc: 0
  }
}

function input(extra: Partial<SheetInput> = {}): SheetInput {
  return {
    code: 'HX-0101',
    name: '前舱线束',
    remark: '注意 <外壳> & 防水',
    drawings: ['01/1'],
    dateText: '2026-12-19',
    stats: { connectors: 1, pins: 2, wires: 1, meters: '1.25 m' },
    svg: '<svg xmlns="http://www.w3.org/2000/svg"><rect width="10" height="10"/></svg>',
    pinTables: tables(),
    bom: bom(),
    images: [
      { code: 'DJ7021', name: '护套', kind: '护套', dataUrl: 'data:image/jpeg;base64,AAAA' },
      { code: 'T1', name: '端子', kind: '端子', dataUrl: null }
    ],
    options: { drawing: true, pins: true, bom: true, images: true, hideEmpty: false },
    ...extra
  }
}

describe('图纸文档 HTML', () => {
  it('默认四块都在：标题栏、总图 SVG、孔位表、物料清单、件图', () => {
    const html = buildSheetHtml(input())
    expect(html).toContain('线束图纸文档')
    expect(html).toContain('HX-0101')
    expect(html).toContain('<svg xmlns="http://www.w3.org/2000/svg">')
    expect(html).toContain('接插件孔位表')
    expect(html).toContain('KL15')
    expect(html).toContain('物料清单')
    expect(html).toContain('DJ7021')
    expect(html).toContain('算不全的地方（1）')
    expect(html).toContain('CN2 的型号没进接插件库')
    expect(html).toContain('标准件图册')
    expect(html).toContain('data:image/jpeg;base64,AAAA')
    expect(html).toContain('无图')
  })

  it('动态文本全部转义，不把用户内容当标签', () => {
    const html = buildSheetHtml(input())
    expect(html).toContain('注意 &lt;外壳&gt; &amp; 防水')
    expect(html).not.toContain('注意 <外壳>')
  })

  it('勾选块开关：关掉的块整段不出现', () => {
    const html = buildSheetHtml(
      input({
        svg: '',
        options: { drawing: false, pins: false, bom: false, images: false, hideEmpty: false }
      })
    )
    expect(html).not.toContain('id="viewer"')
    expect(html).not.toContain('id="stage"')
    expect(html).not.toContain('id="sec-pins"')
    expect(html).not.toContain('id="sec-bom"')
    expect(html).not.toContain('id="sec-images"')
    expect(html).not.toContain('data:image/jpeg;base64,AAAA')
  })

  it('隐藏空孔：空置孔那行被去掉，已用孔保留', () => {
    const shown = buildSheetHtml(input())
    expect(shown).toContain('<td class="c">2</td>')
    const hidden = buildSheetHtml(
      input({ options: { drawing: true, pins: true, bom: true, images: true, hideEmpty: true } })
    )
    expect(hidden).not.toContain('<td class="c">2</td>')
    expect(hidden).toContain('KL15')
  })

  it('孔位表线色同时给色块与色码文字；线径按 mm² 显示', () => {
    const html = buildSheetHtml(input())
    expect(html).toContain('红(R)/白(W)')
    expect(html).toContain('1.5 mm²')
    expect(html).toContain('CN2-2 KL15')
  })

  it('没有总图 SVG 时不输出空的图纸块', () => {
    const html = buildSheetHtml(input({ svg: '' }))
    expect(html).not.toContain('线束总图')
  })

  it('左右双栏：左栏图纸查看器带缩放 / 适应 / 1:1 / 全屏，右栏明细，可切布局、可拖分隔条', () => {
    const html = buildSheetHtml(input())
    expect(html).toContain('class="workspace"')
    expect(html).toContain('id="viewer"')
    expect(html).toContain('data-act="out"')
    expect(html).toContain('data-act="in"')
    expect(html).toContain('data-act="fit"')
    expect(html).toContain('data-act="actual"')
    expect(html).toContain('data-act="full"')
    expect(html).toContain('data-layout="both"')
    expect(html).toContain('data-layout="drawing"')
    expect(html).toContain('data-layout="doc"')
    expect(html).toContain('id="splitter"')
    expect(html).toContain('id="printBtn"')
    expect(html).toContain("addEventListener('wheel'")
    expect(html).toContain('id="sec-pins"')
    expect(html).toContain('@media print')
  })

  it('内嵌脚本语法有效（导出件离线打开时不会因脚本报错卡住）', () => {
    const html = buildSheetHtml(input())
    const match = /<script>([\s\S]*?)<\/script>/.exec(html)
    expect(match).not.toBeNull()
    expect(() => new Function(match?.[1] ?? '')).not.toThrow()
  })

  it('关掉图纸后不出现查看器与布局切换，退回单栏明细', () => {
    const html = buildSheetHtml(
      input({
        svg: '',
        options: { drawing: false, pins: true, bom: true, images: false, hideEmpty: false }
      })
    )
    expect(html).not.toContain('id="viewer"')
    expect(html).not.toContain('class="seg"')
    expect(html).not.toContain('id="splitter"')
    expect(html).toContain('class="no-drawing"')
    expect(html).toContain('id="sec-pins"')
  })

  it('预览嵌入模式不显示文档自带顶栏，导出件仍保留完整顶栏', () => {
    const preview = buildSheetHtml(input({ embed: true }))
    expect(preview).toContain('data-embed="1"')
    expect(preview).not.toContain('class="topbar"')
    expect(preview).not.toContain('id="printBtn"')
    expect(preview).toContain('class="workspace"')
    expect(preview).toContain('id="viewer"')
    const exported = buildSheetHtml(input())
    expect(exported).not.toContain('data-embed="1"')
    expect(exported).toContain('class="topbar"')
    expect(exported).toContain('id="printBtn"')
  })
})