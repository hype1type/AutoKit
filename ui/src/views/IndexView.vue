<script setup lang="ts">
/**
 * 反查（电气组）：从图号 / 编号 / 线号 / 位号，找回它在系统里的哪条线束、哪一页、哪个位置。
 *
 * 这是**唯一一页要一次看全部线束**的界面 —— 孔位、导线、物料都围着一条线束，
 * 而反查的问题天生跨线束：「这张图上画了谁」「这个件在哪几条线束上」。
 * 所以索引由后端一次建好（`harness/sheets.rs`），这里只过滤和显示。
 *
 * 界面上只做两件事，判断一条都不做：
 *  1. 过滤（关键词 + 分类）—— 纯函数在 `ui/harnessIndex.ts`；
 *  2. 跳转（点接插件 → 线束视图选中它）—— 走 `app.requestNav`，不自己切视图。
 */
import { computed, onMounted, ref, watch } from 'vue'
import { Refresh, Search } from '@element-plus/icons-vue'

import { harnessIndex, type IndexDoc, type IndexEntryRow } from '../api/harness'
import ListPane from '../components/common/ListPane.vue'
import { mcpEventMatchesProject, useMcpRefresh } from '../composables/useMcpRefresh'
import { useAppStore } from '../stores/app'
import { isAndroidClient } from '../ui/platform'
import { toastError } from '../ui/feedback'
import {
  INDEX_KINDS,
  entryTone,
  filterEntries,
  kindCounts,
  sheetsText
} from '../ui/harnessIndex'

const app = useAppStore()

const doc = ref<IndexDoc | null>(null)
const busy = ref(false)
/** 关键词：图号 / 接插件编号 / 线号 / 位号 / 器件名 / 图页，什么都行。 */
const query = ref('')
/** 分类过滤：空 = 全部。 */
const kind = ref('')

const byQuery = computed(() => filterEntries(doc.value?.entries ?? [], query.value))
const counts = computed(() => kindCounts(byQuery.value))
const rows = computed(() => filterEntries(doc.value?.entries ?? [], query.value, kind.value))

/** 图纸清单跟着关键词走：搜「HX-0101-00」时只剩这一张图。 */
const sheets = computed(() => {
  const word = query.value.trim().toLowerCase()
  const list = doc.value?.sheets ?? []
  if (!word) return list
  return list.filter((sheet) => String(sheet.code ?? '').toLowerCase().includes(word))
})

const problems = computed(() => doc.value?.problems ?? [])

async function load(): Promise<void> {
  if (busy.value) return
  busy.value = true
  try {
    doc.value = await harnessIndex()
  } catch (err) {
    toastError(err, '建反查索引')
  } finally {
    busy.value = false
  }
}

/** 点一行：能定位到接插件的就跳过去，其余的把关键词填成它（图纸 → 看这张图上有谁）。 */
function openEntry(entry: IndexEntryRow): void {
  if (entry.harnessId && entry.connector) {
    void app.requestNav({ tool: 'harness', harnessId: entry.harnessId, connector: entry.connector })
    return
  }
  query.value = entry.title
}

function focusSheet(code: string): void {
  query.value = code
}

/**
 * 跨库搜索跳过来时带着关键词（导线 / 图纸 / 器件没有单条详情，只能筛）。
 *
 * 已经在本页时 `onMounted` 不会再跑，所以另挂一个 watch —— 否则第二次跳转
 * 什么都不会变，人会以为搜索坏了。
 */
function applyNav(): void {
  const intent = app.consumeNav('index')
  if (intent?.search) query.value = intent.search
}

useMcpRefresh((event) => {
  if (event.scope === 'harness' && mcpEventMatchesProject(event, app.projectId)) void load()
})

onMounted(async () => {
  // 竖屏平板：先把左侧「图纸」栏收成窄轨，把宽度让给右边的反查结果表。
  if (isAndroidClient() && window.innerWidth <= 900 && app.paneFolded.index !== true) {
    void app.setPaneFolded('index', true)
  }
  await load()
  applyNav()
})

watch(
  () => app.pendingNav,
  (intent) => {
    if (intent?.tool === 'index') applyNav()
  }
)
</script>

<template>
  <div class="view">
    <div class="toolbar">
      <el-input
        v-model="query"
        size="small"
        clearable
        placeholder="搜图号 / 接插件编号 / 线号 / 器件位号"
        style="max-width: 380px"
      >
        <template #prefix>
          <el-icon><Search /></el-icon>
        </template>
      </el-input>
      <el-radio-group v-model="kind" size="small">
        <el-radio-button value="">全部 {{ byQuery.length }}</el-radio-button>
        <el-radio-button v-for="item in INDEX_KINDS" :key="item" :value="item">
          {{ item }} {{ counts[item] ?? 0 }}
        </el-radio-button>
      </el-radio-group>
      <span class="fill" />
      <span v-if="doc" class="count">
        {{ doc.entries.length }} 条 · {{ doc.sheets.length }} 张图
      </span>
      <el-button size="small" :icon="Refresh" :loading="busy" @click="load">重建索引</el-button>
    </div>

    <div class="body">
      <ul v-if="problems.length" class="problems">
        <li v-for="text in problems" :key="text">{{ text }}</li>
      </ul>

      <div class="panes" :class="{ 'pane-folded': app.paneFolded.index === true }">
        <ListPane tool-id="index" title="图纸" :count="sheets.length">
          <div class="sheet-list scroll">
            <article
              v-for="sheet in sheets"
              :key="sheet.code"
              class="sheet"
              :class="{ active: query.trim() === sheet.code }"
              @click="focusSheet(sheet.code)"
            >
              <div class="line">
                <span class="code mono">{{ sheet.code }}</span>
                <span class="fill" />
                <span class="count">{{ sheet.connectors }} 接插件</span>
              </div>
              <div class="line sub">
                <span>{{ sheet.harnesses.join(' / ') || '没接线束' }}</span>
                <span class="fill" />
                <span>{{ sheet.wires }} 根线</span>
              </div>
            </article>
            <el-empty
              v-if="!sheets.length"
              :description="query ? '没有图号能对上' : '还没有接插件标了图页'"
              :image-size="70"
            />
          </div>
        </ListPane>

        <section class="pane result-pane">
          <header class="pane-head">
            <span class="pane-title">结果</span>
            <span class="count">{{ rows.length }}</span>
            <span class="fill" />
            <span class="hint-inline">点一行跳到线束；图纸行点了就筛这张图</span>
          </header>
          <div class="result-body">
            <el-table
              :data="rows"
              size="small"
              height="100%"
              empty-text="没有命中。试试图号、接插件编号（HX-0101.C01）或线号（W0001）"
              @row-click="openEntry"
            >
              <el-table-column label="类别" width="70">
                <template #default="{ row }">
                  <span class="kind" :class="`kind-${row.kind}`">{{ row.kind }}</span>
                </template>
              </el-table-column>
              <el-table-column label="名称" width="140">
                <template #default="{ row }">
                  <span class="mono">{{ row.title }}</span>
                </template>
              </el-table-column>
              <el-table-column prop="subtitle" label="说明" min-width="150" show-overflow-tooltip />
              <el-table-column label="线束" width="120">
                <template #default="{ row }">{{ row.harnessCode || '—' }}</template>
              </el-table-column>
              <el-table-column label="图页" min-width="170">
                <template #default="{ row }">
                  <span :class="['sheets', entryTone(row)]">{{ sheetsText(row.sheets) }}</span>
                </template>
              </el-table-column>
              <el-table-column label="位置 / 坐标" min-width="150" show-overflow-tooltip>
                <template #default="{ row }">{{ row.place || '—' }}</template>
              </el-table-column>
            </el-table>
          </div>
        </section>
      </div>
    </div>
  </div>
</template>

<style scoped>
.view {
  height: 100%;
  min-height: 0;
  display: flex;
  flex-direction: column;
  gap: 8px;
  padding: 10px 12px;
}

.toolbar {
  display: flex;
  align-items: center;
  gap: 8px;
  flex-wrap: wrap;
}

.fill {
  flex: 1;
}

.count,
.hint-inline {
  color: var(--hint-text);
  font-size: var(--font-size-xs);
}

.body {
  flex: 1;
  min-height: 0;
  display: flex;
  flex-direction: column;
  gap: 8px;
}

.problems {
  margin: 0;
  padding: 6px 10px;
  list-style: none;
  font-size: var(--font-size-sm);
  line-height: 1.7;
  color: var(--card-error);
  background: var(--card-bg-warn);
  border: 1px solid var(--card-error);
  border-radius: var(--radius-sm);
}

.panes.pane-folded {
  grid-template-columns: 26px 1fr;
}

html.is-android .panes.pane-folded {
  grid-template-columns: 44px minmax(0, 1fr);
}

.panes {
  flex: 1;
  min-height: 0;
  display: grid;
  grid-template-columns: 300px 1fr;
  gap: 10px;
}

.pane {
  min-height: 0;
  display: flex;
  flex-direction: column;
  gap: 6px;
  padding: 8px 10px;
  background: var(--panel);
  border: 1px solid var(--border);
  border-radius: var(--radius-sm);
}

.pane-head {
  display: flex;
  align-items: center;
  gap: 8px;
  font-size: var(--font-size-sm);
}

.pane-title {
  font-weight: var(--font-weight-semibold);
  color: var(--text);
}

.sheet-list {
  flex: 1;
  min-height: 0;
  overflow: auto;
}

.sheet {
  padding: 5px 8px;
  border-bottom: 1px solid var(--border);
  cursor: pointer;
}

.sheet:hover {
  background: var(--row-hover);
}

.sheet.active {
  background: var(--accent-soft);
}

.line {
  display: flex;
  align-items: center;
  gap: 6px;
  font-size: var(--font-size-sm);
}

.line.sub {
  margin-top: 2px;
  font-size: var(--font-size-xs);
  color: var(--muted);
}

.code {
  font-weight: var(--font-weight-semibold);
  color: var(--text);
}

.mono {
  font-family: var(--mono, ui-monospace, Consolas, monospace);
}

.result-pane {
  overflow: hidden;
}

/* el-table height=100% 必须放进独立的高度容器：否则和 pane-head 一起超过父级，底部行 / 滚动条会被裁掉 */
.result-body {
  flex: 1;
  min-width: 0;
  min-height: 0;
  overflow: hidden;
}

.kind {
  font-size: var(--font-size-xs);
  padding: 0 5px;
  border-radius: var(--radius-micro);
  border: 1px solid var(--border);
  color: var(--muted);
}

.kind-接插件 {
  color: var(--accent);
  border-color: var(--accent);
}

.kind-导线 {
  color: var(--guide);
  border-color: var(--guide);
}

.sheets {
  font-size: var(--font-size-sm);
}

.sheets.muted {
  color: var(--hint-text);
}
</style>
