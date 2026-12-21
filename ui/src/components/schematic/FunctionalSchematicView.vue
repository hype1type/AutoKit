<script setup lang="ts">
/**
 * 功能分页原理图（只读）：网表 → 分页规划 → SVG。
 *
 * 不复用整束画板的长距离自动走线：元件只画到网络标号（短线 + 标号），
 * 跨页连接只留 `→Pn` 引用。页面 / 卡片 / 坐标全部由 `planFunctionalPages`
 * 纯函数算好，本组件只负责显示、跳页与导出。
 */
import { computed, nextTick, onBeforeUnmount, onMounted, ref, watch } from 'vue'

import type { DrawingMeta } from '../../ui/drawingSheet'
import type { NetlistModel } from '../../ui/netlistModel'
import { exportSchematicPng, exportSchematicSvg, schematicSvgMarkup, withDrawingFrame } from '../../ui/schematicExport'
import {
  FUNC_CARD_HEADER,
  FUNC_ROW_H,
  planFunctionalPages,
  type FunctionalSymbol
} from '../../ui/schematicPagePlanner'
import { schematicPalette } from '../../ui/schematicStyle'
import { toastError, toastOk } from '../../ui/feedback'
import SchematicSymbol from './SchematicSymbol.vue'

const props = defineProps<{
  model: NetlistModel
  meta: DrawingMeta
}>()

const dark = ref(false)
let themeObserver: MutationObserver | null = null

function syncTheme(): void {
  dark.value = document.documentElement.dataset.theme === 'dark'
}

onMounted(() => {
  syncTheme()
  themeObserver = new MutationObserver(syncTheme)
  themeObserver.observe(document.documentElement, { attributes: true, attributeFilter: ['data-theme'] })
})

onBeforeUnmount(() => {
  themeObserver?.disconnect()
  themeObserver = null
})

function short(text: string, max: number): string {
  return text.length > max ? `${text.slice(0, Math.max(1, max - 1))}…` : text
}

const plan = computed(() => planFunctionalPages(props.model))
const pageIndex = ref(0)
const activeNet = ref('')
const exporting = ref('')
const svgEl = ref<SVGSVGElement | null>(null)
const page = computed(() => plan.value.pages[pageIndex.value] ?? null)

/** 屏幕跟随界面主题切换浅/深纸；导出时固定浅色纸（与图纸导出口径一致）。 */
const p = computed(() => schematicPalette(dark.value && !exporting.value))

const netTone = computed(() => {
  const pal = p.value
  return {
    power: pal.warn,
    powerBg: pal.warnSoft,
    ground: pal.ok,
    groundBg: pal.dark ? `color-mix(in srgb, ${pal.ok} 18%, transparent)` : '#dcfce7',
    signal: pal.dark ? pal.accent : '#1d4ed8',
    signalBg: pal.dark ? pal.accentSoft : '#e0e7ff'
  }
})

watch(
  () => props.model,
  () => {
    pageIndex.value = 0
    activeNet.value = ''
  }
)

function goPage(index: number): void {
  if (index < 0 || index >= plan.value.pages.length) return
  pageIndex.value = index
  activeNet.value = ''
}

function goPageNo(no: number): void {
  const idx = plan.value.pages.findIndex((item) => item.pageNo === no)
  if (idx >= 0) goPage(idx)
}

function goRef(ref: string): void {
  const no = Number(ref.replace(/^P/, ''))
  if (Number.isFinite(no)) goPageNo(no)
}

function toggleNet(netId: string): void {
  if (!netId) return
  activeNet.value = activeNet.value === netId ? '' : netId
}

function rowDim(rowNetId: string): number {
  if (!activeNet.value) return 1
  return rowNetId === activeNet.value ? 1 : 0.28
}

function netText(label: string, wires: string[]): string {
  const list = wires.slice(0, 3).join('/')
  return list ? `${label} · ${list}` : label
}

function netColor(kind: string): string {
  if (kind === 'power') return netTone.value.power
  if (kind === 'ground') return netTone.value.ground
  return netTone.value.signal
}

function netBg(kind: string): string {
  if (kind === 'power') return netTone.value.powerBg
  if (kind === 'ground') return netTone.value.groundBg
  return netTone.value.signalBg
}

function iconKind(symbol: FunctionalSymbol): 'connector' | 'relay' | 'switch' | 'fuse' | 'ground' | 'load' {
  if (symbol.kind === 'connector') return 'connector'
  if (symbol.kind === 'fuse') return 'fuse'
  if (symbol.kind === 'ground') return 'ground'
  if (symbol.subtitle.includes('继电器')) return 'relay'
  if (symbol.subtitle.includes('开关')) return 'switch'
  if (symbol.subtitle.includes('fuseBox')) return 'fuse'
  return 'load'
}

function pageTone(kind: string): string {
  if (kind === 'power') return p.value.warn
  if (kind === 'ground') return p.value.ok
  if (kind === 'connector') return p.value.muted
  return p.value.accent
}

function pageMeta(): DrawingMeta {
  const current = page.value
  return {
    ...props.meta,
    title: `${props.meta.title} · ${current?.title ?? ''}`,
    page: current?.pageNo ?? 1,
    pages: plan.value.total
  }
}

function exportName(ext: string): string {
  const raw = `${props.model.harnessCode}-P${page.value?.pageNo ?? 1}-${page.value?.title ?? '原理图'}`
  return `${raw.replace(/[\\/:*?"<>|]/g, '_')}.${ext}`
}

async function exportSvg(): Promise<void> {
  if (!page.value || !svgEl.value || exporting.value) return
  exporting.value = 'svg'
  try {
    await nextTick()
    const raw = schematicSvgMarkup(svgEl.value, page.value.width, page.value.height)
    const framed = withDrawingFrame(raw, page.value.width, page.value.height, pageMeta())
    const path = await exportSchematicSvg(framed.markup, exportName('svg'))
    if (path) toastOk(`已导出 ${path}`)
  } catch (error) {
    toastError(error, '导出功能原理图 SVG 失败')
  } finally {
    exporting.value = ''
  }
}

async function exportPng(): Promise<void> {
  if (!page.value || !svgEl.value || exporting.value) return
  exporting.value = 'png'
  try {
    await nextTick()
    const raw = schematicSvgMarkup(svgEl.value, page.value.width, page.value.height)
    const framed = withDrawingFrame(raw, page.value.width, page.value.height, pageMeta())
    const res = await exportSchematicPng(framed.markup, exportName('png'), framed.width, framed.height)
    if (res) toastOk(`已导出 ${res.path}`)
  } catch (error) {
    toastError(error, '导出功能原理图 PNG 失败')
  } finally {
    exporting.value = ''
  }
}

</script>

<template>
  <div class="func-view">
    <div class="func-bar">
      <div class="page-tabs" role="tablist" aria-label="功能原理图分页">
        <button
          v-for="(item, idx) in plan.pages"
          :key="item.id"
          type="button"
          role="tab"
          :aria-selected="idx === pageIndex"
          :class="{ active: idx === pageIndex }"
          :title="`第 ${item.pageNo} 页 · ${item.title}`"
          @click="goPage(idx)"
        >
          <span class="pno">P{{ item.pageNo }}</span>
          <span class="pname">{{ short(item.title, 10) }}</span>
        </button>
      </div>
      <span class="bar-fill" />
      <span v-if="activeNet" class="active-net">
        高亮网络 {{ activeNet }}
        <button type="button" @click="activeNet = ''">清除</button>
      </span>
      <el-button size="small" :loading="exporting === 'svg'" :disabled="!page" @click="exportSvg">导出 SVG</el-button>
      <el-button size="small" :loading="exporting === 'png'" :disabled="!page" @click="exportPng">导出 PNG</el-button>
    </div>

    <div v-if="page" class="func-canvas">
      <svg
        ref="svgEl"
        class="func-svg"
        :style="{ background: p.paper, boxShadow: p.dark ? '0 4px 18px rgba(0, 0, 0, 0.45)' : undefined }"
        :data-functional-page="page.kind"
        :viewBox="`0 0 ${page.width} ${page.height}`"
        :width="page.width"
        :height="page.height"
        xmlns="http://www.w3.org/2000/svg"
        font-family="Microsoft YaHei, Consolas, sans-serif"
      >
        <rect x="0" y="0" :width="page.width" :height="page.height" :fill="p.paper" />
        <rect x="12" y="12" :width="page.width - 24" :height="page.height - 24" fill="none" :stroke="p.border" stroke-width="1" />

        <!-- 页眉 -->
        <rect x="12" y="12" :width="page.width - 24" height="56" :fill="p.panelAlt" />
        <line x1="12" y1="68" :x2="page.width - 12" y2="68" :stroke="p.border" stroke-width="1" />
        <rect x="24" y="27" width="6" height="28" rx="3" :fill="pageTone(page.kind)" />
        <text x="40" y="40" :fill="p.text" font-size="20" font-weight="700">{{ page.title }}</text>
        <text x="40" y="57" :fill="p.muted" font-size="10.5">{{ page.subtitle }}</text>
        <text :x="page.width - 26" y="38" text-anchor="end" :fill="p.text" font-size="14" font-weight="700" class="mono">
          P{{ page.pageNo }} / {{ plan.total }}
        </text>
        <text :x="page.width - 26" y="56" text-anchor="end" :fill="p.muted" font-size="10">
          {{ model.harnessCode }} {{ model.harnessName }}
        </text>

        <!-- 符号卡片 -->
        <g
          v-for="sym in page.symbols"
          :key="sym.id"
          :transform="`translate(${sym.x} ${sym.y})`"
          :data-fn-symbol="sym.kind"
          :data-symbol-title="sym.title"
        >
          <title>{{ `${sym.title} · ${sym.subtitle}` }}</title>
          <rect
            :width="sym.width"
            :height="sym.height"
            rx="8"
            :fill="p.panel"
            :stroke="p.border"
            stroke-width="1.2"
          />
          <path
            :d="`M 1 9 Q 1 1 9 1 H ${sym.width - 9} Q ${sym.width - 1} 1 ${sym.width - 1} 9 V ${FUNC_CARD_HEADER} H 1 Z`"
            :fill="p.panelAlt"
          />
          <line x1="1" :y1="FUNC_CARD_HEADER" :x2="sym.width - 1" :y2="FUNC_CARD_HEADER" :stroke="p.border" stroke-width="1" />
          <SchematicSymbol
            :kind="iconKind(sym)"
            :x="10"
            :y="11"
            :size="24"
            :palette="p"
            :selected="false"
          />
          <text x="42" y="22" :fill="p.text" font-size="13" font-weight="700" class="mono">{{ short(sym.title, 26) }}</text>
          <text x="42" y="37" :fill="p.muted" font-size="9">{{ short(sym.subtitle, 62) }}</text>

          <g
            v-for="(row, idx) in sym.rows"
            :key="`${row.label}:${idx}:${row.netId}`"
            :transform="`translate(0 ${FUNC_CARD_HEADER + idx * FUNC_ROW_H})`"
            :opacity="rowDim(row.netId)"
            :data-fn-row="row.label"
            :data-net-id="row.netId"
          >
            <!-- 孔号 / 端口号（保留完整「接插件.孔」如 HX01.5） -->
            <rect x="8" y="2" width="62" height="17" rx="4" :fill="p.chipBg" />
            <text x="39" y="14" text-anchor="middle" :fill="p.text" font-size="8.2" class="mono">{{ short(row.label, 10) }}</text>
            <!-- 端子代号 / 名称 -->
            <text x="76" y="14" :fill="row.signal ? p.text : p.faint" font-size="9.8">
              {{ short(row.signal || '—', 13) }}
            </text>
            <!-- 说明 / 绑定 -->
            <text x="170" y="14" :fill="p.faint" font-size="8.2">{{ short(row.detail, 22) }}</text>

            <template v-if="row.netId">
              <!-- 短线 + 网络标号 -->
              <line x1="316" y1="10.5" x2="342" y2="10.5" :stroke="netColor(row.netKind)" stroke-width="1.4" />
              <circle cx="316" cy="10.5" r="2" :fill="netColor(row.netKind)" />
              <g class="net-chip" @click.stop="toggleNet(row.netId)">
                <title>{{ `${row.netLabel}${row.wires.length ? ` · 线号 ${row.wires.join(' / ')}` : ''}（点击高亮同网络）` }}</title>
                <rect
                  x="342"
                  y="2"
                  :width="row.crossPages.length ? 142 : 190"
                  height="17"
                  rx="4"
                  :fill="netBg(row.netKind)"
                  :stroke="netColor(row.netKind)"
                  :stroke-width="activeNet === row.netId ? 1.8 : 0.8"
                />
                <text x="348" y="14" :fill="netColor(row.netKind)" font-size="8.8" class="mono">
                  {{ short(netText(row.netLabel, row.wires), row.crossPages.length ? 20 : 27) }}
                </text>
              </g>
              <text
                v-if="row.crossPages.length"
                :x="sym.width - 8"
                y="14"
                text-anchor="end"
                :fill="p.accent"
                font-size="8.2"
                class="cross-ref mono"
                @click.stop="goRef(row.crossPages[0])"
              >→{{ short(row.crossPages.join(','), 5) }}</text>
            </template>
            <text v-else x="342" y="14" :fill="p.faint" font-size="8.6">未接线</text>
          </g>
        </g>

        <!-- 页脚 -->
        <line x1="12" :y1="page.height - 44" :x2="page.width - 12" :y2="page.height - 44" :stroke="p.border" stroke-width="1" />
        <text x="26" :y="page.height - 24" :fill="p.muted" font-size="9.5">
          读图：短线接到网络标号（同标号即同网络）；→Pn 为跨页引用，点击可跳页；点击网络标号高亮同网络
        </text>
        <text :x="page.width - 26" :y="page.height - 24" text-anchor="end" :fill="p.faint" font-size="9">
          {{ model.harnessCode }} · 功能原理图 · 共 {{ plan.total }} 页
        </text>
      </svg>
      <p v-if="page.symbols.length === 0" class="empty-page">这一页暂时没有符号，补充导线或孔位后会自动生成。</p>
    </div>
    <p v-else class="empty-page">暂时没有可生成的功能原理图数据：先补接插件孔位和导线。</p>
  </div>
</template>

<style scoped>
.func-view {
  display: flex;
  flex-direction: column;
  flex: 1;
  min-height: 0;
  background: var(--bg);
}
.func-bar {
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 6px 12px;
  border-bottom: 1px solid var(--border);
  background: var(--panel);
  flex-wrap: wrap;
}
.page-tabs {
  display: flex;
  gap: 4px;
  flex-wrap: wrap;
  max-width: 70%;
}
.page-tabs button {
  display: inline-flex;
  align-items: center;
  gap: 5px;
  border: 1px solid var(--border);
  background: var(--panel);
  color: var(--text);
  border-radius: 6px;
  padding: 3px 8px;
  font-size: 12px;
  cursor: pointer;
}
.page-tabs button:hover {
  border-color: var(--accent);
}
.page-tabs button.active {
  background: var(--accent-soft, rgba(37, 99, 235, 0.14));
  border-color: var(--accent);
  color: var(--accent);
  font-weight: 600;
}
.page-tabs .pno {
  font-family: var(--font-mono);
  font-size: 10.5px;
  opacity: 0.75;
}
.bar-fill {
  flex: 1;
}
.active-net {
  display: inline-flex;
  align-items: center;
  gap: 5px;
  font-size: 11.5px;
  color: var(--accent);
}
.active-net button {
  border: 1px solid var(--border);
  background: transparent;
  color: var(--muted);
  border-radius: 4px;
  font-size: 10.5px;
  padding: 1px 5px;
  cursor: pointer;
}
.func-canvas {
  flex: 1;
  min-height: 0;
  overflow: auto;
  padding: 14px;
  display: flex;
  flex-direction: column;
  align-items: center;
}
.func-svg {
  width: 100%;
  max-width: 1180px;
  height: auto;
  flex: none;
  border-radius: 8px;
  box-shadow: 0 4px 18px rgba(0, 0, 0, 0.16);
}
.func-svg .mono {
  font-family: Consolas, 'Microsoft YaHei', monospace;
}
.net-chip {
  cursor: pointer;
}
.cross-ref {
  cursor: pointer;
  text-decoration: underline;
}
.empty-page {
  padding: 24px;
  text-align: center;
  color: var(--muted);
  font-size: 13px;
}
</style>