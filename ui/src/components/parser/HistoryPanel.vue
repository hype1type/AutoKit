<script setup lang="ts">
/**
 * 历史库面板（旧版 tools/parser 的「历史库」弹层）。
 *
 * 查重就是拿这个库比对：一个编号出现过几次、第一次 / 最近一次是什么时候。
 * 编辑（删一条 / 清空）会立刻影响下次解析的「是否重复」结论。
 */
import { computed, ref, watch } from 'vue'
import { Delete, Refresh } from '@element-plus/icons-vue'

import {
  clearHistory,
  parserHistory,
  removeHistory,
  type HistoryRow
} from '../../api/parser'
import { confirmAction, toastError, toastOk } from '../../ui/feedback'
import { matchesQuery, parseQuery } from '../../ui/query'

const props = defineProps<{ modelValue: boolean }>()
const emit = defineEmits<{
  (e: 'update:modelValue', value: boolean): void
  (e: 'updated'): void
}>()

const visible = computed({
  get: () => props.modelValue,
  set: (value: boolean) => emit('update:modelValue', value)
})

const rows = ref<HistoryRow[]>([])
const keyword = ref('')
const loading = ref(false)

const shown = computed(() => {
  // 空格 = 且，中文逗号 = 或（和目录/全库搜索同一套规则）
  const query = parseQuery(keyword.value)
  if (query.length === 0) return rows.value
  return rows.value.filter((row) => matchesQuery(`${row.code} ${row.first}`, query))
})

async function reload() {
  loading.value = true
  try {
    rows.value = await parserHistory()
  } catch (err) {
    toastError(err, '读取历史库失败')
  } finally {
    loading.value = false
  }
}

async function remove(row: HistoryRow) {
  try {
    await removeHistory(row.code)
    await reload()
    emit('updated')
    toastOk(`已从历史库删掉「${row.code}」`)
  } catch (err) {
    toastError(err, '删除失败')
  }
}

async function clearAll() {
  const ok = await confirmAction(`清空全部 ${rows.value.length} 条历史记录？\n（清空后查重就从头开始）`, {
    title: '清空历史库',
    danger: true,
    confirmText: '清空'
  })
  if (!ok) return
  try {
    await clearHistory()
    await reload()
    emit('updated')
    toastOk('历史库已清空')
  } catch (err) {
    toastError(err, '清空失败')
  }
}

watch(visible, (open) => {
  if (open) void reload()
})
</script>

<template>
  <el-dialog v-model="visible" title="历史库（查重依据）" width="620px" align-center append-to-body>
    <div class="bar">
      <el-input
        v-model="keyword"
        size="small"
        placeholder="搜编号 / 名称（空格=且，中文逗号=或）"
        clearable
        style="width: 260px"
      />
      <span class="hint">共 {{ rows.length }} 条</span>
      <span class="fill" />
      <el-button size="small" :icon="Refresh" :loading="loading" @click="reload">刷新</el-button>
      <el-button size="small" :icon="Delete" :disabled="rows.length === 0" @click="clearAll">
        清空
      </el-button>
    </div>

    <div class="list scroll">
      <div class="tr head">
        <span class="code">编号</span>
        <span class="num">次数</span>
        <span class="time">第一次</span>
        <span class="time">最近一次</span>
        <span class="op" />
      </div>
      <div v-for="row in shown" :key="row.code" class="tr">
        <span class="code mono">{{ row.code }}</span>
        <span class="num">{{ row.count }}</span>
        <span class="time hint">{{ row.first }}</span>
        <span class="time hint">{{ row.last }}</span>
        <span class="op">
          <el-button size="small" text :icon="Delete" @click="remove(row)" />
        </span>
      </div>
      <el-empty v-if="shown.length === 0" description="历史库是空的" :image-size="60" />
    </div>

    <template #footer>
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

.list {
  max-height: 52vh;
  overflow: auto;
  border: 1px solid var(--border);
  border-radius: var(--radius-sm);
}

.tr {
  display: grid;
  grid-template-columns: 120px 60px 170px 170px 40px;
  align-items: center;
  gap: 8px;
  padding: 3px 10px;
  font-size: var(--font-size-md);
  border-bottom: 1px solid var(--border-lighter, var(--border));
}

.tr:nth-child(even) {
  background: var(--sheet-bg);
}

.tr.head {
  position: sticky;
  top: 0;
  background: var(--toolbar-bg);
  font-size: var(--font-size-xs);
  color: var(--muted);
  z-index: 1;
}

.code {
  font-weight: var(--font-weight-semibold);
  color: var(--accent-deep);
}

.num {
  text-align: right;
  padding-right: 8px;
}

.time {
  font-size: var(--font-size-sm);
}

.op {
  display: flex;
  justify-content: flex-end;
}

.fill {
  flex: 1;
}
</style>
