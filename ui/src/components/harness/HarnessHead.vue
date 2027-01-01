<script setup lang="ts">
/**
 * 线束头：一行装下「身份 + 指标 + 操作」，平板端拆成两行触控页头。
 *
 * 方案 A 把这里收成两种形态：
 * - 桌面：编号 / 名称 / 图号 + 四个指标 + 已保存状态 + 版本历史图标 / 编辑 / 保存 / 更多；
 *   版本历史、编辑线束信息、删除收进「更多」，常驻的只留高频操作。
 * - 平板：第一行是「线束清单」入口 + 保存状态 + 保存 / 更多；第二行是图号、指标胶囊
 *   和打开检查器的完成度胶囊。清单与检查器在平板上改成按需浮层，页头就是它们的入口。
 *
 * **改都走弹窗（`HarnessDialog`）**：这几个字段天天要读、很少要改，就地编辑会让
 * 每个字段都长着输入框边框，读的时候一直在提示「你能改我」。标题本身也能点开
 * 弹窗，给「不知道点编辑」的人留一条路。
 *
 * 指标由父算好传进来：孔数是 `draft.pins` 的行数之和，长度（毫米）来自物料清单
 * （**不在这里再算一遍** —— 前端算一套就会和导出、和批量导入算出不同结果）。
 */
import { ref } from 'vue'
import { ArrowDown, Clock, Delete, Edit, Menu, MoreFilled } from '@element-plus/icons-vue'

import type { HarnessDoc } from '../../api/harness'
import HarnessDialog from './HarnessDialog.vue'

const props = defineProps<{
  /** 打开着的线束草稿（弹窗确定后直接写进它）。 */
  doc: HarnessDoc
  /** 有未保存的改动。 */
  dirty: boolean
  /** 正在存盘。 */
  busy?: boolean
  /** 页头带上的四个指标（父算好；`length` 是毫米数，空串就不显示）。 */
  stats?: { connectors: number; pins: number; wires: number; length: string }
  /** 平板布局（Android）：隐藏左侧常驻清单与检查器，入口收进页头。 */
  tablet?: boolean
  /** 平板第二行的完成度胶囊：与检查器同一份 harnessScore / harnessTodos 结果。 */
  score?: { pct: number; todos: number }
}>()

const emit = defineEmits<{
  save: []
  remove: []
  history: []
  /** 平板：打开线束清单浮层。 */
  nav: []
  /** 平板：打开检查器浮层。 */
  inspect: []
}>()

const showInfo = ref(false)
const menuOpen = ref(false)

function toggleMenu(): void {
  menuOpen.value = !menuOpen.value
}

function openInfo(): void {
  menuOpen.value = false
  showInfo.value = true
}

function openHistory(): void {
  menuOpen.value = false
  emit('history')
}

function removeDoc(): void {
  menuOpen.value = false
  emit('remove')
}

function ringDash(pct: number): { dash: number; offset: number } {
  const r = 6
  const c = 2 * Math.PI * r
  return { dash: c, offset: c * (1 - Math.max(0, Math.min(100, pct)) / 100) }
}

/** 弹窗确定：四个字段一起写回草稿（图号是整份替换，不是逐条改）。 */
function applyInfo(info: {
  code: string
  name: string
  drawings: string[]
  remark: string
}): void {
  props.doc.code = info.code
  props.doc.name = info.name
  props.doc.drawings = info.drawings
  props.doc.remark = info.remark
}
</script>

<template>
  <!-- 平板页头：清单入口 / 状态 / 保存 / 更多，第二行图号 + 指标 + 完成度 -->
  <header v-if="tablet" class="headbelt mobile">
    <div class="hb-row hb-top">
      <button type="button" class="harness-pick" title="打开线束清单" @click="emit('nav')">
        <el-icon><Menu /></el-icon>
        <span class="code hb-code mono">{{ doc.code || '新手线束' }}</span>
        <span class="name hb-name" :class="{ blank: !doc.name }">{{ doc.name || '未命名线束' }}</span>
        <el-icon class="pick-arrow"><ArrowDown /></el-icon>
      </button>
      <span class="fill" />
      <span class="savemark" :class="{ dirty }" :title="dirty ? '改动还在这一屏，没落盘' : '与磁盘一致'">
        <i />{{ dirty ? '未保存' : '已保存' }}
      </span>
      <el-button size="small" type="primary" :loading="busy" @click="emit('save')">保存</el-button>
      <div class="more-wrap">
        <button type="button" class="icon-btn more" title="更多操作" @click="toggleMenu">
          <el-icon><MoreFilled /></el-icon>
        </button>
        <template v-if="menuOpen">
          <div class="menu-catch" @click="menuOpen = false" />
          <div class="menu" role="menu">
            <button type="button" class="menu-item" @click="openHistory">
              <el-icon><Clock /></el-icon><span>版本历史</span>
            </button>
            <button type="button" class="menu-item" @click="openInfo">
              <el-icon><Edit /></el-icon><span>编辑线束信息</span>
            </button>
            <button type="button" class="menu-item danger" @click="removeDoc">
              <el-icon><Delete /></el-icon><span>删除线束</span>
            </button>
          </div>
        </template>
      </div>
    </div>

    <div class="hb-row hb-meta">
      <div class="hb-id">
        <span v-for="(sheet, index) in doc.drawings" :key="index" class="chip mono">{{ sheet }}</span>
        <span v-if="!doc.drawings.length" class="chip ghost">还没有图号</span>
      </div>
      <div v-if="stats" class="hb-pills">
        <span class="stat-pill"><b>{{ stats.connectors }}</b> 接插件</span>
        <span class="stat-pill"><b>{{ stats.pins }}</b> 孔</span>
        <span class="stat-pill"><b>{{ stats.wires }}</b> 导线</span>
        <span v-if="stats.length" class="stat-pill"><b>{{ stats.length }}</b> mm</span>
      </div>
      <button v-if="score" type="button" class="score-chip" title="打开线束检查器" @click="emit('inspect')">
        <svg class="score-ring" viewBox="0 0 18 18" aria-hidden="true">
          <circle class="ring-bg" cx="9" cy="9" r="6" />
          <circle
            class="ring-fg"
            cx="9"
            cy="9"
            r="6"
            :stroke-dasharray="ringDash(score.pct).dash"
            :stroke-dashoffset="ringDash(score.pct).offset"
            transform="rotate(-90 9 9)"
          />
        </svg>
        <span>完成度 <b>{{ score.pct }}%</b></span>
        <span class="sep">·</span>
        <span>待处理 <b>{{ score.todos }}</b></span>
      </button>
    </div>

    <HarnessDialog v-model="showInfo" :doc="doc" @save="applyInfo" />
  </header>

  <!-- 桌面页头：一条紧凑页头带，更多操作收进菜单 -->
  <header v-else class="headbelt">
    <div class="hb-id">
      <span class="code hb-code mono" title="点一下改线束信息" @click="showInfo = true">
        {{ doc.code || '新手线束' }}
      </span>
      <span
        class="name hb-name"
        :class="{ blank: !doc.name }"
        title="点一下改线束信息"
        @click="showInfo = true"
      >
        {{ doc.name || '未命名线束' }}
      </span>
      <span v-for="(sheet, index) in doc.drawings" :key="index" class="chip mono">{{ sheet }}</span>
      <span v-if="!doc.drawings.length" class="chip ghost">还没有图号</span>
    </div>

    <div v-if="stats" class="hb-stats">
      <span><b>{{ stats.connectors }}</b> 接插件</span>
      <span><b>{{ stats.pins }}</b> 孔</span>
      <span><b>{{ stats.wires }}</b> 导线</span>
      <span v-if="stats.length"><b>{{ stats.length }}</b> mm</span>
    </div>

    <div class="hb-ops">
      <span class="savemark" :class="{ dirty }" :title="dirty ? '改动还在这一屏，没落盘' : '与磁盘一致'">
        <i />{{ dirty ? '有未保存的改动' : '已保存' }}
      </span>
      <button type="button" class="icon-btn" title="版本历史" @click="emit('history')">
        <el-icon><Clock /></el-icon>
      </button>
      <el-button size="small" text :icon="Edit" @click="showInfo = true">编辑</el-button>
      <el-button size="small" type="primary" :loading="busy" @click="emit('save')">保存</el-button>
      <div class="more-wrap">
        <button type="button" class="icon-btn more" title="更多操作" @click="toggleMenu">
          <el-icon><MoreFilled /></el-icon>
        </button>
        <template v-if="menuOpen">
          <div class="menu-catch" @click="menuOpen = false" />
          <div class="menu" role="menu">
            <button type="button" class="menu-item" @click="openHistory">
              <el-icon><Clock /></el-icon><span>版本历史</span>
            </button>
            <button type="button" class="menu-item" @click="openInfo">
              <el-icon><Edit /></el-icon><span>编辑线束信息</span>
            </button>
            <button type="button" class="menu-item danger" @click="removeDoc">
              <el-icon><Delete /></el-icon><span>删除线束</span>
            </button>
          </div>
        </template>
      </div>
    </div>

    <HarnessDialog v-model="showInfo" :doc="doc" @save="applyInfo" />
  </header>
</template>

<style scoped>
.headbelt {
  flex: 0 0 auto;
  display: flex;
  align-items: center;
  gap: 14px;
  padding: 9px 14px 8px;
  border-bottom: 1px solid var(--color-border-subtle);
  background: var(--color-surface);
}

.hb-id {
  display: flex;
  align-items: baseline;
  gap: 6px;
  min-width: 0;
}

.code {
  font-size: 15px;
  font-weight: var(--font-weight-bold);
  letter-spacing: 0.2px;
  cursor: pointer;
  white-space: nowrap;
}

.name {
  max-width: 320px;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  font-size: var(--font-size-md);
  color: var(--color-text-muted);
  cursor: pointer;
}

.name.blank {
  color: var(--color-text-faint);
}

/* 图号只是标注，不是控件：描边 chip，比一排实底标签安静 */
.chip {
  padding: 0 6px;
  border: 1px solid var(--color-border);
  border-radius: var(--radius-micro);
  background: var(--color-surface-subtle);
  font-size: var(--font-size-xs);
  line-height: 17px;
  color: var(--color-text-muted);
  white-space: nowrap;
}

.chip.ghost {
  color: var(--color-text-faint);
  border-style: dashed;
}

.hb-stats {
  display: flex;
  gap: 14px;
  margin-left: 6px;
  padding-left: 14px;
  border-left: 1px solid var(--color-border-subtle);
  white-space: nowrap;
}

.hb-stats span {
  font-size: var(--font-size-sm);
  color: var(--color-text-muted);
}

.hb-stats b {
  font-size: var(--font-size-md);
  font-weight: var(--font-weight-semibold);
  color: var(--color-text);
  font-variant-numeric: tabular-nums;
}

.hb-ops {
  margin-left: auto;
  display: flex;
  align-items: center;
  gap: 6px;
}

.savemark {
  display: flex;
  align-items: center;
  gap: 5px;
  font-size: var(--font-size-sm);
  color: var(--color-text-muted);
  white-space: nowrap;
}

.savemark i {
  width: 6px;
  height: 6px;
  border-radius: 50%;
  background: var(--color-success);
  display: inline-block;
}

.savemark.dirty {
  color: var(--color-warning);
}

.savemark.dirty i {
  background: var(--color-warning);
}

.fill {
  flex: 1;
  min-width: 0;
}

.icon-btn {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  width: 28px;
  height: 28px;
  padding: 0;
  border: 0;
  border-radius: var(--radius-control);
  background: transparent;
  color: var(--color-text-muted);
  font-size: var(--font-size-md);
  cursor: pointer;
}

.icon-btn:hover {
  background: var(--color-surface-hover);
  color: var(--color-text);
}

.more-wrap {
  position: relative;
  display: flex;
  align-items: center;
}

.menu-catch {
  position: fixed;
  inset: 0;
  z-index: 70;
  background: transparent;
}

.menu {
  position: absolute;
  top: calc(100% + 6px);
  right: 0;
  z-index: 71;
  min-width: 168px;
  padding: 4px;
  background: var(--color-popover);
  border: 1px solid var(--color-border-subtle);
  border-radius: var(--radius-control);
  box-shadow: var(--shadow-overlay);
}

.menu-item {
  display: flex;
  align-items: center;
  gap: 8px;
  width: 100%;
  padding: 7px 9px;
  border: 0;
  border-radius: var(--radius-micro);
  background: transparent;
  font: inherit;
  font-size: var(--font-size-sm);
  color: var(--color-text-secondary);
  text-align: left;
  white-space: nowrap;
  cursor: pointer;
}

.menu-item:hover {
  background: var(--color-surface-hover);
  color: var(--color-text);
}

.menu-item.danger {
  color: var(--color-danger);
}

/* ── 平板页头：两行，全部触控目标 ≥ 36px ─────────────────────────────── */
.headbelt.mobile {
  flex-direction: column;
  align-items: stretch;
  gap: 0;
  padding: 0;
}

.hb-row {
  display: flex;
  align-items: center;
  gap: 8px;
  min-width: 0;
}

.hb-top {
  padding: 6px 8px 4px 10px;
}

.hb-meta {
  flex-wrap: wrap;
  gap: 6px 8px;
  padding: 2px 12px 8px;
}

.headbelt.mobile .harness-pick {
  display: flex;
  align-items: center;
  gap: 6px;
  min-width: 0;
  height: 36px;
  padding: 0 8px;
  border: 1px solid var(--color-border-subtle);
  border-radius: var(--radius-control);
  background: var(--color-surface-subtle);
  color: var(--color-text);
  font: inherit;
  cursor: pointer;
}

.headbelt.mobile .harness-pick:active {
  background: var(--color-surface-hover);
}

.headbelt.mobile .harness-pick .code {
  font-size: var(--font-size-md);
  cursor: inherit;
}

.headbelt.mobile .harness-pick .name {
  max-width: 38vw;
  font-size: var(--font-size-sm);
  color: var(--color-text-secondary);
  cursor: inherit;
}

.pick-arrow {
  flex: none;
  font-size: var(--font-size-xs);
  color: var(--color-text-muted);
}

.headbelt.mobile .savemark {
  font-size: var(--font-size-xs);
}

.headbelt.mobile .icon-btn {
  width: 36px;
  height: 36px;
  border: 1px solid var(--color-border-subtle);
  background: var(--color-surface-subtle);
}

.headbelt.mobile .hb-meta .hb-id {
  display: flex;
  align-items: center;
  gap: 5px;
  min-width: 0;
}

.headbelt.mobile .chip {
  line-height: 20px;
  border-radius: var(--radius-pill);
  padding: 0 8px;
}

.hb-pills {
  display: flex;
  align-items: center;
  flex-wrap: wrap;
  gap: 4px 6px;
}

.stat-pill {
  display: inline-flex;
  align-items: baseline;
  gap: 3px;
  padding: 2px 8px;
  border-radius: var(--radius-pill);
  background: var(--color-surface-subtle);
  border: 1px solid var(--color-border-subtle);
  font-size: var(--font-size-xs);
  color: var(--color-text-muted);
  white-space: nowrap;
}

.stat-pill b {
  font-size: var(--font-size-sm);
  font-weight: var(--font-weight-semibold);
  color: var(--color-text);
  font-variant-numeric: tabular-nums;
}

.score-chip {
  display: inline-flex;
  align-items: center;
  gap: 5px;
  height: 32px;
  margin-left: auto;
  padding: 0 10px;
  border: 1px solid var(--color-accent-border);
  border-radius: var(--radius-pill);
  background: var(--color-accent-soft-subtle);
  color: var(--color-accent-soft-fg);
  font: inherit;
  font-size: var(--font-size-xs);
  white-space: nowrap;
  cursor: pointer;
}

.score-chip b {
  font-weight: var(--font-weight-semibold);
  font-variant-numeric: tabular-nums;
}

.score-chip .sep {
  opacity: 0.55;
}

.score-ring {
  flex: none;
  width: 16px;
  height: 16px;
}

.ring-bg {
  fill: none;
  stroke: var(--color-surface-muted);
  stroke-width: 2.4;
}

.ring-fg {
  fill: none;
  stroke: var(--color-accent);
  stroke-width: 2.4;
  stroke-linecap: round;
}
</style>