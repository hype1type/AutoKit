<script setup lang="ts">
/**
 * 全局回收站（侧栏工具页）。
 *
 * 以前回收站是「标准件目录」工具栏上的一个弹窗，只有进目录才能碰到；图片、页面、模板、
 * 条目四种回收站其实是全库的东西，放在侧栏当独立工具页更顺手（旧版也是从「清理」入口
 * 统一处理）。内容与弹窗形态共用同一个 `TrashPanel`。
 */
import { ref } from 'vue'
import { Refresh } from '@element-plus/icons-vue'

import TrashPanel from '../components/trash/TrashPanel.vue'

const panel = ref<InstanceType<typeof TrashPanel> | null>(null)

function reload() {
  panel.value?.reload()
}
</script>

<template>
  <div class="view trash-view">
    <div class="toolbar">
      <span class="hint">
        线束 / 项目 / 图片 / 页面 / 模板 / 条目 / 解析历史 七种回收站：还原放回原处，「清空这一栏」不可恢复
      </span>
      <span class="fill" />
      <el-button :icon="Refresh" @click="reload">刷新</el-button>
    </div>
    <div class="content">
      <TrashPanel ref="panel" />
    </div>
  </div>
</template>

<style scoped>
.trash-view {
  min-height: 0;
}

.content {
  flex: 1;
  min-height: 0;
  display: flex;
  padding: 0 10px 10px;
}

.fill {
  flex: 1;
}
</style>
