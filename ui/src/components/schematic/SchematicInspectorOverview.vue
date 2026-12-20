<script setup lang="ts">
/** 右侧检查器默认态：接插件概览、健康度、问题、并接点、线组、导线清单。 */
import { computed } from 'vue'

import type { SchematicDoc, SchematicIssueRow, SchematicSpliceRow } from '../../api/schematic'
import { useAppStore } from '../../stores/app'
import {
  roleInfo,
  wireColor,
  wireLabel,
  type SchematicEditTarget,
  type SchematicSelection,
  type SchematicSummary
} from '../../ui/schematic'

const props = defineProps<{
  doc: SchematicDoc
  issues: SchematicIssueRow[]
  summary: SchematicSummary
}>()

const emit = defineEmits<{
  select: [sel: SchematicSelection]
  navigate: [target: SchematicEditTarget]
}>()

const app = useAppStore()

const role = computed(() => roleInfo(props.doc.role))
const meta = computed(() => [
  { label: '编号', value: props.doc.code || '—' },
  { label: '名称', value: props.doc.name || '未填' },
  { label: '型号', value: props.doc.model || '—', mono: true },
  { label: '角色', value: `${role.value.gender}（${role.value.role}）` },
  { label: '器件', value: props.doc.device || '未挂载' },
  { label: '配对件', value: props.doc.mate || '未填' },
  { label: '内部 id', value: props.doc.connector, mono: true },
  { label: '孔数', value: `${props.doc.cavities}（已用 ${props.doc.cavities - (props.doc.empty?.length ?? 0) - (props.doc.spare?.length ?? 0)}）` }
])

const splices = computed(() => {
  const map = new Map<string, { node: SchematicSpliceRow; count: number }>()
  for (const row of props.doc.rows) {
    const node = row.farNode
    if (!node) continue
    const entry = map.get(node.id) ?? { node, count: 0 }
    entry.count += 1
    map.set(node.id, entry)
  }
  return Array.from(map.values())
})

const groups = computed(() => {
  const map = new Map<string, { code: string; name: string; kind: string; pitch: number | null; shield: string; count: number }>()
  for (const row of props.doc.rows) {
    const w = row.wire
    if (!w.group) continue
    const entry = map.get(w.group) ?? {
      code: w.group,
      name: w.groupName ?? '',
      kind: w.groupKind ?? '',
      pitch: w.groupPitchMm ?? null,
      shield: w.groupShield ?? '',
      count: 0
    }
    entry.count += 1
    map.set(w.group, entry)
  }
  return Array.from(map.values())
})

function issueTargetText(issue: SchematicIssueRow): string {
  if (issue.targetKind === 'wire') {
    const row = props.doc.rows.find((item) => item.wire.id === issue.target)
    return row ? `导线 ${row.wire.no}` : '导线'
  }
  if (issue.targetKind === 'pin') return `孔位 ${issue.target}`
  return '接插件'
}

function openIssue(issue: SchematicIssueRow): void {
  emit('select', { kind: 'issue', id: issue.id })
}
</script>

<template>
  <div class="insp-overview">
    <div class="insp-head">
      <div class="insp-kicker">接插件概览</div>
      <div class="insp-title">{{ doc.code || '未编号' }} · {{ doc.name || doc.model || '未填名称' }}</div>
      <div class="insp-sub">{{ doc.model || '未填型号' }}</div>
    </div>

    <div class="insp-actions">
      <button class="btn primary" type="button" @click="emit('navigate', { tab: 'connectors', connectorId: doc.connector })">
        去接插件属性
      </button>
    </div>

    <div class="health-grid">
      <button class="health-card" type="button" @click="emit('navigate', { tab: 'wires', connectorId: doc.connector })">
        <span class="health-num">{{ summary.lines }}</span>
        <span class="health-label">导线</span>
      </button>
      <div class="health-card static">
        <span class="health-num">{{ summary.splices }}</span>
        <span class="health-label">并接点</span>
      </div>
      <div class="health-card static">
        <span class="health-num">{{ summary.spare + summary.empty }}</span>
        <span class="health-label">备用 / 空置</span>
      </div>
      <div class="health-card static" :class="{ bad: summary.dangling > 0 }">
        <span class="health-num">{{ summary.dangling }}</span>
        <span class="health-label">悬空孔</span>
      </div>
      <div class="health-card static" :class="{ bad: summary.errors > 0, warn: summary.errors === 0 && summary.warns > 0 }">
        <span class="health-num">{{ summary.errors + summary.warns }}</span>
        <span class="health-label">校核问题</span>
      </div>
    </div>

    <div class="insp-section">
      <div class="section-title">基本信息</div>
      <div class="kv-grid">
        <template v-for="item in meta" :key="item.label">
          <div class="kv-label">{{ item.label }}</div>
          <div class="kv-value" :class="{ mono: item.mono }">{{ item.value }}</div>
        </template>
      </div>
    </div>

    <div class="insp-section">
      <div class="section-title">
        校核问题 <span class="count" :class="{ bad: issues.length > 0 }">{{ issues.length }}</span>
      </div>
      <div v-if="issues.length === 0" class="ok-box">未发现校核问题</div>
      <div v-else class="issue-list">
        <button v-for="issue in issues" :key="issue.id" class="issue-item" type="button" @click="openIssue(issue)">
          <span class="sev-dot" :class="issue.severity === 'error' ? 'error' : 'warn'" />
          <span class="issue-body">
            <span class="issue-title">{{ issue.title }}</span>
            <span class="issue-target">{{ issueTargetText(issue) }}</span>
          </span>
          <span class="chev">›</span>
        </button>
      </div>
    </div>

    <div v-if="splices.length > 0" class="insp-section">
      <div class="section-title">并接点 <span class="count">{{ splices.length }}</span></div>
      <div class="mini-list">
        <button
          v-for="item in splices"
          :key="item.node.id"
          class="mini-item"
          type="button"
          @click="emit('select', { kind: 'splice', id: item.node.id })"
        >
          <span class="mini-dot" />
          <span class="mini-name">{{ item.node.label }}</span>
          <span class="mini-sub">{{ item.node.wires }} 路</span>
          <span class="chev">›</span>
        </button>
      </div>
    </div>

    <div v-if="groups.length > 0" class="insp-section">
      <div class="section-title">线组 <span class="count">{{ groups.length }}</span></div>
      <div class="mini-list">
        <div v-for="g in groups" :key="g.code" class="mini-item static">
          <span class="group-tag">{{ g.code }}</span>
          <span class="mini-name">{{ g.name || '未填名称' }}</span>
          <span class="mini-sub">{{ g.kind || '未填类型' }} · {{ g.count }} 根</span>
        </div>
      </div>
    </div>

    <div class="insp-section">
      <div class="section-title">导线清单 <span class="count">{{ doc.rows.length }}</span></div>
      <div v-if="doc.rows.length === 0" class="empty-box">还没有导线</div>
      <div v-else class="mini-list">
        <button
          v-for="row in doc.rows"
          :key="row.wire.id"
          class="mini-item"
          type="button"
          @click="emit('select', { kind: 'wire', id: row.wire.id })"
        >
          <span class="wire-chip">
            <i class="wire-dot" :style="{ background: wireColor(row.wire.color, app.dark) }" />
            {{ row.near.no }}
          </span>
          <span class="mini-name">{{ wireLabel(row.wire) }}</span>
          <span class="mini-sub">{{ row.near.signal || '—' }}</span>
          <span class="chev">›</span>
        </button>
      </div>
    </div>
  </div>
</template>