<script setup lang="ts">
/** 原理图绘制右栏：页属性、节点属性、引脚端口映射、导线与网络标签、结构检查。 */
import { computed } from 'vue'
import type {
  SchematicNetLabel,
  SchematicNode,
  SchematicPage,
  SchematicWire
} from '../../api/schematicEditor'
import type { HarnessRow } from '../../api/harness'
import { symbolKind } from '../../ui/schematicEditorModel'
import type { SymbolDef } from '../../ui/symbolLibrary'
import type { EditorIssue } from '../../ui/schematicEditorValidate'
import AppSelect from '../common/AppSelect.vue'

export interface InspectorSelection {
  kind: 'node' | 'wire' | 'junction'
  id: string
}

const props = defineProps<{
  page: SchematicPage
  selection: InspectorSelection | null
  symbols: SymbolDef[]
  issues: EditorIssue[]
  harnesses: HarnessRow[]
  mobile?: boolean
}>()

const emit = defineEmits<{
  'page-change': [patch: { name?: string; paper?: 'A3-landscape' | 'A3-portrait'; harnessId?: string }]
  'title-change': [payload: { key: keyof SchematicPage['titleBlock']; value: string }]
  'node-change': [payload: { id: string; patch: Partial<SchematicNode> }]
  'pin-change': [payload: { nodeId: string; pinId: string; port: string }]
  'wire-change': [payload: { id: string; patch: Partial<SchematicWire> }]
  'wire-label': [payload: { wireId: string; text: string }]
  'rotate-node': [id: string]
  'mirror-node': [id: string]
  'delete-selection': []
  'clear-binding': [nodeId: string]
}>()

const node = computed<SchematicNode | null>(() => {
  if (!props.selection || props.selection.kind !== 'node') return null
  return props.page.nodes.find((item) => item.id === props.selection?.id) ?? null
})
const wire = computed<SchematicWire | null>(() => {
  if (!props.selection || props.selection.kind !== 'wire') return null
  return props.page.wires.find((item) => item.id === props.selection?.id) ?? null
})
const junction = computed(() => {
  if (!props.selection || props.selection.kind !== 'junction') return null
  return props.page.junctions.find((item) => item.id === props.selection?.id) ?? null
})
const nodeSymbol = computed(() => {
  const current = node.value
  if (!current) return undefined
  return props.symbols.find((item) => item.id === current.symbolId)
})
const bindingId = computed(() => {
  const id = node.value?.id
  return id ? props.page.bindings.nodes[id] ?? '' : ''
})
const wireLabel = computed<SchematicNetLabel | undefined>(() => {
  const id = wire.value?.id
  if (!id) return undefined
  return props.page.netLabels.find((item) => item.wireId === id)
})
const errors = computed(() => props.issues.filter((item) => item.severity === 'error'))
const warnings = computed(() => props.issues.filter((item) => item.severity === 'warn'))

function valueOf(event: Event): string {
  return (event.target as HTMLInputElement | HTMLTextAreaElement).value
}

function patchNode(patch: Partial<SchematicNode>): void {
  const current = node.value
  if (current) emit('node-change', { id: current.id, patch })
}

function patchWire(patch: Partial<SchematicWire>): void {
  const current = wire.value
  if (current) emit('wire-change', { id: current.id, patch })
}

function pageField(patch: { name?: string; paper?: 'A3-landscape' | 'A3-portrait'; harnessId?: string }): void {
  emit('page-change', patch)
}

function titleField(key: keyof SchematicPage['titleBlock'], event: Event): void {
  emit('title-change', { key, value: valueOf(event) })
}

function pinPort(pin: string): string {
  return node.value?.pinBindings[pin] ?? ''
}

function setPinPort(pin: string, event: Event): void {
  const current = node.value
  if (current) emit('pin-change', { nodeId: current.id, pinId: pin, port: valueOf(event).trim() })
}

function setWireLabel(event: Event): void {
  const current = wire.value
  if (current) emit('wire-label', { wireId: current.id, text: valueOf(event).trim() })
}
</script>

<template>
  <aside class="ed-right" :class="{ mobile }">
    <section v-if="node" class="panel">
      <header class="panel-head">
        <b>符号属性</b>
        <button type="button" class="danger-btn" @click="emit('delete-selection')">删除</button>
      </header>
      <p class="meta-line">
        {{ nodeSymbol?.name || node.symbolId }} · {{ symbolKind(nodeSymbol ?? ({} as SymbolDef)) }}
        <span v-if="bindingId">· 已绑定 {{ bindingId }}</span>
      </p>
      <label class="field">
        <span>位号</span>
        <input :value="node.ref" :disabled="node.kind === 'ground'" @change="patchNode({ ref: valueOf($event).trim() })" />
      </label>
      <label class="field">
        <span>名称</span>
        <input :value="node.name" @change="patchNode({ name: valueOf($event).trim() })" />
      </label>
      <label class="field">
        <span>型号</span>
        <input :value="node.model" placeholder="可选" @change="patchNode({ model: valueOf($event).trim() })" />
      </label>
      <label class="field">
        <span>备注</span>
        <input :value="node.remark" placeholder="可选" @change="patchNode({ remark: valueOf($event).trim() })" />
      </label>
      <div class="row">
        <button type="button" class="btn" @click="emit('rotate-node', node.id)">旋转 {{ node.rotation }}°</button>
        <button type="button" class="btn" :class="{ active: node.mirror }" @click="emit('mirror-node', node.id)">
          {{ node.mirror ? '已镜像' : '镜像' }}
        </button>
      </div>
      <div v-if="node.kind !== 'ground'" class="pin-box">
        <p class="sub-title">引脚 → 功能端口</p>
        <label v-for="pin in node.pins" :key="pin" class="pin-row">
          <span>{{ pin }}</span>
          <input :value="pinPort(pin)" @change="setPinPort(pin, $event)" />
        </label>
      </div>
      <button v-if="bindingId" type="button" class="btn wide warn" @click="emit('clear-binding', node.id)">解除器件绑定</button>
    </section>

    <section v-else-if="wire" class="panel">
      <header class="panel-head">
        <b>导线属性</b>
        <button type="button" class="danger-btn" @click="emit('delete-selection')">删除</button>
      </header>
      <p class="meta-line">{{ wire.from.nodeId }}:{{ wire.from.pinId }} → {{ wire.to.nodeId }}:{{ wire.to.pinId }}</p>
      <label class="field">
        <span>网络标签</span>
        <input :value="wireLabel?.text ?? ''" placeholder="例如 KL30 / GND / 车门信号" @change="setWireLabel" />
      </label>
      <label class="field">
        <span>网络名（备用）</span>
        <input :value="wire.net" placeholder="没有图形标签时用" @change="patchWire({ net: valueOf($event).trim() })" />
      </label>
      <p class="hint">连接点会合并经过它的导线；同一网络有多个标签时按第一个命名，并在检查区给警告。</p>
    </section>

    <section v-else-if="junction" class="panel">
      <header class="panel-head">
        <b>连接点</b>
        <button type="button" class="danger-btn" @click="emit('delete-selection')">删除</button>
      </header>
      <p class="meta-line">坐标 ({{ junction.x }}, {{ junction.y }}) mm</p>
      <p class="hint">经过此点的导线电气并网；十字交叉但没有连接点时不并网。</p>
    </section>

    <section v-else class="panel">
      <header class="panel-head"><b>图纸属性</b></header>
      <label class="field">
        <span>图纸名称</span>
        <input :value="page.name" @change="pageField({ name: valueOf($event).trim() || '未命名原理图' })" />
      </label>
      <label class="field">
        <span>图幅</span>
        <AppSelect :model-value="page.paper" @update:model-value="pageField({ paper: $event as 'A3-landscape' | 'A3-portrait' })">
          <option value="A3-landscape">A3 横向</option>
          <option value="A3-portrait">A3 竖向</option>
        </AppSelect>
      </label>
      <label class="field">
        <span>回写目标线束</span>
        <AppSelect :model-value="page.harnessId" @update:model-value="pageField({ harnessId: String($event) })">
          <option value="">不指定（项目级）</option>
          <option v-for="item in harnesses" :key="item.id" :value="item.id">{{ item.code }} {{ item.name }}</option>
        </AppSelect>
      </label>
      <p class="sub-title">标题栏</p>
      <label class="field">
        <span>图名</span>
        <input :value="page.titleBlock.title" @change="titleField('title', $event)" />
      </label>
      <label class="field">
        <span>图号</span>
        <input :value="page.titleBlock.number" @change="titleField('number', $event)" />
      </label>
      <label class="field">
        <span>版本</span>
        <input :value="page.titleBlock.version" @change="titleField('version', $event)" />
      </label>
      <label class="field">
        <span>设计</span>
        <input :value="page.titleBlock.designer" @change="titleField('designer', $event)" />
      </label>
      <label class="field">
        <span>日期</span>
        <input :value="page.titleBlock.date" @change="titleField('date', $event)" />
      </label>
    </section>

    <section class="panel issues">
      <header class="panel-head">
        <b>结构检查</b>
        <span class="counts">{{ errors.length }} 错 · {{ warnings.length }} 警</span>
      </header>
      <p v-if="!issues.length" class="hint ok">当前图纸结构检查通过。</p>
      <ul v-else>
        <li v-for="(item, index) in issues.slice(0, 30)" :key="index" :class="item.severity">{{ item.message }}</li>
      </ul>
    </section>
  </aside>
</template>

<style scoped>
.ed-right {
  display: flex;
  flex-direction: column;
  width: 256px;
  flex: 0 0 256px;
  min-height: 0;
  overflow-y: auto;
  border-left: 1px solid var(--border, #d6dce6);
  background: var(--panel, #fff);
}
.ed-right.mobile {
  width: 100%;
  flex: 1 1 auto;
  border-left: 0;
}
.panel {
  padding: 11px 12px;
  border-bottom: 1px solid var(--border, #d6dce6);
}
.panel-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
  margin-bottom: 8px;
  font-size: 13px;
}
.meta-line {
  margin: 0 0 8px;
  font-size: 11px;
  line-height: 1.5;
  color: var(--muted, #6b7280);
  word-break: break-all;
}
.field {
  display: flex;
  flex-direction: column;
  gap: 4px;
  margin-bottom: 8px;
  font-size: 11.5px;
  color: var(--muted, #4b5563);
}
.field input,
.pin-row input {
  width: 100%;
  height: 28px;
  padding: 0 7px;
  border: 1px solid var(--border, #d6dce6);
  border-radius: 6px;
  background: #fff;
  color: var(--text, #1f2937);
  font: inherit;
  font-size: 12px;
  box-sizing: border-box;
}
.row {
  display: flex;
  gap: 6px;
  margin-bottom: 8px;
}
.btn {
  flex: 1 1 0;
  height: 28px;
  border: 1px solid var(--border, #d6dce6);
  border-radius: 6px;
  background: #fff;
  color: var(--text, #1f2937);
  font: inherit;
  font-size: 11.5px;
  cursor: pointer;
}
.btn:hover,
.btn.active {
  border-color: var(--accent, #3b6ea5);
  color: var(--accent, #3b6ea5);
}
.btn.wide {
  width: 100%;
  margin-top: 4px;
}
.btn.warn {
  border-color: #e0a43b;
  color: #9a5b03;
}
.danger-btn {
  height: 24px;
  padding: 0 8px;
  border: 1px solid #f1b4b4;
  border-radius: 6px;
  background: #fff5f5;
  color: #b91c1c;
  font: inherit;
  font-size: 11px;
  cursor: pointer;
}
.sub-title {
  margin: 8px 0 6px;
  font-size: 11.5px;
  font-weight: 700;
  color: var(--text, #1f2937);
}
.pin-box {
  padding: 7px;
  border: 1px solid var(--border, #e1e6ee);
  border-radius: 8px;
  background: #f8fafc;
}
.pin-row {
  display: grid;
  grid-template-columns: 52px minmax(0, 1fr);
  align-items: center;
  gap: 6px;
  margin-bottom: 5px;
  font-size: 11px;
  color: var(--muted, #4b5563);
}
.pin-row span {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.pin-row input {
  height: 26px;
}
.hint {
  margin: 0;
  font-size: 11px;
  line-height: 1.5;
  color: var(--muted, #6b7280);
}
.hint.ok {
  color: #2f7d4f;
}
.counts {
  font-size: 10.5px;
  color: var(--muted, #6b7280);
}
.issues ul {
  margin: 0;
  padding: 0;
  list-style: none;
  max-height: 190px;
  overflow-y: auto;
}
.issues li {
  padding: 4px 6px;
  margin-bottom: 4px;
  border-radius: 5px;
  font-size: 11px;
  line-height: 1.45;
}
.issues li.error {
  background: #fef2f2;
  color: #b91c1c;
}
.issues li.warn {
  background: #fff9ed;
  color: #9a5b03;
}
</style>