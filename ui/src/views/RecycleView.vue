<script setup lang="ts">
/**
 * 全局回收站（侧栏工具页）。
 *
 * 以前回收站是「标准件目录」工具栏上的一个弹窗，只有进目录才能碰到；图片、页面、模板、
 * 条目四种回收站其实是全库的东西，放在侧栏当独立工具页更顺手（旧版也是从「清理」入口
 * 统一处理）。现在整页就是方案 A 的左右两栏：左栏分类，右栏列表与操作都在 `TrashPanel` 里。
 */
import TrashPanel from '../components/trash/TrashPanel.vue'
</script>

<template>
  <div class="view trash-view">
    <TrashPanel />
  </div>
</template>

<style scoped>
.trash-view {
  min-height: 0;
}
</style>