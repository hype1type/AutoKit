<script setup lang="ts">
/**
 * PDF 取图**独立窗口**的根组件（旧版 pdf_window 同样是一个单独窗口）。
 *
 * 由目录页的「PDF 取图…」打开：后端建窗口前把「编号 + 槽位」放在应用状态里，
 * 这里挂载后调 `pdf_window_context` 取回来（URL 上不带参数，见 main.ts 的说明）。
 * 窗口里没有侧栏、没有工具页切换，只有取图需要的东西。
 */
import { onMounted, ref } from 'vue'

import PdfCropPane from './components/pdf/PdfCropPane.vue'
import { pdfWindowContext } from './api/pdf'
import { uiState } from './api/settings'

const code = ref('')
const slot = ref('')

onMounted(async () => {
  // 跟主窗口一个主题（旧版的窗口也是跟着主题走）
  try {
    const ui = await uiState()
    document.documentElement.dataset.theme = ui.themeDark ? 'dark' : ''
    document.documentElement.classList.toggle('dark', ui.themeDark)
  } catch {
    /* 读不到主题就用默认亮色 */
  }
  try {
    const context = await pdfWindowContext()
    code.value = context.code
    slot.value = context.slot
    document.title = context.code ? `PDF 取图 · ${context.code}` : 'PDF 取图'
  } catch {
    /* 取不到上下文就等用户自己填编号 */
  }
})
</script>

<template>
  <div class="window">
    <PdfCropPane :code="code" :slot="slot" />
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
