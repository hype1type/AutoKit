import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'

import { describe, expect, it } from 'vitest'

import { ampCalc, feedFormulaText, fuseFormulaText } from '../src/ui/powerCalc'

const uiRoot = resolve(__dirname, '..')

describe('powerCalc 公式展开', () => {
  it('列出累计、必要额定、推荐档位与利用率', () => {
    const text = fuseFormulaText(
      {
        loadMa: 1700,
        totalMa: 3020,
        missingCurrent: 0,
        requiredMa: 4315,
        recommendedFuseMa: 5000,
        utilizationPermille: 604,
        fuse: { ratingMa: 5000 }
      },
      70
    )
    expect(text).toContain('累计 = 本路 1.7 A + 下游 1.32 A = 3.02 A')
    expect(text).toContain('必要额定 = 3.02 A ÷ 70% = 4.315 A')
    expect(text).toContain('推荐档位 = ≥ 必要额定的最小标准档 5 A')
    expect(text).toContain('利用率 = 3.02 A ÷ 5 A = 60.4%')
  })

  it('缺孔位电流时不假装算出必要额定', () => {
    const text = fuseFormulaText(
      {
        loadMa: 1000,
        totalMa: 1000,
        missingCurrent: 2,
        requiredMa: null,
        recommendedFuseMa: null,
        utilizationPermille: null,
        fuse: { ratingMa: null }
      },
      70
    )
    expect(text).toContain('缺 2 孔负载电流，必要额定暂不计算')
    expect(text).not.toContain('必要额定 =')
  })

  it('空载保险丝标注备用', () => {
    const text = fuseFormulaText(
      {
        loadMa: 0,
        totalMa: 0,
        missingCurrent: 0,
        requiredMa: null,
        recommendedFuseMa: null,
        utilizationPermille: null,
        fuse: { ratingMa: 15000 }
      },
      70
    )
    expect(text).toContain('无负载，按备用处理')
  })

  it('馈电公式带出必要额定与利用率', () => {
    const text = feedFormulaText(
      { totalMa: 3020, missingCurrent: 0, requiredMa: 4315, ratingMa: 5000 },
      70
    )
    expect(text).toBe(
      '累计 = 3.02 A；必要额定 = 3.02 A ÷ 70% = 4.315 A；利用率 = 3.02 A ÷ 5 A = 60.4%'
    )
  })

  it('电流精确到 mA，去掉多余的 0', () => {
    expect(ampCalc(3020)).toBe('3.02 A')
    expect(ampCalc(4315)).toBe('4.315 A')
    expect(ampCalc(5000)).toBe('5 A')
    expect(ampCalc(null)).toBe('—')
  })
})

describe('核算结果页的显式表格与公式', () => {
  it('核算页包含「明细表」页签与始终可见的计算口径', () => {
    const board = readFileSync(
      resolve(uiRoot, 'src/components/power/PowerCalcBoard.vue'),
      'utf8'
    )
    expect(board).toContain('明细表')
    expect(board).toContain('计算公式（当前口径）')
    expect(board).toContain('<PowerCalcTable')
  })

  it('明细表组件摊开保险丝、馈电、搭铁三张表', () => {
    const table = readFileSync(
      resolve(uiRoot, 'src/components/power/PowerCalcTable.vue'),
      'utf8'
    )
    expect(table).toContain('保险丝核算明细表')
    expect(table).toContain('配电盒馈电汇总表')
    expect(table).toContain('接地点核算表')
    expect(table).toContain('计算过程')
  })
})
