<script setup lang="ts">
/**
 * 线束图入口组件：保留旧名字给页面和独立窗口用，内部已换成公共画板内核上的
 * `HarnessBoardWorkbench`（原理图画板的视口 / 拖动 / 框选 / 小地图 / 导出复用）。
 */
import HarnessBoardWorkbench from './HarnessBoardWorkbench.vue'

defineProps<{
  harnessId: string
  title?: string
  standalone?: boolean
  readonly?: boolean
  reloadKey?: number
}>()

const emit = defineEmits<{
  pick: [id: string]
  split: [payload: { segmentId: string; atMm: number }]
}>()
</script>

<template>
  <HarnessBoardWorkbench
    :harness-id="harnessId"
    :title="title"
    :standalone="standalone"
    :readonly="readonly"
    :reload-key="reloadKey"
    @pick="emit('pick', $event)"
    @split="emit('split', $event)"
  />
</template>