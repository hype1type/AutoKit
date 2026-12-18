<script setup lang="ts">
/**
 * 设置 → 端子代号：选哪一册、改条目、导入导出。
 *
 * 这一页只做一件事：**让「公司那一套写法」能换、能改、能带进带出**。
 * 孔位表那边的下拉与归一都读「当前那册」（`useTerminalBooks`），所以每次存盘 /
 * 切册 / 导入 / 删除之后都要 `reload`，否则孔位表还在用旧的那份 ——
 * 这是唯一会出现「改了没反应」的地方。
 *
 * 三条界面上的取舍：
 *
 * 1. **整册编辑，但一次只看一条**：上一版是一张满屏输入框的表，行里的框常驻、
 *    横向还挤；现在改成「左目录 + 右检查器」（和「端子查询」页同一种左右结构）：
 *    左边只在筛选结果里选，右边把这条的代号 / 名称 / 别名（可增删的标签）/
 *    分组 / 线径 / 类型 / 方向 / 备注一次摆全，改完点一次「保存这一册」。
 * 2. **选中的那条由本组件持有**（`selected`，按对象引用）：排序、筛选、保存后
 *    重读都会把条目换成新对象，所以每次换册 / 存盘后按代号把它找回来。
 * 3. **不挡人保存，但把话说清**：别名撞车只是提示（用户要的「不严格」），
 *    所以存盘成功之后把 `warnings` 列在条目区上方，而不是弹错误框。
 */
import { computed, nextTick, onMounted, ref } from 'vue'
import { Plus, Search } from '@element-plus/icons-vue'
import { open as openDialog, save as saveDialog } from '@tauri-apps/plugin-dialog'

import * as api from '../../api/terminal'
import type { TerminalBook, TerminalEntry } from '../../api/terminal'
import { readTextFile, writeTextFile } from '../../api/system'
import { useTerminalBooks } from '../../composables/useTerminalBooks'
import { blankCodeOf, blankEntry, sortedEntries } from '../../ui/terminalBook'
import { confirmAction, toastError, toastOk } from '../../ui/feedback'
import SettingGroup from './SettingGroup.vue'
import SettingRow from './SettingRow.vue'
import TerminalEntryInspector from './TerminalEntryInspector.vue'
import TerminalEntryList from './TerminalEntryList.vue'

const { summaries, currentId, loading, reload, switchTo } = useTerminalBooks()

/** 正在编辑的那一册（整份副本：改完点保存才写盘）。 */
const draft = ref<TerminalBook | null>(null)
const query = ref('')
const busy = ref(false)
const dirty = ref(false)
const warnings = ref<string[]>([])

/** 右栏正在改的那一条（对象引用，和 `draft.entries` 里的是同一个）。 */
const selected = ref<TerminalEntry | null>(null)
const inspector = ref<InstanceType<typeof TerminalEntryInspector> | null>(null)

/** 列表里的每一册（当前那一册打标）。 */
const books = computed(() => summaries.value)

/** 左栏显示哪些行：筛选只影响显示，不影响保存（保存的是整册）。 */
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

/** 右栏显示的那条：选中的那条被筛掉了就落到第一条（不写回 `selected`，清筛选还会回来）。 */
const active = computed<TerminalEntry | null>(() => {
  const list = rows.value
  if (!list.length) return null
  const picked = selected.value
  if (picked && list.includes(picked)) return picked
  return list[0]
})

const activePos = computed(() => {
  const picked = active.value
  return picked ? rows.value.indexOf(picked) : -1
})

const countText = computed(() => {
  const total = entryCount.value
  return query.value.trim() ? `共 ${total} 条 · 筛出 ${rows.value.length} 条` : `共 ${total} 条`
})

/** 打开某一册来编辑（顺带把它设成当前册：八成人点开就是想用它）。 */
async function edit(id: string, alsoUse = false) {
  busy.value = true
  try {
    draft.value = await api.book(id)
    dirty.value = false
    warnings.value = []
    query.value = ''
    selected.value = sortedEntries(draft.value)[0] ?? null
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
  // 别名输入框里半截的字先落进条目，否则一保存就丢了
  inspector.value?.commitAlias()
  // 代号是键：空的先挡在这里，别让它跑到后端去被静默丢掉
  const blank = blankCodeOf(draft.value.entries)
  if (blank >= 0) {
    const entry = draft.value.entries[blank]
    const which = entry.name ? `名称「${entry.name}」那条` : '空白那一条'
    toastError(`${which}没写代号：代号是这册的键，不能空`, '保存失败')
    // 给它选上（清掉筛选，免得被筛掉看不见），光标落到代号格
    query.value = ''
    selected.value = draft.value.entries[blank]
    await nextTick()
    inspector.value?.focusCode()
    return
  }
  const keepCode = active.value?.code ?? ''
  busy.value = true
  try {
    const result = await api.saveBook({
      ...draft.value,
      name: (draft.value.name ?? '').trim() || draft.value.id
    })
    warnings.value = result.warnings
    draft.value = await api.book(result.id)
    // 重读之后条目是新对象：按代号把刚才看的那条找回来
    selected.value =
      draft.value.entries.find((entry) => entry.code === keepCode) ??
      sortedEntries(draft.value)[0] ??
      null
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
    if (draft.value?.id === book.id) {
      draft.value = null
      selected.value = null
    }
    await reload()
    toastOk(`已挪进回收目录：${landed}`)
  } catch (err) {
    toastError(err, '删除失败')
  } finally {
    busy.value = false
  }
}

/** 选中左栏的一条（先把右栏输入框里半截的别名落盘，免得切一次就丢）。 */
function selectRow(entry: TerminalEntry) {
  if (selected.value === entry) return
  inspector.value?.commitAlias()
  selected.value = entry
}

/** 上一条 / 下一条：在筛选后的列表里挪一格，到头夹住。 */
function step(delta: number) {
  const list = rows.value
  if (!list.length) return
  inspector.value?.commitAlias()
  const at = Math.min(list.length - 1, Math.max(0, activePos.value + delta))
  selected.value = list[at]
}

/** 加一条：沿用它所在册的第一个分组，选中并清掉筛选，光标直接落进代号格。 */
async function addRow() {
  if (!draft.value) return
  inspector.value?.commitAlias()
  const group = draft.value.entries[0]?.group ?? ''
  draft.value.entries.push(blankEntry(group))
  // 取回数组里的代理对象：直接塞刚 new 出来的原对象，和 rows 里的代理对不上
  selected.value = draft.value.entries[draft.value.entries.length - 1]
  dirty.value = true
  query.value = ''
  await nextTick()
  inspector.value?.focusCode()
}

/** 删掉选中的那一条：落位到它原来的位置（后面没条目了就往前一条）。 */
function removeRow(entry: TerminalEntry) {
  if (!draft.value) return
  const list = draft.value.entries
  const at = list.indexOf(entry)
  if (at < 0) return
  const pos = activePos.value
  list.splice(at, 1)
  dirty.value = true
  const remaining = rows.value
  selected.value = remaining.length ? remaining[Math.min(pos, remaining.length - 1)] : null
}

function removeActive() {
  const entry = active.value
  if (entry) removeRow(entry)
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
      <span v-if="dirty" class="dirty-pill"><i></i>未保存</span>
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

    <!-- 条目区：左目录（选哪条）+ 右检查器（改这条），同「端子查询」页的左右结构 -->
    <section class="ent">
      <header class="ent-bar">
        <b>条目</b>
        <span class="ent-count">{{ countText }}</span>
        <span class="fill" />
        <el-input
          v-model="query"
          size="small"
          clearable
          :prefix-icon="Search"
          placeholder="筛代号 / 名称 / 别名 / 分组"
          class="ent-search"
        />
        <el-button size="small" :icon="Plus" @click="addRow">加一条</el-button>
      </header>

      <div v-if="warnings.length" class="warns">
        <b>存下去了，但这几条要看一眼：</b>
        <div v-for="warn in warnings" :key="warn" class="warn-line">{{ warn }}</div>
      </div>

      <div v-if="rows.length" class="split">
        <TerminalEntryList :rows="rows" :active="active" @pick="selectRow" @step="step" />
        <TerminalEntryInspector
          v-if="active"
          ref="inspector"
          :entry="active"
          :pos="activePos"
          :total="rows.length"
          @dirty="dirty = true"
          @remove="removeActive"
          @step="step"
        />
      </div>
      <div v-else class="ent-empty">
        <template v-if="query.trim()">
          <b>没有匹配「{{ query.trim() }}」的条目</b>
          <span>换个代号、名称或别名试试，或者</span>
          <el-button size="small" link type="primary" @click="query = ''">清空筛选</el-button>
        </template>
        <template v-else>
          <b>这一册还没有条目</b>
          <span>点右上角「加一条」开始添加。</span>
        </template>
      </div>
    </section>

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

.dirty-pill {
  display: inline-flex;
  align-items: center;
  gap: 5px;
  height: 22px;
  padding: 0 8px;
  border-radius: 99px;
  background: var(--color-warning-soft);
  color: var(--color-warning);
  font-size: 11px;
  font-weight: 500;
  white-space: nowrap;
}

.dirty-pill i {
  width: 5px;
  height: 5px;
  border-radius: 50%;
  background: currentColor;
}

/* ===== 条目区（左目录 + 右检查器） ===== */
.ent {
  border-top: 1px solid var(--color-border-subtle);
}

.ent-bar {
  display: flex;
  align-items: center;
  gap: 10px;
  padding: 9px 16px;
  background: var(--color-surface-subtle);
  border-bottom: 1px solid var(--color-border-subtle);
}

.ent-bar b {
  font-size: 12.5px;
  font-weight: 600;
  color: var(--color-text);
  white-space: nowrap;
}

.ent-count {
  font-size: 11.5px;
  color: var(--color-text-muted);
  white-space: nowrap;
  font-variant-numeric: tabular-nums;
}

.fill {
  flex: 1;
}

.ent-search {
  width: 242px;
}

.warns {
  padding: 8px 16px;
  border-bottom: 1px solid var(--color-border-subtle);
  font-size: 11.5px;
  line-height: 1.7;
  color: var(--color-text-secondary);
}

.warn-line {
  color: var(--color-text-muted);
}

.split {
  display: flex;
  height: 448px;
  min-height: 0;
}

.ent-empty {
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  gap: 4px;
  min-height: 210px;
  padding: 28px 16px;
  text-align: center;
  font-size: 12px;
  color: var(--color-text-muted);
}

.ent-empty b {
  font-size: 13px;
  font-weight: 600;
  color: var(--color-text-secondary);
}
</style>