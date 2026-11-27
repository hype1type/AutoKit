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
import { computed, onMounted } from 'vue'

import type { BlockDef, BlockTableValue, ColumnDef, Entry } from '../../api/pages'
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

const ready = computed(() => !!props.modelValue)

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

/** 第一次进编辑态就把值建出来：不然「＋行」无处可写（表格块的值是自包含的）。 */
onMounted(() => {
  if (!props.readonly && !props.modelValue) {
    props.onChange({ 列: initialColumns(), 行: [] })
  }
})

/** 排序 / 筛选 / 列显隐的偏好按「页 + 块」分开存，别和页面上那张表串了。 */
const viewKey = computed(() => `${props.pageName}#${props.block.键}`)
</script>

<template>
  <div class="table-block">
    <EntryTable
      v-if="ready && modelValue"
      :draft="stub"
      :columns="modelValue.列 ?? []"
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
      :block-value="modelValue"
      embedded
      @dirty="onDirty()"
    />
    <div v-else-if="readonly" class="value">—</div>
    <div v-else class="empty">这张表还没建，点「编辑」后会自动出现列</div>
  </div>
</template>

<style scoped>
.table-block {
  border: 1px solid var(--border);
  border-radius: 4px;
  padding: 6px 8px;
  overflow-x: auto;
}

.value {
  font-size: 13px;
  color: var(--muted);
}

.empty {
  font-size: 12px;
  color: var(--hint-text);
  padding: 6px 2px;
}
</style>
