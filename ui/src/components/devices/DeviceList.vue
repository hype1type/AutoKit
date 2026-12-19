<script setup lang="ts">
/**
 * 器件目录（左侧）：方案 A+ 的卡片式侧栏。
 *
 * 搜索 + 状态筛选（全部 / 需补全 / 未关联 / 已就绪）+ 分组方式，卡片上直接给出
 * 类别 / 系统 / 接插件、就绪状态与接插件数；底部固定「新增器件」。
 * 未挂器件 / 失效引用的接插件仍保留在目录末尾，点一下跳到接插件。
 *
 * 纯展示 + 发事件；筛选、分组、状态判定在 `ui/deviceList.ts`，能单独测。
 */
import { computed, ref } from 'vue'
import { Search } from '@element-plus/icons-vue'

import type { DeviceConnRow, MateRow } from '../../api/harness'
import {
  deviceStatusCounts,
  deviceStatusOf,
  filterDevices,
  groupDevices,
  splitOrphans,
  type DeviceGroupBy,
  type DeviceStatusFilter
} from '../../ui/deviceList'

const props = defineProps<{
  rows: DeviceConnRow[]
  orphans: MateRow[]
  activeId: string
}>()

const emit = defineEmits<{
  pick: [row: DeviceConnRow]
  new: []
  'open-connector': [item: MateRow]
}>()

const query = ref('')
const status = ref<DeviceStatusFilter>('')
const groupBy = ref<DeviceGroupBy>('category')

const STATUS_CHIPS: { key: DeviceStatusFilter; label: string; dot: string }[] = [
  { key: '', label: '全部', dot: '' },
  { key: 'warn', label: '需补全', dot: 'warn' },
  { key: 'issue', label: '未关联', dot: 'issue' },
  { key: 'ok', label: '已就绪', dot: 'ok' }
]

const counts = computed(() => deviceStatusCounts(props.rows))
const filtered = computed(() =>
  filterDevices(props.rows, query.value, '', '', status.value)
)
const groups = computed(() => groupDevices(filtered.value, groupBy.value))
const split = computed(() => splitOrphans(props.orphans, props.rows))

function labelOf(item: MateRow): string {
  return item.code || item.id
}

function connectorCode(row: DeviceConnRow): string {
  return row.connectors[0]?.code || '未关联'
}
</script>

<template>
  <div class="dlist">
    <div class="filters">
      <el-input
        v-model="query"
        size="small"
        clearable
        :prefix-icon="Search"
        placeholder="搜位号 / 名称 / 接插件"
      />
      <div class="chips" role="group" aria-label="按状态筛选器件">
        <button
          v-for="chip in STATUS_CHIPS"
          :key="chip.key || 'all'"
          type="button"
          class="chip"
          :class="{ on: status === chip.key }"
          @click="status = chip.key"
        >
          <i v-if="chip.dot" class="dot" :class="chip.dot" />
          {{ chip.label }}
          <em>{{ counts[chip.key || 'all'] }}</em>
        </button>
      </div>
      <div class="select-row">
        <el-select v-model="groupBy" size="small" aria-label="分组方式">
          <el-option label="按类别分组" value="category" />
          <el-option label="按系统分组" value="systemTag" />
          <el-option label="平铺列表" value="" />
        </el-select>
      </div>
    </div>

    <div class="scroll">
      <template v-if="filtered.length">
        <section v-for="group in groups" :key="group.key || 'all'" class="group">
          <header v-if="group.label" class="ghead">
            <span>{{ group.label }}</span>
            <em>{{ group.rows.length }}</em>
          </header>
          <article
            v-for="row in group.rows"
            :key="row.id"
            class="card"
            :class="{ selected: row.id === activeId }"
            :title="row.remark"
            @click="emit('pick', row)"
          >
            <div class="card-top">
              <span class="card-tag mono">{{ row.tag || row.id }}</span>
              <span class="card-name" :class="{ empty: !row.name.trim() }">
                {{ row.name.trim() || '未命名器件' }}
              </span>
            </div>
            <div class="card-line2">
              <template v-if="row.category"><span>{{ row.category }}</span><span class="sep">/</span></template>
              <template v-if="row.systemTag"><span>{{ row.systemTag }}</span><span class="sep">·</span></template>
              <span class="conn-code mono">{{ connectorCode(row) }}</span>
            </div>
            <div class="card-line3">
              <span class="st" :class="deviceStatusOf(row).status">
                <i class="dot" />
                {{ deviceStatusOf(row).text }}
              </span>
              <span class="conns">{{ row.connectors.length }} 个接插件</span>
            </div>
          </article>
        </section>
      </template>

      <div v-else-if="!rows.length" class="empty">
        还没有器件：点下方「新增器件」或右上角「新增」
      </div>
      <div v-else class="empty">没有符合条件的器件<br />换个关键词，或把状态切回「全部」</div>

      <section v-if="split.broken.length" class="orphan broken">
        <header class="ghead">
          <span>失效引用</span>
          <em>{{ split.broken.length }}</em>
        </header>
        <button
          v-for="item in split.broken"
          :key="item.key"
          type="button"
          class="ochip"
          :title="`${labelOf(item)} ${item.harnessCode} ${item.name || ''} —— 挂的器件已删除`"
          @click="emit('open-connector', item)"
        >
          <b class="mono">{{ labelOf(item) }}</b>
          <span class="ohar">{{ item.harnessCode }}</span>
          <span v-if="item.name" class="oname">{{ item.name }}</span>
        </button>
      </section>

      <section v-if="split.unassigned.length" class="orphan">
        <header class="ghead">
          <span>没挂器件</span>
          <em>{{ split.unassigned.length }}</em>
        </header>
        <p class="onote">空 = 对接件或悬空端，是正常状态。</p>
        <button
          v-for="item in split.unassigned"
          :key="item.key"
          type="button"
          class="ochip"
          :title="`${labelOf(item)} ${item.harnessCode} ${item.name || ''} —— 点击跳到接插件`"
          @click="emit('open-connector', item)"
        >
          <b class="mono">{{ labelOf(item) }}</b>
          <span class="ohar">{{ item.harnessCode }}</span>
          <span v-if="item.name" class="oname">{{ item.name }}</span>
        </button>
      </section>
    </div>

    <footer class="rail-foot">
      <el-button size="small" type="primary" @click="emit('new')">＋ 新增器件</el-button>
    </footer>
  </div>
</template>

<style scoped>
.dlist {
  flex: 1;
  min-height: 0;
  display: flex;
  flex-direction: column;
  background: var(--color-surface-subtle);
}

.filters {
  flex: none;
  display: flex;
  flex-direction: column;
  gap: 7px;
  padding: 0 10px 9px;
  border-bottom: 1px solid var(--color-border-subtle);
}

.chips {
  display: flex;
  align-items: center;
  gap: 4px;
  flex-wrap: wrap;
}

.chip {
  display: inline-flex;
  align-items: center;
  gap: 4px;
  height: 24px;
  padding: 0 8px;
  border: 1px solid var(--color-border);
  border-radius: 999px;
  background: var(--color-surface);
  color: var(--color-text-muted);
  font-family: inherit;
  font-size: 10.5px;
  line-height: 1;
  white-space: nowrap;
  cursor: pointer;
  transition: background 0.12s, border-color 0.12s, color 0.12s;
}

.chip:hover {
  border-color: var(--color-border-strong, var(--color-border));
  color: var(--color-text);
}

.chip.on {
  background: var(--color-accent-soft-subtle);
  border-color: var(--color-accent-border);
  color: var(--color-accent-deep);
  font-weight: 650;
}

.chip em {
  font-style: normal;
  font-size: 9.5px;
  opacity: 0.72;
}

.dot {
  display: inline-block;
  flex: none;
  width: 6px;
  height: 6px;
  border-radius: 50%;
  background: currentColor;
}

.dot.warn {
  color: var(--color-warning);
}

.dot.issue {
  color: var(--color-danger);
}

.dot.ok {
  color: var(--color-success);
}

.select-row {
  display: flex;
  gap: 6px;
}

.select-row > * {
  flex: 1;
  min-width: 0;
}

.scroll {
  flex: 1;
  min-height: 0;
  overflow: auto;
  padding: 5px 9px 10px;
}

.group {
  margin-top: 4px;
}

.ghead {
  display: flex;
  align-items: center;
  justify-content: space-between;
  padding: 7px 5px 4px;
  font-size: 10px;
  font-weight: 700;
  letter-spacing: 0.4px;
  color: var(--color-text-muted);
}

.ghead em {
  font-style: normal;
  font-weight: 500;
  color: var(--color-text-faint);
  font-family: var(--font-mono);
}

.card {
  position: relative;
  margin-bottom: 6px;
  padding: 8px 9px 7px;
  border: 1px solid var(--color-border);
  border-radius: 9px;
  background: var(--color-surface);
  cursor: pointer;
  transition: border-color 0.12s, box-shadow 0.12s, background 0.12s;
}

.card:hover {
  border-color: var(--color-border-strong, var(--color-border));
  box-shadow: var(--shadow-sm, 0 1px 3px rgba(0, 0, 0, 0.08));
}

.card.selected,
.card.active {
  border-color: var(--color-accent);
  background: color-mix(in srgb, var(--color-accent-soft-subtle) 38%, var(--color-surface));
  box-shadow: 0 0 0 2px color-mix(in srgb, var(--color-accent-soft-subtle) 70%, transparent);
}

.card-top {
  display: flex;
  align-items: center;
  gap: 6px;
  min-width: 0;
}

.card-tag {
  flex: none;
  font-size: 12px;
  font-weight: 700;
  color: var(--color-accent-deep);
}

.card-name {
  flex: 1;
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  font-size: 12px;
  font-weight: 600;
  color: var(--color-text);
}

.card-name.empty {
  color: var(--color-text-faint);
}

.card-line2 {
  display: flex;
  align-items: center;
  gap: 5px;
  margin-top: 4px;
  min-width: 0;
  overflow: hidden;
  white-space: nowrap;
  font-size: 10.5px;
  color: var(--color-text-muted);
}

.card-line2 .sep {
  flex: none;
  color: var(--color-text-faint);
}

.card-line2 .conn-code {
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
}

.card-line3 {
  display: flex;
  align-items: center;
  gap: 6px;
  margin-top: 6px;
  padding-top: 5px;
  border-top: 1px dashed var(--color-border-subtle);
  font-size: 10px;
  color: var(--color-text-faint);
}

.card-line3 .st {
  display: inline-flex;
  align-items: center;
  gap: 4px;
  white-space: nowrap;
}

.card-line3 .st.warn {
  color: var(--color-warning);
}

.card-line3 .st.issue {
  color: var(--color-danger);
}

.card-line3 .st.ok {
  color: var(--color-success);
}

.card-line3 .conns {
  margin-left: auto;
  white-space: nowrap;
}

.empty {
  padding: 36px 10px;
  text-align: center;
  font-size: 11.5px;
  line-height: 1.7;
  color: var(--color-text-faint);
}

.orphan {
  margin-top: 12px;
  padding-top: 4px;
  border-top: 1px solid var(--color-border-subtle);
}

.orphan.broken .ghead {
  color: var(--color-danger);
}

.onote {
  margin: 0 6px 5px;
  font-size: 10.5px;
  line-height: 1.45;
  color: var(--color-text-faint);
}

.ochip {
  display: flex;
  align-items: center;
  gap: 5px;
  width: 100%;
  padding: 4px 6px;
  border: none;
  border-radius: var(--radius-sm);
  background: transparent;
  color: var(--color-text);
  font-family: inherit;
  font-size: 11px;
  text-align: left;
  cursor: pointer;
}

.ochip:hover {
  background: var(--color-surface-hover);
}

.ochip > * {
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.ochip .ohar {
  flex: none;
  color: var(--color-text-muted);
}

.ochip .oname {
  color: var(--color-text-faint);
}

.rail-foot {
  flex: none;
  display: flex;
  gap: 6px;
  padding: 9px 12px;
  border-top: 1px solid var(--color-border-subtle);
}

.rail-foot > * {
  flex: 1;
}

.mono {
  font-family: var(--font-mono);
}
</style>