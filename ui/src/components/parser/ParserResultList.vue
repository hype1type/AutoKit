<!--
  标准件解析 · 中间栏：筛选 / 搜索 / 本批操作 / 结果列表。

  一条只留「标记圈 / 编号 / 品种名称 / 状态标签」—— 完整的解析字段在右边
  `ParserInspector.vue` 里看（选中哪条看哪条）。这一层只画 + emit，不改任何数据。
-->
<script setup lang="ts">
import { computed } from 'vue'
import { Download } from '@element-plus/icons-vue'

import type { RecordCounts, RecordFilter } from '../../api/parser'
import type { TableRow } from '../../ui/parserTable'

const FILTERS: { id: RecordFilter; label: string }[] = [
  { id: 'all', label: '全部' },
  { id: 'dup', label: '重复' },
  { id: 'warn', label: '告警' },
  { id: 'error', label: '错误' },
  { id: 'unmarked', label: '未录入' },
  { id: 'marked', label: '已录入' }
]

const props = defineProps<{
  rows: TableRow[]
  counts: RecordCounts
  filter: RecordFilter
  keyword: string
  summary: string
  /** 手里有没有一批结果（没有 = 还没解析过，看全部也没东西）。 */
  hasBatch: boolean
  fastMode: boolean
  fastText: string
  /** 选中行的 `record.index`（不是数组下标：筛选后下标会变，index 不变）。 */
  selectedKey: number | null
  /** 已配置的导出项个数；0 = 默认（输出字段 + 录入状态）。 */
  exportPicked: number
}>()

const emit = defineEmits<{
  (e: 'filter', id: RecordFilter): void
  (e: 'keyword', value: string): void
  (e: 'select', row: TableRow): void
  (e: 'mark', row: TableRow): void
  (e: 'catalog', row: TableRow): void
  (e: 'reset'): void
  (e: 'mark-all'): void
  (e: 'undo'): void
  (e: 'clear-marks'): void
  (e: 'export-items'): void
  (e: 'export', command: string): void
}>()

const hasRows = computed(() => props.rows.length > 0)
const query = computed(() => props.keyword.trim())

function onKeyword(event: Event) {
  emit('keyword', (event.target as HTMLInputElement).value)
}

/** 悬停名称列时给全名 + 备注（备注本身会被省略号截掉）。 */
function nameTitle(row: TableRow): string {
  return row.remark ? `${row.name} · ${row.remark}` : row.name
}

/**
 * 结果行的右键：桌面鼠标右键去标准件目录。
 * Android 长按在可选文本上时留给系统文本选择 / 复制，不再抢成目录右键菜单。
 */
function onRowContextMenu(event: MouseEvent, row: TableRow) {
  const target = event.target as Element | null
  const onText = target?.closest('.selectable') !== null && target !== null
  // 已经选中文本时右键：留给系统复制菜单（桌面）或文本选择菜单（Android）。
  if (onText && (window.getSelection()?.toString() ?? '') !== '') return
  if (onText && document.documentElement.classList.contains('is-android')) return
  event.preventDefault()
  event.stopPropagation()
  emit('catalog', row)
}

/** 标记圈的悬停提示：和演示稿同一套说法。 */
function dotTitle(row: TableRow): string {
  if (row.isError) return '错误记录不能标记为已录入'
  if (row.mark === 'on') return '点一下取消「已录入」'
  if (row.mark === 'hist') return '历史已录 · 点一下标记为已录入'
  return '点一下标记为「已录入」'
}
</script>

<template>
  <div class="c-res">
    <div class="c-head">
      <div class="row">
        <div class="fseg">
          <button
            v-for="item in FILTERS"
            :key="item.id"
            type="button"
            class="fbtn"
            :class="{ on: filter === item.id }"
            @click="emit('filter', item.id)"
          >
            {{ item.label }}<span class="n" :class="{ zero: counts[item.id] === 0 }">{{
              counts[item.id]
            }}</span>
          </button>
        </div>
      </div>
      <div class="row">
        <label class="s-box">
          <svg viewBox="0 0 16 16" aria-hidden="true">
            <circle cx="7" cy="7" r="4.1" fill="none" stroke="currentColor" stroke-width="1.4" />
            <path d="m10.2 10.2 3 3" stroke="currentColor" stroke-width="1.4" stroke-linecap="round" />
          </svg>
          <input
            class="search-inp"
            type="text"
            :value="keyword"
            placeholder="搜编号 / 名称 / 规格（空格=且，逗号=或）"
            spellcheck="false"
            autocomplete="off"
            @input="onKeyword"
          />
          <button
            v-if="keyword"
            type="button"
            class="s-clear"
            title="清空搜索"
            @click="emit('keyword', '')"
          >
            ×
          </button>
        </label>
      </div>
      <div class="c-sum selectable">{{ summary }}</div>
    </div>

    <!-- 本批操作：演示稿里这一条就在筛选下面，窄一些的按钮正好一行放下 -->
    <div class="res-act">
      <el-button text size="small" :disabled="!hasBatch" @click="emit('mark-all')">全部标记</el-button>
      <el-button text size="small" :disabled="!hasBatch" @click="emit('undo')">撤销</el-button>
      <el-button text size="small" :disabled="!hasBatch" @click="emit('clear-marks')">清除标记</el-button>
      <span class="fill" />
      <el-button size="small" :disabled="!hasBatch" @click="emit('export-items')">
        导出项{{ exportPicked ? `（${exportPicked}）` : '' }}
      </el-button>
      <el-dropdown trigger="click" :disabled="!hasBatch" @command="(cmd: string) => emit('export', cmd)">
        <el-button size="small" :icon="Download" :disabled="!hasBatch">导出<span class="caret">▾</span></el-button>
        <template #dropdown>
          <el-dropdown-menu>
            <el-dropdown-item command="txt">导出 TXT</el-dropdown-item>
            <el-dropdown-item command="csv">导出 CSV</el-dropdown-item>
            <el-dropdown-item command="xlsx">导出 Excel</el-dropdown-item>
            <el-dropdown-item command="copy" divided>复制到剪贴板</el-dropdown-item>
          </el-dropdown-menu>
        </template>
      </el-dropdown>
    </div>

    <pre v-if="fastMode" class="fast mono selectable">{{ fastText }}</pre>
    <div v-else-if="hasRows" class="c-rows">
      <div
        v-for="(row, i) in rows"
        :key="row.key"
        class="crow"
        :class="{ on: row.index === selectedKey, marked: row.mark !== '' }"
        :data-index="i"
        title="选中这条；右键去标准件目录"
        @click="emit('select', row)"
        @contextmenu="onRowContextMenu($event, row)"
      >
        <button type="button" class="dot-btn" :title="dotTitle(row)" @click.stop="emit('mark', row)">
          <span class="dot" :class="row.mark" />
        </button>
        <span class="cr-code selectable" :title="row.code">{{ row.code }}</span>
        <span class="cr-name selectable" :title="nameTitle(row)">
          <span class="nm-t" :class="{ err: row.isError }">{{ row.name }}</span>
          <span v-if="row.remark" class="nm-rm">· {{ row.remark }}</span>
        </span>
        <span v-if="row.tag" class="tag" :class="row.tag.cls">{{ row.tag.text }}</span>
      </div>
    </div>
    <div v-else class="c-empty">
      <span class="e-ico">
        <svg v-if="hasBatch" viewBox="0 0 16 16" aria-hidden="true">
          <circle cx="7" cy="7" r="4.1" fill="none" stroke="currentColor" stroke-width="1.5" />
          <path d="m10.2 10.2 3 3" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" />
        </svg>
        <svg v-else viewBox="0 0 16 16" aria-hidden="true">
          <path
            d="m4.5 5 3 3-3 3M9 11h3"
            fill="none"
            stroke="currentColor"
            stroke-width="1.5"
            stroke-linecap="round"
            stroke-linejoin="round"
          />
        </svg>
      </span>
      <b>{{ hasBatch ? (query ? `没有匹配「${query}」的记录` : '当前筛选下没有记录') : '还没有解析结果' }}</b>
      <span>{{
        hasBatch
          ? query
            ? '换个关键词，或者看全部'
            : '换一个筛选条件试试'
          : '把编号粘到输入栏，点「解析」（Ctrl+Enter）'
      }}</span>
      <el-button v-if="hasBatch" size="small" @click="emit('reset')">
        {{ query ? '清空搜索并看全部' : '看全部' }}
      </el-button>
    </div>
  </div>
</template>

<style scoped src="./parserMarks.css"></style>
<style scoped>
.c-res {
  flex: 1;
  min-width: 0;
  min-height: 0;
  display: flex;
  flex-direction: column;
  background: var(--color-surface);
}

.c-head {
  flex: none;
  display: flex;
  flex-direction: column;
  gap: 6px;
  padding: 8px 10px 7px;
  background: var(--color-surface-subtle);
  border-bottom: 1px solid var(--color-border-subtle);
}

.c-head .row {
  display: flex;
  align-items: center;
  gap: 6px;
  min-width: 0;
}

/* 筛选胶囊组 */
.fseg {
  display: inline-flex;
  align-items: center;
  gap: 2px;
  padding: 2px;
  border-radius: var(--radius-control);
  background: var(--color-surface-muted);
  flex-wrap: wrap;
  max-width: 100%;
}

.fbtn {
  display: inline-flex;
  align-items: center;
  gap: 4px;
  height: 23px;
  padding: 0 8px;
  border: 0;
  border-radius: var(--radius-control);
  background: transparent;
  font: inherit;
  font-size: var(--font-size-sm);
  color: var(--color-text-muted);
  cursor: pointer;
  white-space: nowrap;
  transition:
    color var(--transition-fast),
    background var(--transition-fast);
}

.fbtn:hover {
  color: var(--color-text);
}

/* 计数徽标：0 的淡显但位置不动，免得按钮左右跳 */
.fbtn .n {
  min-width: 16px;
  padding: 0 4px;
  height: 15px;
  line-height: 15px;
  text-align: center;
  border-radius: var(--radius-control);
  background: var(--color-surface);
  font-size: var(--font-size-2xs);
  color: var(--color-text-muted);
  font-variant-numeric: tabular-nums;
}

.fbtn .n.zero {
  opacity: 0.45;
}

.fbtn.on {
  background: var(--color-surface);
  color: var(--color-accent-soft-fg);
  font-weight: var(--font-weight-semibold);
  box-shadow: var(--shadow-sm);
}

.fbtn.on .n {
  background: var(--color-accent-soft);
  color: var(--color-accent-soft-fg);
}

/* 搜索框 */
.s-box {
  display: flex;
  align-items: center;
  gap: 5px;
  width: 100%;
  height: 28px;
  padding: 0 4px 0 8px;
  border: 1px solid var(--color-border);
  border-radius: var(--radius-control);
  background: var(--color-surface);
  color: var(--color-text-faint);
  transition:
    border-color var(--transition-fast),
    box-shadow var(--transition-fast);
}

.s-box:focus-within {
  border-color: var(--color-accent);
  box-shadow: 0 0 0 3px var(--color-accent-soft);
}

.s-box svg {
  width: 13px;
  height: 13px;
  flex: none;
}

.s-box input {
  flex: 1;
  min-width: 0;
  border: 0;
  outline: 0;
  background: transparent;
  font-size: var(--font-size-sm);
  color: var(--color-text);
}

.s-box input::placeholder {
  color: var(--color-text-placeholder);
}

.s-clear {
  flex: none;
  width: 18px;
  height: 18px;
  padding: 0;
  display: grid;
  place-items: center;
  border: 0;
  border-radius: var(--radius-control);
  background: transparent;
  color: var(--color-text-faint);
  font-size: var(--font-size-lg);
  line-height: 1;
  cursor: pointer;
}

.s-clear:hover {
  background: var(--color-surface-muted);
  color: var(--color-text);
}

.c-sum {
  font-size: var(--font-size-xs);
  color: var(--color-text-faint);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
  font-variant-numeric: tabular-nums;
}

/* 本批操作条：el-button 自带 12px 的相邻间距，这里收成 2px 才放得进中栏 */
.res-act {
  flex: none;
  display: flex;
  align-items: center;
  gap: 2px;
  padding: 4px 8px;
  background: var(--color-surface);
  border-bottom: 1px solid var(--color-border-subtle);
}

.res-act :deep(.el-button) {
  margin-left: 0;
  height: 24px;
  padding: 0 6px;
  font-size: var(--font-size-sm);
  color: var(--color-text-secondary);
}

.res-act :deep(.el-button.is-text:not(.is-disabled):hover) {
  background: var(--color-surface-hover);
  color: var(--color-text);
}

.res-act :deep(.el-button + .el-button) {
  margin-left: 0;
}

.res-act .caret {
  margin-left: 3px;
  font-size: 9px;
  opacity: 0.75;
}

.c-rows {
  flex: 1;
  min-height: 0;
  overflow: auto;
}

.crow {
  position: relative;
  display: grid;
  grid-template-columns: 22px 98px minmax(0, 1fr) auto;
  gap: 7px;
  align-items: center;
  height: 36px;
  padding: 0 12px 0 10px;
  border-bottom: 1px solid var(--color-border-lighter);
  cursor: pointer;
  font-size: var(--font-size-sm);
  color: var(--color-text);
  transition: background var(--transition-fast);
}

.crow:hover {
  background: var(--color-row-hover);
}

.crow.on {
  background: var(--color-accent-soft-subtle);
  box-shadow: inset 2px 0 0 var(--color-accent);
}

.crow.marked .cr-code,
.crow.marked .cr-name {
  color: var(--color-text-muted);
}

.crow.on .cr-code {
  color: var(--color-accent-soft-fg);
}

.cr-code {
  font-family: var(--font-mono);
  font-weight: var(--font-weight-semibold);
  font-size: var(--font-size-sm);
  color: var(--color-accent-soft-fg);
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.cr-name {
  display: flex;
  gap: 6px;
  min-width: 0;
  overflow: hidden;
  white-space: nowrap;
  color: var(--color-text);
}

/* 名称和备注都截断，但备注先让位：它是补充信息 */
.cr-name .nm-t {
  flex: 0 1 auto;
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.cr-name .nm-t.err {
  color: var(--card-error);
}

.cr-name .nm-rm {
  flex: 0 3 auto;
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  font-size: var(--font-size-sm);
  color: var(--color-text-faint);
}

/* 空态 */
.c-empty {
  flex: 1;
  min-height: 190px;
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  gap: 5px;
  padding: 30px 16px;
  text-align: center;
  font-size: var(--font-size-sm);
  color: var(--color-text-muted);
}

.c-empty .e-ico {
  width: 42px;
  height: 42px;
  border-radius: var(--radius-panel);
  display: grid;
  place-items: center;
  background: var(--color-surface-muted);
  color: var(--color-text-faint);
  margin-bottom: 5px;
}

.c-empty .e-ico svg {
  width: 20px;
  height: 20px;
}

.c-empty b {
  font-size: var(--font-size-md);
  font-weight: var(--font-weight-semibold);
  color: var(--color-text-secondary);
}

.c-empty :deep(.el-button) {
  margin-top: 7px;
}

.fast {
  flex: 1;
  margin: 0;
  padding: 10px;
  overflow: auto;
  font-family: var(--font-mono);
  font-size: var(--font-size-sm);
  line-height: 1.55;
  white-space: pre-wrap;
  word-break: break-all;
}
</style>