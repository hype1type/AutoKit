<script setup lang="ts">
/**
 * 接插件的横向标签条。
 *
 * 原来是左侧 250px 竖栏 —— 占着宽度，12 列的孔位表只能在里面横着滚。改成横条
 * 之后孔位表能占满整宽。代价是接插件多了要横向滚，但这比「换行」好：换行会把
 * 孔位表往下推，接插件越多，最该看的孔位表就越矮。
 *
 * **选中键是索引，不是 id**。以前按 id 选，而新加的接插件 `id` 是空串（正式
 * 编号要保存后后端才分配），`pick('')` 第一句就 `if (!id) return` —— 加完
 * 点不动、也选不上，界面一直停在「这个接插件还没保存过」。索引没有这个问题。
 *
 * 编辑入口给两处：标签右侧的铅笔（hover 才显形）、双击标签。后者是顺手，
 * 前者是给「不知道能双击」的人留的。
 */
import { ref } from 'vue'
import { Edit, Plus } from '@element-plus/icons-vue'

import type { PartRow } from '../../api/electric'
import type { ConnectorRow } from '../../api/harness'

defineProps<{
  connectors: ConnectorRow[]
  /** 当前选中的下标（-1 = 没选）。 */
  active: number
  /** 电器库里的护套（选型号用）。 */
  housings: PartRow[]
}>()

const emit = defineEmits<{
  pick: [index: number]
  add: [model: string]
  remove: [index: number]
  edit: [index: number]
}>()

const modelPick = ref('')
const adding = ref(false)

function add(): void {
  if (!modelPick.value) {
    adding.value = false
    return
  }
  emit('add', modelPick.value)
  modelPick.value = ''
  adding.value = false
}
</script>

<template>
  <div class="strip">
    <div
      v-for="(item, index) in connectors"
      :key="index"
      class="tab"
      :class="{ active: index === active }"
      @click="emit('pick', index)"
      @dblclick="emit('edit', index)"
    >
      <div class="l1">
        <span class="code mono">{{ item.code || '新接插件' }}</span>
        <span class="meta">{{ item.role || '—' }} · {{ item.cavities }} 孔</span>
        <span class="acts">
          <el-icon class="act" title="编辑属性" @click.stop="emit('edit', index)">
            <Edit />
          </el-icon>
          <span class="act del" title="删掉这个接插件" @click.stop="emit('remove', index)">✕</span>
        </span>
      </div>
      <div class="l2 mono">{{ item.model || '未选型号' }}</div>
    </div>

    <el-popover v-model:visible="adding" placement="bottom-start" :width="260" trigger="click">
      <template #reference>
        <span class="add-tab">＋ 加接插件</span>
      </template>
      <p class="pick-hint">型号必须能追到电器库里的护套：没录的先去电器库加一条。</p>
      <div class="pick">
        <el-select
          v-model="modelPick"
          size="small"
          filterable
          placeholder="选护套型号"
          style="flex: 1"
        >
          <el-option
            v-for="part in housings"
            :key="part.code"
            :label="`${part.code}（${part.cavities ?? '?'} 孔 · ${part.gender || '—'}）`"
            :value="part.code"
          />
        </el-select>
        <el-button size="small" type="primary" :icon="Plus" @click="add">加</el-button>
      </div>
    </el-popover>

    <span v-if="!connectors.length" class="empty">还没有接插件：点右边「加接插件」</span>
  </div>
</template>

<style scoped>
.strip {
  flex: none;
  display: flex;
  align-items: stretch;
  gap: 6px;
  padding: 7px 10px;
  border-bottom: 1px solid var(--border);
  overflow-x: auto;
  overflow-y: hidden;
  scrollbar-width: thin;
}

.tab {
  flex: none;
  min-width: 116px;
  max-width: 190px;
  padding: 4px 7px;
  border: 1px solid var(--border);
  border-radius: var(--radius-sm);
  background: var(--panel);
  cursor: pointer;
  line-height: 1.35;
}

.tab:hover {
  border-color: var(--accent);
}

.tab.active {
  border-color: var(--accent);
  background: var(--accent-soft);
}

.l1 {
  display: flex;
  align-items: center;
  gap: 5px;
  font-size: 12px;
}

.code {
  font-weight: 600;
  color: var(--text);
  white-space: nowrap;
}

.meta {
  font-size: 11px;
  color: var(--muted);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}

.l2 {
  margin-top: 1px;
  font-size: 11px;
  color: var(--hint-text);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}

/* 操作只在 hover / 选中时显形：平时不抢眼，也不至于找不到 */
.acts {
  margin-left: auto;
  display: flex;
  align-items: center;
  gap: 3px;
  opacity: 0;
}

.tab:hover .acts,
.tab.active .acts {
  opacity: 1;
}

.act {
  font-size: 11px;
  color: var(--hint-text);
  cursor: pointer;
}

.act:hover {
  color: var(--accent);
}

.act.del:hover {
  color: var(--danger);
}

.add-tab {
  flex: none;
  display: flex;
  align-items: center;
  padding: 0 10px;
  border: 1px dashed var(--border);
  border-radius: var(--radius-sm);
  font-size: 12px;
  color: var(--hint-text);
  white-space: nowrap;
  cursor: pointer;
}

.add-tab:hover {
  color: var(--accent);
  border-color: var(--accent);
}

.empty {
  flex: none;
  align-self: center;
  font-size: 12px;
  color: var(--muted);
}

.pick-hint {
  margin: 0 0 8px;
  font-size: 12px;
  line-height: 1.6;
  color: var(--hint-text);
}

.pick {
  display: flex;
  gap: 6px;
}
</style>
