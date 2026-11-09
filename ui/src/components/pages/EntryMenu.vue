<script setup lang="ts">
/**
 * 条目行的右键菜单。
 *
 * 只认「右键的是哪一条 + 摆在哪儿 + 有哪些组」，点下去要干什么全部 emit 回
 * `PageView`（查看 / 编辑 / 复制 / 导出 / 删除都要动草稿和落盘，这里拿不到）。
 *
 * teleport 到 body：清单是 `overflow: auto` 的，菜单留在里面会被裁掉。
 * 坐标由视图用 `ui/contextMenu.placeMenu` 算好（要贴边翻面），这里不重复算。
 */
import type { Entry } from '../../api/pages'

defineProps<{
  /** 菜单开着的位置；`null` 表示没开。 */
  menu: { entry: Entry; x: number; y: number } | null
  /** 已有的组名（按侧栏顺序）。 */
  groups: string[]
  /** 条目 → 组名；用来决定要不要显示「移出分组」。 */
  assign: Record<string, string>
}>()

const emit = defineEmits<{
  (e: 'act', kind: string): void
  (e: 'close'): void
}>()
</script>

<template>
  <teleport to="body">
    <div v-if="menu" class="ctx-mask" @click="emit('close')" @contextmenu.prevent="emit('close')" />
    <ul v-if="menu" class="ctx" :style="{ left: `${menu.x}px`, top: `${menu.y}px` }">
      <li @click="emit('act', 'view')">查看</li>
      <li @click="emit('act', 'edit')">编辑</li>
      <li @click="emit('act', 'duplicate')">复制副本</li>
      <li @click="emit('act', 'history')">历史记录…</li>
      <li class="sep" />
      <li class="hint-item" @click="emit('act', 'move-tip')">拖动条目可调整顺序</li>
      <li class="sep" />
      <li @click="emit('act', 'export')">导出这一条…</li>
      <li class="sep group">加入分组</li>
      <li v-if="groups.length === 0" class="hint-item">
        还没有组 —— 点侧栏「分组」先建一个
      </li>
      <li v-for="name in groups" :key="name" @click="emit('act', `group:${name}`)">
        归入「{{ name }}」
      </li>
      <li v-if="menu?.entry && assign[menu.entry.id]" @click="emit('act', 'group:')">移出分组</li>
      <li class="sep" />
      <li class="danger" @click="emit('act', 'delete')">删除…</li>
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
  min-width: 168px;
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

.ctx li.hint-item {
  font-size: 11px;
  color: var(--hint-text);
  cursor: default;
}

.ctx li.hint-item:hover {
  background: transparent;
}

.ctx li.group {
  padding: 4px 10px 2px;
  font-size: 10px;
  color: var(--hint-text);
  letter-spacing: 0.08em;
  cursor: default;
}

.ctx li.group:hover {
  background: transparent;
}

.ctx li.sep {
  height: 1px;
  padding: 0;
  margin: 3px 6px;
  background: var(--border);
  cursor: default;
}

.ctx li.danger {
  color: var(--danger);
}

.ctx li.danger:hover {
  background: var(--card-bg-duplicate);
}
</style>
