<script setup lang="ts">
/**
 * 输出字段 / 查重设置弹层（旧版 tools/parser/settings.rs）。
 *
 * 顺序用上下箭头调，勾选直接点；保存走 `save_parser_config`（写 config.json，
 * 与旧版同一份数据 —— 迁移后老用户的选择还在）。
 */
import { computed, ref } from 'vue'
import { ArrowDown, ArrowUp } from '@element-plus/icons-vue'

import type { ParserConfig } from '../../api/parser'

const props = defineProps<{ config: ParserConfig }>()
const emit = defineEmits<{
  (e: 'close'): void
  (
    e: 'save',
    payload: {
      order: string[]
      checked: Record<string, boolean>
      enableDupCheck: boolean
      autoAddHistory: boolean
    }
  ): void
}>()

const visible = ref(true)
const order = ref<string[]>([...props.config.order])
const checked = ref<Record<string, boolean>>({ ...props.config.checked })
const enableDupCheck = ref(props.config.enableDupCheck)
const autoAddHistory = ref(props.config.autoAddHistory)

const selectedCount = computed(() => order.value.filter((field) => checked.value[field]).length)

function move(index: number, delta: number) {
  const next = index + delta
  if (next < 0 || next >= order.value.length) return
  const list = order.value
  const [item] = list.splice(index, 1)
  list.splice(next, 0, item)
}

function resetDefaults() {
  const map: Record<string, boolean> = {}
  for (const field of props.config.all) {
    map[field] = props.config.defaults.includes(field)
  }
  checked.value = map
}

function close() {
  visible.value = false
  emit('close')
}

function save() {
  emit('save', {
    order: order.value,
    checked: checked.value,
    enableDupCheck: enableDupCheck.value,
    autoAddHistory: autoAddHistory.value
  })
}
</script>

<template>
  <el-dialog
    v-model="visible"
    title="输出字段与查重"
    width="520px"
    align-center
    append-to-body
    @closed="emit('close')"
  >
    <div class="head">
      <span class="hint">已选 {{ selectedCount }} / {{ order.length }} 个字段</span>
      <span class="fill" />
      <el-button size="small" @click="resetDefaults">恢复默认勾选</el-button>
    </div>

    <div class="list scroll">
      <div v-for="(field, index) in order" :key="field" class="item">
        <el-checkbox v-model="checked[field]">{{ field }}</el-checkbox>
        <span class="fill" />
        <el-button
          size="small"
          text
          :icon="ArrowUp"
          :disabled="index === 0"
          @click="move(index, -1)"
        />
        <el-button
          size="small"
          text
          :icon="ArrowDown"
          :disabled="index === order.length - 1"
          @click="move(index, 1)"
        />
      </div>
    </div>

    <div class="opts">
      <el-checkbox v-model="enableDupCheck">启用查重（历史库 + 本批）</el-checkbox>
      <el-checkbox v-model="autoAddHistory">解析后自动把新编号记进历史库</el-checkbox>
    </div>

    <template #footer>
      <div class="foot">
        <span class="hint">保存后下次「解析」生效</span>
        <span class="fill" />
        <el-button @click="close">取消</el-button>
        <el-button type="primary" @click="save">保存</el-button>
      </div>
    </template>
  </el-dialog>
</template>

<style scoped>
.head,
.foot {
  display: flex;
  align-items: center;
  gap: 8px;
}

.list {
  max-height: 44vh;
  overflow: auto;
  border: 1px solid var(--border);
  border-radius: var(--radius-sm);
  margin: 8px 0;
}

.item {
  display: flex;
  align-items: center;
  gap: 4px;
  padding: 1px 8px;
  font-size: var(--font-size-md);
}

.item:nth-child(odd) {
  background: var(--sheet-bg);
}

.opts {
  display: flex;
  flex-direction: column;
  gap: 6px;
  border-top: 1px solid var(--border);
  padding-top: 8px;
}

.fill {
  flex: 1;
}
</style>
