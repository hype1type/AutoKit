<script setup lang="ts">
/**
 * 代号册设置页统一工作台（方案 A）：左册架 + 右工作区。
 *
 * 三套代号册（端子 / 线束 / 接插件）共用同一套骨架与间距：
 * 左边由 `CodebookRail` 管选册 / 设为当前 / 新建 / 导入，右边是当前册的
 * 标题、筛选条、条目表和说明。根节点带 `s-card`（设置页顶部搜索框按它找卡片）。
 *
 * `ready=false` 时右边只显示空态（首屏读盘或删掉了正在看的册子）。
 */
defineProps<{ ready: boolean }>()
</script>

<template>
  <section class="cbw s-card">
    <aside class="cbw-rail">
      <slot name="rail" />
    </aside>
    <div class="cbw-work">
      <template v-if="ready">
        <header class="cb-head">
          <slot name="head" />
        </header>
        <div class="cb-toolbar">
          <slot name="toolbar" />
        </div>
        <div class="cb-body">
          <slot />
        </div>
        <footer class="cb-foot">
          <slot name="foot" />
        </footer>
      </template>
      <div v-else class="cbw-empty">
        <slot name="empty">从左侧选择一册代号，或点「新建一册」开始。</slot>
      </div>
    </div>
  </section>
</template>

<style scoped>
.cbw {
  display: grid;
  grid-template-columns: 240px minmax(0, 1fr);
  height: calc(100vh - 170px);
  min-height: 520px;
  max-height: 740px;
  background: var(--color-surface);
  border: 1px solid var(--color-border-subtle);
  border-radius: var(--radius-panel);
  box-shadow: var(--shadow-sm);
  overflow: hidden;
}

.cbw-rail {
  min-width: 0;
  min-height: 0;
  display: flex;
  background: var(--color-surface-subtle);
  border-right: 1px solid var(--color-border-subtle);
}

.cbw-rail > :deep(*) {
  flex: 1;
  min-width: 0;
}

.cbw-work {
  min-width: 0;
  min-height: 0;
  display: flex;
  flex-direction: column;
  background: var(--color-surface);
}

.cbw-empty {
  flex: 1;
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  gap: 6px;
  padding: 32px 20px;
  text-align: center;
  font-size: var(--font-size-sm);
  line-height: 1.7;
  color: var(--color-text-faint);
}

/* ===== 右工作区：标题 ===== */
:deep(.cb-head) {
  flex: none;
  padding: 13px 18px 10px;
  border-bottom: 1px solid var(--color-border-subtle);
}

:deep(.cb-head-top) {
  display: flex;
  align-items: flex-start;
  justify-content: space-between;
  gap: 14px;
}

:deep(.cb-title-box) {
  flex: 1;
  min-width: 0;
  display: flex;
  flex-direction: column;
  gap: 1px;
}

:deep(.cb-title-input) {
  width: 100%;
  height: 29px;
  padding: 0 6px;
  margin-left: -6px;
  border: 1px solid transparent;
  border-radius: var(--radius-control);
  background: transparent;
  font: inherit;
  font-size: 17px;
  font-weight: var(--font-weight-semibold);
  line-height: 1.35;
  color: var(--color-text);
  outline: none;
  transition:
    border-color var(--transition-fast),
    background var(--transition-fast),
    box-shadow var(--transition-fast);
}

:deep(.cb-title-input:hover) {
  border-color: var(--color-border);
  background: var(--color-surface);
}

:deep(.cb-title-input:focus) {
  border-color: var(--color-accent);
  background: var(--color-surface);
  box-shadow: 0 0 0 2px var(--color-accent-soft);
}

:deep(.cb-title-input::placeholder) {
  color: var(--color-text-faint);
  font-weight: var(--font-weight-medium);
}

:deep(.cb-desc-input) {
  width: 100%;
  height: 24px;
  padding: 0 6px;
  margin-left: -6px;
  border: 1px solid transparent;
  border-radius: var(--radius-control);
  background: transparent;
  font: inherit;
  font-size: var(--font-size-sm);
  color: var(--color-text-muted);
  outline: none;
  transition:
    border-color var(--transition-fast),
    background var(--transition-fast),
    box-shadow var(--transition-fast);
}

:deep(.cb-desc-input:hover) {
  border-color: var(--color-border-subtle);
  background: var(--color-surface);
}

:deep(.cb-desc-input:focus) {
  border-color: var(--color-accent);
  background: var(--color-surface);
  box-shadow: 0 0 0 2px var(--color-accent-soft);
}

:deep(.cb-desc-input::placeholder) {
  color: var(--color-text-placeholder);
}

:deep(.cb-actions) {
  flex: none;
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  justify-content: flex-end;
  gap: 6px;
}

:deep(.cb-actions .el-button + .el-button) {
  margin-left: 0;
}

:deep(.cb-meta) {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 8px;
  margin-top: 7px;
  font-size: var(--font-size-xs);
  color: var(--color-text-muted);
}

:deep(.cb-path) {
  padding: 2px 6px;
  border: 1px solid var(--color-border-subtle);
  border-radius: var(--radius-micro);
  background: var(--color-surface-subtle);
  font-family: var(--font-mono);
  font-size: var(--font-size-xs);
  color: var(--color-text-faint);
  overflow-wrap: anywhere;
}

:deep(.cb-dirty) {
  display: inline-flex;
  align-items: center;
  gap: 5px;
  height: 22px;
  padding: 0 8px;
  border-radius: var(--radius-pill);
  background: var(--color-warning-soft);
  color: var(--color-warning);
  font-size: var(--font-size-xs);
  font-weight: var(--font-weight-medium);
  white-space: nowrap;
}

:deep(.cb-dirty i) {
  width: 5px;
  height: 5px;
  border-radius: 50%;
  background: currentColor;
}

:deep(.cb-current) {
  display: inline-flex;
  align-items: center;
  gap: 4px;
  height: 22px;
  padding: 0 8px;
  border-radius: var(--radius-pill);
  background: var(--color-success-soft);
  border: 1px solid color-mix(in srgb, var(--color-success) 26%, transparent);
  color: var(--color-success);
  font-size: var(--font-size-xs);
  font-weight: var(--font-weight-semibold);
  white-space: nowrap;
}

:deep(.cb-current i) {
  width: 5px;
  height: 5px;
  border-radius: 50%;
  background: currentColor;
}

:deep(.cb-new) {
  display: inline-flex;
  align-items: center;
  height: 22px;
  padding: 0 8px;
  border-radius: var(--radius-pill);
  background: var(--color-surface-muted);
  color: var(--color-text-muted);
  font-size: var(--font-size-xs);
  white-space: nowrap;
}

/* ===== 筛选条 ===== */
:deep(.cb-toolbar) {
  flex: none;
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 8px;
  padding: 10px 18px 9px;
}

:deep(.cb-toolbar .el-button + .el-button) {
  margin-left: 0;
}

:deep(.cb-search) {
  width: 228px;
  flex: none;
}

:deep(.cb-chips) {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 5px;
  min-width: 0;
}

:deep(.cb-chip) {
  height: 25px;
  padding: 0 9px;
  border: 1px solid var(--color-border);
  border-radius: var(--radius-pill);
  background: var(--color-surface);
  color: var(--color-text-muted);
  font-size: var(--font-size-xs);
  display: inline-flex;
  align-items: center;
  gap: 4px;
  white-space: nowrap;
  cursor: pointer;
  transition:
    background var(--transition-fast),
    border-color var(--transition-fast),
    color var(--transition-fast);
}

:deep(.cb-chip:hover) {
  border-color: var(--color-border-strong);
  color: var(--color-text);
}

:deep(.cb-chip.on) {
  background: var(--color-accent-soft);
  border-color: var(--color-accent-border);
  color: var(--color-accent-soft-fg);
  font-weight: var(--font-weight-semibold);
}

:deep(.cb-chip em) {
  font-style: normal;
  font-size: var(--font-size-2xs);
  opacity: 0.72;
  font-variant-numeric: tabular-nums;
}

:deep(.cb-push) {
  margin-left: auto;
}

:deep(.cb-count) {
  font-size: var(--font-size-xs);
  color: var(--color-text-faint);
  white-space: nowrap;
  font-variant-numeric: tabular-nums;
}

/* ===== 说明 / 表格 ===== */
:deep(.cb-body) {
  flex: 1;
  min-height: 0;
  display: flex;
  flex-direction: column;
}

:deep(.cb-warns) {
  flex: none;
  margin: 0 18px 8px;
  padding: 8px 10px;
  border: 1px solid var(--color-border-subtle);
  border-radius: var(--radius-control);
  background: var(--color-warning-soft);
  font-size: var(--font-size-sm);
  line-height: 1.6;
  color: var(--color-text-secondary);
}

:deep(.cb-warn-line) {
  margin-top: 2px;
  color: var(--color-warning);
}

:deep(.cb-table-wrap) {
  flex: 1;
  min-height: 0;
  overflow: auto;
  padding: 0 10px 10px;
}

:deep(.cb-table) {
  width: 100%;
  border-collapse: separate;
  border-spacing: 0;
  table-layout: fixed;
  font-size: var(--font-size-sm);
}

:deep(.cb-table.terminal) {
  min-width: 780px;
}

:deep(.cb-table.harness) {
  min-width: 700px;
}

:deep(.cb-table.connector) {
  min-width: 720px;
}

:deep(.cb-table thead th) {
  position: sticky;
  top: 0;
  z-index: 2;
  padding: 8px 6px;
  border-top: 1px solid var(--color-border-subtle);
  border-bottom: 1px solid var(--color-border-subtle);
  background: var(--color-surface-subtle);
  color: var(--color-text-muted);
  font-size: var(--font-size-xs);
  font-weight: var(--font-weight-semibold);
  text-align: left;
  white-space: nowrap;
}

:deep(.cb-table thead th.center),
:deep(.cb-table tbody td.center) {
  text-align: center;
}

:deep(.cb-table tbody td) {
  padding: 3px 2px;
  border-bottom: 1px solid var(--color-border-lighter);
  vertical-align: middle;
}

:deep(.cb-table tbody tr:hover td) {
  background: var(--color-surface-hover);
}

:deep(.cb-table tbody tr:last-child td) {
  border-bottom: none;
}

:deep(.cb-cell) {
  width: 100%;
  height: 28px;
  min-width: 0;
  padding: 0 6px;
  border: 1px solid transparent;
  border-radius: var(--radius-control);
  background: transparent;
  font: inherit;
  font-size: var(--font-size-sm);
  color: var(--color-text);
  outline: none;
  transition:
    border-color var(--transition-fast),
    background var(--transition-fast),
    box-shadow var(--transition-fast);
}

:deep(.cb-cell:hover) {
  border-color: var(--color-border-subtle);
  background: var(--color-surface);
}

:deep(.cb-cell:focus) {
  border-color: var(--color-accent);
  background: var(--color-surface);
  box-shadow: 0 0 0 2px var(--color-accent-soft);
}

:deep(.cb-cell.mono) {
  font-family: var(--font-mono);
  font-weight: var(--font-weight-semibold);
  color: var(--color-accent-soft-fg);
}

:deep(.cb-cell::placeholder) {
  color: var(--color-text-placeholder);
  font-weight: var(--font-weight-normal);
}

:deep(.cb-del) {
  width: 24px;
  height: 24px;
  padding: 0;
  border: 0;
  border-radius: var(--radius-control);
  background: transparent;
  color: var(--color-text-faint);
  font-size: 15px;
  line-height: 1;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  cursor: pointer;
  transition:
    background var(--transition-fast),
    color var(--transition-fast);
}

:deep(.cb-del:hover) {
  background: var(--color-danger-soft);
  color: var(--color-danger);
}

:deep(.cb-row-empty) {
  padding: 44px 16px;
  text-align: center;
  color: var(--color-text-faint);
  font-size: var(--font-size-sm);
  line-height: 1.7;
}

:deep(.cb-auto-chips) {
  display: flex;
  flex-wrap: wrap;
  gap: 5px;
  padding: 0 4px;
}

:deep(.cb-auto-chip) {
  padding: 1px 5px;
  border: 1px solid var(--color-accent-border);
  border-radius: var(--radius-micro);
  background: var(--color-accent-soft);
  color: var(--color-accent-soft-fg);
  font-family: var(--font-mono);
  font-size: var(--font-size-xs);
  font-weight: var(--font-weight-semibold);
  line-height: 1.5;
  white-space: nowrap;
}

:deep(.cb-foot) {
  flex: none;
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  justify-content: space-between;
  gap: 6px 12px;
  padding: 8px 18px 10px;
  border-top: 1px solid var(--color-border-subtle);
  font-size: var(--font-size-xs);
  line-height: 1.55;
  color: var(--color-text-faint);
}

:deep(.cb-foot .left) {
  min-width: 0;
}

:deep(.cb-foot .right) {
  white-space: nowrap;
}

:deep(.cb-foot code) {
  padding: 1px 4px;
  border-radius: var(--radius-micro);
  background: var(--color-surface-muted);
  font-family: var(--font-mono);
  font-size: var(--font-size-xs);
  color: var(--color-text-secondary);
}

@media (max-width: 900px) {
  .cbw {
    grid-template-columns: 210px minmax(0, 1fr);
  }
}

/* Android 平板：代号册页优先把纵向空间留给表格。
 * 1) 册头压成单行：只保留册名 + 操作按钮，隐藏说明输入与元信息（桌面端仍可编辑）；
 * 2) 筛选分组改为单行横滑，不再折成三行高；
 * 3) 行高、单元格、表头整体收紧，底部说明条隐藏。 */
:global(html.is-android .cbw) {
  grid-template-columns: 196px minmax(0, 1fr);
  height: calc(100dvh - 136px);
  min-height: 0;
  max-height: none;
}
:global(html.is-android .cbw-rail) {
  background: var(--color-surface-subtle);
}
:global(html.is-android .cb-head) {
  padding: 5px 10px 3px;
}
:global(html.is-android .cb-head-top) {
  align-items: center;
  gap: 6px;
}
:global(html.is-android .cb-title-box) {
  gap: 0;
}
:global(html.is-android .cb-title-input) {
  height: 28px;
  font-size: 15px;
}
:global(html.is-android .cb-desc-input),
:global(html.is-android .cb-meta) {
  display: none;
}
:global(html.is-android .cb-actions) {
  gap: 4px;
  flex-wrap: nowrap;
}
:global(html.is-android .cb-actions .el-button) {
  height: 28px;
  padding: 0 8px;
  font-size: var(--font-size-sm);
}
:global(html.is-android .cb-toolbar) {
  gap: 4px 6px;
  padding: 4px 10px 4px;
}
:global(html.is-android .cb-toolbar > .cb-search) {
  order: 1;
  flex: 1 1 auto;
  width: auto;
  max-width: none;
  min-width: 120px;
}
:global(html.is-android .cb-toolbar > .cb-count) {
  order: 2;
  font-size: var(--font-size-xs);
}
:global(html.is-android .cb-toolbar > .el-button) {
  order: 3;
  margin-left: 0;
}
:global(html.is-android .cb-chips) {
  order: 4;
  flex: 1 1 100%;
  flex-wrap: nowrap;
  max-width: 100%;
  overflow-x: auto;
  overflow-y: hidden;
  -webkit-overflow-scrolling: touch;
  scrollbar-width: none;
  padding-bottom: 2px;
}
:global(html.is-android .cb-chips::-webkit-scrollbar) {
  display: none;
}
:global(html.is-android .cb-chip) {
  flex: 0 0 auto;
  height: 24px;
  padding: 0 8px;
  font-size: var(--font-size-xs);
}
:global(html.is-android .cb-table-wrap) {
  padding: 0 4px 4px;
}
:global(html.is-android .cb-table thead th) {
  padding: 5px 4px;
  font-size: var(--font-size-xs);
}
:global(html.is-android .cb-table tbody td) {
  padding: 1px 2px;
}
:global(html.is-android .cb-cell) {
  height: 26px;
  padding: 0 4px;
  font-size: var(--font-size-sm);
}
:global(html.is-android .cb-del) {
  width: 22px;
  height: 22px;
}
:global(html.is-android .cb-table.terminal) {
  min-width: 720px;
}
:global(html.is-android .cb-table.harness) {
  min-width: 640px;
}
:global(html.is-android .cb-table.connector) {
  min-width: 680px;
}
:global(html.is-android .cb-foot) {
  display: none;
}
</style>