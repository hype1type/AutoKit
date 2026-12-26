<script setup lang="ts">
/**
 * 校核文件弹窗：按组（= 一页）总览校核资料的「有 / 缺」，
 * 每行自己带导入 / 替换 / 删除。
 *
 * 改成居中的紧凑弹窗 + 表格内部滚动（原全高抽屉拉得太长，页面显得空荡）；
 * 数据与写操作都在 CoverageView（它负责调命令和刷新），这里只做过滤与展示：
 * 过滤口径用 `ui/coverage.ts` 的 `filterCheckOverview`（缺的在前、按组稳定排序）。
 */
import { computed, ref } from 'vue'
import { Search } from '@element-plus/icons-vue'
import type { CheckOverview, CheckRow } from '../../api/checks'
import { filterCheckOverview, summarizeChecks } from '../../ui/coverage'

const props = defineProps<{
  modelValue: boolean
  checks: CheckRow[]
  overview: CheckOverview[]
}>()

const emit = defineEmits<{
  (e: 'update:modelValue', value: boolean): void
  (e: 'open'): void
  (e: 'import', row: CheckOverview): void
  (e: 'delete', row: CheckOverview): void
}>()

/** 只看缺校核文件的组。 */
const onlyMissing = ref(false)
/** 一个框同时搜品种 / 组 / 零件名。 */
const checkKeyword = ref('')

const summary = computed(() => summarizeChecks(props.overview))

const shown = computed(() =>
  filterCheckOverview(props.overview, onlyMissing.value, checkKeyword.value)
)

const hits = computed(() => shown.value.length)

function onOpen() {
  emit('open')
}
</script>

<template>
  <el-dialog
    :model-value="modelValue"
    title="校核文件"
    width="min(740px, 92vw)"
    align-center
    class="check-files-dialog"
    @update:model-value="emit('update:modelValue', $event)"
    @open="onOpen"
  >
    <div class="checks">
      <div class="check-filter">
        <el-checkbox v-model="onlyMissing" size="small">只看缺的</el-checkbox>
        <span class="hint sep">·</span>
        <el-input
          v-model="checkKeyword"
          size="small"
          clearable
          :prefix-icon="Search"
          placeholder="搜品种 / 组 / 零件名"
          class="check-search"
        />
        <span class="fill" />
        <span class="hint">
          共 {{ summary.total }} 个组（页）· 已有 {{ summary.have }} · 缺 {{ summary.missing
          }}<template v-if="checkKeyword.trim()"> · 命中 {{ hits }}</template>
        </span>
      </div>

      <el-empty v-if="overview.length === 0" description="还没有校核文件" :image-size="70" />
      <el-table
        v-else
        :data="shown"
        size="small"
        max-height="min(48vh, 420px)"
        :row-key="(row: CheckOverview) => row.group"
      >
        <el-table-column prop="group" label="组（= 一页）" width="110" />
        <el-table-column prop="variety" label="代表品种" width="90" />
        <el-table-column prop="name" label="零件名" min-width="140" show-overflow-tooltip />
        <el-table-column label="编号" width="60">
          <template #default="{ row }">{{ row.codes }}</template>
        </el-table-column>
        <el-table-column label="校核文件" width="100">
          <template #default="{ row }">
            <el-tag :type="row.hasFile ? 'success' : 'info'" size="small" effect="plain">
              {{ row.hasFile ? '已有' : '缺' }}
            </el-tag>
          </template>
        </el-table-column>
        <el-table-column label="操作" width="140">
          <template #default="{ row }">
            <el-button size="small" text type="primary" @click="emit('import', row)">
              {{ row.hasFile ? '替换…' : '导入…' }}
            </el-button>
            <el-button
              v-if="row.hasFile"
              size="small"
              text
              type="danger"
              @click="emit('delete', row)"
            >
              删除
            </el-button>
          </template>
        </el-table-column>
      </el-table>
    </div>
  </el-dialog>
</template>

<style scoped>
.checks {
  display: flex;
  flex-direction: column;
  min-height: 0;
}

:global(.check-files-dialog) {
  border-radius: var(--radius-panel);
}

:global(.check-files-dialog .el-dialog__header) {
  padding: 14px 18px 8px;
  margin-right: 0;
}

:global(.check-files-dialog .el-dialog__body) {
  padding: 8px 18px 16px;
}

.check-filter {
  display: flex;
  align-items: center;
  gap: 8px;
  margin-bottom: 8px;
  flex-wrap: wrap;
}

.check-search {
  width: 220px;
}

.hint {
  font-size: var(--font-size-sm);
  color: var(--color-text-muted);
}

.hint.sep {
  color: var(--color-text-faint);
}

.fill {
  flex: 1;
}
</style>