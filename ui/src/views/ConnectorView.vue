<script setup lang="ts">
/**
 * 接插件解析：粘一批型号进来，按选定的规则拆段。
 *
 * 结果区是「一条一行 + 点开看分段」（见 docs/connector-ui.html 的方案 A）：
 * 结论一行一条、一屏看得全，分段收进展开区。为什么不做固定列的表 —— 端子和护套的段
 * 完全不一样长（11 段 vs 7 段，字段名也不同），排成列必然是空的比有的多。
 *
 * 规则本身全在 core（`carre_core::connector`），这一页只负责显示。
 */
import { computed, onMounted, ref } from 'vue'
import { Delete, MagicStick, Promotion } from '@element-plus/icons-vue'

import { parseConnectors, type ParsedConnector } from '../api/connector'
import ConnectorTable from '../components/connector/ConnectorTable.vue'
import { toastError } from '../ui/feedback'
import {
  CONNECTOR_FILTERS,
  connectorRowsOf,
  countsOf,
  matchesFilter,
  summaryOf,
  type ConnectorFilter
} from '../ui/connectorTable'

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

/** 筛选标签；计数走同一个 `counts`，`all` 是兜底。 */
const FILTER_LABELS: Record<ConnectorFilter, string> = {
  all: '全部',
  unknown: '待确认',
  term: '端子',
  housing: '护套'
}

const rule = ref('auto')
const text = ref(EXAMPLE)
const results = ref<ParsedConnector[]>([])
const filter = ref<ConnectorFilter>('all')
const busy = ref(false)

const currentRule = computed(() => RULES.find((item) => item.id === rule.value) ?? RULES[0])

/** 整批算一次行，筛选只过滤 —— 徽标计数必须按整批算，不能跟着筛选变。 */
const rows = computed(() => connectorRowsOf(results.value))
const counts = computed(() => countsOf(rows.value))
const visible = computed(() => rows.value.filter((row) => matchesFilter(row, filter.value)))
const summary = computed(() => summaryOf(counts.value))

async function run() {
  if (busy.value) return
  busy.value = true
  try {
    results.value = await parseConnectors(text.value, rule.value)
  } catch (err) {
    results.value = []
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
  void run()
}

function clear() {
  text.value = ''
  results.value = []
  filter.value = 'all'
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
      <span class="fill" />
      <!-- 规则说明收进一问号：它是「这套规则是什么」的一次性说明，常驻占右半边工具栏
           不值。后端也不再把这句塞进每条结果的 notes（一条型号一条理由就够） -->
      <el-tooltip :content="currentRule.hint" placement="bottom-end" :show-after="200">
        <span class="rule-help" tabindex="0" aria-label="规则说明">?</span>
      </el-tooltip>
    </div>

    <div class="body">
      <section class="pane input-pane">
        <div class="pane-head">
          <span>型号</span>
          <span class="tip">一行一条，可直接从 Excel 粘贴</span>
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
          <span class="tip">Ctrl+Enter</span>
        </div>
      </section>

      <section class="pane result-pane">
        <div class="pane-head result-head">
          <span>结果</span>
          <el-radio-group v-model="filter" size="small">
            <el-radio-button v-for="id in CONNECTOR_FILTERS" :key="id" :value="id">
              {{ FILTER_LABELS[id] }}<span class="fbadge" :class="{ zero: counts[id] === 0 }">{{ counts[id] }}</span>
            </el-radio-button>
          </el-radio-group>
          <span class="fill" />
          <span v-if="results.length" class="tip">{{ summary }}</span>
        </div>

        <ConnectorTable :rows="visible" :has-batch="results.length > 0" />
      </section>
    </div>
  </div>
</template>

<style scoped>
.view {
  flex: 1;
  min-height: 0;
  display: flex;
  flex-direction: column;
}

.toolbar {
  display: flex;
  align-items: center;
  gap: 10px;
  padding: 6px 8px;
  border-bottom: 1px solid var(--border);
  background: var(--toolbar-bg);
}

.hint {
  font-size: 12px;
  color: var(--muted);
}

.pending {
  color: var(--hint-text);
  margin-left: 2px;
}

.rule-help {
  width: 18px;
  height: 18px;
  flex: none;
  border: 1px solid var(--border);
  border-radius: 50%;
  color: var(--muted);
  font-size: 11px;
  line-height: 16px;
  text-align: center;
  cursor: help;
}

.rule-help:hover {
  border-color: var(--accent);
  color: var(--accent-deep);
}

.fill {
  flex: 1;
}

.body {
  flex: 1;
  min-height: 0;
  display: flex;
  gap: 8px;
  padding: 8px;
}

.pane {
  display: flex;
  flex-direction: column;
  min-height: 0;
  background: var(--panel);
  border: 1px solid var(--border);
  border-radius: 6px;
  overflow: hidden;
}

.input-pane {
  width: 360px;
  flex: none;
}

.result-pane {
  flex: 1;
  min-width: 0;
}

.pane-head {
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 6px 10px;
  border-bottom: 1px solid var(--border);
  font-size: 12px;
  font-weight: 600;
  color: var(--text);
  background: var(--toolbar-bg);
}

/* 筛选按钮不许换行（挤成两行会顶掉结果区的第一行） */
.result-head :deep(.el-radio-group) {
  flex-wrap: nowrap;
  flex: none;
}

.result-head :deep(.el-radio-button__inner) {
  padding: 4px 9px;
}

/* 计数徽标：0 的淡显但位置不动，免得按钮左右跳（与解析页同一套） */
.fbadge {
  margin-left: 5px;
  padding: 0 4px;
  border-radius: 7px;
  background: var(--accent-soft);
  color: var(--accent-deep);
  font-size: 10px;
  line-height: 14px;
  font-variant-numeric: tabular-nums;
}

.fbadge.zero {
  opacity: 0.45;
}

:deep(.el-radio-button.is-active) .fbadge {
  background: var(--color-on-accent-soft);
  color: var(--color-text-on-accent);
  opacity: 1;
}

.pane-foot {
  display: flex;
  align-items: center;
  gap: 6px;
  padding: 6px 8px;
  border-top: 1px solid var(--border);
}

.tip {
  font-size: 12px;
  font-weight: 400;
  color: var(--muted);
}

.input {
  flex: 1;
  min-height: 0;
  padding: 6px;
}

.input :deep(.el-textarea__inner) {
  height: 100%;
  font-family: var(--font-mono);
  font-size: 14px;
  line-height: 1.8;
  border: none;
  box-shadow: none;
  background: var(--sheet-bg);
}
</style>
