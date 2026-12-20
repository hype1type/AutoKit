<script setup lang="ts">
/**
 * 打印纸面（导出 PDF 时挂到 body 上）。
 *
 * 内容照查看态的样子排：块交给 `EntryForm` 的只读态画，表格自己画一张普通的
 * `<table>` —— 界面上的表格是虚拟滚动控件（sticky 表头 + 内部滚动），打印时会被裁成
 * 一屏，不能直接复用。
 *
 * 哪些块上纸由 `ui/printSheet.ts` 的隐藏集合决定（默认全部上纸）；这里只画传进来的
 * `sheet.blocks`，不再自己判断块类型。
 */
import { computed } from 'vue'

import EntryForm from './EntryForm.vue'
import PrintTableBlock from './PrintTableBlock.vue'
import type { PrintSheet } from '../../ui/printSheet'

const props = defineProps<{
  sheet: PrintSheet
  pageName: string
  /** 模板排版预览里打开：纸面上的块给拖宽手柄（PDF 导出本身不传）。 */
  resizable?: boolean
}>()

const emit = defineEmits<{
  /** 拖完分隔条：一对「块键 + 新栏数」，模板预览拿去改模板草稿。 */
  (e: 'resize', pairs: { 键: string; cols: number }[]): void
}>()

/**
 * 模板有块但被侧边栏全部隐藏、又没表格时，纸上只剩页头和一堆空条目 ——
 * 这时只写一句空态。模板本来就没有块（`totalBlocks === 0`）时保持原样（只画条目名）。
 */
const allBlocksHidden = computed(() => {
  const hasTable = props.sheet.entries.some(
    (item) => item.table !== null || (item.tables?.length ?? 0) > 0
  )
  return props.sheet.totalBlocks > 0 && props.sheet.blocks.length === 0 && !hasTable
})
</script>

<template>
  <div class="sheet" data-scheme="D">
    <header class="head">
      <h1>{{ sheet.pageTitle || '（未命名页）' }}</h1>
      <div class="meta">
        <span v-if="sheet.templateName">{{ sheet.templateName }}</span>
        <span>导出 {{ sheet.time }}</span>
        <span v-if="!sheet.single">共 {{ sheet.entries.length }} 条</span>
      </div>
      <p v-if="sheet.note" class="note">{{ sheet.note }}</p>
    </header>

    <p v-if="sheet.entries.length === 0" class="empty">这一页还没有条目。</p>
    <p v-else-if="allBlocksHidden" class="empty">当前页面没有可上纸的块。</p>

    <template v-else>
      <article v-for="(item, index) in sheet.entries" :key="item.entry.id" class="entry">
        <h2>
          <span class="no">{{ index + 1 }}</span>
          <span class="name">{{ item.title }}</span>
        </h2>

        <!-- 必须写 `:readonly="true"`：简写 `readonly` 到这个 prop 上是**空字符串**，
             `EntryForm` 里判的是 `readonly === true`，会被当成编辑态 -->
        <EntryForm
          :page-name="pageName"
          :entry="item.entry"
          :blocks="sheet.blocks"
          :orphans="[]"
          :readonly="true"
          :sectioned="true"
          :resizable="resizable === true"
          @resize="(pairs) => emit('resize', pairs)"
        />

        <PrintTableBlock v-if="item.table" :table="item.table" />
        <PrintTableBlock
          v-for="(table, tIndex) in item.tables ?? []"
          :key="`t${tIndex}`"
          :table="table"
        />
      </article>
    </template>
  </div>
</template>

<!--
  这里**不能加 scoped**：打印时要把应用外壳（`#app` 里的标题栏、侧栏、工具栏）整个藏掉，
  那是组件外面的东西，scoped 够不着。所以类名一律挂在 `.print-overlay` 下面，不污染别处。
-->
<style>
/*
 * 屏幕上：左侧 PDF 版面大纲（方案 B）+ 右侧白纸，扫一眼就知道 PDF 会长什么样。
 * 侧栏宽度用 `--print-side-w` 传给侧栏和底部预览条 —— 收起时改成 0，预览条就自动回到整屏居中。
 */
.print-overlay {
  --print-side-w: 288px;
  position: fixed;
  inset: 0;
  z-index: 4000;
  display: flex;
  overflow: hidden;
  background: #e9ecf1;
  /* 打印一律浅色：用户可能开着深色主题，纸上不该出现黑底 */
  --bg: #ffffff;
  --panel: #ffffff;
  --sheet-bg: #ffffff;
  --border: #c9ced6;
  --text: #1f2430;
  --muted: #5b6270;
  --hint-text: #8a919c;
  --row-hover: transparent;
  --accent: #4a69bd;
  --accent-soft: #eef1f8;
  color: #1f2430;
}

.print-overlay.side-collapsed {
  --print-side-w: 0px;
}

.print-overlay.side-collapsed .print-side {
  display: none;
}

.print-stage {
  position: relative;
  flex: 1;
  min-width: 0;
  min-height: 0;
  overflow: auto;
  padding: 12px 0 104px;
  background: #e9ecf1;
}

.print-stage-meta {
  display: flex;
  align-items: center;
  gap: 5px;
  width: fit-content;
  height: 24px;
  margin: 0 0 6px 16px;
  padding: 0 8px;
  border: 1px solid #e0e5ee;
  border-radius: 4px;
  background: rgba(255, 255, 255, 0.9);
  box-shadow: 0 1px 3px rgba(25, 35, 55, 0.04);
  color: #697589;
  font-size: 9.4px;
  line-height: 1;
  white-space: nowrap;
}

.print-stage-meta b {
  color: #3b4557;
  font-weight: 600;
}

.print-stage-meta i {
  color: #c8d1df;
  font-style: normal;
}

.stage-dot {
  width: 5px;
  height: 5px;
  border-radius: 50%;
  background: #4a69bd;
  flex: none;
}

.print-side-fab {
  position: fixed;
  top: 16px;
  left: 16px;
  z-index: 4003;
  display: inline-flex;
  align-items: center;
  gap: 6px;
  height: 32px;
  padding: 0 10px;
  border: 1px solid #c6d5f3;
  border-radius: 5px;
  background: #fff;
  color: #34509b;
  box-shadow: 0 4px 14px rgba(25, 35, 55, 0.1);
  font-family: 'Microsoft YaHei UI', 'Microsoft YaHei', system-ui, sans-serif;
  font-size: 10.5px;
  font-weight: 650;
  white-space: nowrap;
  cursor: pointer;
}

.print-side-fab em {
  display: inline-flex;
  align-items: center;
  height: 16px;
  padding: 0 4px;
  border: 1px solid #c6d5f3;
  border-radius: 3px;
  background: #eaf0fb;
  color: #34509b;
  font-family: Consolas, 'Cascadia Mono', 'Courier New', monospace;
  font-size: 9.5px;
  font-style: normal;
  line-height: 1;
}

.print-overlay .sheet {
  box-sizing: border-box;
  width: 210mm;
  /*
   * 不要 max-width:100%：窗口窄时纸被压窄，列的换行位置就和 A4 实际导出的不一样了。
   * 纸永远按 210mm 画，窗口不够宽时由 `.print-stage` 横向滚动。
   */
  flex: none;
  min-height: 297mm;
  margin: 0 auto 16px;
  padding: 14mm 15mm;
  background: #fff;
  box-shadow: 0 6px 24px rgb(0 0 0 / 18%);
  font-size: 12px;
  line-height: 1.65;
}

@media (max-width: 1280px) {
  .print-overlay {
    --print-side-w: 266px;
  }
}

@media (max-width: 1020px) {
  .print-stage {
    padding-right: 12px;
    padding-left: 12px;
  }

  .print-stage-meta {
    margin-left: 0;
  }
}

.print-overlay .head {
  margin-bottom: 14px;
  padding-bottom: 8px;
  border-bottom: 2px solid #1f2430;
}

.print-overlay .head h1 {
  margin: 0;
  font-size: 19px;
  font-weight: 700;
  line-height: 1.3;
}

.print-overlay .meta {
  display: flex;
  flex-wrap: wrap;
  gap: 4px 14px;
  margin-top: 4px;
  color: #5b6270;
  font-size: 11px;
}

.print-overlay .note {
  margin: 6px 0 0;
  color: #5b6270;
  font-size: 11px;
  white-space: pre-wrap;
}

.print-overlay .empty {
  color: #8a919c;
}

/* 每条之间留一道空隙，但不要横线：界面上也不是每条都有分隔线 */
.print-overlay .entry {
  margin-top: 16px;
}

.print-overlay .entry + .entry {
  margin-top: 22px;
}

.print-overlay .entry h2 {
  display: flex;
  gap: 6px;
  align-items: baseline;
  margin: 0 0 6px;
  font-size: 14px;
  font-weight: 700;
  /* 标题不能落在页底孤零零一行 */
  break-after: avoid;
  page-break-after: avoid;
}

.print-overlay .entry h2 .no {
  min-width: 18px;
  color: #5b6270;
  font-weight: 600;
  text-align: right;
}

.print-overlay .entry h2 .name {
  min-width: 0;
  word-break: break-word;
}

.print-overlay .tbl {
  width: 100%;
  margin-top: 8px;
  border-collapse: collapse;
  table-layout: fixed;
  font-size: 11px;
}

.print-overlay .tbl th,
.print-overlay .tbl td {
  padding: 3px 5px;
  border: 1px solid #c9ced6;
  vertical-align: top;
  word-break: break-word;
  overflow-wrap: anywhere;
}

.print-overlay .tbl th {
  background: #f2f4f7;
  font-weight: 600;
}

.print-overlay .tbl th small {
  margin-left: 2px;
  color: #5b6270;
  font-weight: 400;
}

.print-overlay .tbl tr {
  break-inside: avoid;
  page-break-inside: avoid;
}

/* 表格跨页时表头要跟着到下一张纸上 */
.print-overlay .tbl thead {
  display: table-header-group;
}

/*
 * BOM 的提示在界面上可以折起来，纸上没有「点开」这回事 —— 一律全列：
 * 折起那一行隐掉，列表强制显示、去掉内部滚动（否则超出一屏的被裁掉）。
 * 屏幕上的预览也按纸面走，所见即所得。
 *
 * 要 !important：`BomField.css` 是 scoped，选择器带 `[data-v-…]`，样式顺序又不保证，
 * 两边特异性打平时谁在后面谁赢 —— 折起的提示会凭空消失，或者被裁掉半截。
 */
.print-overlay .warn-toggle {
  display: none !important;
}

.print-overlay .warn-list.folded {
  display: flex !important;
}

.print-overlay .warn-list {
  max-height: none !important;
  overflow: visible !important;
}

/* 「正在生成 PDF…」：只看屏幕，不上纸 */
.print-overlay .print-busy {
  position: fixed;
  right: 24px;
  bottom: 24px;
  z-index: 4005;
  padding: 8px 14px;
  border-radius: 6px;
  background: #1f2430;
  box-shadow: 0 4px 14px rgb(0 0 0 / 22%);
  color: #fff;
  font-size: 12px;
}

@media print {
  /* 只留纸面：标题栏 / 侧栏 / 工具栏 / 弹层统统不上纸 */
  #app,
  .el-overlay,
  .el-popper {
    display: none !important;
  }

  html,
  body {
    width: auto;
    height: auto;
    margin: 0;
    padding: 0;
    background: #fff;
  }

  .print-overlay {
    display: block;
    position: static;
    overflow: visible;
    background: #fff;
  }

  /* 侧边栏、纸面信息条、收起后的展开按钮都只是屏幕上的操作外壳，一律不上纸 */
  .print-side,
  .print-stage-meta,
  .print-side-fab {
    display: none !important;
  }

  .print-stage {
    display: block;
    overflow: visible;
    padding: 0;
    background: transparent;
  }

  /*
   * 纸面上一律不许出现按钮：查看态的块里仍有操作入口（BOM 的「结构 / 汇总」
   * 「全展开」、字段上的复制 / 打开链接…）。它们被点不了是一回事，被打出来
   * 一排灰框是另一回事。勾选框留着 —— 勾没勾本身是内容（比如「已校对」）。
   */
  .print-overlay button,
  .print-overlay .el-button,
  .print-overlay .el-switch,
  .print-overlay .seg {
    display: none !important;
  }

  /* 附件块的文件名本身就是个 <button>（屏幕上点它用默认程序打开），在纸上是内容，不能跟着操作按钮藏 */
  .print-overlay .attach button.name {
    display: inline-block !important;
  }

  .print-overlay .sheet {
    width: auto;
    min-height: 0;
    margin: 0;
    padding: 0;
    box-shadow: none;
  }

  /* 边距交给 @page：写在 .sheet 的 padding 上只有第一页和最后一页吃得到，中间几页会顶天立地 */
  @page {
    size: A4;
    margin: 14mm 15mm;
  }

  .print-overlay .print-busy {
    display: none !important;
  }

  /* 预览工具条整条隐掉：里面虽然都是 button（上面已隐），但外壳的圆角背景
     和 padding 还在，会在第一页顶上压出一块深色 */
  .print-overlay .preview-bar {
    display: none !important;
  }
}
</style>
