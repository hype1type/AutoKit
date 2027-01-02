<script setup lang="ts">
/**
 * 规则中心：编号规则预览 + 电气规则检查（ERC）问题中心。
 *
 * 两项都只读当前项目数据：
 * - 编号规则由后端 `harness_numbering_preview` 统一算（与真正新建同一套 core 规则）；
 * - ERC 复用线束图同一份 `checkHarness`，这里只负责跨线束汇总、规则 ID 与修复提示展示。
 */
import { computed, onMounted, ref } from 'vue'
import { Refresh, Search } from '@element-plus/icons-vue'

import {
  harnessNumberingPreview,
  harnessPower,
  harnessTree,
  harnessWires,
  listHarness,
  loadHarness,
  powerCalc,
  type HarnessRow,
  type NumberingPreviewRow
} from '../api/harness'
import { listConnectorParts } from '../api/connectorLibrary'
import { useAppStore } from '../stores/app'
import { checkHarness } from '../ui/harnessCheck'
import {
  buildErcEntries,
  buildPowerErcEntries,
  filterErcEntries,
  summarizeErc,
  type ErcEntry
} from '../ui/ruleCenter'
import { toastError } from '../ui/feedback'

/** 这些规则已由 core `power_calc` 统一算，单束结果里跳过，避免同一问题报两遍。 */
const CORE_POWER_OWNED = new Set([
  'pin-terminal-amp',
  'pin-wire-amp',
  'gnd-crowded',
  'gnd-unset'
])

const app = useAppStore()

const loading = ref(false)
const ercError = ref('')
const ercNotice = ref('')
const numberingError = ref('')
const numbering = ref<NumberingPreviewRow | null>(null)
const entries = ref<ErcEntry[]>([])
const harnessOptions = ref<HarnessRow[]>([])
const scannedHarnesses = ref(0)

const keyword = ref('')
const level = ref<'' | 'error' | 'warn'>('')
const family = ref<'' | 'electrical' | 'manufacturing'>('')
const harnessFilter = ref('')

const summary = computed(() => summarizeErc(entries.value))
const visibleEntries = computed(() =>
  filterErcEntries(entries.value, {
    keyword: keyword.value,
    level: level.value,
    family: family.value,
    harnessId: harnessFilter.value
  })
)

const KIND_LABELS: Record<string, string> = {
  source: '电源',
  fuse: '保险丝',
  fuseBox: '配电盒',
  ground: '接地',
  relay: '继电器',
  switch: '开关',
  motor: '电机',
  lamp: '灯具',
  horn: '喇叭',
  heater: '加热器',
  valve: '电磁阀',
  sensor: '传感器',
  module: '模块',
  diode: '二极管',
  load: '负载'
}

function kindLabel(kind: string): string {
  return KIND_LABELS[kind] ?? kind
}

function severityText(entry: ErcEntry): string {
  return entry.issue.level === 'error' ? '错误' : '提醒'
}

function familyText(entry: ErcEntry): string {
  return entry.issue.family === 'electrical' ? '电气' : '工艺'
}

function locatorText(entry: ErcEntry): string {
  if (entry.power) return '打开电源分配'
  if (entry.issue.rule.startsWith('branch-')) return '定位到走向'
  if (entry.issue.rule.startsWith('wire-')) return '定位到导线'
  return '打开线束'
}

function openEntry(entry: ErcEntry): void {
  if (entry.power) {
    const issue = entry.power
    // 有保险丝 / 接地点对象时直接落到编辑页对应行；否则回核算页。
    if (issue.fuseId) {
      void app.requestNav({ tool: 'power', powerTab: 'fuse', fuseId: issue.fuseId })
      return
    }
    if (issue.groundId) {
      void app.requestNav({ tool: 'power', powerTab: 'ground', groundId: issue.groundId })
      return
    }
    if (issue.wireId && issue.harnessId) {
      void app.requestNav({
        tool: 'wires',
        harnessId: issue.harnessId,
        tab: 'wires',
        wireId: issue.wireId
      })
      return
    }
    if (issue.harnessId) {
      void app.requestNav({
        tool: 'harness',
        harnessId: issue.harnessId,
        connector: issue.connectorId,
        pinNo: issue.pin,
        calcIssueKey: issue.key
      })
      return
    }
    void app.requestNav({ tool: 'power', powerTab: 'calc', calcIssueKey: issue.key })
    return
  }
  if (entry.issue.rule.startsWith('branch-')) {
    void app.requestNav({ tool: 'nodes', harnessId: entry.harnessId, tab: 'route' })
    return
  }
  if (entry.issue.rule.startsWith('wire-')) {
    void app.requestNav({
      tool: 'wires',
      harnessId: entry.harnessId,
      tab: 'wires',
      wireId: entry.issue.wires?.[0] ?? ''
    })
    return
  }
  void app.requestNav({
    tool: 'harness',
    harnessId: entry.harnessId,
    connector: entry.issue.connectors[0] ?? ''
  })
}

async function loadNumbering(): Promise<void> {
  numberingError.value = ''
  try {
    numbering.value = await harnessNumberingPreview()
  } catch (err) {
    numbering.value = null
    numberingError.value = String(err)
  }
}

async function loadErc(): Promise<void> {
  ercError.value = ''
  ercNotice.value = ''
  const rows = await listHarness()
  harnessOptions.value = rows
  const notices: string[] = []
  const [terminals, power, calc] = await Promise.all([
    listConnectorParts('', '端子').catch(() => null),
    harnessPower().catch(() => null),
    powerCalc().catch(() => null)
  ])
  if (!terminals) {
    notices.push('端子库没读到：端子压接 / 额定电流相关规则这次没有检查')
  }
  if (!power) {
    notices.push('电源分配数据没读到：保险丝与搭铁点容量相关规则这次没有检查')
  }
  if (!calc) {
    notices.push('电源核算没读到：过载 / 余量 / 馈电总通道相关规则这次没有检查')
  }
  if (calc?.unreadable.length) {
    notices.push(`电源核算少读了线束：${calc.unreadable.join('；')}`)
  }
  ercNotice.value = notices.join('；')
  const grounds = power?.grounds.map((item) => ({ ...item.ground })) ?? []
  const fuses = power?.fuses.map((item) => ({ ...item.fuse })) ?? []
  const failures: string[] = []
  const scanned: {
    id: string
    code: string
    name: string
    connectors: { id: string; code: string }[]
    issues: ReturnType<typeof checkHarness>
  }[] = []
  const results = await Promise.all(
    rows.map(async (row) => {
      try {
        const [doc, wireDoc, tree] = await Promise.all([
          loadHarness(row.id),
          harnessWires(row.id),
          harnessTree(row.id)
        ])
        const issues = checkHarness({
          connectors: doc.connectors,
          pins: doc.pins,
          wires: wireDoc.wires,
          splices: wireDoc.splices,
          tree,
          terminals: terminals ?? [],
          grounds,
          fuses
        }).filter((issue) => !CORE_POWER_OWNED.has(issue.rule))
        return {
          id: doc.id,
          code: doc.code.trim() || row.code,
          name: doc.name.trim() || row.name,
          connectors: doc.connectors,
          issues
        }
      } catch (err) {
        failures.push(`${row.code || row.id}：${String(err)}`)
        return null
      }
    })
  )
  for (const item of results) {
    if (item) scanned.push(item)
  }
  scannedHarnesses.value = scanned.length
  const harnessEntries = buildErcEntries(scanned)
  const powerEntries = calc ? buildPowerErcEntries(calc, rows) : []
  entries.value = [...harnessEntries, ...powerEntries].sort((a, b) => {
    if (a.issue.level !== b.issue.level) return a.issue.level === 'error' ? -1 : 1
    if (a.harnessCode !== b.harnessCode) return a.harnessCode.localeCompare(b.harnessCode)
    return a.ruleId.localeCompare(b.ruleId)
  })
  if (failures.length) ercError.value = `有 ${failures.length} 条线束没读全：${failures.join('；')}`
}

async function refresh(): Promise<void> {
  if (loading.value) return
  loading.value = true
  try {
    await Promise.all([loadNumbering(), loadErc()])
  } catch (err) {
    ercError.value = String(err)
    toastError(err, '读取规则中心')
  } finally {
    loading.value = false
  }
}

onMounted(() => {
  void refresh()
})
</script>

<template>
  <div class="rule-center">
    <header class="head">
      <div>
        <h2>规则中心</h2>
        <p>编号规则预览与电气规则检查（ERC）问题中心 · 只读当前项目全部线束</p>
      </div>
      <el-button size="small" :icon="Refresh" :loading="loading" @click="refresh">重新检查</el-button>
    </header>

    <div class="layout">
      <section class="card numbering">
        <div class="card-head">
          <b>编号规则预览</b>
          <span>下一号与新建时一致</span>
        </div>
        <p v-if="numberingError" class="banner bad">{{ numberingError }}</p>
        <template v-else-if="numbering">
          <div class="sub-title">接插件 / 导线</div>
          <div v-if="!numbering.harnesses.length" class="empty">当前项目还没有线束</div>
          <div v-else class="num-list">
            <div v-for="row in numbering.harnesses" :key="row.harnessId" class="num-row">
              <div class="num-harness">
                <b>{{ row.harnessCode }}</b>
                <span>{{ row.harnessName }}</span>
              </div>
              <div class="num-pair">
                <span class="num-label">接插件下一号</span>
                <code class="num-value">{{ row.nextConnectorCode }}</code>
                <span class="num-hint">现有 {{ row.connectorCount }} 个</span>
              </div>
              <div class="num-pair">
                <span class="num-label">导线下一号</span>
                <code class="num-value">{{ row.nextWireNo }}</code>
                <span class="num-hint">现有 {{ row.wireCount }} 根</span>
              </div>
            </div>
          </div>

          <div class="sub-title">器件位号（按功能类型）</div>
          <div class="tag-grid">
            <div v-for="row in numbering.devices" :key="row.kind" class="tag-cell">
              <span class="tag-kind">{{ kindLabel(row.kind) }}</span>
              <code class="num-value">{{ row.nextTag }}</code>
              <span class="num-hint">前缀 {{ row.prefix }} · 已有 {{ row.existingCount }}</span>
            </div>
          </div>

          <div class="sub-title">规则说明</div>
          <ul class="rule-notes">
            <li>接插件编号：<code>&lt;线束代号&gt;&lt;两位序号&gt;</code>，取现有最大序号 +1（兼容旧 <code>.C03</code> 写法）。</li>
            <li>导线线号：<code>W0001</code> 四位流水，取现有最大线号 +1；留空保存时自动补号。</li>
            <li>器件位号：功能类型字母前缀 + 项目内最大流水号 +1（如 BT / FU / G / K / ECU）。</li>
          </ul>
          <p v-for="(note, idx) in numbering.notes" :key="idx" class="note">{{ note }}</p>
        </template>
        <div v-else class="empty">正在读取编号规则…</div>
      </section>

      <section class="card erc">
        <div class="card-head">
          <b>ERC 问题中心</b>
          <span>已检查 {{ scannedHarnesses }} / {{ harnessOptions.length }} 条线束</span>
        </div>

        <div class="summary-row">
          <span class="pill">共 {{ summary.total }}</span>
          <span class="pill bad">错误 {{ summary.errors }}</span>
          <span class="pill warn">提醒 {{ summary.warnings }}</span>
          <span class="pill">电气 {{ summary.electrical }}</span>
          <span class="pill">工艺 {{ summary.manufacturing }}</span>
        </div>

        <div class="filters">
          <el-input
            v-model="keyword"
            size="small"
            clearable
            :prefix-icon="Search"
            placeholder="搜索规则 / 线束 / 对象 / 描述"
            class="filter-key"
          />
          <el-select v-model="harnessFilter" size="small" clearable placeholder="全部线束" class="filter-select">
            <el-option v-for="row in harnessOptions" :key="row.id" :label="`${row.code} ${row.name}`" :value="row.id" />
          </el-select>
          <el-select v-model="level" size="small" clearable placeholder="全部级别" class="filter-select">
            <el-option label="错误" value="error" />
            <el-option label="提醒" value="warn" />
          </el-select>
          <el-select v-model="family" size="small" clearable placeholder="全部类型" class="filter-select">
            <el-option label="电气" value="electrical" />
            <el-option label="工艺" value="manufacturing" />
          </el-select>
        </div>

        <p v-if="ercError" class="banner bad">{{ ercError }}</p>
        <p v-if="ercNotice" class="banner notice">{{ ercNotice }}</p>

        <div v-if="loading && !entries.length" class="empty">正在逐束检查…</div>
        <div v-else-if="!visibleEntries.length" class="empty">
          {{ entries.length ? '当前筛选条件下没有问题' : '没有发现问题：当前项目的电气规则检查全部通过' }}
        </div>
        <div v-else class="issue-list">
          <article v-for="entry in visibleEntries" :key="entry.key" class="issue" :class="entry.issue.level">
            <div class="issue-top">
              <span class="rule-id">{{ entry.ruleId }}</span>
              <span class="rule-label">{{ entry.ruleLabel }}</span>
              <span class="badge level" :class="entry.issue.level">{{ severityText(entry) }}</span>
              <span class="badge family">{{ familyText(entry) }}</span>
              <span class="harness-badge">{{ entry.harnessCode }} · {{ entry.harnessName }}</span>
              <span class="fill" />
              <button type="button" class="locate" @click="openEntry(entry)">{{ locatorText(entry) }}</button>
            </div>
            <div class="issue-title">{{ entry.issue.title }}</div>
            <p class="issue-detail">{{ entry.issue.detail }}</p>
            <div class="objects">
              <span class="obj-label">对象</span>
              <span v-for="obj in entry.objects" :key="obj" class="obj">{{ obj }}</span>
            </div>
            <div class="fix"><b>修复提示：</b>{{ entry.fix }}</div>
          </article>
        </div>
      </section>
    </div>
  </div>
</template>

<style scoped>
.rule-center {
  flex: 1;
  min-height: 0;
  display: flex;
  flex-direction: column;
  padding: 12px;
  gap: 10px;
  background: var(--bg);
  overflow: auto;
}

.head {
  display: flex;
  align-items: flex-start;
  justify-content: space-between;
  gap: 12px;
}

.head h2 {
  margin: 0;
  font-size: var(--font-size-lg, 16px);
  color: var(--text);
}

.head p {
  margin: 3px 0 0;
  font-size: var(--font-size-xs);
  color: var(--hint-text, var(--muted));
}

.layout {
  display: grid;
  grid-template-columns: minmax(280px, 340px) minmax(0, 1fr);
  gap: 10px;
  min-height: 0;
  align-items: start;
}

.card {
  padding: 12px;
  border: 1px solid var(--border);
  border-radius: var(--radius-panel);
  background: var(--panel);
}

.card-head {
  display: flex;
  align-items: baseline;
  gap: 8px;
  margin-bottom: 10px;
}

.card-head b {
  font-size: var(--font-size-md);
  color: var(--text);
}

.card-head span {
  font-size: var(--font-size-2xs);
  color: var(--hint-text, var(--muted));
}

.sub-title {
  margin: 12px 0 6px;
  font-size: var(--font-size-2xs);
  font-weight: 650;
  color: var(--hint-text, var(--muted));
  letter-spacing: 0.4px;
}

.sub-title:first-of-type {
  margin-top: 0;
}

.num-list {
  display: flex;
  flex-direction: column;
  gap: 6px;
}

.num-row {
  padding: 8px;
  border: 1px solid var(--border);
  border-radius: var(--radius-control);
  background: var(--panel-2);
  display: flex;
  flex-direction: column;
  gap: 6px;
}

.num-harness {
  display: flex;
  align-items: baseline;
  gap: 6px;
  min-width: 0;
}

.num-harness b {
  font-family: var(--font-mono);
  font-size: var(--font-size-xs);
  color: var(--text);
}

.num-harness span {
  font-size: var(--font-size-2xs);
  color: var(--hint-text, var(--muted));
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.num-pair {
  display: flex;
  align-items: baseline;
  gap: 6px;
}

.num-label {
  font-size: var(--font-size-2xs);
  color: var(--muted);
  width: 82px;
  flex: none;
}

.num-value {
  font-family: var(--font-mono);
  font-size: var(--font-size-sm);
  font-weight: 650;
  color: var(--accent-deep, var(--accent));
}

.num-hint {
  font-size: var(--font-size-2xs);
  color: var(--hint-text, var(--muted));
  margin-left: auto;
  white-space: nowrap;
}

.tag-grid {
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  gap: 5px;
}

.tag-cell {
  display: grid;
  grid-template-columns: minmax(0, 1fr) auto;
  gap: 1px 6px;
  padding: 5px 7px;
  border: 1px solid var(--border);
  border-radius: var(--radius-control);
  background: var(--panel-2);
}

.tag-kind {
  font-size: var(--font-size-2xs);
  color: var(--muted);
}

.tag-cell .num-value {
  font-size: var(--font-size-xs);
  text-align: right;
}

.tag-cell .num-hint {
  grid-column: 1 / -1;
  margin-left: 0;
  font-size: 10px;
}

.rule-notes {
  margin: 0;
  padding-left: 16px;
  display: flex;
  flex-direction: column;
  gap: 4px;
  font-size: var(--font-size-2xs);
  line-height: 1.55;
  color: var(--muted);
}

.rule-notes code,
.fix code {
  font-family: var(--font-mono);
  color: var(--text);
}

.note {
  margin: 6px 0 0;
  font-size: var(--font-size-2xs);
  color: var(--hint-text, var(--muted));
}

.summary-row {
  display: flex;
  flex-wrap: wrap;
  gap: 5px;
  margin-bottom: 8px;
}

.pill {
  padding: 2px 7px;
  border-radius: var(--radius-pill);
  border: 1px solid var(--border);
  background: var(--panel-2);
  font-size: var(--font-size-2xs);
  color: var(--muted);
}

.pill.bad {
  color: var(--card-warn);
  border-color: color-mix(in srgb, var(--card-warn) 40%, var(--border));
}

.pill.warn {
  color: var(--card-warn);
}

.filters {
  display: flex;
  flex-wrap: wrap;
  gap: 6px;
  margin-bottom: 8px;
}

.filter-key {
  flex: 1 1 200px;
  min-width: 0;
}

.filter-select {
  width: 118px;
}

.banner {
  margin: 0 0 8px;
  padding: 7px 9px;
  border-radius: var(--radius-control);
  font-size: var(--font-size-xs);
  line-height: 1.5;
}

.banner.bad {
  border: 1px solid color-mix(in srgb, var(--card-warn) 45%, var(--border));
  background: color-mix(in srgb, var(--card-warn) 8%, var(--panel));
  color: var(--card-warn);
}

.banner.notice {
  border: 1px solid color-mix(in srgb, var(--accent) 35%, var(--border));
  background: color-mix(in srgb, var(--accent-soft) 35%, var(--panel));
  color: var(--text);
}

.empty {
  padding: 18px 10px;
  border: 1px dashed var(--border);
  border-radius: var(--radius-control);
  text-align: center;
  font-size: var(--font-size-xs);
  line-height: 1.6;
  color: var(--hint-text, var(--muted));
}

.issue-list {
  display: flex;
  flex-direction: column;
  gap: 8px;
}

.issue {
  padding: 9px 10px;
  border: 1px solid var(--border);
  border-left: 3px solid var(--border-strong, var(--line-strong));
  border-radius: var(--radius-control);
  background: var(--panel-2);
}

.issue.error {
  border-left-color: var(--card-warn);
}

.issue-top {
  display: flex;
  align-items: center;
  flex-wrap: wrap;
  gap: 5px;
}

.rule-id {
  font-family: var(--font-mono);
  font-size: var(--font-size-2xs);
  font-weight: 650;
  color: var(--accent-deep, var(--accent));
}

.rule-label {
  font-size: var(--font-size-xs);
  font-weight: 650;
  color: var(--text);
}

.badge {
  padding: 1px 5px;
  border-radius: var(--radius-micro);
  font-size: 10px;
  font-weight: 650;
}

.badge.level.error {
  background: color-mix(in srgb, var(--card-warn) 16%, transparent);
  color: var(--card-warn);
}

.badge.level.warn {
  background: var(--accent-soft);
  color: var(--accent-deep, var(--accent));
}

.badge.family {
  background: var(--panel);
  border: 1px solid var(--border);
  color: var(--muted);
}

.harness-badge {
  font-size: var(--font-size-2xs);
  color: var(--hint-text, var(--muted));
}

.fill {
  flex: 1;
}

.locate {
  height: 24px;
  padding: 0 8px;
  border: 1px solid var(--border);
  border-radius: var(--radius-control);
  background: var(--panel);
  color: var(--muted);
  font: inherit;
  font-size: var(--font-size-2xs);
  cursor: pointer;
  white-space: nowrap;
}

.locate:hover {
  border-color: var(--accent-border, var(--border-strong, var(--line-strong)));
  color: var(--text);
}

.issue-title {
  margin-top: 5px;
  font-size: var(--font-size-sm);
  font-weight: 650;
  line-height: 1.45;
  color: var(--text);
}

.issue-detail {
  margin: 4px 0 0;
  font-size: var(--font-size-xs);
  line-height: 1.6;
  color: var(--muted);
}

.objects {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 4px;
  margin-top: 6px;
}

.obj-label {
  font-size: var(--font-size-2xs);
  color: var(--hint-text, var(--muted));
}

.obj {
  padding: 1px 6px;
  border: 1px solid var(--border);
  border-radius: var(--radius-micro);
  background: var(--panel);
  font-family: var(--font-mono);
  font-size: var(--font-size-2xs);
  color: var(--text);
}

.fix {
  margin-top: 6px;
  padding: 5px 7px;
  border-radius: var(--radius-control);
  background: color-mix(in srgb, var(--accent-soft) 28%, var(--panel));
  font-size: var(--font-size-xs);
  line-height: 1.55;
  color: var(--text);
}

.fix b {
  color: var(--accent-deep, var(--accent));
}

@media (max-width: 900px) {
  .layout {
    grid-template-columns: minmax(0, 1fr);
  }

  .rule-center {
    padding: 10px 8px;
  }

  .filter-select {
    flex: 1 1 110px;
    width: auto;
  }
}
</style>
