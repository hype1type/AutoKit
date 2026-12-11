// 从 RecordTable.vue 抠出真实 <style>，加上真实样本数据，生成 docs/parser-table-fit.html。
// 想改预览就改组件再跑一遍 —— 不要手改生成的 HTML，那份会漂。
// 用法（仓库根目录）：node docs/gen-parser-table-fit.mjs
import { readFileSync, writeFileSync, readdirSync } from 'node:fs'

const vue = readFileSync('ui/src/components/parser/RecordTable.vue', 'utf8')
const style = vue.slice(vue.indexOf('<style scoped>') + 14, vue.lastIndexOf('</style>'))

// 变量（主题色、字体）直接内联进来，预览页就不再依赖 ui/dist 的哈希文件名
const assets = readdirSync('ui/dist/assets')
const baseCss = readFileSync(`ui/dist/assets/${assets.find((f) => /^index-.*\.css$/.test(f))}`, 'utf8')

// 真实数据（来自 crates/carre-core/tests/parse_expected.json 的取值）
const rows = [
  ['Q32012T13F61', '六角法兰面螺母', '粗牙普通螺纹', '12', 'T13', '钢 10', 'F61', '锌铝涂层 银灰色', 'GB/T 6177.1—2000', '', 'on'],
  ['Q32006', '六角法兰面螺母', '粗牙普通螺纹', '06', '—', '', '—', '', 'GB/T 6177.1—2000', 'hist', 'hist'],
  ['Q655C06655', '扩口式直通接头体', '', '06655', 'T32', '钢 12.9', 'F39', '镀锌 漂白钝化（三价铬钝化）', 'GB/T 5782—2000, GB/T 5783—2000', '', ''],
  ['Q1840612', '双头螺柱 ba=1.5d', '', '0612', 'T13', '钢 10', 'F39', '镀锌 漂白钝化（三价铬钝化）', 'GB/T 16674.1—2004', 'dup', ''],
  ['Q2140612', '塑料用六角法兰面自攻螺钉', '', '0612', 'T32', '钢 12.9', 'F61', '锌铝涂层 银灰色', 'GB/T 70.1—2008', 'warn', ''],
  ['Q999B1234', '特征代号 Q 不认识', '', '—', '', '—', '', '—', '—', 'err', '']
].map((r, i) => ({
  idx: String(i + 1).padStart(2, '0'),
  code: r[0],
  name: r[1],
  remark: r[2],
  spec: r[3],
  mat: [r[4], r[5]],
  sur: [r[6], r[7]],
  std: r[8],
  kind: r[9],
  mark: r[10]
}))

const tagOf = { dup: ['重复', 'dup'], warn: ['告警', 'warn'], err: ['错误', 'err'] }
const rowClass = { dup: 'is-dup', warn: 'is-warn', err: 'is-err' }
const codeClass = { dup: 'code dup', warn: 'code warn', err: 'code bad' }

const cell = (cls, text) => `<span class="${cls}">${text || ''}</span>`
const codeNote = (cls, [c, n], dim) =>
  `<span class="num ${cls}${dim ? ' dim' : ''}" title="${c}${n ? ' - ' + n : ''}"><span class="cd">${c}</span>${n ? `<span class="cn">${n}</span>` : ''}</span>`

const body = rows
  .map(
    (r, i) => `
      <div class="trow ${rowClass[r.kind] || ''}${r.mark === 'on' ? ' marked' : ''}${i % 2 ? ' even' : ''}">
        <span class="dot-cell col-dot"><span class="dot ${r.mark}"></span></span>
        <span class="idx col-idx">${r.idx}</span>
        <span class="${codeClass[r.kind] || 'code'} col-code" title="${r.code}">${r.code}</span>
        <span class="nm col-name" title="${r.name}"><span${r.kind === 'err' ? ' class="err"' : ''}>${r.name}</span>${r.remark ? `<span class="rm">${r.remark}</span>` : ''}</span>
        ${cell('num col-spec' + (r.spec === '—' ? ' dim' : ''), r.spec)}
        ${codeNote('col-material', r.mat, r.mat[0] === '—')}
        ${codeNote('col-surface', r.sur, r.sur[0] === '—')}
        <span class="std col-standard" title="${r.std}">${r.std}</span>
        <span class="state col-state">${tagOf[r.kind] ? `<span class="tag ${tagOf[r.kind][1]}">${tagOf[r.kind][0]}</span>` : ''}</span>
        <button type="button" class="chev col-chev">▸</button>
      </div>`
  )
  .join('')

const head = `<div class="thead">
        <span class="col-dot"></span>
        <span class="col-idx">#</span><span class="col-code">编号</span><span class="col-name">品种名称</span>
        <span class="col-spec">规格</span><span class="col-material">材料</span><span class="col-surface">表面</span>
        <span class="col-standard">采用标准</span><span class="col-state">状态</span><span class="col-chev"></span>
      </div>`

const panes = [635, 720, 900, 1080]
  .map(
    (w) => `<section class="pane">
    <p class="cap">结果区 ${w}px ${w === 635 ? '（默认窗口 1250 拉开输入栏时的实际宽度）' : w === 1080 ? '（收起输入栏）' : ''}</p>
    <div class="frame" style="width:${w}px">
      <div class="table-wrap">
        ${head}
        <div class="tbody">${body}</div>
      </div>
    </div>
  </section>`
  )
  .join('')

writeFileSync(
  'docs/parser-table-fit.html',
  `<!DOCTYPE html>
<meta charset="utf-8">
<title>解析表列宽 · 四档宽度实测</title>
<style>
  ${baseCss}
</style>
<style>
  body { margin: 0; padding: 18px 20px 26px; background: #eef0f4; font-family: var(--font-ui); }
  h1 { font-size: 15px; margin: 0 0 4px; color: #2b3346; }
  .note { font-size: 12px; color: #6b7488; margin: 0 0 16px; line-height: 1.7; }
  .pane { margin-bottom: 18px; }
  .cap { font-size: 11px; color: #6b7488; margin: 0 0 5px; }
  .frame { background: var(--panel); border: 1px solid var(--border); border-radius: 4px; }
  /* 组件样式原样注入，只有 .table-wrap 需要给个固定宽度当容器 */
  ${style}
</style>
<body>
  <h1>解析结果表：列宽按内容重排后的四档</h1>
  <p class="note">下面四块用的是组件里那份 CSS 原件（本页由 <code>docs/gen-parser-table-fit.mjs</code> 从 RecordTable.vue 抠出来生成，别手改），
  宽度分别是默认 635（窗口 1250 − 侧栏 190 − 输入栏 420）、小幅拉宽 720、跨过 760、收起输入栏 1080。<br>
  材料 / 表面 是「代号 + 灰字解释」：代号永不截断，解释按余量给省略号；760 以下整列收掉「采用标准」（值在展开区里），名称列独占宽度。</p>
  ${panes}
</body>
`
)
console.log('ok', style.length)
