<!--
  「三维线束」块：读 CATIA 当前激活产品里的电气线束结构树。

  四层固定为：几何线束 → 多分支 → 分支 → 束段。只有束段显示直径 / 创造模式 /
  弯曲半径 / 长度 / 灵活度；分支、多分支、几何线束只显示逐级汇总的长度。
  零件号读不到时：多分支 / 几何线束用文件名兜底，分支 / 束段退回示例名称。
-->
<script setup lang="ts">
import { computed, onBeforeUnmount, ref, watch } from 'vue'
import { Refresh } from '@element-plus/icons-vue'

import { harness3dRead, harness3dReadSelected } from '../../api/harness3d'
import { toastError, toastOk } from '../../ui/feedback'
import { readTimeNote } from '../../ui/readTime'
import {
  allOpen,
  harness3dLevelOf,
  harness3dNodes,
  harness3dPickBranches,
  harness3dPickOf,
  harness3dPickValueFrom,
  harness3dValueFrom,
  harness3dValueOf,
  harnessLevelName,
  harnessStats,
  pickSummary,
  statsText,
  visibleRows,
  withChecked,
  withHarness3dLevel,
  withHarness3dPick,
  type HarnessTreeRow
} from '../../ui/harness3d'
import { clampLevel, openToLevel } from '../../ui/expandLevel'
import ExpandLevelStepper from './ExpandLevelStepper.vue'

const props = defineProps<{
  modelValue: unknown
  readonly?: boolean
  print?: boolean
}>()

const emit = defineEmits<{
  'update:modelValue': [value: unknown]
}>()

const value = computed(() => harness3dValueOf(props.modelValue))
const nodes = computed(() => harness3dNodes(value.value))
const hasTree = computed(() => nodes.value.length > 0)
const stats = computed(() => harnessStats(nodes.value))
const summary = computed(() => statsText(stats.value))
const checked = computed(() => value.value.已校对 === true)
const busy = ref(false)

/** 「整树 / 点选」两页共用同一个块值，点选结果单独保存在 `点选结果` 里。 */
const mode = ref<'full' | 'pick'>('full')
const isPick = computed(() => mode.value === 'pick')
const pick = computed(() => harness3dPickOf(value.value))
const pickBranches = computed(() => harness3dPickBranches(value.value))
const hasPick = computed(() => pickBranches.value.length > 0)
const pickText = computed(() => pickSummary(pick.value))
const hasData = computed(() => (isPick.value ? hasPick.value : hasTree.value))

/** 固定四层：几何线束 → 多分支 → 分支 → 束段。 */
const maxLevel = computed(() => (hasTree.value ? 4 : 1))
const level = ref(clampLevel(harness3dLevelOf(value.value), maxLevel.value))
const levelCaption = computed(() => `层级 ${level.value} · ${harnessLevelName(level.value)}`)
const treeOpen = ref<Record<string, boolean>>(
  openToLevel(nodes.value, (node) => node.子项, level.value)
)
const rows = computed<HarnessTreeRow[]>(() => visibleRows(nodes.value, treeOpen.value))

const pickOpen = ref<Record<string, boolean>>(allOpen(pickBranches.value))
watch(
  () => pickBranches.value,
  () => {
    pickOpen.value = allOpen(pickBranches.value)
  },
  { immediate: true }
)
const pickRows = computed<HarnessTreeRow[]>(() => visibleRows(pickBranches.value, pickOpen.value))
const activeRows = computed<HarnessTreeRow[]>(() =>
  isPick.value ? pickRows.value : rows.value
)

watch(
  () => value.value.结构,
  () => {
    level.value = clampLevel(harness3dLevelOf(value.value), maxLevel.value)
    treeOpen.value = openToLevel(nodes.value, (node) => node.子项, level.value)
  },
  { immediate: true }
)

watch(
  () => value.value.展开级别,
  (next) => {
    if (next === undefined) return
    const clamped = clampLevel(next, maxLevel.value)
    if (clamped === level.value) return
    level.value = clamped
    treeOpen.value = openToLevel(nodes.value, (node) => node.子项, clamped)
  }
)

function toggleRow(row: HarnessTreeRow) {
  if (!row.hasChildren) return
  if (isPick.value) {
    pickOpen.value = { ...pickOpen.value, [row.path]: !row.open }
  } else {
    treeOpen.value = { ...treeOpen.value, [row.path]: !row.open }
  }
}

/** 步进设置展开级别：重建折叠状态，并把级别记进块值（别的字段原样带去）。 */
function setLevel(next: number) {
  const clamped = clampLevel(next, maxLevel.value)
  const changed = clamped !== level.value
  level.value = clamped
  treeOpen.value = openToLevel(nodes.value, (node) => node.子项, clamped)
  if (changed || value.value.展开级别 !== clamped) {
    emit('update:modelValue', withHarness3dLevel(value.value, clamped))
  }
}

const now = ref(new Date())
const clock = window.setInterval(() => {
  now.value = new Date()
}, 60_000)
onBeforeUnmount(() => window.clearInterval(clock))
const readNote = computed(() => readTimeNote(value.value.读取时间, now.value))
const pickNote = computed(() => readTimeNote(pick.value.读取时间, now.value))
const activeProduct = computed(() => (isPick.value ? pick.value.产品 : value.value.产品))
const activeReadNote = computed(() => (isPick.value ? pickNote.value : readNote.value))

const warns = computed(() =>
  isPick.value ? pick.value.警告 ?? [] : value.value.警告 ?? []
)
const warnFoldable = computed(() => warns.value.length > 1)
const warnOpen = ref(false)
const warnTips = computed(() => warns.value.join('\n'))

watch(
  () => warns.value.length,
  () => {
    warnOpen.value = false
  }
)

function toggleChecked(next: boolean) {
  if (next === checked.value) return
  emit('update:modelValue', withChecked(value.value, next))
}

async function readNow() {
  if (props.readonly || busy.value) return
  busy.value = true
  try {
    const result = await harness3dRead()
    const readValue = harness3dValueFrom(result)
    // 重读整树不能把点选页已经读到的分支冲掉。
    if (value.value.点选结果) readValue.点选结果 = value.value.点选结果
    const next = withHarness3dLevel(readValue, level.value)
    emit('update:modelValue', next)
    if ((result.tree ?? []).length === 0) {
      toastError(new Error(result.warnings?.[0] || '当前激活产品里没有找到几何线束'), '读取三维线束失败')
      return
    }
    const count = harnessStats(next.结构 ?? []).segment
    toastOk(`已读入 ${count} 个束段 —— 记得保存`)
  } catch (err) {
    toastError(err, '读取三维线束失败')
  } finally {
    busy.value = false
  }
}

async function readSelectedNow() {
  if (props.readonly || busy.value) return
  busy.value = true
  try {
    const result = await harness3dReadSelected()
    const nextPick = harness3dPickValueFrom(result)
    if ((nextPick.分支 ?? []).length === 0) {
      toastError(
        new Error(result.warnings?.[0] || '选中的对象里没有识别到分支或束段'),
        '读取选中项失败'
      )
      return
    }
    emit('update:modelValue', withHarness3dPick(value.value, nextPick))
    const stats = harnessStats(nextPick.分支 ?? [])
    toastOk(
      `已读取 ${stats.branch || (nextPick.分支 ?? []).length} 个分支 / ${stats.segment} 个束段，合计 ${nextPick.总长度 || '—'} —— 记得保存`
    )
  } catch (err) {
    toastError(err, '读取选中项失败')
  } finally {
    busy.value = false
  }
}

function cell(text: string): string {
  return text || '—'
}
</script>

<template>
  <div class="harness3d">
    <div class="head card-head">
      <div class="card-title">
        <span class="doc-icon" aria-hidden="true">
          <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round">
            <path d="M12 3v6" /><path d="M6 9h12" /><path d="M6 9v3" /><path d="M18 9v3" />
            <path d="M4 12h4v4H4z" /><path d="M16 12h4v4h-4z" />
          </svg>
        </span>
        <div class="title-wrap">
          <h2>三维线束</h2>
          <span v-if="!hasData" class="meta hint">
            {{ isPick ? '还没有点选结果：在 CATIA 里多选分支 / 多分支 / 束段，再点「读取选中」' : '还没有结构：在 CATIA 里打开电气线束装配，点「读取三维线束」' }}
          </span>
          <span v-else class="meta">
            <span class="count-text">{{ isPick ? pickText : summary }}</span>
            <template v-if="activeProduct"> · <span class="product mono" :title="activeProduct">{{ activeProduct }}</span></template>
            <template v-if="activeReadNote.text">
              · <span class="read-time" :class="{ stale: activeReadNote.stale }" :title="activeReadNote.stale ? '这份结果是超过一天前读的，CATIA 里的线束可能已经改过了' : ''">{{ activeReadNote.text }}</span>
            </template>
          </span>
        </div>
      </div>
      <div class="head-right">
        <template v-if="!isPick">
          <el-checkbox
            v-if="hasTree"
            class="done"
            size="small"
            :model-value="checked"
            title="校对完就勾上（查看态也能勾，勾完记得保存）"
            @update:model-value="toggleChecked(Boolean($event))"
          >
            已校对
          </el-checkbox>
          <el-button
            v-if="!readonly && !print"
            size="small"
            :icon="Refresh"
            :loading="busy"
            :text="hasTree"
            title="读 CATIA 里当前激活产品的三维线束结构（先激活装配）"
            @click="readNow"
          >
            {{ hasTree ? '重读' : '读取三维线束' }}
          </el-button>
        </template>
        <template v-else>
          <el-button
            v-if="!readonly && !print"
            size="small"
            :icon="Refresh"
            :loading="busy"
            :text="hasPick"
            title="先在 CATIA 规格树里多选分支 / 多分支（底盘线）/ 束段，再点这里读取选中的内容"
            @click="readSelectedNow"
          >
            {{ hasPick ? '重读选中' : '读取选中' }}
          </el-button>
        </template>
      </div>
    </div>

    <div v-if="!print" class="mode-tabs" role="tablist" aria-label="三维线束视图">
      <button
        type="button"
        role="tab"
        class="mode-tab"
        :class="{ active: !isPick }"
        :aria-selected="!isPick"
        @click="mode = 'full'"
      >整树</button>
      <button
        type="button"
        role="tab"
        class="mode-tab"
        :class="{ active: isPick }"
        :aria-selected="isPick"
        @click="mode = 'pick'"
      >点选</button>
    </div>

    <button
      v-if="warnFoldable && !print"
      type="button"
      class="warn-toggle"
      :aria-expanded="warnOpen"
      :title="warnTips"
      @click="warnOpen = !warnOpen"
    >
      <span class="tw">{{ warnOpen ? '▾' : '▸' }}</span>
      <span>{{ warnOpen ? '收起提示' : `${warns.length} 条提示` }}</span>
    </button>
    <div v-if="warns.length > 0 && !print" class="warn-list" :class="{ folded: warnFoldable && !warnOpen }">
      <div v-for="(note, index) in warns" :key="index" class="warn" :title="note">{{ note }}</div>
    </div>

    <div v-if="hasData" class="view-bar">
      <span class="hint">{{ isPick ? '只显示选中的内容：选束段只读该段，选分支读整条；长度按束段汇总' : '束段显示电气属性；分支 / 多分支 / 几何线束只汇总长度' }}</span>
      <div v-if="!print && !isPick" class="tree-actions">
        <ExpandLevelStepper
          :level="level"
          :max-level="maxLevel"
          :caption="levelCaption"
          :level-names="['', '几何线束', '多分支', '分支', '束段']"
          @update:level="setLevel"
        />
      </div>
    </div>

    <div v-if="isPick && !hasPick && !print" class="pick-empty">
      <div class="pick-empty-title">{{ readonly ? '还没有点选结果' : '在 CATIA 规格树里按住 Ctrl / Shift 多选分支、多分支或束段' }}</div>
      <div v-if="!readonly" class="pick-empty-hint">选好后点右上角「读取选中」；选分支读整条分支，选多分支（如「底盘线」）读它下面全部分支，选束段只读选中的那几段并挂回所属分支。</div>
    </div>

    <div v-if="hasData" class="table-wrap">
      <div class="h3d-grid h3d-headrow" role="row">
        <span>结构（零件号 / 名称）</span>
        <span>直径</span>
        <span>创造模式</span>
        <span>弯曲半径</span>
        <span>长度</span>
        <span>灵活度</span>
      </div>
      <div class="h3d-tree" role="tree">
        <div
          v-for="row in activeRows"
          :key="row.path"
          class="h3d-grid h3d-row"
          :class="[`lv-${row.node.层级}`, { open: row.open }]"
          role="treeitem"
          :aria-expanded="row.hasChildren ? row.open : undefined"
        >
          <span class="node-cell" :style="{ paddingLeft: `${row.depth * 16}px` }">
            <button
              v-if="row.hasChildren"
              type="button"
              class="caret"
              :title="row.open ? '收起' : '展开'"
              @click="toggleRow(row)"
            >{{ row.open ? '▾' : '▸' }}</button>
            <span v-else class="caret-space" aria-hidden="true"></span>
            <span class="level-badge" :class="`badge-${row.node.层级}`">{{ row.node.层级 }}</span>
            <span class="node-title" :title="row.node.标题">
              <template v-if="row.node.零件号">
                <span class="pn mono">{{ row.node.零件号 }}</span>
                <span v-if="row.node.名称" class="name">{{ row.node.名称 }}</span>
              </template>
              <span v-else class="name">{{ row.node.名称 || '—' }}</span>
            </span>
          </span>
          <span class="attr mono" :class="{ muted: !row.node.直径 }">{{ cell(row.node.直径) }}</span>
          <span class="attr" :class="{ muted: !row.node.创造模式 }">{{ cell(row.node.创造模式) }}</span>
          <span class="attr mono" :class="{ muted: !row.node.弯曲半径 }">{{ cell(row.node.弯曲半径) }}</span>
          <span class="attr mono length" :class="{ muted: !row.node.长度, strong: row.node.层级 !== '束段' }">{{ cell(row.node.长度) }}</span>
          <span class="attr" :class="{ muted: !row.node.灵活度 }">{{ cell(row.node.灵活度) }}</span>
        </div>
      </div>
    </div>
  </div>
</template>

<style scoped src="./Harness3DField.css"></style>