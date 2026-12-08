<script setup lang="ts">
/**
 * 连接分区：配对关系 + 全路径 + 器件视角。
 *
 * 这一页回答的是**图纸上最费时间的那两个问题**：
 * 1. 「这两个插头对不对得上」—— 配对关系，以及哪里只填了一头；
 * 2. 「这根线最后通到哪儿」—— 穿导线、穿配对件的全路径（存储里没有这个答案，
 *    得一条条追，`docs/harness-model.md` §2.4）。
 *
 * 还有一件顺手的事：「这台用电器有哪几个接插件」—— 器件是跨线束的，只有站在
 * 全部线束上才看得全（§2.2）。
 *
 * **配对件的值不是接插件 id**，是 `线束id/接插件id`：接插件 id 只在一条线束里唯一，
 * 每条都从 `c-0001` 开始（`ui/src/ui/harnessMate.ts` 上面那段注释说得更细）。
 */
import { computed, onMounted, ref, watch } from 'vue'
import { Search } from '@element-plus/icons-vue'

import {
  harnessCatalog,
  harnessConnections,
  harnessImpact,
  harnessTrace,
  removeDevice,
  type ConnectorRow,
  type ConnectionsDoc,
  type MateRow,
  type TraceDoc,
  type WireRow
} from '../../api/harness'
import { hopText, hopVia, mateOptionLabel, mateText, mateTone, traceSummary } from '../../ui/harnessMate'
import { confirmAction, toastError, toastOk } from '../../ui/feedback'
import { impactMessage, needsImpactConfirm } from '../../ui/harnessImpact'

const props = defineProps<{
  harnessId: string
  /** 线束草稿里的接插件（配对件就地改，随线束一起存）。 */
  connectors: ConnectorRow[]
  /** 导线（全路径从这里选起点）。 */
  wires: WireRow[]
  /** 线束存过一次就 +1：接插件可能被改了，索引要重读。 */
  reloadKey?: number
}>()

const emit = defineEmits<{ dirty: [] }>()

const doc = ref<ConnectionsDoc | null>(null)
const catalog = ref<MateRow[]>([])
const loading = ref(false)
/** 刚改过、还没存的接插件 id：配对状态得等人点保存才是真的。 */
const pending = ref<string[]>([])

const wireIndex = ref<number | null>(null)
const trace = ref<TraceDoc | null>(null)
const tracing = ref(false)

const mateOptions = computed(() => catalog.value)

const wireOptions = computed(() =>
  props.wires.map((wire, index) => {
    const no = wire.no.trim() || `（第 ${index + 1} 根，还没编号）`
    const from = `${codeOf(wire.fromConnector)} ${wire.fromPin}`
    const to = `${codeOf(wire.toConnector)} ${wire.toPin}`
    return { value: index, label: `${no}　${from} → ${to}` }
  })
)

function codeOf(connectorId: string): string {
  const found = props.connectors.find((item) => item.id === connectorId)
  return found?.code || connectorId || '（未选）'
}

/**
 * 删一个器件。
 *
 * 器件是跨线束的：删之前必须看到**别的线束**也挂着它 —— 只扫本束会删得毫无感觉，
 * 另一条线束的连接页却多出一堆「没挂器件」。删的是 `devices.json` 里那条，
 * 接插件的 `器件` 字段不动（留着才能看出「原来挂的是谁」）。
 */
async function removeDeviceRow(device: { id: string; tag: string; name: string }): Promise<void> {
  const name = device.tag || device.name || device.id
  const impact = await harnessImpact('device', device.id).catch(() => null)
  const warned = needsImpactConfirm(impact)
  const message = warned ? impactMessage(impact!, '删除器件') : `删除器件「${name}」？`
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
    await removeDevice(device.id)
    await load()
    toastOk('已删除器件')
  } catch (err) {
    toastError(err, '删除器件')
  }
}

async function load(): Promise<void> {
  if (!props.harnessId) {
    doc.value = null
    return
  }
  loading.value = true
  try {
    const [rows, connections] = await Promise.all([
      harnessCatalog(),
      harnessConnections(props.harnessId)
    ])
    catalog.value = rows
    doc.value = connections
    trace.value = null
    wireIndex.value = null
    pending.value = []
  } catch (err) {
    doc.value = null
    toastError(err, '读配对')
  } finally {
    loading.value = false
  }
}

onMounted(load)
watch(() => [props.harnessId, props.reloadKey], load)

/** 草稿里的接插件（配对件改的是它）。 */
function draftOf(id: string): ConnectorRow | undefined {
  return props.connectors.find((item) => item.id === id)
}

function onMate(row: MateRow, value: string): void {
  const connector = draftOf(row.id)
  if (!connector) return
  connector.mate = value
  if (!pending.value.includes(row.id)) pending.value = [...pending.value, row.id]
  emit('dirty')
}

/** 改过的行显示「待保存」：后端算的状态是上次存盘时的，现在显示它会骗人。 */
function stateOf(row: MateRow): string {
  return pending.value.includes(row.id) ? '待保存' : row.state
}

async function runTrace(): Promise<void> {
  const index = wireIndex.value
  if (index === null) return
  const wire = props.wires[index]
  if (!wire) return
  tracing.value = true
  try {
    trace.value = await harnessTrace(props.harnessId, wire.fromConnector, wire.fromPin)
  } catch (err) {
    trace.value = null
    toastError(err, '追全路径')
  } finally {
    tracing.value = false
  }
}
</script>

<template>
  <div class="pane">
    <div class="head">
      <span class="title">配对与全路径</span>
      <span class="note">按已保存的数据算：改完配对件要先点「保存」</span>
      <span class="fill" />
      <el-button size="small" :loading="loading" @click="load">重读</el-button>
    </div>

    <ul v-if="doc?.problems.length" class="problems">
      <li v-for="(text, index) in doc.problems" :key="index">{{ text }}</li>
    </ul>

    <div class="body">
      <section class="block">
        <div class="block-head">
          <span>本束接插件</span>
          <span class="count">{{ doc?.mates.length ?? 0 }} 个</span>
        </div>
        <div class="rows scroll">
          <div v-for="row in doc?.mates ?? []" :key="row.key" class="row">
            <div class="line">
              <span class="mono code">{{ row.code || row.id }}</span>
              <span class="role">{{ row.role || '（没设角色）' }}</span>
              <span class="fill" />
              <span class="state" :class="mateTone(stateOf(row))">{{ stateOf(row) }}</span>
            </div>
            <div class="line">
              <el-select
                size="small"
                filterable
                clearable
                placeholder="选配对件（跨线束）"
                :model-value="row.mate"
                @update:model-value="(value: string) => onMate(row, value ?? '')"
              >
                <el-option
                  v-for="option in mateOptions"
                  :key="option.key"
                  :label="mateOptionLabel(option)"
                  :value="option.key"
                  :disabled="option.key === row.key"
                />
              </el-select>
              <span class="fill" />
              <span class="mate-text">{{ mateText(row) }}</span>
            </div>
          </div>
          <p v-if="!doc?.mates.length" class="hint">这条线束还没有接插件。</p>
        </div>
      </section>

      <section class="block">
        <div class="block-head">
          <span>全路径</span>
          <span class="count">穿导线 + 配对件</span>
        </div>
        <div class="trace-head">
          <el-select v-model="wireIndex" size="small" filterable placeholder="选一根导线当起点">
            <el-option
              v-for="option in wireOptions"
              :key="option.value"
              :label="option.label"
              :value="option.value"
            />
          </el-select>
          <el-button
            size="small"
            :icon="Search"
            :loading="tracing"
            :disabled="wireIndex === null"
            @click="runTrace"
          >
            追
          </el-button>
        </div>

        <p v-if="trace" class="summary">{{ traceSummary(trace) }}</p>

        <ol v-if="trace?.hops.length" class="hops scroll">
          <li v-for="(hop, index) in trace.hops" :key="index">
            <span class="mono">{{ hop.harness }} · {{ hopText(hop) }}</span>
            <span class="via">{{ hopVia(hop) }}</span>
          </li>
        </ol>

        <ul v-if="trace?.notes.length" class="notes">
          <li v-for="(text, index) in trace.notes" :key="index">{{ text }}</li>
        </ul>

        <p v-if="!trace" class="hint">
          选一根导线再点「追」：路径会一路穿到别的线束去，断在哪儿就写在下面。
        </p>
      </section>

      <section class="block">
        <div class="block-head">
          <span>器件视角</span>
          <span class="count">跨线束</span>
        </div>
        <div class="rows scroll">
          <div v-for="device in doc?.devices ?? []" :key="device.id" class="device">
            <div class="line">
              <span class="mono">{{ device.tag || device.id }}</span>
              <span>{{ device.name }}</span>
              <span class="fill" />
              <span class="count">{{ device.connectors.length }} 接插件</span>
              <el-button link type="danger" size="small" @click="removeDeviceRow(device)">
                删除
              </el-button>
            </div>
            <ul class="conns">
              <li v-for="item in device.connectors" :key="item.key">
                <span class="mono">{{ item.code || item.id }}</span>
                <span class="hint-inline">{{ item.harnessCode }}</span>
              </li>
              <li v-if="!device.connectors.length" class="hint-inline">
                这个器件还没有挂接插件
              </li>
            </ul>
          </div>
          <div v-if="doc?.orphans.length" class="device">
            <div class="line">
              <span>没挂器件的接插件</span>
              <span class="fill" />
              <span class="count">{{ doc.orphans.length }} 个</span>
            </div>
            <ul class="conns">
              <li v-for="item in doc.orphans" :key="item.key">
                <span class="mono">{{ item.code || item.id }}</span>
                <span class="hint-inline">{{ item.harnessCode }}</span>
              </li>
            </ul>
          </div>
          <p v-if="!(doc?.devices.length ?? 0) && !(doc?.orphans.length ?? 0)" class="hint">
            还没有器件。器件是全局的（一个 ECU 的 A/B/C 三个插头可能分属三条线束）。
          </p>
        </div>
      </section>
    </div>
  </div>
</template>

<style scoped>
.pane {
  height: 100%;
  min-height: 0;
  display: flex;
  flex-direction: column;
  gap: 6px;
  padding-top: 4px;
}

.head {
  display: flex;
  align-items: center;
  gap: 8px;
  font-size: 12px;
}

.title {
  color: var(--text);
  font-weight: 600;
}

.note,
.count,
.hint-inline {
  color: var(--hint-text);
  font-size: 11px;
}

.fill {
  flex: 1;
}

.problems {
  margin: 0;
  padding: 6px 10px;
  list-style: none;
  font-size: 12px;
  line-height: 1.7;
  color: var(--card-error);
  background: var(--card-bg-warn);
  border: 1px solid var(--card-error);
  border-radius: var(--radius-sm);
}

.body {
  flex: 1;
  min-height: 0;
  display: grid;
  grid-template-columns: 1fr 1fr;
  grid-template-rows: 1fr 1fr;
  gap: 8px;
}

.block {
  display: flex;
  flex-direction: column;
  gap: 6px;
  min-height: 0;
  padding: 8px 10px;
  border: 1px solid var(--border);
  border-radius: var(--radius-sm);
}

.block:first-child {
  grid-row: span 2;
}

.block-head {
  display: flex;
  align-items: center;
  gap: 6px;
  font-size: 12px;
  color: var(--text);
}

.rows,
.hops {
  flex: 1;
  min-height: 0;
  overflow: auto;
}

.row {
  padding: 6px 0;
  border-bottom: 1px solid var(--border);
}

.line {
  display: flex;
  align-items: center;
  gap: 6px;
  font-size: 12px;
}

.row .line + .line {
  margin-top: 4px;
}

.mono {
  font-family: var(--font-mono);
}

.code {
  color: var(--text);
}

.role,
.mate-text {
  font-size: 11px;
  color: var(--muted);
}

.state {
  font-size: 11px;
  padding: 1px 6px;
  border-radius: 8px;
  border: 1px solid currentColor;
}

.state.ok {
  color: var(--accent);
}

.state.warn {
  color: var(--card-warn, #b8860b);
}

.state.bad {
  color: var(--card-error);
}

.state.muted {
  color: var(--hint-text);
}

.trace-head {
  display: flex;
  gap: 6px;
}

.trace-head :deep(.el-select) {
  flex: 1;
  min-width: 0;
}

.summary {
  margin: 0;
  font-size: 11px;
  color: var(--muted);
}

.hops {
  margin: 0;
  padding-left: 18px;
  font-size: 12px;
  line-height: 1.9;
}

.hops li {
  display: flex;
  gap: 8px;
}

.via {
  color: var(--hint-text);
  font-size: 11px;
}

.notes {
  margin: 0;
  padding-left: 18px;
  font-size: 11px;
  line-height: 1.7;
  color: var(--card-error);
}

.device + .device {
  border-top: 1px solid var(--border);
  margin-top: 6px;
  padding-top: 6px;
}

.conns {
  margin: 4px 0 0;
  padding-left: 16px;
  font-size: 11px;
  line-height: 1.7;
  color: var(--muted);
}

.conns li {
  display: flex;
  gap: 6px;
}

.hint {
  margin: 0;
  font-size: 11px;
  line-height: 1.8;
  color: var(--hint-text);
}
</style>
