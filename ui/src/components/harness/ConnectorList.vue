<script setup lang="ts">
/**
 * 一条线束的接插件列表（孔位分区左侧那一栏）。
 *
 * 从 `HarnessView` 拆出来的原因：加接插件、选型号、标图页都是「操作这份清单」，
 * 和孔位表、导线、物料没有耦合。它也不持数据 —— 传进来的是父的草稿，
 * 改动一律 emit 回去（父仍然是草稿的唯一持有者）。
 *
 * 图页（画在哪张图第几页）在这里就地改：它是接插件的一个属性，单独开个页面
 * 去填，人就不会去填了。格式校验在后端保存时做（`/2` 这种没图号的会被拒）。
 */
import { ref } from 'vue'
import { Plus } from '@element-plus/icons-vue'

import type { PartRow } from '../../api/electric'
import type { ConnectorRow } from '../../api/harness'
import { sheetsText } from '../../ui/harnessIndex'

defineProps<{
  connectors: ConnectorRow[]
  /** 当前选中的接插件 id。 */
  active: string
  /** 电器库里的护套（选型号用）。 */
  housings: PartRow[]
}>()

const emit = defineEmits<{
  pick: [id: string]
  add: [model: string]
  remove: [row: ConnectorRow]
  /** 图页改完了：父把这份列表写回草稿。 */
  sheets: [row: ConnectorRow, sheets: string[]]
}>()

const modelPick = ref('')
const sheetTarget = ref<ConnectorRow | null>(null)
const sheetDraft = ref('')

function add(): void {
  emit('add', modelPick.value)
  modelPick.value = ''
}

function editSheets(row: ConnectorRow): void {
  sheetTarget.value = row
  sheetDraft.value = row.sheets.join('、')
}

function applySheets(): void {
  if (!sheetTarget.value) return
  const list = sheetDraft.value
    .split(/[,，、;；\s]+/)
    .map((text) => text.trim())
    .filter(Boolean)
  emit('sheets', sheetTarget.value, list)
  sheetTarget.value = null
}
</script>

<template>
  <aside class="conn-pane">
    <div class="conn-head">
      <el-select
        v-model="modelPick"
        size="small"
        filterable
        placeholder="选电器库里的护套"
        style="flex: 1"
      >
        <el-option
          v-for="part in housings"
          :key="part.code"
          :label="`${part.code}（${part.cavities ?? '?'} 孔）`"
          :value="part.code"
        />
      </el-select>
      <el-button size="small" :icon="Plus" @click="add">加</el-button>
    </div>

    <ul class="conn-list scroll">
      <li
        v-for="item in connectors"
        :key="item.id || item.model + item.code"
        class="conn"
        :class="{ active: item.id === active }"
        @click="emit('pick', item.id)"
      >
        <div class="line">
          <span class="code mono">{{ item.code || '（保存后分配编号）' }}</span>
          <span class="fill" />
          <span class="close" @click.stop="emit('remove', item)">✕</span>
        </div>
        <div class="line sub">
          <span>{{ item.model }}</span>
          <span class="fill" />
          <span>{{ item.cavities }} 孔</span>
        </div>
        <div class="line sub">
          <el-popover placement="right" :width="280" trigger="click" @show="editSheets(item)">
            <template #reference>
              <span class="sheet-text" :class="{ empty: !item.sheets.length }">
                {{ sheetsText(item.sheets) }}
              </span>
            </template>
            <p class="sheet-hint">
              画在哪张图第几页：<code>图号/页次</code>，多个用、分隔，页次可省（整张图）。
              导线按两端接插件自动带上。
            </p>
            <div class="sheet-edit">
              <el-input
                v-model="sheetDraft"
                size="small"
                placeholder="HX-0101-00/2"
                @keyup.enter="applySheets"
              />
              <el-button size="small" type="primary" @click="applySheets">确定</el-button>
            </div>
          </el-popover>
        </div>
      </li>
      <li v-if="!connectors.length" class="hint">还没有接插件：上面选一个护套型号加进来</li>
    </ul>
  </aside>
</template>

<style scoped>
.conn-pane {
  width: 250px;
  flex: none;
  display: flex;
  flex-direction: column;
  min-height: 0;
}

.conn-head {
  display: flex;
  gap: 6px;
  padding-bottom: 6px;
}

.conn-list {
  flex: 1;
  min-height: 0;
  overflow: auto;
  margin: 0;
  padding: 0;
  list-style: none;
  border: 1px solid var(--border);
  border-radius: var(--radius-sm);
}

.conn {
  padding: 5px 8px;
  border-bottom: 1px solid var(--border);
  cursor: pointer;
}

.conn:hover {
  background: var(--row-hover);
}

.conn.active {
  background: var(--accent-soft);
}

.line {
  display: flex;
  align-items: center;
  gap: 6px;
  font-size: 12px;
}

.line.sub {
  margin-top: 2px;
  font-size: 11px;
  color: var(--muted);
}

.code {
  font-weight: 600;
  color: var(--text);
}

.mono {
  font-family: var(--font-mono);
}

.fill {
  flex: 1;
}

.close {
  color: var(--hint-text);
  font-size: 11px;
  padding: 0 2px;
}

.close:hover {
  color: var(--danger);
}

/* 图页那一行：可点的，淡一点 —— 它是属性，不是主要操作 */
.sheet-text {
  font-size: 11px;
  color: var(--accent);
  cursor: pointer;
}

.sheet-text.empty {
  color: var(--hint-text);
}

.sheet-text:hover {
  text-decoration: underline;
}

.sheet-hint {
  margin: 0 0 8px;
  font-size: 12px;
  line-height: 1.6;
  color: var(--hint-text);
}

.sheet-edit {
  display: flex;
  gap: 6px;
}

.hint {
  padding: 10px;
  font-size: 12px;
  color: var(--muted);
  line-height: 1.6;
}
</style>
