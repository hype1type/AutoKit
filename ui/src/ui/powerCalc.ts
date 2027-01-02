/**
 * 电源分配核算的导出与文案纯函数。
 *
 * 计算本身在 core（`power_calc.rs`）；这里只把 `PowerCalcDoc` 排成可给 Excel / WPS 打开的表。
 */

import type { CalcIssueRow, FuseCalcRow, PowerCalcDoc } from '../api/harness'

export const POWER_STATUS_TEXT: Record<string, string> = {
  ok: '正常',
  overload: '过载',
  missingRating: '缺额定',
  unknown: '待补电流',
  spare: '备用'
}

function csvCell(value: string | number | null | undefined): string {
  const text = value === null || value === undefined ? '' : String(value)
  if (/[",\r\n]/.test(text)) return `"${text.replace(/"/g, '""')}"`
  return text
}

function csvRow(cells: (string | number | null | undefined)[]): string {
  return cells.map(csvCell).join(',')
}

function amp(ma: number | null | undefined): string {
  if (ma === null || ma === undefined) return ''
  return (ma / 1000).toFixed(ma % 1000 === 0 ? 1 : 2)
}

function issueObjects(issue: CalcIssueRow, doc: PowerCalcDoc): string {
  const parts: string[] = []
  if (issue.fuseId) {
    const hit = doc.fuses.find((item) => item.fuse.id === issue.fuseId)
    parts.push(`保险丝 ${hit?.fuse.code.trim() || issue.fuseId}`)
  }
  if (issue.boxId) {
    const box = doc.boxes.find((item) => item.boxId === issue.boxId)
    parts.push(`配电盒 ${box?.code || issue.boxId}`)
  }
  if (issue.feedCode) parts.push(`馈电 ${issue.feedCode}`)
  if (issue.groundId) {
    const hit = doc.grounds.find((item) => item.ground.id === issue.groundId)
    parts.push(`接地点 ${hit?.ground.code.trim() || issue.groundId}`)
  }
  if (issue.connectorId) parts.push(`接插件 ${issue.connectorId}`)
  if (issue.pin) parts.push(`孔位 ${issue.pin}`)
  if (issue.wireId) parts.push(`导线 ${issue.wireId}`)
  return parts.join(' / ')
}

export function fuseVerdict(item: FuseCalcRow): string {
  if (item.status === 'spare') return '空置备用'
  if (item.status === 'overload') return '过载，需换大档或分流'
  if (item.status === 'missingRating') return '缺额定电流'
  if (item.status === 'unknown') return `${item.missingCurrent} 孔缺负载电流，合计不完整`
  if (item.recommendedFuseMa && item.fuse.ratingMa && item.recommendedFuseMa > item.fuse.ratingMa) {
    return `建议换到 ${amp(item.recommendedFuseMa)} A`
  }
  return '设计合理'
}

/** 导出核算表（UTF-8 BOM，WPS / Excel 直接打开不乱码）。 */
export function buildPowerCalcCsv(doc: PowerCalcDoc): string {
  const lines: string[] = []
  lines.push(
    csvRow([
      '序号',
      '配电盒',
      '馈电',
      '保险丝',
      '型式',
      '额定电流(A)',
      '本路直接负载(A)',
      '含下游累计负载(A)',
      '下游保险丝',
      '缺电流孔数',
      '必要额定(A)',
      '推荐保险丝(A)',
      '利用率(%)',
      '状态',
      '结论'
    ])
  )
  const codeOf = new Map(doc.fuses.map((item) => [item.fuse.id, item.fuse.code.trim() || item.fuse.id]))
  doc.fuses.forEach((item, index) => {
    lines.push(
      csvRow([
        index + 1,
        item.boxCode || item.fuse.place,
        item.feedCode,
        item.fuse.code || item.fuse.id,
        item.fuse.kind,
        amp(item.fuse.ratingMa),
        amp(item.loadMa),
        amp(item.totalMa),
        item.childFuses.map((id) => codeOf.get(id) ?? id).join(' / '),
        item.missingCurrent,
        item.requiredMa === null ? '' : ((item.requiredMa ?? 0) / 1000).toFixed(2),
        item.recommendedFuseMa === null ? '' : amp(item.recommendedFuseMa),
        item.utilizationPermille === null ? '' : (item.utilizationPermille / 10).toFixed(1),
        POWER_STATUS_TEXT[item.status] ?? item.status,
        fuseVerdict(item)
      ])
    )
  })

  lines.push('')
  lines.push(csvRow(['孔位负载与线径明细']))
  lines.push(
    csvRow([
      '配电盒',
      '保险丝',
      '孔位',
      '负载电流(A)',
      '端子',
      '端子额定(A)',
      '线径(mm²)',
      '成束载流(A)',
      '建议线径(mm²)'
    ])
  )
  for (const item of doc.fuses) {
    const fuseCode = item.fuse.code.trim() || item.fuse.id
    for (const member of item.members) {
      lines.push(
        csvRow([
          item.boxCode || item.fuse.place,
          fuseCode,
          member.title,
          amp(member.currentMa),
          member.terminal,
          amp(member.terminalRatingMa),
          member.wire === null ? '' : (member.wire / 100).toFixed(2).replace(/\.?0+$/, ''),
          amp(member.wireAmpacityMa),
          member.recommendedWire === null
            ? ''
            : (member.recommendedWire / 100).toFixed(2).replace(/\.?0+$/, '')
        ])
      )
    }
  }

  lines.push('')
  lines.push(csvRow(['馈电汇总']))
  lines.push(csvRow(['配电盒', '馈电', '上游', '额定电流(A)', '累计负载(A)', '必要额定(A)', '缺电流孔数', '是否过载']))
  for (const box of doc.boxes) {
    for (const feed of box.feeds) {
      lines.push(
        csvRow([
          box.code || box.name,
          feed.code,
          feed.upstream || feed.upstreamPort,
          amp(feed.ratingMa),
          amp(feed.totalMa),
          feed.requiredMa === null ? '' : ((feed.requiredMa ?? 0) / 1000).toFixed(2),
          feed.missingCurrent,
          feed.overloaded ? '是' : '否'
        ])
      )
    }
  }

  lines.push('')
  lines.push(csvRow(['问题清单']))
  lines.push(csvRow(['级别', '规则', '稳定键', '问题', '说明', '对象']))
  for (const issue of doc.issues) {
    lines.push(
      csvRow([
        issue.severity === 'error' ? '错误' : '提醒',
        issue.rule,
        issue.key,
        issue.title,
        issue.detail,
        issueObjects(issue, doc)
      ])
    )
  }
  return `\uFEFF${lines.join('\r\n')}\r\n`
}

/** 核算过程里精确到 mA 的电流写法（用于把代入过程列出来，不做四舍五入）。 */
export function ampCalc(ma: number | null | undefined): string {
  if (ma === null || ma === undefined) return '—'
  return `${(ma / 1000).toFixed(3).replace(/\.?0+$/, '')} A`
}

export interface FuseFormulaInput {
  loadMa: number
  totalMa: number
  missingCurrent: number
  requiredMa: number | null
  recommendedFuseMa: number | null
  utilizationPermille: number | null
  fuse: { ratingMa: number | null }
}

/** 把一条保险丝的计算过程展开成可读公式：累计、必要额定、推荐档位、利用率。 */
export function fuseFormulaText(item: FuseFormulaInput, factorPct: number): string {
  const steps: string[] = []
  const downstreamMa = Math.max(0, item.totalMa - item.loadMa)
  if (downstreamMa > 0) {
    steps.push(
      `累计 = 本路 ${ampCalc(item.loadMa)} + 下游 ${ampCalc(downstreamMa)} = ${ampCalc(item.totalMa)}`
    )
  } else {
    steps.push(`累计 = 本路 ${ampCalc(item.totalMa)}`)
  }
  if (item.missingCurrent > 0) {
    steps.push(`缺 ${item.missingCurrent} 孔负载电流，必要额定暂不计算`)
  } else if (item.requiredMa !== null) {
    steps.push(
      `必要额定 = ${ampCalc(item.totalMa)} ÷ ${factorPct}% = ${ampCalc(item.requiredMa)}`
    )
    if (item.recommendedFuseMa !== null) {
      steps.push(`推荐档位 = ≥ 必要额定的最小标准档 ${ampCalc(item.recommendedFuseMa)}`)
    }
  } else if (item.totalMa === 0) {
    steps.push('无负载，按备用处理')
  }
  const rating = item.fuse.ratingMa
  if (rating && rating > 0 && item.utilizationPermille !== null) {
    steps.push(
      `利用率 = ${ampCalc(item.totalMa)} ÷ ${ampCalc(rating)} = ${(item.utilizationPermille / 10).toFixed(1)}%`
    )
  }  return steps.join('；')
}

export interface FeedFormulaInput {
  totalMa: number
  missingCurrent: number
  requiredMa: number | null
  ratingMa: number | null
}

/** 把一路馈电的计算过程展开成可读公式。 */
export function feedFormulaText(feed: FeedFormulaInput, factorPct: number): string {
  const steps = [`累计 = ${ampCalc(feed.totalMa)}`]
  if (feed.missingCurrent > 0) {
    steps.push(`缺 ${feed.missingCurrent} 孔负载电流，必要额定暂不计算`)
  } else if (feed.requiredMa !== null) {
    steps.push(`必要额定 = ${ampCalc(feed.totalMa)} ÷ ${factorPct}% = ${ampCalc(feed.requiredMa)}`)
  }
  if (feed.ratingMa && feed.ratingMa > 0) {
    const pct = Math.round((feed.totalMa / feed.ratingMa) * 1000) / 10
    steps.push(`利用率 = ${ampCalc(feed.totalMa)} ÷ ${ampCalc(feed.ratingMa)} = ${pct.toFixed(1)}%`)
  }
  return steps.join('；')
}
