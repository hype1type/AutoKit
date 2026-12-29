<script setup lang="ts">
/**
 * 接插件解析（方案 B「三栏工作台」）：粘一批型号进来，按选定的规则拆段。
 *
 * 三栏布局（与端子查询页同一套视觉语言）：
 *  - 左栏：型号输入框 + 解析 / 示例 / 清空；
 *  - 中栏（`ConnectorList`）：搜索 + 类型筛选 + 一行一条的型号清单；
 *  - 右栏（`ConnectorDetail`）：选中型号的检查器 —— 属性 2×2、分段明细竖排对齐、
 *    备注与去重键。点中栏一条，右栏跟着换。
 *
 * 为什么把「分段铺在行里折叠」换成检查器：端子和护套的段完全不一样长（11 段 vs 7 段），
 * 行里只能截断，展开后碎片块也没法竖着比对「哪一位没对上」；固定列的表又必然是空的比
 * 有的多。三栏让清单保持一屏看全、细节在右边竖排看全，两边各干各的。
 *
 * 规则本身全在 core（`carre_core::connector`），这一页只负责显示。
 */
import { computed, onMounted, ref } from 'vue'
import { Delete, MagicStick, Promotion } from '@element-plus/icons-vue'

import { copyText } from '../api/clipboard'
import { parseConnectors, type ParsedConnector } from '../api/connector'
import ConnectorList from '../components/connector/ConnectorList.vue'
import ConnectorDetail from '../components/connector/ConnectorDetail.vue'
import { toastError, toastOk } from '../ui/feedback'
import { isAndroidClient } from '../ui/platform'
import {
  connectorRowsOf,
  countsOf,
  matchesFilter,
  matchesQuery,
  summaryOf,
  type ConnectorFilter
} from '../ui/connectorTable'

const androidClient = isAndroidClient()

interface RuleOption {
  id: string
  label: string
  hint: string
  /** 还没做的规则：能选（占位），但结果里会明说没实现。 */
  pending?: boolean
}

const RULES: RuleOption[] = [
  { id: 'auto', label: '自动', hint: '按顺序试所有规则，第一个认出来的用它（现在只有 DJ）' },
  {
    id: 'dj',
    label: 'DJ',
    hint: 'DJ 两套编号：端子（分类 2/4/6/8）与护套（3/7），按 DJ 后面第一位自动分派'
  },
  { id: 'amp', label: 'AMP', hint: 'TE / AMP 料号（还没做：料号本身不带语义，要按图纸查）', pending: true },
  { id: 'other', label: '其他', hint: '其他厂商（还没做：先原样存着，等确定是哪一家再补）', pending: true }
]

const EXAMPLE = [
  'DJ621—E6.3B/BS2—H', // 端子：片形插座，6.3 片宽，黄铜 · 链式 · 镀锡
  'DJ621-E6.3B', // 端子：省略材质段（注 1 的原型件）
  'DJ7021-1.5-11', // 护套：2 孔、1.5 mm、插头
  'DJ7011-6.3-21', // 护套：1 孔、6.3 mm、插座
  'DJD704-1.8-11' // 护套：灯用、4 孔、1.8 mm、插头
].join('\n')

const rule = ref('auto')
const text = ref(EXAMPLE)
const results = ref<ParsedConnector[]>([])
const filter = ref<ConnectorFilter>('all')
const query = ref('')
/** 中栏选中的行 key；空串 / 不在可见行里时回落到第一条（见 `current`）。 */
const selected = ref('')
const busy = ref(false)

const currentRule = computed(() => RULES.find((item) => item.id === rule.value) ?? RULES[0])
const lineCount = computed(() => text.value.split(/\r?\n/).filter((line) => line.trim().length > 0).length)

/** 整批算一次行，筛选只过滤 —— 徽标计数必须按整批算，不能跟着筛选变。 */
const rows = computed(() => connectorRowsOf(results.value))
const counts = computed(() => countsOf(rows.value))
const visibleRows = computed(() =>
  rows.value.filter((row) => matchesFilter(row, filter.value) && matchesQuery(row, query.value))
)
const summary = computed(() => summaryOf(counts.value))
/** 检查器看的那一条：选中的被筛掉了就自动跳到第一条，右栏不留空。 */
const current = computed(
  () => visibleRows.value.find((row) => row.key === selected.value) ?? visibleRows.value[0] ?? null
)

async function run() {
  if (busy.value) return
  busy.value = true
  try {
    results.value = await parseConnectors(text.value, rule.value)
    selected.value = ''
  } catch (err) {
    results.value = []
    selected.value = ''
    toastError(err, '解析失败')
  } finally {
    busy.value = false
  }
}

/** 换规则立刻重算：同一批型号换套规则比，正是这一页的用法。 */
function switchRule() {
  if (results.value.length) void run()
}

function fillExample() {
  text.value = EXAMPLE
  filter.value = 'all'
  query.value = ''
  selected.value = ''
  void run()
}

function clear() {
  text.value = ''
  results.value = []
  filter.value = 'all'
  query.value = ''
  selected.value = ''
}

function onFilter(value: ConnectorFilter) {
  filter.value = value
  selected.value = ''
}

function onQuery(value: string) {
  query.value = value
  selected.value = ''
}

/** 重置筛选：搜索词和类型一起清（中栏空状态那颗按钮）。 */
function resetFilters() {
  filter.value = 'all'
  query.value = ''
  selected.value = ''
}

function pick(key: string) {
  selected.value = key
}

async function copy(payload: string, label: string) {
  if (!payload) return
  try {
    await copyText(payload)
    toastOk(`已复制${label} ${payload}`)
  } catch (err) {
    toastError(err, '复制失败')
  }
}

onMounted(() => void run())
</script>

<template>
  <div class="view">
    <div class="toolbar">
      <span class="hint">规则</span>
      <el-radio-group v-model="rule" size="small" @change="switchRule">
        <el-radio-button v-for="item in RULES" :key="item.id" :value="item.id">
          {{ item.label }}
          <span v-if="item.pending" class="pending">·</span>
        </el-radio-button>
      </el-radio-group>
      <!-- 规则说明收进一问号：它是「这套规则是什么」的一次性说明，常驻占右半边工具栏
           不值。后端也不再把这句塞进每条结果的 notes（一条型号一条理由就够） -->
      <el-tooltip :content="currentRule.hint" placement="bottom-end" :show-after="200">
        <span class="rule-help" tabindex="0" aria-label="规则说明">?</span>
      </el-tooltip>
      <span class="fill" />
      <span v-if="results.length" class="rule-sum">{{ summary }}</span>
    </div>

    <div class="body">
      <section class="pane input-pane">
        <div class="pane-head">
          <span>型号</span>
          <span class="tip">一行一条，可直接从 Excel 粘贴</span>
          <span class="fill" />
          <span class="tip">{{ lineCount }} 行</span>
        </div>
        <el-input
          v-model="text"
          class="input mono"
          type="textarea"
          resize="none"
          spellcheck="false"
          placeholder="DJ621—E6.3B/BS2—H"
          @keydown.ctrl.enter="run"
        />
        <div class="pane-foot">
          <el-button type="primary" :icon="Promotion" :loading="busy" @click="run">解析</el-button>
          <el-button :icon="MagicStick" @click="fillExample">示例</el-button>
          <el-button :icon="Delete" :disabled="!text && !results.length" @click="clear">清空</el-button>
          <span class="fill" />
          <span v-if="!androidClient" class="tip">Ctrl+Enter</span>
        </div>
      </section>

      <ConnectorList
        :rows="visibleRows"
        :total="rows.length"
        :has-batch="results.length > 0"
        :filter="filter"
        :counts="counts"
        :query="query"
        :active-key="current?.key ?? ''"
        @update:filter="onFilter"
        @update:query="onQuery"
        @pick="pick"
        @reset="resetFilters"
      />

      <ConnectorDetail :row="current" @copy="copy" />
    </div>
  </div>
</template>

<style scoped>
.view {
  flex: 1;
  min-height: 0;
  display: flex;
  flex-direction: column;
  background: var(--color-bg);
}

.toolbar {
  flex: none;
  display: flex;
  align-items: center;
  gap: 9px;
  min-height: 42px;
  padding: 6px 12px;
  border-bottom: 1px solid var(--color-border);
  background: var(--color-toolbar);
}

.hint {
  font-size: var(--font-size-sm);
  color: var(--color-text-muted);
  white-space: nowrap;
}

.pending {
  color: var(--hint-text);
  margin-left: 2px;
}

.rule-help {
  width: 18px;
  height: 18px;
  flex: none;
  border: 1px solid var(--color-border);
  border-radius: 50%;
  color: var(--color-text-muted);
  font-size: var(--font-size-xs);
  line-height: 16px;
  text-align: center;
  cursor: help;
}

.rule-help:hover {
  border-color: var(--color-accent);
  color: var(--color-accent-soft-fg);
}

.rule-sum {
  font-size: var(--font-size-sm);
  color: var(--color-text-muted);
  white-space: nowrap;
  font-variant-numeric: tabular-nums;
}

.fill {
  flex: 1;
}

.body {
  flex: 1;
  min-height: 0;
  display: flex;
  gap: 10px;
  padding: 10px;
}

.pane {
  display: flex;
  flex-direction: column;
  min-height: 0;
  background: var(--color-surface);
  border: 1px solid var(--color-border);
  border-radius: var(--radius-panel);
  box-shadow: var(--shadow-sm);
  overflow: hidden;
}

.input-pane {
  width: 300px;
  flex: none;
}

.pane-head {
  flex: none;
  display: flex;
  align-items: center;
  gap: 8px;
  min-height: 38px;
  padding: 6px 10px;
  border-bottom: 1px solid var(--color-border-subtle);
  font-size: var(--font-size-sm);
  font-weight: var(--font-weight-bold);
  color: var(--color-text);
  background: var(--color-surface-subtle);
}

.pane-head .tip {
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.pane-foot {
  flex: none;
  display: flex;
  align-items: center;
  gap: 6px;
  padding: 7px 9px;
  border-top: 1px solid var(--color-border-subtle);
  background: var(--color-surface-subtle);
}

.tip {
  font-size: var(--font-size-xs);
  font-weight: var(--font-weight-normal);
  color: var(--color-text-muted);
  white-space: nowrap;
}

.input {
  flex: 1;
  min-height: 0;
  padding: 6px;
}

.input :deep(.el-textarea__inner) {
  height: 100%;
  font-family: var(--font-mono);
  font-size: var(--font-size-md);
  line-height: 1.85;
  border: none;
  box-shadow: none;
  background: var(--color-surface);
}

@media (max-width: 1180px) {
  .input-pane {
    width: 260px;
  }
}
</style>