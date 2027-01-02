<script setup lang="ts">
/**
 * 回收站内容（方案 A：左侧分类 + 右侧主区）。
 *
 * 十三类回收站按用途收进左栏，右侧一次只看一类：标题行带数量与搜索，
 * 面板头说明这一栏是什么，表格下方保留原来的还原 / 彻底删除 / 清空动作。
 * 图片栏仍分成「挂图移除 / 孤儿图片」两段；条目栏只还原可还原，其余可彻底删除。
 *
 * 分工：
 *  - 状态、筛选与动作分发在本文件（数据来自 `useTrashActions`）；
 *  - 左栏是 `TrashCategoryRail.vue`，列表是 `TrashTableView.vue`，
 *    图片两段是 `TrashImageSections.vue`，它们只画 + emit。
 */
import { computed, onMounted, ref, watch } from 'vue'
import { Close, Delete, Refresh, Search } from '@element-plus/icons-vue'

import TrashCategoryRail from './TrashCategoryRail.vue'
import TrashDataTable from './TrashDataTable.vue'
import TrashImageSections from './TrashImageSections.vue'
import TrashTableView from './TrashTableView.vue'
import type { TrashActionRow } from './trashRows'
import type { DataTrashKind } from '../../api/dataTrash'
import { useTrashActions, type TrashTab } from '../../composables/useTrashActions'
import { trashMatch } from '../../ui/trashSearch'

const emit = defineEmits<{ (e: 'changed'): void }>()

const {
  tab,
  loading,
  images,
  orphans,
  pages,
  schematicRows,
  templates,
  entries,
  historyRows,
  harnessRows,
  projectRows,
  projectLabel,
  syncRows,
  leftoverRows,
  codebookRows,
  checkRows,
  recordRows,
  TABS,
  currentCount,
  reload,
  restoreImage,
  purgeImage,
  restoreFile,
  purgeFile,
  restoreSchematicRow,
  purgeSchematicRow,
  restoreEntryRow,
  purgeEntryRow,
  restoreDataRow,
  purgeDataRow,
  restoreOrphanRow,
  purgeOrphanRow,
  restoreHistoryRow,
  purgeHistoryRow,
  restoreHarnessRow,
  restoreProjectRow,
  purgeHarnessRow,
  purgeProjectRow,
  restoreSyncRow,
  purgeSyncRow,
  purgeLeftoverRow,
  emptyTab
} = useTrashActions(() => emit('changed'))

const TAB_META: Record<TrashTab, { desc: string; search: string }> = {
  harnesses: { desc: '删除的线束快照，还原后回到原项目', search: '搜索线束号、名称或项目' },
  projects: { desc: '删除的整个项目目录，含线束与器件', search: '搜索项目代号或名称' },
  images: { desc: '挂图移除与清理时移出的图片', search: '搜索编号、槽位或文件名' },
  pages: { desc: '删除的数据页面文件', search: '搜索页面名或说明' },
  schematics: {
    desc: '原理图绘制模式删除的图纸（含器件、连线与回写绑定）',
    search: '搜索图纸名、所属项目或时间'
  },
  templates: { desc: '删除的模板文件', search: '搜索模板名或说明' },
  entries: { desc: '从页面里删除的单条数据记录', search: '搜索条目文件或来源页' },
  history: { desc: '接插件解析历史里删除的编号', search: '搜索编号或录入时间' },
  sync: {
    desc: '覆盖同步前从本机独有路径移出的旧文件（不是共享端文件）；点行首箭头看清单，还原只补回当前不存在的路径',
    search: '搜索快照名、同步方式、文件路径或时间'
  },
  leftovers: {
    desc: '留在 data/.trash 根部、不属于同步快照也不是原理图回收站的迁移或恢复遗留条目；不参与同步',
    search: '搜索条目名、类别、文件路径或时间'
  },
  codebooks: {
    desc: '删除的端子 / 线束 / 接插件代号册快照，还原时按原编号写回',
    search: '搜索代号册名称、类别或说明'
  },
  checks: {
    desc: '删除的校核文件快照，还原后回到校核文件清单',
    search: '搜索校核表名称、标准或说明'
  },
  records: {
    desc: '从接插件库、器件清单或自定义符号库里删除的条目快照',
    search: '搜索物料件号、器件位号、符号名或类别'
  }
}

const RAIL_GROUPS: { title: string; ids: TrashTab[] }[] = [
  { title: '结构数据', ids: ['harnesses', 'projects'] },
  { title: '页面内容', ids: ['pages', 'schematics', 'templates', 'entries'] },
  { title: '媒体与记录', ids: ['images', 'history'] },
  { title: '同步与备份', ids: ['sync', 'leftovers'] },
  { title: '资料与库', ids: ['codebooks', 'checks', 'records'] }
]

const query = ref('')
const needle = computed(() => query.value.trim())
const hasQuery = computed(() => needle.value.length > 0)

const currentLabel = computed(() => TABS.find((item) => item.id === tab.value)?.label ?? '')
const currentMeta = computed(() => TAB_META[tab.value])
const dataKind = computed<DataTrashKind | null>(() => {
  if (tab.value === 'codebooks' || tab.value === 'checks' || tab.value === 'records') {
    return tab.value
  }
  return null
})
const dataTab = computed(
  () => tab.value as Exclude<TrashTab, 'images' | 'codebooks' | 'checks' | 'records'>
)
const totalCount = computed(() => TABS.reduce((sum, item) => sum + item.count(), 0))

const railGroups = computed(() =>
  RAIL_GROUPS.map((group) => ({
    title: group.title,
    items: TABS.filter((item) => group.ids.includes(item.id)).map((item) => ({
      id: item.id,
      label: item.label,
      count: item.count()
    }))
  }))
)

const filteredHarness = computed(() =>
  harnessRows.value.filter((row) =>
    trashMatch(needle.value, row.code, row.id, row.name, projectLabel(row.project), row.sizeText, row.time)
  )
)
const filteredProjects = computed(() =>
  projectRows.value.filter((row) =>
    trashMatch(needle.value, row.code, row.id, row.name, row.harnesses, row.sizeText, row.time)
  )
)
const filteredImages = computed(() =>
  images.value.filter((row) =>
    trashMatch(needle.value, row.code, row.slot, row.original, row.sizeText, row.time)
  )
)
const filteredOrphans = computed(() =>
  orphans.value.filter((row) =>
    trashMatch(needle.value, row.name, row.original, row.sizeText, row.at)
  )
)
const filteredPages = computed(() =>
  pages.value.filter((row) => trashMatch(needle.value, row.name, row.note, row.sizeText, row.time))
)
const filteredSchematics = computed(() =>
  schematicRows.value.filter((row) =>
    trashMatch(needle.value, row.name, row.id, row.project, projectLabel(row.project), row.sizeText, row.time)
  )
)
const filteredTemplates = computed(() =>
  templates.value.filter((row) =>
    trashMatch(needle.value, row.name, row.note, row.sizeText, row.time)
  )
)
const filteredEntries = computed(() =>
  entries.value.filter((row) =>
    trashMatch(needle.value, row.file, row.note, row.sizeText, row.time)
  )
)
const filteredHistory = computed(() =>
  historyRows.value.filter((row) =>
    trashMatch(needle.value, row.code, row.count, row.first, row.at)
  )
)
const filteredSync = computed(() =>
  syncRows.value.filter((row) =>
    trashMatch(
      needle.value,
      row.dir,
      row.mode,
      row.time,
      row.files,
      row.sizeText,
      row.paths.join(' ')
    )
  )
)
const filteredLeftovers = computed(() =>
  leftoverRows.value.filter((row) =>
    trashMatch(
      needle.value,
      row.name,
      row.label,
      row.time,
      row.files,
      row.sizeText,
      row.paths.join(' ')
    )
  )
)
const filteredCodebooks = computed(() =>
  codebookRows.value.filter((row) =>
    trashMatch(needle.value, row.kindLabel, row.name, row.note, row.sizeText, row.time)
  )
)
const filteredChecks = computed(() =>
  checkRows.value.filter((row) =>
    trashMatch(needle.value, row.kindLabel, row.name, row.note, row.sizeText, row.time)
  )
)
const filteredRecords = computed(() =>
  recordRows.value.filter((row) =>
    trashMatch(needle.value, row.kindLabel, row.name, row.note, row.sizeText, row.time)
  )
)
const filteredData = computed(() => {
  if (dataKind.value === 'codebooks') return filteredCodebooks.value
  if (dataKind.value === 'checks') return filteredChecks.value
  return filteredRecords.value
})

const visibleCount = computed(() => {
  switch (tab.value) {
    case 'harnesses':
      return filteredHarness.value.length
    case 'projects':
      return filteredProjects.value.length
    case 'images':
      return filteredImages.value.length + filteredOrphans.value.length
    case 'pages':
      return filteredPages.value.length
    case 'schematics':
      return filteredSchematics.value.length
    case 'templates':
      return filteredTemplates.value.length
    case 'entries':
      return filteredEntries.value.length
    case 'history':
      return filteredHistory.value.length
    case 'leftovers':
      return filteredLeftovers.value.length
    case 'codebooks':
      return filteredCodebooks.value.length
    case 'checks':
      return filteredChecks.value.length
    case 'records':
      return filteredRecords.value.length
    default:
      return filteredSync.value.length
  }
})

const summaryText = computed(() =>
  hasQuery.value && visibleCount.value !== currentCount.value
    ? `筛出 ${visibleCount.value} / 共 ${currentCount.value} 项`
    : `共 ${currentCount.value} 项`
)

/** 原标题栏统一写「还原不会覆盖现有数据、占用时自动换号」，但同步覆盖只补缺、历史遗留不提供还原，得分开说明。 */
const actionHint = computed(() => {
  if (tab.value === 'leftovers') return '这些条目不提供还原，确认无用后可彻底删除。'
  if (tab.value === 'sync') return '还原只补回当前不存在的路径，同名文件跳过不覆盖。'
  if (tab.value === 'codebooks' || tab.value === 'checks' || tab.value === 'records') {
    return '还原不会覆盖现有数据；同编号或同名已存在时不会覆盖，快照会留在回收站里。'
  }
  return '还原不会覆盖现有数据，原编号或名称被占用时自动换号。'
})

function selectTab(next: TrashTab) {
  tab.value = next
}

function onRestore(target: TrashActionRow) {
  switch (target.kind) {
    case 'harnesses':
      void restoreHarnessRow(target.row)
      break
    case 'projects':
      void restoreProjectRow(target.row)
      break
    case 'images':
      void restoreImage(target.row)
      break
    case 'orphans':
      void restoreOrphanRow(target.row)
      break
    case 'pages':
      void restoreFile('pages', target.row)
      break
    case 'schematics':
      void restoreSchematicRow(target.row)
      break
    case 'templates':
      void restoreFile('templates', target.row)
      break
    case 'entries':
      void restoreEntryRow(target.row)
      break
    case 'history':
      void restoreHistoryRow(target.row)
      break
    case 'sync':
      void restoreSyncRow(target.row)
      break
    case 'leftovers':
      // 历史遗留条目只支持查看清单与彻底删除，不做自动还原。
      break
    case 'codebooks':
    case 'checks':
    case 'records':
      void restoreDataRow(target.kind, target.row)
      break
  }
}

function onPurge(target: TrashActionRow) {
  switch (target.kind) {
    case 'harnesses':
      void purgeHarnessRow(target.row)
      break
    case 'projects':
      void purgeProjectRow(target.row)
      break
    case 'images':
      void purgeImage(target.row)
      break
    case 'orphans':
      void purgeOrphanRow(target.row)
      break
    case 'pages':
      void purgeFile('pages', target.row)
      break
    case 'schematics':
      void purgeSchematicRow(target.row)
      break
    case 'templates':
      void purgeFile('templates', target.row)
      break
    case 'entries':
      void purgeEntryRow(target.row)
      break
    case 'history':
      void purgeHistoryRow(target.row)
      break
    case 'sync':
      void purgeSyncRow(target.row)
      break
    case 'leftovers':
      void purgeLeftoverRow(target.row)
      break
    case 'codebooks':
    case 'checks':
    case 'records':
      void purgeDataRow(target.kind, target.row)
      break
  }
}

watch(tab, () => {
  query.value = ''
})

onMounted(() => void reload())
defineExpose({ reload })
</script>

<template>
  <div class="trash">
    <TrashCategoryRail
      :groups="railGroups"
      :active="tab"
      :total="totalCount"
      @select="selectTab"
    />

    <div class="trash-main">
      <header class="page-head">
        <div class="page-heading">
          <div class="title-row">
            <h1>{{ currentLabel }}回收站</h1>
            <span class="pill">{{ currentCount }} 项</span>
          </div>
          <p>
            {{ currentMeta.desc }}。{{ actionHint }}
          </p>
        </div>
        <div class="head-actions">
          <label class="search-box">
            <el-icon class="search-ico"><Search /></el-icon>
            <input
              v-model="query"
              type="text"
              :placeholder="currentMeta.search"
              autocomplete="off"
              :aria-label="currentMeta.search"
            />
            <button
              v-if="query"
              class="search-clear"
              type="button"
              title="清空搜索"
              @click="query = ''"
            >
              <el-icon><Close /></el-icon>
            </button>
          </label>
          <button class="head-btn" type="button" :disabled="loading" @click="reload">
            <el-icon :class="{ spinning: loading }"><Refresh /></el-icon>
            刷新
          </button>
          <button
            class="head-btn danger-ghost"
            type="button"
            :disabled="currentCount === 0"
            @click="emptyTab"
          >
            <el-icon><Delete /></el-icon>
            清空这一栏
          </button>
        </div>
      </header>

      <section v-loading="loading" class="panel">
        <TrashImageSections
          v-if="tab === 'images'"
          :images="filteredImages"
          :orphans="filteredOrphans"
          :image-total="images.length"
          :orphan-total="orphans.length"
          :has-query="hasQuery"
          @restore="onRestore"
          @purge="onPurge"
        />
        <TrashDataTable
          v-else-if="dataKind"
          :tab="dataKind"
          :label="currentLabel"
          :desc="currentMeta.desc"
          :summary="summaryText"
          :has-query="hasQuery"
          :rows="filteredData"
          @restore="onRestore"
          @purge="onPurge"
        />
        <TrashTableView
          v-else
          :tab="dataTab"
          :label="currentLabel"
          :desc="currentMeta.desc"
          :summary="summaryText"
          :has-query="hasQuery"
          :harness-rows="filteredHarness"
          :project-rows="filteredProjects"
          :pages="filteredPages"
          :schematic-rows="filteredSchematics"
          :templates="filteredTemplates"
          :entries="filteredEntries"
          :history-rows="filteredHistory"
          :sync-rows="filteredSync"
          :leftover-rows="filteredLeftovers"
          :project-label="projectLabel"
          @restore="onRestore"
          @purge="onPurge"
        />
      </section>
    </div>
  </div>
</template>

<style scoped>
.trash {
  flex: 1;
  min-width: 0;
  min-height: 0;
  display: flex;
  background: var(--color-bg);
}

/* ---------- 右侧主区 ---------- */
.trash-main {
  flex: 1;
  min-width: 0;
  min-height: 0;
  display: flex;
  flex-direction: column;
  gap: 10px;
  padding: 14px 16px 12px;
}

.page-head {
  flex: none;
  display: flex;
  flex-wrap: wrap;
  align-items: flex-start;
  gap: 10px 14px;
}

.page-heading {
  min-width: 0;
  flex: 1;
}

.title-row {
  display: flex;
  align-items: center;
  gap: 8px;
}

.title-row h1 {
  margin: 0;
  font-size: 16px;
  font-weight: var(--font-weight-semibold);
  color: var(--color-text);
  line-height: 1.35;
}

.pill {
  display: inline-flex;
  align-items: center;
  height: 20px;
  padding: 0 8px;
  border-radius: var(--radius-pill);
  background: var(--color-accent-soft);
  color: var(--color-accent-soft-fg);
  font-size: var(--font-size-xs);
  line-height: 1;
  white-space: nowrap;
  font-variant-numeric: tabular-nums;
}

.page-heading p {
  margin: 3px 0 0;
  font-size: var(--font-size-sm);
  color: var(--color-text-muted);
  line-height: 1.5;
}

.head-actions {
  flex: none;
  max-width: 100%;
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  justify-content: flex-end;
  gap: 8px;
  padding-top: 1px;
}

.search-box {
  display: flex;
  align-items: center;
  gap: 6px;
  width: 216px;
  height: 32px;
  padding: 0 9px;
  border: 1px solid var(--color-border);
  border-radius: var(--radius-control);
  background: var(--color-surface);
  color: var(--color-text-faint);
  transition: border-color var(--transition-fast), box-shadow var(--transition-fast);
}

.search-box:focus-within {
  border-color: var(--color-accent);
  box-shadow: 0 0 0 3px color-mix(in srgb, var(--color-accent) 12%, transparent);
}

.search-ico {
  flex: none;
  font-size: var(--font-size-lg);
}

.search-box input {
  flex: 1;
  min-width: 0;
  border: 0;
  outline: 0;
  background: transparent;
  font: inherit;
  font-size: var(--font-size-sm);
  color: var(--color-text);
}

.search-box input::placeholder {
  color: var(--color-text-placeholder);
}

.search-clear {
  flex: none;
  width: 19px;
  height: 19px;
  padding: 0;
  border: 0;
  border-radius: var(--radius-sm);
  background: transparent;
  color: var(--color-text-faint);
  display: inline-flex;
  align-items: center;
  justify-content: center;
  cursor: pointer;
}

.search-clear:hover {
  background: var(--color-surface-muted);
  color: var(--color-text-secondary);
}

.search-clear .el-icon {
  font-size: var(--font-size-sm);
}

.head-btn {
  height: 32px;
  padding: 0 10px;
  border: 1px solid transparent;
  border-radius: var(--radius-control);
  background: transparent;
  color: var(--color-text-muted);
  font: inherit;
  font-size: var(--font-size-sm);
  display: inline-flex;
  align-items: center;
  gap: 5px;
  white-space: nowrap;
  cursor: pointer;
  transition: background var(--transition-fast), border-color var(--transition-fast),
    color var(--transition-fast);
}

.head-btn:hover:not(:disabled) {
  background: var(--color-surface-muted);
  color: var(--color-text);
}

.head-btn:disabled {
  opacity: 0.45;
  cursor: not-allowed;
}

.head-btn.danger-ghost {
  border-color: color-mix(in srgb, var(--color-danger) 35%, var(--color-border));
  color: var(--color-danger);
}

.head-btn.danger-ghost:hover:not(:disabled) {
  border-color: var(--color-danger);
  background: var(--color-danger-soft);
  color: var(--color-danger);
}

.head-btn .el-icon {
  font-size: var(--font-size-md);
}

.spinning {
  animation: spin 0.7s linear infinite;
}

@keyframes spin {
  to {
    transform: rotate(360deg);
  }
}

/* ---------- 主面板 ---------- */
.panel {
  flex: 1;
  min-height: 0;
  display: flex;
  flex-direction: column;
  background: var(--color-surface);
  border: 1px solid var(--color-border);
  border-radius: var(--radius-panel);
  overflow: hidden;
  box-shadow: var(--shadow-sm);
}
</style>
