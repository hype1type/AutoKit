<script setup lang="ts">
/**
 * PDF 取图的顶栏（三行，跟旧版 gpui 一致）：编号·文件名、翻页与页次校准、
 * 缩放旋转与快捷键提示。
 *
 * 纯展示 + 转发：按钮该不该禁用由父组件算好（`pages` / `index` / `path` 一进来
 * 就是判断依据），这里不持有任何状态，也就不可能和画布上的真实状态不一致。
 */
defineProps<{
  title: string
  fileName: string
  path: string
  pages: number
  /** 0-based 页下标（显示一律 +1）。 */
  index: number
  fitMode: boolean
  /** 状态栏那句「手册 P? = PDF 第 ? 页」。 */
  pageLine: string
}>()

const emit = defineEmits<{
  pick: []
  close: []
  prev: []
  next: []
  jump: []
  calibrate: []
  nudge: [delta: number]
  fit: []
  zoomStep: [direction: number]
  rotate: []
}>()
</script>

<template>
  <header class="head">
    <div class="row head-row">
      <span class="title">{{ title }}</span>
      <span class="file" :title="path">{{ fileName }}{{ pages > 0 ? `（${pages} 页）` : '' }}</span>
      <span class="fill" />
      <el-button @click="emit('pick')">打开 PDF…</el-button>
      <el-button @click="emit('close')">关闭</el-button>
    </div>

    <!-- 翻页与页次校准 -->
    <div class="row head-row">
      <el-button :disabled="index <= 0" @click="emit('prev')">◀ 上一页</el-button>
      <span class="page mono">PDF {{ pages > 0 ? index + 1 : '—' }}</span>
      <el-button :disabled="pages === 0 || index >= pages - 1" @click="emit('next')">下一页 ▶</el-button>
      <span class="sep" />
      <el-button :disabled="pages === 0" @click="emit('jump')">回到页次</el-button>
      <el-button :disabled="!path" @click="emit('calibrate')">对齐到本页</el-button>
      <el-button :disabled="!path" @click="emit('nudge', -1)">偏移 −</el-button>
      <el-button :disabled="!path" @click="emit('nudge', 1)">偏移 ＋</el-button>
    </div>

    <!-- 缩放 / 旋转 + 操作提示 + 页次说明 -->
    <div class="row head-row">
      <el-button :type="fitMode ? 'primary' : 'default'" @click="emit('fit')">整页</el-button>
      <el-button @click="emit('zoomStep', -1)">－</el-button>
      <el-button @click="emit('zoomStep', 1)">＋</el-button>
      <el-button @click="emit('rotate')">旋转</el-button>
      <span class="sep" />
      <span class="tip">滚轮上下滚动 · Ctrl+滚轮缩放 · ←/→ 翻页</span>
      <span class="fill" />
      <span class="page-line">{{ pageLine }}</span>
    </div>
  </header>
</template>

<style scoped>
/* ---------- 顶栏：三行，跟旧版 gpui 一致 ---------- */

.head {
  display: flex;
  flex: none;
  flex-direction: column;
  gap: 4px;
  padding: 8px 12px;
  background: var(--panel);
  border-bottom: 1px solid var(--border);
}

.head-row {
  gap: 6px;
}

.title {
  flex: none;
  font-size: var(--font-size-md);
  font-weight: var(--font-weight-bold);
}

.file {
  flex: 1;
  min-width: 0;
  overflow: hidden;
  font-size: var(--font-size-xs);
  color: var(--muted);
  text-overflow: ellipsis;
  white-space: nowrap;
}

.page {
  flex: none;
  padding: 0 6px;
  font-size: var(--font-size-sm);
  color: var(--text);
}

.sep {
  flex: none;
  width: 1px;
  height: 16px;
  margin: 0 2px;
  background: var(--border);
}

.tip {
  font-size: var(--font-size-2xs);
  color: var(--hint-text);
  white-space: nowrap;
}

.page-line {
  flex: none;
  max-width: 50%;
  overflow: hidden;
  font-size: var(--font-size-xs);
  color: var(--muted);
  text-overflow: ellipsis;
  white-space: nowrap;
}
</style>
