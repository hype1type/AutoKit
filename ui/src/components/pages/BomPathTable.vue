<!--
  BOM 路径页：整棵树摊平，一行一个件，右边按钮打开它**所在的文件夹**。

  用途只有一个 —— **核对路径**：这个件到底指到哪个目录、有没有指到别人的本地目录、
  同一个零件号是不是从两个不同的文件来的。所以这一页：

  * 行序 = 结构页的顺序（产品在前、它的零件紧随其后），不按零件号合并、不排序；
  * 不受折叠影响（`pathRows` 一次铺全），核对时没人愿意一层层点开；
  * **没有图纸 / 数模两列**（用户明说的）：那两列是「系统里传了没有」，属于结构页；
    这一页要的是「文件在哪」，两件事混在一张表里会互相挤掉。

  同一个零件号指向两个文件时，路径格里第一条带 `+N` 角标，悬停看全部
  —— 这正是要人去核对的那种情况，合并成一条等于把问题藏起来。
-->
<script setup lang="ts">
import type { PartAssist } from '../../api/parts'
import { pathsOf, rowName, type PathRow } from '../../ui/bom'

const props = defineProps<{
  /** 整棵树摊平的行（结构页顺序，所有层级都在） */
  rows: PathRow[]
  /** 零件号 → 目录信息（标准件行换成库存名，和另外两张表同一口径） */
  infos: Record<string, PartAssist>
}>()

const emit = defineEmits<{
  /** 打开这一行的件所在文件夹；父组件负责调后端 + 报错 */
  open: [path: string]
}>()

/** 这一行要显示的那条路径（没有就空串：按钮跟着不出现）。 */
function firstPath(row: PathRow): string {
  return pathsOf(row.node)[0] ?? ''
}

/** 悬停：把同一行的所有路径都列出来（两条以上说明有同号不同文件，要核对）。 */
function pathTitle(row: PathRow): string {
  const list = pathsOf(row.node)
  if (list.length === 0) return '这一行没读到文件路径（重读一次试试）'
  return list.join('\n')
}
</script>

<template>
  <div class="paths">
    <div class="prow head">
      <span class="head-cell no">序号</span>
      <span class="head-cell pcode">零件号</span>
      <span class="head-cell name">名称</span>
      <span class="head-cell path">路径</span>
      <span class="head-cell act" />
    </div>
    <div v-for="(row, index) in props.rows" :key="row.path" class="prow">
      <span class="no mono">{{ index + 1 }}</span>
      <!-- 缩进按层数加深：一眼看出这个是总成下面第几层的件 -->
      <span class="pcode" :style="{ paddingLeft: `${6 + row.depth * 12}px` }" :title="row.node.零件号">
        <span class="pn mono">{{ row.node.零件号 || '—' }}</span>
      </span>
      <span class="name-cell">
        <span class="name" :title="rowName(row.node, props.infos)">{{ rowName(row.node, props.infos) || '—' }}</span>
        <span v-if="row.node.装配" class="asm" title="子装配：下面还有零件">装配</span>
      </span>
      <span class="path-cell" :title="pathTitle(row)">
        <span v-if="firstPath(row)" class="path mono">{{ firstPath(row) }}</span>
        <span v-else class="dash">—</span>
        <span
          v-if="pathsOf(row.node).length > 1"
          class="more"
          :title="pathTitle(row)"
        >+{{ pathsOf(row.node).length - 1 }}</span>
      </span>
      <span class="act">
        <el-button
          v-if="firstPath(row)"
          size="small"
          text
          title="在资源管理器里打开这个零件所在的文件夹"
          @click="emit('open', firstPath(row))"
        >
          打开
        </el-button>
        <span v-else class="dash">—</span>
      </span>
    </div>
  </div>
</template>

<style scoped>
.paths {
  display: flex;
  flex-direction: column;
  border: 1px solid var(--b-line, var(--border));
  border-radius: var(--radius-control);
  overflow-x: auto;
  overflow-y: hidden;
  min-width: 0;
  background: var(--panel);
}

/* 五列：序号 / 零件号 / 名称 / 路径（吃掉剩余宽度）/ 按钮 */
.prow {
  display: grid;
  grid-template-columns: 42px minmax(130px, 1fr) minmax(160px, 1.3fr) minmax(280px, 4.2fr) 56px;
  align-items: center;
  gap: 8px;
  padding: 0 10px;
  /* 窗口太窄时保底横滚；正常宽度下路径列拿最多的余量 */
  min-width: 760px;
  min-height: 38px;
  font-size: var(--font-size-sm);
  border-top: 1px solid var(--b-line, var(--border));
}

.prow:first-child {
  border-top: 0;
  min-height: 30px;
  background: var(--b-sheet, var(--sheet-bg));
}

/* 隔行浅底：路径页常有几百行，不隔行很容易串行 */
.prow:not(:first-child):nth-child(odd) {
  background: var(--b-sheet, var(--sheet-bg));
}

.prow:not(:first-child):hover {
  background: var(--b-hover, var(--row-hover));
}

.head-cell {
  font-size: var(--font-size-xs);
  color: var(--muted);
  font-weight: var(--font-weight-medium);
}

.no {
  text-align: right;
  color: var(--muted);
  font-size: var(--font-size-xs);
}

.pcode {
  display: flex;
  align-items: center;
  min-width: 0;
}

.pn {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  min-width: 0;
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

/* 装配标记：小标签，跟在名称后面（不是列，不占宽度） */
.asm {
  flex: none;
  font-size: inherit;
  line-height: 1.2;
  padding: 1px 4px;
  border-radius: var(--radius-micro);
  color: var(--muted);
  background: var(--b-chip-bg, var(--row-hover));
  white-space: nowrap;
}

/* 路径格：完整折行显示，不再用省略号藏掉后半段；悬停仍可看同号的全部路径 */
.path-cell {
  display: flex;
  align-items: center;
  gap: 4px;
  min-width: 0;
}

.path-cell .path {
  flex: 1;
  min-width: 0;
  white-space: normal;
  overflow-wrap: anywhere;
  word-break: break-all;
  line-height: 1.45;
  padding: 4px 0;
  color: var(--text);
}

/* 同零件号指向多个文件：右边一个小角标，不占多少地方但一眼看得出来 */
.more {
  flex: none;
  font-size: 9px;
  line-height: 1;
  padding: 2px 4px;
  border-radius: var(--radius-micro);
  color: var(--color-warning);
  background: color-mix(in srgb, var(--color-warning) 12%, transparent);
  white-space: nowrap;
}

.act {
  display: flex;
  align-items: center;
  justify-content: flex-end;
  min-width: 0;
}

.act :deep(.el-button) {
  padding: 0 4px;
  height: 20px;
  font-size: var(--font-size-xs);
}

.dash {
  color: var(--muted);
  font-size: var(--font-size-2xs);
}
</style>
