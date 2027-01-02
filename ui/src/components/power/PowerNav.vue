<script setup lang="ts">
/**
 * 电源分配 / 接地左栏（方案 A）：总览 tab + 按配电盒筛选。
 *
 * 只画 + emit：切 tab、选盒体、开关配电盒管理都归 `PowerView`。
 */
import type { BoxRow } from '../../api/harness'
import { NO_BOX, boxFilterKey, type PowerTab } from '../../ui/powerWorkbench'

defineProps<{
  tab: PowerTab
  boxFilter: string
  boxes: BoxRow[]
  fuseCount: number
  groundCount: number
  issueCount?: number
  /** 键是 `boxFilterKey(box, index)`：真实 id 或 `unsaved:<index>`。 */
  boxCounts: Record<string, number>
  boxIssues: Record<string, boolean>
}>()

const emit = defineEmits<{
  'update:tab': [value: PowerTab]
  'update:boxFilter': [value: string]
  manage: []
}>()
</script>

<template>
  <aside class="pw-nav">
    <div class="nav-title">总览</div>
    <button
      type="button"
      class="nav-item"
      :class="{ on: tab === 'fuse' }"
      @click="emit('update:tab', 'fuse')"
    >
      <span class="nav-dot fuse" />
      <span>保险丝</span>
      <em>{{ fuseCount }}</em>
    </button>
    <button
      type="button"
      class="nav-item"
      :class="{ on: tab === 'ground' }"
      @click="emit('update:tab', 'ground')"
    >
      <span class="nav-dot ground" />
      <span>接地点</span>
      <em>{{ groundCount }}</em>
    </button>
    <button
      type="button"
      class="nav-item"
      :class="{ on: tab === 'slots' }"
      @click="emit('update:tab', 'slots')"
    >
      <span class="nav-dot slots" />
      <span>配电盒槽位</span>
      <em>{{ boxes.length }}</em>
    </button>
    <button
      type="button"
      class="nav-item"
      :class="{ on: tab === 'calc' }"
      @click="emit('update:tab', 'calc')"
    >
      <span class="nav-dot calc" />
      <span>核算结果</span>
      <em>{{ issueCount ?? 0 }}</em>
    </button>

    <div class="nav-divider" />
    <div class="nav-title row">
      <span>按配电盒</span>
      <button type="button" class="manage" title="管理配电盒 / 保险丝盒" @click="emit('manage')">
        管理
      </button>
    </div>
    <div class="box-list">
      <button
        type="button"
        class="box-btn"
        :class="{ on: boxFilter === '' }"
        @click="emit('update:boxFilter', '')"
      >
        <span class="bcode">ALL</span>
        <span class="bname">全部保险丝</span>
        <span class="bnum">{{ fuseCount }}</span>
      </button>
      <button
        v-for="(box, index) in boxes"
        :key="box.id || `unsaved-${index}`"
        type="button"
        class="box-btn"
        :class="{
          on: boxFilter === boxFilterKey(box, index),
          warn: boxIssues[boxFilterKey(box, index)]
        }"
        @click="emit('update:boxFilter', boxFilterKey(box, index))"
      >
        <span class="bcode">{{ box.code || '—' }}</span>
        <span class="bname">{{ box.name || (box.id ? '未命名盒体' : '新盒体（未保存）') }}</span>
        <span class="bnum">{{ boxCounts[boxFilterKey(box, index)] ?? 0 }}</span>
      </button>
      <button
        type="button"
        class="box-btn"
        :class="{ on: boxFilter === NO_BOX }"
        @click="emit('update:boxFilter', NO_BOX)"
      >
        <span class="bcode">—</span>
        <span class="bname">未进配电盒</span>
        <span class="bnum">{{ boxCounts[NO_BOX] ?? 0 }}</span>
      </button>
    </div>

    <div class="nav-tip">
      归属在孔位表里改；这里只改编号、额定、上游与位置，并查看挂在这儿的孔。
    </div>
  </aside>
</template>

<style scoped>
.pw-nav {
  background: var(--color-surface-subtle);
  border-right: 1px solid var(--pw-line);
  padding: 9px 8px 12px;
  display: flex;
  flex-direction: column;
  gap: 2px;
  min-height: 0;
  overflow: auto;
}

.nav-title {
  font-size: var(--font-size-2xs);
  font-weight: var(--font-weight-bold);
  color: var(--pw-faint);
  letter-spacing: 0.5px;
  padding: 5px 6px 4px;
}

.nav-title.row {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 6px;
}

.manage {
  border: 1px solid transparent;
  background: transparent;
  color: var(--pw-muted);
  font-size: var(--font-size-2xs);
  padding: 1px 5px;
  border-radius: var(--radius-micro);
  cursor: pointer;
}

.manage:hover {
  color: var(--pw-accent-ink);
  background: var(--pw-accent-soft);
  border-color: var(--pw-accent-border);
}

.nav-item {
  display: flex;
  align-items: center;
  gap: 8px;
  height: 33px;
  padding: 0 8px;
  border-radius: var(--radius-control);
  border: 1px solid transparent;
  background: transparent;
  color: var(--pw-text2);
  font-size: var(--font-size-sm);
  text-align: left;
  cursor: pointer;
  transition: background var(--transition-fast);
}

.nav-item:hover {
  background: var(--color-surface-hover);
}

.nav-item.on {
  background: var(--color-surface);
  border-color: var(--pw-line);
  color: var(--pw-accent-ink);
  font-weight: 650;
  box-shadow: var(--shadow-sm);
}

.nav-item em {
  margin-left: auto;
  font-style: normal;
  font-family: var(--font-mono);
  font-size: var(--font-size-xs);
  color: var(--pw-faint);
}

.nav-item.on em {
  color: var(--pw-accent);
}

.nav-dot {
  width: 8px;
  height: 8px;
  border-radius: var(--radius-micro);
  flex: none;
  background: var(--pw-muted);
}

.nav-dot.fuse {
  background: var(--pw-accent);
}

.nav-dot.ground {
  background: var(--pw-ok);
}

.nav-dot.slots {
  background: var(--pw-warn);
}

.nav-dot.calc {
  background: var(--pw-accent-ink);
}

.nav-divider {
  height: 1px;
  background: var(--pw-line-soft);
  margin: 6px 4px;
}

.box-list {
  display: flex;
  flex-direction: column;
  gap: 2px;
  padding: 0 1px;
}

.box-btn {
  display: flex;
  align-items: center;
  gap: 6px;
  padding: 5px 6px;
  border-radius: var(--radius-control);
  border: 1px solid transparent;
  background: transparent;
  text-align: left;
  min-width: 0;
  cursor: pointer;
  transition: background var(--transition-fast);
}

.box-btn:hover {
  background: var(--color-surface-hover);
}

.box-btn.on {
  background: var(--color-surface);
  border-color: var(--pw-line);
  box-shadow: var(--shadow-sm);
}

.bcode {
  font-family: var(--font-mono);
  font-size: var(--font-size-xs);
  font-weight: var(--font-weight-bold);
  color: var(--pw-text2);
  white-space: nowrap;
}

.bname {
  font-size: var(--font-size-xs);
  color: var(--pw-muted);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
  flex: 1;
  min-width: 0;
}

.bnum {
  font-family: var(--font-mono);
  font-size: 9.5px;
  color: var(--pw-faint);
  white-space: nowrap;
}

.box-btn.on .bcode {
  color: var(--pw-accent-ink);
}

.box-btn.warn .bnum {
  color: var(--pw-danger);
  font-weight: var(--font-weight-bold);
}

.nav-tip {
  margin-top: auto;
  padding: 7px 6px 0;
  font-size: var(--font-size-2xs);
  line-height: 1.55;
  color: var(--pw-faint);
  border-top: 1px solid var(--pw-line-soft);
}

/* Android 平板：配电盒按钮放大到触控尺寸。 */
html.is-android .box-btn {
  min-height: 42px;
  padding: 6px 8px;
  font-size: var(--font-size-md);
}

html.is-android .nav-tab {
  min-height: 40px;
  font-size: var(--font-size-md);
}
</style>
