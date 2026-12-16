<script setup lang="ts">
/**
 * 器件目录（左侧）：搜索、类别筛选、分组，以及未挂器件 / 失效引用的接插件。
 *
 * 纯展示 + 发事件；筛选与分组规则在 `ui/deviceList.ts`，能单独测。
 */
import { computed, ref } from 'vue'
import { Search } from '@element-plus/icons-vue'

import type { DeviceConnRow, MateRow } from '../../api/harness'
import {
  DEVICE_CATEGORIES,
  filterDevices,
  groupDevices,
  splitOrphans,
  type DeviceGroupBy
} from '../../ui/deviceList'

const props = defineProps<{
  rows: DeviceConnRow[]
  orphans: MateRow[]
  activeId: string
}>()

const emit = defineEmits<{
  pick: [row: DeviceConnRow]
  'open-connector': [item: MateRow]
}>()

const query = ref('')
const category = ref('')
const groupBy = ref<DeviceGroupBy>('category')

const categoryOptions = computed(() => {
  const set = new Set<string>(DEVICE_CATEGORIES)
  for (const row of props.rows) {
    if (row.category.trim()) set.add(row.category.trim())
  }
  return [...set]
})

const filtered = computed(() =>
  filterDevices(props.rows, query.value, category.value.trim())
)
const groups = computed(() => groupDevices(filtered.value, groupBy.value))
const split = computed(() => splitOrphans(props.orphans, props.rows))

function labelOf(item: MateRow): string {
  return item.code || item.id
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
      <div class="frow">
        <el-select v-model="category" size="small" clearable placeholder="全部类别">
          <el-option v-for="item in categoryOptions" :key="item" :label="item" :value="item" />
        </el-select>
        <el-select v-model="groupBy" size="small" aria-label="分组方式">
          <el-option label="按类别" value="category" />
          <el-option label="按系统" value="systemTag" />
          <el-option label="平铺" value="" />
        </el-select>
      </div>
    </div>

    <div class="scroll">
      <template v-if="groups.length">
        <section v-for="group in groups" :key="group.key || 'all'" class="group">
          <header v-if="group.label" class="ghead">
            <span>{{ group.label }}</span>
            <span class="cnt">{{ group.rows.length }}</span>
          </header>
          <article
            v-for="row in group.rows"
            :key="row.id"
            class="item"
            :class="{ active: row.id === activeId }"
            :title="row.remark"
            @click="emit('pick', row)"
          >
            <div class="top">
              <span class="tag mono">{{ row.tag || row.id }}</span>
              <span class="pill">{{ row.connectors.length }} 插头</span>
            </div>
            <div class="name" :class="{ empty: !row.name.trim() }">
              {{ row.name.trim() || '未命名器件' }}
            </div>
            <div class="meta">
              <span v-if="row.category">{{ row.category }}</span>
              <span v-if="row.systemTag">{{ row.systemTag }}</span>
              <span v-if="row.location" class="loc">{{ row.location }}</span>
            </div>
          </article>
        </section>
      </template>

      <el-empty
        v-else-if="!rows.length"
        description="还没有器件：点右上角「新增」"
        :image-size="66"
      />
      <el-empty v-else description="没有符合条件的器件" :image-size="66" />

      <section v-if="split.broken.length" class="orphan broken">
        <header class="ghead">
          <span>失效引用</span>
          <span class="cnt">{{ split.broken.length }}</span>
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
          <span class="cnt">{{ split.unassigned.length }}</span>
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
  </div>
</template>

<style scoped>
.dlist {
  flex: 1;
  min-height: 0;
  display: flex;
  flex-direction: column;
}

.filters {
  flex: none;
  display: flex;
  flex-direction: column;
  gap: 6px;
  padding: 8px;
  border-bottom: 1px solid var(--border);
}

.frow {
  display: flex;
  gap: 6px;
}

.frow > * {
  flex: 1;
  min-width: 0;
}

.scroll {
  flex: 1;
  min-height: 0;
  overflow: auto;
  padding: 4px 6px 10px;
}

.group {
  margin-top: 6px;
}

.ghead {
  display: flex;
  align-items: center;
  gap: 6px;
  padding: 5px 6px 3px;
  font-size: 11px;
  font-weight: 600;
  color: var(--muted);
}

.ghead .cnt {
  font-weight: 400;
  color: var(--hint-text);
}

.item {
  padding: 7px 8px;
  margin: 2px 0;
  border-radius: var(--radius-sm);
  border: 1px solid transparent;
  cursor: pointer;
}

.item:hover {
  background: var(--row-hover);
}

.item.active {
  background: var(--row-active, var(--row-hover));
  border-color: var(--accent, var(--border));
}

.top {
  display: flex;
  align-items: center;
  gap: 6px;
}

.tag {
  font-size: 12px;
  font-weight: 600;
  color: var(--text);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}

.pill {
  margin-left: auto;
  flex: none;
  padding: 0 6px;
  border-radius: 999px;
  background: var(--chip-bg, var(--row-hover));
  color: var(--muted);
  font-size: 10px;
  line-height: 17px;
  white-space: nowrap;
}

.name {
  margin-top: 2px;
  font-size: 12px;
  color: var(--text);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}

.name.empty {
  color: var(--hint-text);
}

.meta {
  display: flex;
  align-items: center;
  gap: 6px;
  margin-top: 3px;
  min-height: 15px;
  font-size: 10.5px;
  color: var(--muted);
  white-space: nowrap;
  overflow: hidden;
}

.meta .loc {
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
}

.orphan {
  margin-top: 12px;
  padding-top: 4px;
  border-top: 1px solid var(--border);
}

.orphan.broken .ghead {
  color: var(--danger, #c45656);
}

.onote {
  margin: 0 6px 5px;
  font-size: 10.5px;
  line-height: 1.45;
  color: var(--hint-text);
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
  color: var(--text);
  font-size: 11px;
  text-align: left;
  cursor: pointer;
}

.ochip:hover {
  background: var(--row-hover);
}

.ochip > * {
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.ochip .ohar {
  flex: none;
  color: var(--muted);
}

.ochip .oname {
  color: var(--hint-text);
}
</style>