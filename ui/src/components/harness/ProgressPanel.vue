<script setup lang="ts">
/**
 * 完成度：一条线束现在缺什么。
 *
 * **只统计，不判对错** —— 线束校核页这一版不做（`docs/harness-model.md` §9）。
 * 它的用处是回答「这条线束能不能交给绘图的人」，所以只关心「还缺几项」。
 *
 * 纯展示组件：数字都是父给的（孔位那份来自后端 `progress`，导线那份来自
 * 最近一次保存后的 `wire_stats`），这里不算任何东西。
 */
import type { ProgressRow, WireStatsRow } from '../../api/harness'

defineProps<{
  progress: ProgressRow
  /** 还没存过导线时是 null。 */
  wires: WireStatsRow | null
}>()
</script>

<template>
  <div class="panel">
    <h4 class="group">孔位</h4>
    <div class="grid">
      <div class="metric">
        <span class="num">{{ progress.connectors }}</span>
        <span class="label">接插件</span>
      </div>
      <div class="metric" :class="{ bad: progress.missingPins > 0 }">
        <span class="num">{{ progress.missingPins }}</span>
        <span class="label">还没建孔位表</span>
      </div>
      <div class="metric" :class="{ bad: progress.pinsWithoutSignal > 0 }">
        <span class="num">{{ progress.pinsWithoutSignal }}</span>
        <span class="label">已用孔缺信号名</span>
      </div>
      <div class="metric">
        <span class="num">{{ progress.blankPins }}</span>
        <span class="label">空置孔（要盲堵）</span>
      </div>
      <div class="metric">
        <span class="num">{{ progress.reservedPins }}</span>
        <span class="label">预留孔（不装盲堵）</span>
      </div>
    </div>
    <p class="note">
      只统计「缺什么」，不判对错——校核页这一版不做。要交给绘图的人之前，
      上面两个红色数字必须是 0。
    </p>

    <h4 class="group">导线</h4>
    <div class="grid">
      <div class="metric">
        <span class="num">{{ wires?.total ?? 0 }}</span>
        <span class="label">导线</span>
      </div>
      <div class="metric" :class="{ bad: (wires?.dangling ?? 0) > 0 }">
        <span class="num">{{ wires?.dangling ?? 0 }}</span>
        <span class="label">端点失效</span>
      </div>
      <div class="metric" :class="{ bad: (wires?.duplicateNo ?? 0) > 0 }">
        <span class="num">{{ wires?.duplicateNo ?? 0 }}</span>
        <span class="label">线号重复</span>
      </div>
      <div class="metric" :class="{ bad: (wires?.noLengthSrc ?? 0) > 0 }">
        <span class="num">{{ wires?.noLengthSrc ?? 0 }}</span>
        <span class="label">有长度没来源</span>
      </div>
      <div class="metric">
        <span class="num">{{ wires?.noLength ?? 0 }}</span>
        <span class="label">缺长度</span>
      </div>
    </div>
    <p class="note">
      这里用的是**最近一次保存后**的统计；正在改的数字看「导线」页顶部。
      长度不分来源就等于一律可信 —— 实测 / 计算 / 估算差一个量级。
    </p>
  </div>
</template>

<style scoped>
.panel {
  height: 100%;
  overflow: auto;
  padding-bottom: 12px;
}

.group {
  margin: 12px 0 0;
  padding: 0 18px;
  font-size: 13px;
}

.group:first-child {
  margin-top: 8px;
}

.grid {
  display: flex;
  gap: 10px;
  padding: 10px 16px 6px;
  flex-wrap: wrap;
}

.metric {
  min-width: 120px;
  padding: 10px 14px;
  border: 1px solid var(--border);
  border-radius: var(--radius);
  display: flex;
  flex-direction: column;
  gap: 2px;
  background: var(--panel);
}

.metric.bad {
  border-color: var(--card-warn);
}

.metric.bad .num {
  color: var(--card-warn);
}

.num {
  font-size: 20px;
  font-weight: 600;
}

.label {
  font-size: 12px;
  color: var(--muted);
}

.note {
  margin: 0;
  padding: 4px 18px;
  font-size: 12px;
  color: var(--muted);
  line-height: 1.7;
}
</style>
