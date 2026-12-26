<script setup lang="ts">
/**
 * 检查器里的「校核文件」一行：已有 / 缺 + 导入（替换）/ 删除。
 * 纯展示：写操作 emit 给 CoverageView。
 */
import { Check, Delete, Document } from '@element-plus/icons-vue'
import type { CheckOverview } from '../../api/checks'

defineProps<{ check: CheckOverview | null }>()

const emit = defineEmits<{
  (e: 'import'): void
  (e: 'delete'): void
}>()
</script>

<template>
  <div class="check-row">
    <span class="cr-ico" :class="{ miss: !check?.hasFile }">
      <el-icon>
        <Check v-if="check?.hasFile" />
        <Document v-else />
      </el-icon>
    </span>
    <div class="cr-main">
      <b>{{ check?.hasFile ? '已有校核文件' : '还没有校核文件' }}</b>
      <span :title="check?.file">{{
        check?.hasFile ? check.file || '校核表已导入' : '可导入 JSON 校核表，归到本组'
      }}</span>
    </div>
    <button type="button" class="mini-btn" @click="emit('import')">
      {{ check?.hasFile ? '替换' : '导入…' }}
    </button>
    <button
      v-if="check?.hasFile"
      type="button"
      class="ibtn danger"
      title="删除校核文件"
      @click="emit('delete')"
    >
      <el-icon><Delete /></el-icon>
    </button>
  </div>
</template>

<style scoped>
.check-row {
  display: flex;
  align-items: center;
  gap: 7px;
}

.cr-ico {
  width: 18px;
  height: 18px;
  flex: none;
  border-radius: var(--radius-control);
  display: grid;
  place-items: center;
  background: var(--color-success-soft);
  color: var(--color-success);
  font-size: var(--font-size-xs);
}

.cr-ico.miss {
  background: var(--color-surface-muted);
  color: var(--color-text-faint);
}

.cr-main {
  flex: 1;
  min-width: 0;
  line-height: 1.3;
}

.cr-main b {
  display: block;
  font-size: var(--font-size-xs);
  font-weight: var(--font-weight-semibold);
}

.cr-main span {
  display: block;
  font-size: var(--font-size-xs);
  color: var(--color-text-muted);
  overflow: hidden;
  white-space: nowrap;
  text-overflow: ellipsis;
}

.mini-btn {
  height: 23px;
  flex: none;
  padding: 0 7px;
  border: 1px solid var(--color-border);
  border-radius: var(--radius-control);
  background: var(--color-surface);
  color: var(--color-text-secondary);
  font-size: var(--font-size-xs);
  white-space: nowrap;
}

.mini-btn:hover {
  border-color: var(--color-border-strong);
  background: var(--color-surface-hover);
}

.ibtn {
  width: 22px;
  height: 22px;
  flex: none;
  padding: 0;
  display: grid;
  place-items: center;
  border: 0;
  border-radius: var(--radius-control);
  background: transparent;
  color: var(--color-text-muted);
  font-size: var(--font-size-sm);
}

.ibtn.danger:hover {
  background: var(--color-danger-soft);
  color: var(--color-danger);
}
</style>