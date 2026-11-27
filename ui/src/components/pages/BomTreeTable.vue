<!--
  BOM 结构树的一张表。

  行已经由父组件摊平（`visibleTree`）—— 这里只负责画和折叠，不碰折叠状态的存储：
  状态在 `BomField` 里（换清单时要整体重置），这里 emit 回去。

  为什么单独一个文件：`BomField` 已经顶到组件行数上限（§1.2），而且「树」和「汇总表」
  是两种完全不同的骨架，混在一个文件里改哪边都要先看另一边。
-->
<script setup lang="ts">
import type { PartAssist } from '../../api/parts'
import { instanceTitle, rowCode, rowName, type TreeRow } from '../../ui/bom'
import KbProductButton from './KbProductButton.vue'

const props = defineProps<{
  /** 已按折叠状态摊平的行（收起的节点不在这里） */
  rows: TreeRow[]
  /** 零件号 → 目录信息（换标准件库名、决定挂不挂「产品」按钮） */
  infos: Record<string, PartAssist>
}>()

const emit = defineEmits<{
  toggle: [row: TreeRow]
}>()
</script>

<template>
  <div class="tree">
    <div class="trow head">
      <span class="head-cell pcode">零件号</span>
      <span class="head-cell name">名称</span>
      <span class="head-cell qty" title="一个父件下装几个（装子装配时按这个备料）">本层</span>
      <span class="head-cell qty" title="乘上祖先链的用量：整台总成实际要几个">累计</span>
    </div>
    <div v-for="row in props.rows" :key="row.path" class="trow">
      <span class="pcode" :style="{ paddingLeft: `${6 + row.depth * 12}px` }" :title="row.node.零件号">
        <span
          v-if="row.hasChildren"
          class="caret"
          :class="{ open: row.open }"
          role="button"
          tabindex="0"
          @click="emit('toggle', row)"
          @keydown.enter.prevent="emit('toggle', row)"
        >{{ row.open ? '▾' : '▸' }}</span>
        <span v-else class="caret-space" />
        <span class="pn mono">{{ row.node.零件号 || '—' }}</span>
      </span>
      <span class="name-cell">
        <span class="name" :title="rowName(row.node, props.infos)">{{ rowName(row.node, props.infos) || '—' }}</span>
        <span v-if="row.node.装配" class="asm" title="子装配：下面还有零件，合计零件数时不算它">装配</span>
        <KbProductButton v-if="rowCode(row.node, props.infos)" :code="rowCode(row.node, props.infos)" />
      </span>
      <span class="qty mono" :title="instanceTitle({ 数量: row.node.本层, 实例名: row.node.实例名 })">{{ row.node.本层 }}</span>
      <span class="qty mono total" :title="`整台总成共 ${row.node.累计} 个`">{{ row.node.累计 }}</span>
    </div>
  </div>
</template>

<style scoped>
.tree {
  display: flex;
  flex-direction: column;
  border: 1px solid var(--line);
  border-radius: 4px;
  overflow: hidden;
  min-width: 0;
}

/* 四列：零件号（带缩进）/ 名称 / 本层 / 累计 */
.trow {
  display: grid;
  grid-template-columns: minmax(104px, 1.1fr) minmax(116px, 1.6fr) 44px 52px;
  align-items: center;
  gap: 6px;
  padding: 0 8px;
  min-height: 24px;
  font-size: 12px;
  border-top: 1px solid var(--line);
}

.trow:first-child {
  border-top: 0;
  background: var(--panel);
}

.trow:nth-child(even) {
  background: var(--sheet-bg);
}

.head-cell {
  font-size: 11px;
  color: var(--muted);
}

/* 零件号格：缩进 + caret + 可省略的编号 */
.pcode {
  display: flex;
  align-items: center;
  gap: 2px;
  min-width: 0;
}

.pn {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  min-width: 0;
}

.caret {
  flex: none;
  width: 12px;
  text-align: center;
  font-size: 9px;
  color: var(--muted);
  cursor: pointer;
  user-select: none;
}

.caret:hover,
.caret.open {
  color: var(--text);
}

.caret-space {
  flex: none;
  width: 12px;
}

.name-cell {
  display: flex;
  align-items: center;
  gap: 2px;
  min-width: 0;
}

.name-cell .name {
  flex: 1;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  min-width: 0;
}

.name-cell :deep(.el-button) {
  padding: 0 4px;
  height: 20px;
  font-size: 11px;
}

/* 装配标记：小标签，跟在名称后面（不是列，不占宽度） */
.asm {
  flex: none;
  font-size: 9px;
  line-height: 1;
  padding: 2px 4px;
  border-radius: 3px;
  color: var(--muted);
  background: color-mix(in srgb, var(--border) 45%, transparent);
  white-space: nowrap;
}

.qty {
  text-align: right;
  font-weight: 600;
  color: var(--text);
}

/* 累计列再重一点：本层是备料数，累计才是整台要几个 */
.total {
  font-weight: 700;
}
</style>
