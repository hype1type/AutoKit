<script setup lang="ts">
/**
 * 标准件目录（旧版 tools/catalog）。
 *
 * 操作对齐旧版（迁移文档 §1.2）：
 *  - 无焦点 ↑↓ 挪选择、Ctrl+F 跳到搜索框；
 *  - 无焦点 Ctrl+V 把剪贴板图片贴到当前槽位、Ctrl+Z 撤销最近一次图片操作；
 *  - 双击图片 / 右键「看大图」→ 大图预览（Esc 关、←→ 换图）；
 *  - 列表右键：选型 / 并组 / 拆组 / 恢复自动分组 / 编辑条目 / 复制编号；
 *  - 体检面板、图片编辑历史面板。
 *
 * 布局对齐旧版：
 *  - **类别 chips 横跨一整行**在最上面（编号第 2 个字符：Q1xx…Q9xx）；
 *  - 选型夹里每个编号都能填 规格 / 机械性能 / 表面处理 三段代号，
 *    拼成完整型号（旧版 `Pick::model`），复制清单用的就是它；
 *  - PDF 取图是**独立窗口**（旧版也是单独一个 Wry 窗口），不占侧栏。
 */
import { computed, nextTick, onBeforeUnmount, onMounted, ref, watch } from 'vue'
import { listen, type UnlistenFn } from '@tauri-apps/api/event'
import { Edit, Picture, Refresh, Search, View } from '@element-plus/icons-vue'

import {
  catalogCategories,
  catalogDetail,
  listCatalog,
  pickOptions,
  searchCatalog,
  type CatalogDetail,
  type CatalogRow,
  type CategoryRow,
  type GroupRow,
  type PickOption,
  type PickOptions
} from '../api/catalog'
import {
  clearGroup,
  groupContext,
  mergeGroup,
  setGroupShare,
  splitGroup,
  type GroupContext
} from '../api/catalogGroup'
import { undoLastImageEdit } from '../api/imageHistory'
import { copyText } from '../api/clipboard'
import { openPdfWindow, syncPdfWindow } from '../api/pdf'
import { useAppStore } from '../stores/app'
import { confirmAction, toastError, toastOk } from '../ui/feedback'
import { useHotkeys } from '../ui/hotkeys'
import AuditDialog from '../components/catalog/AuditDialog.vue'
import DedupeDialog from '../components/catalog/DedupeDialog.vue'
import EditEntryDialog from '../components/catalog/EditEntryDialog.vue'
import EntryHistoryDialog from '../components/catalog/EntryHistoryDialog.vue'
import GroupShareDialog from '../components/catalog/GroupShareDialog.vue'
import ImageHistoryDialog from '../components/catalog/ImageHistoryDialog.vue'
import PreviewDialog from '../components/catalog/PreviewDialog.vue'
import SlotPanel from '../components/catalog/SlotPanel.vue'

const app = useAppStore()

/** 选型夹里的一条：编号 + 三段代号（旧版 `Pick`）。 */
interface PickItem {
  code: string
  name: string
  size: string
  material: string
  surface: string
}

const rows = ref<CatalogRow[]>([])
const groups = ref<GroupRow[]>([])
const slotNames = ref<string[]>(['标准件', '技术条件', '规格'])
const keyword = ref('')
const active = ref('')
const detail = ref<CatalogDetail | null>(null)
const loadingDetail = ref(false)
const split = ref(app.catalogSplit || 0.34)
/** 选型夹占左栏的高度比例（旧版 UiState.pick_ratio，拖下边界调整）。 */
const pickRatio = ref(0.42)
const pickOpen = ref(true)
const picks = ref<PickItem[]>([])
const filter = ref<'all' | 'missing' | 'picked'>('all')
/** 类别筛选（旧版：编号第 2 个字符，Q1xx…Q9xx）。 */
const categories = ref<CategoryRow[]>([])
const category = ref<string | null>(null)
/** 编号 → 三段候选（规格表 + 材料/表面处理常量表），按需取一次。 */
const pickCache = ref<Record<string, PickOptions>>({})
const showDedupe = ref(false)
const editing = ref(false)
const editingRow = ref<CatalogRow | null>(null)

const showAudit = ref(false)
const showHistory = ref(false)
const showGroupShare = ref(false)
const showEditHistory = ref(false)
/** 当前编号的同组上下文（成员跳转 / 「整组用本编号」）。 */
const groupCtx = ref<GroupContext | null>(null)
const preview = ref<{ open: boolean; paths: string[]; start: number }>({
  open: false,
  paths: [],
  start: 0
})
const slotPanel = ref<InstanceType<typeof SlotPanel> | null>(null)
let unlisten: UnlistenFn | null = null

const shown = computed(() => {
  let list = rows.value
  if (category.value) list = list.filter((row) => row.category === category.value)
  if (filter.value === 'missing') return list.filter((row) => row.slots.some((on) => !on))
  if (filter.value === 'picked') return list.filter((row) => pickSet.value.has(row.code))
  return list
})

const pickCodes = computed(() => picks.value.map((item) => item.code))
const pickSet = computed(() => new Set(pickCodes.value))
const missingCount = computed(() => rows.value.filter((row) => row.slots.some((on) => !on)).length)

/** 完整型号：编号 + 规格 + 机械性能 + 表面处理（旧版 `Pick::model`）。 */
function modelOf(item: PickItem): string {
  return `${item.code}${item.size.trim()}${item.material.trim()}${item.surface.trim()}`
}

const pickModels = computed(() =>
  picks.value.map((item) => ({ ...item, model: modelOf(item) }))
)

/**
 * 同组成员里「提供了数据」的那些编号（图 / 表是借的，标一下免得找错人）。
 *
 * 口径跟旧版 `catalog_group_bar` 一致：**三个槽位 + 表**各自的来源编号（含自己，
 * 因为自己也可能就是全组的数据来源），再加上组共用里显式指到的编号。
 */
const groupDataSources = computed(() => {
  const codes = new Set<string>()
  for (const value of Object.values(detail.value?.sources ?? {})) {
    if (value) codes.add(value)
  }
  if (detail.value?.tableSource) codes.add(detail.value.tableSource)
  for (const value of detail.value?.borrowed ?? []) codes.add(value)
  for (const value of Object.values(groupCtx.value?.shares ?? {})) {
    if (value) codes.add(value)
  }
  return codes
})

/** 选型夹一格的候选：按打了的字过滤（旧版「记得开头一个 T」也能缩下去）。 */
function suggest(
  code: string,
  field: 'sizes' | 'materials' | 'surfaces',
  query: string,
  done: (items: PickOption[]) => void
) {
  const typed = query.trim().toUpperCase()
  const list = optionsOf(code)[field].filter((option) => {
    if (!typed) return true
    return (
      option.value.toUpperCase().includes(typed) ||
      option.note.toUpperCase().includes(typed)
    )
  })
  done(list.slice(0, 60))
}

let searchTimer = 0
/** PDF 取图窗口同步的防抖句柄：按住 ↓ 连续翻编号时不要每一条都发事件。 */
let pdfSyncTimer = 0

/**
 * 换了编号就通知**已经开着**的 PDF 取图窗口（窗口没开时后端直接返回，不会开窗）。
 *
 * 防抖 160ms：↑↓ 连按时只有最后停下来的那一条会同步过去。
 */
function syncPdfWindowWith(code: string) {
  window.clearTimeout(pdfSyncTimer)
  pdfSyncTimer = window.setTimeout(() => {
    void syncPdfWindow(code).catch(() => {
      /* 窗口没开或事件不可用都不影响目录本身 */
    })
  }, 160)
}

async function loadListing() {
  try {
    const listing = await listCatalog()
    rows.value = listing.rows
    categories.value = await catalogCategories().catch(() => [])
    groups.value = listing.groups
    slotNames.value = listing.slotNames
    app.setStatus(`目录已载入：${listing.total} 条（缺图 ${missingCount.value} 条）`, 'ok')
    // 选型夹里指向已不存在的编号（换过数据目录）就丢掉
    picks.value = picks.value.filter((item) => rows.value.some((row) => row.code === item.code))
    // 从全库搜索跳过来时，直接定位到那一条
    const intent = app.consumeNav('catalog')
    if (intent?.code) {
      await jumpToCode(intent.code)
    } else if (!active.value && listing.rows[0]) {
      await selectCode(listing.rows[0].code)
    }
  } catch (err) {
    toastError(err, '读取目录失败')
  }
}

async function selectCode(code: string) {
  active.value = code
  loadingDetail.value = true
  try {
    detail.value = await catalogDetail(code)
    groupCtx.value = await groupContext(code).catch(() => null)
    // 右边开着的 PDF 取图窗口跟着换（换完自己跳到这一条的手册页）
    syncPdfWindowWith(code)
  } catch (err) {
    detail.value = null
    groupCtx.value = null
    toastError(err, `打开 ${code}`)
  } finally {
    loadingDetail.value = false
  }
}

/**
 * 详情 + 图片一起刷新。
 *
 * 撤销 / 历史回滚 / 回收站还原之后，**图片路径没变**（同一个 `-裁剪.png` 被原地覆盖），
 * 只重新 `selectCode` 的话 canvas 还是老图；所以要连 SlotPanel 的读盘一起催一次。
 */
async function refreshDetail() {
  if (!active.value) return
  await selectCode(active.value)
  await slotPanel.value?.refresh()
}


/** 点同组的另一个编号：直接跳过去（旧版点 chip 就是切到那一条）。 */
async function jumpMember(code: string) {
  if (code === active.value) return
  await selectCode(code)
  document.querySelector(`.row[data-code="${code}"]`)?.scrollIntoView({ block: 'nearest' })
}

/** 「整组用本编号」：把三个用途的组共用都指到当前编号。 */
async function shareGroupWithActive() {
  if (!active.value) return
  try {
    for (const slot of slotNames.value) {
      await setGroupShare(active.value, slot)
    }
    toastOk(`整组改用「${active.value}」这一套图`)
    await selectCode(active.value)
    await loadListing()
  } catch (err) {
    toastError(err, '设置组共用失败')
  }
}

function togglePick(code: string) {
  const index = picks.value.findIndex((item) => item.code === code)
  if (index >= 0) {
    picks.value.splice(index, 1)
  } else {
    const name = rows.value.find((row) => row.code === code)?.name ?? ''
    picks.value.push({ code, name, size: '', material: '', surface: '' })
    void loadPickOptions(code)
  }
  app.setStatus(`选型夹：${picks.value.length} 条`)
}

/** 三段候选：规格来自规格表 key 列，材料 / 表面处理来自 core 的常量表。 */
async function loadPickOptions(code: string) {
  if (pickCache.value[code]) return
  try {
    const options = await pickOptions(code)
    pickCache.value = { ...pickCache.value, [code]: options }
  } catch {
    // 取不到候选也还能手打（下面 allow-create），所以静默降级
    pickCache.value = {
      ...pickCache.value,
      [code]: { sizes: [], materials: [], surfaces: [] }
    }
  }
}

function optionsOf(code: string): PickOptions {
  return pickCache.value[code] ?? { sizes: [], materials: [], surfaces: [] }
}

async function copyPicks() {
  if (picks.value.length === 0) return
  // 旧版格式：一行一个「完整型号<Tab>产品名称」，粘进 Excel 正好两列
  const text = pickModels.value.map((item) => `${item.model}\t${item.name}`).join('\r\n')
  try {
    await copyText(text)
    toastOk(`已复制 ${picks.value.length} 条选型清单`)
  } catch (err) {
    toastError(err, '复制失败')
  }
}

async function runSearch(value: string) {
  const term = value.trim()
  if (!term) {
    await loadListing()
    return
  }
  try {
    rows.value = await searchCatalog(term)
    app.setStatus(`搜索「${term}」：命中 ${rows.value.length} 条`)
  } catch (err) {
    toastError(err, '搜索失败')
  }
}

watch(keyword, (value) => {
  window.clearTimeout(searchTimer)
  searchTimer = window.setTimeout(() => void runSearch(value), 140)
})

// ---- 键盘：↑↓ 挪选择 ----
function moveSelection(delta: number) {
  const list = shown.value
  if (list.length === 0) return
  const current = list.findIndex((row) => row.code === active.value)
  const next = Math.min(Math.max(0, (current < 0 ? -1 : current) + delta), list.length - 1)
  void selectCode(list[next].code)
  document
    .querySelector(`.row[data-code="${list[next].code}"]`)
    ?.scrollIntoView({ block: 'nearest' })
}

function focusSearch() {
  void nextTick(() => {
    const el = document.querySelector<HTMLInputElement>('.catalog-search input')
    el?.focus()
    el?.select()
  })
}

async function pasteImage() {
  await slotPanel.value?.pasteToActive()
}

async function undoImage() {
  try {
    const summary = await undoLastImageEdit()
    if (!summary) {
      app.setStatus('没有可撤销的图片操作', 'error')
      return
    }
    toastOk(`已撤销：${summary}`)
    // 撤销是**覆盖回旧文件**：路径没变，必须让图片区重新读盘
    await refreshDetail()
    await loadListing()
  } catch (err) {
    toastError(err, '撤销失败')
  }
}

// ---- 右键菜单 ----
const menu = ref<{ row: CatalogRow; x: number; y: number } | null>(null)

function onRowContext(row: CatalogRow, event: MouseEvent) {
  menu.value = { row, x: event.clientX, y: event.clientY }
}

function closeMenu() {
  menu.value = null
}

/** 并组/拆组的目标：当前行 + 选型夹里勾上的（旧版是把勾选的并成一组）。 */
function groupTargets(row: CatalogRow): string[] {
  const picked = pickCodes.value.filter((code) => code !== row.code)
  return picked.length > 0 ? [row.code, ...picked] : [row.code]
}

function openPreview(paths: string[], start: number) {
  preview.value = { open: true, paths, start }
}

function previewActive() {
  const paths = slotPanel.value?.paths() ?? []
  if (paths.length === 0) {
    app.setStatus(`${active.value} 三栏都还没挂图`, 'error')
    return
  }
  openPreview(paths, 0)
}

function openEdit(row: CatalogRow) {
  editingRow.value = row
  editing.value = true
}

async function onEdited(code: string) {
  await loadListing()
  await selectCode(code)
}

/** PDF 取图走独立窗口（旧版就是单独一个窗口，尺寸按屏幕 74%×88%）。 */
async function openPdf() {
  if (!active.value) {
    app.setStatus('先在左边挑一个编号，再从 PDF 取图', 'error')
    return
  }
  try {
    await openPdfWindow(active.value)
    app.setStatus(`PDF 取图窗口已打开：${active.value}`, 'ok')
  } catch (err) {
    toastError(err, '打开 PDF 取图窗口失败')
  }
}

async function menuAct(
  kind: 'pick' | 'merge' | 'split' | 'auto' | 'edit' | 'copy' | 'preview' | 'share' | 'dedupe'
) {
  const target = menu.value
  menu.value = null
  if (!target) return
  const row = target.row
  switch (kind) {
    case 'pick':
      togglePick(row.code)
      return
    case 'copy':
      await copyText(row.code)
      toastOk(`已复制编号 ${row.code}`)
      return
    case 'preview':
      await selectCode(row.code)
      void nextTick(previewActive)
      return
    case 'edit':
      openEdit(row)
      return
    case 'merge': {
      const codes = groupTargets(row)
      if (codes.length < 2) {
        app.setStatus('并组至少要两个编号：先在列表里勾上其它编号（勾选 = 选型夹）', 'error')
        return
      }
      try {
        const key = await mergeGroup(codes)
        toastOk(`已并成新组 ${key}：${codes.join('、')}`)
        await loadListing()
        await selectCode(row.code)
      } catch (err) {
        toastError(err, '并组失败')
      }
      return
    }
    case 'split': {
      const codes = groupTargets(row)
      const ok = await confirmAction(`把 ${codes.length} 个编号各自拆成单条？`, {
        title: '拆组',
        confirmText: '拆开'
      })
      if (!ok) return
      try {
        await splitGroup(codes)
        toastOk(`已拆开：${codes.join('、')}`)
        await loadListing()
        await selectCode(row.code)
      } catch (err) {
        toastError(err, '拆组失败')
      }
      return
    }
    case 'share': {
      await selectCode(row.code)
      showGroupShare.value = true
      return
    }
    case 'dedupe': {
      await selectCode(row.code)
      showDedupe.value = true
      return
    }
    case 'auto': {
      try {
        await clearGroup([row.code])
        toastOk(`已恢复「${row.code}」的按页次自动分组`)
        await loadListing()
        await selectCode(row.code)
      } catch (err) {
        toastError(err, '恢复分组失败')
      }
      return
    }
  }
}

// ---- 分隔条 ----
function startDrag(event: MouseEvent) {
  const startX = event.clientX
  const startSplit = split.value
  const width = (event.currentTarget as HTMLElement).parentElement?.getBoundingClientRect().width ?? 1
  const move = (e: MouseEvent) => {
    split.value = Math.min(0.7, Math.max(0.16, startSplit + (e.clientX - startX) / width))
  }
  const up = () => {
    void app.persistSplit(split.value)
    window.removeEventListener('mousemove', move)
    window.removeEventListener('mouseup', up)
  }
  window.addEventListener('mousemove', move)
  window.addEventListener('mouseup', up)
}

/** 拖选型夹的下边界（比例存 core 的 ui.pick_ratio）。 */
function startPickDrag(event: MouseEvent) {
  const startY = event.clientY
  const startRatio = pickRatio.value
  const pane = (event.currentTarget as HTMLElement).parentElement?.parentElement
  const height = pane?.getBoundingClientRect().height ?? 1
  const move = (e: MouseEvent) => {
    pickRatio.value = Math.min(0.75, Math.max(0.12, startRatio + (e.clientY - startY) / height))
  }
  const up = () => {
    void app.persistPickRatio(pickRatio.value)
    window.removeEventListener('mousemove', move)
    window.removeEventListener('mouseup', up)
  }
  window.addEventListener('mousemove', move)
  window.addEventListener('mouseup', up)
}

useHotkeys(() => [
  { key: 'arrowdown', handler: () => moveSelection(1) },
  { key: 'arrowup', handler: () => moveSelection(-1) },
  { key: 'f', ctrl: true, inEditable: true, handler: focusSearch },
  { key: 'v', ctrl: true, handler: () => void pasteImage() },
  { key: 'z', ctrl: true, handler: () => void undoImage() }
])

onMounted(async () => {
  try {
    const { uiState } = await import('../api/settings')
    const ui = await uiState()
    if (ui.pickRatio > 0) pickRatio.value = ui.pickRatio
  } catch {
    /* 读不到就用默认比例 */
  }
  void loadListing()
  // PDF 取图窗口挂完图会广播一声，这里刷新挂图状态（旧版也是挂完自动刷新）。
  // 必须走 refreshDetail：挂图是**原地覆盖**同名文件（`{编号}-{槽位}-裁剪.png`），
  // 只重新 selectCode 的话 SlotPanel 里那几张 canvas 还是老图 —— 路径没变，
  // 页面就看不出刚挂上去的图（用户反馈的「取完图不留刷」就是这个）。
  try {
    unlisten = await listen<{ code: string }>('carre:image-attached', (event) => {
      const code = event.payload?.code ?? ''
      // 别人的编号挂了图也要重拉列表（缺图标记会变），详情只刷当前这一条
      void loadListing().then(() => {
        if (code && code !== active.value) return
        if (active.value) void refreshDetail()
      })
    })
  } catch {
    /* 事件插件不可用也不影响其它功能 */
  }
})

onBeforeUnmount(() => {
  unlisten?.()
  unlisten = null
})

/**
 * 跳到某个编号：详情 + 左边列表都对齐。
 *
 * 只 `selectCode` 的话，左边的搜索框还是上一次的关键词 —— 列表里看不到这一条，
 * 用户会以为「跳过来了但没选中」。所以顺手把搜索框写成这个编号并滚到它。
 */
async function jumpToCode(code: string) {
  keyword.value = code
  await selectCode(code)
  await nextTick()
  document.querySelector(`.row[data-code="${code}"]`)?.scrollIntoView({ block: 'nearest' })
}

// 已经在本页时，全库搜索再跳一次也要动（工具页没换，onMounted 不会再跑）
watch(
  () => app.pendingNav,
  (intent) => {
    if (intent?.tool === 'catalog' && intent.code) {
      app.consumeNav('catalog')
      void jumpToCode(intent.code)
    }
  }
)
</script>

<template>
  <div class="view">
    <div class="toolbar">
      <el-input
        v-model="keyword"
        class="catalog-search"
        :prefix-icon="Search"
        placeholder="（空格=且，中文逗号=或）"
        clearable
      />
      <span class="sep" />
      <el-button :icon="Refresh" @click="loadListing()">刷新</el-button>
      <el-button :icon="View" @click="showAudit = true">体检</el-button>
      <el-button :icon="Picture" @click="previewActive">看大图</el-button>
      <el-button @click="showHistory = true">图片历史</el-button>
      <el-button @click="showEditHistory = true">条目历史</el-button>
    </div>

    <!-- 类别：紧跟在搜索框下面一行（旧版 catalog_filters 就在搜索行下面） -->
    <div v-if="categories.length > 0" class="cats">
      <span class="hint cat-label">类别</span>
      <el-button
        size="small"
        :type="category === null ? 'primary' : 'default'"
        @click="category = null"
      >
        全部<span class="count">{{ rows.length }}</span>
      </el-button>
      <el-button
        v-for="cat in categories"
        :key="cat.key"
        size="small"
        :type="category === cat.key ? 'primary' : 'default'"
        :title="cat.name ? `${cat.name} · ${cat.count} 条` : `${cat.count} 条`"
        @click="category = cat.key"
      >
        {{ cat.label }}<span v-if="cat.name" class="cat-name">{{ cat.name }}</span
        ><span class="count">{{ cat.count }}</span>
      </el-button>
    </div>

    <div class="body">
      <div class="pane-left" :style="{ width: `${split * 100}%` }">
        <!-- 选型夹（旧版占左栏 pick_ratio 高度；拖下边界调比例） -->
        <div v-if="picks.length > 0 && pickOpen" class="pick" :style="{ height: `${pickRatio * 100}%` }">
          <div class="pick-head">
            <span class="pick-title">选型夹 {{ picks.length }} 条</span>
            <span class="fill" />
            <el-button size="small" text @click="copyPicks">复制清单</el-button>
            <el-button size="small" text type="danger" @click="picks = []">清空</el-button>
            <el-button size="small" text @click="pickOpen = false">收起</el-button>
          </div>
          <div class="pick-list scroll">
            <div v-for="item in picks" :key="item.code" class="pick-row">
              <div class="pick-line1">
                <span class="mono model" title="点编号回到目录" @click="selectCode(item.code)">
                  {{ modelOf(item) }}
                </span>
                <span class="name" :title="item.name">{{ item.name }}</span>
                <span class="fill" />
                <el-button size="small" text @click="togglePick(item.code)">×</el-button>
              </div>
              <div class="pick-line2">
                <span class="pick-label">规格</span>
                <el-autocomplete
                  v-model="item.size"
                  size="small"
                  class="pick-size"
                  placeholder="1016"
                  value-key="value"
                  :trigger-on-focus="true"
                  :fetch-suggestions="
                    (query: string, done: (items: PickOption[]) => void) =>
                      suggest(item.code, 'sizes', query, done)
                  "
                >
                  <template #default="{ item: option }">
                    <span class="mono">{{ option.value }}</span>
                  </template>
                </el-autocomplete>
                <span class="pick-label">T</span>
                <el-autocomplete
                  v-model="item.material"
                  size="small"
                  class="pick-code"
                  placeholder="T13"
                  value-key="value"
                  :trigger-on-focus="true"
                  :fetch-suggestions="
                    (query: string, done: (items: PickOption[]) => void) =>
                      suggest(item.code, 'materials', query, done)
                  "
                >
                  <template #default="{ item: option }">
                    <span class="mono">{{ option.value }}</span>
                    <span class="pick-note">{{ option.note }}</span>
                  </template>
                </el-autocomplete>
                <span class="pick-label">F</span>
                <el-autocomplete
                  v-model="item.surface"
                  size="small"
                  class="pick-code"
                  placeholder="F61"
                  value-key="value"
                  :trigger-on-focus="true"
                  :fetch-suggestions="
                    (query: string, done: (items: PickOption[]) => void) =>
                      suggest(item.code, 'surfaces', query, done)
                  "
                >
                  <template #default="{ item: option }">
                    <span class="mono">{{ option.value }}</span>
                    <span class="pick-note">{{ option.note }}</span>
                  </template>
                </el-autocomplete>
              </div>
            </div>
          </div>
          <div class="pick-drag" @mousedown.prevent="startPickDrag" title="拖动调整选型夹高度" />
        </div>
        <div v-else-if="picks.length > 0" class="pick-collapsed" @click="pickOpen = true">
          选型夹 {{ picks.length }} 条（点开）
        </div>

        <div class="chips">
          <el-radio-group v-model="filter" size="small">
            <el-radio-button value="all">全部 {{ rows.length }}</el-radio-button>
            <el-radio-button value="missing">缺图 {{ missingCount }}</el-radio-button>
            <el-radio-button value="picked">选型 {{ picks.length }}</el-radio-button>
          </el-radio-group>
          <span class="fill" />
        </div>

        <div class="head">
          <span class="c-check" />
          <span class="c-code">编号</span>
          <span class="c-name">产品名称</span>
          <span class="c-dots">挂图</span>
        </div>

        <div class="list scroll" @click="closeMenu">
          <div
            v-for="row in shown"
            :key="row.code"
            class="row"
            :class="{ active: row.code === active, picked: pickSet.has(row.code) }"
            :data-code="row.code"
            @click="selectCode(row.code)"
            @dblclick="previewActive"
            @contextmenu.prevent="onRowContext(row, $event)"
          >
            <span class="c-check" @click.stop="togglePick(row.code)">
              <input type="checkbox" :checked="pickSet.has(row.code)" />
            </span>
            <span class="c-code mono">{{ row.code }}</span>
            <span class="c-name">{{ row.name }}</span>
            <span class="c-dots">
              <i
                v-for="(slot, i) in slotNames"
                :key="slot"
                class="dot"
                :class="{ on: row.slots[i] }"
                :title="`${slot}：${row.slots[i] ? '已挂图' : '缺图'}`"
              />
            </span>
          </div>
          <el-empty v-if="shown.length === 0" description="没有符合筛选的编号" :image-size="60" />
        </div>
      </div>

      <div class="splitter" @mousedown.prevent="startDrag" />

      <div class="pane-right">
        <div class="detail-wrap scroll">
          <div v-if="loadingDetail" class="hint pad">读取中…</div>
          <el-empty v-else-if="!detail" description="从左边的目录里挑一个编号" :image-size="70" />
          <div v-else class="detail">
            <div class="title-row">
              <h2 class="code mono">{{ detail.row.code }}</h2>
              <span class="name">{{ detail.row.name }}</span>
              <el-tag v-if="detail.row.page > 0" size="small" effect="plain">
                页次 {{ detail.row.page }}
              </el-tag>
              <!-- 分组就是「同一页」：显示页次，手动并组再单独标一个「手动分组」 -->
              <el-tag size="small" effect="plain" type="info">
                分组 {{ detail.row.page > 0 ? `P${detail.row.page}` : '无页次' }}
              </el-tag>
              <el-tag v-if="groupCtx?.manual" size="small" effect="plain" type="warning">
                手动分组
              </el-tag>
              <span class="fill" />
              <el-button
                v-if="(groupCtx?.members.length ?? 0) > 1"
                size="small"
                text
                title="这一组三个槽位都改用本编号的图（真借用）"
                @click="shareGroupWithActive"
              >
                整组用本编号
              </el-button>
              <el-button size="small" :icon="Edit" @click="openEdit(detail.row)">编辑条目</el-button>
            </div>

            <!--
              固定 4 列的 2×2 表：两列宽度各占一半（label 固定 72px），
              以前用 el-descriptions 时列宽跟着内容走，换一条编号就「跳」一下。
            -->
            <div class="kv">
              <div class="kv-label">采用标准</div>
              <div class="kv-value selectable">{{ detail.row.standard || '—' }}</div>
              <div class="kv-label">备注</div>
              <div class="kv-value selectable">{{ detail.row.remark || '—' }}</div>

              <div class="kv-label">挂图状态</div>
              <div class="kv-value">
                <el-tag
                  v-for="(slot, i) in slotNames"
                  :key="slot"
                  size="small"
                  :type="detail.hasFile[i] ? 'success' : 'info'"
                  effect="plain"
                  class="slot-tag"
                >
                  {{ slot }}{{ detail.hasFile[i] ? ' 已挂' : ' 缺图' }}
                </el-tag>
              </div>

              <div class="kv-label">规格核对</div>
              <div class="kv-value">
                <span
                  v-if="detail.spec"
                  :class="detail.spec.checkStatus === '符合' ? 'ok' : 'warn'"
                  :title="detail.spec.summary || detail.spec.partKey"
                >
                  {{ detail.spec.checkStatus || '—' }}
                </span>
                <span v-else class="hint">—</span>
                <!-- 同组零件：只显示代号，点了跳过去（旧版 catalog_group_bar 的等价物） -->
                <template v-if="(groupCtx?.members.length ?? 0) > 1">
                  <span class="group-label">同组 {{ groupCtx?.members.length }} 个</span>
                  <button
                    v-for="member in groupCtx?.members ?? []"
                    :key="member"
                    type="button"
                    class="member-btn mono"
                    :class="{ current: member === active, data: groupDataSources.has(member) }"
                    :title="
                      member === active
                        ? '当前编号'
                        : `跳到 ${member}${groupDataSources.has(member) ? '（这一组的数据来自它）' : ''}`
                    "
                    @click="jumpMember(member)"
                  >
                    {{ member }}
                  </button>
                </template>
              </div>
            </div>
            <div v-if="detail.spec?.checkText" class="check-text hint">
              规格核对说明：{{ detail.spec.checkText }}
            </div>
            <!-- 旧版信息区那行「借用来源：表/图借自 X、Y」 -->
            <div v-if="detail.borrowed.length" class="check-text hint">
              借用来源：表/图借自 {{ detail.borrowed.join('、') }}
            </div>
          </div>
        </div>

        <SlotPanel
          v-if="active"
          ref="slotPanel"
          :code="active"
          @changed="refreshDetail"
          @preview="openPreview"
          @pdf="openPdf"
        />
      </div>
    </div>

    <PreviewDialog
      v-model="preview.open"
      :paths="preview.paths"
      :start="preview.start"
      :title="`看大图 · ${active}`"
    />
    <EditEntryDialog v-model="editing" :row="editingRow" @saved="onEdited" />
    <EntryHistoryDialog
      v-model="showEditHistory"
      :code="active"
      @changed="(code: string) => onEdited(code)"
    />
    <AuditDialog v-model="showAudit" @changed="loadListing()" @locate="selectCode" />
    <ImageHistoryDialog v-model="showHistory" :code="active" @changed="refreshDetail" />
    <DedupeDialog v-model="showDedupe" :code="active" @changed="refreshDetail" />
    <GroupShareDialog
      v-model="showGroupShare"
      :code="active"
      @changed="refreshDetail"
    />

    <teleport to="body">
      <div v-if="menu" class="ctx-mask" @click="closeMenu" @contextmenu.prevent="closeMenu" />
      <ul v-if="menu" class="ctx" :style="{ left: `${menu.x}px`, top: `${menu.y}px` }">
        <li @click="menuAct('pick')">
          {{ pickSet.has(menu.row.code) ? '移出选型夹' : '加入选型夹' }}
        </li>
        <li @click="menuAct('copy')">复制编号</li>
        <li class="sep" />
        <li @click="menuAct('preview')">看大图</li>
        <li @click="menuAct('edit')">编辑目录条目…</li>
        <li class="sep" />
        <li @click="menuAct('merge')">
          并成一组{{ picks.length > 1 ? `（含选型 ${picks.length} 条）` : '' }}
        </li>
        <li @click="menuAct('split')">各自拆成单条</li>
        <li @click="menuAct('auto')">恢复按页次自动分组</li>
        <li class="sep" />
        <li @click="menuAct('share')">组共用…</li>
        <li @click="menuAct('dedupe')">组内去重…</li>
      </ul>
    </teleport>
  </div>
</template>

<style scoped>
/* 类别：一整行横跨工具页宽度，放不下就横向滚动 */
.cats {
  flex: none;
  display: flex;
  align-items: center;
  gap: 4px;
  padding: 5px 10px;
  border-bottom: 1px solid var(--border);
  background: var(--toolbar-bg);
  overflow-x: auto;
  white-space: nowrap;
}

.cat-label {
  flex: none;
  margin-right: 4px;
}

.cats .count {
  margin-left: 4px;
  font-size: 10px;
  color: var(--hint-text);
}

.cats .cat-name {
  margin-left: 4px;
  font-size: 10px;
  color: var(--hint-text);
}

.catalog-search {
  max-width: 300px;
}

.body {
  flex: 1;
  display: flex;
  min-height: 0;
}

.pane-left {
  flex: none;
  min-width: 0;
  height: 100%;
  display: flex;
  flex-direction: column;
  background: var(--panel);
  border-right: 1px solid var(--border);
}

.pick {
  flex: none;
  display: flex;
  flex-direction: column;
  min-height: 0;
  border-bottom: 1px solid var(--border);
  background: var(--sheet-bg);
}

.pick-head {
  flex: none;
  display: flex;
  align-items: center;
  gap: 2px;
  padding: 2px 6px;
  border-bottom: 1px solid var(--border);
}

.pick-title {
  flex: none;
  font-size: 11px;
  color: var(--muted);
  font-weight: 600;
  white-space: nowrap;
}

.pick-list {
  flex: 1;
  min-height: 0;
  overflow: auto;
  padding: 2px 4px;
}

.pick-row {
  display: flex;
  flex-direction: column;
  gap: 3px;
  padding: 4px;
  border-bottom: 1px dashed var(--border);
}

.pick-row:last-child {
  border-bottom: none;
}

.pick-line1 {
  display: flex;
  align-items: center;
  gap: 6px;
  font-size: 12px;
  min-width: 0;
}

.pick-line1 .model {
  flex: none;
  color: var(--accent-deep);
  font-weight: 600;
  cursor: pointer;
}

.pick-line1 .model:hover {
  text-decoration: underline;
}

.pick-line1 .name {
  overflow: hidden;
  white-space: nowrap;
  text-overflow: ellipsis;
  color: var(--muted);
  font-size: 11px;
}

.pick-line2 {
  display: flex;
  align-items: center;
  gap: 4px;
}

.pick-label {
  flex: none;
  font-size: 10px;
  color: var(--hint-text);
}

.pick-note {
  margin-left: 6px;
  font-size: 11px;
  color: var(--muted);
  overflow: hidden;
  white-space: nowrap;
  text-overflow: ellipsis;
}


.pick-size {
  width: 96px;
}

.pick-code {
  width: 88px;
}

.pick-drag {
  flex: none;
  height: 5px;
  cursor: row-resize;
}

.pick-drag:hover {
  background: var(--accent-soft);
}

.pick-collapsed {
  flex: none;
  padding: 3px 8px;
  font-size: 11px;
  color: var(--accent-deep);
  background: var(--accent-soft);
  border-bottom: 1px solid var(--border);
  cursor: pointer;
}

.chips {
  flex: none;
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 5px 8px;
  border-bottom: 1px solid var(--border);
  background: var(--toolbar-bg);
}

.chips :deep(.el-radio-group) {
  flex-wrap: nowrap;
}

.chips :deep(.el-radio-button__inner) {
  padding: 4px 10px;
}

.head,
.row {
  display: flex;
  align-items: center;
  gap: 6px;
  padding: 0 8px;
  font-size: 12px;
}

.head {
  flex: none;
  height: 24px;
  color: var(--muted);
  font-size: 11px;
  border-bottom: 1px solid var(--border);
}

.list {
  flex: 1;
  min-height: 0;
  overflow: auto;
  padding-bottom: 8px;
}

.row {
  height: 25px;
  cursor: default;
}

.row:hover {
  background: var(--row-hover);
}

.row.active {
  background: var(--accent-soft);
}

.row.picked .c-code {
  color: var(--spec-ok);
}

.c-check {
  width: 16px;
  flex: none;
  display: flex;
  align-items: center;
}

.c-check input {
  width: 12px;
  height: 12px;
  margin: 0;
  padding: 0;
  cursor: pointer;
}

.c-code {
  width: 64px;
  flex: none;
  color: var(--accent-deep);
  font-weight: 600;
}

.c-name {
  flex: 1;
  overflow: hidden;
  white-space: nowrap;
  text-overflow: ellipsis;
}

.c-dots {
  width: 46px;
  flex: none;
  display: flex;
  gap: 4px;
  align-items: center;
  justify-content: flex-end;
}

.dot {
  width: 6px;
  height: 6px;
  border-radius: 50%;
  background: var(--border);
  display: inline-block;
}

.dot.on {
  background: var(--spec-ok);
}

.splitter {
  width: 5px;
  flex: none;
  cursor: col-resize;
}

.splitter:hover {
  background: var(--accent-soft);
}

.pane-right {
  flex: 1;
  min-width: 0;
  display: flex;
  flex-direction: column;
  background: var(--panel);
}

.detail-wrap {
  flex: none;
  max-height: 46%;
  min-height: 0;
  display: flex;
  overflow: auto;
}

.pad {
  padding: 16px;
}

.detail {
  flex: 1;
  padding: 10px 14px;
  display: flex;
  flex-direction: column;
  gap: 8px;
}

.title-row {
  display: flex;
  align-items: baseline;
  gap: 8px;
  flex-wrap: wrap;
}

.code {
  margin: 0;
  font-size: 19px;
  letter-spacing: 0.4px;
  color: var(--accent-deep);
}

.name {
  font-size: 14px;
  font-weight: 600;
}

.slot-tag {
  margin-right: 6px;
}

/* 2×2 表：两列等宽（label 固定 72px），换编号时列宽不会跳 */
.kv {
  display: grid;
  grid-template-columns: 72px minmax(0, 1fr) 72px minmax(0, 1fr);
  border: 1px solid var(--border);
  border-radius: var(--radius-sm);
  overflow: hidden;
  font-size: 12.5px;
}

.kv > div {
  display: flex;
  align-items: center;
  gap: 4px;
  flex-wrap: wrap;
  min-height: 27px;
  padding: 3px 8px;
  border-bottom: 1px solid var(--border);
  border-right: 1px solid var(--border);
  background: var(--panel);
}

/* 单数格是标签列：淡底 + 灰字 */
.kv > div:nth-child(odd) {
  background: var(--toolbar-bg);
  color: var(--muted);
  font-size: 12px;
}

/* 每行第 4 格是行尾，不需要右边框；最后一行不需要下边框 */
.kv > div:nth-child(4n) {
  border-right: none;
}

.kv > div:nth-last-child(-n + 4) {
  border-bottom: none;
}

/* 同组编号按钮：比原来那行 11px 的 chip 大一号，代号本身看得清 */
.member-btn {
  padding: 0 7px;
  border: 1px solid var(--border);
  border-radius: var(--radius-sm);
  background: var(--panel);
  color: var(--text);
  font-size: 12px;
  line-height: 19px;
  cursor: pointer;
}

.member-btn:hover {
  border-color: var(--accent);
  color: var(--accent-deep);
}

.member-btn.current {
  background: var(--accent-soft);
  border-color: var(--accent);
  color: var(--accent-deep);
  font-weight: 700;
  cursor: default;
}

/* 这一组的数据来自它：底边压一道强调色，不用再写「（数据）」那三个小字 */
.member-btn.data {
  box-shadow: inset 0 -2px 0 var(--spec-attention);
}

.group-label {
  margin-left: 6px;
  font-size: 11px;
  color: var(--hint-text);
  white-space: nowrap;
}

.check-text {
  padding: 0 2px;
  font-size: 11px;
}

.desc :deep(.el-descriptions__label) {
  width: 78px;
}

.ok {
  color: var(--spec-ok);
}

.warn {
  color: var(--spec-attention);
}

.ctx-mask {
  position: fixed;
  inset: 0;
  z-index: 4000;
}

.ctx {
  position: fixed;
  z-index: 4001;
  margin: 0;
  padding: 4px;
  min-width: 200px;
  list-style: none;
  background: var(--el-bg-color-overlay);
  border: 1px solid var(--border);
  border-radius: var(--radius-sm);
  box-shadow: var(--el-box-shadow);
  font-size: 12.5px;
}

.ctx li {
  padding: 6px 10px;
  border-radius: 3px;
  cursor: pointer;
  color: var(--text);
}

.ctx li:hover {
  background: var(--accent-soft);
  color: var(--accent-deep);
}

.ctx li.sep {
  height: 1px;
  padding: 0;
  margin: 3px 6px;
  background: var(--border);
  cursor: default;
}

.fill {
  flex: 1;
}
</style>
