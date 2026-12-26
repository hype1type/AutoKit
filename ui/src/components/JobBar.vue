<script setup lang="ts">
/**
 * 长任务条：贴在状态栏上方，显示进度和「取消」。
 *
 * 为什么放全局而不是各个页面自己画：备份、还原、扫孤儿分散在设置页和清理页里，
 * 各画一遍必然长得不一样；而且用户切走页面时任务还在跑，进度条
 * 跟着页面消失就会让人以为任务也没了。
 */
import { computed } from 'vue'

import { cancelCurrentJob, jobPercent, jobState } from '../composables/useJob'

const job = computed(() => jobState.job)
const percent = computed(() => jobPercent(job.value))
const cancelling = computed(() => jobState.cancelling)
</script>

<template>
  <transition name="job">
    <div v-if="job" class="jobbar">
      <span class="dot" />
      <span class="label" :title="job.text">{{ job.text }}</span>
      <div class="track">
        <div
          class="fill"
          :class="{ moving: percent === null }"
          :style="percent === null ? undefined : { width: `${percent}%` }"
        />
      </div>
      <span class="pct mono">{{ percent === null ? '…' : `${percent}%` }}</span>
      <button class="cancel" :disabled="cancelling" @click="cancelCurrentJob">
        {{ cancelling ? '正在取消…' : '取消' }}
      </button>
    </div>
  </transition>
</template>

<style scoped>
.jobbar {
  position: fixed;
  right: 12px;
  bottom: 32px;
  z-index: 2500;
  display: flex;
  align-items: center;
  gap: var(--space-3);
  max-width: min(560px, 70vw);
  padding: var(--space-2) var(--space-4);
  background: var(--panel);
  border: 1px solid var(--border);
  border-radius: var(--radius-sm);
  box-shadow: var(--shadow-overlay);
  font-size: var(--font-size-sm);
  color: var(--text);
}

.dot {
  flex: none;
  width: 6px;
  height: 6px;
  border-radius: 50%;
  background: var(--accent);
  animation: pulse 1.2s ease-in-out infinite;
}

.label {
  min-width: 0;
  overflow: hidden;
  white-space: nowrap;
  text-overflow: ellipsis;
}

.track {
  flex: none;
  width: 120px;
  height: 5px;
  border-radius: var(--radius-micro);
  background: var(--border);
  overflow: hidden;
}

.fill {
  height: 100%;
  background: var(--accent);
  transition: width 0.2s ease;
}

/* 算不出总数：来回跑的一条，比「假的百分比」诚实 */
.fill.moving {
  width: 35%;
  animation: slide 1.1s ease-in-out infinite;
}

.pct {
  flex: none;
  width: 26px;
  text-align: right;
  font-size: var(--font-size-xs);
  color: var(--muted);
}

.cancel {
  flex: none;
  padding: 2px 8px;
  border: 1px solid var(--border);
  border-radius: var(--radius-micro);
  background: transparent;
  color: var(--text);
  font: inherit;
  font-size: var(--font-size-sm);
  cursor: pointer;
}

.cancel:hover:not(:disabled) {
  border-color: var(--danger);
  color: var(--danger);
}

.cancel:disabled {
  cursor: default;
  opacity: 0.6;
}

@keyframes slide {
  0% {
    transform: translateX(-100%);
  }
  100% {
    transform: translateX(300%);
  }
}

@keyframes pulse {
  50% {
    opacity: 0.35;
  }
}

.job-enter-active,
.job-leave-active {
  transition: opacity 0.18s ease, transform 0.18s ease;
}

.job-enter-from,
.job-leave-to {
  opacity: 0;
  transform: translateY(4px);
}
</style>
