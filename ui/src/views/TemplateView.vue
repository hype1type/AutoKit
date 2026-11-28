<script setup lang="ts">
/**
 * 数据模板（对齐旧版 `tools/template`）。
 *
 * 布局照旧版：**左边模板清单 + 右边这个模板的定义**；块与列都是「只读列表，点一行弹窗
 * 才改」，不是常驻一堆输入框 —— 旧版是这么定的（录入时字段多、每行都放编辑框会花掉
 * 半屏，还会让「现在改的是哪一条」看不出来）。前端这边照搬这套交互，只是把旧版手画的
 * 表格换成了 Element Plus 的表格与弹窗。
 *
 * 规则也照旧版守着（校验一律走 core 的 `Template::validate`）：
 * - 键能改，但改键不搬数据 —— 旧键的值仍留在条目里（体检会报孤儿）；
 * - 删块不删数据，只是不再出现在录入表单上；
 * - 「随工具页锁定」的模板只读（这一页录什么已经定死，改了历史条目就对不上表单）。
 */
import { computed, onBeforeUnmount, onMounted, ref } from 'vue'
import { Delete, DocumentAdd, Plus, Refresh, View } from '@element-plus/icons-vue'

import {
  blockKinds,
  createPage,
  deleteTemplate,
  getTemplate,
  listTemplates,
  newTemplate,
  pagesUsingTemplate,
  renameTemplate,
  saveTemplate,
  validateTemplate,
  type BlockDef,
  type ColumnDef,
  type Problem,
  type Template,
  type TemplateMeta
} from '../api/pages'
import { scriptList } from '../api/uiExtra'
import { catiaMacroList } from '../api/catia'
import { useAppStore } from '../stores/app'
import { askSaveChanges, confirmAction, promptText, toastError, toastOk } from '../ui/feedback'
import { clearLeaveGuard, setLeaveGuard } from '../ui/leaveGuard'
import { useHotkeys } from '../ui/hotkeys'
import BlockSection from '../components/template/BlockSection.vue'
import TableSection from '../components/template/TableSection.vue'
import TemplateList from '../components/template/TemplateList.vue'
import TemplatePreview from '../components/template/TemplatePreview.vue'
import { setWidth } from '../ui/blockWidth'
import type { GroupTreeNode } from '../ui/groupTree'
import { useEntryDrag } from '../composables/useEntryDrag'
import { useEntryGroups } from '../composables/useEntryGroups'
import { allPicked, pickAll, togglePick } from '../ui/entrySelect'

const app = useAppStore()

/** 模板清单（只有摘要，点开才读整份定义）。 */
const metas = ref<TemplateMeta[]>([])
/** 打开时的样子（判断「有没有没存的东西」）。 */
const saved = ref<Template | null>(null)
/** 正在编的副本：所有改动都落这里，点保存才写盘。 */
const draft = ref<Template | null>(null)
const selected = ref('')
const problems = ref<Problem[]>([])
const kinds = ref<string[]>([])
/** 正用着这个模板的工具页（删之前要拦）。 */
const usedBy = ref<string[]>([])
/** 排版预览开着没有（弹窗里能拖分隔条改宽）。 */
const previewOpen = ref(false)

const locked = computed(() => draft.value?.锁定 === true)
const table = computed(() => draft.value?.表 ?? null)
const dirty = computed(() => {
  if (!draft.value) return false
  if (!saved.value) return true
  return JSON.stringify(draft.value) !== JSON.stringify(saved.value)
})
const errorCount = computed(() => problems.value.filter((item) => item.error).length)
const warnCount = computed(() => problems.value.length - errorCount.value)

// ---------------------------------------------------------------------------
// 左栏清单：分组 / 多选 / 拖拽归类
// ---------------------------------------------------------------------------
//
// 分组存 `ui_extra.json` 的 `templateGroups:templates`（模板没有「组」字段，也不能塞进
// 模板文件 —— 存进去 core 保存时会把它丢掉）。多选与拖拽的判定复用数据页那一套：
// `useEntryGroups` 只认 `{ id }`，模板用**名字**当 id。
const tplItems = computed(() => metas.value.map((meta) => ({ id: meta.name })))

const {
  groupedTree: groupedTemplates,
  collapsedGroups: tplCollapsed,
  loadGroups,
  addGroup,
  renameGroup,
  removeGroup,
  assignEntry: assignTemplate,
  groupOf: templateGroupOf,
  toggleCollapse,
  expandAll,
  collapseAll
} = useEntryGroups(() => 'templates', () => tplItems.value, {
  keyPrefix: 'templateGroups',
  noun: '模板',
  nested: true
})

/** 分组树：把条目 id 换回模板摘要（模板的 id 就是名字）。 */
function templateNode(node: GroupTreeNode<{ id: string }>): GroupTreeNode<TemplateMeta> {
  const entries = node.entries
    .map((item) => metas.value.find((meta) => meta.name === item.id))
    .filter((meta): meta is TemplateMeta => Boolean(meta))
  const children = node.children.map(templateNode)
  return {
    id: node.id,
    name: node.name,
    depth: node.depth,
    entries,
    children,
    total: entries.length + children.reduce((sum, child) => sum + child.total, 0)
  }
}

const templateBuckets = computed(() => groupedTemplates.value.map(templateNode))

/** 多选：只在「删除一批」时用得上，其余动作还是单选。 */
const multiMode = ref(false)
const pickedTemplates = ref(new Set<string>())
const allPickedTemplates = computed(() => allPicked(pickedTemplates.value, metas.value.map((m) => m.name)))

function toggleMulti() {
  multiMode.value = !multiMode.value
  if (!multiMode.value) pickedTemplates.value = new Set()
}

function onPickTemplate(name: string, on: boolean) {
  pickedTemplates.value = togglePick(pickedTemplates.value, name, on)
}

function toggleAllTemplates(on: boolean) {
  pickedTemplates.value = pickAll(metas.value.map((m) => m.name), on)
}

/** 拖动：条目行的排序对模板没意义（清单按名字排），落在别的组上就归组。 */
const {
  dragId,
  dragOverId,
  dragAfter,
  dragOverGroup,
  startDrag: startTemplateDrag,
  clickSuppressed
} = useEntryDrag<{ id: string }>({
  disabled: () => multiMode.value,
  groupOf: (name) => templateGroupOf(name),
  onMoveToGroup: async (item, group) => {
    await assignTemplate(item.id, group)
  },
  onReorder: () => {
    /* 模板不打乱顺序：拖到行上只按那一行的组分归类 */
  }
})

/** 点一行：平时打开（有改动先问），刚拖完的那一下吞掉。 */
function onTemplateClick(name: string) {
  if (clickSuppressed()) return
  if (multiMode.value) {
    onPickTemplate(name, !pickedTemplates.value.has(name))
    return
  }
  void open(name)
}

/** 批量删除：锁定的、被工具页用着的跳过，其余进回收站。 */
async function deleteSelectedTemplates() {
  const names = [...pickedTemplates.value]
  if (names.length === 0) return
  const ok = await confirmAction(`删除选中的 ${names.length} 个模板？\n模板文件会进回收站，可以还原。`, {
    title: '批量删除模板',
    danger: true,
    confirmText: '删除'
  })
  if (!ok) return
  const skipped: string[] = []
  for (const name of names) {
    const meta = metas.value.find((item) => item.name === name)
    if (meta?.locked) {
      skipped.push(`${name}（随工具页锁定）`)
      continue
    }
    const used = await pagesUsingTemplate(name).catch(() => [])
    if (used.length > 0) {
      skipped.push(`${name}（被 ${used.length} 个工具页用着）`)
      continue
    }
    try {
      await deleteTemplate(name)
      if (selected.value === name) {
        selected.value = ''
        saved.value = null
        draft.value = null
      }
    } catch {
      skipped.push(`${name}（删除失败）`)
    }
  }
  pickedTemplates.value = new Set()
  multiMode.value = false
  await loadList()
  if (skipped.length > 0) {
    app.setStatus(`已删除 ${names.length - skipped.length} 个，跳过：${skipped.join('、')}`, 'error')
  } else {
    toastOk(`已删除 ${names.length} 个模板（在回收站里）`)
  }
}

/** 名称是否改过：改过就要连文件名一起改（页面按名称引用模板）。 */
const renamed = computed(
  () => Boolean(draft.value && saved.value && draft.value.名称 !== saved.value.名称)
)

// ---------------------------------------------------------------------------
// 清单 / 打开 / 保存
// ---------------------------------------------------------------------------
async function loadList(keep?: string) {
  try {
    metas.value = await listTemplates()
    await loadGroups()
    if (keep) {
      if (metas.value.some((meta) => meta.name === keep)) await open(keep)
      return
    }
    if (!selected.value && metas.value[0]) await open(metas.value[0].name)
  } catch (err) {
    toastError(err, '读取模板列表失败')
  }
}

/**
 * 这份草稿现在能不能丢（切模板 / 离开这一页时问一句）。
 *
 * 和数据页同一套口径：保存 / 不保存 / 别走。以前只有「丢掉改动」两选一，
 * 想顺手存一下得先取消、再点保存、再走 —— 三步。
 */
async function canDiscard(where: string): Promise<boolean> {
  if (!dirty.value) return true
  const choice = await askSaveChanges(where)
  if (choice === 'cancel') return false
  if (choice === 'discard') return true
  await save()
  // 存失败会保留 dirty：那就别放行，留在原地让用户重试
  return !dirty.value
}

/**
 * 查看 / 编辑两态。
 *
 * 数据页早就是这两态了（查看只读、要改点「编辑」），模板页以前一进来就能改 ——
 * 误触一下就把模板改了，而且「这条模板现在能不能改」看不出来（只有随页锁定的才有提示）。
 * 现在默认查看，点「编辑」才能改；从编辑切回查看时若有改动会顺手存掉（存失败就留在编辑态）。
 */
const mode = ref<'view' | 'edit'>('view')

/** 这份模板现在是不是只读（随页锁定 或 在查看态）。 */
const readonly = computed(() => Boolean(locked.value) || mode.value === 'view')

/** 点「编辑」：锁定的模板不给改（提示一句，不切态）。 */
function startEdit() {
  if (!draft.value) return
  if (locked.value) {
    app.setStatus('这个模板随工具页锁定，字段不可改', 'error')
    return
  }
  mode.value = 'edit'
}

/** 点「完成」：有改动先存，存成功才回查看态。 */
async function finishEdit() {
  if (dirty.value) {
    await save()
    // save() 出错时会把状态栏点亮并保留 dirty —— 那就留在编辑态让用户重试
    if (dirty.value) return
  }
  mode.value = 'view'
}

/** 导航守卫；存下来是为了卸载时只注销自己那一份（见 `ui/leaveGuard.ts`）。 */
const leaveGuard = () => canDiscard('离开')

async function open(name: string) {
  // 切模板会整份换掉草稿：有改动先问一句，别让用户点一下就无声丢掉
  if (!(await canDiscard('切换模板'))) return
  selected.value = name
  // 换模板一律回到查看态：省得「上一条在编辑、下一条也直接在编辑」，一进来就改错东西
  mode.value = 'view'
  try {
    const template = await getTemplate(name)
    saved.value = template
    draft.value = JSON.parse(JSON.stringify(template)) as Template
    dirtySnapshot()
    problems.value = await validateTemplate(draft.value).catch(() => [])
    usedBy.value = await pagesUsingTemplate(name).catch(() => [])
  } catch (err) {
    saved.value = null
    draft.value = null
    usedBy.value = []
    toastError(err, '读取模板失败')
  }
}

/** 保存后刷新「脏」判断的基准。 */
function dirtySnapshot() {
  saved.value = draft.value
    ? (JSON.parse(JSON.stringify(draft.value)) as Template)
    : null
}

async function revalidate() {
  if (!draft.value) return
  try {
    problems.value = await validateTemplate(draft.value)
  } catch (err) {
    toastError(err, '校验失败（不影响继续编辑）')
  }
}

async function save() {
  if (!draft.value) return
  if (locked.value) {
    app.setStatus('这个模板随工具页锁定，字段不可改', 'error')
    return
  }
  try {
    // 先校验：有错就不写盘（旧版也是这么做的，免得存进去一份用不了的模板）
    problems.value = await validateTemplate(draft.value)
    const first = problems.value.find((item) => item.error)
    if (first) {
      app.setStatus(`没保存：${first.text}`, 'error')
      return
    }
    if (renamed.value && saved.value) {
      // 改名 = 连文件名一起改，否则工具页里的引用会指向不存在的模板
      await renameTemplate(saved.value.名称, draft.value.名称)
    }
    const path = await saveTemplate(draft.value)
    dirtySnapshot()
    await loadList(draft.value.名称)
    toastOk(`已保存：${path}`)
  } catch (err) {
    toastError(err, '保存模板失败')
  }
}

async function refreshAll() {
  await loadList(selected.value || undefined)
  await revalidate()
}

// ---------------------------------------------------------------------------
// 新建 / 另存副本 / 建页 / 删除
// ---------------------------------------------------------------------------
const starter = ref<{ open: boolean; name: string; kind: 'blank' | 'clause' | 'part' }>({
  open: false,
  name: '',
  kind: 'blank'
})

const STARTERS: { id: 'blank' | 'clause' | 'part'; label: string; note: string }[] = [
  { id: 'clause', label: '标准条文', note: '标准号 + 名称 + 正文 + 示意图 + 出处' },
  { id: 'part', label: '零件数据', note: '名称 / 材料 / 备注 + 一张尺寸表' },
  { id: 'blank', label: '空模板', note: '什么都没有，自己一块一块加' }
]

function openStarter() {
  starter.value = { open: true, name: '', kind: 'clause' }
}

/** 名字重了就加 2、3…（旧版同样的规则）。 */
function uniqueName(base: string) {
  let candidate = base
  let index = 2
  while (metas.value.some((meta) => meta.name === candidate)) candidate = `${base}${index++}`
  return candidate
}

async function create() {
  const name = starter.value.name.trim() || STARTERS.find((s) => s.id === starter.value.kind)!.label
  try {
    const template = await newTemplate(uniqueName(name), starter.value.kind)
    starter.value.open = false
    selected.value = ''
    await loadList(template.名称)
    toastOk(`已新建模板：${template.名称}`)
  } catch (err) {
    toastError(err, '新建模板失败')
  }
}

/** 另存为副本：内容照抄，名字换一个，锁定状态清掉（副本是拿来改的）。 */
async function duplicate() {
  if (!draft.value) return
  const name = await promptText('副本的模板名', uniqueName(`${draft.value.名称} 副本`), {
    title: '另存为副本'
  })
  if (!name) return
  try {
    const copy: Template = JSON.parse(JSON.stringify(draft.value)) as Template
    copy.名称 = uniqueName(name)
    delete copy.锁定
    const path = await saveTemplate(copy)
    selected.value = ''
    await loadList(copy.名称)
    toastOk(`已另存为「${copy.名称}」：${path}`)
  } catch (err) {
    toastError(err, '另存副本失败')
  }
}

/** 用它建一页：模板定字段，工具页是长期录数据的壳。 */
async function makePage() {
  if (!draft.value) return
  if (dirty.value) {
    app.setStatus('先保存模板，再拿它建页（否则页面锁的是磁盘上的旧版本）', 'error')
    return
  }
  const name = await promptText('新工具页的名字', draft.value.名称, { title: '用它建一页' })
  if (!name) return
  try {
    const meta = await createPage(name, draft.value.名称)
    await app.loadPageTools()
    app.setTool(`page:${meta.name}`)
    toastOk(`已建工具页：${meta.title}（模板随之锁定）`)
  } catch (err) {
    toastError(err, '建页失败')
  }
}

async function remove() {
  if (!draft.value) return
  if (locked.value) {
    app.setStatus('这个模板随工具页锁定，先删掉用它的工具页再删模板', 'error')
    return
  }
  const used = await pagesUsingTemplate(draft.value.名称).catch(() => [])
  if (used.length > 0) {
    app.setStatus(`模板被这些工具页用着：${used.join('、')} —— 不能删`, 'error')
    return
  }
  const ok = await confirmAction(
    `删除模板「${draft.value.名称}」？\n模板文件会进回收站，可以还原。`,
    { title: '删除模板', danger: true, confirmText: '删除' }
  )
  if (!ok) return
  try {
    await deleteTemplate(draft.value.名称)
    selected.value = ''
    saved.value = null
    draft.value = null
    await loadList()
    toastOk('模板已删除（在回收站里）')
  } catch (err) {
    toastError(err, '删除模板失败')
  }
}

// ---------------------------------------------------------------------------
// 块 / 表 / 列：数据都在这份草稿上，这里只接子组件报上来的「结构变了」
// ---------------------------------------------------------------------------
// 弹窗、表格、拖动都在 `components/template/` 里；父组件是草稿的唯一持有者，
// 子组件只做「用户点了什么」，增删改一律回到这里落到 draft 上。

/** 脚本目录里的 .py（脚本块的脚本下拉框）。 */
const scripts = ref<string[]>([])
const scriptsLoading = ref(false)

/** 重新列一遍脚本目录（往目录里新拷了 .py 时不用重开这个页面）。 */
async function reloadScripts() {
  scriptsLoading.value = true
  try {
    scripts.value = await scriptList()
  } catch {
    scripts.value = []
  } finally {
    scriptsLoading.value = false
  }
}

/** 宏目录里的 CATIA 宏（.catvbs / .CATScript，「CATIA宏」块的下拉框）。 */
const macros = ref<string[]>([])
const macrosLoading = ref(false)

/** 重列宏目录：不用退出模板编辑器就能看到新拷进来的宏。 */
async function reloadMacros() {
  macrosLoading.value = true
  try {
    macros.value = await catiaMacroList()
  } catch {
    macros.value = []
  } finally {
    macrosLoading.value = false
  }
}

/** 把一个元素从 `from` 挪到 `to`（块表 / 列表共用）。 */
function moveItem<T>(list: T[] | undefined, from: number, to: number) {
  if (!list || from < 0 || to < 0 || from >= list.length || to >= list.length) return
  const [item] = list.splice(from, 1)
  list.splice(to, 0, item)
}

/** 子组件改完统一走这里：块的增删改 / 挪位都可能影响校验结果。 */
function onSectionChanged() {
  void revalidate()
}

function addBlock(block: BlockDef) {
  draft.value?.块.push(block)
}

function updateBlock(index: number, block: BlockDef) {
  if (draft.value) draft.value.块[index] = block
}

function removeBlockAt(index: number) {
  draft.value?.块.splice(index, 1)
}

function moveBlock(from: number, to: number) {
  moveItem(draft.value?.块, from, to)
}

/**
 * 预览里拖完分隔条：把新的栏数写回模板草稿。
 *
 * 预览读的就是 `draft.块`，所以这里原地改完那边立刻重画，不用另传一份。
 * 没真变就不标脏（`EntryForm` 那边已经挡了一层，这里再挡一次防手抖）。
 */
function resizeBlocks(pairs: { 键: string; cols: number }[]) {
  const blocks = draft.value?.块
  if (!blocks) return
  let changed = false
  for (const pair of pairs) {
    const block = blocks.find((item) => item.键 === pair.键)
    if (!block) continue
    setWidth(block, pair.cols)
    changed = true
  }
  if (changed) onSectionChanged()
}

/** 加一张表：默认给一列「规格」（和以前点「加一张表」的效果一致）。 */
function createTable() {
  if (!draft.value) return
  draft.value.表 = {
    键: '尺寸',
    行键列: '',
    列不固定: false,
    列: [{ 键: '规格', 表头: ['规格'], 单位: '', 类型: '文字', 对齐: '', 宽度: 0 }],
    统一列宽: 0,
    行高: 0,
    显示表格线: true,
    内容对齐: '居中',
    整栏: false
  }
}

function removeTable() {
  if (draft.value) delete draft.value.表
}

function addColumn(column: ColumnDef) {
  table.value?.列.push(column)
}

function updateColumn(index: number, column: ColumnDef) {
  const list = table.value?.列
  if (list) list[index] = column
}

function removeColumnAt(index: number) {
  table.value?.列.splice(index, 1)
}

function moveColumn(from: number, to: number) {
  moveItem(table.value?.列, from, to)
}


useHotkeys(() => [{ key: 's', ctrl: true, inEditable: true, handler: () => void save() }])

onMounted(async () => {
  // 切工具页会卸载这个视图，没保存的草稿跟着没 —— 交给统一的导航守卫拦一下
  setLeaveGuard(leaveGuard)
  await reloadScripts()
  macros.value = await catiaMacroList().catch(() => [])
  kinds.value = await blockKinds().catch(() => [
    '文字',
    '长文本',
    '数值',
    '日期',
    '下拉',
    '链接',
    '图片',
    '附件',
    '标签',
    'BOM清单',
    '小标题',
    '分隔线'
  ])
  // 从数据页点「模板 X」跳过来：直接打开那一个，别先落到清单里的第一个
  const nav = app.consumeNav('template')
  await loadList(nav?.template)
})

onBeforeUnmount(() => clearLeaveGuard(leaveGuard))
</script>

<template>
  <div class="view">
    <div class="toolbar">
      <strong>数据模板</strong>
      <span class="sep" />
      <el-button :icon="Refresh" @click="refreshAll">重读</el-button>
      <el-button type="primary" :icon="Plus" @click="openStarter">新建</el-button>
      <span class="sep" />
      <!-- 查看 / 编辑两态：默认查看，点「编辑」才能改 -->
      <template v-if="mode === 'view'">
        <el-button :disabled="!draft" @click="startEdit">编辑</el-button>
        <el-button :icon="DocumentAdd" :disabled="!draft" @click="duplicate">另存为副本</el-button>
        <el-button :disabled="!draft || dirty" @click="makePage">用它建一页</el-button>
        <el-button :icon="Delete" :disabled="!draft || locked" @click="remove">删除</el-button>
      </template>
      <template v-else>
        <el-button type="primary" :disabled="!draft" @click="save">
          保存{{ dirty ? '（未保存）' : '' }}
        </el-button>
        <el-button @click="finishEdit">完成</el-button>
      </template>
      <span class="fill" />
      <!-- 预览两态都能开：查看时看排版，编辑时拖分隔条调宽 -->
      <el-button :icon="View" :disabled="!draft" @click="previewOpen = true">排版预览</el-button>
      <el-tag v-if="draft && locked" size="small" type="warning" effect="plain">
        随工具页锁定 · 字段不可改
      </el-tag>
      <el-tag v-else-if="mode === 'view'" size="small" effect="plain">只读 · 点「编辑」才能改</el-tag>
      <el-tag v-else-if="dirty" size="small" effect="plain">● 有改动没保存</el-tag>
      <span class="hint">{{ mode === 'edit' ? 'Ctrl+S 保存' : '' }}</span>
    </div>

    <div class="body">
      <!-- 左：模板清单（分组 / 多选 / 拖拽归类） -->
      <TemplateList
        :metas="metas"
        :groups="templateBuckets"
        :active-name="selected"
        :dirty="dirty"
        :multi-mode="multiMode"
        :selected="pickedTemplates"
        :all-picked="allPickedTemplates"
        :collapsed="tplCollapsed"
        :drag-id="dragId"
        :drag-over-id="dragOverId"
        :drag-after="dragAfter"
        :drag-over-group="dragOverGroup"
        @open="onTemplateClick"
        @add-group="addGroup"
        @toggle-multi="toggleMulti"
        @toggle-all="toggleAllTemplates"
        @delete-selected="deleteSelectedTemplates"
        @toggle-pick="onPickTemplate"
        @toggle-collapse="toggleCollapse"
        @expand-all="expandAll"
        @collapse-all="collapseAll"
        @add-subgroup="addGroup"
        @rename-group="renameGroup"
        @remove-group="removeGroup"
        @drag-start="(name: string, event: PointerEvent) => startTemplateDrag({ id: name }, event)"
      />

      <!-- 右：这个模板的定义 -->
      <section v-if="draft" class="detail scroll">
        <div class="basic">
          <label class="field">
            <span>名称</span>
            <el-input
              v-model="draft.名称"
              size="small"
              :disabled="readonly"
              placeholder="也是模板文件名"
            />
          </label>
          <label class="field">
            <span>默认单位</span>
            <el-input v-model="draft.单位" size="small" :disabled="readonly" placeholder="mm" />
          </label>
          <label class="field wide">
            <span>说明</span>
            <el-input
              v-model="draft.说明"
              size="small"
              :disabled="readonly"
              placeholder="这个模板是干什么用的"
            />
          </label>
        </div>

        <div class="hint">
          {{ saved ? `模板文件：${saved.名称}.json` : '还没保存过' }}
          <template v-if="usedBy.length"> · 有 {{ usedBy.length }} 个工具页在用：{{ usedBy.join('、') }}</template>
        </div>

        <BlockSection
          :blocks="draft.块"
          :locked="readonly"
          :kinds="kinds"
          :scripts="scripts"
          :scripts-loading="scriptsLoading"
          :macros="macros"
          :macros-loading="macrosLoading"
          @add="addBlock"
          @update="updateBlock"
          @remove="removeBlockAt"
          @move="moveBlock"
          @changed="onSectionChanged"
          @reload-scripts="reloadScripts"
          @reload-macros="reloadMacros"
        />

        <TableSection
          :table="draft.表 ?? null"
          :locked="readonly"
          @create="createTable"
          @remove="removeTable"
          @add-column="addColumn"
          @update-column="updateColumn"
          @remove-column="removeColumnAt"
          @move-column="moveColumn"
          @changed="onSectionChanged"
        />

        <!-- 校验 -->
        <section class="section">
          <header>
            <h4>
              校验
              <template v-if="problems.length">
                ：{{ errorCount }} 个错误 · {{ warnCount }} 个提醒
              </template>
              <template v-else>：没问题</template>
            </h4>
            <span class="fill" />
            <el-button size="small" @click="revalidate">重新校验</el-button>
          </header>
          <ul v-if="problems.length" class="problems">
            <li v-for="(problem, index) in problems" :key="index" :class="{ err: problem.error }">
              {{ problem.error ? '✕' : '!' }} {{ problem.text }}
            </li>
          </ul>
          <div v-else class="hint">有错误时「保存」会拒绝写盘（旧版同样口径）。</div>
        </section>
      </section>
      <el-empty v-else description="左边挑一个模板，或者点「新建」" class="center" />
    </div>

    <!-- 排版预览：拖分隔条改块的占宽（改动落到草稿，仍然要「保存」才写盘） -->
    <TemplatePreview
      v-model="previewOpen"
      :blocks="draft?.块 ?? []"
      :name="draft?.名称 ?? ''"
      :locked="locked"
      @resize="resizeBlocks"
    />

    <!-- 新建：先挑起点 -->
    <el-dialog v-model="starter.open" title="新建模板" width="420px" align-center>
      <el-radio-group v-model="starter.kind" class="starters">
        <el-radio v-for="item in STARTERS" :key="item.id" :value="item.id" class="starter">
          <span class="starter-label">{{ item.label }}</span>
          <span class="hint">{{ item.note }}</span>
        </el-radio>
      </el-radio-group>
      <el-input
        v-model="starter.name"
        size="default"
        placeholder="模板名（留空就用起点的名字）"
        class="starter-name"
      />
      <template #footer>
        <el-button @click="starter.open = false">取消</el-button>
        <el-button type="primary" @click="create">新建</el-button>
      </template>
    </el-dialog>

  </div>
</template>

<style scoped>
.body {
  flex: 1;
  display: flex;
  min-height: 0;
}

/* 右栏：模板定义 */.detail {
  flex: 1;
  min-width: 0;
  overflow: auto;
  padding: 10px 14px;
  display: flex;
  flex-direction: column;
  gap: 10px;
  background: var(--panel);
}

.center {
  flex: 1;
}

.basic {
  display: flex;
  flex-wrap: wrap;
  gap: 8px 16px;
  align-items: flex-end;
}

.field {
  display: flex;
  flex-direction: column;
  gap: 2px;
  min-width: 150px;
}

.field > span {
  font-size: 11px;
  color: var(--muted);
}

.field.wide {
  flex: 1;
  min-width: 240px;
}

.problems {
  margin: 0;
  padding-left: 18px;
  font-size: 12px;
  color: var(--muted);
}

.problems li.err {
  color: var(--danger);
}

.starters {
  display: flex;
  flex-direction: column;
  gap: 6px;
  align-items: stretch;
}

.starter {
  height: auto;
  margin: 0;
  padding: 6px 8px;
  border: 1px solid var(--border);
  border-radius: var(--radius-sm);
  display: flex;
  align-items: flex-start;
}

.starter :deep(.el-radio__label) {
  display: flex;
  flex-direction: column;
  gap: 1px;
  line-height: 1.4;
}

.starter-label {
  font-size: 12.5px;
  color: var(--text);
}

.starter-name {
  margin-top: 10px;
}

.fill {
  flex: 1;
}
</style>
