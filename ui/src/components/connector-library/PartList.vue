<script setup lang="ts">
/**
 * 接插件库左栏导览（方案 B）：类别 + 系列快捷筛选 + 库内统计。
 *
 * **只画 + emit**：当前筛哪一档、选哪一条归 `ConnectorLibraryView` —— 切换时可能要先过
 * 「当前这条有未保存的改动」那一次确认，判断只有视图做得来。
 *
 * 类别计数来自后端 `connector_library_counts`（按关键字过滤、不含类别条件），所以 0 也显示：
 * 「盲堵 0」本身是「这库里没有」这个答案。系列快捷筛选是前端对已取回的列表做二次筛。
 */
import { computed } from 'vue'

import type { PartRow } from '../../api/connectorLibrary'
import { kindChipClass, PART_KINDS } from '../../ui/connectorLibraryForm'

const props = defineProps<{
  /** 已经按关键字 + 类别筛过、但还没按系列筛的行：用于判断哪些系列当前有件。 */
  rows: PartRow[]
  /** 当前类别筛子；`''` = 全部。 */
  kindFilter: string
  /** 当前分组筛子；`''` = 全部分组。 */
  groupFilter: string
  /** 当前系列筛子；`''` = 全部。 */
  seriesFilter: string
  /** 各类别条数（按关键字过滤后，不含类别条件）。 */
  counts: Record<string, number>
  /** 关键字命中的总条数。 */
  total: number
  /** 当前筛选后的可见条数（含分组 / 系列筛）。 */
  visibleCount: number
  /** 库里出现过的分组（后端下拉 / 筛选候选）。 */
  groupOptions: string[]
  /** 库里出现过的系列（后端下拉候选）。 */
  seriesOptions: string[]
}>()

const emit = defineEmits<{
  pickKind: [kind: string]
  pickGroup: [group: string]
  pickSeries: [series: string]
}>()

const availableGroups = computed(
  () => new Set(props.rows.map((row) => row.group).filter((group) => Boolean(group)))
)

const availableSeries = computed(
  () => new Set(props.rows.map((row) => row.series).filter((series) => Boolean(series)))
)
</script>

<template>
  <aside class="part-nav">
    <div class="nav-title">分组</div>
    <div class="chips">
      <button
        type="button"
        class="chip"
        :class="{ on: groupFilter === '' }"
        @click="emit('pickGroup', '')"
      >
        全部
      </button>
      <button
        v-for="group in groupOptions"
        :key="group"
        type="button"
        class="chip"
        :class="{
          on: groupFilter === group,
          empty: !availableGroups.has(group) && groupFilter !== group
        }"
        :title="availableGroups.has(group) ? `只看 ${group} 分组` : `当前筛选下没有 ${group} 分组的件`"
        @click="emit('pickGroup', groupFilter === group ? '' : group)"
      >
        {{ group }}
      </button>
    </div>

    <div class="divider" />
    <div class="nav-title">类别</div>
    <button
      type="button"
      class="cat"
      :class="{ on: kindFilter === '' }"
      @click="emit('pickKind', '')"
    >
      <span class="dot accent" />
      <span>全部</span>
      <em>{{ total }}</em>
    </button>
    <button
      v-for="kind in PART_KINDS"
      :key="kind"
      type="button"
      class="cat"
      :class="{ on: kindFilter === kind }"
      @click="emit('pickKind', kind)"
    >
      <span class="dot" :class="kindChipClass(kind)" />
      <span>{{ kind }}</span>
      <em>{{ counts[kind] ?? 0 }}</em>
    </button>

    <div class="divider" />
    <div class="nav-title">系列</div>
    <div class="chips">
      <button
        type="button"
        class="chip"
        :class="{ on: seriesFilter === '' }"
        @click="emit('pickSeries', '')"
      >
        全部
      </button>
      <button
        v-for="series in seriesOptions"
        :key="series"
        type="button"
        class="chip"
        :class="{
          on: seriesFilter === series,
          empty: !availableSeries.has(series) && seriesFilter !== series
        }"
        :title="availableSeries.has(series) ? `只看系列 ${series}` : `当前筛选下没有 ${series} 系列`"
        @click="emit('pickSeries', seriesFilter === series ? '' : series)"
      >
        {{ series }}
      </button>
    </div>

    <div class="divider" />
    <div class="nav-title">统计</div>
    <div class="stats">
      库内共 <b>{{ total }}</b> 个件<br />
      当前筛选 <b>{{ visibleCount }}</b> 个件
    </div>
  </aside>
</template>

<style scoped>
.part-nav {
  flex: 1;
  min-height: 0;
  overflow: auto;
  display: flex;
  flex-direction: column;
  gap: 3px;
  padding: 9px 9px 12px;
  background: var(--panel-2);
}

.nav-title {
  font-size: var(--font-size-2xs);
  font-weight: var(--font-weight-bold);
  color: var(--hint-text, var(--muted));
  letter-spacing: 0.5px;
  padding: 3px 6px 5px;
}

.cat {
  display: flex;
  align-items: center;
  gap: 8px;
  height: 34px;
  padding: 0 8px;
  border-radius: var(--radius-md);
  border: 1px solid transparent;
  background: transparent;
  color: var(--text2, var(--text));
  font: inherit;
  font-size: var(--font-size-sm);
  text-align: left;
  cursor: pointer;
  transition: background var(--transition-fast), border-color var(--transition-fast), color var(--transition-fast);
}

.cat:hover {
  background: var(--color-surface-hover, var(--row-hover));
}

.cat.on {
  background: var(--panel);
  border-color: var(--border);
  color: var(--accent-deep, var(--accent));
  font-weight: 650;
  box-shadow: var(--shadow-sm);
}

.cat em {
  margin-left: auto;
  font-style: normal;
  font-family: var(--font-mono);
  font-size: var(--font-size-xs);
  color: var(--hint-text, var(--faint));
}

.cat.on em {
  color: var(--accent);
}

.dot {
  width: 8px;
  height: 8px;
  border-radius: var(--radius-micro);
  flex: none;
  background: var(--muted);
}

.dot.accent {
  background: var(--accent);
}

.dot.k-shield {
  background: var(--kind-shield-fg);
}

.dot.k-term {
  background: var(--kind-term-fg);
}

.dot.k-seal {
  background: var(--kind-seal-fg);
}

.dot.k-plug {
  background: var(--kind-plug-fg);
}

.divider {
  height: 1px;
  background: var(--border);
  margin: 7px 4px;
  opacity: 0.7;
}

.chips {
  display: flex;
  flex-wrap: wrap;
  gap: 4px;
  padding: 0 4px;
}

.chip {
  height: 23px;
  padding: 0 8px;
  border-radius: var(--radius-pill);
  border: 1px solid var(--border);
  background: var(--panel);
  color: var(--muted);
  font: inherit;
  font-size: var(--font-size-xs);
  cursor: pointer;
  transition: border-color var(--transition-fast), background var(--transition-fast), color var(--transition-fast), opacity var(--transition-fast);
}

.chip:hover {
  border-color: var(--border-strong, var(--line-strong));
  color: var(--text);
}

.chip.on {
  background: var(--accent-soft);
  border-color: var(--accent-border, var(--border));
  color: var(--accent-deep, var(--accent));
  font-weight: 650;
}

.chip.empty:not(.on) {
  opacity: 0.45;
}

.stats {
  padding: 2px 6px;
  font-size: var(--font-size-xs);
  line-height: 1.8;
  color: var(--muted);
}

.stats b {
  font-family: var(--font-mono);
  color: var(--text);
}
</style>