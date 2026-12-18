<script setup lang="ts">
/**
 * 设置 → 端子代号：选哪一册、改条目、导入导出。
 *
 * 这一页只做一件事：**让「公司那一套写法」能换、能改、能带进带出**。
 * 孔位表那边的下拉与归一都读「当前那册」（`useTerminalBooks`），所以每次存盘 /
 * 切册 / 导入 / 删除之后都要 `reload`，否则孔位表还在用旧的那份 ——
 * 这是唯一会出现「改了没反应」的地方。
 *
 * 两条界面上的取舍：
 *
 * 1. **整册编辑而不是逐条弹窗**：一张代号表几十到上百条，一条一个弹窗改不动；
 *    这里就是一张可编辑表，改完点一次「保存这一册」。
 * 2. **不挡人保存，但把话说清**：别名撞车只是提示（用户要的「不严格」），
 *    所以存盘成功之后把 `warnings` 列在表格上方，而不是弹错误框。
 */
import { computed, onMounted, ref } from 'vue'
import { open as openDialog, save as saveDialog } from '@tauri-apps/plugin-dialog'

import * as api from '../../api/terminal'
import type { TerminalBook, TerminalEntry } from '../../api/terminal'
import { readTextFile, writeTextFile } from '../../api/system'
import { useTerminalBooks } from '../../composables/useTerminalBooks'
import { blankEntry, sortedEntries } from '../../ui/terminalBook'
import { confirmAction, toastError, toastOk } from '../../ui/feedback'
import SettingGroup from './SettingGroup.vue'
import SettingRow from './SettingRow.vue'

const { summaries, currentId, loading, reload, switchTo } = useTerminalBooks()

/** 正在编辑的那一册（整份副本：改完点保存才写盘）。 */
const draft = ref<TerminalBook | null>(null)
const query = ref('')
const busy = ref(false)
const dirty = ref(false)
const warnings = ref<string[]>([])

/** 列表里的每一册（当前那一册打标）。 */
const books = computed(() => summaries.value)

/** 表里显示哪些行：筛选只影响显示，不影响保存（保存的是整册）。 */
const rows = computed(() => {
  const list = sortedEntries(draft.value)
  const q = query.value.trim().toLowerCase()
  if (!q) return list
  return list.filter(
    (entry) =>
      entry.code.toLowerCase().includes(q) ||
      (entry.name ?? '').toLowerCase().includes(q) ||
      (entry.aliases ?? []).some((a) => a.toLowerCase().includes(q)) ||
      (entry.group ?? '').toLowerCase().includes(q)
  )
})

const entryCount = computed(() => draft.value?.entries.length ?? 0)

/** 打开某一册来编辑（顺带把它设成当前册：八成人点开就是想用它）。 */
async function edit(id: string, alsoUse = false) {
  busy.value = true
  try {
    draft.value = await api.book(id)
    dirty.value = false
    warnings.value = []
    query.value = ''
    if (alsoUse && id !== currentId.value) await switchTo(id)
  } catch (err) {
    toastError(err, '读代号表失败')
  } finally {
    busy.value = false
  }
}

/** 把编辑区写回磁盘。别名冲突等提示在这一步拿回来，显示而不是弹窗。 */
async function saveDraft() {
  if (!draft.value) return
  // 代号是键：空的先挡在这里，别让它跑到后端去被静默丢掉
  const blank = draft.value.entries.findIndex((entry) => !(entry.code ?? '').trim())
  if (blank >= 0) {
    toastError(`第 ${blank + 1} 行没写代号：代号是这册的键，不能空`, '保存失败')
    return
  }
  busy.value = true
  try {
    const result = await api.saveBook({
      ...draft.value,
      name: (draft.value.name ?? '').trim() || draft.value.id
    })
    warnings.value = result.warnings
    draft.value = await api.book(result.id)
    dirty.value = false
    await reload()
    if (result.warnings.length) toastOk(`已保存；有 ${result.warnings.length} 条提醒`)
    else toastOk('已保存')
  } catch (err) {
    toastError(err, '保存代号表失败')
  } finally {
    busy.value = false
  }
}

/** 新建一册：起个空壳（id 由后端按名字补），随后直接在下面编辑。 */
async function createBook() {
  busy.value = true
  try {
    const made = await api.saveBook({
      id: '',
      name: '新公司',
      source: '自定义',
      note: '',
      entries: [blankEntry()]
    })
    await reload()
    await edit(made.id, true)
    toastOk('已新建一册，接着改条目就行')
  } catch (err) {
    toastError(err, '新建代号表失败')
  } finally {
    busy.value = false
  }
}

/** 切到这一册：孔位表的认法立刻跟着变。 */
async function useBook(id: string) {
  busy.value = true
  try {
    await switchTo(id)
    toastOk('已切换当前代号表')
  } catch (err) {
    toastError(err, '切换失败')
  } finally {
    busy.value = false
  }
}

/** 导出成 JSON 文件（给同事 / 备份用；和磁盘上那份一个格式）。 */
async function exportBook(book: TerminalBook) {
  try {
    const path = await saveDialog({
      defaultPath: `${book.id}.json`,
      filters: [{ name: 'JSON', extensions: ['json'] }]
    })
    if (!path) return
    const text = JSON.stringify(
      {
        格式版本: 1,
        id: book.id,
        名称: book.name ?? book.id,
        来源: book.source ?? '',
        备注: book.note ?? '',
        条目: book.entries
      },
      null,
      2
    )
    await writeTextFile(path, text)
    toastOk(`已导出：${path}`)
  } catch (err) {
    toastError(err, '导出失败')
  }
}

/** 导入一份（撞名由后端自动加序号，不覆盖已有的）。 */
async function importBook() {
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
  if (book.current) {
    toastError('这一册正在用：先切到别的册子再删', '删除失败')
    return
  }
  const ok = await confirmAction(`删掉代号表「${book.name}」？会把 ${book.count} 条挪进回收目录。`, {
    title: '删掉这一册',
    danger: true,
    confirmText: '删掉'
  })
  if (!ok) return
  busy.value = true
  try {
    const landed = await api.deleteBook(book.id)
    if (draft.value?.id === book.id) draft.value = null
    await reload()
    toastOk(`已挪进回收目录：${landed}`)
  } catch (err) {
    toastError(err, '删除失败')
  } finally {
    busy.value = false
  }
}

function addRow() {
  if (!draft.value) return
  const group = draft.value.entries[0]?.group ?? ''
  draft.value.entries.push(blankEntry(group))
  dirty.value = true
}

function removeRow(entry: TerminalEntry) {
  if (!draft.value) return
  draft.value.entries = draft.value.entries.filter((item) => item !== entry)
  dirty.value = true
}

/** 别名一格用 `,` 分隔（界面上比数组好敲；保存时仍存数组）。 */
function aliasesText(entry: TerminalEntry): string {
  return (entry.aliases ?? []).join(', ')
}

function setAliases(entry: TerminalEntry, text: unknown) {
  entry.aliases = String(text ?? '')
    .split(/[,，、\s]+/)
    .map((item) => item.trim())
    .filter(Boolean)
  dirty.value = true
}

/** 线径一格：空就是没建议值（`null`，不是 0）。 */
function wireText(entry: TerminalEntry): string {
  return typeof entry.wire === 'number' ? String(entry.wire) : ''
}

function setWire(entry: TerminalEntry, text: unknown) {
  const raw = String(text ?? '').trim()
  const value = Number(raw)
  entry.wire = raw && Number.isFinite(value) && value > 0 ? value : null
  dirty.value = true
}

onMounted(async () => {
  await reload()
  const id = currentId.value || books.value[0]?.id
  if (id) await edit(id)
})
</script>

<template>
  <SettingGroup
    title="公司代号表"
    desc="孔位表里「端子代号」按哪一套写法认，由这里切换。一册 = 一家公司 / 一套标准。"
  >
    <template #icon>
      <svg viewBox="0 0 16 16">
        <rect x="2.4" y="3" width="11.2" height="4.2" rx="1.2" fill="none" stroke="currentColor" stroke-width="1.35" />
        <rect x="2.4" y="8.8" width="11.2" height="4.2" rx="1.2" fill="none" stroke="currentColor" stroke-width="1.35" />
      </svg>
    </template>
    <template #actions>
      <el-button size="small" :loading="busy" @click="createBook">新建一册</el-button>
      <el-button size="small" :loading="busy" @click="importBook">导入</el-button>
    </template>

    <el-table v-loading="loading" :data="books" size="small" max-height="260" empty-text="还没有代号表">
      <el-table-column prop="name" label="代号表" min-width="180">
        <template #default="{ row }">
          <span class="bk-name">{{ row.name }}</span>
          <el-tag v-if="row.current" size="small" type="success" effect="plain" class="bk-tag">正在用</el-tag>
        </template>
      </el-table-column>
      <el-table-column prop="count" label="条目" width="80" align="right" />
      <el-table-column prop="source" label="来源" width="90" />
      <el-table-column width="230" align="right">
        <template #default="{ row }">
          <el-button size="small" link type="primary" :disabled="row.current" @click="useBook(row.id)">
            设为当前
          </el-button>
          <el-button size="small" link @click="edit(row.id)">编辑</el-button>
          <el-button size="small" link :disabled="row.current" @click="removeBook(row)">删除</el-button>
        </template>
      </el-table-column>
    </el-table>

    <template #foot>
      缺省两册（通用 DIN 72552 / YX）在首次启动时落到 <code>carre/data/terminal-codes/</code>；
      之后改的就是你自己的那份，程序升级不会覆盖。删掉的册子进同目录的 <code>.trash/</code>。
    </template>
  </SettingGroup>

  <SettingGroup
    v-if="draft"
    :title="`编辑：${draft.name || draft.id}`"
    desc="代号是键（册内唯一，不分大小写）；名称会填进孔位的「功能描述」，类型 / 方向 / 线径只填空位。"
  >
    <template #actions>
      <el-button size="small" :disabled="!dirty" :loading="busy" type="primary" @click="saveDraft">
        保存这一册
      </el-button>
      <el-button size="small" @click="exportBook(draft)">导出 JSON</el-button>
    </template>

    <SettingRow label="名称" desc="显示在下拉的分组头和孔位表的提示里；改这里不动文件名（id 不变）。">
      <el-input
        v-model="draft.name"
        size="small"
        style="width: 260px"
        @update:model-value="dirty = true"
      />
    </SettingRow>

    <SettingRow
      label="条目"
      :desc="`共 ${entryCount} 条${query ? `，当前筛出 ${rows.length} 条` : ''}；筛选只影响显示，保存的是整册。`"
      block
    >
      <div class="toolbar">
        <el-input
          v-model="query"
          size="small"
          clearable
          placeholder="筛代号 / 名称 / 别名 / 分组"
          style="width: 240px"
        />
        <el-button size="small" @click="addRow">加一条</el-button>
        <span v-if="dirty" class="dot">未保存</span>
      </div>

      <div v-if="warnings.length" class="warns">
        <b>存下去了，但这几条要看一眼：</b>
        <div v-for="warn in warnings" :key="warn" class="warn-line">{{ warn }}</div>
      </div>

      <el-table :data="rows" size="small" height="380" empty-text="没有匹配的条目">
        <el-table-column label="代号" width="110">
          <template #default="{ row }">
            <el-input
              v-model="row.code"
              size="small"
              class="mono"
              @update:model-value="dirty = true"
            />
          </template>
        </el-table-column>
        <el-table-column label="名称（填进功能描述）" min-width="200">
          <template #default="{ row }">
            <el-input v-model="row.name" size="small" @update:model-value="dirty = true" />
          </template>
        </el-table-column>
        <el-table-column label="别名（逗号分隔）" min-width="150">
          <template #default="{ row }">
            <el-input
              :model-value="aliasesText(row)"
              size="small"
              @update:model-value="(value: string | number | boolean | undefined) => setAliases(row, value)"
            />
          </template>
        </el-table-column>
        <el-table-column label="分组" width="120">
          <template #default="{ row }">
            <el-input v-model="row.group" size="small" @update:model-value="dirty = true" />
          </template>
        </el-table-column>
        <el-table-column label="线径 mm²" width="100">
          <template #default="{ row }">
            <el-input
              :model-value="wireText(row)"
              size="small"
              @update:model-value="(value: string | number | boolean | undefined) => setWire(row, value)"
            />
          </template>
        </el-table-column>
        <el-table-column width="56" align="center">
          <template #default="{ row }">
            <el-button size="small" link type="danger" @click="removeRow(row)">删</el-button>
          </template>
        </el-table-column>
      </el-table>
    </SettingRow>

    <template #foot>
      别名的命中顺序：本册先认代号，再认别名；都认不出才回落到内置 DIN（「不严格」）。
      别名和别人的代号撞了只是提醒，不挡保存 —— 认的时候取先出现的那条。
    </template>
  </SettingGroup>
</template>

<style scoped>
.bk-name {
  margin-right: 8px;
}

.bk-tag {
  margin-left: 2px;
}

.toolbar {
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 2px 0 8px;
}

.dot {
  font-size: 11.5px;
  color: var(--color-warning, #b26a00);
}

.warns {
  margin-bottom: 8px;
  padding: 8px 10px;
  border-radius: 8px;
  border: 1px solid var(--color-border-subtle);
  background: var(--color-surface-subtle);
  font-size: 11.5px;
  line-height: 1.7;
  color: var(--color-text-secondary);
}

.warn-line {
  color: var(--color-text-muted);
}

.mono :deep(input) {
  font-family: var(--font-mono);
}
</style>