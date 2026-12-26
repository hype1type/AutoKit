<script setup lang="ts">
/**
 * 完成度：一条线束现在缺什么。
 *
 * **只统计，不判对错** —— 线束校核页这一版不做（`docs/harness-model.md` §9）。
 * 它回答的是一个很具体的问题：「这条线束能不能交给绘图的人」。
 *
 * 所以这一页不给一堆中性数字，而给**一句判决 + 一条待办**：
 * 缺的逐条列出来，每条都能点着跳到要改的那个分区去。已经就绪的也列出来 ——
 * 人需要知道「哪些已经不用看了」，否则每次都要把整页重读一遍。
 *
 * 数字都是父给的（孔位那份来自后端 `progress`，导线那份来自最近一次保存后的
 * `wire_stats`，走向 / 配对来自那两个分区自己的摘要），这里不算任何业务值。
 */
import { computed, watchEffect } from 'vue'

import type { ProgressRow, WireStatsRow } from '../../api/harness'
import { harnessTodos } from '../../ui/harnessScore'

const props = defineProps<{
  progress: ProgressRow
  /** 还没存过导线时是 null。 */
  wires: WireStatsRow | null
  /** 别的分区摘出来的数：孔总数、配对、走向。没给就按「不知道」处理。 */
  extra?: {
    pins: number
    matesOpen: number
    matesTotal: number
    treeNodes: number
    treeConnectors: number
  }
}>()

const emit = defineEmits<{
  /** 点待办跳到那个分区。 */
  goto: [tab: string]
  /** 还没做完的项数（标签角标用）。 */
  badge: [n: number]
}>()

/** 待办：算在 `harnessScore.harnessTodos` 里，与右侧检查器共用一份口径。 */
const todos = computed(() => harnessTodos(props.progress, props.wires, props.extra))

/**
 * 角标只报「挡事」的那几项：缺孔位表、缺信号名、端点失效、线号重复、缺线径。
 * 配对单向、走向没铺是提示 —— 它们不该在标签上一直红着（人会被红灯训练到无视它）。
 */
const blocking = computed(() => {
  const p = props.progress
  const w = props.wires
  return p.missingPins + p.pinsWithoutSignal + (w?.dangling ?? 0) + (w?.duplicateNo ?? 0) + (w?.noWire ?? 0)
})

watchEffect(() => emit('badge', blocking.value))

/** 已经就绪的（说清「这些不用再看了」）。 */
const ready = computed(() => {
  const p = props.progress
  const w = props.wires
  const x = props.extra
  const out: string[] = []
  if (!p.missingPins) out.push(`${p.connectors} 个接插件都有孔位表`)
  if (!p.pinsWithoutSignal && x?.pins) out.push(`已用孔都填了端子代号（${x.pins} 孔）`)
  if (w && !w.dangling && !w.duplicateNo) out.push(`线号不重、端点都在（${w.total} 根）`)
  if (w && w.noWire === 0 && w.noLength === 0) out.push('导线线径与长度齐全')
  if (p.blankPins) out.push(`${p.blankPins} 个空置孔已计入盲堵`)
  if (p.reservedPins) out.push(`${p.reservedPins} 个预留孔不装盲堵（已排除）`)
  return out
})

/** 四张进度卡：分母 / 进度 / 副标题。分母为 0 时显示「—」，不显示 0%。 */
const cards = computed(() => {
  const p = props.progress
  const w = props.wires
  const x = props.extra
  const pins = x?.pins ?? 0
  const usedPins = Math.max(0, pins - p.blankPins - p.reservedPins)
  const wires = w?.total ?? 0
  const goodWires = Math.max(0, wires - (w?.noWire ?? 0))
  const pairs = x?.matesTotal ?? 0
  const pairedOk = Math.max(0, pairs - (x?.matesOpen ?? 0))
  const treeDone = x && x.treeConnectors > 0 ? Math.min(1, x.treeNodes / x.treeConnectors) : 0
  return [
    {
      label: '孔',
      value: pins ? String(pins) : '—',
      unit: '孔',
      ratio: pins ? usedPins / pins : 0,
      foot: `空置 ${p.blankPins} · 预留 ${p.reservedPins}`,
      tone: p.pinsWithoutSignal ? 'warn' : 'ok',
      note: p.pinsWithoutSignal ? `${p.pinsWithoutSignal} 个缺端子代号` : ''
    },
    {
      label: '导线',
      value: String(wires),
      unit: '根',
      ratio: wires ? goodWires / wires : 0,
      foot: `缺线径 ${w?.noWire ?? 0} · 缺长度 ${w?.noLength ?? 0}`,
      tone: (w?.dangling ?? 0) + (w?.duplicateNo ?? 0) + (w?.noWire ?? 0) ? 'bad' : 'ok',
      note: ''
    },
    {
      label: '走向',
      value: String(x?.treeNodes ?? 0),
      unit: '节点',
      ratio: treeDone,
      foot: x ? `本束 ${x.treeConnectors} 个接插件` : '还没读',
      tone: (x?.treeNodes ?? 0) === 0 ? 'bad' : 'ok',
      note: ''
    },
    {
      label: '配对',
      value: pairs ? `${pairedOk}/${pairs}` : '—',
      unit: '',
      ratio: pairs ? pairedOk / pairs : 0,
      foot: pairs ? `没配或单头的 ${x?.matesOpen ?? 0} 个` : '还没有接插件',
      tone: (x?.matesOpen ?? 0) > 0 ? 'warn' : 'ok',
      note: ''
    }
  ]
})

const ok = computed(() => todos.value.length === 0)

function barColor(tone: string): string {
  if (tone === 'bad') return 'var(--card-error)'
  if (tone === 'warn') return 'var(--card-warn)'
  return 'var(--card-marked)'
}
</script>

<template>
  <div class="done-wrap">
    <!-- 判决：一句话回答「能不能交给绘图的人」 -->
    <div class="verdict" :class="{ ok }">
      <div class="vnum">
        {{ ok ? '✓' : todos.length }}<em>{{ ok ? '可以做图' : '项未完成' }}</em>
      </div>
      <div>
        <div class="big">{{ ok ? '可以交给绘图的人了' : '还不能交给绘图的人' }}</div>
        <div class="sub">
          这里只统计「缺什么」，不判对错。下面每一条都能点着跳到要改的地方；
          挡事的（缺孔位、缺端子代号、端点失效、线号重复、缺线径）必须为 0。
        </div>
      </div>
    </div>

    <div class="prog">
      <div v-for="card in cards" :key="card.label" class="p">
        <div class="ph">
          <b>{{ card.value }}</b> {{ card.label }}<span class="unit">{{ card.unit }}</span>
          <span v-if="card.note" class="r" :class="card.tone">{{ card.note }}</span>
        </div>
        <div class="bar">
          <i :style="{ width: `${Math.round(card.ratio * 100)}%`, background: barColor(card.tone) }" />
        </div>
        <div class="foot">{{ card.foot }}</div>
      </div>
    </div>

    <div class="cols">
      <section class="todo">
        <h4>接下来做这些<span v-if="todos.length" class="n">{{ todos.length }}</span></h4>
        <ol v-if="todos.length">
          <li v-for="item in todos" :key="item.text" @click="emit('goto', item.tab)">
            <span class="dot">!</span>
            <span class="tx">
              {{ item.text }}<span class="go">去{{ item.where }} →</span>
              <span class="why">{{ item.why }}</span>
            </span>
          </li>
        </ol>
        <p v-else class="calm">没有待办了。改完孔位或导线记得保存 —— 这里用的是磁盘上的数。</p>
      </section>

      <section class="todo ready">
        <h4>已经就绪<span class="n ok">{{ ready.length }}</span></h4>
        <ol v-if="ready.length">
          <li v-for="text in ready" :key="text">
            <span class="dot">✓</span>
            <span class="tx">{{ text }}</span>
          </li>
        </ol>
        <p v-else class="calm">还没有能确认的项：先把孔位填起来。</p>
      </section>
    </div>

    <div class="footnote">
      数字来自后端：孔位那份是读的时候现算，导线那份是<b>最近一次保存后</b>的统计 ——
      正在改的数字看「导线」页顶部。<br />
      走向与配对是那两个分区按磁盘数据算的摘要；改过没存，这一页还是旧的。
    </div>
  </div>
</template>

<style scoped>
.done-wrap {
  flex: 1;
  min-height: 0;
  overflow: auto;
  padding: 14px 16px 18px;
}

/* 判决条：整页最上面，一句话 + 一个数字 */
.verdict {
  display: flex;
  align-items: center;
  gap: 14px;
  padding: 12px 14px;
  border: 1px solid var(--card-bg-warn);
  border-radius: var(--radius-control);
  background: var(--card-bg-warn);
}

.verdict.ok {
  border-color: var(--card-bg-marked);
  background: var(--card-bg-marked);
}

.vnum {
  display: flex;
  align-items: baseline;
  gap: 1px;
  padding-right: 14px;
  border-right: 1px solid var(--border);
  font-size: 32px;
  font-weight: var(--font-weight-bold);
  line-height: 1;
  color: var(--card-title-warn);
  font-variant-numeric: tabular-nums;
  white-space: nowrap;
}

.verdict.ok .vnum {
  color: var(--card-marked);
}

.vnum em {
  margin-left: 4px;
  font-size: var(--font-size-xs);
  font-style: normal;
  font-weight: var(--font-weight-normal);
  color: var(--muted);
}

.big {
  font-size: 15px;
  font-weight: var(--font-weight-semibold);
  color: var(--card-title-warn);
}

.verdict.ok .big {
  color: var(--card-marked);
}

.sub {
  margin-top: 3px;
  font-size: var(--font-size-sm);
  line-height: 1.6;
  color: var(--muted);
}

/* 四张进度卡：分母、进度条、缺什么 */
.prog {
  display: grid;
  grid-template-columns: repeat(4, 1fr);
  gap: 10px;
  margin-top: 12px;
}

.prog .p {
  padding: 9px 11px;
  border: 1px solid var(--border);
  border-radius: var(--radius-control);
  background: var(--panel);
}

.ph {
  display: flex;
  align-items: baseline;
  gap: 6px;
  font-size: var(--font-size-sm);
  color: var(--muted);
}

.ph b {
  font-size: 15px;
  font-weight: var(--font-weight-semibold);
  color: var(--text);
  font-variant-numeric: tabular-nums;
}

.unit {
  font-size: var(--font-size-xs);
  color: var(--hint-text);
}

.ph .r {
  margin-left: auto;
  font-size: var(--font-size-xs);
  color: var(--hint-text);
}

.ph .r.warn {
  color: var(--card-title-warn);
}

.ph .r.bad {
  color: var(--danger);
}

.bar {
  height: 5px;
  margin-top: 7px;
  border-radius: var(--radius-micro);
  background: var(--row-hover);
  overflow: hidden;
}

.bar i {
  display: block;
  height: 100%;
}

.foot {
  margin-top: 5px;
  font-size: var(--font-size-xs);
  color: var(--hint-text);
}

.cols {
  display: grid;
  grid-template-columns: 1.25fr 1fr;
  gap: 12px;
  margin-top: 12px;
  align-items: start;
}

.todo {
  border: 1px solid var(--border);
  border-radius: var(--radius-control);
  overflow: hidden;
  background: var(--panel);
}

.todo h4 {
  margin: 0;
  padding: 8px 11px;
  background: var(--toolbar-bg);
  border-bottom: 1px solid var(--border);
  font-size: var(--font-size-sm);
}

.todo h4 .n {
  margin-left: 6px;
  color: var(--danger);
  font-weight: var(--font-weight-semibold);
}

.todo h4 .n.ok {
  color: var(--card-marked);
}

.todo ol {
  margin: 0;
  padding: 4px 0;
  list-style: none;
}

.todo li {
  display: flex;
  gap: 9px;
  padding: 8px 11px;
  border-bottom: 1px solid var(--row-hover);
  cursor: pointer;
}

.todo li:last-child {
  border-bottom: 0;
}

.todo li:hover {
  background: var(--row-hover);
}

.ready li {
  cursor: default;
}

.ready li:hover {
  background: transparent;
}

.dot {
  flex: 0 0 16px;
  width: 16px;
  height: 16px;
  margin-top: 1px;
  border: 1.5px solid var(--card-warn);
  border-radius: 50%;
  color: var(--card-title-warn);
  font-size: var(--font-size-2xs);
  display: flex;
  align-items: center;
  justify-content: center;
}

.ready .dot {
  border-color: var(--card-marked);
  color: var(--card-marked);
}

.tx {
  font-size: var(--font-size-sm);
  line-height: 1.55;
}

.ready .tx {
  color: var(--muted);
}

.go {
  margin-left: 6px;
  color: var(--accent);
  font-size: var(--font-size-xs);
}

.why {
  display: block;
  color: var(--muted);
  font-size: var(--font-size-xs);
}

.calm {
  margin: 0;
  padding: 10px 11px;
  font-size: var(--font-size-sm);
  color: var(--hint-text);
  line-height: 1.6;
}

.footnote {
  margin-top: 12px;
  font-size: var(--font-size-sm);
  line-height: 1.7;
  color: var(--hint-text);
}
</style>
