<script setup lang="ts">
/**
 * 走向编辑器（独立窗口入口）。
 *
 * 主界面里的走向已并入「节点」模块的拓扑节点工作区；这个组件保留给
 * `TreeWindow.vue` 的独立窗口复用，直接渲染同一套节点工作台的走向画布视图。
 */
import type { ConnectorRow } from '../../api/harness'
import NodeTopologyPanel from '../nodes/NodeTopologyPanel.vue'

withDefaults(defineProps<{
  harnessId: string
  title?: string
  connectors: ConnectorRow[]
  reloadKey?: number
  active?: boolean
  standalone?: boolean
  allowMultiWindow?: boolean
}>(), {
  active: true,
  standalone: false,
  allowMultiWindow: true
})

const emit = defineEmits<{ saved: [] }>()
</script>

<template>
  <NodeTopologyPanel
    :harness-id="harnessId"
    :title="title"
    :connectors="connectors"
    :reload-key="reloadKey"
    :active="active"
    :standalone="standalone"
    :allow-multi-window="allowMultiWindow"
    view-mode="route"
    route-only
    @saved="emit('saved')"
  />
</template>

<style scoped>
:deep(.nt-pane) {
  flex: 1;
  min-height: 0;
}
</style>
