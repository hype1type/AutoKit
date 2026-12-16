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
import HarnessDiffView from './HarnessDiffView.vue'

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
const rightInfo = computed<HarnessVersionInfo | undefined>(() => {
  if (!rightStamp.value) return doc.value?.current
  return entries.value.find((item) => item.stamp === rightStamp.value)
})
const rightOptions = computed(() => [
  { stamp: '', label: '当前内容（磁盘）' },
  ...entries.value
    .filter((item) => item.stamp !== activeStamp.value)
    .map((item) => ({ stamp: item.stamp, label: item.at || item.stamp }))
])
const leftCaption = computed(() => activeEntry.value?.at || activeStamp.value || '—')
const rightCaption = computed(() =>
  rightStamp.value ? rightInfo.value?.at || rightStamp.value : '当前内容'
)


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
            <div class="side-card side-a">
              <span class="side-tag">A · 基准版本（历史）</span>
              <span class="picked mono">{{ leftCaption }}</span>
              <span class="side-stats">{{ versionText(activeEntry) }}</span>
            </div>
            <span class="cmp-arrow">→</span>
            <div class="side-card side-b">
              <span class="side-tag">B · 对比版本</span>
              <el-select v-model="rightStamp" size="small" class="right-pick" @change="loadDiff">
                <el-option
                  v-for="option in rightOptions"
                  :key="option.stamp"
                  :label="option.label"
                  :value="option.stamp"
                />
              </el-select>
              <span class="side-stats">{{ versionText(rightInfo) }}</span>
            </div>
            <div class="cmp-actions">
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
                恢复 A 版本
              </el-button>
            </div>
          </div>

          <HarnessDiffView
            :diff="diff"
            :left-caption="leftCaption"
            :right-caption="rightCaption"
            :loading="diffLoading"
            :has-active="!!activeStamp"
          />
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
  align-items: stretch;
  gap: 8px;
  padding: 10px 12px;
  border-bottom: 1px solid var(--border);
}

.side-card {
  flex: 1;
  min-width: 0;
  display: flex;
  flex-direction: column;
  gap: 2px;
  padding: 6px 8px;
  border: 1px solid var(--border);
  border-radius: 5px;
  background: var(--toolbar-bg);
}

.side-card.side-a {
  border-left: 3px solid var(--accent);
}

.side-card.side-b {
  border-left: 3px solid var(--card-title-warn);
}

.side-tag {
  font-size: 10.5px;
  color: var(--muted);
  white-space: nowrap;
}

.side-card .picked {
  font-size: 12px;
  color: var(--text);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}

.side-stats {
  font-size: 10.5px;
  color: var(--hint-text);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}

.right-pick {
  width: 100%;
}

.cmp-arrow {
  align-self: center;
  font-weight: 700;
  color: var(--muted);
}

.cmp-actions {
  flex: 0 0 auto;
  display: flex;
  flex-direction: column;
  align-items: flex-end;
  justify-content: center;
  gap: 6px;
}

.cmp-summary {
  font-size: 12px;
  color: var(--muted);
  white-space: nowrap;
}

.cmp-summary b {
  color: var(--card-title-warn);
  font-size: 14px;
}

.cmp-summary .same {
  color: var(--ok);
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
.mono {
  font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace;
  font-variant-numeric: tabular-nums;
}
</style>