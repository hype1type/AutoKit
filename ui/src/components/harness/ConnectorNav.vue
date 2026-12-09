<script setup lang="ts">
/**
 * 接插件目录（竖排，可折叠）。
 *
 * 这段历史绕了一圈：原来是左侧 250px 竖栏 → 改成顶部横条（横条不占宽，孔位表能占
 * 满整宽，但接插件一多就得横向滚，最后几条永远在视野外）→ 现在回到竖排，**但能收起来**。
 * 收起只留 26px 窄条，孔位表当场占满整宽 —— 竖排的可读性和满宽的表格不必二选一。
 *
 * 折叠状态走 `ListPane` 与 `stores/app.ts:paneFolded`，键是 `harness.connector`：
 * 和左侧「线束清单」（`harness`）各记各的，收起接插件目录不该连带把线束清单也收了。
 * 这个目录**不占 `Ctrl+B`**（`hotkey=false`）—— 一页里两块都吃同一条键，按一下收两块。
 *
 * **选中键是索引，不是 id**。新加的接插件 `id` 是空串（编号要保存后后端才分配），
 * 按 id 选，加完就点不动，界面一直停在「这个接插件还没保存过」。索引没有这个问题。
 *
 * 编辑入口两处：行右侧的铅笔（hover 才显形）、双击整行。后者是顺手，前者是给
 * 「不知道能双击」的人留的。
 */
import { ref } from 'vue'
import { Edit, Plus } from '@element-plus/icons-vue'

import ListPane from '../common/ListPane.vue'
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
  <ListPane
    class="cnav"
    tool-id="harness.connector"
    title="接插件"
    :count="connectors.length"
    :hotkey="false"
  >
    <div class="list">
      <div
        v-for="(item, index) in connectors"
        :key="index"
        class="entry"
        :class="{ active: index === active }"
        @click="emit('pick', index)"
        @dblclick="emit('edit', index)"
      >
        <span class="idx mono">{{ index + 1 }}</span>
        <div class="text">
          <div class="l1">
            <span class="code mono">{{ item.code || '新接插件' }}</span>
            <span class="meta">{{ item.role || '—' }} · {{ item.cavities }} 孔</span>
          </div>
          <div class="l2 mono">{{ item.model || '未选型号' }}</div>
        </div>
        <span class="acts">
          <el-icon class="act" title="编辑属性" @click.stop="emit('edit', index)">
            <Edit />
          </el-icon>
          <span class="act del" title="删掉这个接插件" @click.stop="emit('remove', index)">✕</span>
        </span>
      </div>

      <p v-if="!connectors.length" class="empty">还没有接插件：点下面「加接插件」</p>
    </div>

    <el-popover v-model:visible="adding" placement="right-end" :width="260" trigger="click">
      <template #reference>
        <button type="button" class="add">
          <el-icon><Plus /></el-icon>
          <span>加接插件</span>
        </button>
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
  </ListPane>
</template>

<style scoped>
/* 展开宽度：够一行放「编号 + 孔数」，型号那行超了省略号 */
.cnav {
  width: 208px;
  flex: none;
  display: flex;
  flex-direction: column;
  min-height: 0;
}

.list {
  flex: 1;
  min-height: 0;
  overflow-y: auto;
  padding: 4px;
  scrollbar-width: thin;
}

.entry {
  display: flex;
  align-items: center;
  gap: 6px;
  padding: 3px 5px;
  border-radius: var(--radius-sm);
  cursor: pointer;
  line-height: 1.4;
}

.entry:hover {
  background: var(--row-hover);
}

.entry.active {
  background: var(--accent-soft);
}

/* 序号是个定宽的窄列：竖排目录里光靠编号对齐不好扫 */
.idx {
  flex: none;
  width: 16px;
  text-align: right;
  font-size: 10px;
  color: var(--hint-text);
}

.entry.active .idx {
  color: var(--accent);
}

.text {
  flex: 1;
  min-width: 0;
}

.l1 {
  display: flex;
  align-items: baseline;
  gap: 5px;
  font-size: 12px;
}

.code {
  font-weight: 600;
  color: var(--text);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}

.meta {
  flex: none;
  font-size: 10px;
  color: var(--muted);
  white-space: nowrap;
}

.l2 {
  font-size: 10px;
  color: var(--hint-text);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}

/* 操作只在 hover / 选中时显形：平时不抢眼，也不至于找不到 */
.acts {
  flex: none;
  display: flex;
  align-items: center;
  gap: 2px;
  opacity: 0;
}

.entry:hover .acts,
.entry.active .acts {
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

.empty {
  margin: 10px 4px;
  font-size: 12px;
  line-height: 1.7;
  color: var(--muted);
}

/* 加接插件：贴着列表底部的一条虚线，和「新建线束」是同一个动作语言 */
.add {
  flex: none;
  display: flex;
  align-items: center;
  justify-content: center;
  gap: 4px;
  margin: 0 4px 4px;
  padding: 5px 0;
  border: 1px dashed var(--border);
  border-radius: var(--radius-sm);
  background: transparent;
  font-size: 12px;
  color: var(--hint-text);
  cursor: pointer;
}

.add:hover {
  color: var(--accent);
  border-color: var(--accent);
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
