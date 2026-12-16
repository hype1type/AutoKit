<script setup lang="ts">
/**
 * 整束版本历史与对比。
 *
 * 左栏选一份历史快照，右栏默认和「当前内容」比，也可以切到另一份快照。
 * **差异是后端读两份快照现算的**（接插件 / 孔位 / 导线 / 走向 / 线组 / 基本信息），
 * 前端只负责把 `sections` 画出来，不在这里再拼一套对比规则。
 *
 * 恢复会先让后端把当前整束留成一份新快照，所以恢复错了还能再点回来；
 * 恢复完通知父组件重读整条线束（孔位、导线、走向都可能是另一版）。
 */
import { computed, ref, watch } from 'vue'

import {
  harnessCompare,
  harnessHistory,
  restoreHarnessVersion,
  type HarnessDiff,
  type HarnessHistory,
  type HarnessVersionInfo
} from '../../api/harness'
import { confirmAction, toastError, toastOk } from '../../ui/feedback'

const props = defineProps<{
  modelValue: boolean
  harnessId: string
  /** 页头上的编号 / 名称，弹窗标题里带上，避免开错线束。 */
  harnessLabel?: string
}>()

const emit = defineEmits<{
  'update:modelValue': [boolean]
  restored: []
}>()

const visible = computed({
  get: () => props.modelValue,
  set: (value: boolean) => emit('update:modelValue', value)
})

const doc = ref<HarnessHistory | null>(null)
const loading = ref(false)
const diffLoading = ref(false)
const busy = ref(false)
const activeStamp = ref('')
const rightStamp = ref('')
const diff = ref<HarnessDiff | null>(null)

const entries = computed(() => doc.value?.entries ?? [])
const activeEntry = computed(() => entries.value.find((item) => item.stamp === activeStamp.value))
const rightOptions = computed(() => [
  { stamp: '', label: `当前内容（${doc.value?.current.at || '磁盘' }）` },
  ...entries.value
    .filter((item) => item.stamp !== activeStamp.value)
    .map((item) => ({ stamp: item.stamp, label: item.at || item.stamp }))
])

function changeText(change: string): string {
  if (change === 'added') return '新增'
  if (change === 'removed') return '删除'
  return '修改'
}

function versionText(version: HarnessVersionInfo | undefined): string {
  if (!version) return '—'
  return `${version.connectors} 接插件 · ${version.pins} 孔 · ${version.wires} 导线 · ${version.nodes} 节点`
}

async function loadDiff(): Promise<void> {
  if (!activeStamp.value) {
    diff.value = null
    return
  }
  diffLoading.value = true
  try {
    diff.value = await harnessCompare(props.harnessId, activeStamp.value, rightStamp.value)
  } catch (err) {
    diff.value = null
    toastError(err, '对比版本')
  } finally {
    diffLoading.value = false
  }
}

async function load(preferStamp = ''): Promise<void> {
  loading.value = true
  try {
    const next = await harnessHistory(props.harnessId)
    doc.value = next
    const stamps = next.entries.map((item) => item.stamp)
    if (preferStamp && stamps.includes(preferStamp)) {
      activeStamp.value = preferStamp
    } else if (!activeStamp.value || !stamps.includes(activeStamp.value)) {
      activeStamp.value = next.entries[0]?.stamp ?? ''
    }
    if (rightStamp.value && !stamps.includes(rightStamp.value)) {
      rightStamp.value = ''
    }
    if (rightStamp.value === activeStamp.value) {
      rightStamp.value = ''
    }
    await loadDiff()
  } catch (err) {
    toastError(err, '读取版本历史')
  } finally {
    loading.value = false
  }
}

function select(stamp: string): void {
  if (activeStamp.value === stamp) return
  activeStamp.value = stamp
  if (rightStamp.value === stamp) rightStamp.value = ''
  void loadDiff()
}

async function restore(): Promise<void> {
  const target = activeEntry.value
  if (!target || busy.value) return
  const ok = await confirmAction(
    `把整条线束恢复到 ${target.at} 的版本？\n` +
      '当前整束数据会先存成一份新的历史快照，恢复错了还能再恢复回来。\n' +
      '界面上还没保存的改动会被这一版覆盖。',
    { danger: true, confirmText: '恢复' }
  )
  if (!ok) return
  busy.value = true
  try {
    await restoreHarnessVersion(props.harnessId, target.stamp)
    toastOk(`已恢复到 ${target.at}`)
    emit('restored')
    await load(target.stamp)
  } catch (err) {
    toastError(err, '恢复整束版本')
  } finally {
    busy.value = false
  }
}

watch(
  () => props.modelValue,
  (open) => {
    if (open) void load()
  },
  { immediate: true }
)

watch(
  () => props.harnessId,
  () => {
    if (props.modelValue) {
      activeStamp.value = ''
      rightStamp.value = ''
      diff.value = null
      void load()
    }
  }
)

</script>

<template>
  <el-dialog
    v-model="visible"
    :title="`版本历史${harnessLabel ? ' · ' + harnessLabel : ''}`"
    width="1040px"
    top="5vh"
    append-to-body
    class="version-dialog"
  >
    <div class="ver-body" v-loading="loading">
      <aside class="ver-list">
        <div class="list-head">
          <span>整束快照</span>
          <span class="count">{{ entries.length }} 份</span>
        </div>
        <div v-if="!entries.length" class="empty-tip">
          还没有历史版本。下一次保存改动前，会自动把整条线束存成一份完整快照。
        </div>
        <button
          v-for="entry in entries"
          :key="entry.stamp"
          type="button"
          class="ver-item"
          :class="{ active: entry.stamp === activeStamp }"
          @click="select(entry.stamp)"
        >
          <div class="ver-time">
            <span class="mono">{{ entry.at || entry.stamp }}</span>
            <span v-if="entry.stamp === entries[0]?.stamp" class="tag latest">最近</span>
          </div>
          <div class="ver-name">{{ entry.code || '未编号' }} {{ entry.name }}</div>
          <div class="ver-stats">{{ versionText(entry) }}</div>
        </button>
      </aside>

      <section class="ver-main">
        <div v-if="!entries.length" class="empty-main">
          <p>整束历史保存的是完整状态：接插件、孔位、导线、走向节点与分支段、线组、并接点。</p>
          <p>每次真正修改并保存之前，后端会自动留一份改前快照；点击没有改动的保存不会制造重复版本。</p>
        </div>
        <template v-else>
          <div class="cmp-bar">
            <div class="cmp-pick">
              <span class="label">历史版本</span>
              <span class="picked mono">{{ activeEntry?.at || '—' }}</span>
            </div>
            <span class="cmp-arrow">→</span>
            <div class="cmp-pick">
              <span class="label">对比到</span>
              <el-select v-model="rightStamp" size="small" class="right-pick" @change="loadDiff">
                <el-option
                  v-for="option in rightOptions"
                  :key="option.stamp"
                  :label="option.label"
                  :value="option.stamp"
                />
              </el-select>
            </div>
            <div class="cmp-summary" v-if="diff">
              <span v-if="diff.totalChanges === 0" class="same">内容一致</span>
              <span v-else><b>{{ diff.totalChanges }}</b> 处差异</span>
            </div>
            <el-button
              size="small"
              type="warning"
              plain
              :loading="busy"
              :disabled="!activeStamp"
              @click="restore"
            >
              恢复到这个版本
            </el-button>
          </div>

          <div class="diff-scroll" v-loading="diffLoading">
            <div v-if="!activeStamp" class="empty-tip">左边选一份历史版本开始对比。</div>
            <template v-else-if="diff">
              <div v-if="!diff.sections.length" class="same-box">
                这两个版本内容一致，没有需要恢复的差异。
              </div>
              <section v-for="section in diff.sections" :key="section.key" class="diff-section">
                <header class="sec-head">
                  <span class="sec-title">{{ section.title }}</span>
                  <span class="sec-counts">
                    <span v-if="section.added" class="chip add">+{{ section.added }} 新增</span>
                    <span v-if="section.removed" class="chip del">-{{ section.removed }} 删除</span>
                    <span v-if="section.changed" class="chip mod">~{{ section.changed }} 修改</span>
                  </span>
                </header>
                <div
                  v-for="(row, index) in section.rows"
                  :key="`${section.key}-${row.label}-${index}`"
                  class="diff-row"
                  :class="row.change"
                >
                  <div class="row-head">
                    <span class="badge" :class="row.change">{{ changeText(row.change) }}</span>
                    <span class="row-label">{{ row.label }}</span>
                    <span v-if="row.note" class="row-note">{{ row.note }}</span>
                  </div>
                  <div v-if="row.fields.length" class="row-fields">
                    <div v-for="field in row.fields" :key="field.field" class="field-line">
                      <span class="f-name">{{ field.field }}</span>
                      <span class="f-before">{{ field.before }}</span>
                      <span class="f-arrow">→</span>
                      <span class="f-after">{{ field.after }}</span>
                    </div>
                  </div>
                </div>
              </section>
            </template>
          </div>
        </template>
      </section>
    </div>
  </el-dialog>
</template>

<style scoped>
.ver-body {
  display: flex;
  height: 64vh;
  min-height: 420px;
  border: 1px solid var(--border);
  border-radius: 6px;
  overflow: hidden;
  background: var(--panel);
}

.ver-list {
  flex: 0 0 292px;
  min-width: 0;
  border-right: 1px solid var(--border);
  overflow: auto;
  padding: 8px;
  background: var(--toolbar-bg);
}

.list-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  padding: 2px 4px 8px;
  font-size: 12px;
  font-weight: 600;
  color: var(--muted);
}

.list-head .count {
  font-weight: 400;
  color: var(--hint-text);
}

.ver-item {
  display: block;
  width: 100%;
  margin-bottom: 6px;
  padding: 8px 10px;
  text-align: left;
  border: 1px solid var(--border);
  border-radius: 5px;
  background: var(--panel);
  color: var(--text);
  cursor: pointer;
}

.ver-item:hover {
  border-color: var(--accent);
}

.ver-item.active {
  border-color: var(--accent);
  background: var(--accent-soft);
}

.ver-time {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 6px;
  font-size: 11.5px;
  color: var(--text);
}

.tag.latest {
  padding: 0 5px;
  border-radius: 3px;
  background: var(--accent-soft);
  color: var(--accent-deep);
  font-size: 10px;
  line-height: 17px;
}

.ver-name {
  margin-top: 3px;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  font-size: 12px;
  color: var(--muted);
}

.ver-stats {
  margin-top: 3px;
  font-size: 10.5px;
  color: var(--hint-text);
}

.ver-main {
  flex: 1;
  min-width: 0;
  display: flex;
  flex-direction: column;
}

.cmp-bar {
  display: flex;
  align-items: center;
  gap: 10px;
  padding: 10px 12px;
  border-bottom: 1px solid var(--border);
}

.cmp-pick {
  display: flex;
  align-items: center;
  gap: 6px;
  min-width: 0;
}

.cmp-pick .label {
  font-size: 11.5px;
  color: var(--muted);
  white-space: nowrap;
}

.cmp-pick .picked {
  font-size: 12px;
  color: var(--text);
  white-space: nowrap;
}

.right-pick {
  width: 210px;
}

.cmp-arrow {
  color: var(--hint-text);
}

.cmp-summary {
  margin-left: auto;
  font-size: 12px;
  color: var(--muted);
  white-space: nowrap;
}

.cmp-summary b {
  color: var(--card-title-warn);
  font-size: 13px;
}

.cmp-summary .same {
  color: var(--ok);
}

.diff-scroll {
  flex: 1;
  min-height: 0;
  overflow: auto;
  padding: 12px;
}

.empty-tip {
  padding: 10px 6px;
  font-size: 12px;
  line-height: 1.7;
  color: var(--muted);
}

.empty-main {
  margin: auto;
  max-width: 520px;
  padding: 24px;
  font-size: 12.5px;
  line-height: 1.8;
  color: var(--muted);
}

.same-box {
  padding: 18px;
  border: 1px dashed var(--border);
  border-radius: 6px;
  text-align: center;
  font-size: 12.5px;
  color: var(--ok);
}

.diff-section + .diff-section {
  margin-top: 14px;
}

.sec-head {
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 4px 2px 6px;
  border-bottom: 1px solid var(--border);
}

.sec-title {
  font-size: 12.5px;
  font-weight: 600;
  color: var(--text);
}

.sec-counts {
  display: flex;
  gap: 5px;
  margin-left: auto;
}

.chip {
  padding: 0 6px;
  border-radius: 3px;
  font-size: 10.5px;
  line-height: 18px;
}

.chip.add {
  color: var(--ok);
  background: color-mix(in srgb, var(--ok) 12%, transparent);
}

.chip.del {
  color: var(--danger);
  background: color-mix(in srgb, var(--danger) 12%, transparent);
}

.chip.mod {
  color: var(--card-title-warn);
  background: color-mix(in srgb, var(--card-title-warn) 14%, transparent);
}

.diff-row {
  padding: 8px 4px;
  border-bottom: 1px solid var(--border);
}

.diff-row:last-child {
  border-bottom: none;
}

.row-head {
  display: flex;
  align-items: baseline;
  gap: 7px;
  min-width: 0;
}

.badge {
  flex: 0 0 auto;
  padding: 0 5px;
  border-radius: 3px;
  font-size: 10px;
  line-height: 17px;
}

.badge.added {
  color: var(--ok);
  border: 1px solid color-mix(in srgb, var(--ok) 40%, transparent);
}

.badge.removed {
  color: var(--danger);
  border: 1px solid color-mix(in srgb, var(--danger) 40%, transparent);
}

.badge.changed {
  color: var(--card-title-warn);
  border: 1px solid color-mix(in srgb, var(--card-title-warn) 45%, transparent);
}

.row-label {
  font-size: 12px;
  color: var(--text);
  word-break: break-all;
}

.row-note {
  font-size: 11.5px;
  color: var(--muted);
  word-break: break-all;
}

.row-fields {
  margin: 5px 0 0 34px;
  padding: 5px 8px;
  border-left: 2px solid var(--border);
  background: color-mix(in srgb, var(--toolbar-bg) 60%, transparent);
  border-radius: 0 4px 4px 0;
}

.field-line {
  display: grid;
  grid-template-columns: 86px minmax(0, 1fr) 18px minmax(0, 1fr);
  align-items: baseline;
  gap: 6px;
  padding: 2px 0;
  font-size: 11.5px;
}

.f-name {
  color: var(--muted);
}

.f-before {
  color: var(--danger);
  text-decoration: line-through;
  word-break: break-all;
}

.f-arrow {
  color: var(--hint-text);
  text-align: center;
}

.f-after {
  color: var(--ok);
  word-break: break-all;
}

.mono {
  font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace;
  font-variant-numeric: tabular-nums;
}
</style>