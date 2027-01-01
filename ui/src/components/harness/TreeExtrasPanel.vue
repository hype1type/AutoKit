<script setup lang="ts">
import AppSelect from '../common/AppSelect.vue'
/**
 * 走向属性下方的「工艺与附件」面板（阶段 3）。
 *
 * - 选中分支段时：编辑该段的固定点（3.2）与包覆（3.3），位置/起止都是段里程 mm；
 * - 任何时候：编辑手工附件（3.5），并预览 / 导出线束段表（3.1）。
 *
 * 纯受控组件：只发 `update:*`，草稿、撤销与落盘都归 `useTreeDraft` / `NodeTopologyPanel`。
 */
import { computed } from 'vue'
import { save as saveDialog } from '@tauri-apps/plugin-dialog'

import {
  harnessSegmentTableCsv,
  type AttachmentRow,
  type FixedPointRow,
  type ProtectionRow,
  type SegmentTableRow,
  type TreeSegmentRow
} from '../../api/harness'
import { writeTextFile } from '../../api/system'
import { toastError, toastOk } from '../../ui/feedback'

const props = defineProps<{
  harnessId: string
  segments: TreeSegmentRow[]
  segmentId: string
  fixedPoints: FixedPointRow[]
  protections: ProtectionRow[]
  attachments: AttachmentRow[]
  /** 段表预览（由上次保存返回，或本地按段实时拼）。 */
  segmentTable: SegmentTableRow[]
}>()

const emit = defineEmits<{
  'update:fixedPoints': [next: FixedPointRow[]]
  'update:protections': [next: ProtectionRow[]]
  'update:attachments': [next: AttachmentRow[]]
}>()

const FIXED_KINDS = ['卡扣', '扎带', '支架', '胶带固定点']
const MATERIALS = ['胶带', '波纹管', '热缩管', '护套', '护圈']
const ATTACH_KINDS = ['支架', '搭铁端子', '标签', '护圈', '其他']

const segLabel = computed(() => {
  const seg = props.segments.find((item) => item.id === props.segmentId)
  return seg ? `${seg.from} → ${seg.to}` : ''
})
const segLength = computed(() => props.segments.find((item) => item.id === props.segmentId)?.lengthMm ?? null)

function num(event: Event): number | null {
  const raw = (event.target as HTMLInputElement).value.trim()
  if (raw === '') return null
  const value = Number(raw)
  return Number.isFinite(value) ? Math.round(value) : null
}
function text(event: Event): string {
  return (event.target as HTMLInputElement | HTMLSelectElement).value
}

const fixedRows = computed(() =>
  props.fixedPoints.map((item, index) => ({ item, index })).filter(({ item }) => item.segmentId === props.segmentId)
)
const protectionRows = computed(() =>
  props.protections.map((item, index) => ({ item, index })).filter(({ item }) => item.segmentId === props.segmentId)
)

function patchFixed(index: number, patch: Partial<FixedPointRow>): void {
  emit('update:fixedPoints', props.fixedPoints.map((item, i) => (i === index ? { ...item, ...patch } : item)))
}
function addFixed(): void {
  if (!props.segmentId) return
  emit('update:fixedPoints', [
    ...props.fixedPoints,
    {
      id: '',
      segmentId: props.segmentId,
      positionMm: null,
      kind: '卡扣',
      code: '',
      name: '',
      orientation: '',
      remark: ''
    }
  ])
}
function removeFixed(index: number): void {
  emit('update:fixedPoints', props.fixedPoints.filter((_, i) => i !== index))
}

function patchProtection(index: number, patch: Partial<ProtectionRow>): void {
  emit('update:protections', props.protections.map((item, i) => (i === index ? { ...item, ...patch } : item)))
}
function addProtection(): void {
  if (!props.segmentId) return
  emit('update:protections', [
    ...props.protections,
    {
      id: '',
      segmentId: props.segmentId,
      startMm: null,
      endMm: null,
      material: '胶带',
      spec: '',
      color: '',
      overlapPct: null,
      remark: ''
    }
  ])
}
function removeProtection(index: number): void {
  emit('update:protections', props.protections.filter((_, i) => i !== index))
}

function patchAttachment(index: number, patch: Partial<AttachmentRow>): void {
  emit('update:attachments', props.attachments.map((item, i) => (i === index ? { ...item, ...patch } : item)))
}
function addAttachment(): void {
  emit('update:attachments', [
    ...props.attachments,
    { id: '', kind: '支架', code: '', name: '', qty: 1, unit: '个', remark: '' }
  ])
}
function removeAttachment(index: number): void {
  emit('update:attachments', props.attachments.filter((_, i) => i !== index))
}

async function exportSegmentCsv(): Promise<void> {
  if (!props.harnessId) return
  try {
    const path = await saveDialog({
      defaultPath: '线束段表.csv',
      filters: [{ name: 'CSV 表格', extensions: ['csv'] }]
    })
    if (path === null || path === '') return
    await writeTextFile(path, await harnessSegmentTableCsv(props.harnessId))
    toastOk('段表已导出')
  } catch (err) {
    toastError(err, '导出段表')
  }
}
</script>

<template>
  <section class="extras">
    <header class="ex-head">
      <b>工艺与附件</b>
      <span v-if="segmentId" class="ex-seg">{{ segLabel }}<template v-if="segLength !== null"> · {{ segLength }} mm</template></span>
      <span v-else class="ex-muted">选中一条分支段可加固定点 / 包覆</span>
    </header>

    <template v-if="segmentId">
      <div class="ex-sec">
        <div class="ex-title">
          <span>固定点（卡扣 / 扎带 / 支架）</span>
          <button type="button" class="mini" @click="addFixed">＋ 固定点</button>
        </div>
        <div v-if="fixedRows.length === 0" class="ex-empty">本段还没有固定点</div>
        <div v-for="{ item, index } in fixedRows" :key="`${item.id}-${index}`" class="row">
          <AppSelect :value="item.kind" title="类型" @change="patchFixed(index, { kind: text($event) })">
            <option v-for="kind in FIXED_KINDS" :key="kind" :value="kind">{{ kind }}</option>
          </AppSelect>
          <input
            :value="item.positionMm ?? ''"
            type="number"
            min="0"
            class="narrow"
            placeholder="位置mm"
            title="距段起点里程 mm"
            @change="patchFixed(index, { positionMm: num($event) })"
          />
          <input :value="item.code" placeholder="件号" @change="patchFixed(index, { code: text($event) })" />
          <input :value="item.name" placeholder="名称" @change="patchFixed(index, { name: text($event) })" />
          <input :value="item.orientation" placeholder="朝向" @change="patchFixed(index, { orientation: text($event) })" />
          <button type="button" class="mini danger" title="删除这条固定点" @click="removeFixed(index)">×</button>
        </div>
      </div>

      <div class="ex-sec">
        <div class="ex-title">
          <span>包覆 / 保护件</span>
          <button type="button" class="mini" @click="addProtection">＋ 包覆</button>
        </div>
        <div v-if="protectionRows.length === 0" class="ex-empty">本段还没有包覆</div>
        <div v-for="{ item, index } in protectionRows" :key="`${item.id}-${index}`" class="row">
          <AppSelect :value="item.material" title="材料" @change="patchProtection(index, { material: text($event) })">
            <option v-for="mat in MATERIALS" :key="mat" :value="mat">{{ mat }}</option>
          </AppSelect>
          <input :value="item.spec" placeholder="规格" @change="patchProtection(index, { spec: text($event) })" />
          <input :value="item.color" placeholder="颜色" class="narrow" @change="patchProtection(index, { color: text($event) })" />
          <input
            :value="item.startMm ?? ''"
            type="number"
            min="0"
            class="narrow"
            placeholder="起mm"
            @change="patchProtection(index, { startMm: num($event) })"
          />
          <input
            :value="item.endMm ?? ''"
            type="number"
            min="0"
            class="narrow"
            placeholder="止mm"
            @change="patchProtection(index, { endMm: num($event) })"
          />
          <input
            :value="item.overlapPct ?? ''"
            type="number"
            min="0"
            max="100"
            class="narrow"
            placeholder="搭接%"
            @change="patchProtection(index, { overlapPct: num($event) })"
          />
          <button type="button" class="mini danger" title="删除这条包覆" @click="removeProtection(index)">×</button>
        </div>
      </div>
    </template>

    <div class="ex-sec">
      <div class="ex-title">
        <span>手工附件物料（并入 BOM）</span>
        <button type="button" class="mini" @click="addAttachment">＋ 附件</button>
      </div>
      <div v-if="attachments.length === 0" class="ex-empty">还没有手工附件</div>
      <div v-for="(item, index) in attachments" :key="`${item.id}-${index}`" class="row">
        <AppSelect :value="item.kind" title="类型" @change="patchAttachment(index, { kind: text($event) })">
          <option v-for="kind in ATTACH_KINDS" :key="kind" :value="kind">{{ kind }}</option>
        </AppSelect>
        <input :value="item.code" placeholder="件号" @change="patchAttachment(index, { code: text($event) })" />
        <input :value="item.name" placeholder="名称" @change="patchAttachment(index, { name: text($event) })" />
        <input
          :value="item.qty"
          type="number"
          min="1"
          class="narrow"
          title="数量"
          @change="patchAttachment(index, { qty: num($event) ?? 1 })"
        />
        <input :value="item.unit" class="narrow" placeholder="单位" @change="patchAttachment(index, { unit: text($event) })" />
        <button type="button" class="mini danger" title="删除这条附件" @click="removeAttachment(index)">×</button>
      </div>
    </div>

    <div class="ex-sec">
      <div class="ex-title">
        <span>线束段表（{{ segmentTable.length }} 段）</span>
        <button type="button" class="mini" @click="exportSegmentCsv">导出段表 CSV</button>
      </div>
      <div v-if="segmentTable.length === 0" class="ex-empty">保存走向后生成段表</div>
      <table v-else class="seg-table">
        <thead>
          <tr><th>段</th><th>长度 / 来源</th><th>导线</th><th>固定点 / 包覆</th></tr>
        </thead>
        <tbody>
          <tr v-for="row in segmentTable.slice(0, 8)" :key="row.id">
            <td :title="`${row.fromLabel} → ${row.toLabel}`">{{ row.id }}</td>
            <td>{{ row.lengthMm !== null ? `${row.lengthMm} mm` : '—' }}<small v-if="row.lengthSrc"> · {{ row.lengthSrc }}</small></td>
            <td>{{ row.wireCount }}</td>
            <td class="sum" :title="`${row.fixedSummary} ${row.protectionSummary}`">
              {{ [row.fixedSummary, row.protectionSummary].filter(Boolean).join(' / ') || '—' }}
            </td>
          </tr>
        </tbody>
      </table>
    </div>
  </section>
</template>

<style scoped>
.extras {
  border-top: 1px solid var(--border);
  padding: 8px 10px 12px;
  display: flex;
  flex-direction: column;
  gap: 8px;
  font-size: var(--font-size-sm);
}
.ex-head {
  display: flex;
  flex-wrap: wrap;
  align-items: baseline;
  gap: 6px;
}
.ex-seg {
  color: var(--muted);
  font-family: var(--font-mono, Consolas, monospace);
  font-size: var(--font-size-xs);
}
.ex-muted,
.ex-empty {
  color: var(--muted);
  font-size: var(--font-size-xs);
}
.ex-sec {
  display: flex;
  flex-direction: column;
  gap: 4px;
}
.ex-title {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 6px;
  color: var(--text);
  font-weight: var(--font-weight-semibold);
  font-size: var(--font-size-xs);
}
.row {
  display: flex;
  flex-wrap: wrap;
  gap: 3px;
  align-items: center;
}
.row input,
.row .app-select {
  min-width: 0;
  flex: 1 1 68px;
  height: 22px;
  min-height: 0;
  padding: 0 4px;
  border: 1px solid var(--border);
  border-radius: var(--radius-control);
  background: var(--panel);
  color: var(--text);
  font-size: var(--font-size-xs);
  font-family: inherit;
}
.row input.narrow {
  flex: 0 1 58px;
}
.mini {
  height: 20px;
  padding: 0 6px;
  border: 1px solid var(--border);
  border-radius: var(--radius-control);
  background: var(--panel);
  color: var(--text);
  font-size: var(--font-size-xs);
  cursor: pointer;
  white-space: nowrap;
}
.mini:hover {
  border-color: var(--accent, #4a69bd);
  color: var(--accent, #4a69bd);
}
.mini.danger:hover {
  border-color: var(--danger, #d9534f);
  color: var(--danger, #d9534f);
}
.seg-table {
  width: 100%;
  border-collapse: collapse;
  font-size: var(--font-size-2xs);
  table-layout: fixed;
}
.seg-table th,
.seg-table td {
  border-bottom: 1px solid var(--border);
  padding: 2px 3px;
  text-align: left;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.seg-table th:nth-child(1) { width: 34px; }
.seg-table th:nth-child(3) { width: 30px; }
.seg-table td.sum { color: var(--muted); }

/* 安卓触屏没有 hover：段表摘要允许换行，别让固定列宽把固定点 / 包覆文本裁掉 */
html.is-android .seg-table th,
html.is-android .seg-table td {
  white-space: normal;
  overflow: visible;
  text-overflow: clip;
  overflow-wrap: anywhere;
  line-height: 1.45;
}
</style>