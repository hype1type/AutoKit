import { describe, expect, it } from 'vitest'

import { boardExportStem, boardViewTitle, VIEW_SCOPE_NOTES } from '../src/ui/schematicBoardCopy'

describe('原理图文案与视图边界（2.6）', () => {
  it('各视图标题与导出文件名稳定', () => {
    expect(boardViewTitle('sheet', 'lanes').strong).toBe('图纸工作台')
    expect(boardViewTitle('blocks', 'lanes').strong).toBe('A3 图纸 · 四区模块')
    expect(boardViewTitle('lanes', 'nets').strong).toBe('网络优先 · 轨道图')
    expect(boardViewTitle('lanes', 'lanes').strong).toBe('网络泳道')
    expect(boardExportStem('HX-0101', 'sheet', 'lanes')).toBe('HX-0101-原理图-图纸')
    expect(boardExportStem('HX-0101', 'blocks', 'lanes')).toBe('HX-0101-原理图-模块')
    expect(boardExportStem('', 'lanes', 'nets')).toBe('线束-原理图-网络')
    expect(boardExportStem('HX-0101', 'lanes', 'lanes')).toBe('HX-0101-原理图-泳道')
  })

  it('四种图纸板块都明确写出范围，原理图 / 接线图 / 线束图互不冒充', () => {
    expect(VIEW_SCOPE_NOTES.schematic).toContain('不含物理走向与线长')
    expect(VIEW_SCOPE_NOTES.schematic).toContain('线束图')
    expect(VIEW_SCOPE_NOTES.wire).toContain('单只接插件')
    expect(VIEW_SCOPE_NOTES.wire).toContain('不是整束原理图')
    expect(VIEW_SCOPE_NOTES.harness).toContain('物理走向')
    expect(VIEW_SCOPE_NOTES.harness).toContain('不含孔位内部接线')
    expect(VIEW_SCOPE_NOTES.export).toContain('以已保存数据为准')
  })
})