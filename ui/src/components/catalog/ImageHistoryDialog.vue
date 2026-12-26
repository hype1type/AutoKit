<script setup lang="ts">
/**
 * 图片编辑历史（旧版 catalog/history.rs）：谁被改过、改成了什么，能回滚。
 *
 * 回滚点按钮才执行（Esc 绝不回滚）—— 这是旧版的规矩，这里照旧。
 */
import { computed, ref, watch } from 'vue'
import { Delete, Refresh, RefreshLeft } from '@element-plus/icons-vue'

import {
  forgetAllImages,
  forgetImage,
  imageHistory,
  imageHistoryUsage,
  rollbackImage,
  type ImageEditRow
} from '../../api/imageHistory'
import { confirmAction, toastError, toastOk } from '../../ui/feedback'

const props = defineProps<{ modelValue: boolean; code?: string }>()
const emit = defineEmits<{
  (e: 'update:modelValue', value: boolean): void
  (e: 'changed'): void
}>()

const visible = computed({
  get: () => props.modelValue,
  set: (value: boolean) => emit('update:modelValue', value)
})

const rows = ref<ImageEditRow[]>([])
/** 只看当前编号（旧版默认这样）/ 看全部。 */
const onlyCurrent = ref(true)
const shown = computed(() => {
  if (!onlyCurrent.value || !props.code) return rows.value
  const code = props.code.toUpperCase()
  return rows.value.filter((row) => row.code.toUpperCase() === code)
})
const usage = ref('')
const loading = ref(false)

async function reload() {
  loading.value = true
  try {
    rows.value = await imageHistory()
    usage.value = await imageHistoryUsage()
  } catch (err) {
    toastError(err, '读取图片历史失败')
  } finally {
    loading.value = false
  }
}

async function rollback(row: ImageEditRow) {
  const ok = await confirmAction(
    `回滚到 ${row.time} 之前？\n\n${row.action} · ${row.code} · ${row.slot}\n${row.note}`,
    { title: '回滚', confirmText: '回滚' }
  )
  if (!ok) return
  try {
    const summary = await rollbackImage(row.index)
    await reload()
    emit('changed')
    toastOk(summary)
  } catch (err) {
    toastError(err, '回滚失败')
  }
}

async function forget(row: ImageEditRow) {
  try {
    await forgetImage(row.index)
    await reload()
    toastOk('已忘掉这条记录（图片文件没动）')
  } catch (err) {
    toastError(err, '删除记录失败')
  }
}

async function clearAll() {
  const ok = await confirmAction(
    `清空全部 ${rows.value.length} 条图片编辑记录？\n（连同备份文件一起回收，之后就回滚不了了）`,
    { title: '清空图片历史', danger: true, confirmText: '清空' }
  )
  if (!ok) return
  try {
    const count = await forgetAllImages()
    await reload()
    toastOk(`已清空 ${count} 条记录`)
  } catch (err) {
    toastError(err, '清空失败')
  }
}

watch(visible, (open) => {
  if (open) void reload()
})
</script>

<template>
  <el-dialog v-model="visible" title="图片编辑历史" width="760px" align-center append-to-body>
    <div class="bar">
      <span class="hint">{{ shown.length }} / {{ rows.length }} 条 · {{ usage }}</span>
      <el-switch
        v-model="onlyCurrent"
        size="small"
        active-text="只看当前编号"
        :disabled="!props.code"
        style="margin-left: 8px"
      />
      <span class="fill" />
      <el-button size="small" :icon="Refresh" :loading="loading" @click="reload">刷新</el-button>
      <el-button size="small" :icon="Delete" :disabled="rows.length === 0" @click="clearAll">
        清空
      </el-button>
    </div>

    <div class="list scroll">
      <div v-for="row in shown" :key="row.index" class="row">
        <div class="main">
          <div class="line1">
            <el-tag size="small" :type="row.action === '移除' ? 'danger' : 'primary'" effect="plain">
              {{ row.action }}
            </el-tag>
            <b class="mono">{{ row.code }}</b>
            <span class="slot">{{ row.slot }}</span>
            <span class="time hint">{{ row.time }}</span>
            <span class="delta mono">{{ row.delta }}</span>
          </div>
          <div class="line2 hint">
            {{ row.before ?? '（原本没图）' }} → {{ row.after ?? '（现在没图）' }}
            <span v-if="row.note"> · {{ row.note }}</span>
          </div>
        </div>
        <div class="ops">
          <el-button size="small" :icon="RefreshLeft" @click="rollback(row)">回滚</el-button>
          <el-button size="small" text :icon="Delete" @click="forget(row)" />
        </div>
      </div>
      <el-empty
        v-if="shown.length === 0 && !loading"
        description="还没有图片编辑记录（挂图 / 裁剪 / 摘图之后就会出现在这里）"
        :image-size="70"
      />
    </div>

    <template #footer>
      <span class="hint">回滚只改图片声明与文件，不动目录与条目</span>
      <el-button @click="visible = false">关闭（Esc）</el-button>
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

.list {
  max-height: 56vh;
  overflow: auto;
  display: flex;
  flex-direction: column;
  gap: 4px;
}

.row {
  display: flex;
  align-items: center;
  gap: 10px;
  padding: 6px 10px;
  border: 1px solid var(--border);
  border-radius: var(--radius-sm);
  background: var(--sheet-bg);
}

.main {
  flex: 1;
  min-width: 0;
}

.line1 {
  display: flex;
  align-items: center;
  gap: 8px;
  font-size: var(--font-size-md);
}

.line2 {
  margin-top: 2px;
  font-size: var(--font-size-xs);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}

.slot {
  color: var(--muted);
  font-size: var(--font-size-sm);
}

.time {
  font-size: var(--font-size-xs);
}

.delta {
  font-size: var(--font-size-xs);
  color: var(--accent-deep);
  margin-left: auto;
}

.ops {
  display: flex;
  gap: 4px;
  flex: none;
}

.fill {
  flex: 1;
}
</style>
