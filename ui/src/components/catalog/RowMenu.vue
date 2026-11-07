<script setup lang="ts">
/**
 * 目录列表的右键菜单。
 *
 * 只有「显示哪几项」和坐标是它自己的事；每一项点下去要干什么全部 emit 回
 * `CatalogView`（它才拿得到选型夹、分组接口和正在看的那一条）。
 * 用 teleport 挂到 body：列表是 `overflow: auto` 的，菜单留在里面会被裁掉。
 */
import type { CatalogRow } from '../../api/catalog'
import type { RowMenuKind } from '../../ui/catalogPick'

defineProps<{
  /** 菜单开着的位置；`null` 表示没开。 */
  menu: { row: CatalogRow; x: number; y: number } | null
  /** 右键这一条是否已在选型夹里。 */
  picked: boolean
  pickedCount: number
}>()

const emit = defineEmits<{
  (e: 'act', kind: RowMenuKind): void
  (e: 'close'): void
}>()
</script>

<template>
  <teleport to="body">
    <div v-if="menu" class="ctx-mask" @click="emit('close')" @contextmenu.prevent="emit('close')" />
    <ul v-if="menu" class="ctx" :style="{ left: `${menu.x}px`, top: `${menu.y}px` }">
      <li @click="emit('act', 'pick')">{{ picked ? '移出选型夹' : '加入选型夹' }}</li>
      <li @click="emit('act', 'copy')">复制编号</li>
      <li class="sep" />
      <li @click="emit('act', 'preview')">看大图</li>
      <li @click="emit('act', 'edit')">编辑目录条目…</li>
      <li class="sep" />
      <li @click="emit('act', 'merge')">
        并成一组{{ pickedCount > 1 ? `（含选型 ${pickedCount} 条）` : '' }}
      </li>
      <li @click="emit('act', 'split')">各自拆成单条</li>
      <li @click="emit('act', 'auto')">恢复按页次自动分组</li>
      <li class="sep" />
      <li @click="emit('act', 'share')">组共用…</li>
      <li @click="emit('act', 'dedupe')">组内去重…</li>
    </ul>
  </teleport>
</template>

<style scoped>
.ctx-mask {
  position: fixed;
  inset: 0;
  z-index: 4000;
}

.ctx {
  position: fixed;
  z-index: 4001;
  margin: 0;
  padding: 4px;
  min-width: 200px;
  list-style: none;
  background: var(--el-bg-color-overlay);
  border: 1px solid var(--border);
  border-radius: var(--radius-sm);
  box-shadow: var(--el-box-shadow);
  font-size: 12.5px;
}

.ctx li {
  padding: 6px 10px;
  border-radius: 3px;
  cursor: pointer;
  color: var(--text);
}

.ctx li:hover {
  background: var(--accent-soft);
  color: var(--accent-deep);
}

.ctx li.sep {
  height: 1px;
  padding: 0;
  margin: 3px 6px;
  background: var(--border);
  cursor: default;
}
</style>
