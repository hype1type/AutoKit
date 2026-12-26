<script setup lang="ts">
/**
 * 标准件目录（旧版 tools/catalog）。
 *
 * 操作对齐旧版（迁移文档 §1.2）：
 *  - 无焦点 ↑↓ 挪选择、Ctrl+F 跳到搜索框；
 *  - 无焦点 Ctrl+V 把剪贴板图片贴到当前槽位、Ctrl+Z 撤销最近一次图片操作；
 *  - 双击图片 / 右键「看大图」→ 独立的大图窗口（Esc 关、←→ 换图）；
 *  - 列表右键：选型 / 并组 / 拆组 / 恢复自动分组 / 编辑条目 / 复制编号；
 *  - 体检面板、图片编辑历史面板。
 *
 * 布局对齐旧版：
 *  - **类别 chips 横跨一整行**在最上面（编号第 2 个字符：Q1xx…Q9xx）；
 *  - 选型夹里每个编号都能填 规格 / 机械性能 / 表面处理 三段代号，
 *    拼成完整型号（旧版 `Pick::model`），复制清单用的就是它；
 *  - PDF 取图是**独立窗口**（旧版也是单独一个 Wry 窗口），不占侧栏。
 *
 * 布局按方案 B「看图优先」：顶栏（标题+计数 · 搜索 · 体检 · 更多▾）→ 类别胶囊一行
 * → 左 272px 窄清单 / 中间一张大画布（槽位页签 + 三张缩略图卡）/ 右 268px 检查器
 * + 右下角选型夹摘要条（点开是完整选型夹）。外壳样式在 `components/catalog/catalogShell.css`。
 *
 * 这个视图只留「当前选中哪一条 + 各面板之间的接线」：
 *
 * - `components/catalog/CatalogList.vue`：左栏窄清单（两行式行、勾选=选型）
 * - `components/catalog/SlotPanel.vue`：中大画布（槽位页签、画布、缩略图卡、裁剪条）
 * - `components/catalog/CatalogDetail.vue`：右栏检查器（属性、同组、选型、操作）
 * - `components/catalog/PickTray.vue`：选型夹抽屉（三段代号、复制清单）
 * - `components/catalog/RowMenu.vue`：列表右键菜单
 * - `composables/useCatalogPick.ts` / `ui/catalogPick.ts`：选型夹状态与纯函数
 */
import { computed, nextTick, onBeforeUnmount, onMounted, ref, watch } from 'vue'
import { listen, type UnlistenFn } from '@tauri-apps/api/event'
import { CopyDocument, Search, View } from '@element-plus/icons-vue'

import {
  catalogCategories,
  catalogDetail,
  listCatalog,
  searchCatalog,
  type CatalogDetail,
  type CatalogRow,
  type CategoryRow,
  type GroupRow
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
import { open as openDialogFn } from '@tauri-apps/plugin-dialog'

import { checkImport, checkRead, type CheckDoc } from '../api/checks'
import { copyText } from '../api/clipboard'
import { openPdfWindow, syncPdfWindow } from '../api/pdf'
import { useAppStore } from '../stores/app'
import { useCatalogPick } from '../composables/useCatalogPick'
import { openImageWindow } from '../api/imageWindow'
import { confirmAction, toastError, toastOk } from '../ui/feedback'
import { isAndroidClient } from '../ui/platform'
import { useHotkeys } from '../ui/hotkeys'
import { filterRows, groupTargets, missingCountOf, neighborCode, type RowMenuKind } from '../ui/catalogPick'
import AuditDialog from '../components/catalog/AuditDialog.vue'
import CatalogDetailPane from '../components/catalog/CatalogDetail.vue'
import CatalogList from '../components/catalog/CatalogList.vue'
import DedupeDialog from '../components/catalog/DedupeDialog.vue'
import EditEntryDialog from '../components/catalog/EditEntryDialog.vue'
import EntryHistoryDialog from '../components/catalog/EntryHistoryDialog.vue'
import GroupShareDialog from '../components/catalog/GroupShareDialog.vue'
import ImageHistoryDialog from '../components/catalog/ImageHistoryDialog.vue'
import PickTray from '../components/catalog/PickTray.vue'
import CheckDocDialog from '../components/catalog/CheckDocDialog.vue'
import RowMenu from '../components/catalog/RowMenu.vue'
import SlotPanel from '../components/catalog/SlotPanel.vue'

const app = useAppStore()
/** 标准件图片框选裁剪是桌面能力；能力表回来前用 UA 兜底，Android 首帧也不闪按钮。 */
const canCrop = computed(() => app.capabilities.imageCrop && !isAndroidClient())
const androidLayout = isAndroidClient()
/** Android 平板：左右两栏可折叠，把宽度让给中间大图与缩略图；竖屏默认先收起成抽屉。 */
const narrowAndroid = androidLayout && window.innerWidth <= 900
const leftOpen = ref(!narrowAndroid)
const rightOpen = ref(!narrowAndroid)
const narrowMq = window.matchMedia('(max-width: 900px)')
function onNarrowMq(event: MediaQueryListEvent) {
  if (event.matches) {
    leftOpen.value = false
    rightOpen.value = false
  }
}
narrowMq.addEventListener('change', onNarrowMq)
onBeforeUnmount(() => narrowMq.removeEventListener('change', onNarrowMq))

/**
 * 校核文件：目录里直接看 / 导入。
 *
 * 有文件就弹「校核文件」表格（列 = 校核表里的参数名 + 单位，行 = 规格），
 * 没有就先选文件导入。以前只能去「资料进度」里导入，看完还得回来对参数。
 */
const showCheckDoc = ref(false)
const checkDoc = ref<CheckDoc | null>(null)

async function loadCheckDoc(code: string) {
  if (!code) {
    checkDoc.value = null
    return
  }
  try {
    checkDoc.value = await checkRead(code)
  } catch (err) {
    checkDoc.value = null
    toastError(err, '读校核文件失败')
  }
}

/** 工具栏「校核文件」：有就预览，没有就让选文件导入。 */
async function openCheckDoc() {
  const code = active.value
  if (!code) {
    app.setStatus('先在清单里选一个编号', 'error')
    return
  }
  await loadCheckDoc(code)
  if (!checkDoc.value) {
    await importCheckDoc()
    return
  }
  showCheckDoc.value = true
}

/** 选一份 JSON 当这个编号的校核文件（按它的组 / 品种存）。 */
async function importCheckDoc() {
  const code = active.value
  if (!code) return
  try {
    const picked = await openDialogFn({
      multiple: false,
      filters: [{ name: '校核文件 JSON', extensions: ['json'] }]
    })
    if (!picked || Array.isArray(picked)) return
    const row = await checkImport(code, picked)
    await loadCheckDoc(code)
    showCheckDoc.value = true
    toastOk(`已导入校核文件：${row.group || row.variety} 组 · ${row.columns} 列 / ${row.rows} 行（同一页共用一份）`)
  } catch (err) {
    toastError(err, '导入校核文件失败')
  }
}

const rows = ref<CatalogRow[]>([])
const groups = ref<GroupRow[]>([])
const slotNames = ref<string[]>(['标准件', '技术条件', '规格'])
const keyword = ref('')
const active = ref('')
const detail = ref<CatalogDetail | null>(null)
const loadingDetail = ref(false)
/** 右下角的选型夹抽屉展开没有（方案 B 默认收起，只留一条摘要栏）。 */
const pickOpen = ref(false)
/** 顶栏「更多」下拉菜单。 */
const moreOpen = ref(false)
const filter = ref<'all' | 'missing' | 'picked'>('all')
/** 类别筛选（旧版：编号第 2 个字符，Q1xx…Q9xx）。 */
const categories = ref<CategoryRow[]>([])
const category = ref<string | null>(null)
const showDedupe = ref(false)
const editing = ref(false)
const editingRow = ref<CatalogRow | null>(null)

const pick = useCatalogPick({ rows: () => rows.value })
const picks = pick.picks
const pickSet = pick.set

const showAudit = ref(false)
const showHistory = ref(false)
const showGroupShare = ref(false)
const showEditHistory = ref(false)
/** 当前编号的同组上下文（成员跳转 / 「整组用本编号」）。 */
const groupCtx = ref<GroupContext | null>(null)
const slotPanel = ref<InstanceType<typeof SlotPanel> | null>(null)
let unlisten: UnlistenFn | null = null

const shown = computed(() =>
  filterRows(rows.value, {
    category: category.value,
    filter: filter.value,
    picked: pickSet.value
  })
)
const missingCount = computed(() => missingCountOf(rows.value))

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
  // Android 没有独立窗口，不向后面发桌面窗口同步命令。
  if (!app.capabilities.multiWindow) return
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
    pick.prune()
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
  const code = neighborCode(shown.value, active.value, delta)
  if (!code) return
  void selectCode(code)
  document.querySelector(`.row[data-code="${code}"]`)?.scrollIntoView({ block: 'nearest' })
}

function focusSearch() {
  void nextTick(() => {
    const el = document.querySelector<HTMLInputElement>('.catalog-search input')
    el?.focus()
    el?.select()
  })
}

async function pasteImage() {
  if (!app.capabilities.clipboardImage) return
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

/**
 * 看大图：开**独立窗口**（和 PDF 取图一个路数）。
 *
 * 以前是盖满主窗口的一层 —— 对位、量尺寸时想一边看主窗口的数据一边看图就没辙了。
 * 窗口只开一个：已经开着时后端换内容并叫到前面，不会越点越多。
 */
function openPreview(paths: string[], start: number) {
  if (!app.capabilities.multiWindow) return
  if (paths.length === 0) {
    app.setStatus(`${active.value} 三栏都还没挂图`, 'error')
    return
  }
  void openImageWindow(paths, start, active.value)
}

/** 工具栏那个「看大图」：拿三栏里挂着的图，从第一张开。 */
function previewActive() {
  openPreview(slotPanel.value?.paths() ?? [], 0)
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
  if (!app.capabilities.multiWindow) return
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

async function menuAct(kind: RowMenuKind) {
  const target = menu.value
  menu.value = null
  if (!target) return
  const row = target.row
  if (kind === 'preview' && !app.capabilities.multiWindow) return
  switch (kind) {
    case 'pick':
      await pick.toggle(row.code)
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
      const codes = groupTargets(row, pick.codes.value)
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
      const codes = groupTargets(row, pick.codes.value)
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

// ---- 检查器里的动作（大多转给单画布面板） ----
/** 检查器的「加入 / 移出选型夹」就是当前编号那个勾。 */
function toggleActivePick() {
  if (!active.value) return
  void pick.toggle(active.value)
}

/** 检查器「刷新」：列表与当前编号的详情 / 图片一起重读。 */
async function refreshAll() {
  await loadListing()
  await refreshDetail()
}

/** 「更多 ▾ → 去重检查」：去重要在当前编号上看，没选中就先拦一下。 */
function openDedupeMenu() {
  moreOpen.value = false
  if (!active.value) {
    app.setStatus('先在清单里选一个编号，再做去重检查', 'error')
    return
  }
  showDedupe.value = true
}

useHotkeys(() => [
  { key: 'arrowdown', handler: () => moveSelection(1) },
  { key: 'arrowup', handler: () => moveSelection(-1) },
  { key: 'f', ctrl: true, inEditable: true, handler: focusSearch },
  { key: 'v', ctrl: true, handler: () => void pasteImage() },
  { key: 'z', ctrl: true, handler: () => void undoImage() }
])

onMounted(async () => {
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
    <!-- 顶栏 48px：标题 + 计数 · 搜索 · 体检 · 更多▾（方案 B 演示稿的 .topbar） -->
    <div class="topbar">
      <div class="page-title">
        <h1>标准件目录</h1>
        <span>
          共 <b>{{ rows.length }}</b> 个编号 · 缺图 <b>{{ missingCount }}</b> · 选型
          <b>{{ picks.length }}</b>
        </span>
      </div>
      <span class="fill" />
      <el-input
        v-model="keyword"
        class="catalog-search"
        :prefix-icon="Search"
        placeholder="搜索编号 / 品名（空格=且）"
        clearable
      />
      <template v-if="androidLayout">
        <button
          type="button"
          class="pane-toggle"
          :class="{ on: leftOpen }"
          :aria-pressed="leftOpen"
          @click="leftOpen = !leftOpen"
        >
          目录
        </button>
        <button
          type="button"
          class="pane-toggle"
          :class="{ on: rightOpen }"
          :aria-pressed="rightOpen"
          @click="rightOpen = !rightOpen"
        >
          详情
        </button>
      </template>
      <el-button :icon="View" @click="showAudit = true">体检</el-button>
      <el-button @click="moreOpen = !moreOpen">更多 ▾</el-button>
      <div v-if="moreOpen" class="menu-mask" @click="moreOpen = false" />
      <div v-if="moreOpen" class="more-menu">
        <button v-if="app.capabilities.multiWindow" type="button" @click="moreOpen = false; previewActive()">看大图</button>
        <button type="button" @click="moreOpen = false; openCheckDoc()">校核文件</button>
        <button type="button" @click="moreOpen = false; showHistory = true">图片历史</button>
        <button type="button" @click="moreOpen = false; showEditHistory = true">条目历史</button>
        <button type="button" @click="openDedupeMenu">去重检查</button>
      </div>
    </div>

    <!-- 类别：一整行横跨工具页宽度，放不下就横向滚动（方案 B 的 .catbar 胶囊） -->
    <div v-if="categories.length > 0" class="catbar">
      <button type="button" class="cat" :class="{ on: category === null }" @click="category = null">
        全部<b>{{ rows.length }}</b>
      </button>
      <button
        v-for="cat in categories"
        :key="cat.key"
        type="button"
        class="cat"
        :class="{ on: category === cat.key }"
        :title="cat.name ? `${cat.name} · ${cat.count} 条` : `${cat.count} 条`"
        @click="category = cat.key"
      >
        {{ cat.label }} {{ cat.name }}<b>{{ cat.count }}</b>
      </button>
    </div>

    <div class="b-body">
      <!-- 左：272px 窄清单（两行式：编号+挂图点 / 品名；行首勾选 = 选型） -->
      <div v-show="!androidLayout || leftOpen" class="b-left">
        <CatalogList
          :rows="shown"
          :total="rows.length"
          :missing="missingCount"
          :picked-count="picks.length"
          :filter="filter"
          :slot-names="slotNames"
          :active="active"
          :picked-codes="pickSet"
          :allow-preview="app.capabilities.multiWindow"
          @update:filter="(value) => (filter = value)"
          @select="selectCode"
          @toggle-pick="(code: string) => pick.toggle(code)"
          @preview="previewActive"
          @menu="onRowContext"
          @blank="closeMenu"
        />
      </div>

      <!-- 中：一张大画布（槽位页签 + 底部三张缩略图卡） -->
      <div class="pane-center">
        <SlotPanel
          v-if="active"
          ref="slotPanel"
          :code="active"
          :can-crop="canCrop"
          @changed="refreshDetail"
          @preview="openPreview"
          @pdf="openPdf"
        />
        <div v-else class="center-empty hint">从左边目录里挑一个编号查看图片</div>
      </div>

      <!-- 右：268px 检查器 + 右下角选型夹摘要条 -->
      <div v-show="!androidLayout || rightOpen" class="b-right">
        <CatalogDetailPane
          :detail="detail"
          :group="groupCtx"
          :active="active"
          :slot-names="slotNames"
          :loading="loadingDetail"
          :picked="pickSet.has(active)"
          :can-pdf="app.capabilities.multiWindow"
          :can-crop="canCrop"
          :can-reveal-folder="app.capabilities.folderReveal"
          @edit="openEdit"
          @share="shareGroupWithActive"
          @jump="jumpMember"
          @toggle-pick="toggleActivePick"
          @crop="slotPanel?.toggleCrop()"
          @pdf="openPdf"
          @swap="slotPanel?.swap()"
          @folder="slotPanel?.openFolder()"
          @refresh="refreshAll"
        />

        <!-- 选型夹抽屉：展开时在原位置往上长出完整选型夹（三段代号 / 复制清单 / 清空） -->
        <div v-if="picks.length > 0 && pickOpen" class="pick-drawer">
          <PickTray
            :picks="picks"
            :ratio="1"
            :options-of="pick.optionsOf"
            @select="selectCode"
            @remove="(code: string) => pick.toggle(code)"
            @clear="pick.clear"
            @copy="pick.copy"
            @close="pickOpen = false"
            @update:ratio="() => {}"
            @commit="() => {}"
          />
        </div>

        <div class="b-tray">
          <button
            type="button"
            class="pick-open"
            :disabled="picks.length === 0"
            :title="picks.length === 0 ? '在清单里勾选编号加入选型夹' : '展开 / 收起选型夹'"
            @click="pickOpen = !pickOpen"
          >
            <el-icon class="tray-ico"><CopyDocument /></el-icon>
            <span>选型夹 <b>{{ picks.length }}</b> 项</span>
            <span v-if="picks.length > 0" class="tray-arrow">{{ pickOpen ? '▾' : '▴' }}</span>
          </button>
          <span class="fill" />
          <el-button size="small" :disabled="picks.length === 0" @click="pick.copy">复制清单</el-button>
        </div>
      </div>
    </div>

    <CheckDocDialog
      v-model="showCheckDoc"
      :doc="checkDoc"
      :code="active"
      @replace="importCheckDoc"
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
    <GroupShareDialog v-model="showGroupShare" :code="active" @changed="refreshDetail" />

    <RowMenu
      :menu="menu"
      :picked="menu ? pickSet.has(menu.row.code) : false"
      :picked-count="picks.length"
      :show-preview="app.capabilities.multiWindow"
      @act="menuAct"
      @close="closeMenu"
    />
  </div>
</template>

<style scoped>
@import '../components/catalog/catalogShell.css';

.pane-toggle {
  flex: none;
  height: 30px;
  padding: 0 10px;
  border: 1px solid var(--color-border);
  border-radius: var(--radius-control);
  background: var(--color-surface);
  color: var(--color-text-muted);
  font: inherit;
  font-size: var(--font-size-sm);
  cursor: pointer;
  transition:
    border-color var(--transition-fast),
    background var(--transition-fast),
    color var(--transition-fast);
}
.pane-toggle.on {
  border-color: var(--color-accent);
  background: var(--color-accent-soft);
  color: var(--color-accent-deep);
  font-weight: var(--font-weight-semibold);
}
</style>
