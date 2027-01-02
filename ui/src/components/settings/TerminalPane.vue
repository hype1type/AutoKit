<script setup lang="ts">
/**
 * 设置 → 端子代号：选哪一册、改条目、导入导出（方案 A：左册架 + 右工作台）。
 *
 * 这一页只做一件事：**让「公司那一套写法」能换、能改、能带进带出**。
 * 孔位表那边的下拉与归一都读「当前那册」（`useTerminalBooks`），所以每次存盘 /
 * 切册 / 导入 / 删除之后都要 `reload`，否则孔位表还在用旧的那份 ——
 * 这是唯一会出现「改了没反应」的地方。
 *
 * 布局取舍：
 * 1. 左边是册架（选册 / 设为当前 / 新建 / 导入），右边是当前册的工作台：
 *    标题行可直接改名 / 备注，下面按「分组胶囊 + 搜索」筛条目，整册在表里行内编辑。
 * 2. 筛选只决定显示哪些行，保存的是整份 `draft`；空代号保存前会清掉筛选并把
 *    光标送回那一行的代号格。
 * 3. 别名撞车只是提示（用户要的「不严格」），存盘后列在表上方，不弹错误框。
 */
import { computed, nextTick, onMounted, ref } from 'vue'
import { Plus, Search } from '@element-plus/icons-vue'
import { open as openDialog, save as saveDialog } from '@tauri-apps/plugin-dialog'

import * as api from '../../api/terminal'
import type { TerminalBook, TerminalEntry } from '../../api/terminal'
import { copyText } from '../../api/clipboard'
import { readTextFile, writeTextFile } from '../../api/system'
import { useTerminalBooks } from '../../composables/useTerminalBooks'
import {
  blankCodeOf,
  blankEntry,
  bookToJson,
  minimalBookJson,
  newBookDraft,
  sortedEntries
} from '../../ui/terminalBook'
import { confirmAction, toastError, toastOk } from '../../ui/feedback'
import CodebookAliasesInput from './CodebookAliasesInput.vue'
import CodebookRail from './CodebookRail.vue'
import CodebookWorkbench from './CodebookWorkbench.vue'

/** 没有显式分组的条目归到这一档（筛选时单独一个「未分组」胶囊）。 */
const UNGROUPED = '__none__'

const { summaries, currentId, loading, reload, switchTo } = useTerminalBooks()

/** 正在编辑的那一册（整份副本：改完点保存才写盘）。 */
const draft = ref<TerminalBook | null>(null)
const busy = ref(false)
const dirty = ref(false)
const warnings = ref<string[]>([])

const query = ref('')
const groupFilter = ref('')
const tableWrap = ref<HTMLElement | null>(null)

const books = computed(() => summaries.value)
const isCurrent = computed(() => Boolean(draft.value?.id) && currentId.value === draft.value?.id)
const dataPath = computed(() => `carre/data/terminal-codes/${draft.value?.id || '<新册>'}.json`)

function groupKey(entry: TerminalEntry): string {
  return (entry.group ?? '').trim() || UNGROUPED
}

function groupLabel(key: string): string {
  return key === UNGROUPED ? '未分组' : key
}

/** 排序后的条目 + 它在原数组里的下标（删条目按原数组下标，排序后的位置不能拿来删）。 */
const orderedRows = computed(() => {
  const book = draft.value
  if (!book) return []
  return sortedEntries(book).map((row) => ({ row, index: book.entries.indexOf(row) }))
})

const groupChips = computed(() => {
  const counts = new Map<string, number>()
  for (const { row } of orderedRows.value) {
    const key = groupKey(row)
    counts.set(key, (counts.get(key) ?? 0) + 1)
  }
  return Array.from(counts, ([key, count]) => ({ key, label: groupLabel(key), count }))
})

const visibleRows = computed(() => {
  const key = groupFilter.value
  const q = query.value.trim().toLowerCase()
  return orderedRows.value.filter(({ row }) => {
    if (key && groupKey(row) !== key) return false
    if (!q) return true
    const hay = [
      row.code,
      row.name,
      row.group,
      row.kind,
      row.dir,
      row.note,
      row.wire == null ? '' : String(row.wire),
      ...(row.aliases ?? [])
    ]
      .filter(Boolean)
      .join(' ')
      .toLowerCase()
    return hay.includes(q)
  })
})

const totalCount = computed(() => draft.value?.entries.length ?? 0)
const visibleCount = computed(() => visibleRows.value.length)
const hasFilter = computed(() => Boolean(groupFilter.value || query.value.trim()))

async function focusRow(index: number) {
  await nextTick()
  const tr = tableWrap.value?.querySelector<HTMLElement>(`tr[data-row-index="${index}"]`)
  tr?.scrollIntoView({ block: 'nearest' })
  tr?.querySelector<HTMLInputElement>('.cb-code')?.focus()
}

/** 线径一格：空就是没建议值（`null`，不是 0）。 */
function wireText(entry: TerminalEntry): string {
  return typeof entry.wire === 'number' ? String(entry.wire) : ''
}

/**
 * 线径在 change（失焦 / 回车）时才转成数字：边敲边转会把刚输入的 "1." 立刻
 * 归一成 "1"，小数点半截就被吞掉。点「保存这一册」前失焦会先触发 change。
 */
function onWire(entry: TerminalEntry, event: Event) {
  const input = event.target as HTMLInputElement
  const raw = input.value.trim().replace(',', '.')
  const num = Number(raw)
  entry.wire = raw && Number.isFinite(num) && num > 0 ? num : null
  input.value = entry.wire == null ? '' : String(entry.wire)
  dirty.value = true
}

async function loadBook(id: string) {
  draft.value = await api.book(id)
  dirty.value = false
  warnings.value = []
  query.value = ''
  groupFilter.value = ''
}

async function edit(id: string) {
  if (busy.value) return
  busy.value = true
  try {
    await loadBook(id)
  } catch (err) {
    toastError(err, '读代号表失败')
  } finally {
    busy.value = false
  }
}

async function pickBook(id: string) {
  if (draft.value?.id === id) return
  await edit(id)
}

/** 把编辑区写回磁盘。别名冲突等提示在这一步拿回来，显示而不是弹窗。 */
async function saveDraft() {
  if (!draft.value || busy.value) return
  if (!draft.value.entries.length) {
    toastError('这一册至少要有一条代号：先点「加一条」再保存', '保存失败')
    return
  }
  // 代号是键：空的先挡在这里，别让它跑到后端去被静默丢掉
  const blank = blankCodeOf(draft.value.entries)
  if (blank >= 0) {
    const entry = draft.value.entries[blank]
    const which = entry.name ? `名称「${entry.name}」那条` : '空白那一条'
    query.value = ''
    groupFilter.value = ''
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
    else toastOk(wasNew ? '已新建并设为当前代号表' : '已保存')
  } catch (err) {
    toastError(err, '保存代号表失败')
  } finally {
    busy.value = false
  }
}

/** 新建一册：先编辑本地草稿，第一条代号填好点保存时才落盘（后端不接受空册）。 */
async function createBook() {
  if (busy.value) return
  draft.value = newBookDraft()
  dirty.value = true
  warnings.value = []
  query.value = ''
  groupFilter.value = ''
  toastOk('已新建草稿：填好第一条代号后点「保存这一册」')
  await focusRow(0)
}

/** 切到这一册：孔位表的认法立刻跟着变，工作台也同步切到这册。 */
async function useBook(id: string) {
  if (busy.value) return
  busy.value = true
  try {
    await switchTo(id)
    if (draft.value?.id !== id) await loadBook(id)
    toastOk('已切换当前代号表')
  } catch (err) {
    toastError(err, '切换失败')
  } finally {
    busy.value = false
  }
}

/** 把最小可导入 JSON 放进剪贴板，方便贴到外部文件里改完再导入。 */
async function copyExample() {
  try {
    await copyText(minimalBookJson())
    toastOk('已复制最小示例 JSON')
  } catch (err) {
    toastError(err, '复制失败')
  }
}

/** 导出成 JSON 文件（给同事 / 备份用；和磁盘上那份一个格式）。 */
async function exportBook(book: TerminalBook) {
  if (!book.id) {
    toastError('这是还没保存的新代号表：先填好第一条并保存，再导出', '无法导出')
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

/** 导入一份（撞名由后端自动加序号，不覆盖已有的）。 */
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

/** 删一册：进 `.trash/`，不真删。当前那册不许删（后端也拦，这里先说一声）。 */
async function removeBook(book: api.TerminalBookSummary) {
  if (busy.value) return
  if (book.current) {
    toastError('这一册正在用：先切到别的册子再删', '删除失败')
    return
  }
  const ok = await confirmAction(
    `删掉代号表「${book.name}」？会把 ${book.count} 条挪进回收目录，可在回收站「代号册」还原。`,
    {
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
      warnings.value = []
    }
    await reload()
    toastOk(`已挪进回收站「代号册」：${landed}`)
  } catch (err) {
    toastError(err, '删除失败')
  } finally {
    busy.value = false
  }
}

/** 加一条：按当前分组筛子 / 册内第一个分组落位，清掉关键词，光标直接落进代号格。 */
async function addRow() {
  if (!draft.value || busy.value) return
  const group =
    groupFilter.value && groupFilter.value !== UNGROUPED
      ? groupFilter.value
      : (draft.value.entries[0]?.group ?? '')
  const index = draft.value.entries.length
  draft.value.entries.push(blankEntry(group))
  dirty.value = true
  query.value = ''
  if (groupFilter.value === UNGROUPED) groupFilter.value = ''
  await focusRow(index)
}

function removeRow(index: number) {
  if (!draft.value) return
  const list = draft.value.entries
  if (index < 0 || index >= list.length) return
  list.splice(index, 1)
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
      {{ loading ? '正在读取端子代号册…' : '从左侧选择一册端子代号，或点「新建一册」开始。' }}
    </template>

    <template #head>
      <template v-if="draft">
        <div class="cb-head-top">
          <div class="cb-title-box">
            <input
              v-model="draft.name"
              class="cb-title-input"
              placeholder="公司 / 标准名称（如：吉利、DIN 72552）"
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
          <span>端子代号 · 共 {{ totalCount }} 条</span>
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
          placeholder="搜索代号 / 名称 / 别名 / 分组 / 备注"
          class="cb-search"
        />
        <div class="cb-chips">
          <button type="button" class="cb-chip" :class="{ on: !groupFilter }" @click="groupFilter = ''">
            全部 <em>{{ totalCount }}</em>
          </button>
          <button
            v-for="chip in groupChips"
            :key="chip.key"
            type="button"
            class="cb-chip"
            :class="{ on: groupFilter === chip.key }"
            @click="groupFilter = chip.key"
          >
            {{ chip.label }} <em>{{ chip.count }}</em>
          </button>
        </div>
        <span class="cb-count cb-push">
          <template v-if="hasFilter">筛出 {{ visibleCount }} / 共 {{ totalCount }} 条</template>
          <template v-else>共 {{ totalCount }} 条</template>
        </span>
        <el-button size="small" type="primary" :icon="Plus" @click="addRow">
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
        <table class="cb-table terminal">
          <colgroup>
            <col style="width: 68px" />
            <col style="width: 76px" />
            <col />
            <col style="width: 112px" />
            <col style="width: 54px" />
            <col style="width: 58px" />
            <col style="width: 48px" />
            <col style="width: 100px" />
            <col style="width: 34px" />
          </colgroup>
          <thead>
            <tr>
              <th>代号</th>
              <th>分组</th>
              <th>名称 / 功能</th>
              <th>别名</th>
              <th title="建议线径（mm²）">线径</th>
              <th>类型</th>
              <th>方向</th>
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
              <td>
                <input
                  v-model="row.code"
                  class="cb-cell mono cb-code"
                  placeholder="30"
                  spellcheck="false"
                  @input="touch"
                />
              </td>
              <td>
                <input
                  v-model="row.group"
                  class="cb-cell"
                  placeholder="未分组"
                  :title="`当前分组：${groupLabel(groupKey(row))}`"
                  @input="touch"
                />
              </td>
              <td>
                <input
                  v-model="row.name"
                  class="cb-cell"
                  placeholder="功能描述"
                  @input="touch"
                />
              </td>
              <td>
                <CodebookAliasesInput v-model="row.aliases" @dirty="touch" />
              </td>
              <td>
                <input
                  class="cb-cell"
                  :value="wireText(row)"
                  placeholder="mm²"
                  inputmode="decimal"
                  title="建议线径（mm²）"
                  @change="onWire(row, $event)"
                />
              </td>
              <td>
                <input
                  v-model="row.kind"
                  class="cb-cell"
                  placeholder="类型"
                  @input="touch"
                />
              </td>
              <td>
                <input
                  v-model="row.dir"
                  class="cb-cell"
                  placeholder="入/出"
                  @input="touch"
                />
              </td>
              <td>
                <input
                  v-model="row.note"
                  class="cb-cell"
                  placeholder="备注"
                  @input="touch"
                />
              </td>
              <td class="center">
                <button
                  type="button"
                  class="cb-del"
                  title="删掉这一条"
                  aria-label="删掉这一条"
                  @click="removeRow(index)"
                >
                  ×
                </button>
              </td>
            </tr>
            <tr v-if="!visibleRows.length">
              <td colspan="9">
                <div class="cb-row-empty">
                  {{
                    hasFilter
                      ? '没有匹配的端子代号，换个关键词或清空筛选'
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
        别名的命中顺序：本册先认代号，再认别名；都认不出才回落到内置 DIN（「不严格」）。
        别名和别人代号撞了只是提醒，不挡保存。
      </span>
      <span class="right">中文键 JSON · 保存自动去重</span>
    </template>
  </CodebookWorkbench>
</template>

<style scoped>
/* 版式在 CodebookWorkbench 里统一维护；这里只放本页特有内容（暂无）。 */
</style>