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
import { Delete, DocumentAdd, Plus, Refresh } from '@element-plus/icons-vue'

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
import { confirmAction, promptText, toastError, toastOk } from '../ui/feedback'
import { clearLeaveGuard, setLeaveGuard } from '../ui/leaveGuard'
import { useHotkeys } from '../ui/hotkeys'

/** 纯 JSON 克隆：`structuredClone` 不能克隆 Vue 的响应式代理（会抛 DataCloneError）。 */
function clone<T>(value: T): T {
  return JSON.parse(JSON.stringify(value)) as T
}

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

const locked = computed(() => draft.value?.锁定 === true)
const table = computed(() => draft.value?.表 ?? null)
const dirty = computed(() => {
  if (!draft.value) return false
  if (!saved.value) return true
  return JSON.stringify(draft.value) !== JSON.stringify(saved.value)
})
const errorCount = computed(() => problems.value.filter((item) => item.error).length)
const warnCount = computed(() => problems.value.length - errorCount.value)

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
 * 模板编辑没有「自动保存」，改动只活在这份内存草稿里：换掉它就真没了。
 * 没有改动直接放行；有改动弹确认，用户点取消就留在原地。
 */
async function canDiscard(where: string): Promise<boolean> {
  if (!dirty.value) return true
  return confirmAction(`模板「${draft.value?.名称 ?? ''}」有改动没保存，${where}会丢掉这些改动。`, {
    title: '未保存的改动',
    danger: true,
    confirmText: '丢掉改动'
  })
}

/** 导航守卫；存下来是为了卸载时只注销自己那一份（见 `ui/leaveGuard.ts`）。 */
const leaveGuard = () => canDiscard('离开')

async function open(name: string) {
  // 切模板会整份换掉草稿：有改动先问一句，别让用户点一下就无声丢掉
  if (!(await canDiscard('切换模板'))) return
  selected.value = name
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
// 块：加 / 改（弹窗）/ 挪 / 删
// ---------------------------------------------------------------------------
interface BlockForm extends BlockDef {
  /** 下拉候选值在弹窗里用一个输入框编辑，`、` 分隔。 */
  选项文本: string
}

const blockDialog = ref<{ open: boolean; index: number; form: BlockForm | null }>({
  open: false,
  index: -1,
  form: null
})

/** 脚本目录里的 .py（脚本块的脚本下拉框）。 */
const scripts = ref<string[]>([])

/** 重新读脚本目录时的转圈标记。 */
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

/** 可被「复制」「脚本」引用的其它块（排除正在编辑的这块）。 */
const copyCandidates = computed(() =>
  (draft.value?.块 ?? []).filter((block) => block.键 !== blockDialog.value.form?.键)
)

/** 写块的第 n 个选项（判断块 = [块A, 块B]；脚本块 = [脚本, 参数块, 写回块]）。 */
function setOption(index: number, value: string) {
  const form = blockDialog.value.form
  if (!form) return
  const next = [...(form.选项 ?? [])]
  while (next.length <= index) next.push('')
  next[index] = value
  form.选项 = next
}

const alignOptions = ['居左', '居中', '居右']
const sizeOptions = ['小', '正常', '大']

/**
 * 宏都来自宏目录（程序里不再内置）。切到「CATIA宏」时，如果目录里有宏就预填第一个，
 * 省得人以为「还得自己去放一个文件」；目录是空的就留空，让人自己去放。
 */
function onTypeChange(kind: string) {
  const form = blockDialog.value.form
  if (!form) return
  if (kind === 'CATIA宏' && !form.选项?.[0] && macros.value[0]) setOption(0, macros.value[0])
}

function blankBlock(): BlockForm {
  const keys = new Set((draft.value?.块 ?? []).map((block) => block.键))
  let key = '新块'
  let index = 2
  while (keys.has(key)) key = `新块${index++}`
  return {
    键: key,
    显示名: '',
    类型: '文字',
    分组: '',
    占宽: '半栏',
    必填: false,
    单位: '',
    选项: [],
    说明: '',
    对齐: '居左',
    字号: '正常',
    加粗: false,
    选项文本: ''
  }
}

function addBlock() {
  if (!draft.value || locked.value) return
  blockDialog.value = { open: true, index: -1, form: blankBlock() }
}

function editBlock(index: number) {
  const block = draft.value?.块[index]
  if (!block || locked.value) return
  blockDialog.value = {
    open: true,
    index,
    form: { ...clone(block), 选项文本: (block.选项 ?? []).join('、') }
  }
}

function confirmBlock() {
  const { index, form } = blockDialog.value
  if (!draft.value || !form) return
  const block: BlockDef = {
    键: form.键.trim(),
    显示名: form.显示名.trim(),
    类型: form.类型,
    分组: form.分组.trim(),
    占宽: form.占宽,
    必填: form.必填,
    单位: form.单位.trim(),
    // 下拉的候选值从输入框拆；「复制」「脚本」「判断」的选项是弹窗里选的，原样保留
    // （以前一律清空，脚本块选的脚本 / 复制块勾的块保存后就没了）
    选项:
      form.类型 === '下拉'
        ? form.选项文本
            .split(/[、,，]/)
            .map((item) => item.trim())
            .filter(Boolean)
        : form.类型 === 'CATIA宏'
          ? // 位置参数：[宏, 目标值块, 状态写回块]。空位必须留着，
            // 否则「只填了宏和写回块」时写回块会顶到目标位上
            (form.选项 ?? []).slice(0, 3).map((item) => item ?? '')
          : form.类型 === '复制' || form.类型 === '脚本' || form.类型 === '判断'
            ? (form.选项 ?? []).filter(Boolean)
            : [],
    说明: form.说明.trim(),
    对齐: form.对齐,
    字号: form.字号,
    加粗: form.加粗
  }
  if (!block.键) {
    app.setStatus('块的「键」不能空（数据的落点）', 'error')
    return
  }
  const duplicate = draft.value.块.some(
    (item, at) => item.键 === block.键 && at !== index
  )
  if (duplicate) {
    app.setStatus(`键「${block.键}」已经有一个块用了`, 'error')
    return
  }
  if (index >= 0) draft.value.块[index] = block
  else draft.value.块.push(block)
  blockDialog.value = { open: false, index: -1, form: null }
  void revalidate()
}

async function removeBlock(index: number) {
  const block = draft.value?.块[index]
  if (!draft.value || !block || locked.value) return
  const ok = await confirmAction(
    `删掉块「${block.显示名 || block.键}」？\n页面上已经录的值会变成孤儿数据，仍然保留在文件里。`,
    { title: '删除块', danger: true, confirmText: '删除' }
  )
  if (!ok) return
  draft.value.块.splice(index, 1)
  void revalidate()
}

/**
 * 拖动排序：`kind` 区分块表 / 列表，`from` 起始行，`over` 现在停在哪一行。
 *
 * 没用 HTML5 拖放（`draggable` + `dragstart`）：WebView2 里从 `<tr>` 里的把手起拖
 * 根本触发不了 `dragstart`，实测完全拖不动。改成**指针事件**自己算：按住把手 →
 * 跟手找光标下的行 → 松手按那行落位。行首高亮用 `row-class-name` 标出来。
 */
const drag = ref<{ kind: 'block' | 'column' | ''; from: number; over: number }>({
  kind: '',
  from: -1,
  over: -1
})

function beginDrag(kind: 'block' | 'column', index: number, event: PointerEvent) {
  if (locked.value) return
  event.preventDefault()
  drag.value = { kind, from: index, over: index }
  window.addEventListener('pointermove', onDragMove)
  window.addEventListener('pointerup', onDragEnd, { once: true })
}

/** 光标下的行下标（拖动时事件目标是把手，得用 elementFromPoint 找行）。 */
function rowIndexAt(x: number, y: number): number {
  const element = document.elementFromPoint(x, y)
  const row = element?.closest('tbody tr')
  if (!row || !row.parentElement) return -1
  return Array.from(row.parentElement.querySelectorAll('tr')).indexOf(row as HTMLTableRowElement)
}

function onDragMove(event: PointerEvent) {
  if (drag.value.from < 0) return
  const index = rowIndexAt(event.clientX, event.clientY)
  if (index >= 0 && index !== drag.value.over) drag.value.over = index
}

function onDragEnd(event: PointerEvent) {
  window.removeEventListener('pointermove', onDragMove)
  const state = drag.value
  drag.value = { kind: '', from: -1, over: -1 }
  if (state.from < 0) return
  const to = rowIndexAt(event.clientX, event.clientY)
  if (to < 0 || to === state.from) return
  if (state.kind === 'block') moveItem(draft.value?.块, state.from, to)
  else moveItem(table.value?.列, state.from, to)
  void revalidate()
}

/** 拖动时把「将落到这一行」标出来。 */
function rowClassOf({ rowIndex }: { rowIndex: number }) {
  if (drag.value.from < 0 || drag.value.over !== rowIndex) return ''
  return drag.value.from === rowIndex ? 'drag-self' : 'drag-over'
}

/** 把一个元素从 `from` 挪到 `to`（块表 / 列表共用）。 */
function moveItem<T>(list: T[] | undefined, from: number, to: number) {
  if (!list || from < 0 || to < 0 || from >= list.length || to >= list.length) return
  const [item] = list.splice(from, 1)
  list.splice(to, 0, item)
}

// ---------------------------------------------------------------------------
// 表与列
// ---------------------------------------------------------------------------
const columnDialog = ref<{ open: boolean; index: number; form: ColumnForm | null }>({
  open: false,
  index: -1,
  form: null
})

interface ColumnForm extends ColumnDef {
  /** 表头在弹窗里写一行，多段用 `/` 分隔。 */
  表头文本: string
}

async function toggleTable() {
  if (!draft.value || locked.value) return
  if (draft.value.表) {
    const ok = await confirmAction(
      '去掉这张表？表定义会丢，页面上已经录的表数据仍保留在条目里。',
      { title: '去掉表', danger: true, confirmText: '去掉' }
    )
    if (!ok) return
    delete draft.value.表
  } else {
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
  void revalidate()
}

function addColumn() {
  if (!table.value || locked.value) return
  const keys = new Set(table.value.列.map((column) => column.键))
  let key = '新列'
  let index = 2
  while (keys.has(key)) key = `新列${index++}`
  columnDialog.value = {
    open: true,
    index: -1,
    form: { 键: key, 表头: [key], 表头文本: key, 单位: '', 类型: '文字', 对齐: '', 宽度: 0 }
  }
}

function editColumn(index: number) {
  const column = table.value?.列[index]
  if (!column || locked.value) return
  columnDialog.value = {
    open: true,
    index,
    form: {
      ...clone(column),
      表头文本: (column.表头 ?? []).join(' / ')
    }
  }
}

function confirmColumn() {
  const { index, form } = columnDialog.value
  const target = table.value
  if (!target || !form) return
  const column: ColumnDef = {
    键: form.键.trim(),
    表头: form.表头文本
      .split('/')
      .map((part) => part.trim())
      .filter(Boolean),
    单位: form.单位.trim(),
    类型: form.类型,
    对齐: form.对齐,
    宽度: Number(form.宽度) || 0
  }
  if (!column.键) {
    app.setStatus('列的「键」不能空', 'error')
    return
  }
  if (!column.表头.length) column.表头 = [column.键]
  const duplicate = target.列.some((item, at) => item.键 === column.键 && at !== index)
  if (duplicate) {
    app.setStatus(`列键「${column.键}」已经有一个列用了`, 'error')
    return
  }
  if (index >= 0) target.列[index] = column
  else target.列.push(column)
  columnDialog.value = { open: false, index: -1, form: null }
  void revalidate()
}

async function removeColumn(index: number) {
  const column = table.value?.列[index]
  if (!table.value || !column || locked.value) return
  const ok = await confirmAction(`删掉列「${column.键}」？`, {
    title: '删除列',
    danger: true,
    confirmText: '删除'
  })
  if (!ok) return
  table.value.列.splice(index, 1)
  void revalidate()
}



/** 表格里「表头」一列的显示文本。 */
const headerText = (column: ColumnDef) => (column.表头 ?? []).join(' / ') || '—'
/** 块列表里「排版」一列的显示文本（对齐 · 字号 · 粗）。 */
const layoutText = (block: BlockDef) =>
  [block.对齐 || '居左', block.字号 || '正常', block.加粗 ? '粗' : ''].filter(Boolean).join(' · ')

/** 表格行带上真实下标：`el-table` 回调给的是行对象，在响应式数组上 indexOf 找不到。 */
const blockRows = computed(() =>
  (draft.value?.块 ?? []).map((block, index) => ({ block, index }))
)
const columnRows = computed(() =>
  (table.value?.列 ?? []).map((column, index) => ({ column, index }))
)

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
    '小标题',
    '分隔线'
  ])
  await loadList()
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
      <el-button :disabled="!draft || locked" @click="save">
        保存{{ dirty ? '（未保存）' : '' }}
      </el-button>
      <el-button :icon="DocumentAdd" :disabled="!draft" @click="duplicate">另存为副本</el-button>
      <el-button :disabled="!draft || dirty" @click="makePage">用它建一页</el-button>
      <el-button :icon="Delete" :disabled="!draft || locked" @click="remove">删除</el-button>
      <span class="fill" />
      <el-tag v-if="draft && locked" size="small" type="warning" effect="plain">
        随工具页锁定 · 字段不可改
      </el-tag>
      <el-tag v-else-if="dirty" size="small" effect="plain">● 有改动没保存</el-tag>
      <span class="hint">Ctrl+S 保存</span>
    </div>

    <div class="body">
      <!-- 左：模板清单（点一行打开） -->
      <aside class="tpl-list">
        <div class="list-head">模板 {{ metas.length }}</div>
        <div class="list scroll">
          <div
            v-for="meta in metas"
            :key="meta.name"
            class="item"
            :class="{ active: meta.name === selected }"
            :title="meta.error ? `读不出来：${meta.error}` : meta.note || meta.name"
            @click="open(meta.name)"
          >
            <span class="name" :class="{ broken: Boolean(meta.error) }">{{ meta.title }}</span>
            <span class="meta hint">
              <template v-if="meta.error">读不出来：{{ meta.error }}</template>
              <template v-else>
                {{ meta.blocks }} 块<template v-if="meta.hasTable"> · 带表</template>
                <template v-if="meta.locked"> · 随页锁定</template>
              </template>
            </span>
          </div>
          <el-empty v-if="metas.length === 0" description="还没有模板，点「新建」" :image-size="56" />
        </div>
      </aside>

      <!-- 右：这个模板的定义 -->
      <section v-if="draft" class="detail scroll">
        <div class="basic">
          <label class="field">
            <span>名称</span>
            <el-input
              v-model="draft.名称"
              size="small"
              :disabled="locked"
              placeholder="也是模板文件名"
            />
          </label>
          <label class="field">
            <span>默认单位</span>
            <el-input v-model="draft.单位" size="small" :disabled="locked" placeholder="mm" />
          </label>
          <label class="field wide">
            <span>说明</span>
            <el-input
              v-model="draft.说明"
              size="small"
              :disabled="locked"
              placeholder="这个模板是干什么用的"
            />
          </label>
        </div>

        <div class="hint">
          {{ saved ? `模板文件：${saved.名称}.json` : '还没保存过' }}
          <template v-if="usedBy.length"> · 有 {{ usedBy.length }} 个工具页在用：{{ usedBy.join('、') }}</template>
        </div>

        <!-- 块 -->
        <section class="section">
          <header>
            <h4>块（表单字段）{{ draft.块.length }}</h4>
            <span class="fill" />
            <el-button size="small" :icon="Plus" :disabled="locked" @click="addBlock">加块</el-button>
          </header>
          <div class="tbl-wrap">
          <el-table
            :data="blockRows"
            :row-class-name="rowClassOf"
            size="small"
            class="tbl"
            empty-text="还没有块，点「加块」"
            @row-click="(row: { block: BlockDef; index: number }) => editBlock(row.index)"
          >
            <el-table-column width="30" align="center">
              <template #default="{ row }">
                <span
                  class="grip"
                  :class="{ moving: drag.kind === 'block' && drag.from === row.index }"
                  title="按住往上/往下拖，松手落位"
                  @pointerdown.stop="beginDrag('block', row.index, $event)"
                  @click.stop
                >
                  ⠿
                </span>
              </template>
            </el-table-column>
            <el-table-column label="显示名" min-width="140">
              <template #default="{ row }">
                <span>{{ row.block.显示名 || '—' }}</span>
                <span class="hint mono key-under">{{ row.block.键 }}</span>
              </template>
            </el-table-column>
            <el-table-column label="类型" width="86">
              <template #default="{ row }">{{ row.block.类型 }}</template>
            </el-table-column>
            <el-table-column label="分组" width="90">
              <template #default="{ row }">{{ row.block.分组 || '—' }}</template>
            </el-table-column>
            <el-table-column label="排版" width="132">
              <template #default="{ row }">{{ layoutText(row.block) }}</template>
            </el-table-column>
            <el-table-column label="占宽" width="62">
              <template #default="{ row }">{{ row.block.占宽 }}</template>
            </el-table-column>
            <el-table-column label="必填" width="56">
              <template #default="{ row }">{{ row.block.必填 ? '是' : '—' }}</template>
            </el-table-column>
            <el-table-column width="40" align="right">
              <template #default="{ row }">
                <el-button
                  size="small"
                  text
                  type="danger"
                  :disabled="locked"
                  title="删掉这个块"
                  @click.stop="removeBlock(row.index)"
                >
                  ×
                </el-button>
              </template>
            </el-table-column>
          </el-table>
          </div>
          <div class="hint">点一行改它；键定下就别改（改键等于让存量数据变成孤儿）。</div>
        </section>

        <!-- 表 -->
        <section class="section">
          <header>
            <h4>表</h4>
            <span class="fill" />
            <el-button size="small" :disabled="locked" @click="toggleTable">
              {{ draft.表 ? '去掉表' : '加一张表' }}
            </el-button>
          </header>

          <div v-if="!draft.表" class="hint">这个模板没有表（只用块录文字 / 数值）。</div>
          <template v-else-if="table">
            <div class="basic">
              <label class="field">
                <span>表名（键）</span>
                <el-input v-model="table.键" size="small" :disabled="locked" />
              </label>
              <label class="field">
                <span>行键列</span>
                <el-input
                  v-model="table.行键列"
                  size="small"
                  :disabled="locked"
                  placeholder="留空 = 每条自己选"
                />
              </label>
              <label class="field narrow">
                <span>统一列宽</span>
                <el-input-number
                  v-model="table.统一列宽"
                  size="small"
                  :min="0"
                  :step="10"
                  :disabled="locked"
                  controls-position="right"
                />
              </label>
              <label class="field narrow">
                <span>行高</span>
                <el-input-number
                  v-model="table.行高"
                  size="small"
                  :min="0"
                  :step="2"
                  :disabled="locked"
                  controls-position="right"
                />
              </label>
              <label class="field">
                <span>内容对齐</span>
                <el-select v-model="table.内容对齐" size="small" :disabled="locked">
                  <el-option v-for="item in alignOptions" :key="item" :label="item" :value="item" />
                </el-select>
              </label>
            </div>

            <div class="switches">
              <el-checkbox v-model="table.列不固定" :disabled="locked">
                列不固定（每条自己定列）
              </el-checkbox>
              <el-checkbox v-model="table.显示表格线" :disabled="locked">显示表格线</el-checkbox>
              <el-checkbox v-model="table.整栏" :disabled="locked">整栏（表格独占一行）</el-checkbox>
            </div>

            <header class="sub">
              <h4>列 {{ table.列.length }}</h4>
              <span class="fill" />
              <el-button size="small" :icon="Plus" :disabled="locked" @click="addColumn">加列</el-button>
            </header>
            <div class="tbl-wrap">
            <el-table
              :data="columnRows"
              :row-class-name="rowClassOf"
              size="small"
              class="tbl"
              empty-text="还没有列，点「加列」"
              @row-click="(row: { column: ColumnDef; index: number }) => editColumn(row.index)"
            >
              <el-table-column width="30" align="center">
                <template #default="{ row }">
                  <span
                    class="grip"
                    :class="{ moving: drag.kind === 'column' && drag.from === row.index }"
                    title="按住往左/往右拖，松手落位"
                    @pointerdown.stop="beginDrag('column', row.index, $event)"
                    @click.stop
                  >
                    ⠿
                  </span>
                </template>
              </el-table-column>
              <el-table-column label="键" width="120">
                <template #default="{ row }"><span class="mono">{{ row.column.键 }}</span></template>
              </el-table-column>
              <el-table-column label="表头（多段用 / 分隔）" min-width="180">
                <template #default="{ row }">{{ headerText(row.column) }}</template>
              </el-table-column>
              <el-table-column label="单位" width="70">
                <template #default="{ row }">{{ row.column.单位 || '—' }}</template>
              </el-table-column>
              <el-table-column label="类型" width="70">
                <template #default="{ row }">{{ row.column.类型 || '文字' }}</template>
              </el-table-column>
              <el-table-column label="宽度" width="70">
                <template #default="{ row }">
                  {{ row.column.宽度 > 0 ? `${row.column.宽度}px` : '默认' }}
                </template>
              </el-table-column>
              <el-table-column width="40" align="right">
                <template #default="{ row }">
                  <el-button
                    size="small"
                    text
                    type="danger"
                    :disabled="locked"
                    title="删掉这一列"
                    @click.stop="removeColumn(row.index)"
                  >
                    ×
                  </el-button>
                </template>
              </el-table-column>
            </el-table>
            </div>
          </template>
        </section>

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

    <!-- 编辑块 -->
    <el-dialog v-model="blockDialog.open" :title="blockDialog.index >= 0 ? '编辑块' : '加一个块'" width="520px" align-center>
      <el-form v-if="blockDialog.form" label-width="72px" size="small" class="form">
        <el-form-item label="显示名">
          <el-input v-model="blockDialog.form.显示名" placeholder="表单上写什么，空则用键" />
        </el-form-item>
        <el-form-item label="键">
          <el-input v-model="blockDialog.form.键" class="mono" placeholder="数据的落点，模板内唯一" />
        </el-form-item>
        <el-form-item label="类型">
          <el-select v-model="blockDialog.form.类型" class="fill-w" @change="onTypeChange">
            <el-option v-for="kind in kinds" :key="kind" :label="kind" :value="kind" />
          </el-select>
        </el-form-item>
        <el-form-item label="分组">
          <el-input v-model="blockDialog.form.分组" placeholder="分节标题，同组排在一起（可空）" />
        </el-form-item>
        <el-form-item label="占宽">
          <el-radio-group v-model="blockDialog.form.占宽">
            <el-radio value="半栏">半栏</el-radio>
            <el-radio value="整栏">整栏</el-radio>
          </el-radio-group>
        </el-form-item>
        <el-form-item label="单位">
          <el-input v-model="blockDialog.form.单位" placeholder="mm / °（可空）" />
        </el-form-item>
        <el-form-item v-if="blockDialog.form.类型 === '下拉'" label="候选值">
          <el-input v-model="blockDialog.form.选项文本" placeholder="用「、」或逗号分隔" />
        </el-form-item>
        <!-- 判断块：选两个块比较内容是否相同 -->
        <el-form-item v-if="blockDialog.form.类型 === '判断'" label="比较哪两个块">
          <div class="judge-pick">
            <el-select
              :model-value="blockDialog.form.选项[0] ?? ''"
              size="small"
              placeholder="块 A"
              @update:model-value="setOption(0, String($event ?? ''))"
            >
              <el-option
                v-for="other in copyCandidates"
                :key="other.键"
                :label="other.显示名"
                :value="other.键"
              />
            </el-select>
            <span class="hint">vs</span>
            <el-select
              :model-value="blockDialog.form.选项[1] ?? ''"
              size="small"
              placeholder="块 B"
              @update:model-value="setOption(1, String($event ?? ''))"
            >
              <el-option
                v-for="other in copyCandidates"
                :key="other.键"
                :label="other.显示名"
                :value="other.键"
              />
            </el-select>
          </div>
        </el-form-item>
        <!-- 复制块：勾选要复制哪些块 -->
        <el-form-item v-if="blockDialog.form.类型 === '复制'" label="复制哪些块">
          <el-select
            v-model="blockDialog.form.选项"
            multiple
            collapse-tags
            placeholder="选要复制的块"
            style="width: 100%"
          >
            <el-option
              v-for="other in copyCandidates"
              :key="other.键"
              :label="`${other.显示名}（${other.键}）`"
              :value="other.键"
            />
          </el-select>
        </el-form-item>
        <!-- CATIA宏：宏文件 / 目标值来源块 / 状态写回块 -->
        <template v-if="blockDialog.form.类型 === 'CATIA宏'">
          <el-form-item label="宏">
            <div class="row-fill">
              <el-select
                :model-value="blockDialog.form.选项[0] ?? ''"
                filterable
                allow-create
                placeholder="宏目录里的 .catvbs / .CATScript"
                style="flex: 1"
                @update:model-value="setOption(0, String($event ?? ''))"
              >
                <el-option v-for="name in macros" :key="name" :label="name" :value="name" />
              </el-select>
              <el-button
                text
                :icon="Refresh"
                :loading="macrosLoading"
                title="重新读取宏目录"
                @click="reloadMacros"
              />
            </div>
          </el-form-item>
          <el-form-item label="目标值取哪个块">
            <el-select
              :model-value="blockDialog.form.选项[1] ?? ''"
              clearable
              placeholder="（零件号 / 实例名所在的块）"
              style="width: 100%"
              @update:model-value="setOption(1, String($event ?? ''))"
            >
              <el-option
                v-for="other in copyCandidates"
                :key="other.键"
                :label="`${other.显示名}（${other.键}）`"
                :value="other.键"
              />
            </el-select>
          </el-form-item>
          <el-form-item label="状态写回哪个块">
            <el-select
              :model-value="blockDialog.form.选项[2] ?? ''"
              clearable
              placeholder="（不写回，只在块里显示）"
              style="width: 100%"
              @update:model-value="setOption(2, String($event ?? ''))"
            >
              <el-option
                v-for="other in copyCandidates"
                :key="other.键"
                :label="`${other.显示名}（${other.键}）`"
                :value="other.键"
              />
            </el-select>
          </el-form-item>
          <el-form-item label="宏的参数">
            <div class="hint block-tip">
              宏里写 <code>' @param 名字 说明</code> 就能多带参数（按声明顺序传），
              写 <code>' @out 键 说明</code> 声明输出；
              执行时「宏块的参数」里填 <code>@块键</code> 取那个块的值，
              输出按同名块自动写回条目。<br />
              没写 <code>@param</code> 的老宏只认上面这一个目标值。
            </div>
          </el-form-item>
        </template>
        <!-- 脚本块：脚本 / 参数来源块 / 结果写回块 -->
        <template v-if="blockDialog.form.类型 === '脚本'">
          <el-form-item label="脚本">
            <div class="row-fill">
              <el-select
                :model-value="blockDialog.form.选项[0] ?? ''"
                filterable
                allow-create
                placeholder="脚本目录里的 .py"
                style="width: 100%"
                @update:model-value="setOption(0, String($event ?? ''))"
              >
                <el-option v-for="name in scripts" :key="name" :label="name" :value="name" />
              </el-select>
              <el-button
                text
                :icon="Refresh"
                :loading="scriptsLoading"
                title="重新读取脚本目录（新拷进去的 .py 会出现在下拉里）"
                @click="reloadScripts"
              />
            </div>
          </el-form-item>
          <el-form-item label="参数取哪个块">
            <el-select
              :model-value="blockDialog.form.选项[1] ?? ''"
              clearable
              placeholder="（不传参）"
              style="width: 100%"
              @update:model-value="setOption(1, String($event ?? ''))"
            >
              <el-option
                v-for="other in copyCandidates"
                :key="other.键"
                :label="`${other.显示名}（${other.键}）`"
                :value="other.键"
              />
            </el-select>
          </el-form-item>
          <el-form-item label="结果写回哪个块">
            <el-select
              :model-value="blockDialog.form.选项[2] ?? ''"
              clearable
              placeholder="（只在本块显示）"
              style="width: 100%"
              @update:model-value="setOption(2, String($event ?? ''))"
            >
              <el-option
                v-for="other in copyCandidates"
                :key="other.键"
                :label="`${other.显示名}（${other.键}）`"
                :value="other.键"
              />
            </el-select>
          </el-form-item>
        </template>
        <el-form-item label="说明">
          <el-input v-model="blockDialog.form.说明" placeholder="输入框下面的灰色小字（可空）" />
        </el-form-item>
        <el-form-item label="对齐">
          <el-radio-group v-model="blockDialog.form.对齐">
            <el-radio v-for="item in alignOptions" :key="item" :value="item">{{ item }}</el-radio>
          </el-radio-group>
        </el-form-item>
        <el-form-item label="字号">
          <el-radio-group v-model="blockDialog.form.字号">
            <el-radio v-for="item in sizeOptions" :key="item" :value="item">{{ item }}</el-radio>
          </el-radio-group>
        </el-form-item>
        <el-form-item label="加粗">
          <el-checkbox v-model="blockDialog.form.加粗">显示时加粗</el-checkbox>
        </el-form-item>
        <el-form-item label="必填">
          <el-checkbox v-model="blockDialog.form.必填">没填就不让存</el-checkbox>
        </el-form-item>
      </el-form>
      <template #footer>
        <el-button @click="blockDialog.open = false">取消</el-button>
        <el-button type="primary" @click="confirmBlock">确定</el-button>
      </template>
    </el-dialog>

    <!-- 编辑列 -->
    <el-dialog
      v-model="columnDialog.open"
      :title="columnDialog.index >= 0 ? '编辑列' : '加一列'"
      width="460px"
      align-center
    >
      <el-form v-if="columnDialog.form" label-width="72px" size="small" class="form">
        <el-form-item label="键">
          <el-input v-model="columnDialog.form.键" class="mono" placeholder="数据的落点，表内唯一" />
        </el-form-item>
        <el-form-item label="表头">
          <el-input v-model="columnDialog.form.表头文本" placeholder="多段用 / 分隔，如：对边 / s max" />
        </el-form-item>
        <el-form-item label="单位">
          <el-input v-model="columnDialog.form.单位" placeholder="mm（可空）" />
        </el-form-item>
        <el-form-item label="类型">
          <el-radio-group v-model="columnDialog.form.类型">
            <el-radio value="文字">文字</el-radio>
            <el-radio value="数值">数值</el-radio>
          </el-radio-group>
        </el-form-item>
        <el-form-item label="对齐">
          <el-radio-group v-model="columnDialog.form.对齐">
            <el-radio value="">跟随表</el-radio>
            <el-radio v-for="item in alignOptions" :key="item" :value="item">{{ item }}</el-radio>
          </el-radio-group>
        </el-form-item>
        <el-form-item label="宽度">
          <el-input-number
            v-model="columnDialog.form.宽度"
            :min="0"
            :step="10"
            controls-position="right"
          />
          <span class="hint inline">0 = 用统一列宽 / 默认 90px</span>
        </el-form-item>
      </el-form>
      <template #footer>
        <el-button @click="columnDialog.open = false">取消</el-button>
        <el-button type="primary" @click="confirmColumn">确定</el-button>
      </template>
    </el-dialog>
  </div>
</template>

<style scoped>
/* 宏参数说明：两行以内，别把弹窗撑高 */
.block-tip {
  line-height: 1.6;
}

.block-tip code {
  padding: 0 4px;
  border-radius: 3px;
  background: var(--panel-2, rgba(0, 0, 0, 0.05));
  font-family: var(--font-mono);
}

/* 判断块：两个块下拉并排 */
.judge-pick {
  display: flex;
  align-items: center;
  gap: 6px;
  width: 100%;
}

.judge-pick :deep(.el-select) {
  flex: 1;
}

.body {
  flex: 1;
  display: flex;
  min-height: 0;
}

/* 左栏：模板清单（旧版 236px） */
.tpl-list {
  width: 236px;
  flex: none;
  display: flex;
  flex-direction: column;
  background: var(--panel);
  border-right: 1px solid var(--border);
  min-height: 0;
}

.list-head {
  flex: none;
  padding: 5px 9px;
  font-size: 11px;
  color: var(--muted);
  border-bottom: 1px solid var(--border);
  background: var(--toolbar-bg);
}

.list {
  flex: 1;
  min-height: 0;
  overflow: auto;
  padding: 5px;
}

.item {
  display: flex;
  flex-direction: column;
  align-items: flex-start;
  gap: 1px;
  width: 100%;
  padding: 5px 8px;
  margin-bottom: 3px;
  border: 1px solid var(--border);
  border-radius: var(--radius-sm);
  background: var(--panel);
  cursor: pointer;
}

.item:hover {
  background: var(--row-hover);
  border-color: var(--accent);
}

.item.active {
  background: var(--accent-soft);
  border-color: var(--accent);
}

.item .name {
  font-size: 12.5px;
  color: var(--text);
}

.item.active .name {
  font-weight: 700;
  color: var(--accent-deep);
}

.item .name.broken {
  color: var(--danger);
}

.item .meta {
  font-size: 10.5px;
  width: 100%;
  overflow: hidden;
  white-space: nowrap;
  text-overflow: ellipsis;
}

/* 右栏：模板定义 */
.detail {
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

.field.narrow {
  min-width: 110px;
  width: 110px;
}

.field > span {
  font-size: 11px;
  color: var(--muted);
}

.field.wide {
  flex: 1;
  min-width: 240px;
}

.section {
  border-top: 1px solid var(--border);
  padding-top: 8px;
  display: flex;
  flex-direction: column;
  gap: 6px;
}

.section header,
header.sub {
  display: flex;
  align-items: center;
  gap: 8px;
  margin: 0;
}

header.sub {
  margin-top: 4px;
}

.section h4 {
  margin: 0;
  font-size: 12px;
  color: var(--muted);
  font-weight: 600;
}

.tbl {
  --el-table-border-color: var(--border);
  font-size: 12px;
}

.tbl :deep(.el-table__row) {
  cursor: pointer;
}

/* 紧凑一点：这些表动辄十几行，默认 40~48px 行高太吃屏幕（旧版就是 20 来像素一行） */
.tbl :deep(.el-table .el-table__cell),
.tbl :deep(td.el-table__cell),
.tbl :deep(th.el-table__cell) {
  padding: 1px 0;
}

.tbl :deep(.el-table .cell) {
  padding: 0 8px;
  line-height: 18px;
}

/* 拖动把手：行首一个 ⠿，按住就能整行挪 */
.grip {
  display: inline-block;
  width: 18px;
  text-align: center;
  color: var(--hint-text);
  cursor: grab;
  user-select: none;
}

.grip:hover {
  color: var(--accent);
}

.grip.moving {
  color: var(--accent);
  cursor: grabbing;
}

/* 拖动时：落点行上方一条强调线，正在拖的那行淡下去 */
.tbl :deep(tr.drag-over > td) {
  box-shadow: inset 0 2px 0 var(--accent);
}

.tbl :deep(tr.drag-self > td) {
  opacity: 0.55;
}

.tbl-wrap {
  /* 拖放目标就是整块表格：松手在哪一行就插到哪一行前面 */
  min-height: 8px;
}

/* 行尾的 × 也压到 18px，否则按钮本身把行撑高 */
.tbl :deep(.el-button) {
  height: 18px;
  min-height: 18px;
  padding: 0 4px;
  font-size: 12px;
}

.key-under {
  margin-left: 6px;
  font-size: 10.5px;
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

.switches {
  display: flex;
  flex-wrap: wrap;
  gap: 2px 18px;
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

.form :deep(.el-form-item) {
  margin-bottom: 10px;
}

.fill-w {
  width: 100%;
}

/* 下拉框 + 旁边一颗小按钮（脚本下拉旁的「重新加载」） */
.row-fill {
  display: flex;
  align-items: center;
  gap: 6px;
  width: 100%;
}

.inline {
  margin-left: 8px;
}

.fill {
  flex: 1;
}
</style>
