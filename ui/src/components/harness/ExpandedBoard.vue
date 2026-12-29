<script setup lang="ts">
/**
 * 4.1–4.5 线束展开图视图：和拓扑画板并列的第二种绘制模式。
 *
 * 只负责把 `layoutExpanded` 的结果画成 SVG；布局、长度比例、工艺提示都在纯函数里，
 * 单独可测。图上明确标识「按比例 / 等长示意，不按比例」，未被当成生产展开图前不撒谎。
 */
import { computed, ref } from 'vue'
import { save as saveDialog } from '@tauri-apps/plugin-dialog'

import type {
  ConnectorRow,
  PinSetRow,
  SegmentTableRow,
  SpliceRow,
  TreeDoc,
  WireRow
} from '../../api/harness'
import { writeTextFile } from '../../api/system'
import { toastError, toastOk } from '../../ui/feedback'
import {
  expandedInputOf,
  expandedTitle,
  layoutExpanded,
  protectionColor,
  type ExpandedMode
} from '../../ui/harnessBoard/expandedBoard'
import { checkHarnessConsistency, consistencySummary } from '../../ui/harnessBoard/drawingConsistency'
import { buildExpandedReportHtml, buildExpandedSvg } from '../../ui/harnessBoard/expandedExport'

const props = defineProps<{
  tree: TreeDoc | null
  connectors?: ConnectorRow[]
  pins?: PinSetRow[]
  wires?: WireRow[]
  splices?: SpliceRow[]
  harnessCode?: string
  harnessName?: string
  drawingNo?: string
  revision?: string
  date?: string
}>()

const mode = ref<ExpandedMode>('proportional')
const layout = computed(() => {
  if (props.tree === null) return null
  return layoutExpanded(expandedInputOf(props.tree), mode.value)
})
const warnCount = computed(() => layout.value?.notes.filter((note) => note.level === 'warn').length ?? 0)

const consistency = computed(() => {
  if (props.tree === null) return []
  return checkHarnessConsistency({
    connectors: props.connectors ?? [],
    pins: props.pins ?? [],
    wires: { wires: props.wires ?? [], splices: props.splices ?? [] },
    nodes: props.tree.nodes,
    segments: props.tree.segments,
    fixedPoints: props.tree.fixedPoints ?? [],
    protections: props.tree.protections ?? [],
    attachments: props.tree.attachments ?? []
  })
})
const summary = computed(() => consistencySummary(consistency.value))

const localSegmentTable = computed<SegmentTableRow[]>(() => {
  if (props.tree === null) return []
  const wireList = props.wires ?? []
  const nodes = props.tree.nodes
  const label = (id: string): string => nodes.find((n) => n.id === id)?.name || nodes.find((n) => n.id === id)?.connector || id
  return props.tree.segments.map((seg) => {
    const fps = (props.tree!.fixedPoints ?? []).filter((fp) => fp.segmentId === seg.id)
    const pros = (props.tree!.protections ?? []).filter((pr) => pr.segmentId === seg.id)
    return {
      id: seg.id,
      from: seg.from,
      to: seg.to,
      fromLabel: label(seg.from),
      toLabel: label(seg.to),
      lengthMm: seg.lengthMm ?? null,
      lengthSrc: seg.lengthSrc ?? '',
      wrap: seg.wrap ?? '',
      wireCount: wireList.filter((w) => (w.segments ?? []).includes(seg.id)).length,
      fixedSummary: fps.map((fp) => `${fp.kind || '固定点'}${fp.positionMm !== null ? `@${fp.positionMm}` : ''}`).join('、'),
      protectionSummary: pros.map((pr) => `${pr.material} ${pr.startMm ?? 0}-${pr.endMm ?? seg.lengthMm ?? '?'}`).join('、')
    }
  })
})

function metaObj() {
  return {
    harnessCode: props.harnessCode ?? '',
    harnessName: props.harnessName ?? '',
    drawingNo: props.drawingNo ?? '',
    revision: props.revision ?? '',
    date: props.date ?? new Date().toISOString().slice(0, 10),
    pageNo: 1,
    pageCount: 1
  }
}

async function exportSvg(): Promise<void> {
  if (layout.value === null) return
  try {
    const code = props.harnessCode || '线束'
    const path = await saveDialog({
      defaultPath: `${code}-展开图.svg`,
      filters: [{ name: 'SVG 矢量图', extensions: ['svg'] }]
    })
    if (path === null || path === '') return
    await writeTextFile(path, buildExpandedSvg(layout.value, metaObj()))
    toastOk('展开图 SVG 已导出')
  } catch (err) {
    toastError(err, '导出展开图 SVG')
  }
}

async function exportReport(): Promise<void> {
  if (layout.value === null || props.tree === null) return
  try {
    const code = props.harnessCode || '线束'
    const path = await saveDialog({
      defaultPath: `${code}-线束报表.html`,
      filters: [{ name: 'HTML 报表', extensions: ['html'] }]
    })
    if (path === null || path === '') return
    await writeTextFile(
      path,
      buildExpandedReportHtml({
        layout: layout.value,
        meta: metaObj(),
        segmentTable: localSegmentTable.value,
        attachments: props.tree.attachments ?? []
      })
    )
    toastOk('线束报表已导出')
  } catch (err) {
    toastError(err, '导出线束报表')
  }
}

function pathD(path: { x: number; y: number }[]): string {
  return path.map((p, i) => `${i === 0 ? 'M' : 'L'}${p.x.toFixed(1)} ${p.y.toFixed(1)}`).join(' ')
}

function badgeText(lenMm: number | null, proportional: boolean): string {
  if (lenMm === null) return '长度未填'
  return proportional ? `${lenMm} mm` : `${lenMm} mm（示意）`
}
</script>

<template>
  <div class="expanded">
    <div class="ex-bar">
      <div class="seg-control" role="group" aria-label="展开图比例模式">
        <button type="button" :class="{ on: mode === 'proportional' }" @click="mode = 'proportional'">按长度比例</button>
        <button type="button" :class="{ on: mode === 'equal' }" @click="mode = 'equal'">等长示意</button>
      </div>
      <span v-if="layout !== null" class="badge" :class="{ warn: !layout.proportional }">
        {{ layout.proportional ? '按段长比例绘制' : '不按比例（存在未填长度的段或当前为等长示意）' }}
      </span>
      <span v-if="warnCount > 0" class="badge warn">工艺提醒 {{ warnCount }} 条</span>
      <span v-if="consistency.length > 0" class="badge" :class="{ warn: summary.errors > 0 }" title="跨图一致性 / DFM 校验">
        校验：{{ summary.errors }} 错 / {{ summary.warnings }} 提醒
      </span>
      <span class="spacer" />
      <button type="button" class="ex-btn" :disabled="layout === null" @click="exportSvg">导出展开图 SVG</button>
      <button type="button" class="ex-btn" :disabled="layout === null" @click="exportReport">导出图纸报表</button>
    </div>

    <div v-if="layout === null || layout.segments.length === 0" class="empty">
      走向树还没有分支段：先在「节点 → 拓扑节点 → 走向」里铺出结构，再回到这里看展开图。
    </div>

    <div v-else class="ex-body">
      <div class="canvas-wrap">
        <div class="sheet-title">
          <b>{{ expandedTitle(layout.mode) }}</b>
          <span>单位 mm · 展开图用于表达长度与工艺，不替代拓扑图</span>
        </div>
        <svg
          class="sheet"
          :viewBox="`0 0 ${layout.width} ${layout.height}`"
          :style="{ maxWidth: `${Math.max(layout.width, 520)}px` }"
          xmlns="http://www.w3.org/2000/svg"
          role="img"
          :aria-label="expandedTitle(layout.mode)"
        >
          <!-- 包覆带：压在束段下面，半透明 -->
          <g class="protections">
            <path
              v-for="pr in layout.protections"
              :key="`p-${pr.id}`"
              :d="pathD(pr.path)"
              fill="none"
              :stroke="protectionColor(pr.material)"
              stroke-width="11"
              stroke-linecap="round"
              stroke-linejoin="round"
              :stroke-opacity="pr.guessed ? 0.28 : 0.45"
              :stroke-dasharray="pr.guessed ? '5 4' : undefined"
            />
          </g>

          <!-- 束段折线 -->
          <g class="segments">
            <path
              v-for="seg in layout.segments"
              :key="`s-${seg.id}`"
              :d="pathD(seg.path)"
              fill="none"
              stroke="#3b4a5a"
              :stroke-width="Math.max(2, 6 - seg.depth)"
              stroke-linejoin="round"
              stroke-linecap="round"
            />
            <text
              v-for="seg in layout.segments"
              :key="`t-${seg.id}`"
              :x="(seg.path[0].x + seg.path[1].x) / 2"
              :y="Math.min(seg.path[0].y, seg.path[1].y) - 7"
              text-anchor="middle"
              class="seg-label"
            >{{ seg.id }} · {{ badgeText(seg.lenMm, seg.proportional) }}</text>
          </g>

          <!-- 固定点：小方块 + 件号 -->
          <g class="fixed">
            <g v-for="fp in layout.fixed" :key="`f-${fp.id}`">
              <rect
                :x="fp.x - 5"
                :y="fp.y - 5"
                width="10"
                height="10"
                :fill="fp.guessed ? '#f5f7fa' : '#e05a2b'"
                stroke="#b33c14"
                stroke-width="1.4"
                :stroke-dasharray="fp.guessed ? '2 2' : undefined"
              />
              <text :x="fp.x + 8" :y="fp.y - 8" class="fp-label">{{ fp.label }}</text>
            </g>
          </g>

          <!-- 节点 -->
          <g class="nodes">
            <g v-for="node in layout.nodes" :key="`n-${node.id}`">
              <circle :cx="node.x" :cy="node.y" r="4.5" fill="#ffffff" stroke="#243447" stroke-width="1.8" />
              <text :x="node.x" :y="node.y + 18" text-anchor="middle" class="node-label">{{ node.label }}</text>
            </g>
          </g>
        </svg>

        <div class="legend">
          <span><i class="sw-line" /> 分支段（标注长度）</span>
          <span><i class="sw-band" /> 包覆 / 保护件（起止按里程，虚线=起止未填全）</span>
          <span><i class="sw-fixed" /> 固定点（方块 + 件号，虚线=位置未填）</span>
        </div>
      </div>

      <aside class="notes">
        <h4>工艺与数据提示</h4>
        <p v-if="layout.notes.length === 0" class="ok">没有发现问题。技术要求：装配时按段长定位固定点，分支处不得硬折，包覆搭接按工艺卡执行。</p>
        <ul v-else>
          <li v-for="(note, i) in layout.notes" :key="i" :class="note.level">
            <b v-if="note.level === 'warn'">提醒</b> {{ note.text }}
          </li>
        </ul>
        <h4>跨图一致性 / DFM 校验</h4>
        <p v-if="consistency.length === 0" class="ok">原理图、线束图、展开图三图口径一致。</p>
        <ul v-else class="check-list">
          <li v-for="issue in consistency" :key="issue.id" :class="issue.severity === 'error' ? 'warn' : ''">
            <b>{{ issue.source }} · {{ issue.severity === 'error' ? '错误' : '提醒' }}</b> {{ issue.text }}
          </li>
        </ul>
        <h4>展开图说明</h4>
        <p class="muted">
          按长度比例时，图上水平跨度与各段长度成正比；分支点用直角折线连接，垂直落差仅用于避让排版，不代表实际弯曲尺寸。
          工艺约束（固定点间距 ≤ 600 mm、包覆不越界、长度缺失）会在左侧逐条列出。
        </p>
      </aside>
    </div>
  </div>
</template>

<style scoped>
.expanded {
  display: flex;
  flex-direction: column;
  min-height: 0;
  height: 100%;
  background: var(--panel, #fff);
  color: var(--text, #243447);
}
.ex-bar {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 8px;
  padding: 6px 10px;
  border-bottom: 1px solid var(--border, #d7dde5);
  background: var(--toolbar-bg, #f5f7fa);
  font-size: var(--font-size-sm);
}
.seg-control {
  display: inline-flex;
  border: 1px solid var(--border, #c9d2dd);
  border-radius: var(--radius-control);
  overflow: hidden;
}
.seg-control button {
  border: 0;
  background: transparent;
  padding: 4px 10px;
  font-size: var(--font-size-sm);
  cursor: pointer;
  color: var(--muted, #5b6b7d);
}
.seg-control button.on {
  background: var(--accent, #3b6fd4);
  color: #fff;
  font-weight: var(--font-weight-semibold);
}
.badge {
  font-size: var(--font-size-xs);
  padding: 2px 7px;
  border-radius: var(--radius-pill);
  background: #e8f2ff;
  color: #24538f;
}
.badge.warn {
  background: #fff3e0;
  color: #9a5b00;
}
.spacer {
  flex: 1 1 auto;
}
.ex-btn {
  height: 24px;
  padding: 0 9px;
  border: 1px solid var(--border, #c9d2dd);
  border-radius: var(--radius-control);
  background: var(--panel, #fff);
  color: var(--text, #243447);
  font-size: var(--font-size-sm);
  cursor: pointer;
}
.ex-btn:hover:not(:disabled) {
  border-color: var(--accent, #3b6fd4);
  color: var(--accent, #3b6fd4);
}
.ex-btn:disabled {
  opacity: 0.5;
  cursor: default;
}
.empty {
  padding: 36px 20px;
  text-align: center;
  color: var(--muted, #5b6b7d);
  font-size: var(--font-size-md);
}
.ex-body {
  flex: 1 1 auto;
  min-height: 0;
  display: flex;
  gap: 0;
  overflow: hidden;
}
.canvas-wrap {
  flex: 1 1 auto;
  min-width: 0;
  overflow: auto;
  padding: 14px 18px;
}
.sheet-title {
  display: flex;
  flex-wrap: wrap;
  align-items: baseline;
  gap: 10px;
  margin-bottom: 8px;
  font-size: var(--font-size-sm);
  color: var(--muted, #5b6b7d);
}
.sheet-title b {
  font-size: var(--font-size-lg);
  color: var(--text, #243447);
}
.sheet {
  width: 100%;
  height: auto;
  border: 1px solid var(--border, #cfd8e3);
  border-radius: var(--radius-panel);
  background: #fbfcfe;
  display: block;
}
.seg-label {
  font-size: var(--font-size-2xs);
  fill: #435468;
  font-family: Consolas, 'Microsoft YaHei', monospace;
}
.fp-label,
.node-label {
  font-size: var(--font-size-2xs);
  fill: #243447;
  paint-order: stroke;
  stroke: #fbfcfe;
  stroke-width: 3px;
  stroke-linejoin: round;
}
.fp-label {
  fill: #9a3a10;
}
.legend {
  display: flex;
  flex-wrap: wrap;
  gap: 6px 16px;
  margin-top: 8px;
  font-size: var(--font-size-xs);
  color: var(--muted, #5b6b7d);
}
.legend i {
  display: inline-block;
  vertical-align: middle;
  margin-right: 4px;
}
.sw-line {
  width: 22px;
  height: 4px;
  background: #3b4a5a;
  border-radius: var(--radius-micro);
}
.sw-band {
  width: 22px;
  height: 9px;
  background: rgba(74, 111, 165, 0.45);
  border-radius: var(--radius-micro);
}
.sw-fixed {
  width: 9px;
  height: 9px;
  background: #e05a2b;
  border: 1px solid #b33c14;
}
.notes {
  flex: 0 0 300px;
  overflow: auto;
  padding: 12px 14px;
  border-left: 1px solid var(--border, #d7dde5);
  background: var(--color-surface-subtle, #f8fafc);
  font-size: var(--font-size-sm);
}
.notes h4 {
  margin: 0 0 6px;
  font-size: var(--font-size-sm);
  color: var(--text, #243447);
}
.notes h4:not(:first-child) {
  margin-top: 14px;
}
.notes ul {
  margin: 0;
  padding-left: 0;
  list-style: none;
  display: flex;
  flex-direction: column;
  gap: 4px;
}
.notes li {
  padding: 5px 7px;
  border-radius: var(--radius-control);
  line-height: 1.45;
  background: #eef5ff;
  color: #2b4a6f;
}
.notes li.warn {
  background: #fff4e2;
  color: #8a4d00;
}
.notes li b {
  margin-right: 4px;
}
.notes .ok {
  margin: 0;
  color: #2e6b45;
  line-height: 1.5;
}
.notes .muted {
  margin: 0;
  color: var(--muted, #5b6b7d);
  line-height: 1.5;
}
/* 整条选择器必须都包在 :global() 里：Vue 的 scoped 编译器会把 :global(html[...]) 后面的
   .sheet 丢掉，编译成 `html[data-theme=dark]{…}` —— fill / stroke 是可继承属性，
   写到根元素会让全站所有 SVG 的文字都带上一层深色描边。 */
:global(html[data-theme='dark'] .sheet) {
  background: #18202b;
  border-color: #334154;
}
:global(html[data-theme='dark'] .seg-label) {
  fill: #c3d0df;
}
:global(html[data-theme='dark'] .node-label) {
  fill: #e2e9f2;
  stroke: #18202b;
}
:global(html[data-theme='dark'] .fp-label) {
  fill: #ffb37f;
  stroke: #18202b;
}
</style>