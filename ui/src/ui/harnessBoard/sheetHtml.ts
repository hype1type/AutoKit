/**
 * 图纸文档外壳：把「线束图纸 + 孔位表 + 物料清单 + 件图」拼成一份**单文件 HTML**。
 *
 * 版式是左右双栏的工作台：
 * - 左栏：线束总图查看器（滚轮缩放、拖动平移、适应 / 1:1 / 全屏、双击放大）；
 * - 右栏：图纸明细（标题栏 + 孔位表 + 物料清单 + 标准件图册），可独立滚动；
 * - 顶栏可切换「双栏 / 仅图纸 / 仅文档」，两栏之间可拖动分隔条；窄屏自动上下堆叠。
 *
 * 纯函数（不碰 DOM / api），预览和导出共用同一份输出 —— 预览看到的就是导出的那份。
 * 所有样式与交互脚本都内联，文件拷到别的电脑上双击就能打开、缩放、打印。
 */
import type { BomRow, ConnectorRow, DrawingProps, RevisionEntry } from '../../api/harness'
import type { DrawingMeta } from '../drawingSheet'
import { paletteFor } from './boardPalette'
import type { PinViewRow } from './pinTable'
import { WIRE_COLOR_CODES } from '../harnessWire'
import { sheetCss } from './sheetStyle'
import { SHEET_SCRIPT } from './sheetViewer'

export interface SheetPinTable {
  connector: ConnectorRow
  rows: PinViewRow[]
}

export interface SheetImage {
  code: string
  name: string
  kind: string
  /** `data:image/...`；读不到图时为 null（文档里画「无图」占位）。 */
  dataUrl: string | null
}

export interface SheetOptions {
  drawing: boolean
  pins: boolean
  bom: boolean
  images: boolean
  hideEmpty: boolean
}

export interface SheetInput {
  code: string
  name: string
  remark: string
  drawings: string[]
  /** 生成日期（ISO 日期，`2026-12-19`）。 */
  dateText: string
  /** 图纸属性 / 修订记录（1.1 / 1.2）；旧调用不带时用基础字段回退。 */
  drawingProps?: DrawingProps
  revisions?: RevisionEntry[]
  meta?: DrawingMeta
  stats: { connectors: number; pins: number; wires: number; meters: string }
  svg: string
  pinTables: SheetPinTable[]
  bom: BomRow | null
  images: SheetImage[]
  options: SheetOptions
  /** 嵌在 CarRe「出图」页预览里时去掉文档自带顶栏，避免看起来像又套了一层主界面；导出文件仍带完整顶栏。 */
  embed?: boolean
}

function esc(value: unknown): string {
  return String(value ?? '')
    .replace(/&/g, '&amp;')
    .replace(/</g, '&lt;')
    .replace(/>/g, '&gt;')
    .replace(/"/g, '&quot;')
}

function swatchHtml(color: string): string {
  if (color === '') return ''
  const pal = paletteFor(false)
  const hex = pal.wire[color] ?? pal.wireUnknown
  return `<i class="sw" style="background:${esc(hex)}"></i>`
}

function colorHtml(color: string, color2: string): string {
  if (color === '') return '<span class="em">—</span>'
  const parts = [color, color2].filter((item) => item !== '')
  const label = parts
    .map((item) => {
      const code = WIRE_COLOR_CODES[item]
      return code === undefined ? item : `${item}(${code})`
    })
    .join('/')
  const chips = parts.map((item) => swatchHtml(item)).join('')
  return `<span class="colors">${chips}${esc(label)}</span>`
}

function pinTableHtml(table: SheetPinTable, hideEmpty: boolean): string {
  const rows = hideEmpty ? table.rows.filter((row) => row.state === '已用') : table.rows
  const body =
    rows.length === 0
      ? '<tr><td colspan="9" class="empty">没有孔位数据</td></tr>'
      : rows
          .map((row) => {
            const wire = row.wire === null ? '—' : `${(row.wire / 100).toFixed(2).replace(/0$/, '')} mm²`
            return `<tr class="st-${esc(row.state)}">
  <td class="c">${esc(row.no)}</td>
  <td class="c">${esc(row.state || '—')}</td>
  <td class="b">${esc(row.signal || '—')}</td>
  <td>${esc(row.desc || '—')}</td>
  <td>${colorHtml(row.color, row.color2)}</td>
  <td class="r">${esc(wire)}</td>
  <td>${esc(row.terminal || '—')}</td>
  <td class="c mono">${esc(row.wireNo || '—')}</td>
  <td>${esc(row.depart || '—')}</td>
</tr>`
          })
          .join('\n')
  const c = table.connector
  const meta = [c.model || '未绑定型号', `${c.cavities} 孔`, c.role].filter((item) => item !== '').join(' · ')
  return `<div class="pin-card">
  <div class="pin-head">
    <b>${esc(c.code || '未编号')}</b>
    ${c.name ? `<span class="pname">${esc(c.name)}</span>` : ''}
    <span class="pmeta">${esc(meta)}</span>
    ${c.sheets.length > 0 ? `<span class="pmeta">${esc(c.sheets.join(' / '))}</span>` : ''}
  </div>
  <div class="tw">
    <table class="grid pin-grid">
      <thead>
        <tr>
          <th class="c w-no">孔号</th><th class="c w-st">状态</th><th>端子代号</th><th>功能描述</th>
          <th class="w-color">线色</th><th class="r w-mm">线径</th><th>端子系列</th>
          <th class="w-wno">线号</th><th>去向</th>
        </tr>
      </thead>
      <tbody>
${body}
      </tbody>
    </table>
  </div>
</div>`
}

function bomHtml(bom: BomRow | null): string {
  if (bom === null) {
    return '<p class="empty-note">物料清单还没有生成。</p>'
  }
  const rows =
    bom.materials.length === 0
      ? '<tr><td colspan="7" class="empty">没有物料行</td></tr>'
      : bom.materials
          .map(
            (row) => `<tr>
  <td class="c">${esc(row.kind || '—')}</td>
  <td class="mono">${esc(row.code || '—')}</td>
  <td>${esc(row.name || '—')}</td>
  <td class="r">${esc(row.qty)}</td>
  <td class="c">${esc(row.unit || '—')}</td>
  <td>${esc(row.usedIn.join('、') || '—')}</td>
  <td>${esc(row.remark.join('；') || '—')}</td>
</tr>`
          )
          .join('\n')
  const gaps =
    bom.gaps.length === 0
      ? ''
      : `<div class="gaps"><b>算不全的地方（${bom.gaps.length}）：</b><ul>${bom.gaps
          .map((item) => `<li>${esc(item)}</li>`)
          .join('')}</ul></div>`
  const meters = (bom.wireLengthMm / 1000).toFixed(2)
  const summary = `导线 ${bom.wireCount} 根 · 合计 ${meters} m · 缺长度 ${bom.wireNoLength} 根 · 缺长度来源 ${bom.wireNoSrc} 根`
  return `<p class="note">${esc(summary)}</p>
  <div class="tw">
    <table class="grid bom-grid">
      <thead>
        <tr>
          <th class="c w-kind">类别</th><th class="w-code">件号</th><th>名称</th>
          <th class="r w-qty">数量</th><th class="c w-unit">单位</th><th>用在哪</th><th>备注</th>
        </tr>
      </thead>
      <tbody>
${rows}
      </tbody>
    </table>
  </div>
  ${gaps}`
}

function imagesHtml(images: SheetImage[]): string {
  if (images.length === 0) return '<p class="empty-note">没有可显示的标准件图（标准件目录里还没给这些件挂图）。</p>'
  return `<div class="cards">
${images
  .map(
    (item) => `<figure class="card">
  <div class="thumb">${
    item.dataUrl === null
      ? '<span class="noimg">无图</span>'
      : `<img src="${esc(item.dataUrl)}" alt="${esc(item.code)}" />`
  }</div>
  <figcaption>
    <b>${esc(item.code)}</b>
    <span>${esc(item.name || '—')}</span>
    <em>${esc(item.kind)}</em>
  </figcaption>
</figure>`
  )
  .join('\n')}
</div>`
}

/** 组装成完整的单文件 HTML。 */
export function buildSheetHtml(input: SheetInput): string {
  const opt = input.options
  const hasDrawing = opt.drawing && input.svg !== ''
  const sections: string[] = []
  const navChips: string[] = []
  let seq = 0
  if (opt.pins) {
    seq += 1
    const cards = input.pinTables.length === 0
      ? '<p class="empty-note">还没有接插件孔位表。</p>'
      : input.pinTables.map((table) => pinTableHtml(table, opt.hideEmpty)).join('\n')
    sections.push(`<section class="sec" id="sec-pins">
  <h2><span class="idx">${String(seq).padStart(2, '0')}</span>接插件孔位表<span class="count">${input.pinTables.length} 台</span></h2>
  ${cards}
</section>`)
    navChips.push(`<a href="#sec-pins">孔位表<b>${input.pinTables.length}</b></a>`)
  }
  if (opt.bom) {
    seq += 1
    sections.push(`<section class="sec" id="sec-bom">
  <h2><span class="idx">${String(seq).padStart(2, '0')}</span>物料清单<span class="count">${input.bom?.materials.length ?? 0} 行</span></h2>
  ${bomHtml(input.bom)}
</section>`)
    navChips.push(`<a href="#sec-bom">物料清单<b>${input.bom?.materials.length ?? 0}</b></a>`)
  }
  if (opt.images) {
    seq += 1
    sections.push(`<section class="sec" id="sec-images">
  <h2><span class="idx">${String(seq).padStart(2, '0')}</span>标准件图册<span class="count">${input.images.length} 张</span></h2>
  ${imagesHtml(input.images)}
</section>`)
    navChips.push(`<a href="#sec-images">标准件图册<b>${input.images.length}</b></a>`)
  }

  // 标题栏：优先用解析后的 DrawingMeta（与图框、导出同一套），没有时退回基础字段
  const m = input.meta
  const v = (text: string | undefined, fallback = '—') => esc((text ?? '').trim() || fallback)
  const number = m?.number ?? (input.drawings[0] || input.code || '—')
  const titleText = m?.title ?? (input.name || input.code || '未命名线束')
  const versions = input.revisions ?? []
  const revHtml =
    versions.length === 0
      ? ''
      : `<div class="revs"><b>修订记录</b><table class="grid"><thead><tr><th>版本</th><th>日期</th><th>修订说明</th><th>编制</th></tr></thead><tbody>${versions
          .map((item) => `<tr><td class="c">${esc(item.version || '—')}</td><td class="c mono">${esc(item.date || '—')}</td><td>${esc(item.description || '—')}</td><td>${esc(item.by || '—')}</td></tr>`)
          .join('')}</tbody></table></div>`
  const legendHtml = `<div class="legend"><b>图例 · 图纸符号（0.2 冻结版）</b><ul>
<li><i class="lg lg-joint"></i>连通点</li><li><i class="lg lg-cross"></i>跨线不连</li>
<li><i class="lg lg-splice"></i>并接点 ◎（紫色）</li><li><i class="lg lg-ground"></i>搭铁点</li>
<li><i class="lg lg-branch"></i>拓扑分支点</li><li><i class="lg lg-open"></i>未画分支断口</li>
<li><i class="lg lg-male"></i>公头（舌片）</li><li><i class="lg lg-female"></i>母头（凹口）</li>
<li><i class="lg lg-blank"></i>空置孔 ×+■（盲堵）</li><li><i class="lg lg-reserved"></i>预留孔（虚线圈）</li>
<li><i class="lg lg-wire"></i>导线按线色 / 线号</li>
</ul></div>`

  const title = [input.code, input.name].filter((item) => item !== '').join(' ')
  const stats = [
    `接插件 ${input.stats.connectors} 台`,
    `孔位 ${input.stats.pins} 个`,
    `导线 ${input.stats.wires} 根`,
    input.stats.meters !== '' ? `导线长度 ${input.stats.meters}` : ''
  ]
    .filter((item) => item !== '')
    .join(' · ')

  const docBody =
    sections.length > 0
      ? sections.join('\n')
      : '<p class="empty-note pad">当前没有勾选要放进右边的明细块（孔位表 / 物料清单 / 标准件图册）。</p>'

  const viewer =
    hasDrawing
      ? `<aside class="viewer-pane" id="viewer">
  <div class="viewer-head">
    <div class="vtitle"><b>线束总图</b><span>滚轮缩放 · 拖动平移 · 双击放大</span></div>
    <div class="vtools">
      <button type="button" data-act="out" title="缩小">−</button>
      <span class="zoom-pct" id="zoomPct">100%</span>
      <button type="button" data-act="in" title="放大">＋</button>
      <span class="vsep"></span>
      <button type="button" data-act="fit" title="缩放到刚好放进窗口">适应</button>
      <button type="button" data-act="actual" title="原始比例">1:1</button>
      <button type="button" data-act="full" id="fullBtn" title="放大查看器（Esc 退出）">全屏</button>
    </div>
  </div>
  <div class="viewer-stage" id="stageWrap">
    <div class="stage" id="stage">${input.svg}</div>
    <div class="viewer-hint">图纸可放大查看：滚轮缩放 · 按住拖动平移 · 双击切换放大 / 适应</div>
  </div>
</aside>`
      : ''

  const splitter = hasDrawing ? '<div class="splitter" id="splitter" title="拖动调整两栏宽度，双击还原"></div>' : ''
  const layoutSwitch = hasDrawing
    ? `<div class="seg" role="group" aria-label="布局切换">
    <button type="button" data-layout="both" class="on" title="左边图纸，右边明细">双栏</button>
    <button type="button" data-layout="drawing" title="只看图纸">仅图纸</button>
    <button type="button" data-layout="doc" title="只看明细">仅文档</button>
  </div>`
    : ''

  const embed = input.embed === true
  const topbar = embed
    ? ''
    : `<header class="topbar">
  <div class="brand"><b>线束图纸文档</b><span>AutoKit · 线束设计</span></div>
  <div class="top-title">
    <b>${esc(title || '未命名线束')}</b>
    <em>${esc(input.drawings.length > 0 ? `图页 ${input.drawings.join(' / ')}` : '')}</em>
  </div>
  <div class="spacer"></div>
  ${layoutSwitch}
  <button type="button" class="top-act primary" id="printBtn" title="打开打印预览：图纸与明细会按顺序排成可打印页面">打印 / 预览</button>
</header>`

  return `<!doctype html>
<html lang="zh-CN">
<head>
<meta charset="utf-8" />
<meta name="viewport" content="width=device-width, initial-scale=1" />
<title>${esc(title || '线束图纸文档')}</title>
 <style>${sheetCss()}</style>
</head>
<body data-layout="both"${embed ? ' data-embed="1"' : ''} class="${hasDrawing ? '' : 'no-drawing'}">
${topbar}
<main class="workspace" id="workspace">
  ${viewer}
  ${splitter}
  <section class="doc-pane" id="docPane">
    <nav class="doc-nav">
      ${navChips.join('')}
      <span class="nav-note">右栏可独立滚动${hasDrawing ? ' · 拖动中间分隔条可调宽度' : ''}</span>
    </nav>
    <div class="doc-scroll">
      <article class="paper">
        <div class="paper-head"><b>图纸明细</b><span>${esc(stats || '—')}</span></div>
        <table class="titleblock">
          <tr>
            <th>图名</th><td colspan="3">${esc(titleText)} <em class="tb-kind">${esc(m?.kind ?? '线束拓扑图（总图）')}</em></td>
          </tr>
          <tr>
            <th>图号</th><td>${esc(number)}</td>
            <th>版本</th><td>${v(m?.version, 'A')}</td>
          </tr>
          <tr>
            <th>线束编号</th><td>${esc(input.code || '—')}</td>
            <th>线束名称</th><td>${esc(input.name || '—')}</td>
          </tr>
          <tr>
            <th>图幅</th><td>${v(m?.sheetSize, 'A3')}</td>
            <th>比例</th><td>${v(m?.scale, '不按比例')}</td>
          </tr>
          <tr>
            <th>单位</th><td>${v(m?.unit, 'mm')}</td>
            <th>页次</th><td>${m ? `${m.page} / ${m.pages}` : '1 / 1'}</td>
          </tr>
          <tr>
            <th>设计</th><td>${v(m?.designer)}</td>
            <th>审核</th><td>${v(m?.checker)}</td>
          </tr>
          <tr>
            <th>批准</th><td>${v(m?.approver)}</td>
            <th>日期</th><td>${v(m?.date, input.dateText)}</td>
          </tr>
          <tr>
            <th>状态</th><td>${v(m?.status, '设计校核图（非生产）')}</td>
            <th>图页</th><td>${esc(input.drawings.join(' / ') || '—')}</td>
          </tr>
          <tr>
            <th>备注</th><td colspan="3">${esc(input.remark || '—')}</td>
          </tr>
        </table>
        ${legendHtml}
        ${revHtml}
${docBody}
        <footer class="doc-foot">
          <span>AutoKit 自动生成 · 数据以保存时为准</span>
          <span>${esc(title)}</span>
        </footer>
      </article>
    </div>
  </section>
</main>
<script>${SHEET_SCRIPT}</script>
</body>
</html>`
}
