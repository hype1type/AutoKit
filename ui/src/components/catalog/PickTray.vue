<script setup lang="ts">
/**
 * 选型夹（目录页左栏上半截）。
 *
 * 每个编号能填 规格 / 机械性能 / 表面处理 三段代号，拼成完整型号（旧版 `Pick::model`），
 * 「复制清单」复制出去的就是它。高度可以拖下边界调（比例存 core 的 `ui.pick_ratio`）。
 *
 * 状态在父组件（`useCatalogPick`）：这里只显示、就地改 `picks` 里那几段代号
 * （v-model 直接绑在传进来的对象上，因为选型夹的保存单位就是这一整份数组），
 * 增删一律 emit 回去。
 */
import { ref } from 'vue'

import type { PickOption, PickOptions } from '../../api/catalog'
import { modelOf, suggestOptions, type PickItem } from '../../ui/catalogPick'

const props = defineProps<{
  picks: PickItem[]
  /** 占左栏的高度比例（0~1）。 */
  ratio: number
  /** 编号 → 三段候选。取不到时给空数组，输入框自己还能手打。 */
  optionsOf: (code: string) => PickOptions
}>()

const emit = defineEmits<{
  (e: 'select', code: string): void
  (e: 'remove', code: string): void
  (e: 'clear'): void
  (e: 'copy'): void
  (e: 'close'): void
  (e: 'update:ratio', value: number): void
  /** 松手：这时候才值得写盘（拖动过程中每一帧都写太浪费）。 */
  (e: 'commit', value: number): void
}>()

/**
 * 一格的候选：按打了的字过滤（旧版「记得开头一个 T」也能缩下去）。
 */
function suggest(
  code: string,
  field: 'sizes' | 'materials' | 'surfaces',
  query: string,
  done: (items: PickOption[]) => void
) {
  done(suggestOptions(props.optionsOf(code)[field], query))
}

// 拖下边界调整高度：按左栏实际高度换算比例，夹在 0.12~0.75（两头都别窄到看不见）
const dragging = ref(false)

function startDrag(event: MouseEvent) {
  const startY = event.clientY
  const startRatio = props.ratio
  const pane = (event.currentTarget as HTMLElement).parentElement?.parentElement
  const height = pane?.getBoundingClientRect().height ?? 1
  dragging.value = true
  const move = (moveEvent: MouseEvent) => {
    const next = Math.min(0.75, Math.max(0.12, startRatio + (moveEvent.clientY - startY) / height))
    emit('update:ratio', next)
  }
  const up = () => {
    dragging.value = false
    window.removeEventListener('mousemove', move)
    window.removeEventListener('mouseup', up)
    emit('commit', props.ratio)
  }
  window.addEventListener('mousemove', move)
  window.addEventListener('mouseup', up)
}
</script>

<template>
  <div class="pick" :style="{ height: `${ratio * 100}%` }">
    <div class="pick-head">
      <span class="pick-title">选型夹 {{ picks.length }} 条</span>
      <span class="fill" />
      <el-button size="small" text @click="emit('copy')">复制清单</el-button>
      <el-button size="small" text type="danger" @click="emit('clear')">清空</el-button>
      <el-button size="small" text @click="emit('close')">收起</el-button>
    </div>
    <div class="pick-list scroll">
      <div v-for="item in picks" :key="item.code" class="pick-row">
        <div class="pick-line1">
          <span class="mono model" title="点编号回到目录" @click="emit('select', item.code)">
            {{ modelOf(item) }}
          </span>
          <span class="name" :title="item.name">{{ item.name }}</span>
          <span class="fill" />
          <el-button size="small" text @click="emit('remove', item.code)">×</el-button>
        </div>
        <div class="pick-line2">
          <span class="pick-label">规格</span>
          <el-autocomplete
            v-model="item.size"
            size="small"
            class="pick-size"
            placeholder="1016"
            value-key="value"
            :trigger-on-focus="true"
            :fetch-suggestions="
              (query: string, done: (items: PickOption[]) => void) =>
                suggest(item.code, 'sizes', query, done)
            "
          >
            <template #default="{ item: option }">
              <span class="mono">{{ option.value }}</span>
            </template>
          </el-autocomplete>
          <span class="pick-label">T</span>
          <el-autocomplete
            v-model="item.material"
            size="small"
            class="pick-code"
            placeholder="T13"
            value-key="value"
            :trigger-on-focus="true"
            :fetch-suggestions="
              (query: string, done: (items: PickOption[]) => void) =>
                suggest(item.code, 'materials', query, done)
            "
          >
            <template #default="{ item: option }">
              <span class="mono">{{ option.value }}</span>
              <span class="pick-note">{{ option.note }}</span>
            </template>
          </el-autocomplete>
          <span class="pick-label">F</span>
          <el-autocomplete
            v-model="item.surface"
            size="small"
            class="pick-code"
            placeholder="F61"
            value-key="value"
            :trigger-on-focus="true"
            :fetch-suggestions="
              (query: string, done: (items: PickOption[]) => void) =>
                suggest(item.code, 'surfaces', query, done)
            "
          >
            <template #default="{ item: option }">
              <span class="mono">{{ option.value }}</span>
              <span class="pick-note">{{ option.note }}</span>
            </template>
          </el-autocomplete>
        </div>
      </div>
    </div>
    <div
      class="pick-drag"
      :class="{ dragging }"
      title="拖动调整选型夹高度（会记住）"
      @mousedown.prevent="startDrag"
    />
  </div>
</template>

<style scoped>
.pick {
  flex: none;
  display: flex;
  flex-direction: column;
  min-height: 0;
  border-bottom: 1px solid var(--border);
  background: var(--sheet-bg);
}

.pick-head {
  flex: none;
  display: flex;
  align-items: center;
  gap: 2px;
  padding: 2px 6px;
  border-bottom: 1px solid var(--border);
}

.pick-title {
  flex: none;
  font-size: var(--font-size-xs);
  color: var(--muted);
  font-weight: var(--font-weight-semibold);
  white-space: nowrap;
}

.pick-list {
  flex: 1;
  min-height: 0;
  overflow: auto;
  padding: 2px 4px;
}

.pick-row {
  display: flex;
  flex-direction: column;
  gap: 3px;
  padding: 4px;
  border-bottom: 1px dashed var(--border);
}

.pick-row:last-child {
  border-bottom: none;
}

.pick-line1 {
  display: flex;
  align-items: center;
  gap: 6px;
  font-size: var(--font-size-sm);
  min-width: 0;
}

.pick-line1 .model {
  flex: none;
  color: var(--accent-deep);
  font-weight: var(--font-weight-semibold);
  cursor: pointer;
}

.pick-line1 .model:hover {
  text-decoration: underline;
}

.pick-line1 .name {
  overflow: hidden;
  white-space: nowrap;
  text-overflow: ellipsis;
  color: var(--muted);
  font-size: var(--font-size-xs);
}

.pick-line2 {
  display: flex;
  align-items: center;
  gap: 4px;
}

.pick-label {
  flex: none;
  font-size: var(--font-size-2xs);
  color: var(--hint-text);
}

.pick-note {
  margin-left: 6px;
  font-size: var(--font-size-xs);
  color: var(--muted);
  overflow: hidden;
  white-space: nowrap;
  text-overflow: ellipsis;
}

.pick-size {
  width: 96px;
}

.pick-code {
  width: 88px;
}

.pick-drag {
  flex: none;
  height: 5px;
  cursor: row-resize;
}

.pick-drag:hover,
.pick-drag.dragging {
  background: var(--accent-soft);
}

.fill {
  flex: 1;
}
</style>
