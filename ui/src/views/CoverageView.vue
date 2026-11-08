<script setup lang="ts">
/**
 * 挂图进度（旧版 `tools/catalog/coverage.rs` 的看板）。
 *
 * 口径全在 core（`standards::coverage_of_effective`）：同一个编号在「标准件 / 技术条件 /
 * 规格」三栏里各自算不算有图，含同组借用。界面这边只做三件事：
 *  1. **筛选**：全部 / 一张都没挂 / 缺标准件图 / 缺规格图 / 缺技术条件图（旧版那 5 个模式）；
 *  2. **改分组**：分组模式下点编号勾选，再「并成一组 / 各自独立 / 恢复自动」；
 *  3. **跳到目录**：点编号直接打开目录页看这一条（不用自己复制编号再搜）。
 */
import { computed, onMounted, ref } from 'vue'
import { Refresh, Search, Upload } from '@element-plus/icons-vue'
import { save as saveDialog } from '@tauri-apps/plugin-dialog'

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
import { checkAiConfig } from '../api/checksAi'
import AiCheckDialog from '../components/checks/AiCheckDialog.vue'
import { open as openDialog } from '@tauri-apps/plugin-dialog'
import { useAppStore } from '../stores/app'
import { confirmAction, toastError, toastOk } from '../ui/feedback'
import { matchesQuery, parseQuery } from '../ui/query'

const app = useAppStore()
const board = ref<CoverageBoard | null>(null)
const loading = ref(false)
const keyword = ref('')

/**
 * 筛选模式（和旧版同一套号）：
 * 0 全部 / 1 一张都没挂 / 4 缺标准件图 / 2 缺规格图 / 3 缺技术条件图。
 * 号沿用旧版，方便对照覆盖率那张表的顺序。
 */
const MODES: { label: string; value: number }[] = [
  { label: '全部', value: 0 },
  { label: '一张都没挂', value: 1 },
  { label: '缺标准件图', value: 4 },
  { label: '缺规格图', value: 2 },
  { label: '缺技术条件图', value: 3 }
]
const mode = ref(0)

/** 分组模式：点编号是「勾选」，不是跳转（旧版 `catalog_tool.group_mode`）。 */
const groupMode = ref(false)
const picked = ref<Set<string>>(new Set())

/** 组的三个槽位「有没有」：slotHave 是组里有图的条数，>0 就算这一栏有了。 */
function hasSlot(group: GroupCoverage, index: number): boolean {
  return (group.slotHave[index] ?? 0) > 0
}

const groups = computed(() => {
  const list = board.value?.groups ?? []
  // 空格 = 且，中文逗号 = 或（和目录/全库搜索同一套规则）
  const query = parseQuery(keyword.value)
  return list.filter((group) => {
    if (mode.value === 1 && [0, 1, 2].some((i) => hasSlot(group, i))) return false
    if (mode.value === 2 && hasSlot(group, 2)) return false
    if (mode.value === 3 && hasSlot(group, 1)) return false
    if (mode.value === 4 && hasSlot(group, 0)) return false
    if (query.length === 0) return true
    return matchesQuery(`${group.title} ${group.codes.join(' ')}`, query)
  })
})

const percent = (have: number, total: number) => (total === 0 ? 0 : Math.round((have / total) * 100))
const pickedCount = computed(() => picked.value.size)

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

async function loadChecks() {
  try {
    checks.value = await checkList()
  } catch (err) {
    toastError(err, '读校核文件列表失败')
  }
}

/** 按品种的总览（有/缺校核文件）。 */
const overview = ref<CheckOverview[]>([])

/** 校核文件抽屉里的搜索词（品种 / 组 / 零件名一起搜）。 */
const checkKeyword = ref('')

/** 只看缺校核文件的品种。 */
const onlyMissing = ref(false)

/** 抽屉里显示的行：缺的排前面，可只显示缺的，再按搜索词过滤。 */
const shownOverview = computed(() => {
  // 空格 = 且，中文逗号 = 或（和目录、挂图进度用同一套规则）
  const query = parseQuery(checkKeyword.value)
  return overview.value
    .filter((row) => !onlyMissing.value || !row.hasFile)
    .filter(
      (row) =>
        query.length === 0 ||
        matchesQuery(`${row.variety} ${row.group} ${row.name}`, query)
    )
    .slice()
    .sort((a, b) => Number(a.hasFile) - Number(b.hasFile) || a.variety.localeCompare(b.variety))
})

/** 搜索命中的条数（0 = 没搜）。 */
const checkHits = computed(() => shownOverview.value.length)

async function loadOverview() {
  try {
    overview.value = await checkOverview()
  } catch (err) {
    toastError(err, '读校核文件总览失败')
  }
}

// ---- AI 识别（弹窗自己管流程，这里只管「能不能点」和入口） ----
const aiReady = ref(false)
const aiMessage = ref('')
const showAi = ref(false)
const aiCode = ref('')
const aiGroup = ref('')
const aiHasFile = ref(false)

async function loadAi() {
  try {
    const config = await checkAiConfig()
    aiReady.value = config.ready
    aiMessage.value = config.message
  } catch {
    // 读配置失败不该拦住校核文件本身，只是 AI 按钮不可用
    aiReady.value = false
    aiMessage.value = '读不到 AI 配置'
  }
}

function openAi(row: CheckOverview) {
  aiCode.value = row.sample
  aiGroup.value = row.group
  aiHasFile.value = row.hasFile
  showAi.value = true
}

/** 保存成功后刷新两处：列表（文件名/行列数）与总览（已有/缺）。 */
async function onAiSaved() {
  await loadChecks()
  await loadOverview()
}

/** 打开抽屉时才读一次配置：不打开就发请求，启动时会白等。 */
async function onDrawerOpen() {
  await Promise.all([loadOverview(), loadAi()])
}

/** 一行的「导入 / 替换」：用这个品种的第一个编号当归属。 */
async function importFor(row: CheckOverview) {
  checkCode.value = row.variety
  await doImportCheck()
  await loadOverview()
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
  await loadOverview()
}

/** 导入：选一个 JSON（格式见 prompt.md），按输入编号的组存。 */
async function doImportCheck() {
  const code = checkCode.value.trim()
  if (!code) {
    app.setStatus('先填一个编号（决定这份校核文件归哪个组）', 'error')
    return
  }
  try {
    const picked = await openDialog({
      multiple: false,
      filters: [{ name: '校核 JSON', extensions: ['json'] }]
    })
    if (!picked || Array.isArray(picked)) return
    const row = await checkImport(code, picked)
    await loadChecks()
    toastOk(`已导入校核文件：${row.group || row.variety} 组 · ${row.columns} 列 / ${row.rows} 行（同页共用）`)
  } catch (err) {
    toastError(err, '导入校核文件失败')
  }
}

async function doDeleteCheck(row: CheckRow) {
  const ok = await confirmAction(`删掉校核文件 ${row.file}？（不可恢复）`, {
    title: '删除校核文件',
    confirmText: '删除'
  })
  if (!ok) return
  try {
    await checkDelete(row.file)
    await loadChecks()
    await loadOverview()
    toastOk('已删除')
  } catch (err) {
    toastError(err, '删除失败')
  }
}

/** 点一个编号：分组模式下是勾选，平时跳去目录看原图（旧版就是这个分工）。 */
function onCode(code: string) {
  if (!groupMode.value) {
    app.requestNav({ tool: 'catalog', code })
    return
  }
  const next = new Set(picked.value)
  if (next.has(code)) next.delete(code)
  else next.add(code)
  picked.value = next
}

/** 分组模式下的三个操作（作用在勾选的编号上）。 */
async function groupAction(kind: 'merge' | 'split' | 'auto') {
  const codes = [...picked.value]
  if (codes.length === 0) {
    app.setStatus('先在卡片上点编号勾选', 'error')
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

/** 组内去重：先出清单再确认（旧版 plan_group_dedupe 的流程）。 */
async function dedupe(group: GroupCoverage) {
  const first = group.codes[0]
  if (!first) return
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

const HINT = computed(() =>
  groupMode.value
    ? `点编号勾选 · 已勾 ${pickedCount.value} 个 · 再选「并成一组 / 各自独立 / 恢复自动」`
    : '点编号打开目录看原图 · 打开「分组」可以勾选后并组 / 拆组'
)

onMounted(() => {
  void reload()
  // 校核文件抽屉里的「按品种总览」：进页面就先算好，打开抽屉立刻有数
  void loadChecks()
  void loadOverview()
})
</script>

<template>
  <div class="view">
    <div class="toolbar wrap">
      <el-button :icon="Refresh" :loading="loading" @click="reload">刷新</el-button>
      <el-radio-group v-model="mode" size="small">
        <el-radio-button v-for="item in MODES" :key="item.value" :value="item.value">
          {{ item.label }}
        </el-radio-button>
      </el-radio-group>
      <el-input
        v-model="keyword"
        size="small"
        placeholder="按编号 / 名称筛（空格=且，中文逗号=或）"
        clearable
        class="search"
      />
      <el-checkbox v-model="groupMode" border size="small">分组</el-checkbox>
      <template v-if="groupMode">
        <el-button size="small" :disabled="pickedCount < 2" @click="groupAction('merge')">
          并成一组
        </el-button>
        <el-button size="small" :disabled="pickedCount === 0" @click="groupAction('split')">
          各自独立
        </el-button>
        <el-button size="small" :disabled="pickedCount === 0" @click="groupAction('auto')">
          恢复自动
        </el-button>
        <el-button size="small" text :disabled="pickedCount === 0" @click="picked = new Set()">
          清空勾选
        </el-button>
      </template>
      <span class="fill" />
      <span class="hint">
        {{ groups.length }} 组 · 缺 {{ board?.missing ?? 0 }} 条 · 完成度
        {{ Math.round((board?.ratio ?? 0) * 100) }}%
      </span>
      <el-button :icon="Upload" size="small" @click="doExportMissing">导出缺图清单</el-button>
      <el-button size="small" @click="showChecks = true">
        校核文件（{{ checks.length }}）
      </el-button>
    </div>

    <div class="hint-line">{{ HINT }}</div>

    <el-skeleton v-if="!board" :rows="4" animated class="pad" />
    <div v-else class="content scroll">
      <el-card shadow="never" class="summary">
        <div class="stats">
          <div class="stat">
            <span class="num">{{ board.total }}</span>
            <span class="label">目录编号</span>
          </div>
          <div class="stat">
            <span class="num ok">{{ board.any }}</span>
            <span class="label">至少有一张图</span>
          </div>
          <div class="stat">
            <span class="num warn">{{ board.missing }}</span>
            <span class="label">一张都没有</span>
          </div>
          <div class="stat">
            <span class="num">{{ Math.round(board.ratio * 100) }}%</span>
            <span class="label">三栏完成度</span>
          </div>
        </div>
        <div class="slots">
          <div v-for="(slot, i) in board.slotNames" :key="slot" class="slot">
            <span class="slot-name">{{ slot }}</span>
            <el-progress
              :percentage="percent(board.slotHave[i], board.total)"
              :stroke-width="8"
              :show-text="false"
              class="bar"
            />
            <span class="slot-num mono">{{ board.slotHave[i] }} / {{ board.total }}</span>
          </div>
        </div>
      </el-card>

      <div class="grid">
        <div
          v-for="group in groups"
          :key="group.key"
          class="card"
          :class="{
            full:
              hasSlot(group, 0) &&
              hasSlot(group, 1) &&
              (group.slotHave[2] ?? 0) > 0,
            empty: !hasSlot(group, 0) && !hasSlot(group, 1) && (group.slotHave[2] ?? 0) === 0
          }"
        >
          <div class="card-head">
            <span class="page mono">{{ group.page > 0 ? `P${group.page}` : '无页次' }}</span>
            <span class="count">{{ group.codes.length }} 个编号</span>
            <span v-if="group.manual" class="manual">手动</span>
            <span class="fill" />
            <span class="marks" :title="`标准件 / 技术条件 / 规格`">
              <i v-for="(slot, i) in board.slotNames" :key="slot" :class="{ on: hasSlot(group, i) }">
                {{ hasSlot(group, i) ? '✓' : '·' }}
              </i>
            </span>
            <!-- 去重按钮固定在最右：以前它跟在「图来自 X」后面，字一多就被挤出卡片 -->
            <el-button class="dedupe" size="small" text @click="dedupe(group)">去重…</el-button>
          </div>
          <div v-if="group.source" class="from" :title="`这一组的图存在 ${group.source} 的目录里`">
            图来自 {{ group.source }}
          </div>
          <div class="chips">
            <button
              v-for="code in group.codes"
              :key="code"
              class="code-chip mono"
              :class="{
                picked: picked.has(code),
                source: group.source === code
              }"
              :title="
                groupMode
                  ? '勾选这个编号（再点一次取消）'
                  : `打开目录看 ${code}${group.source === code ? '（这一组的图存在它目录里）' : ''}`
              "
              @click="onCode(code)"
            >
              {{ code }}
            </button>
          </div>
        </div>
      </div>
      <el-empty v-if="groups.length === 0" description="没有符合筛选的分组" :image-size="70" />
    </div>
    <!-- 校核文件：按品种一份，同组共用（这个页面既管挂图进度也管校核资料） -->
    <el-drawer v-model="showChecks" title="校核文件" size="680px" @open="onDrawerOpen">
      <div class="checks">
        <!-- 只看表格：顶部输入框 / 导入按钮已去掉（每行自己带导入/替换/删除） -->
        <div class="check-filter">
          <el-checkbox v-model="onlyMissing" size="small">只看缺的</el-checkbox>
          <span class="hint sep">·</span>
          <!-- 一个框同时搜品种 / 组 / 零件名：按组筛选那个下拉已经被这个替代 -->
          <el-input
            v-model="checkKeyword"
            size="small"
            clearable
            :prefix-icon="Search"
            placeholder="搜品种 / 组 / 零件名"
            class="check-search"
          />
          <span class="fill" />
          <span class="hint">
            共 {{ overview.length }} 个组（页）· 已有 {{ overview.filter((r) => r.hasFile).length }} ·
            缺 {{ overview.filter((r) => !r.hasFile).length }}<template v-if="checkKeyword.trim()">
              · 命中 {{ checkHits }}</template>
          </span>
        </div>
        <el-table :data="shownOverview" size="small" height="calc(100vh - 190px)" :row-key="(row: CheckOverview) => row.group">
          <el-table-column prop="group" label="组（= 一页）" width="110" />
          <el-table-column prop="variety" label="代表品种" width="90" />
          <el-table-column prop="name" label="零件名" min-width="140" show-overflow-tooltip />
          <el-table-column label="编号" width="60">
            <template #default="{ row }">{{ row.codes }}</template>
          </el-table-column>
          <el-table-column label="校核文件" width="100">
            <template #default="{ row }">
              <el-tag :type="row.hasFile ? 'success' : 'info'" size="small" effect="plain">
                {{ row.hasFile ? '已有' : '缺' }}
              </el-tag>
            </template>
          </el-table-column>
          <el-table-column label="操作" width="208">
            <template #default="{ row }">
              <el-tooltip
                :disabled="aiReady"
                :content="aiMessage || '先到 设置 → AI 识别 配好供应商'"
                placement="top"
              >
                <span>
                  <el-button
                    size="small"
                    text
                    type="success"
                    :disabled="!aiReady"
                    @click="openAi(row)"
                  >
                    AI 识别
                  </el-button>
                </span>
              </el-tooltip>
              <el-button size="small" text type="primary" @click="importFor(row)">
                {{ row.hasFile ? '替换…' : '导入…' }}
              </el-button>
              <el-button
                v-if="row.hasFile"
                size="small"
                text
                type="danger"
                @click="deleteFor(row)"
              >
                删除
              </el-button>
            </template>
          </el-table-column>
        </el-table>        <el-empty v-if="checks.length === 0" description="还没有校核文件" :image-size="70" />
      </div>
      <AiCheckDialog
        v-model="showAi"
        :code="aiCode"
        :group="aiGroup"
        :has-file="aiHasFile"
        @saved="onAiSaved"
      />
    </el-drawer>
  </div>
</template>

<style scoped>
.wrap {
  flex-wrap: wrap;
  row-gap: 4px;
}

.check-search {
  width: 220px;
}

.search {
  width: 240px;
}

.hint-line {
  flex: none;
  padding: 0 10px 4px;
  font-size: 11px;
  color: var(--hint-text);
}

.pad {
  padding: 16px;
}

.content {
  flex: 1;
  padding: 0 10px 10px;
  display: flex;
  flex-direction: column;
  gap: 10px;
}

.summary :deep(.el-card__body) {
  padding: 8px 12px;
}

/* 这两块都是「按内容高度」的东西：不给 flex: none 的话，在纵向 flex 里会被压成 2px */
.summary,
.grid {
  flex: none;
}

.stats {
  display: flex;
  gap: 26px;
  flex: none;
}

.stat {
  display: flex;
  flex-direction: column;
}

.stat .num {
  font-size: 20px;
  font-weight: 700;
  color: var(--accent-deep);
  line-height: 1.1;
}

.stat .num.ok {
  color: var(--spec-ok);
}

.stat .num.warn {
  color: var(--spec-attention);
}

.stat .label {
  font-size: 11px;
  color: var(--muted);
}

.slots {
  display: flex;
  gap: 18px;
  margin-top: 6px;
  flex-wrap: wrap;
}

.slot {
  display: flex;
  align-items: center;
  gap: 6px;
  min-width: 220px;
}

.slot-name {
  font-size: 11px;
  color: var(--muted);
  width: 52px;
  flex: none;
}

.slot .bar {
  width: 120px;
  flex: none;
}

.slot-num {
  font-size: 11px;
  color: var(--muted);
}

.grid {
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(320px, 1fr));
  gap: 8px;
}

/* 组与组之间靠顶条分色：全齐绿、缺图橙、一张没挂红（旧版同款，只靠 1px 边线看不出来） */
.card {
  display: flex;
  flex-direction: column;
  gap: 6px;
  padding: 8px 10px;
  border: 1px solid var(--border);
  border-top: 3px solid var(--spec-attention);
  border-radius: var(--radius-sm);
  background: var(--panel);
}

.card.full {
  border-top-color: var(--spec-ok);
}

.card.empty {
  border-top-color: var(--card-duplicate);
}

.card-head {
  display: flex;
  align-items: center;
  gap: 6px;
  font-size: 12px;
  min-width: 0;
}

.page {
  padding: 0 5px;
  border-radius: var(--radius-sm);
  background: var(--accent-soft);
  color: var(--accent-deep);
  font-size: 11px;
  font-weight: 700;
  flex: none;
}

.count {
  color: var(--muted);
  flex: none;
}

.manual {
  padding: 0 5px;
  border: 1px solid var(--accent);
  border-radius: var(--radius-sm);
  color: var(--accent);
  font-size: 11px;
  flex: none;
}

.marks {
  display: flex;
  gap: 2px;
  flex: none;
  font-size: 12px;
  color: var(--border);
  font-style: normal;
}

.marks i {
  font-style: normal;
  font-weight: 700;
}

.marks i.on {
  color: var(--spec-ok);
}

.from {
  font-size: 11px;
  color: var(--muted);
  overflow: hidden;
  white-space: nowrap;
  text-overflow: ellipsis;
  min-width: 0;
}

.dedupe {
  flex: none;
}

.chips {
  display: flex;
  flex-wrap: wrap;
  gap: 4px;
}

/* 编号按钮：分组模式下是勾选框，平时是「跳去目录」的入口 */
.code-chip {
  padding: 1px 7px;
  border: 1px solid var(--border);
  border-radius: var(--radius-sm);
  background: var(--panel);
  color: var(--text);
  font-size: 12.5px;
  line-height: 1.6;
  cursor: pointer;
}

.code-chip:hover {
  border-color: var(--accent);
  color: var(--accent-deep);
}

/* 这一组的数据来自它：底色轻轻标一下，不用多写字 */
.code-chip.source {
  background: var(--accent-soft);
}

.code-chip.picked {
  border-color: var(--accent);
  background: var(--accent);
  color: #fff;
}

.fill {
  flex: 1;
}
</style>
