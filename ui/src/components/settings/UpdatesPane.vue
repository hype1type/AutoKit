<script setup lang="ts">
/**
 * 设置 → 更新说明（方案 C：双栏版本库）。
 *
 * 左侧版本目录（搜索 + 类型筛选 + 全部版本列表），右侧查看选中版本详情；
 * 窄屏自动切为「列表 → 详情」，详情页提供返回按钮与新旧版本导航。
 */
import { computed, nextTick, ref, watch } from 'vue'

import {
  RELEASES,
  RELEASE_FILTERS,
  RELEASE_KIND_LABEL,
  adjacentReleases,
  countReleasesByKind,
  filterReleases,
  findCurrentRelease,
  isCurrentRelease,
  normalizeVersion,
  releaseKinds,
  resolveSelection
} from '../../ui/releaseNotes'
import ReleaseDetail from './ReleaseDetail.vue'

const props = defineProps<{
  currentVersion?: string
}>()

const query = ref('')
const kind = ref<(typeof RELEASE_FILTERS)[number]['value']>('all')
const initialCurrent = findCurrentRelease(RELEASES, props.currentVersion)
const selectedVersion = ref<string | null>(initialCurrent?.version ?? RELEASES[0]?.version ?? null)
const mobileDetail = ref(false)
const listEl = ref<HTMLElement | null>(null)

const visible = computed(() => filterReleases(RELEASES, query.value, kind.value))
const counts = computed(() => countReleasesByKind(RELEASES, query.value))
const selectedRelease = computed(
  () => visible.value.find((release) => release.version === selectedVersion.value) ?? null
)
const neighbors = computed(() => adjacentReleases(RELEASES, selectedRelease.value?.version))

const currentBadge = computed(() => normalizeVersion(props.currentVersion))

watch([query, kind], () => {
  mobileDetail.value = false
  selectedVersion.value = resolveSelection(visible.value, selectedVersion.value)
  nextTick(() => {
    if (listEl.value) listEl.value.scrollTop = 0
  })
})

function selectRelease(version: string) {
  if (!visible.value.some((release) => release.version === version)) {
    // 从详情底部跳到被当前筛选排掉的版本：先清空筛选，等 watcher 复位视图后再切到详情，
    // 否则 watcher 会把移动端刚打开的详情页又推回列表。
    query.value = ''
    kind.value = 'all'
  }
  selectedVersion.value = version
  nextTick(() => {
    mobileDetail.value = true
  })
}

function goBack() {
  mobileDetail.value = false
}
</script>

<template>
  <div
    class="updates-pane updates-split"
    :class="{ 'show-detail': mobileDetail }"
  >
    <aside class="updates-side">
      <div class="side-head">
        <label class="search-box">
          <svg viewBox="0 0 16 16" aria-hidden="true">
            <circle cx="7" cy="7" r="4.3" fill="none" stroke="currentColor" stroke-width="1.4" />
            <path d="m10.2 10.2 3 3" stroke="currentColor" stroke-width="1.4" stroke-linecap="round" />
          </svg>
          <input
            v-model="query"
            type="search"
            placeholder="搜索版本或更新内容"
            autocomplete="off"
            aria-label="搜索版本或更新内容"
          />
        </label>
        <div class="chips" role="group" aria-label="按更新类型筛选">
          <button
            v-for="item in RELEASE_FILTERS"
            :key="item.value"
            class="chip"
            :class="[`chip-${item.value}`, { active: kind === item.value }]"
            type="button"
            :aria-pressed="kind === item.value"
            @click="kind = item.value"
          >
            {{ item.label }}<span>{{ counts[item.value] }}</span>
          </button>
        </div>
      </div>

      <div ref="listEl" class="version-list">
        <button
          v-for="release in visible"
          :key="release.version"
          class="version-item"
          :class="{ active: release.version === selectedVersion }"
          type="button"
          :aria-pressed="release.version === selectedVersion"
          @click="selectRelease(release.version)"
        >
          <span class="item-top">
            <span class="item-ver">v{{ release.version }}</span>
            <span v-if="isCurrentRelease(release, currentBadge)" class="item-current">当前</span>
            <span class="item-date">{{ release.date }}</span>
          </span>
          <span class="item-title">{{ release.title }}</span>
          <span class="item-tags">
            <span
              v-for="item in releaseKinds(release)"
              :key="item"
              class="dot-tag"
              :class="`kind-${item}`"
            >{{ RELEASE_KIND_LABEL[item] }}</span>
          </span>
        </button>

        <div v-if="visible.length === 0" class="list-empty">
          <b>没有匹配的版本</b>
          <span>换个关键词或筛选条件试试</span>
          <button class="clear-btn" type="button" @click="query = ''; kind = 'all'">清空筛选</button>
        </div>
      </div>
    </aside>

    <ReleaseDetail
      :release="selectedRelease"
      :newer="neighbors.newer"
      :older="neighbors.older"
      :current-version="currentVersion"
      @back="goBack"
      @select="selectRelease"
    />
  </div>
</template>

<style scoped>
.updates-pane {
  flex: 1;
  min-height: 0;
  min-width: 0;
  display: grid;
  grid-template-columns: 268px minmax(0, 1fr);
  gap: 14px;
}

.updates-side {
  min-height: 0;
  display: flex;
  flex-direction: column;
  background: var(--color-surface);
  border: 1px solid var(--color-border-subtle);
  border-radius: var(--radius-panel);
  box-shadow: var(--shadow-sm);
  overflow: hidden;
}

.side-head {
  flex: none;
  display: flex;
  flex-direction: column;
  gap: var(--space-3);
  padding: var(--space-5) var(--space-5) var(--space-3);
  border-bottom: 1px solid var(--color-border-subtle);
  background: var(--color-surface-subtle);
}

.search-box {
  display: flex;
  align-items: center;
  gap: var(--space-2);
  width: 100%;
  height: var(--control-h-xl);
  padding: 0 var(--space-3);
  border: 1px solid var(--color-border);
  border-radius: var(--radius-control);
  background: var(--color-surface);
  color: var(--color-text-faint);
  transition: border-color var(--transition-fast), box-shadow var(--transition-fast);
}

.search-box:focus-within {
  border-color: var(--color-accent);
  box-shadow: 0 0 0 3px color-mix(in srgb, var(--color-accent) 12%, transparent);
}

.search-box svg {
  width: 14px;
  height: 14px;
  flex: none;
}

.search-box input {
  flex: 1;
  min-width: 0;
  border: 0;
  outline: 0;
  background: transparent;
  font-size: var(--font-size-sm);
  color: var(--color-text);
}

.search-box input::placeholder {
  color: var(--color-text-placeholder);
}

.chips {
  display: flex;
  align-items: center;
  gap: 5px;
  flex-wrap: wrap;
}

.chip {
  display: inline-flex;
  align-items: center;
  gap: 4px;
  height: 25px;
  padding: 0 var(--space-3);
  border: 1px solid var(--color-border-subtle);
  border-radius: var(--radius-pill);
  background: var(--color-surface);
  color: var(--color-text-secondary);
  font-size: var(--font-size-xs);
  white-space: nowrap;
  cursor: pointer;
  transition: background var(--transition-fast), border-color var(--transition-fast), color var(--transition-fast);
}

.chip span {
  font-family: var(--font-mono);
  font-size: var(--font-size-2xs);
  color: var(--color-text-faint);
}

.chip:hover {
  background: var(--color-surface-hover);
  border-color: var(--color-border);
}

.chip.active {
  background: var(--color-accent-soft-subtle);
  border-color: var(--color-accent-border);
  color: var(--color-accent-soft-fg);
  font-weight: var(--font-weight-semibold);
}

.chip.active span {
  color: var(--color-accent);
}

.chip.active.chip-opt {
  background: var(--color-warning-soft);
  border-color: color-mix(in srgb, var(--color-warning) 28%, transparent);
  color: var(--color-warning);
}

.chip.active.chip-opt span {
  color: var(--color-warning);
}

.chip.active.chip-fix {
  background: var(--color-danger-soft);
  border-color: color-mix(in srgb, var(--color-danger) 28%, transparent);
  color: var(--color-danger);
}

.chip.active.chip-fix span {
  color: var(--color-danger);
}

.version-list {
  flex: 1;
  min-height: 0;
  overflow: auto;
  display: flex;
  flex-direction: column;
  gap: 3px;
  padding: 7px 7px 10px;
}

.version-item {
  width: 100%;
  display: flex;
  flex-direction: column;
  align-items: stretch;
  padding: 9px 10px;
  border: 1px solid transparent;
  border-radius: var(--radius-control);
  background: transparent;
  color: inherit;
  text-align: left;
  cursor: pointer;
  transition: background var(--transition-fast), border-color var(--transition-fast);
}

.version-item:hover {
  background: var(--color-surface-hover);
}

.version-item.active {
  background: var(--color-accent-soft-subtle);
  border-color: var(--color-accent-border);
}

.version-item:focus-visible {
  outline: 2px solid var(--color-accent-border);
  outline-offset: -2px;
}

.item-top {
  display: flex;
  align-items: center;
  gap: var(--space-2);
}

.item-ver {
  font-family: var(--font-mono);
  font-size: var(--font-size-sm);
  font-weight: var(--font-weight-bold);
  color: var(--color-text);
}

.version-item.active .item-ver {
  color: var(--color-accent-soft-fg);
}

.item-current {
  display: inline-flex;
  align-items: center;
  height: 18px;
  padding: 0 5px;
  border-radius: var(--radius-pill);
  border: 1px solid var(--color-accent-border);
  background: var(--color-accent-soft);
  color: var(--color-accent-soft-fg);
  font-size: var(--font-size-2xs);
  font-weight: var(--font-weight-semibold);
  line-height: 1;
  white-space: nowrap;
}

.item-date {
  margin-left: auto;
  font-family: var(--font-mono);
  font-size: var(--font-size-2xs);
  color: var(--color-text-faint);
  white-space: nowrap;
}

.item-title {
  margin-top: 3px;
  font-size: var(--font-size-sm);
  font-weight: var(--font-weight-medium);
  line-height: 1.45;
  color: var(--color-text);
}

.item-tags {
  display: flex;
  align-items: center;
  gap: 4px;
  flex-wrap: wrap;
  margin-top: var(--space-2);
}

.dot-tag {
  display: inline-flex;
  align-items: center;
  height: 18px;
  padding: 0 5px;
  border-radius: var(--radius-micro);
  font-size: var(--font-size-2xs);
  font-weight: var(--font-weight-semibold);
  line-height: 1;
  white-space: nowrap;
}

.dot-tag.kind-feat {
  background: var(--color-accent-soft-subtle);
  color: var(--color-accent-soft-fg);
}

.dot-tag.kind-opt {
  background: var(--color-warning-soft);
  color: var(--color-warning);
}

.dot-tag.kind-fix {
  background: var(--color-danger-soft);
  color: var(--color-danger);
}

.list-empty {
  display: flex;
  flex-direction: column;
  align-items: center;
  gap: var(--space-2);
  padding: 34px var(--space-4);
  text-align: center;
  font-size: var(--font-size-xs);
  line-height: 1.7;
  color: var(--color-text-faint);
}

.list-empty b {
  font-size: var(--font-size-sm);
  font-weight: var(--font-weight-semibold);
  color: var(--color-text-muted);
}

.clear-btn {
  margin-top: var(--space-1);
  height: var(--control-h-lg);
  padding: 0 var(--space-4);
  border: 1px solid var(--color-accent-border);
  border-radius: var(--radius-control);
  background: var(--color-accent-soft-subtle);
  color: var(--color-accent-soft-fg);
  font-size: var(--font-size-xs);
  cursor: pointer;
}

.clear-btn:hover {
  background: var(--color-accent-soft);
}

@media (max-width: 860px) {
  .updates-pane {
    grid-template-columns: 236px minmax(0, 1fr);
    gap: 10px;
  }
}

@media (max-width: 760px) {
  .updates-pane {
    grid-template-columns: 1fr;
    grid-template-rows: minmax(0, 1fr);
    gap: 0;
  }

  .updates-pane:not(.show-detail) > :deep(.release-detail) {
    display: none;
  }

  .updates-pane.show-detail > .updates-side {
    display: none;
  }
}
</style>
