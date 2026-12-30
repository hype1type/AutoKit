<script setup lang="ts">
/**
 * 平板端线束页的两张按需浮层（方案 A）：线束清单抽屉 + 接插件管理面板。
 *
 * 都挂在详情卡片内部、只留一层透明点击层（`.pop-catch` 在父视图里），不铺整屏灰幕。
 * 为什么由这里集中画：父视图 `HarnessView.vue` 已经超行数上限，这两张浮层只做
 * 「标题 + 嵌目录 + 转发事件」，拆出来能单测，也不让父视图继续变长。
 */
import { Close, Refresh } from '@element-plus/icons-vue'

import type { PartRow } from '../../api/connectorLibrary'
import type { ConnectorRow, HarnessRow, PinSetRow } from '../../api/harness'
import ConnectorNav from './ConnectorNav.vue'
import HarnessNav from './HarnessNav.vue'

defineProps<{
  rows: HarnessRow[]
  activeId: string
  connectors: ConnectorRow[]
  active: number
  housings: PartRow[]
  pinSets: PinSetRow[]
  navOpen: boolean
  connOpen: boolean
}>()

const emit = defineEmits<{
  /** 关掉当前浮层（点标题栏关闭按钮）。 */
  close: []
  refresh: []
  open: [id: string]
  created: [id: string]
  pick: [index: number]
  add: [model: string, cavities: number]
  remove: [index: number]
  edit: [index: number]
}>()

function onAdd(model: string, cavities: number): void {
  emit('add', model, cavities)
}
</script>

<template>
  <aside v-if="navOpen" class="float-sheet nav-drawer" aria-label="线束清单">
    <div class="sheet-head">
      <b class="sheet-title">线束清单</b>
      <span class="sheet-sub">{{ rows.length }} 条</span>
      <span class="fill" />
      <button type="button" class="sheet-icon" title="重新读清单" @click="emit('refresh')">
        <el-icon><Refresh /></el-icon>
      </button>
      <button type="button" class="sheet-x" title="关闭" @click="emit('close')">
        <el-icon><Close /></el-icon>
      </button>
    </div>
    <HarnessNav
      drawer
      :rows="rows"
      :active-id="activeId"
      @open="emit('open', $event)"
      @refresh="emit('refresh')"
      @created="emit('created', $event)"
    />
  </aside>

  <aside v-if="connOpen" class="float-sheet conn-sheet" aria-label="管理接插件">
    <div class="sheet-head">
      <b class="sheet-title">接插件</b>
      <span class="sheet-sub">{{ connectors.length }} 个</span>
      <span class="fill" />
      <button type="button" class="sheet-x" title="关闭" @click="emit('close')">
        <el-icon><Close /></el-icon>
      </button>
    </div>
    <ConnectorNav
      embedded
      :connectors="connectors"
      :active="active"
      :housings="housings"
      :pin-sets="pinSets"
      @pick="emit('pick', $event)"
      @add="onAdd"
      @remove="emit('remove', $event)"
      @edit="emit('edit', $event)"
    />
  </aside>
</template>

<style scoped>
.float-sheet {
  position: absolute;
  top: 10px;
  bottom: 10px;
  z-index: 32;
  display: flex;
  flex-direction: column;
  min-height: 0;
  overflow: hidden;
  background: var(--color-surface);
  border: 1px solid var(--color-border-subtle);
  border-radius: var(--radius-panel);
  box-shadow: var(--shadow-lg);
}

.nav-drawer {
  left: 10px;
  width: min(86%, 336px);
}

.conn-sheet {
  right: 10px;
  z-index: 34;
  width: min(88%, 344px);
}

.sheet-head {
  flex: 0 0 48px;
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 0 8px 0 14px;
  border-bottom: 1px solid var(--color-border-subtle);
  background: var(--color-surface);
}

.sheet-title {
  font-size: var(--font-size-md);
  font-weight: var(--font-weight-semibold);
  color: var(--color-text);
}

.sheet-sub {
  font-size: var(--font-size-xs);
  color: var(--color-text-muted);
}

.fill {
  flex: 1;
  min-width: 0;
}

.sheet-icon,
.sheet-x {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  width: 36px;
  height: 36px;
  padding: 0;
  border: 0;
  border-radius: var(--radius-control);
  background: transparent;
  color: var(--color-text-muted);
  font-size: var(--font-size-lg);
  cursor: pointer;
}

.sheet-icon:hover,
.sheet-x:hover,
.sheet-icon:active,
.sheet-x:active {
  background: var(--color-surface-hover);
  color: var(--color-text);
}
</style>