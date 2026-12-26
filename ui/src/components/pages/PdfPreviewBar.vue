<script setup lang="ts">
/**
 * PDF 预览层底部的工具条：**看完再决定导不导出**。
 *
 * 从 `PageView` 抽出来的原因很实在：条子加进去视图就破 900 行上限了。
 * 抽出来还有个好处 —— 它只认三个数、发两个事件，逻辑一目了然。
 */
defineProps<{
  /** 纸面上有几条（让用户先确认没漏）。 */
  count: number
  /** 单条导出。整页时才需要提示"断页由打印引擎决定"。 */
  single: boolean
  /** 正在生成 PDF：按钮转圈、取消禁用（别留个半截文件）。 */
  busy: boolean
  /** 本次预览里侧边栏勾了不上纸的块数（默认 0，不显示额外提示）。 */
  hiddenCount?: number
}>()

defineEmits<{
  (e: 'cancel'): void
  (e: 'save'): void
}>()
</script>

<template>
  <div class="preview-bar">
    <span class="tip">
      预览 · {{ count }} 条
      <template v-if="!single"> · 断页由打印引擎决定</template>
      <template v-if="(hiddenCount ?? 0) > 0"> · 不上纸 {{ hiddenCount }} 块</template>
    </span>
    <el-button size="small" :disabled="busy" @click="$emit('cancel')">取消</el-button>
    <el-button size="small" type="primary" :loading="busy" @click="$emit('save')">
      保存为 PDF…
    </el-button>
  </div>
</template>

<style scoped>
/*
 * 颜色写死不跟主题：外层 `.print-overlay` 已经把变量改成浅色（纸面必须白底），
 * 这一层要的是"浮在纸上"，用固定深色才压得住。
 */
.preview-bar {
  position: fixed;
  bottom: 20px;
  /*
   * 纸面区在左侧 288px 的版面大纲右边（方案 B）；`--print-side-w` 由
   * `.print-overlay` 给，收起侧栏时变成 0，这里就自动回到整屏居中。
   * 组件脱离 overlay 单独用时（如单测）没有这个变量，默认 0 也居中。
   */
  left: calc(var(--print-side-w, 0px) + (100vw - var(--print-side-w, 0px)) / 2);
  z-index: 4001;
  display: flex;
  align-items: center;
  gap: 10px;
  padding: 8px 12px;
  border-radius: var(--radius-panel);
  background: var(--color-hud-bg);
  box-shadow: var(--shadow-overlay);
  transform: translateX(-50%);
}

.tip {
  margin-right: 4px;
  color: var(--color-hud-fg);
  font-size: var(--font-size-sm);
}
</style>
