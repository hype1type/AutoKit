/**
 * 6.1 展开图正式导出 + 6.2 报表（纯字符串拼装，可单测）。
 *
 * 导出件自带图框、标题栏、版本 / 页码 / 单位与「按比例 / 不按比例」声明；不是简单把画布截屏。
 * 所有用户文本都先做 XML / HTML 转义，编号为空时留白而不是编一个。
 */
import type { AttachmentRow, SegmentTableRow } from '../../api/harness'
import type { ExpandedLayout } from './expandedBoard'
import { expandedTitle, protectionColor } from './expandedBoard'

export interface ExpandedMeta {
  harnessCode: string
  harnessName: string
  /** 图号：为空时标题栏写「（未填图号）」。 */
  drawingNo: string
  revision: string
  date: string
  /** 页次：不传按单页 1/1。 */
  pageNo?: number
  pageCount?: number
}

export function escapeXml(text: string): string {
  return text
    .replace(/&/g, '&amp;')
    .replace(/</g, '&lt;')
    .replace(/>/g, '&gt;')
    .replace(/"/g, '&quot;')
    .replace(/'/g, '&apos;')
}

const FRAME = 20
const HEADER = 46
const TITLE_H = 64

function pathD(path: { x: number; y: number }[]): string {
  return path.map((p, i) => `${i === 0 ? 'M' : 'L'}${(p.x + FRAME).toFixed(1)} ${(p.y + FRAME + HEADER).toFixed(1)}`).join(' ')
}

/** 导出独立 SVG：有图框、标题栏、图例与工艺提示，放大不糊。 */
export function buildExpandedSvg(layout: ExpandedLayout, meta: ExpandedMeta): string {
  const W = layout.width + FRAME * 2
  const noteLines = layout.notes.slice(0, 8).map((note) => `• ${note.text}`)
  const noteBlockH = noteLines.length > 0 ? 18 + noteLines.length * 15 + 8 : 0
  const H = layout.height + HEADER + TITLE_H + noteBlockH + FRAME * 2
  const titleY = H - FRAME - TITLE_H
  const scaleText = layout.proportional ? '比例：按段长比例（基于填写长度）' : '比例：不按比例（等长 / 含未填长度段）'
  const parts: string[] = []
  parts.push(`<svg xmlns="http://www.w3.org/2000/svg" width="${W}" height="${H}" viewBox="0 0 ${W} ${H}" font-family="'Microsoft YaHei', Consolas, sans-serif">`)
  parts.push(`<rect x="0" y="0" width="${W}" height="${H}" fill="#ffffff"/>`)
  parts.push(`<rect x="${FRAME / 2}" y="${FRAME / 2}" width="${W - FRAME}" height="${H - FRAME}" fill="none" stroke="#243447" stroke-width="1.2"/>`)
  // 页眉
  parts.push(`<text x="${FRAME}" y="${FRAME + 22}" font-size="14" font-weight="700" fill="#243447">${escapeXml(expandedTitle(layout.mode))}</text>`)
  parts.push(`<text x="${W - FRAME}" y="${FRAME + 22}" text-anchor="end" font-size="11" fill="#435468">${escapeXml(meta.harnessCode)} ${escapeXml(meta.harnessName)} · ${escapeXml(scaleText)}</text>`)

  // 包覆
  for (const pr of layout.protections) {
    parts.push(
      `<path d="${pathD(pr.path)}" fill="none" stroke="${protectionColor(pr.material)}" stroke-width="11" stroke-linecap="round" stroke-linejoin="round" stroke-opacity="${pr.guessed ? 0.28 : 0.45}"${pr.guessed ? ' stroke-dasharray="5 4"' : ''}/>`
    )
  }
  // 束段
  for (const seg of layout.segments) {
    parts.push(
      `<path d="${pathD(seg.path)}" fill="none" stroke="#3b4a5a" stroke-width="${Math.max(2, 6 - seg.depth)}" stroke-linejoin="round" stroke-linecap="round"/>`
    )
    const mx = (seg.path[0].x + seg.path[1].x) / 2 + FRAME
    const my = Math.min(seg.path[0].y, seg.path[1].y) - 7 + FRAME + HEADER
    const lenText = seg.lenMm === null ? '长度未填' : `${seg.lenMm} mm${seg.proportional ? '' : '（示意）'}`
    parts.push(
      `<text x="${mx.toFixed(1)}" y="${my.toFixed(1)}" text-anchor="middle" font-size="10" fill="#435468">${escapeXml(seg.id)} · ${escapeXml(lenText)}</text>`
    )
  }
  // 固定点
  for (const fp of layout.fixed) {
    const x = fp.x + FRAME
    const y = fp.y + FRAME + HEADER
    parts.push(
      `<rect x="${(x - 5).toFixed(1)}" y="${(y - 5).toFixed(1)}" width="10" height="10" fill="${fp.guessed ? '#f5f7fa' : '#e05a2b'}" stroke="#b33c14" stroke-width="1.4"${fp.guessed ? ' stroke-dasharray="2 2"' : ''}/>`
    )
    parts.push(
      `<text x="${(x + 8).toFixed(1)}" y="${(y - 8).toFixed(1)}" font-size="10" fill="#9a3a10" stroke="#ffffff" stroke-width="3" paint-order="stroke">${escapeXml(fp.label)}</text>`
    )
  }
  // 节点
  for (const node of layout.nodes) {
    const x = node.x + FRAME
    const y = node.y + FRAME + HEADER
    parts.push(`<circle cx="${x.toFixed(1)}" cy="${y.toFixed(1)}" r="4.5" fill="#ffffff" stroke="#243447" stroke-width="1.8"/>`)
    parts.push(
      `<text x="${x.toFixed(1)}" y="${(y + 18).toFixed(1)}" text-anchor="middle" font-size="10" fill="#243447" stroke="#ffffff" stroke-width="3" paint-order="stroke">${escapeXml(node.label)}</text>`
    )
  }
  // 工艺提示
  if (noteLines.length > 0) {
    parts.push(`<text x="${FRAME}" y="${titleY - noteBlockH + 4}" font-size="11" font-weight="700" fill="#8a4d00">工艺与数据提示</text>`)
    noteLines.forEach((line, i) => {
      parts.push(
        `<text x="${FRAME}" y="${titleY - noteBlockH + 20 + i * 15}" font-size="10" fill="#5b4a33">${escapeXml(line)}</text>`
      )
    })
  }
  // 标题栏
  parts.push(`<g stroke="#243447" stroke-width="1" fill="none">`)
  parts.push(`<rect x="${FRAME}" y="${titleY}" width="${W - FRAME * 2}" height="${TITLE_H}"/>`)
  const cols = [0, 0.3, 0.48, 0.66, 0.8, 1]
  for (let i = 1; i < cols.length - 1; i += 1) {
    const x = FRAME + (W - FRAME * 2) * cols[i]
    parts.push(`<line x1="${x.toFixed(1)}" y1="${titleY}" x2="${x.toFixed(1)}" y2="${titleY + TITLE_H}"/>`)
  }
  parts.push(`<line x1="${FRAME}" y1="${titleY + TITLE_H / 2}" x2="${W - FRAME}" y2="${titleY + TITLE_H / 2}"/>`)
  parts.push(`</g>`)
  const cell = (col: number, row: number, label: string, value: string): string => {
    const x = FRAME + (W - FRAME * 2) * cols[col] + 8
    const y = titleY + (row === 0 ? 18 : TITLE_H / 2 + 18)
    return (
      `<text x="${x.toFixed(1)}" y="${y}" font-size="11" fill="#243447"><tspan font-weight="700">${escapeXml(label)}：</tspan>${escapeXml(value || '—')}</text>`
    )
  }
  const pageText = `${meta.pageNo ?? 1}/${meta.pageCount ?? 1}`
  parts.push(cell(0, 0, '线束编号', meta.harnessCode))
  parts.push(cell(1, 0, '图号', meta.drawingNo || '（未填图号）'))
  parts.push(cell(2, 0, '版本', meta.revision))
  parts.push(cell(3, 0, '日期', meta.date))
  parts.push(cell(4, 0, '页码', pageText))
  parts.push(cell(0, 1, '线束名称', meta.harnessName))
  parts.push(cell(1, 1, '图名', expandedTitle(layout.mode)))
  parts.push(cell(2, 1, '单位', 'mm'))
  parts.push(cell(3, 1, '比例', layout.proportional ? '按段长比例' : '不按比例'))
  parts.push(cell(4, 1, '页次', pageText))
  // 图例
  parts.push(
    `<text x="${W - FRAME - 8}" y="${titleY - 8}" text-anchor="end" font-size="9.5" fill="#5b6b7d">图例：粗线=分支段 / 色带=包覆 / 方块=固定点 / 圆点=节点</text>`
  )
  parts.push(`</svg>`)
  return parts.join('\n')
}

/** 分支表一行（6.2）：由展开布局直接派生，不另存一份。 */
export interface BranchReportRow {
  id: string
  from: string
  to: string
  lengthText: string
  proportional: boolean
  depth: number
}

export function branchReportRows(layout: ExpandedLayout): BranchReportRow[] {
  return layout.segments.map((seg) => ({
    id: seg.id,
    from: seg.fromLabel,
    to: seg.toLabel,
    lengthText: seg.lenMm === null ? '未填' : `${seg.lenMm} mm`,
    proportional: seg.proportional,
    depth: seg.depth
  }))
}

function esc(text: string): string {
  return escapeXml(text)
}

/** 6.2 报表 HTML：段表 + 分支表 + 手工附件 + 工艺提示，可打印。 */
export function buildExpandedReportHtml(input: {
  layout: ExpandedLayout
  meta: ExpandedMeta
  segmentTable: SegmentTableRow[]
  attachments: AttachmentRow[]
}): string {
  const { layout, meta, segmentTable, attachments } = input
  const branches = branchReportRows(layout)
  const segRows =
    segmentTable.length > 0
      ? segmentTable
          .map(
            (row) =>
              `<tr><td>${esc(row.id)}</td><td>${esc(row.fromLabel)} → ${esc(row.toLabel)}</td><td>${row.lengthMm === null ? '—' : `${row.lengthMm} mm`}</td><td>${esc(row.lengthSrc || '—')}</td><td>${esc(row.wrap || '—')}</td><td>${row.wireCount}</td><td>${esc(row.fixedSummary || '—')}</td><td>${esc(row.protectionSummary || '—')}</td></tr>`
          )
          .join('')
      : '<tr><td colspan="8">（暂无段表数据：先保存一次走向与工艺）</td></tr>'
  const branchRows = branches
    .map(
      (row) =>
        `<tr><td>${esc(row.id)}</td><td>${esc(row.from)} → ${esc(row.to)}</td><td>${esc(row.lengthText)}</td><td>${row.proportional ? '按比例' : '示意'}</td><td>${row.depth}</td></tr>`
    )
    .join('')
  const attachRows =
    attachments.length > 0
      ? attachments
          .map(
            (item) =>
              `<tr><td>${esc(item.kind || '—')}</td><td>${esc(item.code || '—')}</td><td>${esc(item.name || '—')}</td><td>${item.qty}</td><td>${esc(item.unit || '—')}</td><td>${esc(item.remark || '—')}</td></tr>`
          )
          .join('')
      : '<tr><td colspan="6">（没有手工附件）</td></tr>'
  const notes = layout.notes.map((note) => `<li class="${note.level}">${esc(note.text)}</li>`).join('')
  const pageText = `${meta.pageNo ?? 1}/${meta.pageCount ?? 1}`
  return `<!doctype html>
<html lang="zh-CN"><head><meta charset="utf-8"><title>${esc(meta.harnessCode)} 线束报表</title>
<style>
body{font-family:'Microsoft YaHei',sans-serif;margin:24px;color:#243447;font-size:var(--font-size-sm)}
h1{font-size:var(--font-size-xl);margin:0 0 6px}h2{font-size:var(--font-size-lg);margin:20px 0 6px;border-left:3px solid #3b6fd4;padding-left:6px}
table{border-collapse:collapse;width:100%;margin-bottom:10px}
th,td{border:1px solid #c9d2dd;padding:4px 6px;text-align:left;vertical-align:top}
th{background:#f1f5fa}
.meta{color:#5b6b7d;font-size:var(--font-size-xs);margin-bottom:10px}
li.warn{color:#8a4d00}li.info{color:#2b4a6f}
@media print{body{margin:10mm}}
</style></head><body>
<h1>${esc(meta.harnessCode)} ${esc(meta.harnessName)} · 线束图纸报表</h1>
<div class="meta">图号：${esc(meta.drawingNo || '—')} · 版本：${esc(meta.revision || '—')} · 日期：${esc(meta.date || '—')} · 页码：${esc(pageText)} · 比例：${layout.proportional ? '按段长比例' : '不按比例'} · 单位：mm</div>
<h2>1. 线束段表</h2>
<table><thead><tr><th>段</th><th>起止</th><th>长度</th><th>长度来源</th><th>包覆</th><th>导线数</th><th>固定点</th><th>包覆摘要</th></tr></thead><tbody>${segRows}</tbody></table>
<h2>2. 分支表</h2>
<table><thead><tr><th>分支段</th><th>起点 → 终点</th><th>长度</th><th>绘图口径</th><th>层级</th></tr></thead><tbody>${branchRows || '<tr><td colspan="5">（暂无分支段）</td></tr>'}</tbody></table>
<h2>3. 手工附件物料</h2>
<table><thead><tr><th>类型</th><th>件号</th><th>名称</th><th>数量</th><th>单位</th><th>备注</th></tr></thead><tbody>${attachRows}</tbody></table>
<h2>4. 工艺与数据提示</h2>
<ul>${notes || '<li>没有发现工艺或数据问题。</li>'}</ul>
</body></html>`
}