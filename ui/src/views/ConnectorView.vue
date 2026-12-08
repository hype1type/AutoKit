<script setup lang="ts">
/**
 * 接插件解析：粘一批型号进来，按选定的规则拆段。
 *
 * 每种规则拆出来的字段不一样，所以这里**不做固定列的表**，而是「一条一张卡 +
 * 一排色块」：哪一段没认出来就红在那一块上，不用去比对空单元格。
 * 规则本身全在 core（`carre_core::connector`），这一页只负责显示。
 */
import { computed, onMounted, ref } from 'vue'
import { Delete, MagicStick, Promotion } from '@element-plus/icons-vue'

import { parseConnectors, type ParsedConnector } from '../api/connector'
import { toastError } from '../ui/feedback'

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
const busy = ref(false)

/** 三种结论：端子 / 护套 / 待确认（认不出）。 */
const KINDS: Record<string, { text: string; type: 'success' | 'primary' | 'warning' }> = {
  term: { text: '端子', type: 'success' },
  housing: { text: '护套', type: 'primary' },
  unknown: { text: '待确认', type: 'warning' }
}

const currentRule = computed(() => RULES.find((item) => item.id === rule.value) ?? RULES[0])
const knownCount = computed(() => results.value.filter((item) => item.kind !== 'unknown').length)
const termCount = computed(() => results.value.filter((item) => item.kind === 'term').length)
const housingCount = computed(() => results.value.filter((item) => item.kind === 'housing').length)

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
}

function confidenceType(value: number): 'success' | 'warning' | 'danger' {
  if (value >= 85) return 'success'
  if (value >= 60) return 'warning'
  return 'danger'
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
      <span class="hint">{{ currentRule.hint }}</span>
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
          <el-button type="primary" :icon="Promotion" :loading="busy" @click="run">
            解析
          </el-button>
          <el-button :icon="MagicStick" @click="fillExample">示例</el-button>
          <el-button :icon="Delete" :disabled="!text && !results.length" @click="clear">
            清空
          </el-button>
          <span class="fill" />
          <span class="tip">Ctrl+Enter</span>
        </div>
      </section>

      <section class="pane result-pane">
        <div class="pane-head">
          <span>结果</span>
          <span v-if="results.length" class="tip">
            {{ results.length }} 条 · 认得出 {{ knownCount }} 条（端子 {{ termCount }} · 护套
            {{ housingCount }}）
          </span>
        </div>
        <div v-if="results.length" class="list">
          <article
            v-for="(item, index) in results"
            :key="`${index}-${item.normalized}`"
            class="card"
            :class="{ bad: item.kind === 'unknown' }"
          >
            <header class="card-head">
              <span class="model mono selectable">{{ item.normalized || '（空）' }}</span>
              <el-tag :type="KINDS[item.kind]?.type ?? 'warning'" effect="plain">
                {{ KINDS[item.kind]?.text ?? item.kind }}
              </el-tag>
              <span class="title">{{ item.title }}</span>
              <span class="fill" />
              <el-tag :type="confidenceType(item.confidence)" effect="plain">
                {{ item.confidence }}%
              </el-tag>
            </header>

            <div class="chips">
              <span
                v-for="(segment, at) in item.segments"
                :key="at"
                class="chip"
                :class="{ bad: !segment.ok }"
              >
                <b class="mono">{{ segment.text || '—' }}</b>
                <small>{{ segment.field }}</small>
                <em v-if="segment.meaning">{{ segment.meaning }}</em>
              </span>
            </div>

            <ul v-if="item.notes.length" class="notes">
              <li v-for="(note, at) in item.notes" :key="at">{{ note }}</li>
            </ul>

            <div v-if="item.specKey" class="spec">
              去重键 <span class="mono">{{ item.specKey }}</span>
              <span class="tip">（材质 / 包装 / 镀层 / 标记不同的算同一规格）</span>
            </div>
          </article>
        </div>
        <el-empty
          v-else
          description="还没有结果：左边输入型号，点「解析」或按 Ctrl+Enter"
          :image-size="80"
        />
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

.list {
  flex: 1;
  min-height: 0;
  overflow: auto;
  padding: 8px;
  display: flex;
  flex-direction: column;
  gap: 8px;
}

.card {
  border: 1px solid var(--border);
  border-left: 3px solid var(--accent);
  border-radius: 6px;
  padding: 8px 10px;
  background: var(--card-bg);
}

/* 认不出的：左边一道红，扫一眼就知道哪几条要人工看 */
.card.bad {
  border-left-color: var(--card-warn);
  background: var(--card-bg-warn);
}

.card-head {
  display: flex;
  align-items: center;
  gap: 8px;
  min-width: 0;
}

.model {
  font-size: 15px;
  font-weight: 600;
  color: var(--accent-deep);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
  max-width: 46%;
}

.title {
  font-size: 14px;
  color: var(--muted);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}

.chips {
  display: flex;
  flex-wrap: wrap;
  gap: 6px;
  margin-top: 8px;
}

/* 一段一个块：代号大字在上，字段名与含义在下 ——
   这样「哪一位代表什么」是看出来的，不用去数位置 */
.chip {
  display: flex;
  flex-direction: column;
  align-items: center;
  min-width: 62px;
  padding: 5px 10px;
  border: 1px solid transparent;
  border-radius: 5px;
  background: var(--accent-soft);
}

.chip b {
  font-size: 18px;
  line-height: 1.25;
  color: var(--accent-deep);
}

.chip small {
  font-size: 12px;
  color: var(--muted);
  white-space: nowrap;
}

.chip em {
  font-style: normal;
  font-size: 12px;
  line-height: 1.4;
  color: var(--text);
  text-align: center;
  max-width: 140px;
}

.chip.bad {
  background: var(--card-bg-error);
  border-color: var(--card-error);
}

.chip.bad b,
.chip.bad em {
  color: var(--card-error);
}

.notes {
  margin: 8px 0 0;
  padding-left: 16px;
  font-size: 13px;
  line-height: 1.6;
  color: var(--muted);
}

.spec {
  margin-top: 8px;
  font-size: 12px;
  color: var(--hint-text);
}

.result-pane :deep(.el-empty) {
  flex: 1;
}
</style>
