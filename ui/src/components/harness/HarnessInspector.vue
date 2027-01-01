<script setup lang="ts">
/**
 * 线束检查器（三栏工作台右栏，方案 B）。
 *
 * 只是把**已经算好的数**换个位置常驻显示，不新增业务判定：
 * - 完成度：`ui/harnessScore.harnessScore`（四项均值，与「完成度」页同一口径）；
 * - 待处理：`ui/harnessScore.harnessTodos`（与完成度页同一份清单）+ 物料缺口；
 * - 分区状态：直接用父传进来的 `tabs`（标签条那份，不在这里重算）；
 * - 版本历史：父读好的 `harnessHistory` 摘要，点任意一条打开完整的历史对比弹窗
 *   （对比 / 恢复的能力都在那个弹窗里，这里只做入口与最近几条）。
 *
 * 纯展示：只发 `goto`（切分区）、`history`（开历史弹窗）、`collapse`（收起，把宽度还给表格）。
 */
import { computed } from 'vue'
import { Close } from '@element-plus/icons-vue'

import type {
  BomRow,
  HarnessDoc,
  HarnessVersionInfo,
  WireStatsRow
} from '../../api/harness'
import { harnessScore, harnessTodos } from '../../ui/harnessScore'

const props = defineProps<{
  doc: HarnessDoc
  stats: { connectors: number; pins: number; wires: number; length: string }
  /** 标签条那份（id / 文案 / 计数 / 角标色）。 */
  tabs: { id: string; label: string; count: number | null; tone: string; hint?: string }[]
  activeTab: string
  /** 还没存过导线时是 null。 */
  wires: WireStatsRow | null
  tree: { nodes: number; segments: number; problems: number }
  mates: { total: number; open: number }
  bom: BomRow | null
  history: HarnessVersionInfo[]
  historyLoading?: boolean
  /** 收起成右边缘的一条窄轨（`v-model:folded`）。 */
  folded?: boolean
  /** 平板端按需浮层（方案 A）：忽略 folded，右上角是关闭按钮，由父组件绝对定位。 */
  sheet?: boolean
}>()

const emit = defineEmits<{
  goto: [tab: string]
  history: []
  'update:folded': [boolean]
  /** 浮层关闭（平板端）。 */
  close: []
}>()

const extra = computed(() => ({
  pins: props.stats.pins,
  matesOpen: props.mates.open,
  matesTotal: props.mates.total,
  treeNodes: props.tree.nodes,
  treeConnectors: props.doc.connectors.length
}))

const score = computed(() => harnessScore(props.doc.progress, props.wires, extra.value))

const todoItems = computed(() => {
  const base = harnessTodos(props.doc.progress, props.wires, extra.value).map((item) => ({
    text: item.text,
    why: item.why,
    tab: item.tab,
    where: item.where,
    tone: item.tone as 'bad' | 'warn'
  }))
  // 物料缺口不带分区名：它们本来就属于「物料」页，点一下跳过去重算
  for (const gap of props.bom?.gaps ?? []) {
    base.push({ text: gap, why: '', tab: 'bom', where: '物料', tone: 'warn' })
  }
  return base
})

const recentHistory = computed(() => props.history.slice(0, 3))

function pctText(part: { done: number; total: number; ratio: number | null }): string {
  if (part.ratio === null) return '—'
  return `${part.done}/${part.total}`
}

function ringDash(pct: number): { dash: number; offset: number } {
  const r = 30.5
  const c = 2 * Math.PI * r
  return { dash: c, offset: c * (1 - Math.max(0, Math.min(100, pct)) / 100) }
}

function toneOf(tone: string): string {
  if (tone === 'bad') return 'bad'
  if (tone === 'warn') return 'warn'
  return 'ok'
}

function historyText(item: HarnessVersionInfo): string {
  return `${item.connectors} 接插件 · ${item.wires} 导线`
}
</script>

<template>
  <!-- 收起后是贴着右边缘的一条窄轨：点一下展开（表头 / 标签条不被它占到） -->
  <template v-if="folded && !sheet">
    <button
      type="button"
      class="rail"
      title="展开线束检查器"
      @click="emit('update:folded', false)"
    >
      « 检查器
    </button>
  </template>
  <aside v-else class="insp" :class="{ sheet }" aria-label="线束检查器">
    <div class="insp-head">
      <span class="t">线束检查器</span>
      <span class="code mono">{{ doc.code || '新线束' }}</span>
      <button
        v-if="sheet"
        type="button"
        class="fold"
        title="关闭检查器"
        @click="emit('close')"
      >
        <el-icon><Close /></el-icon>
      </button>
      <button
        v-else
        type="button"
        class="fold"
        title="收起检查器（表格变宽）"
        @click="emit('update:folded', true)"
      >
        »
      </button>
    </div>

    <div class="insp-scroll">
      <!-- 完成度 -->
      <section class="sec">
        <h5>完成度</h5>
        <div class="donut-wrap">
          <svg class="donut" width="76" height="76" viewBox="0 0 76 76" role="img" :aria-label="`完成度 ${score.pct}%`">
            <circle cx="38" cy="38" r="30.5" fill="none" stroke="var(--color-surface-muted)" stroke-width="7" />
            <circle
              cx="38"
              cy="38"
              r="30.5"
              fill="none"
              :stroke="score.pct >= 100 ? 'var(--color-success)' : 'var(--color-accent)'"
              stroke-width="7"
              stroke-linecap="round"
              :stroke-dasharray="ringDash(score.pct).dash"
              :stroke-dashoffset="ringDash(score.pct).offset"
              transform="rotate(-90 38 38)"
            />
          </svg>
          <div class="pct mono">{{ score.pct }}<small>%</small></div>
          <div class="brief">
            <div>
              <b>{{ stats.connectors }}</b> 接插件 · <b>{{ stats.pins }}</b> 孔
            </div>
            <div>
              <b>{{ stats.wires }}</b> 根导线<template v-if="stats.length"> · <b>{{ stats.length }}</b> mm</template>
            </div>
            <div class="note">孔 / 导线 / 走向 / 配对四项均值</div>
          </div>
        </div>
        <div class="parts">
          <span v-for="part in score.parts" :key="part.label" :title="part.label">
            {{ part.label }} <b class="mono">{{ pctText(part) }}</b>
          </span>
        </div>
      </section>

      <!-- 待处理 -->
      <section class="sec">
        <h5>待处理 · {{ todoItems.length }}</h5>
        <div v-if="todoItems.length" class="todos">
          <button
            v-for="(item, index) in todoItems"
            :key="index"
            type="button"
            class="todo"
            :class="item.tone"
            :title="item.why"
            @click="emit('goto', item.tab)"
          >
            <span class="ic">{{ item.tone === 'bad' ? '!' : '△' }}</span>
            <span class="tx">{{ item.text }}</span>
            <span class="go">去{{ item.where }} →</span>
          </button>
        </div>
        <div v-else class="calm ok">✓ 没有待处理的问题</div>
      </section>

      <!-- 分区状态 -->
      <section class="sec">
        <h5>分区状态</h5>
        <div class="secs">
          <button
            v-for="item in tabs"
            :key="item.id"
            type="button"
            class="srow"
            :class="{ on: item.id === activeTab }"
            :title="item.hint ?? item.label"
            @click="emit('goto', item.id)"
          >
            <i class="dot" :class="toneOf(item.tone)" />
            <span class="nm">{{ item.label }}</span>
            <span class="n mono">{{ item.count ?? '—' }}</span>
          </button>
        </div>
      </section>

      <!-- 版本历史 -->
      <section class="sec last">
        <h5>版本历史</h5>
        <div v-if="historyLoading && !recentHistory.length" class="calm">正在读历史…</div>
        <div v-else-if="recentHistory.length" class="todos">
          <button
            v-for="item in recentHistory"
            :key="item.stamp"
            type="button"
            class="todo plain"
            :title="`${item.at || item.stamp} · ${historyText(item)}`"
            @click="emit('history')"
          >
            <span class="ic clock">◷</span>
            <span class="tx">{{ item.at || item.stamp }} · {{ historyText(item) }}</span>
          </button>
        </div>
        <div v-else class="calm">还没有历史快照：保存过一次后这里会出现可翻回的版本。</div>
        <button type="button" class="all-history" @click="emit('history')">
          查看历史、对比与恢复 →
        </button>
      </section>
    </div>
  </aside>
</template>

<style scoped>
.insp {
  flex: none;
  width: 276px;
  display: flex;
  flex-direction: column;
  min-height: 0;
  background: var(--color-surface);
  border: 1px solid var(--color-border-subtle);
  border-radius: var(--radius-panel);
  box-shadow: var(--shadow-sm);
  overflow: hidden;
}

/* 收起后的窄轨：独立的圆角卡片，竖排文字，整条可点 */
.rail {
  flex: none;
  width: 34px;
  display: flex;
  align-items: center;
  justify-content: center;
  padding: 0;
  border: 1px solid var(--color-border-subtle);
  border-radius: var(--radius-panel);
  background: var(--color-surface);
  box-shadow: var(--shadow-sm);
  color: var(--color-text-muted);
  font: inherit;
  font-size: var(--font-size-sm);
  letter-spacing: 1px;
  writing-mode: vertical-rl;
  cursor: pointer;
}

.rail:hover {
  background: var(--color-surface-hover);
  color: var(--color-text);
}

.insp-head {
  flex: none;
  display: flex;
  align-items: center;
  gap: 6px;
  height: 44px;
  padding: 0 8px 0 14px;
  border-bottom: 1px solid var(--color-border-subtle);
}

.insp-head .t {
  font-size: var(--font-size-md);
  font-weight: var(--font-weight-bold);
}

.insp-head .code {
  font-size: var(--font-size-xs);
  color: var(--color-text-muted);
}

.fold {
  margin-left: auto;
  width: 28px;
  height: 28px;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  border: 0;
  border-radius: var(--radius-control);
  background: transparent;
  color: var(--color-text-muted);
  font-size: var(--font-size-lg);
  line-height: 1;
  cursor: pointer;
}

.fold:hover {
  background: var(--color-surface-hover);
  color: var(--color-text);
}

.insp-scroll {
  flex: 1;
  min-height: 0;
  overflow: auto;
}

.sec {
  padding: 12px 14px;
  border-bottom: 1px solid var(--color-border-subtle);
}

.sec.last {
  border-bottom: 0;
}

.sec h5 {
  margin: 0 0 9px;
  font-size: var(--font-size-xs);
  font-weight: var(--font-weight-semibold);
  letter-spacing: 0.4px;
  color: var(--color-text-muted);
}

/* 完成度 */
.donut-wrap {
  position: relative;
  display: flex;
  align-items: center;
  gap: 12px;
}

.donut {
  flex: none;
}

.pct {
  position: absolute;
  left: 0;
  top: 0;
  width: 76px;
  height: 76px;
  display: flex;
  align-items: center;
  justify-content: center;
  font-size: 17px;
  font-weight: var(--font-weight-bold);
  color: var(--color-text);
}

.pct small {
  margin-left: 1px;
  font-size: 9px;
  font-weight: var(--font-weight-medium);
  color: var(--color-text-faint);
}

.brief {
  min-width: 0;
  font-size: var(--font-size-sm);
  line-height: 1.65;
  color: var(--color-text-muted);
}

.brief b {
  color: var(--color-text);
  font-variant-numeric: tabular-nums;
}

.brief .note {
  font-size: var(--font-size-xs);
  color: var(--color-text-faint);
}

.parts {
  display: flex;
  flex-wrap: wrap;
  gap: 4px 12px;
  margin-top: 9px;
  padding-top: 8px;
  border-top: 1px dashed var(--color-border-subtle);
  font-size: var(--font-size-xs);
  color: var(--color-text-muted);
}

.parts b {
  margin-left: 3px;
  font-weight: var(--font-weight-semibold);
  color: var(--color-text-secondary);
}

/* 待处理 / 历史条目 */
.todos {
  display: flex;
  flex-direction: column;
  gap: 5px;
}

.todo {
  display: flex;
  align-items: flex-start;
  gap: 7px;
  width: 100%;
  padding: 6px 8px;
  border: 1px solid transparent;
  border-radius: var(--radius-control);
  background: var(--color-surface-subtle);
  border-color: var(--color-border-subtle);
  font: inherit;
  font-size: var(--font-size-sm);
  line-height: 1.45;
  text-align: left;
  color: var(--color-text-secondary);
  cursor: pointer;
}

.todo:hover {
  border-color: var(--color-border-strong);
}

.todo.bad {
  background: var(--color-danger-soft);
  border-color: transparent;
  color: var(--color-card-title-duplicate, var(--color-danger));
}

.todo.warn {
  background: var(--color-warning-soft);
  border-color: transparent;
  color: var(--color-card-title-warn);
}

.todo.plain {
  background: var(--color-surface-subtle);
  color: var(--color-text-secondary);
}

.todo .ic {
  flex: none;
  width: 12px;
  text-align: center;
  font-weight: var(--font-weight-bold);
}

.todo .ic.clock {
  color: var(--color-text-muted);
  font-weight: var(--font-weight-normal);
}

.todo .tx {
  flex: 1;
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.todo .go {
  flex: none;
  font-size: var(--font-size-xs);
  opacity: 0.8;
  white-space: nowrap;
}

.calm {
  padding: 2px 2px 0;
  font-size: var(--font-size-sm);
  line-height: 1.55;
  color: var(--color-text-faint);
}

.calm.ok {
  padding: 6px 8px;
  border-radius: var(--radius-control);
  background: var(--color-success-soft);
  color: var(--color-success);
}

/* 分区状态 */
.secs {
  display: flex;
  flex-direction: column;
  gap: 1px;
}

.srow {
  display: flex;
  align-items: center;
  gap: 8px;
  height: 27px;
  padding: 0 6px;
  margin: 0 -4px;
  border: 0;
  border-radius: var(--radius-control);
  background: transparent;
  font: inherit;
  font-size: var(--font-size-sm);
  color: var(--color-text-secondary);
  cursor: pointer;
}

.srow:hover {
  background: var(--color-surface-hover);
}

.srow.on {
  background: var(--color-accent-soft-subtle);
  color: var(--color-text);
  font-weight: var(--font-weight-semibold);
}

.srow .nm {
  flex: 1;
  min-width: 0;
  text-align: left;
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}

.srow .n {
  font-size: var(--font-size-xs);
  color: var(--color-text-muted);
}

.dot {
  flex: none;
  width: 7px;
  height: 7px;
  border-radius: 50%;
  background: var(--color-success);
}

.dot.warn {
  background: var(--color-warning);
}

.dot.bad {
  background: var(--color-danger);
}

.all-history {
  width: 100%;
  margin-top: 8px;
  height: 27px;
  border: 1px solid var(--color-border);
  border-radius: var(--radius-control);
  background: var(--color-surface);
  font: inherit;
  font-size: var(--font-size-sm);
  color: var(--color-text-secondary);
  cursor: pointer;
}

.all-history:hover {
  background: var(--color-surface-hover);
  border-color: var(--color-border-strong);
}

/* 平板端：从页头完成度胶囊打开的右侧浮层（方案 A），不再常驻挤占表格宽度 */
.insp.sheet {
  position: absolute;
  top: 10px;
  right: 10px;
  bottom: 10px;
  z-index: 36;
  width: min(86%, 366px);
  border-radius: var(--radius-panel);
  border: 1px solid var(--color-border-subtle);
  box-shadow: var(--shadow-lg);
}

.insp.sheet .insp-head {
  height: 48px;
  padding: 0 8px 0 16px;
}

.insp.sheet .fold {
  width: 36px;
  height: 36px;
  font-size: var(--font-size-lg);
  background: var(--color-surface-subtle);
}

/* Android 平板：检查器打开时浮在右侧，不再把孔位表挤窄；收起态给 44px 把手。 */
html.is-android .rail {
  width: 44px;
  font-size: var(--font-size-md);
  letter-spacing: 2px;
  background: var(--color-surface-subtle);
}

html.is-android .insp {
  position: fixed;
  top: var(--titlebar-h);
  bottom: var(--statusbar-h);
  right: 0;
  z-index: 1250;
  width: min(84vw, 340px);
  border-left: 1px solid var(--color-border);
  box-shadow: var(--shadow-overlay);
}

/* 方案 A 的检查器浮层挂在详情卡片内部：覆盖上面的旧 fixed 位置，跟随卡片留边 */
html.is-android .insp.sheet {
  position: absolute;
  top: 10px;
  right: 10px;
  bottom: 10px;
  z-index: 36;
  width: min(86%, 366px);
  border: 1px solid var(--color-border-subtle);
  border-radius: var(--radius-panel);
  box-shadow: var(--shadow-lg);
}

html.is-android .insp-head {
  height: 48px;
}

html.is-android .fold {
  width: 40px;
  height: 40px;
  font-size: var(--font-size-lg);
  background: var(--color-surface-subtle);
}

html.is-android .all-history {
  height: 40px;
}
</style>