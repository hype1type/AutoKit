<script setup lang="ts">
/**
 * 接插件库：护套 / 端子 / 防水栓 / 盲堵。
 *
 * **和「标准件目录」是两个库，不是两套界面**：边界是「厂家件」vs「国标件」
 * （Q910、P101 那种编号体系在标准件库，DJ 接插件在这边）。混在一个库里会出现
 * 两边都建同一条，所以数据分开；界面只共用布局习惯，不共用组件 —— `CatalogList`
 * 的 props 带着「缺图 / 三个槽位 / 选型夹」这些标准件目录专有的东西，硬套过来
 * 会让接插件库带上一堆不存在的概念。
 *
 * 页面布局是方案 B：左边类别/系列导览，中间卡片墙，右边固定检查器。
 * 视图只持有状态与业务动作（`draft` 唯一一份）；三块都只画 + emit。
 *
 * 适配判据全在后端（`carre_core::connector_library`）：系列匹配、`适配`显式覆盖优先、
 * 最窄线径区间优先。这一页只把候选画出来 —— 前端抄一份就会和「以后批量导入
 * 走的那条路」算出不同结果。
 */
import { computed, onMounted, ref, watch } from 'vue'
import { Delete, Plus, Search, Upload } from '@element-plus/icons-vue'

import {
  connectorLibraryChangePreview,
  connectorLibraryCounts,
  connectorLibraryFillAll,
  connectorLibraryGroups,
  connectorLibraryGuessFill,
  connectorLibraryHosts,
  connectorLibraryMates,
  connectorLibrarySeries,
  connectorLibraryUsage,
  listConnectorParts,
  removeConnectorPart,
  saveConnectorPart,
  type PartKind,
  type PartRow,
  type PartUsageDoc
} from '../api/connectorLibrary'
import { harnessImpact } from '../api/harness'
import ListPane from '../components/common/ListPane.vue'
import BatchImportDialog from '../components/connector-library/BatchImportDialog.vue'
import PartBoard from '../components/connector-library/PartBoard.vue'
import PartInspector from '../components/connector-library/PartInspector.vue'
import PartList from '../components/connector-library/PartList.vue'
import { useMcpRefresh } from '../composables/useMcpRefresh'
import { useAppStore } from '../stores/app'
import { alertText, confirmAction, toastError, toastOk } from '../ui/feedback'
import { impactMessage, needsImpactConfirm } from '../ui/harnessImpact'
import { changePreviewMessage } from '../ui/partUsage'
import {
  DEFAULT_GROUP,
  emptyPart,
  hasFits,
  normalizePartForKind,
  parseFits,
  validatePart,
  PART_KINDS
} from '../ui/connectorLibraryForm'

/** 左栏类别筛子：`''` = 全部。 */
const ALL = ''

const keyword = ref('')
const kindFilter = ref<string>(ALL)
const groupFilter = ref('')
const seriesFilter = ref('')
const rows = ref<PartRow[]>([])
/**
 * 各类别的条数（按关键字过滤后，不含类别条件）。
 *
 * 单独取一次而不是从 `rows` 数：`rows` 已经被类别筛过了，拿它数别的类别永远是 0。
 * 0 也要显示（`盲堵 0` 是「这库里没有」这个答案），所以后端给的是固定全集。
 */
const kindCounts = ref<Record<string, number>>({})
const groupOptions = ref<string[]>([])
const seriesOptions = ref<string[]>([])
const active = ref('')
/** 正在编辑的那份。新增时 `isNew` 为真，件号可改。 */
const draft = ref<PartRow>(emptyPart())
const isNew = ref(false)
/** 已有条目默认只读，只有点「编辑」才进入编辑模式；新增条目天然处于编辑模式。 */
const editing = ref(false)
const editable = computed(() => isNew.value || editing.value)
const busy = ref(false)
/** 适配件号的输入框文本（提交时才拆成数组）。 */
const fitsText = ref('')
/** 适配关系：护套看候选件，非护套看能装进哪些护套。 */
const mates = ref<Record<string, PartRow[]>>({})
const hosts = ref<PartRow[]>([])
const usage = ref<PartUsageDoc | null>(null)
const usageLoading = ref(false)
const usageError = ref('')
let usageSeq = 0

/** 基线：进入这一条时的样子，用来判断有没有改动。 */
const baseline = ref<PartRow>(emptyPart())

/**
 * 件号解析的提示（只有新增时才会有）。
 *
 * `ok = false` 表示这条件号不归 DJ 规则管 —— 界面**一个字都没改**，只是告诉人
 * 为什么没填，免得他对着一堆空字段以为功能坏了。
 */
const guessInfo = ref<{ ok: boolean; title: string; detail: string } | null>(null)

/** 批量导入弹窗（组件自己调接口，写完发 `imported` 让这里刷新列表）。 */
const showImport = ref(false)

const app = useAppStore()

const dirty = computed(() => {
  // 适应配覆盖是独立文本输入（提交前才拆成数组），必须一起参与脏检查，
  // 否则只改这一栏时「保存」按钮不会亮，改动会静默丢掉。
  const current = {
    ...draft.value,
    fits: hasFits(draft.value.kind) ? parseFits(fitsText.value) : []
  }
  return JSON.stringify(current) !== JSON.stringify(baseline.value)
})

const canSave = computed(() => !busy.value && dirty.value)

/** 关键字命中的总条数（各档之和）。后端保证各档加起来等于 `list` 的条数。 */
const totalCount = computed(() =>
  Object.values(kindCounts.value).reduce((sum, count) => sum + count, 0)
)

/**
 * 分组 / 系列筛选都是前端二次筛：`list_connector_library` 只有关键字 + 类别两个参数，
 * 分组和系列本来就已经在取回来的行里，再为它们多开后端路径不值当。
 * 两个条件同时生效（先分组后系列），并在标题里写明当前筛的是什么。
 */
const visibleRows = computed(() => {
  let list = rows.value
  if (groupFilter.value) list = list.filter((row) => row.group === groupFilter.value)
  if (seriesFilter.value) list = list.filter((row) => row.series === seriesFilter.value)
  return list
})

const boardTitle = computed(() => {
  const pieces: string[] = []
  pieces.push(kindFilter.value || '全部接插件物料')
  if (groupFilter.value) pieces.push(`分组 ${groupFilter.value}`)
  if (seriesFilter.value) pieces.push(`系列 ${seriesFilter.value}`)
  return pieces.join(' · ')
})

const boardSubtitle = computed(() => {
  const searched = keyword.value.trim()
  const head = searched ? `搜索「${searched}」 · ` : ''
  const count =
    seriesFilter.value || searched
      ? `${visibleRows.value.length} / ${rows.value.length} 条`
      : `${rows.value.length} 条`
  return `${head}${count}`
})

/**
 * 空列表那一句话要分三种情况。
 *
 * 「库里还没有接插件物料」在筛了「防水栓」而这一档是 0 的时候是错的 —— 库里有 9 条，
 * 只是没有防水栓。照着那句话去点「新增」，人会以为库是空的。
 */
const emptyText = computed(() =>
  keyword.value.trim() || kindFilter.value || groupFilter.value || seriesFilter.value
    ? '这一档没有件：换个分组、类别或系列，或清掉搜索词'
    : '库里还没有接插件物料：点「新增」录一条，或直接把件号填进 carre/data/connector_library.json'
)

async function load(): Promise<void> {
  const text = keyword.value.trim() || undefined
  try {
    // 列表与计数一起取：分开取会让两边的关键字差一拍，徽标和列表对不上
    const [list, counts, groups, series] = await Promise.all([
      listConnectorParts(text, kindFilter.value || undefined),
      connectorLibraryCounts(text),
      connectorLibraryGroups(),
      connectorLibrarySeries()
    ])
    rows.value = list
    kindCounts.value = Object.fromEntries(counts.map((item) => [item.kind, item.count]))
    groupOptions.value = groups
    seriesOptions.value = series
    // 首次进来 / 删完当前这条后，把第一条顶上来，右侧检查器不至于空着
    if (!active.value && !isNew.value && list.length) apply(list[0])
  } catch (err) {
    toastError(err, '读接插件库')
  }
}

/**
 * MCP 写入（含独立进程）后刷新列表。
 *
 * 有未保存草稿时只更新左侧列表 / 计数，不覆盖右侧正在编辑的内容；无草稿时把当前选中
 * 条目的最新内容顶上来，适配关系一并重读。
 */
async function refreshAfterMcp(): Promise<void> {
  if (busy.value) return
  await load()
  if (isNew.value || !active.value) return
  const code = active.value
  let row = rows.value.find((item) => item.code === code)
  if (!row) {
    try {
      const hits = await listConnectorParts(code)
      row = hits.find((item) => item.code === code)
    } catch {
      row = undefined
    }
  }
  if (!row) {
    if (!dirty.value) {
      const fallback = rows.value[0]
      if (fallback) {
        apply(fallback)
      } else {
        active.value = ''
        isNew.value = false
        editing.value = false
        draft.value = emptyPart()
        baseline.value = emptyPart()
        fitsText.value = ''
        mates.value = {}
        hosts.value = []
      }
    }
    return
  }
  if (dirty.value) {
    toastOk('MCP 已修改接插件库；当前有未保存改动，草稿已保留')
    return
  }
  // 只是停在编辑模式但尚未改动时，刷新数据后保持在编辑模式，不把人踢回只读
  const wasEditing = editing.value
  apply(row)
  if (wasEditing) editing.value = true
  toastOk('MCP 已修改接插件库，已刷新')
}

useMcpRefresh((event) => {
  if (event.scope === 'connector_library') void refreshAfterMcp()
})

/** 点一条：有未保存的改动就先问。 */
async function select(code: string): Promise<void> {
  if (code === active.value && !isNew.value) return
  if (dirty.value) {
    if (!(await confirmAction('当前这条有未保存的改动，换一条就丢了。继续吗？', { danger: true }))) {
      return
    }
  }
  let found = rows.value.find((row) => row.code === code)
  // 从适配关系点过来的候选可能被当前类别/系列筛掉了，按件号补取一次
  if (!found) {
    try {
      const hits = await listConnectorParts(code)
      found = hits.find((row) => row.code === code)
    } catch (err) {
      toastError(err, '读接插件物料')
      return
    }
  }
  if (!found) return
  apply(found)
}

function apply(part: PartRow): void {
  active.value = part.code
  isNew.value = false
  editing.value = false
  draft.value = { ...part, fits: [...part.fits] }
  baseline.value = JSON.parse(JSON.stringify(draft.value)) as PartRow
  fitsText.value = hasFits(part.kind) ? part.fits.join('、') : ''

  guessInfo.value = null
  void loadRelations()
  void loadUsage(part)
}

/** 读这条物料在当前项目的使用关系（护套直接引用 + 配件 BOM 推导）。 */
async function loadUsage(part: PartRow): Promise<void> {
  const seq = ++usageSeq
  const code = part.code.trim()
  if (!code) {
    usage.value = null
    usageError.value = ''
    usageLoading.value = false
    return
  }
  usageLoading.value = true
  usageError.value = ''
  try {
    const doc = await connectorLibraryUsage(code)
    if (seq !== usageSeq) return
    usage.value = doc
  } catch (err) {
    if (seq !== usageSeq) return
    usage.value = null
    usageError.value = String(err)
  } finally {
    if (seq === usageSeq) usageLoading.value = false
  }
}

function clearUsage(): void {
  usageSeq += 1
  usage.value = null
  usageError.value = ''
  usageLoading.value = false
}

async function startNew(): Promise<void> {
  if (dirty.value) {
    if (
      !(await confirmAction('当前这条有未保存的改动，新增一条就丢了。继续吗？', { danger: true }))
    ) {
      return
    }
  }
  active.value = ''
  isNew.value = true
  editing.value = true
  // 正在筛某个分组就按那个分组新建（少点一下）；否则默认 DG（当前唯一的体系）
  const group = groupFilter.value || groupOptions.value[0] || DEFAULT_GROUP
  draft.value = emptyPart(pickKind(), group)
  // 基线就是「空件」：填了任何字段就算 dirty，保存按钮才会亮
  baseline.value = emptyPart(pickKind(), group)
  fitsText.value = ''
  guessInfo.value = null
  mates.value = {}
  hosts.value = []
  clearUsage()
}

/** 进入编辑模式：只有点侧边栏的「编辑」才允许改已有条目。 */
function enterEdit(): void {
  if (isNew.value || !active.value) return
  editing.value = true
}

/** 放弃当前编辑；已有条目恢复到进入编辑前的快照，新增条目则退出新增。 */
async function cancelEdit(): Promise<void> {
  if (busy.value) return
  if (isNew.value) {
    if (dirty.value) {
      const ok = await confirmAction('放弃这条新增内容？', { danger: true })
      if (!ok) return
    }
    isNew.value = false
    editing.value = false
    draft.value = emptyPart()
    baseline.value = emptyPart()
    fitsText.value = ''
    guessInfo.value = null
    mates.value = {}
    hosts.value = []
    clearUsage()
    if (rows.value.length) apply(rows.value[0])
    return
  }
  if (!active.value) {
    editing.value = false
    return
  }
  if (dirty.value) {
    const ok = await confirmAction('放弃当前未保存的改动？', { danger: true })
    if (!ok) return
  }
  editing.value = false
  draft.value = JSON.parse(JSON.stringify(baseline.value)) as PartRow
  fitsText.value = hasFits(draft.value.kind) ? draft.value.fits.join('、') : ''
  guessInfo.value = null
  void loadRelations()
  void loadUsage(draft.value)
}

/**
 * 按件号填字段（DJ 接插件规则）。
 *
 * 只在新增加时可用：已经在库里的条目，字段是人核过的，重解析会把手改的值冲掉 ——
 * 那是最不该发生的一类「自动」。
 *
 * 认不出就只留一句提示，**不填任何字段**：DJ 以外的件（扎带 / 熔断器盒）本来就
 * 没有统一的编号语义，猜出来的系列会把整套适配带错。
 */
async function parseCode(): Promise<void> {
  const code = draft.value.code.trim()
  if (!code) {
    guessInfo.value = null
    return
  }
  try {
    // 合并规则在后端（`apply_guess`）：批量导入走的是同一个函数，
    // 否则「界面上填的」和「批量灌进去的」迟早算出不同结果
    const result = await connectorLibraryGuessFill(draft.value, code)
    if (!result.guess.kind) {
      guessInfo.value = {
        ok: false,
        title: '这条件号不解析',
        detail: result.guess.notes.join('；') || 'DJ 规则里没有它，字段请手填'
      }
      return
    }
    draft.value = normalizePartForKind(result.part)
    fitsText.value = hasFits(draft.value.kind) ? draft.value.fits.join('、') : ''
    guessInfo.value = {
      ok: true,
      title: result.guess.title || result.part.name,
      detail: result.filled.length ? `已填 ${result.filled.join('、')}` : '字段已经和件号对上了，不用改'
    }
  } catch (err) {
    toastError(err, '解析件号')
  }
}

/**
 * 批量补齐：库里每一条都按件号重算那几项（覆盖已有值）。
 *
 * 先问一句：这是**覆盖**，库里那些手核过的系列 / 孔数会被件号盖掉。
 * 防护等级、适配覆盖、备注不在此列 —— 件号里没写的东西不该被批量改。
 */
async function fillAll(): Promise<void> {
  const ok = await confirmAction(
    '全库按件号重算：类别、名称、系列、孔数、公母、线径会被件号覆盖（防护、适配覆盖、备注不动）。认不出的条目原样保留，缺当前类别必填项的条目不写入。继续吗？',
    { confirmText: '补齐' }
  )
  if (!ok) return
  try {
    const result = await connectorLibraryFillAll()
    await load()
    const missed = result.rows.filter((row) => row.status === '未识别').map((row) => row.code)
    const invalid = result.rows
      .filter((row) => row.status === '无效')
      .map((row) => `${row.code}（${row.note}）`)
    toastOk(`已补齐 ${result.updated} 条，跳过 ${result.skipped} 条`)
    const lines: string[] = []
    if (missed.length) lines.push(`这些条目认不出件号，没有动：${missed.join('、')}`)
    if (invalid.length) lines.push(`这些条目缺当前类别必填项，没有写入：\n${invalid.join('\n')}`)
    if (lines.length) await alertText(lines.join('\n\n'), '批量补齐')
  } catch (err) {
    toastError(err, '批量补齐')
  }
}

/** 批量导入写完之后：列表要重新读（新条目可能正在被筛掉 / 选中）。 */
async function afterImport(): Promise<void> {
  await load()
}

/** 新建时的默认类别：正在筛某一类就按那一类建，少点一下。 */
function pickKind(): PartKind {
  return PART_KINDS.find((kind) => kind === kindFilter.value) ?? '护套'
}

async function save(): Promise<void> {
  if (busy.value || !editable.value) return
  const part: PartRow = normalizePartForKind({
    ...draft.value,
    code: draft.value.code.trim(),
    group: draft.value.group.trim(),
    fits: hasFits(draft.value.kind) ? parseFits(fitsText.value) : []
  })
  const problem = validatePart(part)
  if (problem) {
    toastError(problem, '保存接插件物料')
    return
  }
  busy.value = true
  try {
    // 已存在的物料：保存前把草稿套进库算一遍各线束 BOM，有变化让用户确认。
    if (!isNew.value && dirty.value) {
      let preview = null
      try {
        preview = await connectorLibraryChangePreview(part)
      } catch (err) {
        const ok = await confirmAction(
          `读取保存前的影响预览失败：${String(err)}\n仍要保存吗？`,
          { confirmText: '仍然保存' }
        )
        if (!ok) return
      }
      if (preview && preview.changeCount > 0) {
        const ok = await confirmAction(changePreviewMessage(preview, part.code), {
          confirmText: '确认保存',
          preformatted: true
        })
        if (!ok) return
      }
    }
    const saved = await saveConnectorPart(part)
    await load()
    apply(saved)
    toastOk(`已保存 ${saved.code}`)
  } catch (err) {
    toastError(err, '保存接插件物料')
  } finally {
    busy.value = false
  }
}

/**
 * 删一条接插件物料。
 *
 * 先查型号被哪些接插件引用了：物料清单按型号反查护套，件删了那边就少算一组，
 * 而且报的是一句「接插件库里没有 X」—— 只有在这一个地方才说得清是谁在用。
 */
async function remove(): Promise<void> {
  if (!active.value) return
  const code = active.value
  const impact = await harnessImpact('part', code).catch(() => null)
  const warned = needsImpactConfirm(impact)
  const message = warned
    ? `${impactMessage(impact!, '删除接插件物料')}\n\n已经引用它的孔位不会跟着改。\n删掉的物料会进回收站「资料库」（可还原）。`
    : `删除接插件物料「${code}」？已经引用它的孔位不会跟着改。\n删掉的物料会进回收站「资料库」（可还原）。`
  if (
    !(await confirmAction(message, {
      danger: true,
      confirmText: '删除',
      preformatted: warned
    }))
  ) {
    return
  }
  try {
    await removeConnectorPart(code)
    active.value = ''
    isNew.value = false
    editing.value = false
    draft.value = emptyPart()
    baseline.value = emptyPart()
    fitsText.value = ''
    guessInfo.value = null
    mates.value = {}
    hosts.value = []
    clearUsage()
    await load()
    toastOk('已删除，可在回收站「资料库」还原')
  } catch (err) {
    toastError(err, '删除接插件物料')
  }
}

/**
 * 读适配关系。
 *
 * 护套 → 三类候选（端子 / 防水栓 / 盲堵）；其它件 → 反向「能装进哪些护套」。
 * 依赖「已经在库里的件号」：新建还没保存时没有件号，候选就是空的。
 */
async function loadRelations(): Promise<void> {
  mates.value = {}
  hosts.value = []
  const code = draft.value.code.trim()
  if (!code || isNew.value) return
  try {
    if (draft.value.kind === '护套') {
      const want: PartRow['kind'][] = ['端子', '防水栓', '盲堵']
      const entries = await Promise.all(want.map((kind) => connectorLibraryMates(code, kind)))
      mates.value = Object.fromEntries(want.map((kind, at) => [kind, entries[at]]))
    } else if (draft.value.kind === '端子' || draft.value.kind === '防水栓' || draft.value.kind === '盲堵') {
      hosts.value = await connectorLibraryHosts(code)
    }
  } catch (err) {
    toastError(err, '读适配关系')
  }
}

/** 件号改完（失焦 / 回车）：新增时顺手解析一次，已有条目只刷新适配关系。 */
function onCodeChange(): void {
  if (isNew.value) {
    clearUsage()
    void parseCode()
  } else {
    void loadRelations()
    void loadUsage(draft.value)
  }
}

/** 改类别时清掉不适用字段（规则集中在 connectorLibraryForm 的 normalizePartForKind）。 */
function onKindChange(): void {
  draft.value = normalizePartForKind(draft.value)
  if (!hasFits(draft.value.kind)) fitsText.value = ''
  void loadRelations()
}

/** 检查器里点「复制件号」。 */
async function copyCode(): Promise<void> {
  const text = draft.value.code.trim()
  if (!text) return
  try {
    await navigator.clipboard.writeText(text)
    toastOk(`已复制 ${text}`)
  } catch (err) {
    toastError(err, '复制件号')
  }
}

function onFilter(): void {
  void load()
}

/**
 * 导览里切类别。
 *
 * 与工具栏的搜索框是同一套筛子，只是从工具栏搬进了目录里 —— 判断「这个库里有没有
 * 防水栓」本来就要看目录，不该跑到页头最右边去点。
 */
function pickKindFilter(kind: string): void {
  if (kindFilter.value === kind) return
  kindFilter.value = kind
  onFilter()
}

function pickGroupFilter(group: string): void {
  groupFilter.value = group
}

function pickSeriesFilter(series: string): void {
  seriesFilter.value = series
}

/**
 * 跨库搜索跳过来：「选中这个件号」。
 *
 * 跳过来没选中等于没跳 —— 人点的是 `DJ7021`，落到列表第一条会以为搜错了。
 */
async function applyNav(): Promise<void> {
  const intent = app.consumeNav('connector_library')
  if (intent?.code) await select(intent.code)
}

onMounted(async () => {
  await load()
  await applyNav()
})

// 已经在本页时再跳一次也要动（onMounted 不会再跑）
watch(
  () => app.pendingNav,
  (intent) => {
    if (intent?.tool === 'connector_library') void applyNav()
  }
)
</script>

<template>
  <div class="view">
    <div class="toolbar">
      <el-input
        v-model="keyword"
        size="small"
        placeholder="搜索件号 / 名称 / 分组 / 系列"
        clearable
        class="search"
        :prefix-icon="Search"
        @keyup.enter="onFilter"
        @clear="onFilter"
      />
      <span class="fill" />
      <el-button size="small" :icon="Upload" @click="showImport = true">批量导入</el-button>
      <el-button size="small" title="全库按件号重算那几项（覆盖已有值）" @click="fillAll">批量补齐</el-button>
      <el-button size="small" :icon="Plus" @click="startNew">新增</el-button>
      <el-button size="small" type="primary" :disabled="!canSave" @click="save">保存</el-button>
      <el-button size="small" :icon="Delete" :disabled="!active" @click="remove">删除</el-button>
    </div>

    <div class="body">
      <ListPane tool-id="connector_library" title="接插件库" :count="visibleRows.length">
        <PartList
          :rows="rows"
          :kind-filter="kindFilter"
          :group-filter="groupFilter"
          :series-filter="seriesFilter"
          :counts="kindCounts"
          :total="totalCount"
          :visible-count="visibleRows.length"
          :group-options="groupOptions"
          :series-options="seriesOptions"
          @pick-kind="pickKindFilter"
          @pick-group="pickGroupFilter"
          @pick-series="pickSeriesFilter"
        />
      </ListPane>

      <PartBoard
        :rows="visibleRows"
        :active="active"
        :title="boardTitle"
        :subtitle="boardSubtitle"
        :empty-text="emptyText"
        @select="select"
      />

      <PartInspector
        :part="draft"
        :is-new="isNew"
        :dirty="dirty"
        :editable="editable"
        :guess-info="guessInfo"
        :mates="mates"
        :hosts="hosts"
        :group-options="groupOptions"
        :series-options="seriesOptions"
        :fits-text="fitsText"
        :usage="usage"
        :usage-loading="usageLoading"
        :usage-error="usageError"
        @update:part="draft = $event"
        @update:fits-text="fitsText = $event"
        @code-change="onCodeChange"
        @kind-change="onKindChange"
        @parse="parseCode"
        @copy="copyCode"
        @edit="enterEdit"
        @cancel-edit="cancelEdit"
        @select="select"
      />
    </div>

    <BatchImportDialog
      v-model="showImport"
      :group-options="groupOptions"
      :default-group="groupFilter"
      @imported="afterImport"
    />
  </div>
</template>

<style scoped>
.view {
  flex: 1;
  min-height: 0;
  display: flex;
  flex-direction: column;
}

.toolbar {
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 6px 8px;
  border-bottom: 1px solid var(--border);
  background: var(--toolbar-bg);
}

.search {
  width: 250px;
}

.fill {
  flex: 1;
}

.body {
  flex: 1;
  min-height: 0;
  display: flex;
  gap: 8px;
  padding: 8px;
  background: var(--bg);
}

.pane {
  display: flex;
  flex-direction: column;
  min-height: 0;
  background: var(--panel);
  border: 1px solid var(--border);
  border-radius: var(--radius-control);
}

.list-pane {
  width: 190px;
  flex: none;
}

/* Android 平板：工具栏按钮放大到触控尺寸。 */
html.is-android .toolbar :deep(.el-button) {
  height: 36px;
  font-size: var(--font-size-md);
}

/* 竖屏平板：搜索框独占一行，下面一排完整放下全部操作按钮。 */
@media (max-width: 900px) {
  html.is-android .toolbar {
    flex-wrap: wrap;
    gap: 6px 8px;
    padding: 8px;
  }

  html.is-android .toolbar .search {
    flex: 1 1 100%;
    width: auto;
    min-width: 0;
  }

  html.is-android .toolbar .fill {
    display: none;
  }
}

/* 竖屏平板：筛选栏 + 器件卡片并排在上半屏，右侧编辑检查器整行移到下半屏。 */
@media (max-width: 900px) {
  .body {
    display: grid;
    grid-template-columns: auto minmax(0, 1fr);
    grid-template-rows: minmax(0, 55%) minmax(0, 45%);
    gap: 8px;
  }

  .body > :nth-child(1) {
    grid-column: 1;
    grid-row: 1;
  }

  .body > .board {
    grid-column: 2;
    grid-row: 1;
    min-width: 0;
  }

  .body > .inspector {
    grid-column: 1 / -1;
    grid-row: 2;
    width: auto;
    min-height: 0;
    overflow: auto;
  }
}
</style>