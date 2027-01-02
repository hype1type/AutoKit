<script setup lang="ts">
/**
 * 资料进度（方案 D「工作台」）。
 *
 * 口径全在 core（`standards::coverage_of_effective`）：同一个编号在「标准件 / 技术条件 /
 * 规格」三栏里各自算不算有图，含同组借用。页面分三栏：
 *  - 左栏（CoverageLeft）：完成度圆环、三栏进度、筛选；
 *  - 中栏（CoverageList）：紧凑分组清单，分组模式下行首可勾整组；
 *  - 右栏（CoverageInspector）：选中分组的挂图状态、组内编号、图来源、校核文件与分组动作。
 *
 * 这里只负责状态编排与命令调用：筛选 / 计数 / 校核匹配走 `ui/coverage.ts`，
 * 跳目录统一走 `app.requestNav`（唯一导航入口）。
 */
import { computed, onMounted, ref } from 'vue'
import { Document, Download, Refresh } from '@element-plus/icons-vue'
import { save as saveDialog } from '@tauri-apps/plugin-dialog'
import { open as openDialog } from '@tauri-apps/plugin-dialog'

import {
  coverageBoard,
  exportMissingList,
  type CoverageBoard,
  type GroupCoverage
} from '../api/parser'
import {
  clearGroup,
  groupDedupeApply,
  groupDedupePlan,
  mergeGroup,
  splitGroup
} from '../api/catalogGroup'
import {
  checkDelete,
  checkImport,
  checkList,
  checkOverview,
  type CheckOverview,
  type CheckRow
} from '../api/checks'
import { useAppStore } from '../stores/app'
import { confirmAction, toastError, toastOk } from '../ui/feedback'
import {
  coverageCounts,
  coverageSummary,
  filterCoverageGroups,
  findCheckRow,
  type CoverageFilter
} from '../ui/coverage'
import CoverageLeft from '../components/coverage/CoverageLeft.vue'
import CoverageList from '../components/coverage/CoverageList.vue'
import CoverageInspector from '../components/coverage/CoverageInspector.vue'
import CheckFilesDrawer from '../components/coverage/CheckFilesDrawer.vue'
import { isAndroidClient } from '../ui/platform'

const app = useAppStore()
const androidClient = isAndroidClient()
const board = ref<CoverageBoard | null>(null)
const loading = ref(false)
const keyword = ref('')
const filter = ref<CoverageFilter>('all')

/** 分组模式：点编号是「勾选」，不是跳转（旧版 `catalog_tool.group_mode`）。 */
const groupMode = ref(false)
const picked = ref<Set<string>>(new Set())

/** 检查器当前展示的分组键；筛掉或不存在时回落到清单第一组。 */
const activeKey = ref('')

const allGroups = computed<GroupCoverage[]>(() => board.value?.groups ?? [])
const groups = computed(() => filterCoverageGroups(allGroups.value, filter.value, keyword.value))
const counts = computed(() => coverageCounts(allGroups.value))
const summary = computed(() => coverageSummary(board.value, allGroups.value))

const activeGroup = computed<GroupCoverage | null>(
  () => groups.value.find((group) => group.key === activeKey.value) ?? groups.value[0] ?? null
)

const activeKeyShown = computed(() => activeGroup.value?.key ?? '')
const pickedCount = computed(() => picked.value.size)

function onSelect(key: string) {
  activeKey.value = key
}

/** 中栏行首方框：整组编号一起勾 / 一起取消。 */
function onPickGroup(group: GroupCoverage) {
  const next = new Set(picked.value)
  const all = group.codes.length > 0 && group.codes.every((code) => next.has(code))
  for (const code of group.codes) {
    if (all) next.delete(code)
    else next.add(code)
  }
  picked.value = next
}

/** 检查器里的编号胶囊（仅分组模式）：单个勾选 / 取消。 */
function onPickCode(code: string) {
  const next = new Set(picked.value)
  if (next.has(code)) next.delete(code)
  else next.add(code)
  picked.value = next
}

/** 跳去标准件目录看这个编号的原图。 */
function onNavigate(code: string) {
  app.requestNav({ tool: 'catalog', code })
}

async function reload() {
  loading.value = true
  try {
    board.value = await coverageBoard()
    // 勾选的东西可能已经被并组/拆组挪走了，清掉免得误操作
    picked.value = new Set()
    app.setStatus(
      `挂图进度：${board.value.any}/${board.value.total} 条至少有图（${Math.round(board.value.ratio * 100)}%）`,
      'ok'
    )
  } catch (err) {
    toastError(err, '读取挂图进度失败')
  } finally {
    loading.value = false
  }
}

/** 导出缺图清单（旧版 coverage.rs 的「导出缺图清单」）。 */
async function doExportMissing() {
  try {
    const path = await saveDialog({
      defaultPath: '缺图清单.txt',
      filters: [{ name: '文本文件', extensions: ['txt'] }]
    })
    if (!path) return
    const count = await exportMissingList(path)
    toastOk(`已导出 ${count} 条缺图清单：${path}`)
  } catch (err) {
    toastError(err, '导出缺图清单失败')
  }
}

// ---- 校核文件（按品种存、同组共用） ----
const checks = ref<CheckRow[]>([])
const showChecks = ref(false)
const checkCode = ref('')
const overview = ref<CheckOverview[]>([])

const checkedKeys = computed(
  () => new Set(overview.value.filter((row) => row.hasFile).map((row) => row.group))
)

const activeCheck = computed(() => findCheckRow(activeGroup.value, overview.value))

async function loadChecks() {
  try {
    checks.value = await checkList()
  } catch (err) {
    toastError(err, '读校核文件列表失败')
  }
}

async function loadOverview() {
  try {
    overview.value = await checkOverview()
  } catch (err) {
    toastError(err, '读校核文件总览失败')
  }
}

/** 打开抽屉时刷新总览。 */
async function onDrawerOpen() {
  await loadOverview()
}

/** 检查器里的「导入 / 替换」：用当前组的第一个编号当归属。 */
async function importForActive() {
  const group = activeGroup.value
  if (!group) return
  checkCode.value = group.codes[0]
  await doImportCheck()
  await loadOverview()
}

/** 抽屉里一行的「导入 / 替换」。 */
async function importFor(row: CheckOverview) {
  checkCode.value = row.variety
  await doImportCheck()
  await loadOverview()
}

/** 导入：选一个 JSON 校核表，按输入编号的组存。 */
async function doImportCheck() {
  const code = checkCode.value.trim()
  if (!code) {
    app.setStatus('先填一个编号（决定这份校核文件归哪个组）', 'error')
    return
  }
  try {
    const file = await openDialog({
      multiple: false,
      filters: [{ name: '校核 JSON', extensions: ['json'] }]
    })
    if (!file || Array.isArray(file)) return
    const row = await checkImport(code, file)
    await loadChecks()
    toastOk(`已导入校核文件：${row.group || row.variety} 组 · ${row.columns} 列 / ${row.rows} 行（同页共用）`)
  } catch (err) {
    toastError(err, '导入校核文件失败')
  }
}

async function deleteFor(row: CheckOverview) {
  await doDeleteCheck({
    file: row.file,
    variety: row.variety,
    group: row.group,
    partName: row.name,
    standard: '',
    columns: 0,
    rows: 0,
    ok: true,
    error: ''
  })
}

async function doDeleteCheck(row: CheckRow) {
  const ok = await confirmAction(`删掉校核文件 ${row.file}？（会挪进回收站，可在回收站「校核文件」还原）`, {
    title: '删除校核文件',
    confirmText: '删除'
  })
  if (!ok) return
  try {
    await checkDelete(row.file)
    await loadChecks()
    await loadOverview()
    toastOk('已挪进回收站，可在回收站还原')
  } catch (err) {
    toastError(err, '删除失败')
  }
}

/** 删除检查器里的校核文件。 */
async function deleteForActive() {
  const row = activeCheck.value
  if (!row) return
  await deleteFor(row)
}

/** 分组模式下的三个操作（默认作用在勾选的编号上；传 codes 时作用于指定编号）。 */
async function groupAction(kind: 'merge' | 'split' | 'auto', onlyCodes?: string[]) {
  const codes = onlyCodes ? [...onlyCodes] : [...picked.value]
  if (codes.length === 0) {
    app.setStatus('先在清单里点编号勾选', 'error')
    return
  }
  if (kind === 'merge' && codes.length < 2) {
    app.setStatus('并成一组至少要勾两个编号', 'error')
    return
  }
  const label = kind === 'merge' ? '并成一组' : kind === 'split' ? '各自独立' : '恢复自动分组'
  const ok = await confirmAction(`对 ${codes.length} 个编号「${label}」？\n${codes.join('、')}`, {
    title: label,
    confirmText: label
  })
  if (!ok) return
  try {
    if (kind === 'merge') await mergeGroup(codes)
    else if (kind === 'split') await splitGroup(codes)
    else await clearGroup(codes)
    await reload()
    toastOk(`已${label}：${codes.length} 个编号`)
  } catch (err) {
    toastError(err, `${label}失败`)
  }
}

/** 检查器底部「拆成独立 / 恢复自动分组」：作用于当前组的全部编号。 */
function activeGroupAction(kind: 'split' | 'auto') {
  const group = activeGroup.value
  if (!group) return
  void groupAction(kind, group.codes)
}

/** 组内去重：先出清单再确认（旧版 plan_group_dedupe 的流程）。 */
async function dedupe() {
  const group = activeGroup.value
  const first = group?.codes[0]
  if (!group || !first) return
  try {
    const plan = await groupDedupePlan(first)
    if (plan.length === 0) {
      toastOk(`「${group.title}」这一组没有逐字节相同的副本`)
      return
    }
    const lines = plan
      .slice(0, 8)
      .map((row) => `${row.member} · ${row.slot} ↔ ${row.duplicateOf}`)
      .join('\n')
    const more = plan.length > 8 ? `\n…另有 ${plan.length - 8} 份` : ''
    const ok = await confirmAction(
      `这一组有 ${plan.length} 份逐字节相同的副本，清掉（移入回收站，可还原）？\n\n${lines}${more}`,
      { title: '组内去重', danger: true, confirmText: '清掉副本' }
    )
    if (!ok) return
    const removed = await groupDedupeApply(first)
    await reload()
    toastOk(`已清掉 ${removed} 份重复副本（在回收站里）`)
  } catch (err) {
    toastError(err, '组内去重失败')
  }
}

onMounted(() => {
  void reload()
  // 校核文件抽屉里的「按组总览」：进页面就先算好，打开抽屉立刻有数
  void loadChecks()
  void loadOverview()
})
</script>

<template>
  <div class="view cov-page">
    <div class="cov-head">
      <h1>资料进度</h1>
      <span class="head-sub">
        {{ summary.total }} 个编号 · {{ allGroups.length }} 个分组 · 三栏完成度 {{ summary.percent }}%
        · 待补 {{ summary.partialGroups }} 组
      </span>
      <span class="fill" />
      <button type="button" class="hbtn" :disabled="!board" @click="doExportMissing">
        <el-icon><Download /></el-icon>导出缺图清单
      </button>
      <button type="button" class="hbtn" :disabled="!board" @click="showChecks = true">
        <el-icon><Document /></el-icon>校核文件（{{ checks.length }}）
      </button>
      <button type="button" class="hbtn icon" :disabled="loading" title="刷新" @click="reload">
        <el-icon :class="{ 'is-loading': loading }"><Refresh /></el-icon>
      </button>
    </div>

    <el-skeleton v-if="!board" :rows="5" animated class="cov-skel" />
    <template v-else>
      <div class="cov-body" :class="{ 'group-on': groupMode }">
        <CoverageLeft
          :board="board"
          :summary="summary"
          :counts="counts"
          :filter="filter"
          @filter="filter = $event"
        />
        <CoverageList
          :groups="groups"
          :active-key="activeKeyShown"
          :group-mode="groupMode"
          :picked="picked"
          :keyword="keyword"
          :slot-names="board.slotNames"
          :total="allGroups.length"
          :checked-keys="checkedKeys"
          @select="onSelect"
          @pick-group="onPickGroup"
          @update:keyword="keyword = $event"
          @update:group-mode="groupMode = $event"
        />
        <CoverageInspector
          :group="activeGroup"
          :slot-names="board.slotNames"
          :check="activeCheck"
          :picked="picked"
          :group-mode="groupMode"
          :android="androidClient"
          @navigate="onNavigate"
          @pick="onPickCode"
          @dedupe="dedupe"
          @split="activeGroupAction('split')"
          @auto="activeGroupAction('auto')"
          @import-check="importForActive"
          @delete-check="deleteForActive"
        />
      </div>

      <div v-if="groupMode" class="selbar">
        <span class="sel-txt">
          <template v-if="pickedCount > 0">已勾 <b>{{ pickedCount }}</b> 个编号</template>
          <template v-else>点编号 / 方框勾选，再选操作</template>
        </span>
        <span class="sep" />
        <button
          type="button"
          class="sbtn"
          :class="{ primary: pickedCount >= 2 }"
          :disabled="pickedCount < 2"
          @click="groupAction('merge')"
        >
          并成一组
        </button>
        <button
          v-if="!androidClient"
          type="button"
          class="sbtn"
          :disabled="pickedCount === 0"
          @click="groupAction('split')"
        >
          各自独立
        </button>
        <button
          v-if="!androidClient"
          type="button"
          class="sbtn"
          :disabled="pickedCount === 0"
          @click="groupAction('auto')"
        >
          恢复自动
        </button>
        <button
          type="button"
          class="sbtn"
          :disabled="pickedCount === 0"
          @click="picked = new Set()"
        >
          清空
        </button>
      </div>
    </template>

    <!-- 校核文件：按组一份，同组共用（这个页面既管挂图进度也管校核资料） -->
    <CheckFilesDrawer
      v-model="showChecks"
      :checks="checks"
      :overview="overview"
      @open="onDrawerOpen"
      @import="importFor"
      @delete="deleteFor"
    />
  </div>
</template>

<style scoped>
.cov-page {
  position: relative;
  background: var(--color-bg);
}

.cov-head {
  flex: none;
  display: flex;
  align-items: center;
  gap: 10px;
  padding: 9px 14px;
  background: var(--color-surface);
  border-bottom: 1px solid var(--color-border-subtle);
}

.cov-head h1 {
  margin: 0;
  font-size: var(--font-size-lg);
  font-weight: var(--font-weight-semibold);
  white-space: nowrap;
}

.head-sub {
  font-size: var(--font-size-xs);
  color: var(--color-text-muted);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
  min-width: 0;
}

.fill {
  flex: 1;
  min-width: 6px;
}

.hbtn {
  display: inline-flex;
  align-items: center;
  gap: 4px;
  height: 25px;
  padding: 0 8px;
  flex: none;
  border: 1px solid var(--color-border);
  border-radius: var(--radius-control);
  background: var(--color-surface);
  color: var(--color-text-secondary);
  font-size: var(--font-size-sm);
  white-space: nowrap;
  transition: background var(--transition-fast), border-color var(--transition-fast);
}

.hbtn:hover:not(:disabled) {
  background: var(--color-surface-hover);
  border-color: var(--color-border-strong);
}

.hbtn:disabled {
  opacity: 0.42;
  cursor: not-allowed;
}

.hbtn.icon {
  width: 26px;
  padding: 0;
  justify-content: center;
}

.hbtn .el-icon {
  font-size: var(--font-size-sm);
}

.cov-skel {
  padding: 16px;
}

.cov-body {
  flex: 1;
  min-height: 0;
  display: flex;
  gap: 10px;
  padding: 10px 12px 12px;
}

/* 底部勾选操作条浮在清单上方：给清单留出滚动余量，最后一行不被盖住 */
.cov-body.group-on :deep(.mid-list) {
  padding-bottom: 48px;
}

.selbar {
  position: absolute;
  left: 50%;
  bottom: 12px;
  z-index: 30;
  transform: translateX(-50%);
  display: flex;
  align-items: center;
  gap: 6px;
  height: 40px;
  padding: 0 8px 0 12px;
  background: var(--color-surface);
  border: 1px solid var(--color-border);
  border-radius: var(--radius-panel);
  box-shadow: var(--shadow-overlay);
  white-space: nowrap;
}

.sel-txt {
  font-size: var(--font-size-sm);
  color: var(--color-text-muted);
  margin-right: 2px;
}

.sel-txt b {
  color: var(--color-accent-soft-fg);
  font-family: var(--font-mono);
  font-size: var(--font-size-md);
  margin: 0 2px;
}

.sep {
  width: 1px;
  height: 18px;
  background: var(--color-border-subtle);
  margin: 0 2px;
}

.sbtn {
  display: inline-flex;
  align-items: center;
  height: 25px;
  padding: 0 8px;
  border: 1px solid var(--color-border);
  border-radius: var(--radius-control);
  background: var(--color-surface);
  color: var(--color-text-secondary);
  font-size: var(--font-size-sm);
  white-space: nowrap;
}

.sbtn:hover:not(:disabled) {
  background: var(--color-surface-hover);
  border-color: var(--color-border-strong);
}

.sbtn.primary {
  background: var(--color-accent);
  border-color: var(--color-accent);
  color: var(--color-text-on-accent);
  font-weight: var(--font-weight-medium);
}

.sbtn.primary:hover:not(:disabled) {
  background: var(--color-accent-deep);
  border-color: var(--color-accent-deep);
}

.sbtn:disabled {
  opacity: 0.42;
  cursor: not-allowed;
}

@media (max-width: 1180px) {
  .cov-body {
    gap: 8px;
    padding: 8px 8px 10px;
  }
}

/* Android 平板：页头可换行，操作按钮放大到触控尺寸。 */
html.is-android .cov-head {
  flex-wrap: wrap;
  gap: 6px 8px;
  padding: 8px 10px;
}

html.is-android .cov-head :deep(.el-button) {
  height: 36px;
  font-size: var(--font-size-md);
}

/* 竖屏平板：完成度/筛选 + 分组清单并排在上半屏，检查器整行放下半屏。 */
@media (max-width: 900px) {
  .cov-body {
    display: grid;
    grid-template-columns: 190px minmax(0, 1fr);
    grid-template-rows: minmax(0, 55%) minmax(0, 45%);
    gap: 8px;
  }

  .cov-body > :nth-child(1) {
    grid-column: 1;
    grid-row: 1;
    width: auto;
    min-height: 0;
    overflow: auto;
  }

  .cov-body > :nth-child(2) {
    grid-column: 2;
    grid-row: 1;
    min-width: 0;
  }

  .cov-body > :nth-child(3) {
    grid-column: 1 / -1;
    grid-row: 2;
    width: auto;
    min-height: 0;
    overflow: auto;
  }
}
</style>