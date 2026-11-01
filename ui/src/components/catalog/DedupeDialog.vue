<script setup lang="ts">
/**
 * 组内去重（旧版 group.rs 的 plan_group_dedupe / confirm_dedupe）。
 *
 * 同页扫描件导入时按编号各复制了一份，文件内容一模一样、只是文件名不同。
 * 这里只清**逐字节相同**的副本（内容不同的——同一页的不同区域——一张都不动），
 * 执行时走「摘图」进回收站，所以还能还原。
 */
import { computed, ref, watch } from 'vue'
import { Refresh } from '@element-plus/icons-vue'

import { groupDedupeApply, groupDedupePlan, type DedupeRow } from '../../api/catalogGroup'
import { confirmAction, toastError, toastOk } from '../../ui/feedback'

const props = defineProps<{ modelValue: boolean; code: string }>()
const emit = defineEmits<{
  (e: 'update:modelValue', value: boolean): void
  (e: 'changed'): void
}>()

const visible = computed({
  get: () => props.modelValue,
  set: (value: boolean) => emit('update:modelValue', value)
})

const rows = ref<DedupeRow[]>([])
const loading = ref(false)
const busy = ref(false)

const totalSize = computed(() => rows.value.reduce((sum, row) => sum + row.size, 0))

function sizeText(bytes: number): string {
  const mb = bytes / 1024 / 1024
  return mb >= 1 ? `${mb.toFixed(1)} MB` : `${Math.round(bytes / 1024)} KB`
}

async function scan() {
  loading.value = true
  try {
    rows.value = await groupDedupePlan(props.code)
  } catch (err) {
    toastError(err, '扫描重复副本失败')
  } finally {
    loading.value = false
  }
}

async function apply() {
  const ok = await confirmAction(
    `把 ${rows.value.length} 份重复副本移入回收站？\n\n每组只留一份（有「组共用」就留指定的那份）。\n可以还原。`,
    { title: '组内去重', danger: true, confirmText: '去重' }
  )
  if (!ok) return
  busy.value = true
  try {
    const removed = await groupDedupeApply(props.code)
    toastOk(`已摘掉 ${removed} 份重复副本（在回收站里）`)
    await scan()
    emit('changed')
  } catch (err) {
    toastError(err, '去重失败')
  } finally {
    busy.value = false
  }
}

watch(
  () => [props.modelValue, props.code],
  () => {
    if (props.modelValue) void scan()
  }
)
</script>

<template>
  <el-dialog v-model="visible" title="组内去重" width="720px" align-center append-to-body>
    <div class="bar">
      <span class="hint">
        {{ rows.length }} 份重复副本 · 合计 {{ sizeText(totalSize) }}
      </span>
      <span class="fill" />
      <el-button size="small" :icon="Refresh" :loading="loading" @click="scan">重新扫描</el-button>
      <el-button
        size="small"
        type="danger"
        plain
        :disabled="busy || rows.length === 0"
        @click="apply"
      >
        去重（移入回收站）
      </el-button>
    </div>

    <el-table :data="rows" size="small" height="320" empty-text="没有重复副本（内容都不同）">
      <el-table-column prop="member" label="编号" width="100" />
      <el-table-column prop="slot" label="槽位" width="90" />
      <el-table-column prop="duplicateOf" label="与谁相同" width="100" />
      <el-table-column prop="file" label="文件" min-width="240" />
      <el-table-column label="大小" width="90" align="right">
        <template #default="{ row }">{{ sizeText(row.size) }}</template>
      </el-table-column>
    </el-table>

    <template #footer>
      <span class="hint">只清逐字节相同的；同一页的不同区域一张都不动</span>
      <el-button @click="visible = false">关闭</el-button>
    </template>
  </el-dialog>
</template>

<style scoped>
.bar {
  display: flex;
  align-items: center;
  gap: 8px;
  margin-bottom: 8px;
}

.fill {
  flex: 1;
}
</style>
