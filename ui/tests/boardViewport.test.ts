import { describe, expect, it } from 'vitest'
import { fitBoardView, MAX_ZOOM, MIN_ZOOM, worldPoint, zoomAround } from '../src/ui/harnessBoard/boardViewport'
import { boardExportName } from '../src/ui/harnessBoard/boardExport'

describe('boardViewport', () => {
  it('以锚点缩放时，锚点下的世界坐标保持不动', () => {
    const view = { zoom: 1, panX: 30, panY: -12 }
    const before = worldPoint(view, 200, 150)
    zoomAround(view, 200, 150, 1.5)
    const after = worldPoint(view, 200, 150)
    expect(after.x).toBeCloseTo(before.x, 6)
    expect(after.y).toBeCloseTo(before.y, 6)
    expect(view.zoom).toBeCloseTo(1.5, 6)
  })

  it('缩放夹在上下限之间', () => {
    const view = { zoom: 1, panX: 0, panY: 0 }
    zoomAround(view, 0, 0, 100)
    expect(view.zoom).toBe(MAX_ZOOM)
    zoomAround(view, 0, 0, 1e-9)
    expect(view.zoom).toBe(MIN_ZOOM)
  })

  it('适应窗口把边界居中并留 56px 边距', () => {
    const bounds = { x1: 100, y1: 50, x2: 500, y2: 250 }
    const view = fitBoardView(bounds, 800, 600)
    expect(view.zoom).toBeCloseTo(Math.min((800 - 56) / 400, (600 - 56) / 200, 2.2), 6)
    expect(worldPoint(view, 400, 300).x).toBeCloseTo((bounds.x1 + bounds.x2) / 2, 6)
    expect(worldPoint(view, 400, 300).y).toBeCloseTo((bounds.y1 + bounds.y2) / 2, 6)
    expect(fitBoardView(bounds, 0, 0)).toEqual({ zoom: 1, panX: 0, panY: 0 })
  })
})

describe('boardExportName', () => {
  it('按范围拼文件名，功能视图优先于分支视图', () => {
    expect(boardExportName({ kind: 'all', branchId: '', featureValue: '' }, 'png')).toBe('线束图-总图.png')
    expect(boardExportName({ kind: 'branch', branchId: 'seg-1', featureValue: '' }, 'svg')).toBe('线束图-分支-seg-1.svg')
    expect(boardExportName({ kind: 'feature', branchId: '', featureValue: 'SPD' }, 'svg')).toBe('线束图-功能-SPD.svg')
    expect(boardExportName({ kind: 'branch', branchId: '', featureValue: '' }, 'svg')).toBe('线束图-总图.svg')
  })
})