<script setup lang="ts">
/**
 * 目录左栏的清单：筛子（全部 / 缺图 / 选型）、表头、行。
 *
 * 纯展示 + 转发：勾选、选中、双击看大图、右键菜单都 emit 回 `CatalogView`，
 * 它才知道该改哪份状态（选型夹在 `useCatalogPick` 里，选中在视图里）。
 * 行上那三个小圆点是三个槽位的挂图标记，顺序跟 `slotNames` 一致。
 *
 * 注意：这个文件以前有一版「自己管筛子、自己算计数」的旧实现，但从来没被视图引用过；
 * 现在换成与 `CatalogView` 真正配套的这版，筛选规则统一在 `ui/catalogPick.ts`。
 */
import type { CatalogRow } from '../../api/catalog'
import type { CatalogFilter } from '../../ui/catalogPick'

defineProps<{
  /** 已经筛过的行（筛选规则在 `ui/catalogPick.ts`，这里不再判断一次）。 */
  rows: CatalogRow[]
  /** 未筛选的总条数 / 缺图条数 / 选型夹条数：只看数字，不看内容。 */
  total: number
  missing: number
  pickedCount: number
  filter: CatalogFilter
  slotNames: string[]
  active: string
  pickedCodes: ReadonlySet<string>
}>()

const emit = defineEmits<{
  (e: 'update:filter', value: CatalogFilter): void
  (e: 'select', code: string): void
  (e: 'toggle-pick', code: string): void
  (e: 'preview'): void
  (e: 'menu', row: CatalogRow, event: MouseEvent): void
  /** 点了列表的空白处：父组件顺手把右键菜单关掉。 */
  (e: 'blank'): void
}>()
</script>

<template>
  <div class="chips">
    <el-radio-group
      :model-value="filter"
      size="small"
      @update:model-value="
        (value: string | number | boolean | undefined) => emit('update:filter', value as CatalogFilter)
      "
    >
      <el-radio-button value="all">全部 {{ total }}</el-radio-button>
      <el-radio-button value="missing">缺图 {{ missing }}</el-radio-button>
      <el-radio-button value="picked">选型 {{ pickedCount }}</el-radio-button>
    </el-radio-group>
    <span class="fill" />
  </div>

  <div class="head">
    <span class="c-check" />
    <span class="c-code">编号</span>
    <span class="c-name">产品名称</span>
    <span class="c-dots">挂图</span>
  </div>

  <div class="list scroll" @click="emit('blank')">
    <div
      v-for="row in rows"
      :key="row.code"
      class="row"
      :class="{ active: row.code === active, picked: pickedCodes.has(row.code) }"
      :data-code="row.code"
      @click="emit('select', row.code)"
      @dblclick="emit('preview')"
      @contextmenu.prevent="emit('menu', row, $event)"
    >
      <span class="c-check" @click.stop="emit('toggle-pick', row.code)">
        <input type="checkbox" :checked="pickedCodes.has(row.code)" />
      </span>
      <span class="c-code mono">{{ row.code }}</span>
      <span class="c-name">{{ row.name }}</span>
      <span class="c-dots">
        <i
          v-for="(slot, i) in slotNames"
          :key="slot"
          class="dot"
          :class="{ on: row.slots[i] }"
          :title="`${slot}：${row.slots[i] ? '已挂图' : '缺图'}`"
        />
      </span>
    </div>
    <el-empty v-if="rows.length === 0" description="没有符合筛选的编号" :image-size="60" />
  </div>
</template>

<style scoped>
.chips {
  flex: none;
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 5px 8px;
  border-bottom: 1px solid var(--border);
  background: var(--toolbar-bg);
}

.chips :deep(.el-radio-group) {
  flex-wrap: nowrap;
}

.chips :deep(.el-radio-button__inner) {
  padding: 4px 10px;
}

.head,
.row {
  display: flex;
  align-items: center;
  gap: 6px;
  padding: 0 8px;
  font-size: 12px;
}

.head {
  flex: none;
  height: 24px;
  color: var(--muted);
  font-size: 11px;
  border-bottom: 1px solid var(--border);
}

.list {
  flex: 1;
  min-height: 0;
  overflow: auto;
  padding-bottom: 8px;
}

.row {
  height: 25px;
  cursor: default;
}

.row:hover {
  background: var(--row-hover);
}

.row.active {
  background: var(--accent-soft);
}

.row.picked .c-code {
  color: var(--spec-ok);
}

.c-check {
  width: 16px;
  flex: none;
  display: flex;
  align-items: center;
}

.c-check input {
  width: 12px;
  height: 12px;
  margin: 0;
  padding: 0;
  cursor: pointer;
}

.c-code {
  width: 64px;
  flex: none;
  color: var(--accent-deep);
  font-weight: 600;
}

.c-name {
  flex: 1;
  overflow: hidden;
  white-space: nowrap;
  text-overflow: ellipsis;
}

.c-dots {
  width: 46px;
  flex: none;
  display: flex;
  gap: 4px;
  align-items: center;
  justify-content: flex-end;
}

.dot {
  width: 6px;
  height: 6px;
  border-radius: 50%;
  background: var(--border);
  display: inline-block;
}

.dot.on {
  background: var(--spec-ok);
}

.fill {
  flex: 1;
}
</style>
