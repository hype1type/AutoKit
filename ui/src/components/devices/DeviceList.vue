<script setup lang="ts">
import AppSelect from '../common/AppSelect.vue'
/**
 * 器件目录（左侧）：方案 A+ 的卡片式侧栏。
 *
 * 搜索 + 状态筛选（全部 / 需补全 / 未连接 / 已就绪）+ 分组方式，卡片上直接给出
 * 类别 / 系统 / 接插件、就绪状态与接插件数；底部固定「新增器件」。
 * 未挂器件 / 失效引用的接插件仍保留在目录末尾，点一下跳到接插件。
 *
 * 纯展示 + 发事件；筛选、分组、状态判定在 `ui/deviceList.ts`，能单独测。
 */
import { computed, ref } from 'vue'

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
  { key: 'issue', label: '未连接', dot: 'issue' },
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
  if (row.connectors[0]?.code) return row.connectors[0].code
  if ((row.links ?? []).length) return `${row.links!.length} 条逻辑连接`
  return '未关联（可选）'
}
</script>

<template>
  <div class="dlist">
    <div class="search">
      <svg class="i" viewBox="0 0 24 24" aria-hidden="true">
        <circle cx="11" cy="11" r="6.5" />
        <path d="M16 16l4 4" />
      </svg>
      <input
        v-model="query"
        type="search"
        placeholder="搜位号 / 名称 / 接插件 / 逻辑连接"
        aria-label="搜索器件"
      />
    </div>
    <div class="filters">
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
        <AppSelect v-model="groupBy" aria-label="分组方式">
          <option value="category">按类别分组</option>
          <option value="systemTag">按系统分组</option>
          <option value="">平铺列表</option>
        </AppSelect>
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
            class="sa-card"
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

      <div v-else-if="!rows.length" class="list-empty">
        还没有器件：点下方「新增器件」
      </div>
      <div v-else class="list-empty">没有符合条件的器件<br />换个关键词，或把状态切回「全部」</div>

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
      <button type="button" class="foot-btn primary" @click="emit('new')">＋ 新增器件</button>
    </footer>
  </div>
</template>

<style scoped src="./DeviceList.css"></style>
