<script setup lang="ts">
/**
 * 平板端线束页的接插件横向胶囊条（方案 A）。
 *
 * 原来桌面端的接插件竖栏在平板上占掉 208px，孔位表只剩一半宽度；方案 A 把它压成
 * 一条可横滑的胶囊，末尾保留「管理」打开管理浮层，新增 / 编辑 / 删除仍在浮层里做。
 * 本组件只负责展示与转发，选中与浮层开关都归父视图。
 */
import { Setting } from '@element-plus/icons-vue'

import type { ConnectorRow } from '../../api/harness'

defineProps<{
  connectors: ConnectorRow[]
  /** 当前选中的接插件下标（-1 = 没选）。 */
  active: number
}>()

const emit = defineEmits<{
  pick: [index: number]
  manage: []
}>()
</script>

<template>
  <div class="conn-strip">
    <button
      v-for="(item, index) in connectors"
      :key="index"
      type="button"
      class="cchip"
      :class="{ active: index === active }"
      :title="`${item.code || '新接插件'} ${item.name || ''}`.trim()"
      @click="emit('pick', index)"
    >
      <b class="cchip-code mono">{{ item.code || '新接插件' }}</b>
      <span class="cchip-sub">{{ item.cavities }} 孔</span>
      <span class="cchip-name">{{ item.name || item.model || '未命名' }}</span>
    </button>
    <button type="button" class="cchip manage" title="管理接插件" @click="emit('manage')">
      <el-icon><Setting /></el-icon>
      <span>管理</span>
    </button>
  </div>
</template>

<style scoped>
.conn-strip {
  flex: 0 0 auto;
  display: flex;
  align-items: stretch;
  gap: 6px;
  padding: 8px 12px 7px;
  overflow-x: auto;
  overflow-y: hidden;
  border-bottom: 1px solid var(--color-border-subtle);
  background: var(--color-surface);
  scrollbar-width: none;
}

.conn-strip::-webkit-scrollbar {
  display: none;
}

.cchip {
  flex: 0 0 auto;
  display: grid;
  grid-template-columns: auto auto;
  align-items: center;
  column-gap: 8px;
  row-gap: 1px;
  min-width: 96px;
  max-width: 160px;
  min-height: 44px;
  padding: 5px 10px;
  border: 1px solid var(--color-border-subtle);
  border-radius: var(--radius-control);
  background: var(--color-surface);
  font: inherit;
  color: var(--color-text-secondary);
  text-align: left;
  cursor: pointer;
}

.cchip:active {
  background: var(--color-surface-hover);
}

.cchip.active {
  background: var(--color-accent-soft);
  border-color: var(--color-accent-border);
}

.cchip-code {
  font-size: var(--font-size-sm);
  font-weight: var(--font-weight-semibold);
  color: var(--color-text);
  white-space: nowrap;
}

.cchip-sub {
  font-size: var(--font-size-2xs);
  color: var(--color-text-muted);
  text-align: right;
  white-space: nowrap;
}

.cchip-name {
  grid-column: 1 / -1;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  font-size: var(--font-size-xs);
  color: var(--color-text-muted);
}

.cchip.active .cchip-name {
  color: var(--color-accent-soft-fg);
}

.cchip.manage {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  gap: 5px;
  min-width: 68px;
  border-style: dashed;
  font-size: var(--font-size-sm);
  color: var(--color-text-muted);
}
</style>