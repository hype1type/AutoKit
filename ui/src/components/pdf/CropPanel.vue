<script setup lang="ts">
/**
 * PDF 取图的右侧面板：选槽位、看已框清单、生成并挂图。
 *
 * 拆出来主要是「已框清单」这段和画布上的徽章共用同一份 `rects` —— 面板删掉第 N 块，
 * 画布上那块框必须同步消失。现在两边都只认父组件传下来的这一份数组，谁都不会
 * 各留一个副本。
 */
import { SLOTS, SLOT_COLORS, type BatchRect, type SlotName } from '../../ui/pdfSlots'
import { hexToRgba } from '../../ui/pdfGeometry'

const props = defineProps<{
  /** 全部框（跨页，按框的先后）。 */
  rects: BatchRect[]
  /** 之后框的区域归到哪个槽位。 */
  slot: SlotName
  attaching: boolean
}>()

const emit = defineEmits<{
  selectSlot: [slot: SlotName]
  /** 在 `rects` 里的下标。 */
  remove: [index: number]
  attach: []
  undo: []
  clear: []
}>()

function slotCount(name: SlotName): number {
  return props.rects.filter((rect) => rect.slot === name).length
}

function chipStyle(item: SlotName): Record<string, string> {
  if (props.slot !== item) return {}
  // 选中的那个：边框和底色都用它自己的色，一眼看出「后面框的归哪儿」
  const color = SLOT_COLORS[item]
  return { borderColor: color, background: hexToRgba(color, 0.14) }
}

function percent(ratio: number): string {
  return `${(ratio * 100).toFixed(1)}%`
}
</script>

<template>
  <aside class="panel">
    <div class="section-title">挂到哪个槽位</div>
    <div class="chips">
      <button
        v-for="item in SLOTS"
        :key="item"
        type="button"
        class="chip"
        :class="{ active: slot === item }"
        :style="chipStyle(item)"
        @click="emit('selectSlot', item)"
      >
        <span class="dot" :style="{ background: SLOT_COLORS[item] }" />
        <span>{{ item }}</span>
        <span
          v-if="slotCount(item) > 0"
          class="chip-count"
          :style="{ background: SLOT_COLORS[item] }"
        >{{ slotCount(item) }}</span>
      </button>
    </div>

    <div class="count">已框 {{ rects.length }} 块</div>

    <el-scrollbar class="rect-scroll">
      <div class="rect-list">
        <p v-if="rects.length === 0" class="rect-empty">在页面上拖出要裁的区域；同一槽位的多块会上下拼成一张图</p>
        <div v-for="(rect, i) in rects" :key="i" class="rect-row">
          <span class="bar" :style="{ background: SLOT_COLORS[rect.slot] }" />
          <span class="rect-text">P{{ rect.page + 1 }} · {{ rect.slot }} · {{ percent(rect.w) }}×{{ percent(rect.h) }}</span>
          <button type="button" class="rect-del" title="删掉这块" @click="emit('remove', i)">×</button>
        </div>
      </div>
    </el-scrollbar>

    <el-button
      type="primary"
      class="attach"
      :loading="attaching"
      :disabled="attaching"
      @click="emit('attach')"
    >{{ attaching ? '正在合成…' : '生成并挂图' }}</el-button>

    <div class="row">
      <el-button class="half" @click="emit('undo')">撤销</el-button>
      <el-button class="half" @click="emit('clear')">清空</el-button>
    </div>

    <div class="tip tail">左键拖＝框区域 · 右键拖＝移动画面 · 滚轮＝上下滚动 · Ctrl+滚轮＝缩放 · ←/→ 翻页</div>
  </aside>
</template>

<style scoped>
.panel {
  display: flex;
  flex: none;
  flex-direction: column;
  gap: 8px;
  width: 226px;
  min-height: 0;
  padding: 8px;
  background: var(--panel);
  border-left: 1px solid var(--border);
}

.section-title {
  font-size: var(--font-size-xs);
  font-weight: var(--font-weight-semibold);
  color: var(--muted);
}

.chips {
  display: flex;
  flex-wrap: wrap;
  gap: 4px;
}

.chip {
  display: flex;
  align-items: center;
  gap: 4px;
  padding: 3px 8px;
  font-family: inherit;
  font-size: var(--font-size-sm);
  color: var(--text);
  cursor: pointer;
  background: var(--panel);
  border: 1px solid var(--border);
  border-radius: var(--radius-sm);
}

.chip:hover {
  background: var(--row-hover);
}

.chip.active {
  font-weight: var(--font-weight-semibold);
}

.dot {
  flex: none;
  width: 8px;
  height: 8px;
  border-radius: 50%;
}

.chip-count {
  min-width: 14px;
  padding: 0 3px;
  font-size: var(--font-size-2xs);
  line-height: 14px;
  color: var(--text-on-accent);
  text-align: center;
  border-radius: var(--radius-control);
}

.count {
  font-size: var(--font-size-xs);
  color: var(--muted);
}

.rect-scroll {
  flex: 1;
  min-height: 0;
}

.rect-list {
  display: flex;
  flex-direction: column;
  gap: 2px;
  padding-right: 2px;
}

.rect-empty {
  margin: 0;
  font-size: var(--font-size-xs);
  line-height: 1.6;
  color: var(--hint-text);
}

.rect-row {
  display: flex;
  align-items: center;
  gap: 4px;
  padding: 2px 0;
}

.bar {
  flex: none;
  width: 3px;
  height: 14px;
  border-radius: var(--radius-micro);
}

.rect-text {
  flex: 1;
  min-width: 0;
  overflow: hidden;
  font-family: var(--font-mono);
  font-size: var(--font-size-xs);
  text-overflow: ellipsis;
  white-space: nowrap;
}

.rect-del {
  flex: none;
  width: 16px;
  height: 16px;
  padding: 0;
  font-family: inherit;
  font-size: var(--font-size-sm);
  line-height: 1;
  color: var(--muted);
  cursor: pointer;
  background: var(--panel);
  border: 1px solid var(--border);
  border-radius: var(--radius-sm);
}

.rect-del:hover {
  color: var(--danger);
  border-color: var(--danger);
}

.attach {
  width: 100%;
}

.half {
  flex: 1;
}

.tail {
  line-height: 1.5;
  white-space: normal;
}
</style>
