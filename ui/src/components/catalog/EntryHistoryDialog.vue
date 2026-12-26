<script setup lang="ts">
/**
 * 条目编辑历史（这轮新增；旧版改错条目只能翻备份）。
 *
 * 每条记录是「某次编辑改了哪些字段、从什么改成什么」+ 改动前的快照，
 * 所以既能查，也能一键还原到改前（还原本身再记一条，可以再还原回去）。
 */
import { computed, ref, watch } from 'vue'
import { Refresh } from '@element-plus/icons-vue'

import {
  catalogEdits,
  clearCatalogEdits,
  revertCatalogEdit,
  type EntryEditRow
} from '../../api/catalogEdits'
import { confirmAction, toastError, toastOk } from '../../ui/feedback'

const props = defineProps<{ modelValue: boolean; code?: string }>()
const emit = defineEmits<{
  (e: 'update:modelValue', value: boolean): void
  (e: 'changed', code: string): void
}>()

const visible = computed({
  get: () => props.modelValue,
  set: (value: boolean) => emit('update:modelValue', value)
})

const rows = ref<EntryEditRow[]>([])
const loading = ref(false)
/** 只看当前编号（默认）/ 看全部。 */
const onlyCurrent = ref(true)

async function load() {
  loading.value = true
  try {
    rows.value = await catalogEdits(onlyCurrent.value ? props.code : null)
  } catch (err) {
    toastError(err, '读取条目编辑历史失败')
  } finally {
    loading.value = false
  }
}

watch([visible, onlyCurrent, () => props.code], () => {
  if (visible.value) void load()
})

async function revert(row: EntryEditRow) {
  const ok = await confirmAction(
    `把「${row.code}」还原成 ${row.at} 改动之前的样子？\n` +
      `产品名称：${row.before.name}\n采用标准：${row.before.standard || '—'}\n` +
      `备注：${row.before.remark || '—'}\n页次：${row.before.page}`,
    { title: '还原条目', confirmText: '还原' }
  )
  if (!ok) return
  try {
    const code = await revertCatalogEdit(row.index)
    toastOk(`已还原「${code}」（这次还原也记了一条，可以再还原回去）`)
    emit('changed', code)
    await load()
  } catch (err) {
    toastError(err, '还原失败')
  }
}

async function clearAll() {
  const ok = await confirmAction('清掉全部条目编辑记录？（只删记录，不动目录数据）', {
    title: '清空历史',
    danger: true,
    confirmText: '清空'
  })
  if (!ok) return
  try {
    const count = await clearCatalogEdits()
    toastOk(`已清空 ${count} 条记录`)
    await load()
  } catch (err) {
    toastError(err, '清空失败')
  }
}

/** 「备注：老的值 → 新的值」，空值显示成「（空）」。 */
function show(value: string): string {
  return value === '' ? '（空）' : value
}
</script>

<template>
  <el-dialog v-model="visible" title="条目编辑历史" width="72%" top="6vh" append-to-body>
    <div class="head">
      <el-radio-group v-model="onlyCurrent" size="small">
        <el-radio-button :value="true">只看当前编号</el-radio-button>
        <el-radio-button :value="false">全部编号</el-radio-button>
      </el-radio-group>
      <span class="hint">共 {{ rows.length }} 条（最多留 500 条）</span>
      <span class="fill" />
      <el-button size="small" :icon="Refresh" :loading="loading" @click="load">刷新</el-button>
    </div>

    <div class="list">
      <el-empty v-if="rows.length === 0" description="还没有编辑记录（改过条目名称/标准/备注/页次之后才有）" :image-size="70" />
      <div v-for="row in rows" :key="`${row.at}-${row.index}`" class="row">
        <div class="row-head">
          <span class="at mono">{{ row.at }}</span>
          <span class="code mono">{{ row.code }}</span>
          <span class="name">{{ row.name || row.before.name }}</span>
          <span class="fill" />
          <el-button size="small" text :disabled="!row.exists" @click="revert(row)">
            还原到改前
          </el-button>
        </div>
        <div class="changes">
          <span v-for="change in row.changes" :key="change.field" class="change">
            <span class="field">{{ change.field }}</span>
            <span class="from">{{ show(change.from) }}</span>
            <span class="arrow">→</span>
            <span class="to">{{ show(change.to) }}</span>
          </span>
        </div>
      </div>
    </div>

    <template #footer>
      <el-button type="danger" plain :disabled="rows.length === 0" @click="clearAll">
        清空全部记录
      </el-button>
      <el-button @click="visible = false">关闭（Esc）</el-button>
    </template>
  </el-dialog>
</template>

<style scoped>
.head {
  display: flex;
  align-items: center;
  gap: 10px;
  padding-bottom: 6px;
  border-bottom: 1px solid var(--border);
}

.list {
  max-height: 62vh;
  overflow: auto;
  padding-top: 6px;
}

.row {
  padding: 5px 4px;
  border-bottom: 1px dashed var(--border);
}

.row-head {
  display: flex;
  align-items: center;
  gap: 8px;
  font-size: var(--font-size-sm);
}

.at {
  color: var(--muted);
  font-size: var(--font-size-xs);
  flex: none;
}

.code {
  color: var(--accent-deep);
  font-weight: var(--font-weight-semibold);
  flex: none;
}

.name {
  overflow: hidden;
  white-space: nowrap;
  text-overflow: ellipsis;
  max-width: 40%;
}

.changes {
  display: flex;
  flex-wrap: wrap;
  gap: 4px 12px;
  padding: 3px 0 0 2px;
  font-size: var(--font-size-xs);
}

.change {
  display: flex;
  align-items: center;
  gap: 4px;
  white-space: nowrap;
}

.field {
  color: var(--muted);
}

.from {
  color: var(--spec-attention);
  text-decoration: line-through;
  max-width: 220px;
  overflow: hidden;
  text-overflow: ellipsis;
}

.arrow {
  color: var(--hint-text);
}

.to {
  color: var(--spec-ok);
  max-width: 220px;
  overflow: hidden;
  text-overflow: ellipsis;
}

.fill {
  flex: 1;
}
</style>
