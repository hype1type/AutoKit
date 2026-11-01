<script setup lang="ts">
/**
 * 输出字段 / 查重设置弹层（旧版 tools/parser/settings.rs 的极简版）。
 *
 * 顺序用上下箭头调，勾选直接点；保存走 `save_parser_config`（写 config.json，
 * 与旧版同一份数据 —— 迁移后老用户的选择还在）。
 */
import { computed, ref } from 'vue'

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
  checked.value = {}
  for (const field of props.config.all) {
    checked.value[field] = props.config.defaults.includes(field)
  }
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
  <div class="scrim" @click.self="emit('close')">
    <div class="panel-dialog">
      <header>
        <strong>输出字段与查重</strong>
        <span class="hint">已选 {{ selectedCount }} / {{ order.length }}</span>
        <span class="fill" />
        <button class="mini" @click="resetDefaults">恢复默认勾选</button>
      </header>
      <div class="list scroll">
        <div v-for="(field, index) in order" :key="field" class="item">
          <label class="check">
            <input v-model="checked[field]" type="checkbox" />
            <span>{{ field }}</span>
          </label>
          <span class="fill" />
          <button class="mini ghost" title="上移" :disabled="index === 0" @click="move(index, -1)">↑</button>
          <button class="mini ghost" title="下移" :disabled="index === order.length - 1" @click="move(index, 1)">↓</button>
        </div>
      </div>
      <div class="opts">
        <label class="check">
          <input v-model="enableDupCheck" type="checkbox" />
          <span>启用查重（历史库 + 本批）</span>
        </label>
        <label class="check">
          <input v-model="autoAddHistory" type="checkbox" />
          <span>解析后自动把新编号记进历史库</span>
        </label>
      </div>
      <footer>
        <span class="hint">保存后下次「解析」生效</span>
        <span class="fill" />
        <button @click="emit('close')">取消</button>
        <button class="primary" @click="save">保存</button>
      </footer>
    </div>
  </div>
</template>

<style scoped>
.scrim {
  position: absolute;
  inset: 0;
  background: rgba(20, 22, 26, 0.28);
  display: flex;
  align-items: center;
  justify-content: center;
  z-index: 20;
}

.panel-dialog {
  width: 460px;
  max-height: 78%;
  display: flex;
  flex-direction: column;
  background: var(--panel);
  border: 1px solid var(--border);
  border-radius: var(--radius);
  box-shadow: 0 12px 32px rgba(0, 0, 0, 0.18);
  padding: 10px 12px;
  gap: 8px;
}

header,
footer,
.opts {
  display: flex;
  align-items: center;
  gap: 8px;
  flex: none;
}

.opts {
  flex-direction: column;
  align-items: flex-start;
  border-top: 1px solid var(--border);
  padding-top: 8px;
}

.list {
  flex: 1;
  min-height: 0;
  border: 1px solid var(--border);
  border-radius: var(--radius-sm);
  overflow: auto;
}

.item {
  display: flex;
  align-items: center;
  gap: 4px;
  padding: 2px 8px;
  font-size: 12px;
}

.item:nth-child(odd) {
  background: var(--sheet-bg);
}

.mini {
  font-size: 11px;
  padding: 0 6px;
  height: 20px;
}

.mini.ghost {
  border-color: transparent;
  background: transparent;
  color: var(--muted);
}

.fill {
  flex: 1;
}
</style>
