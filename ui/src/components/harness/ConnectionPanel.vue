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
 *
 * 三块各管一摊：本文件只剩配对表（它就地改的是**本束草稿**），
 * 路径在 `TracePanel`、器件在 `DevicePanel` —— 一块里塞三件事，改一处要读三遍。
 */
import { computed, onMounted, ref, watch } from 'vue'

import {
  harnessCatalog,
  harnessConnections,
  type ConnectorRow,
  type ConnectionsDoc,
  type MateRow,
  type WireRow
} from '../../api/harness'
import { connectorPairs, connectorPurpose, mateOptionLabel, mateTone } from '../../ui/harnessMate'
import { toastError } from '../../ui/feedback'
import DevicePanel from './DevicePanel.vue'
import TracePanel from './TracePanel.vue'

const props = defineProps<{
  harnessId: string
  /** 线束草稿里的接插件（配对件就地改，随线束一起存）。 */
  connectors: ConnectorRow[]
  /** 导线（全路径从这里选起点）。 */
  wires: WireRow[]
  /** 线束存过一次就 +1：接插件可能被改了，索引要重读。 */
  reloadKey?: number
}>()

const emit = defineEmits<{
  dirty: []
  /** 配对摘要：父的标签角标与「完成度」用（判定口径只在这里）。 */
  summary: [{ total: number; open: number }]
}>()

const doc = ref<ConnectionsDoc | null>(null)
const catalog = ref<MateRow[]>([])
const loading = ref(false)
/** 刚改过、还没存的接插件 id：配对状态得等人点保存才是真的。 */
const pending = ref<string[]>([])

const mateOptions = computed(() => catalog.value)
/** 全部接插件的配对关系（按已保存数据算）：器件视角跨线束，必须读全量，不能只留本束。 */
const allPairs = computed(() => connectorPairs(catalog.value))
/** 与本束有关的配对关系（按已保存数据算）：互指只一对，用于本束表头计数。 */
const pairs = computed(() =>
  allPairs.value.filter(
    (pair) => pair.a.harnessId === props.harnessId || pair.b?.harnessId === props.harnessId
  )
)

/**
 * 摘要：几个头、几个「没配上」（未配对 / 单向 / 悬空）。
 *
 * 只报数不判定 —— 状态本身是后端算的，这里只是数一遍。
 */
const summary = computed(() => {
  const rows = doc.value?.mates ?? []
  return {
    total: rows.length,
    open: rows.filter((row) => stateOf(row) !== '已配对').length
  }
})

watch(summary, (value) => emit('summary', value), { immediate: true })

/** 各状态各几个：块头上那句话。 */
const stateCount = computed(() => {
  const rows = doc.value?.mates ?? []
  const oneway = rows.filter((row) => stateOf(row) === '单向').length
  const lost = rows.filter((row) => stateOf(row) === '悬空').length
  const inline = pairs.value.filter((pair) => pair.inline).length
  return { oneway, lost, inline }
})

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

function markDirty(id: string): void {
  if (!pending.value.includes(id)) pending.value = [...pending.value, id]
  emit('dirty')
}

function onMate(row: MateRow, value: string): void {
  const connector = draftOf(row.id)
  if (!connector) return
  connector.mate = value
  markDirty(row.id)
}

function onPinMap(row: MateRow, value: string): void {
  const connector = draftOf(row.id)
  if (!connector) return
  connector.pinMap = value
  markDirty(row.id)
}

/** 用途取草稿里的器件 / 配对件，改完立刻反映；状态仍要等保存后由后端算。 */
function purposeOf(row: MateRow): { key: 'device' | 'inline' | 'open'; label: string } {
  return connectorPurpose(draftOf(row.id) ?? row)
}

/** 改过的行显示「待保存」：后端算的状态是上次存盘时的，现在显示它会骗人。 */
function stateOf(row: MateRow): string {
  return pending.value.includes(row.id) ? '待保存' : row.state
}

/** 状态 → 小胶囊（色点 + 文字）：绿=已配对、黄=单向、红=悬空、灰=没配。 */
function toneOf(row: MateRow): string {
  const state = stateOf(row)
  if (state === '待保存') return 'gray'
  const tone = mateTone(state)
  return tone === 'ok' ? 'ok' : tone === 'warn' ? 'warn' : tone === 'bad' ? 'bad' : 'gray'
}
</script>

<template>
  <div class="link-wrap">
    <section class="blk">
      <div class="blk-head">
        <b>配对与全路径</b>
        <span class="note">状态与中间对接按已保存的数据算：改完配对件 / 孔号映射要先点「保存」</span>
        <span class="fill" />
        <span class="cnt2">
          {{ summary.total }} 个接插件
          <template v-if="pairs.length">· {{ pairs.length }} 对</template>
          <template v-if="stateCount.inline">· {{ stateCount.inline }} 对中间对接</template>
          <template v-if="stateCount.oneway">· {{ stateCount.oneway }} 个单向</template>
          <template v-if="stateCount.lost">· {{ stateCount.lost }} 个悬空</template>
        </span>
        <el-button size="small" text :loading="loading" @click="load">重读</el-button>
      </div>

      <div class="grid-scroll">
        <table class="grid">
        <colgroup>
          <col class="lk-no" /><col class="lk-model" /><col class="lk-role" /><col class="lk-use" />
          <col class="lk-mate" /><col class="lk-map" /><col class="lk-state" />
        </colgroup>
        <thead>
          <tr>
            <th>本束接插件</th>
            <th>型号</th>
            <th>角色</th>
            <th>用途</th>
            <th>配对件（跨线束）</th>
            <th>孔号映射</th>
            <th>状态</th>
          </tr>
        </thead>
        <tbody>
          <tr v-for="row in doc?.mates ?? []" :key="row.key">
            <td class="lk-no mono">{{ row.code || row.id }}</td>
            <td class="lk-model muted">{{ row.model || '—' }}</td>
            <td class="lk-role">{{ row.role || '—' }}</td>
            <td class="lk-use">
              <span class="use" :class="purposeOf(row).key">{{ purposeOf(row).label }}</span>
            </td>
            <td class="lk-mate">
              <el-select
                size="small"
                filterable
                clearable
                placeholder="选配对件（跨线束）"
                :model-value="draftOf(row.id)?.mate ?? row.mate"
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
            </td>
            <td class="lk-map mono">
              <el-input
                size="small"
                :model-value="draftOf(row.id)?.pinMap ?? row.pinMap"
                placeholder="如 1-2,2-1"
                @update:model-value="(value: string | number) => onPinMap(row, String(value ?? ''))"
              />
            </td>
            <td class="lk-state">
              <span class="pill" :class="toneOf(row)">
                <i />{{ stateOf(row) }}
              </span>
            </td>
          </tr>
          <tr v-if="!(doc?.mates.length ?? 0)">
            <td colspan="7" class="empty">这条线束还没有接插件。</td>
          </tr>
        </tbody>
        </table>
      </div>

      <div v-if="doc?.problems.length" class="tip">
        <span class="ic">!</span>
        <span>{{ doc.problems.join('；') }}</span>
      </div>
      <div v-else class="tip calm">
        <span class="ic">·</span>
        <span>
          单向不是错：现实里常常只有一头有数据 —— 全路径追到那里会断，但不挡保存。
          悬空才要管（对方的线束被删了）。
        </span>
      </div>
    </section>

    <div class="link-bottom">
      <TracePanel class="path" :harness-id="harnessId" :connectors="connectors" :wires="wires" />
      <DevicePanel class="dev" :devices="doc?.devices ?? []" :orphans="doc?.orphans ?? []" :pairs="allPairs" />
    </div>
  </div>
</template>

<style scoped>
.link-wrap {
  flex: 1;
  min-height: 0;
  overflow: auto;
  padding: 12px;
  display: flex;
  flex-direction: column;
  gap: 10px;
}

.link-wrap > .blk {
  flex: 0 0 42%;
  min-height: 150px;
}

.blk {
  display: flex;
  flex-direction: column;
  min-height: 0;
  border: 1px solid var(--border);
  border-radius: var(--radius-control);
  background: var(--panel);
  overflow: hidden;
}

/* 配对表单独滚动：表头 sticky，内容多了在卡片内上下滚，不再被卡片 overflow 裁掉 */
.grid-scroll {
  flex: 1;
  min-height: 0;
  overflow: auto;
  -webkit-overflow-scrolling: touch;
  overscroll-behavior: contain;
}

.blk-head {
  flex: 0 0 32px;
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 0 10px;
  background: var(--toolbar-bg);
  border-bottom: 1px solid var(--border);
}

.blk-head b {
  font-size: var(--font-size-sm);
}

.blk-head .note {
  font-size: var(--font-size-xs);
  color: var(--hint-text);
  white-space: nowrap;
}

.blk-head .cnt2 {
  font-size: var(--font-size-xs);
  color: var(--muted);
  white-space: nowrap;
}

.fill {
  flex: 1;
}

/* 配对表：一行一个头，配对件就地选 */
.grid {
  width: 100%;
  /* 固定列合计约 782px + 状态列：窄屏由 .grid-scroll 横向滚动，别把型号 / 映射压没 */
  min-width: 920px;
  border-collapse: separate;
  border-spacing: 0;
  table-layout: fixed;
}

.grid th {
  position: sticky;
  top: 0;
  z-index: 1;
  height: 28px;
  padding: 0 8px;
  background: var(--toolbar-bg);
  border-bottom: 1px solid var(--border);
  font-size: var(--font-size-xs);
  font-weight: var(--font-weight-semibold);
  color: var(--muted);
  text-align: left;
  white-space: nowrap;
}

.grid td {
  height: 30px;
  padding: 1px 8px;
  border-bottom: 1px solid var(--row-hover);
  font-size: var(--font-size-sm);
  vertical-align: middle;
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}

.grid tbody tr:hover td {
  background: var(--row-hover);
}

.grid :deep(.el-select__wrapper) {
  min-height: 24px;
  padding: 0 6px;
  background: transparent;
  box-shadow: none;
}

.grid :deep(.el-select__wrapper:hover) {
  background: var(--row-hover);
}

.grid :deep(.el-input__wrapper) {
  padding: 0 6px;
  background: transparent;
  box-shadow: none;
}

.grid :deep(.el-input__wrapper:hover) {
  background: var(--row-hover);
}

.grid :deep(.el-input__wrapper.is-focus) {
  background: var(--panel);
  box-shadow: 0 0 0 1px var(--accent) inset;
}

.grid :deep(.el-select__wrapper.is-focused) {
  background: var(--panel);
  box-shadow: 0 0 0 1px var(--accent) inset;
}

.lk-no {
  width: 120px;
  font-weight: var(--font-weight-semibold);
}

.lk-model {
  width: 150px;
}

.lk-role {
  width: 70px;
}

.lk-use {
  width: 82px;
}

.use {
  display: inline-block;
  padding: 0 5px;
  border-radius: var(--radius-micro);
  background: var(--row-hover);
  color: var(--muted);
  font-size: var(--font-size-xs);
  line-height: 18px;
}

.use.inline {
  background: var(--sheet-bg);
  color: var(--text);
}

.use.device {
  background: var(--card-bg-ok, var(--row-hover));
  color: var(--card-title-ok, var(--text));
}

.lk-mate {
  width: 210px;
}

.lk-map {
  width: 150px;
  color: var(--muted);
}

.lk-state {
  width: auto;
}

.mono {
  font-family: var(--font-mono);
}

.muted {
  color: var(--muted);
}

/* 状态胶囊：色点 + 文字，颜色由后端算的状态决定 */
.pill {
  display: inline-flex;
  align-items: center;
  gap: 4px;
  height: 18px;
  padding: 0 6px;
  border-radius: var(--radius-micro);
  font-size: var(--font-size-xs);
}

.pill i {
  width: 5px;
  height: 5px;
  border-radius: 50%;
  background: currentColor;
}

.pill.ok {
  background: var(--card-bg-marked);
  color: var(--card-marked);
}

.pill.warn {
  background: var(--card-bg-warn);
  color: var(--card-title-warn);
}

.pill.bad {
  background: var(--card-bg-error);
  color: var(--danger);
}

.pill.gray {
  background: var(--row-hover);
  color: var(--muted);
}

/* 提示条：有问题说问题，没问题也留一句口径（免得别人以为这页没算） */
.tip {
  flex: none;
  display: flex;
  gap: 7px;
  padding: 7px 10px;
  border-top: 1px solid var(--card-bg-warn);
  background: var(--card-bg-warn);
  color: var(--card-title-warn);
  font-size: var(--font-size-sm);
  line-height: 1.6;
}

.tip.calm {
  border-top-color: var(--border);
  background: var(--sheet-bg);
  color: var(--muted);
}

.tip .ic {
  font-weight: var(--font-weight-bold);
}

.link-bottom {
  display: flex;
  flex-direction: row;
  flex: 1 1 0;
  gap: 10px;
  align-items: stretch;
  min-height: 200px;
}

.link-bottom .path {
  flex: 1.35;
  min-width: 0;
  min-height: 0;
}

.link-bottom .dev {
  flex: 1;
  min-width: 0;
  min-height: 0;
}

html.is-android .link-bottom {
  flex-direction: row;
}

html.is-android .link-wrap {
  padding: 8px;
  -webkit-overflow-scrolling: touch;
  overscroll-behavior: contain;
}

/* 安卓窄屏：标题说明允许换行，不能因 blk-head 固定高度 + overflow:hidden 被裁掉 */
html.is-android .blk-head {
  height: auto;
  min-height: 32px;
  flex-wrap: wrap;
  gap: 4px 8px;
  padding: 6px 9px;
}

html.is-android .blk-head .note {
  flex: 1 1 220px;
  white-space: normal;
  line-height: 1.45;
}

html.is-android .blk-head .cnt2 {
  white-space: normal;
}

/* 安卓触屏没有 hover 提示：本束编号 / 型号 / 孔号映射允许换行显示全文 */
html.is-android .grid td.lk-no,
html.is-android .grid td.lk-model,
html.is-android .grid td.lk-map {
  height: auto;
  padding-top: 4px;
  padding-bottom: 4px;
  white-space: normal;
  overflow: visible;
  text-overflow: clip;
  overflow-wrap: anywhere;
  line-height: 1.45;
}

.empty {
  height: auto;
  padding: 14px 8px;
  text-align: center;
  color: var(--muted);
}
</style>
