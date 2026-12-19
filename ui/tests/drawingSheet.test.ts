import { describe, expect, it } from 'vitest'

import {
  DEFAULT_SCALE,
  DEFAULT_SHEET,
  DEFAULT_STATUS,
  DEFAULT_UNIT,
  LEGEND_ITEMS,
  fitDrawingText,
  resolveDrawingMeta
} from '../src/ui/drawingSheet'
import { buildSheetHtml } from '../src/ui/harnessBoard/sheetHtml'
import { withDrawingFrame } from '../src/ui/schematicExport'
import { emptyDrawingProps } from '../src/api/harness'

const today = new Date(2026, 11, 19)

describe('图纸属性与标题栏（1.1 / 1.2）', () => {
  it('未填属性时按线束号/图页/当天回退，默认 A3、不按比例、mm、设计校核图', () => {
    const meta = resolveDrawingMeta(
      { code: 'HX-0101', name: '仪表线束', drawings: ['HX-0101-01'] },
      '线束拓扑图（总图）',
      { today }
    )
    expect(meta.number).toBe('HX-0101-01')
    expect(meta.title).toBe('仪表线束')
    expect(meta.sheetSize).toBe(DEFAULT_SHEET)
    expect(meta.scale).toBe(DEFAULT_SCALE)
    expect(meta.unit).toBe(DEFAULT_UNIT)
    expect(meta.status).toBe(DEFAULT_STATUS)
    expect(meta.date).toBe('2026-12-19')
    expect(meta.page).toBe(1)
    expect(meta.pages).toBe(1)
  })

  it('填了属性就以属性为准，最近修订取最后一条非空说明', () => {
    const meta = resolveDrawingMeta(
      {
        code: 'HX-0101',
        name: '仪表线束',
        drawingProps: {
          ...emptyDrawingProps(),
          number: 'DWG-9',
          title: '仪表线束总图',
          sheetSize: 'A2',
          scale: '1:10',
          unit: 'mm',
          version: 'C',
          date: '2026-12-01',
          designer: '张',
          checker: '李',
          approver: '王',
          status: '评审图'
        },
        revisions: [
          { version: 'B', date: '2026-11-01', description: '', by: '张' },
          { version: 'C', date: '2026-12-01', description: '调整分支 L2', by: '张' }
        ]
      },
      '模块化图纸',
      { today }
    )
    expect(meta.number).toBe('DWG-9')
    expect(meta.title).toBe('仪表线束总图')
    expect(meta.sheetSize).toBe('A2')
    expect(meta.scale).toBe('1:10')
    expect(meta.version).toBe('C')
    expect(meta.status).toBe('评审图')
    expect(meta.latestRevision).toBe('调整分支 L2')
    expect(meta.revisions).toHaveLength(2)
  })

  it('图例为 0.2 冻结的 11 项，超宽文字用省略号降级', () => {
    expect(LEGEND_ITEMS).toHaveLength(11)
    expect(LEGEND_ITEMS.map((item) => item.key)).toEqual([
      'joint',
      'cross',
      'splice',
      'ground',
      'branch',
      'openBranch',
      'male',
      'female',
      'blank',
      'reserved',
      'wire'
    ])
    expect(fitDrawingText('很短', 200, 9)).toBe('很短')
    const cut = fitDrawingText('一个非常非常长的接插件名称需要截断', 40, 9)
    expect(cut.endsWith('…')).toBe(true)
  })
})

describe('单文件 HTML 导出内嵌标题栏与图例（1.1 / 1.3）', () => {
  it('导出件包含图纸属性、修订记录与 11 项图例说明', () => {
    const meta = resolveDrawingMeta(
      {
        code: 'HX-0101',
        name: '仪表线束',
        drawingProps: { ...emptyDrawingProps(), number: 'DWG-9', title: '仪表线束总图', version: 'C', date: '2026-12-01', status: '评审图' },
        revisions: [{ version: 'C', date: '2026-12-01', description: '调整分支 L2', by: '张' }]
      },
      '线束拓扑图（总图）',
      { today }
    )
    const html = buildSheetHtml({
      code: 'HX-0101',
      name: '仪表线束',
      remark: '',
      drawings: ['HX-0101-01'],
      dateText: meta.date,
      meta,
      revisions: meta.revisions,
      stats: { connectors: 1, pins: 2, wires: 1, meters: '1.2 m' },
      svg: '<svg/>',
      pinTables: [],
      bom: null,
      images: [],
      options: { drawing: true, pins: false, bom: false, images: false, hideEmpty: false }
    })
    expect(html).toContain('DWG-9')
    expect(html).toContain('仪表线束总图')
    expect(html).toContain('评审图')
    expect(html).toContain('调整分支 L2')
    expect(html).toContain('图例 · 图纸符号（0.2 冻结版）')
    expect(html).toContain('并接点 ◎（紫色）')
    expect(html).toContain('空置孔 ×+■（盲堵）')
  })
})

describe('模块 / 泳道视图导出补图框（1.1 / 1.3）', () => {
  it('在原始 svg 下方拼接图例与标题栏，并返回加高后的尺寸', () => {
    const meta = resolveDrawingMeta(
      { code: 'HX-0101', name: '仪表线束', drawingProps: { ...emptyDrawingProps(), number: 'DWG-9', title: '仪表线束总图', version: 'C', status: '评审图' } },
      '原理图',
      { today }
    )
    const raw = '<?xml version="1.0" encoding="UTF-8"?>\n<svg xmlns="http://www.w3.org/2000/svg" width="1280" height="860" viewBox="0 0 1280 860"><g><rect x="1" y="1" width="4" height="4"/></g></svg>'
    const out = withDrawingFrame(raw, 1280, 860, meta)
    expect(out.width).toBe(1280)
    expect(out.height).toBe(860 + 252)
    expect(out.markup).toContain('图例 · 图纸符号（0.2 冻结版）')
    expect(out.markup).toContain('DWG-9')
    expect(out.markup).toContain('评审图')
    expect(out.markup).toContain('并接点 / 分支编号')
    expect(out.markup.match(/<svg/g)?.length).toBe(2)
  })
})