<script setup lang="ts">
/** 右侧检查器选中态：导线 / 并接点 / 备用孔 / 问题各自展开详情与动作。 */
import { computed } from 'vue'

import type {
  SchematicDoc,
  SchematicIssueRow,
  SchematicLine,
  SchematicPinRow,
  SchematicSpliceBranchRow,
  SchematicSpliceRow
} from '../../api/schematic'
import { useAppStore } from '../../stores/app'
import {
  colorText,
  issuesForPin,
  sizeText,
  wireColor,
  wireLabel,
  type SchematicEditTarget,
  type SchematicSelection
} from '../../ui/schematic'
import type {
  ProjectedLogicalWire,
  ProjectedPinMark,
  SchematicProjection
} from '../../ui/schematicProjection'

const props = defineProps<{
  doc: SchematicDoc
  selection: SchematicSelection
  issues: SchematicIssueRow[]
  projection?: SchematicProjection | null
}>()

const emit = defineEmits<{
  select: [sel: SchematicSelection]
  drill: [connectorId: string]
  navigate: [target: SchematicEditTarget]
}>()

const app = useAppStore()

const wire = computed<SchematicLine | null>(() => {
  const sel = props.selection
  if (sel?.kind !== 'wire') return null
  return props.doc.rows.find((row) => row.wire.id === sel.id) ?? null
})
const wireIssues = computed<SchematicIssueRow[]>(() => {
  const row = wire.value
  if (row === null) return []
  return props.issues.filter(
    (issue) =>
      (issue.targetKind === 'wire' && issue.target === row.wire.id) ||
      (issue.targetKind === 'pin' && issue.target === row.near.no)
  )
})

const splice = computed<SchematicSpliceRow | null>(() => {
  const sel = props.selection
  if (sel?.kind !== 'splice') return null
  const row = props.doc.rows.find((item) => item.farNode?.id === sel.id)
  return row?.farNode ?? null
})
const spliceBranches = computed<SchematicSpliceBranchRow[]>(() => splice.value?.branches ?? [])

const pinView = computed<{ state: 'spare' | 'empty' | 'dangling'; pin: SchematicPinRow; issues: SchematicIssueRow[] } | null>(() => {
  const sel = props.selection
  if (sel?.kind !== 'pin') return null
  const no = sel.pin
  const spare = props.doc.spare.find((pin) => pin.no === no)
  if (spare) return { state: 'spare', pin: spare, issues: issuesForPin(props.issues, no) }
  const empty = props.doc.empty.find((pin) => pin.no === no)
  if (empty) return { state: 'empty', pin: empty, issues: issuesForPin(props.issues, no) }
  const dangling = props.doc.dangling.find((pin) => pin.no === no)
  if (dangling) return { state: 'dangling', pin: dangling, issues: issuesForPin(props.issues, no) }
  return null
})

const selectedPinNo = computed(() => {
  const sel = props.selection
  if (sel?.kind === 'wire') return wire.value?.near.no ?? ''
  if (sel?.kind === 'pin') return pinView.value?.pin.no ?? ''
  return ''
})
const selectedPinMark = computed<ProjectedPinMark | null>(() => {
  const no = selectedPinNo.value
  return no ? props.projection?.pins[no] ?? null : null
})
const selectedLogicalWires = computed<ProjectedLogicalWire[]>(() => {
  const no = selectedPinNo.value
  if (!no || !props.projection) return []
  return props.projection.logicalWires.filter((item) => item.hitPins.includes(no))
})

const ASSOC_KIND: Record<string, string> = {
  port: '器件端口',
  fuse: '保险丝',
  ground: '搭铁',
  logical: '逻辑导线'
}

const issue = computed<SchematicIssueRow | null>(() => {
  const sel = props.selection
  if (sel?.kind !== 'issue') return null
  return props.issues.find((item) => item.id === sel.id) ?? null
})
const issueWire = computed<SchematicLine | null>(() => {
  const current = issue.value
  if (current === null || current.targetKind !== 'wire') return null
  return props.doc.rows.find((row) => row.wire.id === current.target) ?? null
})
const issuePin = computed<SchematicPinRow | null>(() => {
  const current = issue.value
  if (current === null || current.targetKind !== 'pin') return null
  const no = current.target
  return (
    props.doc.dangling.find((pin) => pin.no === no) ??
    props.doc.spare.find((pin) => pin.no === no) ??
    props.doc.empty.find((pin) => pin.no === no) ??
    null
  )
})

const PIN_STATE: Record<string, { badge: string; title: string; desc: string }> = {
  spare: { badge: '预留', title: '备用孔', desc: '预留但不接线：图上画成虚线，线束里不占导线。' },
  empty: { badge: '空置', title: '空置孔', desc: '空置孔要装盲堵防水，图上不接线。' },
  dangling: { badge: '悬空', title: '悬空孔（已用未接线）', desc: '孔位表标了已用，但导线表里没有线接到这个孔。' }
}

function farText(line: SchematicLine): string {
  if (line.farNode) return `并接点 ${line.farNode.label}（${line.farNode.wires} 路）`
  if (line.far.no) return `${line.farCode}.${line.far.no}`
  return line.farCode || '未知对端'
}

function canDrill(connectorId: string): boolean {
  return connectorId !== '' && props.doc.outline.some((item) => item.id === connectorId)
}

function openWire(id: string): void {
  emit('select', { kind: 'wire', id })
}

function openBranch(branch: SchematicSpliceBranchRow): void {
  if (canDrill(branch.connector)) {
    emit('drill', branch.connector)
    return
  }
  if (props.doc.rows.some((row) => row.wire.id === branch.wireId)) {
    openWire(branch.wireId)
  }
}

function branchHint(branch: SchematicSpliceBranchRow): string {
  if (canDrill(branch.connector)) return `查看 ${branch.code}.${branch.pin || '—'}`
  if (branch.connector !== '') return `${branch.code}.${branch.pin || '—'}（对端异常）`
  return branch.pin ? `${branch.code} ${branch.pin}` : branch.code
}

function goEdit(): void {
  emit('navigate', { tab: 'wires', connectorId: props.doc.connector, wireId: wire.value?.wire.id })
}

function goPins(): void {
  emit('navigate', { tab: 'pins', connectorId: props.doc.connector })
}

function issueTargetText(item: SchematicIssueRow): string {
  if (item.targetKind === 'wire') {
    const row = props.doc.rows.find((line) => line.wire.id === item.target)
    return row ? `导线 ${row.wire.no}（${row.wire.id}）` : `导线 ${item.target}`
  }
  if (item.targetKind === 'pin') return `孔位 ${item.target}`
  return '接插件'
}

function openIssue(id: string): void {
  emit('select', { kind: 'issue', id })
}

function handleIssueAction(item: SchematicIssueRow): void {
  if (item.targetKind === 'wire') {
    if (issueWire.value !== null) openWire(issueWire.value.wire.id)
    else emit('navigate', { tab: 'wires', connectorId: props.doc.connector, wireId: item.target })
    return
  }
  if (item.targetKind === 'pin') {
    if (issuePin.value !== null) emit('select', { kind: 'pin', pin: issuePin.value.no })
    else goPins()
    return
  }
  emit('navigate', { tab: 'connectors', connectorId: props.doc.connector })
}
</script>

<template>
  <div class="insp-detail">
    <!-- 导线 -->
    <template v-if="wire">
      <div class="detail-head">
        <div class="detail-heading">
          <span class="type-badge wire">导线</span>
          <span class="detail-title">{{ wire.wire.no }}</span>
        </div>
        <button class="close-btn" type="button" title="返回接插件概览" aria-label="关闭详情" @click="emit('select', null)">×</button>
      </div>
      <div class="detail-sub">{{ wireLabel(wire.wire) }} mm² 级 · {{ colorText(wire.wire.color, wire.wire.color2) }}</div>

      <div class="insp-section">
        <div class="section-title">导线参数</div>
        <div class="kv-grid">
          <div class="kv-label">线号</div>
          <div class="kv-value mono">{{ wire.wire.no }}</div>
          <div class="kv-label">线径</div>
          <div class="kv-value">{{ sizeText(wire.wire.size) }}{{ wire.wire.size === null ? '（未填）' : ' mm²' }}</div>
          <div class="kv-label">颜色</div>
          <div class="kv-value color-cell">
            <span class="color-dot" :style="{ background: wireColor(wire.wire.color, app.dark) }" />
            <span>{{ colorText(wire.wire.color, wire.wire.color2) }}</span>
            <template v-if="wire.wire.color2">
              <span class="color-dot small" :style="{ background: wireColor(wire.wire.color2, app.dark) }" />
              <span class="muted">条色</span>
            </template>
          </div>
          <div class="kv-label">长度</div>
          <div class="kv-value">
            <template v-if="wire.wire.lengthMm !== null && wire.wire.lengthMm !== undefined">
              {{ wire.wire.lengthMm }} mm
              <span class="muted">（{{ wire.wire.lengthSrc || '未填来源' }}）</span>
            </template>
            <span v-else class="muted">未填</span>
          </div>
          <div class="kv-label">线组</div>
          <div class="kv-value">
            <template v-if="wire.wire.group">
              {{ wire.wire.group }} · {{ wire.wire.groupName || '未填名称' }}
              <div class="sub-line">{{ wire.wire.groupKind || '未填类型' }}<template v-if="wire.wire.groupPitchMm"> · 节距 {{ wire.wire.groupPitchMm }} mm</template><template v-if="wire.wire.groupShield"> · 屏蔽 {{ wire.wire.groupShield }}</template></div>
            </template>
            <span v-else class="muted">不分组</span>
          </div>
          <div class="kv-label">备注</div>
          <div class="kv-value">{{ wire.wire.remark || '—' }}</div>
        </div>
      </div>

      <div class="insp-section">
        <div class="section-title">连接关系</div>
        <div class="endpoint-box">
          <div class="endpoint-row">
            <span class="end-tag near">本端</span>
            <div>
              <div class="end-title">{{ doc.code }}.{{ wire.near.no }} · {{ wire.near.signal || '无端子代号' }}</div>
              <div class="end-sub">{{ wire.near.desc || '—' }}</div>
            </div>
          </div>
          <div class="arrow-line">→</div>
          <div class="endpoint-row">
            <span class="end-tag far">对端</span>
            <div>
              <div class="end-title">{{ farText(wire) }}</div>
              <div class="end-sub">{{ wire.farNode ? '汇流点，点击查看全部分支' : wire.far.signal || wire.far.desc || '—' }}</div>
            </div>
          </div>
        </div>
        <div class="btn-row">
          <button v-if="wire.farNode" class="btn" type="button" @click="emit('select', { kind: 'splice', id: wire.farNode.id })">
            查看并接点全部分支
          </button>
          <button v-else-if="canDrill(wire.farConnector)" class="btn" type="button" @click="emit('drill', wire.farConnector)">
            下钻对端 {{ wire.farCode }}
          </button>
        </div>
      </div>

      <div v-if="selectedPinMark || selectedLogicalWires.length > 0" class="insp-section">
        <div class="section-title">逻辑关联 <span class="count">{{ selectedPinMark?.associations.length ?? 0 }}</span></div>
        <div v-if="selectedPinMark" class="logic-list">
          <div v-for="(assoc, i) in selectedPinMark.associations" :key="`${assoc.kind}:${i}`" class="logic-item">
            <span class="logic-kind" :class="{ warn: assoc.dangling }">{{ ASSOC_KIND[assoc.kind] || assoc.kind }}</span>
            <span class="logic-body">
              <span class="logic-label">{{ assoc.label }}</span>
              <span class="logic-detail">{{ assoc.detail }}</span>
            </span>
          </div>
        </div>
        <div v-for="lw in selectedLogicalWires" :key="lw.wireId" class="logic-path-card">
          <div class="logic-path-head">
            <span class="logic-label">{{ lw.code }}</span>
            <span class="logic-path-status" :class="lw.status">{{ lw.summary }}</span>
          </div>
          <div class="logic-path-endpoints">{{ lw.endpoints }}</div>
          <div v-if="lw.steps.length > 0" class="logic-path-steps">
            <span v-for="(step, si) in lw.steps" :key="`${lw.wireId}:${si}`" class="logic-step" :class="step.kind">{{ step.label }}</span>
          </div>
          <ul v-if="lw.notes.length > 0" class="logic-path-notes">
            <li v-for="(note, ni) in lw.notes" :key="`${lw.wireId}:n:${ni}`">{{ note }}</li>
          </ul>
        </div>
      </div>

      <div v-if="wireIssues.length > 0" class="insp-section">
        <div class="section-title">相关校核 <span class="count bad">{{ wireIssues.length }}</span></div>
        <div class="issue-list">
          <button v-for="item in wireIssues" :key="item.id" class="issue-item" type="button" @click="openIssue(item.id)">
            <span class="sev-dot" :class="item.severity === 'error' ? 'error' : 'warn'" />
            <span class="issue-body">
              <span class="issue-title">{{ item.title }}</span>
              <span class="issue-target">{{ item.detail }}</span>
            </span>
          </button>
        </div>
      </div>

      <div class="insp-actions sticky">
        <button class="btn primary" type="button" @click="goEdit">去导线修改</button>
      </div>
    </template>

    <!-- 并接点 -->
    <template v-else-if="splice">
      <div class="detail-head">
        <div class="detail-heading">
          <span class="type-badge splice">并接点</span>
          <span class="detail-title">{{ splice.label }}</span>
        </div>
        <button class="close-btn" type="button" title="返回接插件概览" aria-label="关闭详情" @click="emit('select', null)">×</button>
      </div>
      <div class="detail-sub">{{ splice.wires }} 路汇流 · 内部 id {{ splice.id }}</div>

      <div class="insp-section">
        <div class="section-title">全部分支 <span class="count">{{ spliceBranches.length }}</span></div>
        <div v-if="spliceBranches.length === 0" class="empty-box">这个并接点没有可识别的分支</div>
        <div v-else class="branch-list">
          <button
            v-for="branch in spliceBranches"
            :key="`${branch.connector}:${branch.pin}:${branch.wireId}`"
            class="branch-item"
            type="button"
            @click="openBranch(branch)"
          >
            <span class="branch-wire">{{ branch.wire }}</span>
            <span class="branch-target">
              <span class="branch-code">{{ branch.code }}{{ branch.pin ? `.${branch.pin}` : '' }}</span>
              <span class="branch-hint">{{ branchHint(branch) }}</span>
            </span>
            <span class="chev">›</span>
          </button>
        </div>
      </div>
    </template>

    <!-- 备用 / 空置 / 悬空孔 -->
    <template v-else-if="pinView">
      <div class="detail-head">
        <div class="detail-heading">
          <span class="type-badge" :class="pinView.state">{{ PIN_STATE[pinView.state].badge }}</span>
          <span class="detail-title">{{ doc.code }}.{{ pinView.pin.no }}</span>
        </div>
        <button class="close-btn" type="button" title="返回接插件概览" aria-label="关闭详情" @click="emit('select', null)">×</button>
      </div>
      <div class="detail-sub">{{ PIN_STATE[pinView.state].title }}</div>
      <div class="tip-box" :class="pinView.state">{{ PIN_STATE[pinView.state].desc }}</div>

      <div class="insp-section">
        <div class="section-title">孔位信息</div>
        <div class="kv-grid">
          <div class="kv-label">孔号</div>
          <div class="kv-value mono">{{ pinView.pin.no }}</div>
          <div class="kv-label">端子代号</div>
          <div class="kv-value">{{ pinView.pin.signal || '—' }}</div>
          <div class="kv-label">描述</div>
          <div class="kv-value">{{ pinView.pin.desc || '—' }}</div>
          <div class="kv-label">类型</div>
          <div class="kv-value">{{ pinView.pin.kind || '未填' }}</div>
          <div class="kv-label">线径要求</div>
          <div class="kv-value">
            {{ pinView.pin.wireReq !== null && pinView.pin.wireReq !== undefined ? `${sizeText(pinView.pin.wireReq)} mm²` : '未要求' }}
          </div>
        </div>
      </div>

      <div v-if="selectedPinMark || selectedLogicalWires.length > 0" class="insp-section">
        <div class="section-title">逻辑关联 <span class="count">{{ selectedPinMark?.associations.length ?? 0 }}</span></div>
        <div v-if="selectedPinMark" class="logic-list">
          <div v-for="(assoc, i) in selectedPinMark.associations" :key="`${assoc.kind}:${i}`" class="logic-item">
            <span class="logic-kind" :class="{ warn: assoc.dangling }">{{ ASSOC_KIND[assoc.kind] || assoc.kind }}</span>
            <span class="logic-body">
              <span class="logic-label">{{ assoc.label }}</span>
              <span class="logic-detail">{{ assoc.detail }}</span>
            </span>
          </div>
        </div>
        <div v-for="lw in selectedLogicalWires" :key="lw.wireId" class="logic-path-card">
          <div class="logic-path-head">
            <span class="logic-label">{{ lw.code }}</span>
            <span class="logic-path-status" :class="lw.status">{{ lw.summary }}</span>
          </div>
          <div class="logic-path-endpoints">{{ lw.endpoints }}</div>
          <div v-if="lw.steps.length > 0" class="logic-path-steps">
            <span v-for="(step, si) in lw.steps" :key="`${lw.wireId}:${si}`" class="logic-step" :class="step.kind">{{ step.label }}</span>
          </div>
          <ul v-if="lw.notes.length > 0" class="logic-path-notes">
            <li v-for="(note, ni) in lw.notes" :key="`${lw.wireId}:n:${ni}`">{{ note }}</li>
          </ul>
        </div>
      </div>

      <div v-if="pinView.issues.length > 0" class="insp-section">
        <div class="section-title">相关校核 <span class="count bad">{{ pinView.issues.length }}</span></div>
        <div class="issue-list">
          <button v-for="item in pinView.issues" :key="item.id" class="issue-item" type="button" @click="openIssue(item.id)">
            <span class="sev-dot" :class="item.severity === 'error' ? 'error' : 'warn'" />
            <span class="issue-body">
              <span class="issue-title">{{ item.title }}</span>
              <span class="issue-target">{{ item.detail }}</span>
            </span>
          </button>
        </div>
      </div>

      <div class="insp-actions sticky">
        <button class="btn primary" type="button" @click="goPins">去孔位表修改</button>
      </div>
    </template>

    <!-- 单条校核问题 -->
    <template v-else-if="issue">
      <div class="detail-head">
        <div class="detail-heading">
          <span class="type-badge" :class="issue.severity === 'error' ? 'error' : 'warn'">
            {{ issue.severity === 'error' ? '错误' : '警告' }}
          </span>
          <span class="detail-title">{{ issue.title }}</span>
        </div>
        <button class="close-btn" type="button" title="返回接插件概览" aria-label="关闭详情" @click="emit('select', null)">×</button>
      </div>
      <div class="detail-sub">定位：{{ issueTargetText(issue) }}</div>
      <div class="tip-box" :class="issue.severity === 'error' ? 'dangling' : 'spare'">{{ issue.detail }}</div>
      <div class="insp-section">
        <div class="kv-grid">
          <div class="kv-label">问题 id</div>
          <div class="kv-value mono">{{ issue.id }}</div>
          <div class="kv-label">定位对象</div>
          <div class="kv-value mono">{{ issue.targetKind }} / {{ issue.target }}</div>
        </div>
      </div>
      <div class="insp-actions sticky">
        <button v-if="issueWire" class="btn" type="button" @click="openWire(issueWire.wire.id)">查看导线 {{ issueWire.wire.no }}</button>
        <button v-if="issuePin" class="btn" type="button" @click="emit('select', { kind: 'pin', pin: issuePin.no })">查看孔位 {{ issuePin.no }}</button>
        <button class="btn primary" type="button" @click="handleIssueAction(issue)">
          {{ issue.targetKind === 'pin' ? '去孔位表修改' : issue.targetKind === 'wire' ? '去导线修改' : '去接插件属性' }}
        </button>
      </div>
    </template>

    <div v-else class="empty-box">这个对象已不在当前回路图中（数据可能刚刷新）</div>
  </div>
</template>