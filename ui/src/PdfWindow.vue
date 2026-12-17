<script setup lang="ts">
/**
 * PDF 取图**独立窗口**的根组件（旧版 pdf_window 同样是一个单独窗口）。
 *
 * 这里只管窗口自己的事：跟主窗口对齐深浅主题。编号 / 名称 / 页次、PDF 的
 * 打开与裁剪框全在 `PdfCropPane` 里 —— 面板自己问 `pdf_window_context`
 * 并监听 `carre:pdf-code`，这样它在别的宿主里也能直接用，不必依赖这一层。
 */
import { onMounted } from 'vue'

import PdfCropPane from './components/pdf/PdfCropPane.vue'
import { uiState } from './api/settings'

onMounted(async () => {
  // 跟主窗口一个主题（旧版的窗口也是跟着主题走）
  try {
    const ui = await uiState()
    document.documentElement.dataset.theme = ui.themeDark ? 'dark' : ''
    document.documentElement.classList.toggle('dark', ui.themeDark)
    document.documentElement.dataset.scheme = ui.colorScheme || 'blue'
  } catch {
    /* 读不到主题就用默认亮色 */
  }
})
</script>

<template>
  <div class="window">
    <PdfCropPane />
  </div>
</template>

<style scoped>
.window {
  display: flex;
  flex-direction: column;
  width: 100%;
  height: 100%;
  min-height: 0;
  background: var(--bg);
}
</style>
