<script setup lang="ts">
/**
 * 图纸 · PDF 读图工作台（只读）。
 *
 * 流程：导入矢量 PDF → 读 SHX 批注文字和位置（不改原 PDF）→ 自动裁掉空白 →
 * 左侧按「有序规则链」分类（先命中先归类、互斥排除）→ 右侧只读展示详情 →
 * 点击条目跳转并高亮，同名多处可自由切换。
 *
 * 这里只做编排；文档加载、左侧选择与右侧详情之外的状态分给子组件与 composable。
 */
import { computed, nextTick, onBeforeUnmount, onMounted, ref, watch } from 'vue'
import { open as openDialog } from '@tauri-apps/plugin-dialog'
import { ElMessage } from 'element-plus'

import { pdfReaderOpen, pdfReaderPage, type PdfReaderPage } from '../../api/pdf'
import { stageContentUri } from '../../api/system'
import { resolvePdfSource } from '../../ui/pdfSource'
import { useTerminalBooks } from '../../composables/useTerminalBooks'
import { usePdfReaderViewport } from '../../composables/usePdfReaderViewport'
import { usePdfReaderDetail } from '../../composables/usePdfReaderDetail'
import { usePdfReaderPageImage } from '../../composables/usePdfReaderPageImage'
import { usePdfReaderHistory } from '../../composables/usePdfReaderHistory'
import {
  classifyReaderTexts,
  defaultReaderConfig,
  normalizeReaderConfig,
  type ReaderCategoryBucket,
  type ReaderConfig,
  type ReaderGroup,
  type ReaderOccurrence
} from '../../ui/pdfReader'
import { minimapMarkersFor, readerNoTextNotice } from '../../ui/pdfReaderDisplay'
import { isAndroidClient } from '../../ui/platform'
import PdfReaderTopBar from './PdfReaderTopBar.vue'
import PdfReaderCategoryPanel from './PdfReaderCategoryPanel.vue'
import PdfReaderCanvasStage from './PdfReaderCanvasStage.vue'
import PdfReaderDetailPanel from './PdfReaderDetailPanel.vue'
import PdfReaderRulesDialog from './PdfReaderRulesDialog.vue'

const CONFIG_KEY = 'carre.pdfReader.config.v1'

const { rules: terminalRules, currentBook } = useTerminalBooks()
const { recentPdfs, rememberPdf, removePdf, clearPdfs } = usePdfReaderHistory()

function loadConfig(): ReaderConfig {
  try {
    const raw = localStorage.getItem(CONFIG_KEY)
    if (!raw) return defaultReaderConfig()
    return normalizeReaderConfig(JSON.parse(raw))
  } catch {
    return defaultReaderConfig()
  }
}

const config = ref<ReaderConfig>(loadConfig())
const rulesOpen = ref(false)
const bookLabel = computed(
  () => (currentBook.value?.name || currentBook.value?.id || '').trim() || '内置 DIN 72552'
)

const filePath = ref('')
const fileName = computed(() => {
  const path = filePath.value
  if (!path) return ''
  const parts = path.split(/[\\/]/)
  return parts[parts.length - 1] || path
})
const pageCount = ref(0)
const pageIndex = ref(0)
const page = ref<PdfReaderPage | null>(null)
const loading = ref(false)
const errorText = ref('')

const COMPACT_QUERY = '(max-width: 1080px)'
function matchesCompactQuery(): boolean {
  if (typeof window === 'undefined' || typeof window.matchMedia !== 'function') return false
  return window.matchMedia(COMPACT_QUERY).matches
}

// Android 平板与窄窗口都用抽屉：默认收起两侧栏，把画布让出来。
const compactLayout = ref(isAndroidClient() || matchesCompactQuery())
const leftOpen = ref(!compactLayout.value)
const rightOpen = ref(!compactLayout.value)
const selectedKey = ref('')
const occIndex = ref(0)
const categoryPanelRef = ref<InstanceType<typeof PdfReaderCategoryPanel> | null>(null)
let narrowQuery: MediaQueryList | null = null

function toggleLeft(): void {
  if (compactLayout.value) {
    const next = !leftOpen.value
    leftOpen.value = next
    if (next) rightOpen.value = false
  } else {
    leftOpen.value = !leftOpen.value
  }
}

function toggleRight(): void {
  if (compactLayout.value) {
    const next = !rightOpen.value
    rightOpen.value = next
    if (next) leftOpen.value = false
  } else {
    rightOpen.value = !rightOpen.value
  }
}

function closeCompactDrawers(): void {
  if (!compactLayout.value) return
  leftOpen.value = false
  rightOpen.value = false
}

function closeCompactDrawersOnNewPdf(): void {
  if (compactLayout.value) closeCompactDrawers()
}

function onNarrowQueryChange(event: MediaQueryListEvent): void {
  const next = isAndroidClient() || event.matches
  if (next === compactLayout.value) return
  compactLayout.value = next
  if (next) {
    leftOpen.value = false
    rightOpen.value = false
  } else {
    leftOpen.value = true
    rightOpen.value = true
  }
}

const buckets = computed<ReaderCategoryBucket[]>(() => {
  const meta = page.value
  if (!meta) return []
  return classifyReaderTexts(
    meta.texts,
    config.value.categories,
    terminalRules.value,
    config.value.matchMode
  )
})

const noTextNotice = computed(() => readerNoTextNotice(page.value))

const totalGroups = computed(() => buckets.value.reduce((n, b) => n + b.groups.length, 0))
const totalTexts = computed(() => buckets.value.reduce((n, b) => n + b.total, 0))

const allGroups = computed<ReaderGroup[]>(() => buckets.value.flatMap((b) => b.groups))
const selectedGroup = computed<ReaderGroup | null>(
  () => allGroups.value.find((g) => g.key === selectedKey.value) ?? null
)
const selectedCategoryName = computed(() => {
  const group = selectedGroup.value
  if (!group) return ''
  return buckets.value.find((b) => b.category.id === group.categoryId)?.category.name || '未分类'
})
const selectedOccurrences = computed<ReaderOccurrence[]>(
  () => selectedGroup.value?.occurrences ?? []
)
const activeOccurrence = computed<ReaderOccurrence | null>(() => {
  const list = selectedOccurrences.value
  if (!list.length) return null
  const idx = Math.min(Math.max(occIndex.value, 0), list.length - 1)
  return list[idx] ?? null
})

watch(selectedGroup, (group) => {
  if (!group) {
    occIndex.value = 0
    return
  }
  if (occIndex.value >= group.occurrences.length) occIndex.value = 0
})

// ----------------------------------------------------------------------
// 视口 / 底图 / 高清层（各自独立，通过回调串起来）
// ----------------------------------------------------------------------
let detailApi: ReturnType<typeof usePdfReaderDetail> | null = null
const scheduleDetailHook = (delay?: number) => detailApi?.scheduleDetailRender(delay)
const cancelFocusHook = () => detailApi?.cancelPendingFocus()

const viewportApi = usePdfReaderViewport(page, {
  cancelPendingFocus: cancelFocusHook,
  scheduleDetail: scheduleDetailHook
})
const {
  dragging,
  layerStyle,
  zoomLabel,
  minimapViewport,
  minimapDragging,
  setViewportEl,
  resetView,
  zoomBy,
  onWheel,
  onMinimapPointerDown,
  onViewportDblClick,
  onPointerDown,
  onPointerMove,
  onPointerUp,
  onContextMenu
} = viewportApi

const pageImageApi = usePdfReaderPageImage(
  page,
  filePath,
  viewportApi.viewportW,
  viewportApi.viewportH,
  (delay?: number) => detailApi?.scheduleDetailRender(delay)
)
const { imageUrl, imageBitmap, revokeImageUrl, renderPageImage, dispose: disposePageImage } = pageImageApi

const detailApiObj = usePdfReaderDetail(page, filePath, viewportApi, pageImageApi.basePixelWidth)
detailApi = detailApiObj
const {
  detailBitmap,
  detailStyle,
  cancelDetailWork,
  focusOccurrence,
  clearDetailCache,
  dispose: disposeDetail
} = detailApiObj

const minimapMarkers = computed(() =>
  minimapMarkersFor(page.value, selectedOccurrences.value, activeOccurrence.value?.item.id ?? null)
)

// ----------------------------------------------------------------------
// 文件 / 页加载
// ----------------------------------------------------------------------
let pageSeq = 0

function resetPageState(): void {
  selectedKey.value = ''
  occIndex.value = 0
  categoryPanelRef.value?.reset()
  resetView()
  cancelDetailWork()
}

async function loadPage(index: number): Promise<void> {
  if (!filePath.value) return
  const seq = ++pageSeq
  loading.value = true
  errorText.value = ''
  try {
    const meta = await pdfReaderPage(filePath.value, index, config.value.marginMm)
    if (seq !== pageSeq) return
    page.value = meta
    pageIndex.value = index
    revokeImageUrl()
    resetPageState()
    await nextTick()
    await renderPageImage()
  } catch (err) {
    if (seq === pageSeq) {
      errorText.value = String(err)
      page.value = null
      ElMessage.error(errorText.value)
    }
  } finally {
    if (seq === pageSeq) loading.value = false
  }
}

async function openPdf(path: string): Promise<void> {
  loading.value = true
  errorText.value = ''
  try {
    const resolved = await resolvePdfSource(path, stageContentUri)
    const info = await pdfReaderOpen(resolved)
    if (!info.pages) {
      throw new Error('这份 PDF 里没有页')
    }
    // 新文件确认能打开后再替换当前页面；同时让旧 PDF 的迟到渲染失效。
    pageSeq += 1
    filePath.value = resolved
    clearDetailCache()
    pageCount.value = info.pages
    pageIndex.value = 0
    page.value = null
    revokeImageUrl()
    resetPageState()
    closeCompactDrawersOnNewPdf()
    // 旧版本可能把 content:// 直接记进历史：升级成真实路径后删掉旧条目，避免出现两条。
    if (path !== resolved) removePdf(path)
    rememberPdf(resolved)
    await loadPage(0)
  } catch (err) {
    errorText.value = String(err)
    ElMessage.error(errorText.value)
  } finally {
    loading.value = false
  }
}

async function pickPdf(): Promise<void> {
  try {
    const picked = await openDialog({
      multiple: false,
      directory: false,
      filters: [{ name: 'PDF 图纸', extensions: ['pdf'] }]
    })
    const path = Array.isArray(picked) ? picked[0] : picked
    if (typeof path === 'string' && path) await openPdf(path)
  } catch (err) {
    ElMessage.error(String(err))
  }
}

async function changePage(delta: number): Promise<void> {
  if (!pageCount.value) return
  const next = (pageIndex.value + delta + pageCount.value) % pageCount.value
  if (next === pageIndex.value) return
  await loadPage(next)
}

// ----------------------------------------------------------------------
// 左侧选中 / 右侧跳转 / 快捷键
// ----------------------------------------------------------------------
async function selectGroup(group: ReaderGroup): Promise<void> {
  selectedKey.value = group.key
  occIndex.value = 0
  if (compactLayout.value) {
    // 触屏抽屉：选完先收起分类，不自动再弹右侧信息遮住图纸；需要详情点顶栏「信息」。
    leftOpen.value = false
  } else if (!rightOpen.value) {
    rightOpen.value = true
  }
  await nextTick()
  void focusOccurrence(group.occurrences[0])
}

async function stepOccurrence(delta: number): Promise<void> {
  const list = selectedOccurrences.value
  if (list.length <= 1) return
  const next = (occIndex.value + delta + list.length) % list.length
  occIndex.value = next
  await nextTick()
  void focusOccurrence(list[next])
}

async function jumpToOccurrence(index: number): Promise<void> {
  const list = selectedOccurrences.value
  if (!list[index]) return
  occIndex.value = index
  await nextTick()
  void focusOccurrence(list[index])
}

function isEditableTarget(target: EventTarget | null): boolean {
  if (!(target instanceof Element)) return false
  return !!target.closest('input, textarea, select, [contenteditable="true"]')
}

function onKeyDown(event: KeyboardEvent): void {
  if (rulesOpen.value || event.ctrlKey || event.metaKey || event.altKey) return
  if (isEditableTarget(event.target)) return
  if (event.key === 'Escape' && compactLayout.value && (leftOpen.value || rightOpen.value)) {
    event.preventDefault()
    closeCompactDrawers()
    return
  }
  if (!page.value) return
  if (event.key === '+' || event.key === '=') {
    event.preventDefault()
    zoomBy(1.25)
  } else if (event.key === '-' || event.key === '_') {
    event.preventDefault()
    zoomBy(1 / 1.25)
  } else if (event.key === '0') {
    event.preventDefault()
    resetView()
  } else if (event.key === 'ArrowLeft' && selectedOccurrences.value.length > 1) {
    event.preventDefault()
    void stepOccurrence(-1)
  } else if (event.key === 'ArrowRight' && selectedOccurrences.value.length > 1) {
    event.preventDefault()
    void stepOccurrence(1)
  }
}

async function openRecentPdf(path: string): Promise<void> {
  if (loading.value) return
  if (path === filePath.value && page.value) return
  await openPdf(path)
}

function saveRules(next: ReaderConfig): void {
  const prevMargin = config.value.marginMm
  config.value = next
  try {
    localStorage.setItem(CONFIG_KEY, JSON.stringify(next))
  } catch {
    /* 本地存储不可用就只在本次生效，不挡读图 */
  }
  if (page.value && Math.abs(prevMargin - next.marginMm) > 1e-6) {
    void loadPage(pageIndex.value)
  }
}

onMounted(() => {
  window.addEventListener('keydown', onKeyDown)
  if (typeof window.matchMedia === 'function') {
    narrowQuery = window.matchMedia(COMPACT_QUERY)
    narrowQuery.addEventListener('change', onNarrowQueryChange)
  }
})

onBeforeUnmount(() => {
  window.removeEventListener('keydown', onKeyDown)
  narrowQuery?.removeEventListener('change', onNarrowQueryChange)
  narrowQuery = null
  pageSeq += 1
  disposeDetail()
  disposePageImage()
})
</script>

<template>
  <div class="reader-workbench">
    <PdfReaderTopBar
      :file-name="fileName"
      :file-path="filePath"
      :page-count="pageCount"
      :page-index="pageIndex"
      :loading="loading"
      :has-page="!!page"
      :trimmed="!!page?.trimmed"
      :total-texts="totalTexts"
      :total-groups="totalGroups"
      :left-open="leftOpen"
      :right-open="rightOpen"
      :recent-files="recentPdfs"
      @pick="pickPdf"
      @open-recent="openRecentPdf"
      @remove-recent="removePdf"
      @clear-recent="clearPdfs"
      @change-page="changePage"
      @toggle-left="toggleLeft"
      @toggle-right="toggleRight"
      @open-rules="rulesOpen = true"
    />

    <div class="rd-main" :class="{ 'is-compact': compactLayout }">
      <div
        v-if="compactLayout && (leftOpen || rightOpen)"
        class="rd-mask"
        @click="closeCompactDrawers"
      ></div>
      <PdfReaderCategoryPanel
        v-show="leftOpen"
        ref="categoryPanelRef"
        :page="page"
        :buckets="buckets"
        :no-text-notice="noTextNotice"
        :selected-key="selectedKey"
        :compact="compactLayout"
        @select="selectGroup"
        @close="leftOpen = false"
      />

      <PdfReaderCanvasStage
        :page="page"
        :image-url="imageUrl"
        :image-bitmap="imageBitmap"
        :detail-bitmap="detailBitmap"
        :detail-style="detailStyle"
        :layer-style="layerStyle"
        :minimap-viewport="minimapViewport"
        :minimap-markers="minimapMarkers"
        :minimap-dragging="minimapDragging"
        :selected-occurrences="selectedOccurrences"
        :active-occurrence="activeOccurrence"
        :no-text-notice="noTextNotice"
        :loading="loading"
        :error-text="errorText"
        :dragging="dragging"
        :zoom-label="zoomLabel"
        :set-viewport-el="setViewportEl"
        @pick="pickPdf"
        @wheel="onWheel"
        @contextmenu="onContextMenu"
        @pointerdown="onPointerDown"
        @pointermove="onPointerMove"
        @pointerup="onPointerUp"
        @viewport-dblclick="onViewportDblClick"
        @minimap-pointerdown="onMinimapPointerDown"
        @zoom-by="zoomBy"
        @reset-view="resetView"
      />

      <PdfReaderDetailPanel
        v-if="rightOpen"
        :page="page"
        :selected-group="selectedGroup"
        :category-name="selectedCategoryName"
        :selected-occurrences="selectedOccurrences"
        :occ-index="occIndex"
        :active-occurrence="activeOccurrence"
        :compact="compactLayout"
        @step-occurrence="stepOccurrence"
        @jump-occurrence="jumpToOccurrence"
        @close="rightOpen = false"
      />
    </div>

    <PdfReaderRulesDialog
      v-model="rulesOpen"
      :config="config"
      :book-label="bookLabel"
      :texts="page?.texts ?? []"
      :terminal-rules="terminalRules"
      @save="saveRules"
    />
  </div>
</template>

<style scoped>
.reader-workbench {
  --rd-bg: #f3f5f9;
  --rd-panel: #ffffff;
  --rd-panel-2: #fafbfd;
  --rd-hover: #f3f6fb;
  --rd-line: #e0e5ee;
  --rd-line-soft: #ecf0f5;
  --rd-text: #1d2433;
  --rd-text2: #3b4557;
  --rd-muted: #697589;
  --rd-faint: #98a3b3;
  --rd-accent: #4a69bd;
  --rd-accent-soft: #eaf0fb;
  --rd-accent-border: #c6d5f3;
  --rd-accent-ink: #34509b;
  --rd-ok: #2c8860;
  --rd-ok-soft: #e9f6ef;
  --rd-warn: #aa7318;
  --rd-warn-soft: #fff6e5;
  --rd-mono: Consolas, 'Cascadia Mono', 'Courier New', monospace;

  flex: 1;
  min-height: 0;
  min-width: 0;
  display: flex;
  flex-direction: column;
  background: var(--rd-bg);
  color: var(--rd-text);
  font-size: 13px;
  line-height: 1.45;
  box-sizing: border-box;
}
/* 安卓图纸页一级顶栏（top 8 / 高 46）是悬浮层：读图页顶部让出空间，避免「打开 PDF」和右侧按钮被压住。 */
:global(html.is-android .view.drawing-view:not(.is-fullscreen) .reader-workbench) {
  padding-top: 62px;
}
:global(:root[data-theme='dark'] .reader-workbench) {
  --rd-bg: #11141a;
  --rd-panel: #1b1f27;
  --rd-panel-2: #171b22;
  --rd-hover: #222834;
  --rd-line: #2e3542;
  --rd-line-soft: #262c37;
  --rd-text: #e7ebf3;
  --rd-text2: #cbd3df;
  --rd-muted: #95a0b2;
  --rd-faint: #6f7a8c;
  --rd-accent: #7f9be0;
  --rd-accent-soft: #243152;
  --rd-accent-border: #3e5280;
  --rd-accent-ink: #abc2f5;
  --rd-ok: #76c99d;
  --rd-ok-soft: #1c3328;
  --rd-warn: #efb454;
  --rd-warn-soft: #332b1b;
}
.rd-main {
  flex: 1;
  min-height: 0;
  min-width: 0;
  display: flex;
  position: relative;
  overflow: hidden;
}
.rd-mask {
  position: absolute;
  inset: 0;
  /* 必须压住画布内的小地图(z3) / 缩放条(z2) / 提示条(z4)，抽屉与顶栏再高一层。 */
  z-index: 5;
  background: rgba(15, 23, 42, 0.28);
  touch-action: manipulation;
}
</style>
