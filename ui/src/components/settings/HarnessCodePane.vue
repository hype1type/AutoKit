<script setup lang="ts">
/**
 * 设置 → 线束代号：按公司维护线束代号册（方案 A：左册架 + 右工作台）。
 *
 * 一册 = 一家公司 / 一套命名标准（首启内置吉利册：CA / EN / EO / IP / SO / DR / RF）。
 * 新建线束时从当前册选代号；接插件编号按「线束代号 + 两位序号」自动生成
 * （如 EN03 / EN35），线束号本身可重复，靠内置 id 区分唯一。
 */
import { computed, nextTick, onMounted, ref } from 'vue'
import { Plus, Search } from '@element-plus/icons-vue'
import { open as openDialog, save as saveDialog } from '@tauri-apps/plugin-dialog'

import * as api from '../../api/harnessCode'
import type { HarnessCodeBook } from '../../api/harnessCode'
import { copyText } from '../../api/clipboard'
import { readTextFile, writeTextFile } from '../../api/system'
import { useHarnessCodes } from '../../composables/useHarnessCodes'
import {
  blankCodeOf,
  blankEntry,
  bookToJson,
  connectorCodeSample,
  minimalBookJson,
  newBookDraft
} from '../../ui/harnessCode'
import { confirmAction, toastError, toastOk } from '../../ui/feedback'
import CodebookRail from './CodebookRail.vue'
import CodebookWorkbench from './CodebookWorkbench.vue'

const { summaries, currentId, loading, reload, switchTo } = useHarnessCodes()

const draft = ref<HarnessCodeBook | null>(null)
const busy = ref(false)
const dirty = ref(false)
const warnings = ref<string[]>([])

const query = ref('')
const tableWrap = ref<HTMLElement | null>(null)

const books = computed(() => summaries.value)
const isCurrent = computed(() => Boolean(draft.value?.id) && currentId.value === draft.value?.id)
const dataPath = computed(() => `carre/data/harness-codes/${draft.value?.id || '<新册>'}.json`)

const totalCount = computed(() => draft.value?.entries.length ?? 0)
const visibleRows = computed(() => {
  const book = draft.value
  if (!book) return []
  const q = query.value.trim().toLowerCase()
  const rows: Array<{ row: HarnessCodeBook['entries'][number]; index: number }> = []
  book.entries.forEach((row, index) => {
    if (q) {
      const hay = [row.code, row.name, row.note].filter(Boolean).join(' ').toLowerCase()
      if (!hay.includes(q)) return
    }
    rows.push({ row, index })
  })
  return rows
})
const visibleCount = computed(() => visibleRows.value.length)
const hasFilter = computed(() => Boolean(query.value.trim()))

/** 编辑区里第一条有效代号：用它拼「EN03 / EN35」这种编号示例。 */
const exampleBase = computed(() => {
  const hit = draft.value?.entries.find((entry) => entry.code.trim())
  return hit?.code.trim() || 'EN'
})
const example3 = computed(() => connectorCodeSample(exampleBase.value, 3))
const example35 = computed(() => connectorCodeSample(exampleBase.value, 35))

function preview(code: string | undefined, serial: number): string {
  const base = (code ?? '').trim() || 'EN'
  return connectorCodeSample(base, serial)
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
  query.value = ''
}

async function edit(id: string) {
  if (busy.value) return
  busy.value = true
  try {
    await loadBook(id)
  } catch (err) {
    toastError(err, '读线束代号表失败')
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
    toastError('这一册至少要有一条线束代号：先点「加一条」再保存', '保存失败')
    return
  }
  const blank = blankCodeOf(draft.value.entries)
  if (blank >= 0) {
    const entry = draft.value.entries[blank]
    const which = entry.name ? `名称「${entry.name}」那条` : '空白那一条'
    query.value = ''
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
    else toastOk(wasNew ? '已新建并设为当前线束代号表' : '已保存')
  } catch (err) {
    toastError(err, '保存线束代号表失败')
  } finally {
    busy.value = false
  }
}

async function createBook() {
  if (busy.value) return
  draft.value = newBookDraft()
  dirty.value = true
  warnings.value = []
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
    toastOk('已切换当前线束代号表')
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

async function exportBook(book: HarnessCodeBook) {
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

async function removeBook(book: api.HarnessCodeBookSummary) {
  if (busy.value) return
  if (book.current) {
    toastError('这一册正在用：先切到别的册子再删', '删除失败')
    return
  }
  const ok = await confirmAction(`删掉线束代号表「${book.name}」？会把 ${book.count} 条挪进回收目录。`, {
    title: '删掉这一册',
    danger: true,
    confirmText: '删掉'
  })
  if (!ok) return
  busy.value = true
  try {
    const landed = await api.deleteBook(book.id)
    if (draft.value?.id === book.id) {
      draft.value = null
      dirty.value = false
    }
    await reload()
    toastOk(`已挪进回收目录：${landed}`)
  } catch (err) {
    toastError(err, '删除失败')
  } finally {
    busy.value = false
  }
}

async function addEntry() {
  if (!draft.value || busy.value) return
  const index = draft.value.entries.length
  draft.value.entries.push(blankEntry())
  dirty.value = true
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
      {{ loading ? '正在读取线束代号册…' : '从左侧选择一册线束代号，或点「新建一册」开始。' }}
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
          <span>线束代号 · 共 {{ totalCount }} 条</span>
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
          placeholder="搜索代号 / 线束名称 / 备注"
          class="cb-search"
        />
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
        <table class="cb-table harness">
          <colgroup>
            <col style="width: 38px" />
            <col style="width: 86px" />
            <col />
            <col style="width: 168px" />
            <col style="width: 156px" />
            <col style="width: 34px" />
          </colgroup>
          <thead>
            <tr>
              <th class="center">#</th>
              <th>代号</th>
              <th>线束名称</th>
              <th>接插件编号预览</th>
              <th>备注</th>
              <th class="center" title="删除这一条">删</th>
            </tr>
          </thead>
          <tbody>
            <tr
              v-for="{ row, index } in visibleRows"
              :key="index"
              :data-row-index="index"
            >
              <td class="center">{{ index + 1 }}</td>
              <td>
                <input
                  v-model="row.code"
                  class="cb-cell mono cb-code"
                  placeholder="EN"
                  spellcheck="false"
                  @input="touch"
                />
              </td>
              <td>
                <input
                  v-model="row.name"
                  class="cb-cell"
                  placeholder="发动机线束"
                  @input="touch"
                />
              </td>
              <td>
                <div class="cb-auto-chips">
                  <span class="cb-auto-chip">{{ preview(row.code, 3) }}</span>
                  <span class="cb-auto-chip">{{ preview(row.code, 35) }}</span>
                </div>
              </td>
              <td>
                <input
                  v-model="row.note"
                  class="cb-cell"
                  placeholder="机型限制 / 包含范围"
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
              <td colspan="6">
                <div class="cb-row-empty">
                  {{
                    hasFilter
                      ? '没有匹配的线束代号，换个关键词或清空搜索'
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
        接插件自动编号 = 线束代号 + 两位序号（示例 <code>{{ example3 }}</code>、<code>{{ example35 }}</code>，取自
        <code>{{ exampleBase }}</code>）；线束代号允许重复，唯一性由内置 id 保证。
      </span>
      <span class="right">中文键 JSON · 保存自动去重</span>
    </template>
  </CodebookWorkbench>
</template>

<style scoped>
/* 版式在 CodebookWorkbench 里统一维护；这里只放本页特有内容（暂无）。 */
</style>