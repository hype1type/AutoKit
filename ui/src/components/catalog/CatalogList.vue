<script setup lang="ts">
/**
 * 目录左栏的清单（方案 B 的窄清单，272px）：筛选胶囊 + 两行式行。
 *
 * 第一行：勾选框（= 加入 / 移出选型夹）+ 编号 + 三个挂图圆点；
 * 第二行：品名（放不下省略）。
 *
 * 纯展示 + 转发：勾选、选中、双击看大图、右键菜单都 emit 回 `CatalogView`，
 * 它才知道该改哪份状态（选型夹在 `useCatalogPick` 里，选中在视图里）。
 * 行上那三个小圆点是三个槽位的挂图标记，顺序跟 `slotNames` 一致。
 */
import type { CatalogRow } from '../../api/catalog'
import type { CatalogFilter } from '../../ui/catalogPick'

withDefaults(defineProps<{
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
  /** Android 没有独立大图窗口：false 时双击不再触发「看大图」。 */
  allowPreview?: boolean
}>(), { allowPreview: true })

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
  <div class="list-pane">
    <div class="b-ltop">
      <div class="seg">
        <button
          type="button"
          :class="{ on: filter === 'all' }"
          @click="emit('update:filter', 'all')"
        >
          全部<i>{{ total }}</i>
        </button>
        <button
          type="button"
          :class="{ on: filter === 'missing' }"
          @click="emit('update:filter', 'missing')"
        >
          缺图<i>{{ missing }}</i>
        </button>
        <button
          type="button"
          :class="{ on: filter === 'picked' }"
          @click="emit('update:filter', 'picked')"
        >
          选型<i>{{ pickedCount }}</i>
        </button>
      </div>
    </div>

    <div class="list scroll" @click="emit('blank')">
      <div
        v-for="row in rows"
        :key="row.code"
        class="row"
        :class="{ active: row.code === active, picked: pickedCodes.has(row.code) }"
        :data-code="row.code"
        :title="`${row.code} ${row.name}`"
        @click="emit('select', row.code)"
        @dblclick="allowPreview !== false && emit('preview')"
        @contextmenu.prevent="emit('menu', row, $event)"
      >
        <span
          class="c-check"
          :class="{ on: pickedCodes.has(row.code) }"
          role="checkbox"
          :aria-checked="pickedCodes.has(row.code)"
          title="加入 / 移出选型"
          @click.stop="emit('toggle-pick', row.code)"
        >
          <input type="checkbox" :checked="pickedCodes.has(row.code)" tabindex="-1" />
          <svg v-if="pickedCodes.has(row.code)" class="tick" viewBox="0 0 12 12" aria-hidden="true">
            <path
              d="M2.4 6.2 5 8.7 9.6 3.6"
              fill="none"
              stroke="currentColor"
              stroke-width="1.8"
              stroke-linecap="round"
              stroke-linejoin="round"
            />
          </svg>
        </span>
        <div class="b-main">
          <div class="b-l1">
            <span class="code mono">{{ row.code }}</span>
            <span class="fill" />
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
          <div class="b-l2">{{ row.name }}</div>
        </div>
      </div>
      <el-empty v-if="rows.length === 0" description="没有符合筛选的编号" :image-size="60" />
    </div>
  </div>
</template>

<style scoped>
.list-pane {
  flex: 1;
  min-height: 0;
  min-width: 0;
  display: flex;
  flex-direction: column;
}

.b-ltop {
  flex: none;
  display: flex;
  align-items: center;
  padding: 10px 10px 6px;
}

/* 筛选胶囊：全部 / 缺图 / 选型 */
.seg {
  display: inline-flex;
  flex: none;
  padding: 2px;
  gap: 2px;
  border-radius: var(--radius-control);
  background: var(--color-surface-muted);
}

.seg button {
  height: 24px;
  padding: 0 9px;
  display: inline-flex;
  align-items: center;
  gap: 5px;
  border: 0;
  border-radius: var(--radius-control);
  background: none;
  font-size: var(--font-size-sm);
  color: var(--color-text-muted);
  white-space: nowrap;
  cursor: pointer;
}

.seg button i {
  font-style: normal;
  font-family: var(--font-mono);
  font-size: var(--font-size-2xs);
  opacity: 0.75;
}

.seg button:hover {
  color: var(--color-text);
}

.seg button.on {
  background: var(--color-surface);
  color: var(--color-accent-deep);
  font-weight: var(--font-weight-semibold);
  box-shadow: var(--shadow-sm);
}

.seg button.on i {
  opacity: 0.9;
  color: var(--color-accent);
}

.list {
  flex: 1;
  min-height: 0;
  overflow: auto;
  padding: 2px 0 8px;
}

.row {
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 6px 10px 6px 9px;
  margin: 1px 6px;
  border-radius: var(--radius-control);
  cursor: default;
  min-width: 0;
}

.row:hover {
  background: var(--row-hover);
}

.row.active {
  background: var(--color-accent-soft-subtle);
  box-shadow: inset 2px 0 0 var(--color-accent);
}

.b-main {
  flex: 1;
  min-width: 0;
  display: flex;
  flex-direction: column;
  gap: 2px;
}

.b-l1 {
  display: flex;
  align-items: center;
  gap: 6px;
  min-width: 0;
}

.code {
  font-size: var(--font-size-md);
  font-weight: var(--font-weight-semibold);
  color: var(--color-text);
  white-space: nowrap;
}

.row.active .code {
  color: var(--color-accent-deep);
}

.b-l2 {
  font-size: var(--font-size-sm);
  color: var(--color-text-muted);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}

.row.active .b-l2 {
  color: var(--color-text-secondary);
}

/* 行首勾选框 = 选型夹；真 checkbox 透明盖在上面，键盘和测试都能点到 */
.c-check {
  position: relative;
  flex: none;
  width: 15px;
  height: 15px;
  display: inline-grid;
  place-items: center;
  border: 1.3px solid var(--color-border-strong);
  border-radius: var(--radius-micro);
  background: var(--color-surface);
  color: var(--color-text-on-accent);
  cursor: pointer;
  transition:
    background-color 0.1s linear,
    border-color 0.1s linear;
}

.c-check:hover {
  border-color: var(--color-accent);
}

.c-check.on {
  background: var(--color-accent);
  border-color: var(--color-accent);
}

.c-check input {
  position: absolute;
  inset: 0;
  width: 100%;
  height: 100%;
  margin: 0;
  padding: 0;
  opacity: 0;
  cursor: pointer;
}

.tick {
  width: 10px;
  height: 10px;
  pointer-events: none;
}

.c-dots {
  flex: none;
  display: inline-flex;
  gap: 4px;
  align-items: center;
  justify-content: flex-end;
}

.dot {
  width: 6px;
  height: 6px;
  border-radius: 50%;
  background: var(--color-border);
  display: inline-block;
}

.dot.on {
  background: var(--color-success);
}

.fill {
  flex: 1;
}
</style>