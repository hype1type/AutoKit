<script setup lang="ts">
/**
 * 裁剪条（图片区工具栏下面那两行）。
 *
 * 旧版就把它放在工具栏下面而不是弹窗里 —— 弹窗挡住要框的区域。所以它是常驻一排，
 * 裁剪模式开着时才出现。这里只显示状态 + 转发动作，块和组都在 `useSlotCrop` 里。
 */
import { boxesFrom, boxesOf, groupSlotOf, SLOT_NAMES, slotColor, type CropBox, type CropGroup } from '../../ui/slotCrop'

const props = defineProps<{
  boxes: CropBox[]
  groups: CropGroup[]
  activeGroup: number
  busy: boolean
  /** 右栏现在是哪个槽位（「哪张图」那两个按钮的高亮）。 */
  activePane: number
  rightSlot: string
}>()

const emit = defineEmits<{
  (e: 'new-group'): void
  (e: 'undo-box'): void
  (e: 'clear'): void
  (e: 'apply'): void
  (e: 'exit'): void
  (e: 'focus-group', id: number): void
  (e: 'set-slot', id: number, slot: string): void
  (e: 'switch-source', slot: string): void
}>()

function colorOfGroup(id: number): string {
  return slotColor(groupSlotOf(props.groups, id))
}
</script>

<template>
  <div class="crop-bar">
    <div class="crop-row">
      <span class="crop-hint">
        左键拖出区域（可拖多块）· 点框左上角组号换组 · 同一槽位的多块会上下拼成一张
      </span>
      <span class="fill" />
      <span class="crop-count">已框 {{ boxes.length }} 块</span>
      <el-button size="small" @click="emit('new-group')">＋ 新组</el-button>
      <el-button size="small" :disabled="boxes.length === 0" @click="emit('undo-box')">
        撤回一块
      </el-button>
      <el-button size="small" :disabled="boxes.length === 0" @click="emit('clear')">清空</el-button>
      <el-button
        size="small"
        type="primary"
        :loading="busy"
        :disabled="boxes.length === 0"
        @click="emit('apply')"
      >
        生成并挂图
      </el-button>
      <el-button size="small" text @click="emit('exit')">退出裁剪</el-button>
    </div>
    <div class="crop-row">
      <span class="crop-sub">组</span>
      <div
        v-for="group in groups"
        :key="group.id"
        class="group-chip"
        :class="{ on: group.id === activeGroup }"
        :style="{ borderColor: group.id === activeGroup ? colorOfGroup(group.id) : undefined }"
        @click="emit('focus-group', group.id)"
      >
        <i class="group-dot" :style="{ background: colorOfGroup(group.id) }" />
        <span class="group-name">组 {{ group.id }}</span>
        <span class="group-count">{{ boxesOf(boxes, group.id) }} 块</span>
        <el-select
          :model-value="group.slot"
          size="small"
          class="group-slot"
          @update:model-value="(value: string) => emit('set-slot', group.id, value)"
          @click.stop
        >
          <el-option v-for="name in SLOT_NAMES" :key="name" :label="name" :value="name" />
        </el-select>
      </div>
      <span class="fill" />
      <span class="crop-sub">哪张图</span>
      <el-button
        v-for="name in ['技术条件', '规格']"
        :key="name"
        size="small"
        :type="activePane === 1 && rightSlot === name ? 'primary' : 'default'"
        @click="emit('switch-source', name)"
      >
        {{ name }}<span v-if="boxesFrom(boxes, name)"> {{ boxesFrom(boxes, name) }}</span>
      </el-button>
    </div>
  </div>
</template>

<style scoped>
.crop-bar {
  flex: none;
  display: flex;
  flex-direction: column;
  gap: 3px;
  padding: 4px 8px;
  background: var(--accent-soft);
  border-bottom: 1px solid var(--border);
}

.crop-row {
  display: flex;
  align-items: center;
  gap: 6px;
  flex-wrap: wrap;
  row-gap: 4px;
}

.crop-hint,
.crop-sub {
  font-size: var(--font-size-xs);
  color: var(--muted);
  white-space: nowrap;
}

.crop-count {
  font-size: var(--font-size-xs);
  color: var(--accent-deep);
  font-weight: var(--font-weight-semibold);
  white-space: nowrap;
}

.group-chip {
  display: flex;
  align-items: center;
  gap: 4px;
  padding: 1px 6px;
  border: 1px solid var(--border);
  border-radius: var(--radius-sm);
  background: var(--panel);
  font-size: var(--font-size-xs);
  cursor: pointer;
}

.group-chip.on {
  background: var(--accent-soft);
}

.group-dot {
  width: 7px;
  height: 7px;
  border-radius: 50%;
  flex: none;
}

.group-name {
  font-weight: var(--font-weight-semibold);
  color: var(--text);
}

.group-count {
  color: var(--hint-text);
}

.group-slot {
  width: 88px;
}

.group-slot :deep(.el-select__wrapper) {
  min-height: 20px;
  padding: 0 6px;
}

.fill {
  flex: 1;
}
</style>
