<script setup lang="ts">
/**
 * 原理图绘制工作台：图纸列表、符号放置、连线 / 连接点、属性面板、撤销重做、
 * 结构检查、SVG/PNG 导出，以及回写器件与显式逻辑导线的预览 / 事务确认。
 */
import { computed, onBeforeUnmount, onMounted, ref, watch } from 'vue'
import { ElMessageBox } from 'element-plus'
import { listCustomSymbols } from '../../api/symbols'
import { harnessProject, listDevices, type HarnessRow } from '../../api/harness'
import {
  applySchematicWriteback,
  deleteSchematicPage,
  listSchematicPages,
  loadSchematicPage,
  previewSchematicWriteback,
  saveSchematicPage,
  type SchematicPage,
  type SchematicPageSummary,
  type SchematicPoint,
  type WritebackPreview
} from '../../api/schematicEditor'
import { BUILTIN_SYMBOLS, mergeSymbols, type SymbolDef } from '../../ui/symbolLibrary'
import { exportPagePng, exportPageSvg } from '../../ui/schematicEditorExport'
import { createNodeFromSymbol, createWire, emptyPage } from '../../ui/schematicEditorModel'
import {
  addJunctionInPage,
  clearNodeBindingInPage,
  clonePage,
  deleteSelectionInPage,
  mirrorNodeInPage,
  moveNodeInPage,
  patchNodeInPage,
  patchWireInPage,
  rotateNodeInPage,
  selectionExists,
  setPinPortInPage,
  setWireLabelInPage,
  type EditorSelection
} from '../../ui/schematicEditorOps'
import { summarizeIssues, validateEditorPage } from '../../ui/schematicEditorValidate'
import { isAndroidClient } from '../../ui/platform'
import { toastError, toastOk } from '../../ui/feedback'
import SchematicEditorCanvas from './SchematicEditorCanvas.vue'
import SchematicEditorSidePanels from './SchematicEditorSidePanels.vue'
import SchematicEditorToolbar from './SchematicEditorToolbar.vue'
import SchematicEditorWritebackDialog from './SchematicEditorWritebackDialog.vue'

const props = withDefaults(
  defineProps<{
    harnessId?: string
    harnesses: HarnessRow[]
    fullscreen?: boolean
  }>(),
  { harnessId: '', fullscreen: false }
)

const emit = defineEmits<{ 'dirty-change': [dirty: boolean] }>()

const mobile = isAndroidClient()
const pages = ref<SchematicPageSummary[]>([])
const customSymbols = ref<SymbolDef[]>([])
/** 项目已有器件位号：新建原理图节点时按「前缀 + 项目最大流水号」避让，避免回写撞号。 */
const deviceTags = ref<string[]>([])
const current = ref<SchematicPage | null>(null)
const selection = ref<EditorSelection | null>(null)
const tool = ref<'select' | 'wire' | 'junction'>('select')
const busy = ref(false)
const saving = ref(false)
const dirty = ref(false)
const past = ref<SchematicPage[]>([])
const future = ref<SchematicPage[]>([])
const pendingHint = ref('点引脚开始连线，点空白可加拐点，Esc 取消')
const mobileLeftOpen = ref(false)
const mobileRightOpen = ref(false)
const mobileLeftPinned = ref(false)
const mobileRightPinned = ref(false)

function toggleMobileLeft(): void {
  mobileLeftOpen.value = !mobileLeftOpen.value
  if (!mobileLeftOpen.value) mobileLeftPinned.value = false
}
function toggleMobileRight(): void {
  mobileRightOpen.value = !mobileRightOpen.value
  if (!mobileRightOpen.value) mobileRightPinned.value = false
}
function setMobileLeftOpen(open: boolean): void {
  mobileLeftOpen.value = open
  if (!open) mobileLeftPinned.value = false
}
function setMobileRightOpen(open: boolean): void {
  mobileRightOpen.value = open
  if (!open) mobileRightPinned.value = false
}
const writebackOpen = ref(false)
const writebackBusy = ref(false)
const preview = ref<WritebackPreview | null>(null)
const canvasRef = ref<InstanceType<typeof SchematicEditorCanvas> | null>(null)
let dragSnapshot: SchematicPage | null = null

const symbols = computed(() => mergeSymbols(BUILTIN_SYMBOLS, customSymbols.value))
const issues = computed(() => (current.value ? validateEditorPage(current.value) : []))
const issueSummary = computed(() => summarizeIssues(issues.value))
const harnessLabel = computed(() => {
  const id = current.value?.harnessId ?? ''
  if (!id) return '项目级'
  const row = props.harnesses.find((item) => item.id === id)
  return row ? `${row.code} ${row.name}`.trim() : id
})

function setDirty(value: boolean): void {
  dirty.value = value
}

async function confirmDiscard(): Promise<boolean> {
  if (!dirty.value) return true
  try {
    await ElMessageBox.confirm('当前图纸有未保存的改动，继续后这些改动会丢失。', '未保存的图纸', {
      confirmButtonText: '放弃改动并继续',
      cancelButtonText: '留在这里',
      type: 'warning'
    })
    setDirty(false)
    return true
  } catch {
    return false
  }
}

async function refreshPages(): Promise<void> {
  pages.value = await listSchematicPages()
}

async function loadPage(id: string): Promise<void> {
  busy.value = true
  try {
    const page = await loadSchematicPage(id)
    current.value = page
    selection.value = null
    past.value = []
    future.value = []
    dragSnapshot = null
    setDirty(false)
    requestAnimationFrame(() => canvasRef.value?.resetView())
  } catch (error) {
    toastError(error, '读取图纸失败')
  } finally {
    busy.value = false
  }
}

async function pickPage(id: string): Promise<void> {
  if (id === current.value?.id) return
  if (!(await confirmDiscard())) return
  await loadPage(id)
}

async function newPage(): Promise<void> {
  if (!(await confirmDiscard())) return
  const project = harnessProject()
  if (!project) {
    toastError('还没有选中项目：先在标题栏选一个项目', '新建图纸')
    return
  }
  let name = '主控制回路'
  try {
    const res = (await ElMessageBox.prompt('给新图纸起个名字', '新建原理图', {
      confirmButtonText: '创建',
      cancelButtonText: '取消',
      inputValue: name
    })) as { value?: string }
    name = (res.value ?? '').trim() || name
  } catch {
    return
  }
  try {
    const saved = await saveSchematicPage(
      emptyPage(project, props.harnessId ?? '', name, 'A3-landscape')
    )
    current.value = saved
    selection.value = null
    past.value = []
    future.value = []
    setDirty(false)
    await refreshPages()
    requestAnimationFrame(() => canvasRef.value?.resetView())
    toastOk('已新建图纸')
  } catch (error) {
    toastError(error, '新建图纸失败')
  }
}

async function deletePage(id: string): Promise<void> {
  const row = pages.value.find((item) => item.id === id)
  try {
    await ElMessageBox.confirm(`删除图纸「${row?.name ?? id}」？图纸会进入回收站。`, '删除图纸', {
      confirmButtonText: '删除',
      cancelButtonText: '取消',
      type: 'warning'
    })
  } catch {
    return
  }
  try {
    await deleteSchematicPage(id)
    if (current.value?.id === id) {
      current.value = null
      selection.value = null
      setDirty(false)
    }
    await refreshPages()
    if (!current.value && pages.value.length) await loadPage(pages.value[0].id)
    toastOk('图纸已移入回收站')
  } catch (error) {
    toastError(error, '删除图纸失败')
  }
}

function snapshot(): SchematicPage | null {
  return current.value ? clonePage(current.value) : null
}

function commit(mutator: (page: SchematicPage) => void): void {
  const page = current.value
  if (!page) return
  const before = snapshot()
  if (before) {
    past.value.push(before)
    if (past.value.length > 60) past.value.shift()
  }
  future.value = []
  mutator(page)
  setDirty(true)
  cleanupSelection()
}

function undo(): void {
  const page = current.value
  if (!page || !past.value.length) return
  future.value.push(clonePage(page))
  current.value = past.value.pop() ?? page
  setDirty(true)
  cleanupSelection()
  requestAnimationFrame(() => canvasRef.value?.fit())
}

function redo(): void {
  const page = current.value
  if (!page || !future.value.length) return
  past.value.push(clonePage(page))
  current.value = future.value.pop() ?? page
  setDirty(true)
  cleanupSelection()
  requestAnimationFrame(() => canvasRef.value?.fit())
}

function cleanupSelection(): void {
  const page = current.value
  const sel = selection.value
  if (page && sel && !selectionExists(page, sel)) selection.value = null
}

function beginDrag(): void {
  dragSnapshot = snapshot()
}

function onNodeMove(payload: { id: string; x: number; y: number }): void {
  if (!current.value) return
  moveNodeInPage(current.value, payload.id, payload.x, payload.y)
  setDirty(true)
}

function endDrag(): void {
  const page = current.value
  if (!page) return
  if (dragSnapshot && JSON.stringify(dragSnapshot) !== JSON.stringify(page)) {
    past.value.push(dragSnapshot)
    if (past.value.length > 60) past.value.shift()
    future.value = []
    setDirty(true)
  }
  dragSnapshot = null
}

function placeSymbol(symbolId: string, x?: number, y?: number): void {
  const page = current.value
  const symbol = symbols.value.find((item) => item.id === symbolId)
  if (!page || !symbol) return
  const center = x === undefined || y === undefined
    ? canvasRef.value?.viewportCenter() ?? { x: 80, y: 80 }
    : { x, y }
  let created = ''
  commit((target) => {
    const node = createNodeFromSymbol(target, symbol, center.x, center.y, deviceTags.value)
    target.nodes.push(node)
    created = node.id
  })
  if (created) {
    if (!mobileLeftPinned.value) mobileLeftOpen.value = false
    selection.value = { kind: 'node', id: created }
  }
}

function onWireCreate(payload: {
  fromNodeId: string
  fromPinId: string
  toNodeId: string
  toPinId: string
  points: SchematicPoint[]
}): void {
  let created = ''
  commit((page) => {
    const wire = createWire(page, payload.fromNodeId, payload.fromPinId, payload.toNodeId, payload.toPinId)
    wire.points = payload.points.map((point) => ({ ...point }))
    page.wires.push(wire)
    created = wire.id
  })
  if (created) selection.value = { kind: 'wire', id: created }
}

function onJunctionCreate(payload: { x: number; y: number }): void {
  let created = ''
  commit((page) => {
    created = addJunctionInPage(page, payload)
  })
  if (created) selection.value = { kind: 'junction', id: created }
  tool.value = 'select'
}

function onNodeChange(payload: { id: string; patch: Partial<SchematicPage['nodes'][number]> }): void {
  commit((page) => patchNodeInPage(page, payload.id, payload.patch))
}

function onPinChange(payload: { nodeId: string; pinId: string; port: string }): void {
  commit((page) => setPinPortInPage(page, payload.nodeId, payload.pinId, payload.port))
}

function onWireChange(payload: { id: string; patch: Partial<SchematicPage['wires'][number]> }): void {
  commit((page) => patchWireInPage(page, payload.id, payload.patch))
}

function onWireLabel(payload: { wireId: string; text: string }): void {
  commit((page) => setWireLabelInPage(page, payload.wireId, payload.text))
}

function onPageChange(patch: { name?: string; paper?: 'A3-landscape' | 'A3-portrait'; harnessId?: string }): void {
  commit((page) => Object.assign(page, patch))
}

function onTitleChange(payload: { key: keyof SchematicPage['titleBlock']; value: string }): void {
  commit((page) => {
    page.titleBlock[payload.key] = payload.value
  })
}

function rotateNode(id: string): void {
  commit((page) => rotateNodeInPage(page, id))
}

function mirrorNode(id: string): void {
  commit((page) => mirrorNodeInPage(page, id))
}

function clearBinding(nodeId: string): void {
  commit((page) => clearNodeBindingInPage(page, nodeId))
}

function deleteSelection(): void {
  const sel = selection.value
  if (!sel || !current.value) return
  commit((target) => deleteSelectionInPage(target, sel))
  selection.value = null
}

async function saveCurrent(): Promise<void> {
  const page = current.value
  if (!page || saving.value) return
  saving.value = true
  try {
    const saved = await saveSchematicPage(page)
    current.value = saved
    setDirty(false)
    await refreshPages()
    toastOk('图纸已保存')
  } catch (error) {
    toastError(error, '保存图纸失败')
  } finally {
    saving.value = false
  }
}

async function openWriteback(): Promise<void> {
  const page = current.value
  if (!page) return
  preview.value = null
  writebackOpen.value = true
  writebackBusy.value = true
  try {
    preview.value = await previewSchematicWriteback(page)
  } catch (error) {
    writebackOpen.value = false
    toastError(error, '回写预览失败')
  } finally {
    writebackBusy.value = false
  }
}

async function confirmWriteback(): Promise<void> {
  const page = current.value
  if (!page || writebackBusy.value) return
  writebackBusy.value = true
  try {
    const saved = await applySchematicWriteback(page)
    current.value = saved
    // 回写已经改了数据库与图纸绑定，撤销不能跨过这次回写把绑定倒回去。
    past.value = []
    future.value = []
    selection.value = null
    setDirty(false)
    await refreshPages()
    writebackOpen.value = false
    toastOk('已回写器件与显式逻辑导线')
  } catch (error) {
    toastError(error, '回写失败')
  } finally {
    writebackBusy.value = false
  }
}

async function doExportSvg(): Promise<void> {
  const page = current.value
  if (!page) return
  try {
    if (await exportPageSvg(page, symbols.value)) toastOk('已导出 SVG')
  } catch (error) {
    toastError(error, '导出 SVG 失败')
  }
}

async function doExportPng(): Promise<void> {
  const page = current.value
  if (!page) return
  try {
    if (await exportPagePng(page, symbols.value)) toastOk('已导出 PNG')
  } catch (error) {
    toastError(error, '导出 PNG 失败')
  }
}

function isEditing(event: KeyboardEvent): boolean {
  const el = event.target as HTMLElement | null
  if (!el) return false
  return el.tagName === 'INPUT' || el.tagName === 'TEXTAREA' || el.tagName === 'SELECT' || el.isContentEditable
}

function onKeyDown(event: KeyboardEvent): void {
  if (isEditing(event)) return
  const mod = event.ctrlKey || event.metaKey
  if (mod && event.key.toLowerCase() === 's') {
    event.preventDefault()
    void saveCurrent()
    return
  }
  if (mod && event.key.toLowerCase() === 'z') {
    event.preventDefault()
    if (event.shiftKey) redo()
    else undo()
    return
  }
  if (mod && event.key.toLowerCase() === 'y') {
    event.preventDefault()
    redo()
    return
  }
  if (event.key === 'Delete' || event.key === 'Backspace') {
    if (selection.value) {
      event.preventDefault()
      deleteSelection()
    }
    return
  }
  if (event.key.toLowerCase() === 'r' && selection.value?.kind === 'node') {
    rotateNode(selection.value.id)
    return
  }
  if (event.key.toLowerCase() === 'm' && selection.value?.kind === 'node') {
    mirrorNode(selection.value.id)
    return
  }
  if (event.key === 'Escape') {
    if (tool.value !== 'select') tool.value = 'select'
    else selection.value = null
  }
}

function onBeforeUnload(event: BeforeUnloadEvent): void {
  if (!dirty.value) return
  event.preventDefault()
  event.returnValue = ''
}

function closeMobileDrawers(force = false): void {
  if (force || !mobileLeftPinned.value) {
    mobileLeftOpen.value = false
    mobileLeftPinned.value = false
  }
  if (force || !mobileRightPinned.value) {
    mobileRightOpen.value = false
    mobileRightPinned.value = false
  }
}

function pickTool(next: 'select' | 'wire' | 'junction'): void {
  tool.value = next
  if (next !== 'select') {
    selection.value = null
    closeMobileDrawers()
  }
}

watch(dirty, (value) => emit('dirty-change', value))

onMounted(async () => {
  window.addEventListener('keydown', onKeyDown)
  window.addEventListener('beforeunload', onBeforeUnload)
  try {
    const [custom, devices] = await Promise.all([
      listCustomSymbols().catch(() => []),
      listDevices().catch(() => [])
    ])
    customSymbols.value = custom as SymbolDef[]
    deviceTags.value = (devices ?? []).map((item) => item.tag).filter(Boolean)
  } catch {
    customSymbols.value = []
    deviceTags.value = []
  }
  try {
    await refreshPages()
    if (pages.value.length) await loadPage(pages.value[0].id)
  } catch (error) {
    toastError(error, '读取图纸列表失败')
  }
})

onBeforeUnmount(() => {
  window.removeEventListener('keydown', onKeyDown)
  window.removeEventListener('beforeunload', onBeforeUnload)
  emit('dirty-change', false)
})

defineExpose({ confirmDiscard, hasUnsavedChanges: () => dirty.value })
</script>

<template>
  <div class="ed-shell" :class="{ fullscreen, mobile }">
    <SchematicEditorToolbar
      :title="current?.name || '原理图绘制'" :dirty="dirty" :target="harnessLabel"
      :tool="tool" :can-undo="past.length > 0" :can-redo="future.length > 0"
      :has-current="Boolean(current)" :has-selection="Boolean(selection)"
      :has-node="selection?.kind === 'node'" :mobile="mobile"
      :saving="saving" :writeback-busy="writebackBusy"
      @pick-tool="pickTool" @undo="undo" @redo="redo"
      @rotate="selection && rotateNode(selection.id)" @mirror="selection && mirrorNode(selection.id)"
      @delete="deleteSelection" @toggle-left="toggleMobileLeft"
      @toggle-right="toggleMobileRight"
      @export-svg="doExportSvg" @export-png="doExportPng"
      @save="saveCurrent" @writeback="openWriteback"
    />

    <p class="ed-status">
      <span>{{ pendingHint }}</span>
      <span class="issues" :class="{ bad: issues.some((item) => item.severity === 'error') }">{{ issueSummary }}</span>
    </p>

    <div class="ed-body">
      <template v-if="current">
        <SchematicEditorCanvas
          ref="canvasRef"
          :page="current"
          :symbols="symbols"
          :selected="selection"
          :tool="tool"
          :fullscreen="fullscreen"
          @select="selection = $event"
          @begin-drag="beginDrag"
          @node-move="onNodeMove"
          @end-drag="endDrag"
          @wire-create="onWireCreate"
          @junction-create="onJunctionCreate"
          @place-symbol="(payload) => placeSymbol(payload.symbolId, payload.x, payload.y)"
          @pending-change="pendingHint = $event"
        />
        <SchematicEditorSidePanels
          :left-open="mobileLeftOpen" :right-open="mobileRightOpen"
          :left-pinned="mobileLeftPinned" :right-pinned="mobileRightPinned"
          v-bind="{ page: current, selection, symbols, pages, issues, harnesses, mobile }"
          @update:left-open="setMobileLeftOpen"
          @update:right-open="setMobileRightOpen"
          @toggle-left-pin="mobileLeftPinned = !mobileLeftPinned"
          @toggle-right-pin="mobileRightPinned = !mobileRightPinned"
          @pick-page="pickPage"
          @new-page="newPage"
          @delete-page="deletePage"
          @place-symbol="placeSymbol($event)"
          @page-change="onPageChange"
          @title-change="onTitleChange"
          @node-change="onNodeChange"
          @pin-change="onPinChange"
          @wire-change="onWireChange"
          @wire-label="onWireLabel"
          @rotate-node="rotateNode"
          @mirror-node="mirrorNode"
          @delete-selection="deleteSelection"
          @clear-binding="clearBinding"
        />
      </template>

      <div v-else class="ed-empty">
        <p>{{ busy ? '读取图纸…' : '还没有绘制图纸。' }}</p>
        <button v-if="!busy" type="button" class="tool-btn primary" @click="newPage">新建 A3 原理图</button>
      </div>
    </div>

    <SchematicEditorWritebackDialog
      :open="writebackOpen"
      :preview="preview"
      :page-name="current?.name ?? ''"
      :harness-label="harnessLabel"
      :busy="writebackBusy"
      @close="writebackOpen = false"
      @confirm="confirmWriteback"
    />
  </div>
</template>

<style scoped src="./SchematicEditorWorkbench.css"></style>
