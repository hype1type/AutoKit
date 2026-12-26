<!--
  侧栏树的工具条：搜索框 + 全部展开 / 全部收起。

  条目侧栏和模板清单共用（和 `GroupTreeNode` 一样，「两边都需要的树操作」只写一份）。
  这里**只管输入**：筛选后的树由调用方用 `ui/groupTree.filterTree` 算，
  展开状态归 `useEntryGroups` 管，组件只 emit。
-->
<script setup lang="ts">
import { Expand, Fold, Search } from '@element-plus/icons-vue'

withDefaults(
  defineProps<{
    keyword: string
    /** 搜什么（「搜索组名或条目」/「搜索组名或模板名」）。 */
    placeholder?: string
  }>(),
  { placeholder: '搜索' }
)

const emit = defineEmits<{
  (e: 'update:keyword', value: string): void
  (e: 'expand-all'): void
  (e: 'collapse-all'): void
}>()
</script>

<template>
  <div class="filter-bar">
    <el-input
      :model-value="keyword"
      size="small"
      clearable
      :prefix-icon="Search"
      :placeholder="placeholder"
      class="kw"
      @update:model-value="emit('update:keyword', String($event ?? ''))"
    />
    <button type="button" class="tool" title="全部展开" @click="emit('expand-all')">
      <el-icon><Expand /></el-icon>
    </button>
    <button type="button" class="tool" title="全部收起" @click="emit('collapse-all')">
      <el-icon><Fold /></el-icon>
    </button>
  </div>
</template>

<style scoped>
.filter-bar {
  flex: none;
  display: flex;
  align-items: center;
  gap: var(--space-1);
  padding: var(--space-1) var(--space-3);
  border-bottom: 1px solid var(--border);
  background: var(--panel);
}

.kw {
  flex: 1;
  min-width: 0;
}

/* 纯图标按钮：不抢搜索框的宽度（侧栏只有 215px） */
.tool {
  flex: none;
  width: 22px;
  height: 22px;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  padding: 0;
  border: none;
  border-radius: var(--radius-control);
  background: transparent;
  color: var(--muted);
  font-size: var(--font-size-md);
  cursor: pointer;
}

.tool:hover {
  background: var(--color-surface-hover);
  color: var(--text);
}
</style>
