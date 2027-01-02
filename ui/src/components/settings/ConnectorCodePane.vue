<script setup lang="ts">
/**
 * 设置 → 接插件代号：按公司维护接插件代号册（方案 A：左册架 + 右工作台）。
 *
 * 一册 = 一家公司 / 一套命名标准（首启内置吉利册：238 条，按线束代号前缀
 * CA / EN / EO / IP / RF / SO / DR 分成七组）。维护完以后，接插件属性弹窗里
 * 的「编号」可以直接从当前册里挑，选中后名称能自动带出来。
 *
 * 条目多（吉利册 238 条），所以工作台筛选条有「分组胶囊 + 搜索」两个筛子；
 * 草稿只持有一份，筛选只决定显示哪些行，不会改数据、也不会改动排序后的原数组。
 */
import { computed, nextTick, onMounted, ref } from 'vue'
import { Plus, Search } from '@element-plus/icons-vue'
import { open as openDialog, save as saveDialog } from '@tauri-apps/plugin-dialog'

import * as api from '../../api/connectorCode'
import type { ConnectorCodeBook } from '../../api/connectorCode'
import { copyText } from '../../api/clipboard'
import { readTextFile, writeTextFile } from '../../api/system'
import { useConnectorCodes } from '../../composables/useConnectorCodes'
import {
  blankCodeOf,
  blankEntry,
  bookToJson,
  codePrefix,
  entryGroup,
  filterEntries,
  minimalBookJson,
  newBookDraft,
  prefixOptions,
  sortedEntries
} from '../../ui/connectorCode'
import { confirmAction, toastError, toastOk } from '../../ui/feedback'
import CodebookRail from './CodebookRail.vue'
import CodebookWorkbench from './CodebookWorkbench.vue'

const { summaries, currentId, loading, reload, switchTo } = useConnectorCodes()

const draft = ref<ConnectorCodeBook | null>(null)
const busy = ref(false)
const dirty = ref(false)
const warnings = ref<string[]>([])

/** 工作台的筛子：线束代号前缀（分组胶囊） + 关键词。 */
const prefix = ref('')
const query = ref('')
const tableWrap = ref<HTMLElement | null>(null)

const books = computed(() => summaries.value)
const isCurrent = computed(() => Boolean(draft.value?.id) && currentId.value === draft.value?.id)
const dataPath = computed(
  () => `carre/data/connector-codes/${draft.value?.id || '<新册>'}.json`
)

const orderedEntries = computed(() => sortedEntries(draft.value))
const prefixes = computed(() => prefixOptions(draft.value?.entries ?? []))
const groupCounts = computed(() => {
  const counts = new Map<string, number>()
  for (const entry of draft.value?.entries ?? []) {
    const key = entryGroup(entry) || ''
    counts.set(key, (counts.get(key) ?? 0) + 1)
  }
  return counts
})
const visibleEntries = computed(() =>
  filterEntries(orderedEntries.value, prefix.value, query.value)
)
const visibleRows = computed(() => {
  const book = draft.value
  if (!book) return []
  return visibleEntries.value.map((row) => ({ row, index: book.entries.indexOf(row) }))
})
const visibleCount = computed(() => visibleEntries.value.length)
const totalCount = computed(() => draft.value?.entries.length ?? 0)
const hasFilter = computed(() => Boolean(prefix.value || query.value.trim()))

function countOf(item: string): number {
  return groupCounts.value.get(item === '其他' ? '' : item) ?? 0
}

async function focusRow(index: number) {
  await nextTick()
  const tr = tableWrap.value?.querySelector<HTMLElement>(`tr[data-row-index="${index}"]`)
  tr?.scrollIntoView({ block: 'nearest' })
  tr?.querySelector<HTMLInputElement>('.cb-code')?.focus()
}

async function loadBook(id: string) {
  draft.value = await api.book(id)
  dirty.value = false
  warnings.value = []
  prefix.value = ''
  query.value = ''
}

async function edit(id: string) {
  if (busy.value) return
  busy.value = true
  try {
    await loadBook(id)
  } catch (err) {
    toastError(err, '读接插件代号表失败')
  } finally {
    busy.value = false
  }
}

async function pickBook(id: string) {
  if (draft.value?.id === id) return
  await edit(id)
}

async function saveDraft() {
  if (!draft.value || busy.value) return
  if (!draft.value.entries.length) {
    toastError('这一册至少要有一条接插件代号：先点「加一条」再保存', '保存失败')
    return
  }
  const blank = blankCodeOf(draft.value.entries)
  if (blank >= 0) {
    const entry = draft.value.entries[blank]
    const which = entry.name ? `名称「${entry.name}」那条` : '空白那一条'
    query.value = ''
    prefix.value = ''
    await focusRow(blank)
    toastError(`${which}没写代号：代号是这册的键，不能空`, '保存失败')
    return
  }
  const wasNew = !draft.value.id
  busy.value = true
  try {
    const result = await api.saveBook({
      ...draft.value,
      name: (draft.value.name ?? '').trim() || draft.value.id || '新公司'
    })
    warnings.value = result.warnings
    draft.value = await api.book(result.id)
    dirty.value = false
    if (wasNew) await switchTo(result.id)
    else await reload()
    if (result.warnings.length) toastOk(`已保存；有 ${result.warnings.length} 条提醒`)
    else toastOk(wasNew ? '已新建并设为当前接插件代号表' : '已保存')
  } catch (err) {
    toastError(err, '保存接插件代号表失败')
  } finally {
    busy.value = false
  }
}

async function createBook() {
  if (busy.value) return
  draft.value = newBookDraft()
  dirty.value = true
  warnings.value = []
  prefix.value = ''
  query.value = ''
  toastOk('已新建草稿：填好第一条代号后点「保存这一册」')
  await focusRow(0)
}

async function useBook(id: string) {
  if (busy.value) return
  busy.value = true
  try {
    await switchTo(id)
    if (draft.value?.id !== id) await loadBook(id)
    toastOk('已切换当前接插件代号表')
  } catch (err) {
    toastError(err, '切换失败')
  } finally {
    busy.value = false
  }
}

async function copyExample() {
  try {
    await copyText(minimalBookJson())
    toastOk('已复制最小示例 JSON')
  } catch (err) {
    toastError(err, '复制失败')
  }
}

async function exportBook(book: ConnectorCodeBook) {
  if (!book.id) {
    toastError('这是还没保存的新代号表：先保存这一册，再导出', '无法导出')
    return
  }
  try {
    const path = await saveDialog({
      defaultPath: `${book.id}.json`,
      filters: [{ name: 'JSON', extensions: ['json'] }]
    })
    if (!path) return
    await writeTextFile(path, bookToJson(book))
    toastOk(`已导出：${path}`)
  } catch (err) {
    toastError(err, '导出失败')
  }
}

async function importBook() {
  if (busy.value) return
  try {
    const picked = await openDialog({
      multiple: false,
      filters: [{ name: 'JSON', extensions: ['json'] }]
    })
    if (!picked || Array.isArray(picked)) return
    const text = await readTextFile(picked)
    const made = await api.importBook(text)
    await reload()
    await edit(made.id)
    toastOk(`已导入「${made.name || made.id}」：${made.entries.length} 条`)
  } catch (err) {
    toastError(err, '导入失败')
  }
}

async function removeBook(book: api.ConnectorCodeBookSummary) {
  if (busy.value) return
  if (book.current) {
    toastError('这一册正在用：先切到别的册子再删', '删除失败')
    return
  }
  const ok = await confirmAction(
    `删掉接插件代号表「${book.name}」？会把 ${book.count} 条挪进回收目录，可在回收站「代号册」还原。`,
    {
      title: '删掉这一册',
      danger: true,
      confirmText: '删掉'
    }
  )
  if (!ok) return
  busy.value = true
  try {
    const landed = await api.deleteBook(book.id)
    if (draft.value?.id === book.id) {
      draft.value = null
      dirty.value = false
    }
    await reload()
    toastOk(`已挪进回收站「代号册」：${landed}`)
  } catch (err) {
    toastError(err, '删除失败')
  } finally {
    busy.value = false
  }
}

async function addEntry() {
  if (!draft.value || busy.value) return
  // 在筛选时加一条：把新的那条分组对齐当前分类，省得加完看不见
  const entry = blankEntry()
  if (prefix.value && prefix.value !== '其他') {
    entry.group = prefix.value
    if (/^[A-Za-z][A-Za-z0-9_-]*$/.test(prefix.value)) entry.code = prefix.value
  }
  const index = draft.value.entries.length
  draft.value.entries.push(entry)
  dirty.value = true
  // 清掉关键词，避免新条目被搜索挡住；分组筛子仍保留（上面已对齐）
  query.value = ''
  await focusRow(index)
}

function removeEntry(index: number) {
  if (!draft.value) return
  draft.value.entries.splice(index, 1)
  dirty.value = true
}

function touch() {
  dirty.value = true
}

/** 当前筛出来的一条按哪组展示：优先显式「分组」，否则自动识别代号前缀。 */
function prefixOf(row: { code?: string; group?: string }): string {
  return entryGroup(row) || '—'
}

/** 分组输入框的占位：提示留空时会自动识别成什么。 */
function groupPlaceholder(row: { code?: string }): string {
  const auto = codePrefix(row.code)
  return auto ? `自动（${auto}）` : '自动'
}

onMounted(async () => {
  await reload()
  const id = currentId.value || books.value[0]?.id
  if (id) await edit(id)
})
</script>

<template>
  <CodebookWorkbench :ready="Boolean(draft)">
    <template #rail>
      <CodebookRail
        :books="books"
        :selected-id="draft?.id || ''"
        :loading="loading"
        :busy="busy"
        @pick="pickBook"
        @use="useBook"
        @remove="removeBook"
        @create="createBook"
        @import="importBook"
      />
    </template>

    <template #empty>
      {{ loading ? '正在读取接插件代号册…' : '从左侧选择一册接插件代号，或点「新建一册」开始。' }}
    </template>

    <template #head>
      <template v-if="draft">
        <div class="cb-head-top">
          <div class="cb-title-box">
            <input
              v-model="draft.name"
              class="cb-title-input"
              placeholder="公司 / 代号册名称（如：吉利）"
              @input="touch"
            />
            <input
              v-model="draft.note"
              class="cb-desc-input"
              placeholder="备注：这套代号表的适用范围 / 来源说明（可空）"
              @input="touch"
            />
          </div>
          <div class="cb-actions">
            <span v-if="dirty" class="cb-dirty"><i></i>未保存</span>
            <span v-if="isCurrent" class="cb-current"><i></i>当前在用</span>
            <span v-else-if="!draft.id" class="cb-new">新草稿</span>
            <el-button
              v-else
              size="small"
              type="primary"
              plain
              :loading="busy"
              @click="useBook(draft.id)"
            >
              设为当前
            </el-button>
            <el-button size="small" text title="复制最小示例 JSON" @click="copyExample">
              复制示例
            </el-button>
            <el-button size="small" @click="exportBook(draft)">导出 JSON</el-button>
            <el-button
              size="small"
              type="primary"
              :disabled="!dirty"
              :loading="busy"
              @click="saveDraft"
            >
              保存这一册
            </el-button>
          </div>
        </div>
        <div class="cb-meta">
          <span>接插件代号 · 共 {{ totalCount }} 条</span>
          <span>来源：{{ draft.source || '自建' }}</span>
          <span class="cb-path">{{ dataPath }}</span>
        </div>
      </template>
    </template>

    <template #toolbar>
      <template v-if="draft">
        <el-input
          v-model="query"
          size="small"
          clearable
          :prefix-icon="Search"
          placeholder="搜索代号 / 名称 / 备注"
          class="cb-search"
        />
        <div class="cb-chips">
          <button type="button" class="cb-chip" :class="{ on: !prefix }" @click="prefix = ''">
            全部 <em>{{ totalCount }}</em>
          </button>
          <button
            v-for="item in prefixes"
            :key="item"
            type="button"
            class="cb-chip"
            :class="{ on: prefix === item }"
            @click="prefix = item"
          >
            {{ item === '其他' ? '未分组' : item }} <em>{{ countOf(item) }}</em>
          </button>
        </div>
        <span class="cb-count cb-push">
          <template v-if="hasFilter">筛出 {{ visibleCount }} / 共 {{ totalCount }} 条</template>
          <template v-else>共 {{ totalCount }} 条</template>
        </span>
        <el-button size="small" type="primary" :icon="Plus" @click="addEntry">
          加一条
        </el-button>
      </template>
    </template>

    <template v-if="draft">
      <div v-if="warnings.length" class="cb-warns">
        <b>存下去了，但这几条要看一眼：</b>
        <div v-for="warn in warnings" :key="warn" class="cb-warn-line">{{ warn }}</div>
      </div>

      <div ref="tableWrap" class="cb-table-wrap">
        <table class="cb-table connector">
          <colgroup>
            <col style="width: 104px" />
            <col style="width: 98px" />
            <col />
            <col style="width: 132px" />
            <col style="width: 36px" />
          </colgroup>
          <thead>
            <tr>
              <th>代号</th>
              <th>分组</th>
              <th>名称 / 用途（连接对象）</th>
              <th>备注（车型 / 配置）</th>
              <th class="center" title="删除这一条">删</th>
            </tr>
          </thead>
          <tbody>
            <tr
              v-for="{ row, index } in visibleRows"
              :key="index"
              :data-row-index="index"
            >
              <td>
                <input
                  v-model="row.code"
                  class="cb-cell mono cb-code"
                  placeholder="CA01 / CA-01"
                  spellcheck="false"
                  @input="touch"
                />
              </td>
              <td>
                <input
                  v-model="row.group"
                  class="cb-cell"
                  :placeholder="groupPlaceholder(row)"
                  :title="`当前分组：${prefixOf(row)}`"
                  @input="touch"
                />
              </td>
              <td>
                <input
                  v-model="row.name"
                  class="cb-cell"
                  placeholder="发动机控制模块线束连接器"
                  @input="touch"
                />
              </td>
              <td>
                <input
                  v-model="row.note"
                  class="cb-cell"
                  placeholder="两厢 / 三厢 / 带天窗"
                  @input="touch"
                />
              </td>
              <td class="center">
                <button
                  type="button"
                  class="cb-del"
                  title="删掉这一条"
                  aria-label="删掉这一条"
                  @click="removeEntry(index)"
                >
                  ×
                </button>
              </td>
            </tr>
            <tr v-if="!visibleRows.length">
              <td colspan="5">
                <div class="cb-row-empty">
                  {{
                    hasFilter
                      ? '没有匹配的接插件代号，换个关键词或清空筛选'
                      : '这一册还没有条目，点「加一条」开始填'
                  }}
                </div>
              </td>
            </tr>
          </tbody>
        </table>
      </div>
    </template>

    <template #foot>
      <span class="left">
        「分组」可留空：留空按代号开头字母自动识别（<code>CA01</code> / <code>CA-01</code> →
        <code>CA</code>）；带连接符或分组名与代号前缀不一致时直接填这里。保存会自动去重（不分大小写）。
      </span>
      <span class="right">中文键 JSON · 接插件实例唯一性由内置 id 保证</span>
    </template>
  </CodebookWorkbench>
</template>

<style scoped>
/* 版式在 CodebookWorkbench 里统一维护；这里只放本页特有内容（暂无）。 */
</style>