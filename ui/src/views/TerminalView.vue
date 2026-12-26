<script setup lang="ts">
/**
 * 端子查询（方案 B「三栏索引」）：按公司（代号表）查一个端子代号是什么意思。
 *
 * 为什么单独一页：画图时最常问的两句话是「`15a` 是什么」和「常电是几号」——
 * 这两句都要在**不打开任何线束**的时候查得到。放进线束详情就得先有项目、
 * 先选一条线束，查一个代号走五步，人就不查了。
 *
 * 三栏布局：
 *  - 左栏（TerminalFilterRail）：按分组 / 类型筛选；
 *  - 中栏（TerminalList）：搜索 + 按组归类的代号清单，有查询词时平铺命中；
 *  - 右栏（TerminalDetail）：选中代号的详情、别名 / 备注与同组其他代号。
 *
 * 三条取舍：
 *
 * 1. **这里选公司不改全局**：下面那个下拉只是「我在查哪一家」，孔位表用哪一册
 *    由设置页决定。否则「随手查一下别的公司」会把正在录的孔位表整套换掉。
 *    想换正用的那册，按右边那颗「设为当前」。
 * 2. **检索走 `searchEntries`**（代号 / 别名 / 名称三种命中），归一规则和孔位表
 *    同一份（`normSignal`）：`KL30` 能查到 `30`，`can-h` 能查到 `CAN_H`，
 *    否则「查得到的和填得上的不是一套」。
 * 3. **查不到就明说**：给一句「这一册里没有」，并提示可以换一册 / 去设置里加 ——
 *    比给一张空表有用。
 */
import { computed, onMounted, ref, watch } from 'vue'
import { Check } from '@element-plus/icons-vue'

import * as api from '../api/terminal'
import type { TerminalBook, TerminalEntry } from '../api/terminal'
import { copyText } from '../api/clipboard'
import { useTerminalBooks } from '../composables/useTerminalBooks'
import { searchEntries, type EntryHit } from '../ui/terminalBook'
import {
  ALL,
  filterHits,
  groupStatsOf,
  kindStatsOf,
  siblingEntries
} from '../ui/terminalQuery'
import { toastError, toastOk } from '../ui/feedback'
import TerminalFilterRail from '../components/terminal/TerminalFilterRail.vue'
import TerminalList from '../components/terminal/TerminalList.vue'
import TerminalDetail from '../components/terminal/TerminalDetail.vue'

const { summaries, currentId, reload, switchTo } = useTerminalBooks()

/** 在查哪一册（默认跟着当前那册走，改了只影响这一页）。 */
const bookId = ref('')
const book = ref<TerminalBook | null>(null)
const query = ref('')
const activeCode = ref('')
/** 左栏筛选：`ALL` 表示不限制这一项。 */
const filterGroup = ref(ALL)
const filterKind = ref(ALL)
const loading = ref(false)
const switching = ref(false)

/** 检索结果（未套左栏筛选）。 */
const hits = computed<EntryHit[]>(() => searchEntries(book.value, query.value))
const groups = computed(() => groupStatsOf(book.value))
const kinds = computed(() => kindStatsOf(book.value))
const filteredHits = computed<EntryHit[]>(() =>
  filterHits(hits.value, { group: filterGroup.value, kind: filterKind.value })
)
const hasFilter = computed(() => filterGroup.value !== ALL || filterKind.value !== ALL)

/** 选中的那一条：跟着筛选结果走，筛掉了就回到第一条。 */
const activeHit = computed<EntryHit | null>(() => {
  const list = filteredHits.value
  if (!list.length) return null
  return list.find((hit) => hit.entry.code === activeCode.value) ?? list[0] ?? null
})
const active = computed<TerminalEntry | null>(() => activeHit.value?.entry ?? null)

/** 命中方式的一句话（别名命中时提醒一下「你写的是别名，正名是这个」）。 */
const hitNote = computed(() => {
  const hit = activeHit.value
  if (!hit) return ''
  if (hit.how === 'alias') return `「${hit.hit}」是别名，正名是 ${hit.entry.code}`
  if (hit.how === 'name') return `按功能名找到的：${hit.entry.name ?? ''}`
  return ''
})

const siblings = computed(() => siblingEntries(book.value, active.value, 4))
const total = computed(() => book.value?.entries.length ?? 0)
const bookName = computed(() => book.value?.name || bookId.value)

/** 查不到时给一个「换到另一册」的快捷入口。 */
const otherSummary = computed(
  () => summaries.value.find((item) => item.id !== bookId.value) ?? null
)

async function loadBook(id: string) {
  if (!id) return
  loading.value = true
  try {
    book.value = await api.book(id)
    activeCode.value = ''
    filterGroup.value = ALL
    filterKind.value = ALL
  } catch (err) {
    toastError(err, '读代号表失败')
    book.value = null
  } finally {
    loading.value = false
  }
}

/** 把这一册设成正用的那册（孔位表的认法立刻跟着变）。 */
async function useThisBook() {
  if (!bookId.value || switching.value) return
  switching.value = true
  try {
    await switchTo(bookId.value)
    toastOk('已设为当前代号表：孔位表按这一册认')
  } catch (err) {
    toastError(err, '切换失败')
  } finally {
    switching.value = false
  }
}

async function copyCode(entry: TerminalEntry | null) {
  if (!entry) return
  await copyText(entry.code)
  toastOk(`已复制 ${entry.code}`)
}

function onBookSelect(value: string) {
  if (value) bookId.value = value
}

function onPick(code: string) {
  activeCode.value = code
}

function onPickGroup(value: string) {
  filterGroup.value = value
  activeCode.value = ''
}

function onPickKind(value: string) {
  filterKind.value = value
  activeCode.value = ''
}

function onResetFilters() {
  filterGroup.value = ALL
  filterKind.value = ALL
  activeCode.value = ''
}

function onQueryChange(value: string) {
  query.value = value
}

function onSwitchBook(id: string) {
  if (id && id !== bookId.value) bookId.value = id
}

watch(bookId, (id) => {
  if (id && id !== book.value?.id) void loadBook(id)
})

onMounted(async () => {
  await reload()
  bookId.value = currentId.value || summaries.value[0]?.id || ''
  if (bookId.value) await loadBook(bookId.value)
})
</script>

<template>
  <div class="term-view">
    <header class="page-bar">
      <div class="page-title">
        <span class="title-badge" aria-hidden="true">
          <svg
            viewBox="0 0 24 24"
            width="16"
            height="16"
            fill="none"
            stroke="currentColor"
            stroke-width="1.9"
            stroke-linecap="round"
            stroke-linejoin="round"
          >
            <path d="M8 4v4M12 4v4M16 4v4M8 16v4M12 16v4M16 16v4" />
            <rect x="4" y="8" width="16" height="8" rx="2" />
          </svg>
        </span>
        <div class="title-text">
          <h1>端子查询</h1>
          <p>按公司 / 代号表查一个端子代号的含义</p>
        </div>
      </div>

      <div class="bar-actions">
        <label class="book-pick">
          <span class="label">代号表</span>
          <el-select
            :model-value="bookId"
            class="select"
            aria-label="代号表"
            placeholder="选择代号表"
            @update:model-value="onBookSelect"
          >
            <el-option
              v-for="item in summaries"
              :key="item.id"
              :value="item.id"
              :label="`${item.name}（${item.count} 条）`"
            />
          </el-select>
        </label>
        <span v-if="bookId && bookId === currentId" class="current-badge" title="孔位表按这一册识别">
          <el-icon class="cb-ico"><Check /></el-icon>
          当前在用
        </span>
        <button
          v-else-if="bookId"
          type="button"
          class="btn-current"
          :disabled="switching"
          @click="useThisBook"
        >
          {{ switching ? '切换中…' : '设为当前' }}
        </button>
      </div>
    </header>

    <div v-loading="loading" class="terms-body">
      <TerminalFilterRail
        :groups="groups"
        :kinds="kinds"
        :total="total"
        :group="filterGroup"
        :kind="filterKind"
        :has-filter="hasFilter"
        @pick-group="onPickGroup"
        @pick-kind="onPickKind"
        @reset="onResetFilters"
      />
      <TerminalList
        :hits="filteredHits"
        :total="total"
        :unfiltered-count="hits.length"
        :groups="groups"
        :query="query"
        :active-code="active?.code ?? ''"
        :other-book-id="otherSummary?.id ?? ''"
        :other-book-name="otherSummary?.name ?? ''"
        @update:query="onQueryChange"
        @pick="onPick"
        @reset="onResetFilters"
        @switch-book="onSwitchBook"
      />
      <TerminalDetail
        :entry="active"
        :hit-note="hitNote"
        :book-name="bookName"
        :book-id="bookId"
        :groups="groups"
        :siblings="siblings"
        @copy="copyCode(active)"
        @pick="onPick"
      />
    </div>
  </div>
</template>

<style scoped>
.term-view {
  flex: 1;
  min-height: 0;
  display: flex;
  flex-direction: column;
  background: var(--color-bg);
}

.page-bar {
  flex: none;
  min-height: 52px;
  display: flex;
  align-items: center;
  gap: 12px;
  padding: 8px 14px;
  background: var(--color-toolbar);
  border-bottom: 1px solid var(--color-border);
}

.page-title {
  display: flex;
  align-items: center;
  gap: 10px;
  min-width: 0;
}

.title-badge {
  width: 30px;
  height: 30px;
  flex: none;
  border-radius: var(--radius-control);
  display: grid;
  place-items: center;
  background: var(--color-accent-soft);
  color: var(--color-accent-soft-fg);
  border: 1px solid var(--color-accent-border);
}

.title-text {
  min-width: 0;
}

.title-text h1 {
  margin: 0;
  font-size: var(--font-size-lg);
  font-weight: var(--font-weight-bold);
  line-height: 1.3;
  color: var(--color-text);
  white-space: nowrap;
}

.title-text p {
  margin: 1px 0 0;
  font-size: var(--font-size-sm);
  color: var(--color-text-muted);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}

.bar-actions {
  display: flex;
  align-items: center;
  gap: 8px;
  margin-left: auto;
  min-width: 0;
}

.book-pick {
  display: flex;
  align-items: center;
  gap: 6px;
  min-width: 0;
}

.book-pick .label {
  font-size: var(--font-size-sm);
  color: var(--color-text-muted);
  white-space: nowrap;
}

/* 代号表选择器改用 Element Plus 下拉：原生 select 在 Android WebView 里会弹系统
 * 黑底白字列表，且无法用 CSS 改弹层；这里统一走页面内浅色弹层。 */
.select {
  width: 240px;
}

.select :deep(.el-select__wrapper) {
  min-height: 28px;
  padding: 0 9px;
  border-radius: var(--radius-md);
  box-shadow: 0 0 0 1px var(--color-border) inset;
  font-size: var(--font-size-sm);
  font-weight: var(--font-weight-semibold);
}

.select :deep(.el-select__wrapper:hover) {
  box-shadow: 0 0 0 1px var(--color-border-strong) inset;
}

.select :deep(.el-select__wrapper.is-focused) {
  box-shadow:
    0 0 0 1px var(--color-accent) inset,
    0 0 0 3px var(--color-accent-soft);
}

html.is-android .select :deep(.el-select__wrapper) {
  min-height: 32px;
}

.current-badge {
  display: inline-flex;
  align-items: center;
  gap: 4px;
  height: 26px;
  padding: 0 8px;
  border-radius: var(--radius-md);
  background: var(--color-surface-muted);
  color: var(--color-text-muted);
  font-size: var(--font-size-xs);
  font-weight: var(--font-weight-semibold);
  white-space: nowrap;
}

.cb-ico {
  font-size: var(--font-size-sm);
  color: var(--color-success);
}

.btn-current {
  flex: none;
  height: 28px;
  padding: 0 11px;
  border: 1px solid var(--color-accent);
  border-radius: var(--radius-md);
  background: var(--color-accent);
  color: var(--color-text-on-accent);
  font: 600 12px/1 var(--font-ui);
  cursor: pointer;
  white-space: nowrap;
  transition: background var(--transition-fast), border-color var(--transition-fast);
}

.btn-current:hover {
  background: var(--color-accent-deep);
  border-color: var(--color-accent-deep);
}

.btn-current:disabled {
  opacity: 0.6;
  cursor: default;
}

.terms-body {
  position: relative;
  flex: 1;
  min-height: 0;
  display: grid;
  grid-template-columns: 178px 332px minmax(0, 1fr);
  gap: 10px;
  padding: 10px;
}

@media (max-width: 1120px) {
  .terms-body {
    grid-template-columns: 160px 290px minmax(0, 1fr);
  }
}

@media (max-width: 960px) {
  .terms-body {
    grid-template-columns: 150px 260px minmax(0, 1fr);
  }
}

/* 竖屏平板：详情不再挤在第三列，改到下半屏整行显示；筛选栏和列表并排在上半屏。 */
@media (max-width: 900px) {
  .terms-body {
    grid-template-columns: 150px minmax(0, 1fr);
    grid-template-rows: minmax(0, 46%) minmax(0, 54%);
    gap: 8px;
    padding: 8px;
  }

  .terms-body > :nth-child(1) {
    grid-column: 1;
    grid-row: 1;
  }

  .terms-body > :nth-child(2) {
    grid-column: 2;
    grid-row: 1;
  }

  .terms-body > :nth-child(3) {
    grid-column: 1 / -1;
    grid-row: 2;
    min-height: 0;
    overflow: auto;
  }
}
</style>