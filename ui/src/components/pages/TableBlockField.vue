<script setup lang="ts">
/**
 * 「表格」块：一条记录里的一张表（导线表 / 接插件表 / 设备表…）。
 *
 * 复用 `EntryTable.vue` —— 行编辑、列定义弹窗、CSV 导入、右键菜单、排序筛选
 * 全都在那边，这里只负责把「值」的形状（`{列, 行}`）接到它身上，所以它多了一个
 * `blockValue` 参数：给了就不碰页面那张共用的表。
 *
 * 列定义跟着值走（不是跟着模板走）：一个模板里可以有好几张表，各自的列不一样。
 * 模板里用块的 `选项` 预填列名 —— 「这张表该有哪几列」在模板里定一次，
 * 新建条目时不用每次自己敲。
 */
import { computed, onMounted, ref, watch } from 'vue'
import { Download } from '@element-plus/icons-vue'
import { save as saveDialogFn } from '@tauri-apps/plugin-dialog'

import type { BlockDef, BlockTableValue, ColumnDef, Entry } from '../../api/pages'
import { writeTextFile } from '../../api/system'
import { toCsv } from '../../ui/csvImport'
import { toastError, toastOk } from '../../ui/feedback'
import EntryTable from './EntryTable.vue'

const props = defineProps<{
  block: BlockDef
  /** 值：`{列, 行}`。空 = 这一条还没建表。 */
  modelValue?: BlockTableValue | null
  readonly: boolean
  pageName: string
  /** 写回整值（结构变了才用：建表 / 清空）。单元格改动由 EntryTable 原地改。 */
  onChange: (value: BlockTableValue) => void
  /** 表里的内容被改过（父组件标脏）。 */
  onDirty: () => void
}>()

/** 表格块模式不用草稿，但 `EntryTable` 的必填参数还是要一个 —— 不会有人读写它。 */
const stub: Entry = { id: '', 标题: '', 块: {}, 更新时间: '' }

/** 模板给的初始列（用 `选项` 写列名）。一列都没有就给三列空位，让人直接改名。 */
function initialColumns(): ColumnDef[] {
  const names = (props.block.选项 ?? []).map((name) => name.trim()).filter(Boolean)
  const keys = names.length > 0 ? names : ['列1', '列2', '列3']
  return keys.map((key) => ({
    键: key,
    表头: [],
    单位: '',
    类型: '',
    对齐: '',
    宽度: 0
  }))
}

/**
 * 还没存进条目的那张表。
 *
 * 为什么不是「一进编辑态就写回条目」：切到编辑态只是看一眼，用户什么都没改，
 * 条目就被标脏、列1/列2/列3 被写进文件 —— 每次只是想看看就会弹「保存吗」。
 * 所以先放在本地，**第一次真的动它**（行 / 列 / 单元格）才写回去。
 */
const local = ref<BlockTableValue | null>(null)

/** 现在这张表用哪份值：已存的优先，其次本地草表。 */
const value = computed(() => props.modelValue ?? local.value)

/** 建一张空表（只在编辑态；查看态不给建）。 */
function ensureTable() {
  if (props.readonly || value.value) return
  local.value = { 列: initialColumns(), 行: [] }
}

/**
 * 第一次进编辑态就把表建出来。
 *
 * **要 watch，不能只在 onMounted 建**：`EntryForm` 在「查看 ↔ 编辑」之间切换时
 * 不重新挂载，`onMounted` 只跑第一次。用 onMounted 的话，从查看态进来永远等不到
 * 建表那一步 —— 界面上只剩一句「这张表还没建」，怎么点都没反应。
 */
onMounted(ensureTable)
watch(
  () => props.readonly,
  () => ensureTable()
)

/** 表被动过：先把本地草表落进条目，再让父组件标脏。 */
function onTableDirty() {
  if (local.value && !props.modelValue) props.onChange(local.value)
  props.onDirty()
}

/**
 * 导出这张表为 CSV（给 WPS 打开）。
 *
 * 表格交给 WPS 管的话，光有「导进来」是不够的 —— 系统里改过的行也得能拿回去。
 * CSV 是两边都认的中间格式，不需要新依赖。
 */
async function exportCsv() {
  const table = value.value
  if (!table) return
  const name = (props.block.显示名 || props.block.键).replace(/[\\/:*?"<>|]/g, '')
  try {
    const path = await saveDialogFn({
      defaultPath: `${name}.csv`,
      filters: [{ name: 'CSV', extensions: ['csv'] }]
    })
    if (!path) return
    await writeTextFile(path, toCsv(table.列 ?? [], table.行 ?? []))
    toastOk(`已导出：${path}`)
  } catch (err) {
    toastError(err, '导出 CSV 失败')
  }
}

/** 排序 / 筛选 / 列显隐的偏好按「页 + 块」分开存，别和页面上那张表串了。 */
const viewKey = computed(() => `${props.pageName}#${props.block.键}`)
</script>

<template>
  <div class="table-block">
    <div v-if="value && (value.行?.length ?? 0) > 0" class="tools">
      <el-button size="small" text :icon="Download" title="存成 CSV，可直接用 WPS 打开" @click="exportCsv">
        导出 CSV
      </el-button>
    </div>
    <EntryTable
      v-if="value"
      :draft="stub"
      :columns="value.列 ?? []"
      :mode="readonly ? 'view' : 'edit'"
      key-column=""
      :col-width="120"
      :row-height="28"
      align="左"
      :show-borders="true"
      :auto-width="true"
      :widths="[]"
      :merge-by-value="false"
      :open-columns="true"
      :page-name="viewKey"
      :block-value="value"
      embedded
      @dirty="onTableDirty()"
    />
    <div v-else-if="readonly" class="value">—</div>
    <div v-else class="empty">
      <span>这张表还没有列。</span>
      <el-button size="small" @click="ensureTable">建表</el-button>
    </div>
  </div>
</template>

<style scoped>
.table-block {
  border: 1px solid var(--border);
  border-radius: var(--radius-panel);
  padding: 6px 8px;
  overflow-x: auto;
}

.value {
  font-size: var(--font-size-md);
  color: var(--muted);
}

.tools {
  display: flex;
  justify-content: flex-end;
  margin-bottom: 2px;
}

.empty {
  font-size: var(--font-size-sm);
  color: var(--hint-text);
  padding: 6px 2px;
}
</style>
