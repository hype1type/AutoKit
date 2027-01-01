<script setup lang="ts">
/**
 * 更新说明方案 C 的右侧详情：当前选中版本的全部说明 + 新旧版本导航。
 *
 * 只负责展示与上报返回 / 切换版本；选中的版本由 `UpdatesPane.vue` 持有。
 */
import { ref, watch } from 'vue'

import {
  RELEASE_KIND_LABEL,
  isCurrentRelease,
  type ReleaseNote
} from '../../ui/releaseNotes'

const props = defineProps<{
  release: ReleaseNote | null
  newer: ReleaseNote | null
  older: ReleaseNote | null
  currentVersion?: string
}>()

const emit = defineEmits<{
  back: []
  select: [version: string]
}>()

const body = ref<HTMLElement | null>(null)

watch(
  () => props.release?.version,
  () => {
    const host = body.value
    if (host) host.scrollTop = 0
  }
)
</script>

<template>
  <article class="release-detail">
    <template v-if="release">
      <header class="detail-head">
        <button class="back-btn" type="button" @click="emit('back')">← 返回版本列表</button>
        <div class="detail-meta">
          <span class="detail-ver">v{{ release.version }}</span>
          <span v-if="isCurrentRelease(release, currentVersion)" class="current-pill">当前版本</span>
          <span class="detail-date">{{ release.date }}</span>
        </div>
        <h3>{{ release.title }}</h3>
        <p>{{ release.summary }}</p>
        <div v-if="release.modules.length" class="detail-modules">
          <span class="mod-label">涉及模块</span>
          <span v-for="mod in release.modules" :key="mod" class="module-chip">{{ mod }}</span>
        </div>
      </header>

      <div ref="body" class="detail-body">
        <section v-for="section in release.sections" :key="section.kind" class="sec">
          <div class="sec-head">
            <span class="tag" :class="`kind-${section.kind}`">{{ RELEASE_KIND_LABEL[section.kind] }}</span>
            <span class="sec-count">{{ section.items.length }} 项</span>
          </div>
          <ul class="sec-items">
            <li v-for="(item, index) in section.items" :key="index">{{ item }}</li>
          </ul>
        </section>
      </div>

      <footer class="detail-nav">
        <button
          class="nav-btn"
          type="button"
          :disabled="!newer"
          @click="newer && emit('select', newer.version)"
        >
          ← {{ newer ? `更新版本 v${newer.version}` : '已是最新' }}
        </button>
        <button
          class="nav-btn"
          type="button"
          :disabled="!older"
          @click="older && emit('select', older.version)"
        >
          {{ older ? `更早版本 v${older.version}` : '已是最早' }} →
        </button>
      </footer>
    </template>

    <div v-else class="detail-empty">
      <b>没有可显示的版本</b>
      <span>调整左侧的搜索或筛选条件后再试。</span>
    </div>
  </article>
</template>

<style scoped>
.release-detail {
  min-height: 0;
  display: flex;
  flex-direction: column;
  background: var(--color-surface);
  border: 1px solid var(--color-border-subtle);
  border-radius: var(--radius-panel);
  box-shadow: var(--shadow-sm);
  overflow: hidden;
}

.detail-head {
  flex: none;
  padding: 15px 17px 13px;
  border-bottom: 1px solid var(--color-border-subtle);
  background: var(--color-surface-subtle);
}

.back-btn {
  display: none;
  align-items: center;
  gap: var(--space-1);
  height: var(--control-h-lg);
  margin-bottom: var(--space-4);
  padding: 0 var(--space-3);
  border: 1px solid var(--color-border);
  border-radius: var(--radius-control);
  background: var(--color-surface);
  color: var(--color-text-secondary);
  font-size: var(--font-size-xs);
  cursor: pointer;
}

.back-btn:hover {
  background: var(--color-surface-hover);
}

.detail-meta {
  display: flex;
  align-items: center;
  gap: var(--space-2);
  flex-wrap: wrap;
}

.detail-ver {
  font-family: var(--font-mono);
  font-size: var(--font-size-md);
  font-weight: var(--font-weight-bold);
  color: var(--color-accent-soft-fg);
}

.current-pill {
  display: inline-flex;
  align-items: center;
  height: 20px;
  padding: 0 var(--space-3);
  border-radius: var(--radius-pill);
  border: 1px solid var(--color-accent-border);
  background: var(--color-accent-soft);
  color: var(--color-accent-soft-fg);
  font-size: var(--font-size-2xs);
  font-weight: var(--font-weight-semibold);
  white-space: nowrap;
}

.detail-date {
  font-family: var(--font-mono);
  font-size: var(--font-size-xs);
  color: var(--color-text-faint);
  white-space: nowrap;
}

.detail-head h3 {
  margin: var(--space-3) 0 0;
  font-size: 17px;
  font-weight: var(--font-weight-semibold);
  line-height: 1.4;
  color: var(--color-text);
}

.detail-head p {
  margin: var(--space-2) 0 0;
  font-size: var(--font-size-sm);
  line-height: 1.65;
  color: var(--color-text-secondary);
}

.detail-modules {
  display: flex;
  align-items: center;
  gap: var(--space-2);
  flex-wrap: wrap;
  margin-top: var(--space-4);
}

.mod-label {
  font-size: var(--font-size-xs);
  color: var(--color-text-faint);
}

.module-chip {
  display: inline-flex;
  align-items: center;
  height: 22px;
  padding: 0 var(--space-3);
  border: 1px solid var(--color-border-subtle);
  border-radius: var(--radius-micro);
  background: var(--color-surface-muted);
  color: var(--color-text-secondary);
  font-size: var(--font-size-2xs);
  white-space: nowrap;
}

.detail-body {
  flex: 1;
  min-height: 0;
  overflow: auto;
  padding: 14px 17px 16px;
  display: flex;
  flex-direction: column;
  gap: var(--space-5);
}

.sec-head {
  display: flex;
  align-items: center;
  gap: var(--space-2);
  margin-bottom: var(--space-2);
}

.tag {
  display: inline-flex;
  align-items: center;
  height: 20px;
  padding: 0 var(--space-3);
  border: 1px solid transparent;
  border-radius: var(--radius-micro);
  font-size: var(--font-size-2xs);
  font-weight: var(--font-weight-semibold);
  line-height: 1;
  white-space: nowrap;
}

.tag.kind-feat {
  background: var(--color-accent-soft-subtle);
  color: var(--color-accent-soft-fg);
  border-color: var(--color-accent-border);
}

.tag.kind-opt {
  background: var(--color-warning-soft);
  color: var(--color-warning);
  border-color: color-mix(in srgb, var(--color-warning) 24%, transparent);
}

.tag.kind-fix {
  background: var(--color-danger-soft);
  color: var(--color-danger);
  border-color: color-mix(in srgb, var(--color-danger) 24%, transparent);
}

.sec-count {
  font-size: var(--font-size-2xs);
  color: var(--color-text-faint);
}

.sec-items {
  margin: 0;
  padding: 0;
  list-style: none;
  display: flex;
  flex-direction: column;
  gap: 5px;
}

.sec-items li {
  position: relative;
  padding-left: 14px;
  font-size: var(--font-size-sm);
  line-height: 1.75;
  color: var(--color-text-secondary);
}

.sec-items li::before {
  content: '';
  position: absolute;
  left: 2px;
  top: 8px;
  width: 5px;
  height: 5px;
  border-radius: var(--radius-circle);
  background: var(--color-text-faint);
  opacity: 0.75;
}

.detail-nav {
  flex: none;
  display: flex;
  justify-content: space-between;
  gap: var(--space-3);
  padding: var(--space-4) 14px;
  border-top: 1px solid var(--color-border-subtle);
  background: var(--color-surface-subtle);
}

.nav-btn {
  display: inline-flex;
  align-items: center;
  gap: 5px;
  height: var(--control-h-lg);
  padding: 0 var(--space-4);
  border: 1px solid var(--color-border);
  border-radius: var(--radius-control);
  background: var(--color-surface);
  color: var(--color-text-secondary);
  font-size: var(--font-size-xs);
  white-space: nowrap;
  cursor: pointer;
  transition: background var(--transition-fast), color var(--transition-fast), border-color var(--transition-fast);
}

.nav-btn:hover:not(:disabled) {
  background: var(--color-surface-hover);
  color: var(--color-text);
  border-color: var(--color-border-strong);
}

.nav-btn:disabled {
  opacity: 0.42;
  cursor: not-allowed;
}

.detail-empty {
  flex: 1;
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  gap: var(--space-2);
  padding: 38px var(--space-6);
  text-align: center;
  font-size: var(--font-size-sm);
  color: var(--color-text-faint);
}

.detail-empty b {
  font-size: var(--font-size-md);
  font-weight: var(--font-weight-semibold);
  color: var(--color-text-muted);
}

@media (max-width: 760px) {
  .back-btn {
    display: inline-flex;
  }

  .detail-head h3 {
    font-size: 16px;
  }
}
</style>
