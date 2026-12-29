<script setup lang="ts">
/**
 * 图纸工作台「出图」板块：把这条线束的「图纸 + 孔位表 + 物料清单 + 件图」拼成一份可出图的文档。
 *
 * 预览用 `<iframe :srcdoc>` 直接渲染导出的那份 HTML —— **预览就是导出件本身**，
 * 不会出现预览和导出两套排版。数据以已保存的内容为准（保存后 `reloadKey` 会重读）。
 */
import { computed, onBeforeUnmount, onMounted, ref, watch } from 'vue'
import { save as saveDialog } from '@tauri-apps/plugin-dialog'

import {
  harnessBom,
  harnessPower,
  harnessTree,
  harnessWires,
  loadHarness,
  type BomRow,
  type HarnessDoc,
  type TreeDoc,
  type WireDoc
} from '../../api/harness'
import { writeTextFile } from '../../api/system'
import { uiExtraGet, uiExtraSet } from '../../api/uiExtra'
import { getHarnessBoardLayout, saveHarnessBoardLayout } from '../../api/schematic'
import { toastError, toastOk } from '../../ui/feedback'
import { metersText } from '../../ui/harnessWire'
import {
  readHarnessViewMode,
  saveHarnessViewMode,
  type HarnessViewMode
} from '../../ui/harnessBoard/harnessViewMode'
import {
  buildHarnessSchematicBoard,
  harnessBoardLayoutKey,
  normalizeHarnessBoardLayout,
  type HarnessBoardLayout
} from '../../ui/harnessBoard/schematicModel'
import { renderHarnessSchematicSvg } from '../../ui/harnessBoard/schematicDocument'
import { pinsOfSet, pinViewRows } from '../../ui/harnessBoard/pinTable'
import { loadPartImage } from '../../ui/harnessBoard/sheetAssets'
import { buildSheetHtml, type SheetImage, type SheetPinTable } from '../../ui/harnessBoard/sheetHtml'
import { resolveDrawingMeta } from '../../ui/drawingSheet'

const props = defineProps<{
  harnessId: string
  reloadKey?: number
}>()

const loading = ref(false)
const error = ref('')
const doc = ref<HarnessDoc | null>(null)
const wires = ref<WireDoc | null>(null)
const bom = ref<BomRow | null>(null)
const svg = ref('')
const pinTables = ref<SheetPinTable[]>([])
const images = ref<SheetImage[]>([])
const viewMode = ref<HarnessViewMode>(readHarnessViewMode())
const sheetTree = ref<TreeDoc>({ nodes: [], segments: [], problems: [] })
const sheetPower = ref<Awaited<ReturnType<typeof harnessPower>> | null>(null)
const sheetLayout = ref<HarnessBoardLayout>({})

const showDrawing = ref(true)
const showPins = ref(true)
const showBom = ref(true)
const showImages = ref(true)
const hideEmpty = ref(false)

let loadSeq = 0

const stats = computed(() => {
  const d = doc.value
  const w = wires.value
  const pinTotal = (d?.pins ?? []).reduce((sum, set) => sum + pinsOfSet(set).length, 0)
  return {
    connectors: d?.connectors.length ?? 0,
    pins: pinTotal,
    wires: w?.stats.total ?? w?.wires.length ?? 0,
    meters: bom.value && bom.value.wireLengthMm > 0 ? `${metersText(bom.value.wireLengthMm)} m` : ''
  }
})

const drawingMeta = computed(() =>
  resolveDrawingMeta(doc.value ?? {}, '线束拓扑图（总图）', { today: doc.value?.drawingProps?.date ? new Date(doc.value.drawingProps.date) : undefined })
)

const html = computed(() =>
  buildSheetHtml({
    code: doc.value?.code ?? '',
    name: doc.value?.name ?? '',
    remark: doc.value?.remark ?? '',
    drawings: doc.value?.drawings ?? [],
    dateText: drawingMeta.value.date,
    drawingProps: doc.value?.drawingProps,
    revisions: doc.value?.revisions,
    meta: drawingMeta.value,
    stats: stats.value,
    svg: svg.value,
    pinTables: pinTables.value,
    bom: bom.value,
    images: images.value,
    options: {
      drawing: showDrawing.value && svg.value !== '',
      pins: showPins.value,
      bom: showBom.value,
      images: showImages.value,
      hideEmpty: hideEmpty.value
    },
    embed: true
  })
)

const hasDrawing = computed(() => svg.value !== '')
const drawingCount = computed(() => (svg.value !== '' ? 1 : 0))

let drawingSeq = 0

/** 用已加载的线束 / 走向 / 版面数据重建当前视图的线束图 SVG（不重新请求数据）。 */
async function buildDrawing(): Promise<void> {
  const seq = ++drawingSeq
  const loadToken = loadSeq
  const d = doc.value
  if (d === null) {
    svg.value = ''
    return
  }
  try {
    const board = buildHarnessSchematicBoard(
      {
        connectors: d.connectors,
        pins: d.pins,
        tree: sheetTree.value,
        wires: wires.value?.wires ?? [],
        splices: wires.value?.splices ?? []
      },
      {
        scope: { kind: 'all' },
        positions: sheetLayout.value.positions ?? {},
        spliceAnchors: sheetLayout.value.spliceAnchors ?? {},
        exits: sheetLayout.value.exits ?? {},
        bundlePorts: sheetLayout.value.bundlePorts ?? [],
        grounds: sheetPower.value?.grounds.map((item) => ({ ...item.ground })) ?? [],
        viewMode: viewMode.value
      }
    )
    const meta = drawingMeta.value
    const title = `${d.code || '线束图'} · ${d.name || '线束图'}`
    const viewLabel = viewMode.value === 'bundle' ? '束线图' : '原理图线束图'
    const subtitle = `${meta.kind} · ${meta.sheetSize} · ${meta.scale} · 单位 ${meta.unit} · ${viewLabel}`
    const next =
      board.houses.length > 0 ? await renderHarnessSchematicSvg(board, meta, title, subtitle) : ''
    if (seq !== drawingSeq || loadToken !== loadSeq) return
    svg.value = next
  } catch {
    if (seq === drawingSeq && loadToken === loadSeq) svg.value = ''
  }
}

async function load(): Promise<void> {
  const seq = ++loadSeq
  if (props.harnessId === '') return
  loading.value = true
  error.value = ''
  try {
    const layoutKey = harnessBoardLayoutKey(props.harnessId)
    const [d, treeDoc, wireDoc, bomDoc, powerDoc, savedBoardLayout] = await Promise.all([
      loadHarness(props.harnessId),
      harnessTree(props.harnessId).catch(() => null),
      harnessWires(props.harnessId).catch(() => null),
      harnessBom(props.harnessId).catch(() => null),
      harnessPower().catch(() => null),
      getHarnessBoardLayout(props.harnessId).catch(() => null)
    ])
    if (seq !== loadSeq) return
    let rawLayout = savedBoardLayout
    if (rawLayout === null || rawLayout === undefined) {
      const legacy = await uiExtraGet<HarnessBoardLayout>(layoutKey).catch(() => null)
      if (legacy) {
        rawLayout = legacy
        // 只有后端写入成功才清理旧键；只读模式保存被拦截时保留旧数据，避免版面丢失。
        try {
          await saveHarnessBoardLayout(props.harnessId, legacy)
          await uiExtraSet(layoutKey, null)
        } catch {
          /* 保留 ui_extra 旧版面，下次可继续读取 */
        }
      }
    }
    if (seq !== loadSeq) return
    const layout = normalizeHarnessBoardLayout(rawLayout ?? null)
    const tree: TreeDoc = treeDoc ?? { nodes: [], segments: [], problems: [] }
    const wireList = wireDoc?.wires ?? []
    const spliceList = wireDoc?.splices ?? []
    doc.value = d
    wires.value = wireDoc
    bom.value = bomDoc
    sheetTree.value = tree
    sheetPower.value = powerDoc
    sheetLayout.value = layout
    pinTables.value = d.connectors.map((connector) => {
      const set = d.pins.find((item) => item.connector === connector.id)
      return {
        connector,
        rows: pinViewRows(connector, pinsOfSet(set), wireList, d.connectors, spliceList, d.pins)
      }
    })
    await buildDrawing()
    if (seq !== loadSeq) return
    // 件图：只取物料清单里真的出现的标准件，去重后逐张缩成内联图（读不到就留占位）
    const partMap = new Map<string, { name: string; kind: string }>()
    for (const row of bomDoc?.materials ?? []) {
      if (row.kind === '导线' || row.code.trim() === '' || partMap.has(row.code)) continue
      partMap.set(row.code, { name: row.name, kind: row.kind })
    }
    const entries = [...partMap.entries()].slice(0, 16)
    const loaded = await Promise.all(
      entries.map(async ([code, meta]) => ({
        code,
        name: meta.name,
        kind: meta.kind,
        dataUrl: await loadPartImage(code)
      }))
    )
    if (seq !== loadSeq) return
    images.value = loaded
  } catch (err) {
    if (seq !== loadSeq) return
    error.value = typeof err === 'string' ? err : '读线束文档失败'
    doc.value = null
  } finally {
    if (seq === loadSeq) loading.value = false
  }
}

async function exportHtml(): Promise<void> {
  if (doc.value === null) return
  const code = doc.value.code || '未编号'
  try {
    const path = await saveDialog({
      defaultPath: `线束图纸文档-${code}.html`,
      filters: [{ name: '单文件 HTML 文档', extensions: ['html'] }]
    })
    if (path === null || path === '') return
    await writeTextFile(path, html.value)
    toastOk(`已导出单文件 HTML：${path}`)
  } catch (err) {
    toastError(err, '导出图纸文档')
  }
}

// 导出的 HTML 自己是双栏工作台（左图右文档），在 iframe 里撑满整个预览区即可，
// 由文档内部自己处理缩放 / 滚动，不再按内容高度拉伸 iframe。
onMounted(() => {
  void load()
})

onBeforeUnmount(() => {
  loadSeq += 1
})

watch(() => [props.harnessId, props.reloadKey], () => void load())
watch(viewMode, (mode) => {
  saveHarnessViewMode(mode)
  if (doc.value !== null) void buildDrawing()
})
</script>

<template>
  <div class="sheet">
    <div class="sheet-bar">
      <label class="opt"><input v-model="showDrawing" type="checkbox" :disabled="!hasDrawing" />图纸<span class="dim">{{ drawingCount }}</span></label>
      <label class="opt"><input v-model="showPins" type="checkbox" />孔位表<span class="dim">{{ pinTables.length }}</span></label>
      <label class="opt"><input v-model="showBom" type="checkbox" />物料清单<span class="dim">{{ bom?.materials.length ?? 0 }}</span></label>
      <label class="opt"><input v-model="showImages" type="checkbox" />件图<span class="dim">{{ images.length }}</span></label>
      <span class="sep" />
      <span class="view-seg" role="group" aria-label="线束图视图">
        <button
          type="button"
          class="btn"
          :class="{ on: viewMode === 'schematic' }"
          title="原理图式线束图：接插件全孔位表 + 端子线"
          @click="viewMode = 'schematic'"
        >
          原理图
        </button>
        <button
          type="button"
          class="btn"
          :class="{ on: viewMode === 'bundle' }"
          title="束线图：接插件简图 + 束线主干 / 分支"
          @click="viewMode = 'bundle'"
        >
          束线图
        </button>
      </span>
      <span class="sep" />
      <label class="opt"><input v-model="hideEmpty" type="checkbox" />孔位表隐藏空孔</label>
      <span class="grow" />
      <span class="tip">以已保存数据为准</span>
      <button type="button" class="btn" :disabled="loading" @click="load">刷新</button>
      <button type="button" class="btn primary" :disabled="loading || doc === null" @click="exportHtml">
        导出单文件 HTML
      </button>
    </div>

    <div class="sheet-body">
      <div v-if="loading" class="state">正在生成图纸文档…</div>
      <div v-else-if="error !== ''" class="state err">{{ error }}</div>
      <div v-else-if="doc === null" class="state">还没有可出图的数据</div>
      <iframe v-else class="sheet-frame" title="图纸文档预览" :srcdoc="html" />
    </div>
  </div>
</template>

<style scoped>
.sheet {
  flex: 1;
  min-height: 0;
  display: flex;
  flex-direction: column;
  background: #eef1f5;
}

.sheet-bar {
  flex: 0 0 auto;
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 6px 12px;
  padding: 6px 12px;
  border-bottom: 1px solid var(--border, #d9dee5);
  background: var(--panel, #fff);
  font-size: var(--font-size-sm);
}

.opt {
  display: inline-flex;
  align-items: center;
  gap: 5px;
  color: var(--text, #1f2430);
  cursor: pointer;
  user-select: none;
  white-space: nowrap;
}

.opt input {
  margin: 0;
  cursor: pointer;
}

.opt .dim {
  color: var(--muted, #6b7280);
  font-size: var(--font-size-xs);
  font-variant-numeric: tabular-nums;
}

.sep {
  width: 1px;
  height: 16px;
  background: var(--border, #d9dee5);
}

.grow {
  flex: 1;
}

.tip {
  color: var(--muted, #6b7280);
  font-size: var(--font-size-sm);
  white-space: nowrap;
}

.btn {
  height: 26px;
  padding: 0 12px;
  border: 1px solid var(--border, #d9dee5);
  border-radius: var(--radius-control);
  background: var(--panel, #fff);
  color: var(--text, #1f2430);
  font: inherit;
  font-size: var(--font-size-sm);
  cursor: pointer;
}

.btn:hover {
  border-color: var(--accent, #3b58a5);
  color: var(--accent, #3b58a5);
}

.btn.primary {
  border-color: var(--accent, #3b58a5);
  background: var(--accent, #3b58a5);
  color: #fff;
}

.view-seg {
  display: inline-flex;
  gap: 4px;
}

.view-seg .btn.on {
  border-color: var(--accent, #3b58a5);
  background: var(--accent, #3b58a5);
  color: #fff;
}

.btn.primary:hover {
  filter: brightness(1.08);
  color: #fff;
}

.btn:disabled {
  opacity: 0.5;
  cursor: default;
}

.sheet-body {
  flex: 1;
  min-height: 0;
  overflow: hidden;
  display: flex;
}

.sheet-frame {
  display: block;
  width: 100%;
  height: 100%;
  min-height: 0;
  flex: 1;
  border: 0;
  background: #eef1f5;
}

.state {
  padding: 48px 16px;
  text-align: center;
  color: var(--muted, #6b7280);
  font-size: var(--font-size-md);
}

.state.err {
  color: var(--danger, #d93b30);
}
</style>