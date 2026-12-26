<script setup lang="ts">
/**
 * 走线追踪浮层面板（挂在图纸画布的右侧，不占画布宽度）。
 *
 * 两种入口：
 * - **导线**：列本束所有导线，点一根 → 图上只留这根线走过的束段和两端孔；
 * - **信号**：按端子代号 / 功能描述聚合，点一条 → 这条信号经过的孔、线和束段一起亮。
 *
 * 计算全在 `ui/harnessBoard/wireTrace.ts`（纯函数），这里只负责列出来和发选中项。
 */
import { computed, ref } from 'vue'

import type { ConnectorRow, PinSetRow, SpliceRow, TreeDoc, WireRow } from '../../api/harness'
import { paletteFor } from '../../ui/harnessBoard/boardPalette'
import {
  traceEndsText,
  traceSignals,
  wireTraceOfSignal,
  wireTraceOfWire,
  type TraceContext,
  type WireTrace
} from '../../ui/harnessBoard/wireTrace'

const props = defineProps<{
  wires: WireRow[]
  pinSets: PinSetRow[]
  connectors: ConnectorRow[]
  splices: SpliceRow[]
  tree: TreeDoc | null
  activeKey: string
  dark?: boolean
}>()

const emit = defineEmits<{
  (e: 'pick', trace: WireTrace | null): void
  (e: 'close'): void
}>()

const mode = ref<'wire' | 'signal'>('wire')
const keyword = ref('')

const ctx = computed<TraceContext>(() => ({
  wires: props.wires,
  pinSets: props.pinSets,
  connectors: props.connectors,
  splices: props.splices,
  tree: props.tree
}))

const palette = computed(() => paletteFor(props.dark))

function swatch(color: string): string {
  if (!color) return 'var(--accent, #3b58a5)'
  return palette.value.wire[color] ?? palette.value.wireUnknown
}

interface WireRowView {
  wire: WireRow
  ends: string
  text: string
}

const wireRows = computed<WireRowView[]>(() => {
  const all: WireRowView[] = props.wires.map((wire) => {
    const ends = traceEndsText(wire, ctx.value)
    const gauge = wire.wire === null ? '' : `${(wire.wire / 100).toFixed(2).replace(/0$/, '')}mm²`
    const colors = `${wire.color ?? ''}${wire.color2 ? `/${wire.color2}` : ''}`
    return { wire, ends, text: `${wire.no || wire.id} ${colors} ${gauge} ${ends}`.toLowerCase() }
  })
  const q = keyword.value.trim().toLowerCase()
  if (q === '') return all
  return all.filter((row) => row.text.includes(q))
})

const signals = computed(() => traceSignals(ctx.value))

function pickWire(wire: WireRow): void {
  const trace = wireTraceOfWire(wire, ctx.value)
  emit('pick', trace.key === props.activeKey ? null : trace)
}

function pickSignal(name: string): void {
  const trace = wireTraceOfSignal(name, ctx.value)
  if (trace === null) return
  emit('pick', trace.key === props.activeKey ? null : trace)
}
</script>

<template>
  <aside class="trace-panel">
    <div class="tp-head">
      <b>走线追踪</b>
      <span class="em">{{ wires.length }} 根</span>
      <button type="button" class="x" title="关闭" @click="emit('close')">×</button>
    </div>

    <div class="tp-tabs">
      <button type="button" :class="{ on: mode === 'wire' }" @click="mode = 'wire'">按导线</button>
      <button type="button" :class="{ on: mode === 'signal' }" @click="mode = 'signal'">按信号</button>
    </div>

    <template v-if="mode === 'wire'">
      <input
        v-model="keyword"
        class="tp-search"
        type="search"
        placeholder="搜线号 / 颜色 / 插件名称…"
        spellcheck="false"
      />
      <p class="tp-tip">点一根线 → 图上只留它走过的束段和两端孔；再点一次取消</p>
      <p v-if="wireRows.length === 0" class="tp-empty">
        {{ wires.length === 0 ? '这条线束还没有导线' : '没有匹配的导线' }}
      </p>
      <ul v-else class="tp-list">
        <li
          v-for="row in wireRows"
          :key="row.wire.id || row.wire.no"
          :class="{ on: activeKey === `wire:${row.wire.id || row.wire.no}` }"
          :title="`${row.wire.no || row.wire.id} · ${row.ends}`"
          @click="pickWire(row.wire)"
        >
          <i class="sw" :style="{ background: swatch(row.wire.color ?? '') }" />
          <div class="row-main">
            <span class="no">{{ row.wire.no || row.wire.id }}</span>
            <span class="ends">{{ row.ends }}</span>
          </div>
          <div class="meta">
            <span>{{ row.wire.color || '—' }}{{ row.wire.color2 ? `/${row.wire.color2}` : '' }}</span>
            <span v-if="row.wire.wire !== null">{{ (row.wire.wire / 100).toFixed(2).replace(/0$/, '') }} mm²</span>
          </div>
        </li>
      </ul>
    </template>

    <template v-else>
      <p class="tp-tip">按端子代号（空则用功能描述）聚合：点一条 → 这条信号的孔、线和束段一起亮</p>
      <p v-if="signals.length === 0" class="tp-empty">孔位表里还没填端子代号</p>
      <ul v-else class="tp-list">
        <li
          v-for="item in signals"
          :key="item.name"
          :class="{ on: activeKey === `signal:${item.name}` }"
          :title="item.name"
          @click="pickSignal(item.name)"
        >
          <i class="sw signal" />
          <div class="row-main">
            <span class="no">{{ item.name }}</span>
            <span class="ends">本束 {{ item.count }} 处</span>
          </div>
        </li>
      </ul>
    </template>
  </aside>
</template>

<style scoped>
.trace-panel {
  position: absolute;
  top: 12px;
  right: 12px;
  width: 300px;
  max-height: calc(100% - 24px);
  display: flex;
  flex-direction: column;
  border: 1px solid var(--border, #d9dee5);
  border-radius: var(--radius-panel);
  background: var(--panel, #fff);
  box-shadow: var(--shadow-overlay);
  font-size: var(--font-size-sm);
  color: var(--text, #1f2430);
  overflow: hidden;
  z-index: 6;
}

.tp-head {
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 8px 10px;
  border-bottom: 1px solid var(--border, #d9dee5);
}

.tp-head .em {
  color: var(--muted, #6b7280);
  font-size: var(--font-size-xs);
}

.tp-head .x {
  margin-left: auto;
  width: 20px;
  height: 20px;
  border: 0;
  background: transparent;
  color: var(--muted, #6b7280);
  cursor: pointer;
  font-size: var(--font-size-lg);
}

.tp-tabs {
  display: flex;
  gap: 2px;
  padding: 6px 8px 0;
}

.tp-tabs button {
  flex: 1;
  height: 26px;
  border: 1px solid var(--border, #d9dee5);
  border-radius: var(--radius-control);
  background: transparent;
  color: var(--muted, #6b7280);
  font: inherit;
  font-size: var(--font-size-sm);
  cursor: pointer;
}

.tp-tabs button.on {
  border-color: var(--accent, #3b58a5);
  background: var(--accent-soft, #eef2fb);
  color: var(--accent, #3b58a5);
  font-weight: var(--font-weight-semibold);
}

.tp-search {
  margin: 8px 10px 0;
  height: 26px;
  padding: 0 8px;
  border: 1px solid var(--border, #d9dee5);
  border-radius: var(--radius-control);
  background: var(--panel, #fff);
  color: var(--text, #1f2430);
  font: inherit;
  font-size: var(--font-size-sm);
  outline: none;
}

.tp-search:focus {
  border-color: var(--accent, #3b58a5);
}

.tp-tip {
  margin: 6px 10px;
  color: var(--muted, #6b7280);
  font-size: var(--font-size-xs);
  line-height: 1.45;
}

.tp-empty {
  margin: 0;
  padding: 14px 10px 16px;
  color: var(--muted, #6b7280);
  font-size: var(--font-size-sm);
  text-align: center;
}

.tp-list {
  margin: 0;
  padding: 2px 0 6px;
  list-style: none;
  overflow-y: auto;
  border-top: 1px solid var(--border, #d9dee5);
}

.tp-list li {
  display: grid;
  grid-template-columns: 10px 1fr auto;
  align-items: center;
  gap: 8px;
  padding: 6px 10px;
  cursor: pointer;
}

.tp-list li:hover {
  background: var(--row-hover, #f3f6fb);
}

.tp-list li.on {
  background: var(--accent-soft, #eef2fb);
  box-shadow: inset 2px 0 0 var(--accent, #3b58a5);
}

.sw {
  width: 8px;
  height: 22px;
  border-radius: var(--radius-micro);
  border: 1px solid rgba(0, 0, 0, 0.12);
}

.sw.signal {
  background: var(--accent, #3b58a5);
}

.row-main {
  min-width: 0;
  display: flex;
  flex-direction: column;
  gap: 2px;
}

.no {
  font-weight: var(--font-weight-semibold);
  font-size: var(--font-size-sm);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}

.ends {
  color: var(--muted, #6b7280);
  font-size: var(--font-size-xs);
  line-height: 1.45;
  /* 接插件名称跟在编号-孔号后面，两端加起来一行放不下：允许换行，不截断 */
  white-space: normal;
  overflow-wrap: anywhere;
}

.meta {
  display: flex;
  flex-direction: column;
  align-items: flex-end;
  gap: 2px;
  color: var(--muted, #6b7280);
  font-size: var(--font-size-xs);
  white-space: nowrap;
  font-variant-numeric: tabular-nums;
}
</style>