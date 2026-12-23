<!--
  「三维线束」块：读 CATIA 当前激活产品里的电气线束结构树。

  四层固定为：几何线束 → 多分支 → 分支 → 束段。只有束段显示直径 / 创造模式 /
  弯曲半径 / 长度 / 灵活度；分支、多分支、几何线束只显示逐级汇总的长度。
  零件号读不到时：多分支 / 几何线束用文件名兜底，分支 / 束段退回示例名称。
-->
<script setup lang="ts">
import { computed, onBeforeUnmount, ref, watch } from 'vue'
import { Refresh } from '@element-plus/icons-vue'

import { harness3dRead } from '../../api/harness3d'
import { toastError, toastOk } from '../../ui/feedback'
import { readTimeNote } from '../../ui/readTime'
import {
  harness3dLevelOf,
  harness3dNodes,
  harness3dValueFrom,
  harness3dValueOf,
  harnessLevelName,
  harnessStats,
  statsText,
  visibleRows,
  withChecked,
  withHarness3dLevel,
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

/** 固定四层：几何线束 → 多分支 → 分支 → 束段。 */
const maxLevel = computed(() => (hasTree.value ? 4 : 1))
const level = ref(clampLevel(harness3dLevelOf(value.value), maxLevel.value))
const levelCaption = computed(() => `层级 ${level.value} · ${harnessLevelName(level.value)}`)
const treeOpen = ref<Record<string, boolean>>(
  openToLevel(nodes.value, (node) => node.子项, level.value)
)
const rows = computed<HarnessTreeRow[]>(() => visibleRows(nodes.value, treeOpen.value))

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
  treeOpen.value = { ...treeOpen.value, [row.path]: !row.open }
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

const warns = computed(() => value.value.警告 ?? [])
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
    const next = withHarness3dLevel(harness3dValueFrom(result), level.value)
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
          <span v-if="!hasTree" class="meta hint">
            还没有结构：在 CATIA 里打开电气线束装配，点「读取三维线束」
          </span>
          <span v-else class="meta">
            <span class="count-text">{{ summary }}</span>
            <template v-if="value.产品"> · <span class="product mono" :title="value.产品">{{ value.产品 }}</span></template>
            <template v-if="readNote.text">
              · <span class="read-time" :class="{ stale: readNote.stale }" :title="readNote.stale ? '这份结构是超过一天前读的，CATIA 里的线束可能已经改过了' : ''">{{ readNote.text }}</span>
            </template>
          </span>
        </div>
      </div>
      <div class="head-right">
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
      </div>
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

    <div v-if="hasTree" class="view-bar">
      <span class="hint">束段显示电气属性；分支 / 多分支 / 几何线束只汇总长度</span>
      <div v-if="!print" class="tree-actions">
        <ExpandLevelStepper
          :level="level"
          :max-level="maxLevel"
          :caption="levelCaption"
          :level-names="['', '几何线束', '多分支', '分支', '束段']"
          @update:level="setLevel"
        />
      </div>
    </div>

    <div v-if="hasTree" class="table-wrap">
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
          v-for="row in rows"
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