<script setup lang="ts">
/**
 * 打印纸面（导出 PDF 时挂到 body 上）。
 *
 * 内容照查看态的样子排：块交给 `EntryForm` 的只读态画，表格自己画一张普通的
 * `<table>` —— 界面上的表格是虚拟滚动控件（sticky 表头 + 内部滚动），打印时会被裁成
 * 一屏，不能直接复用。
 *
 * 图片块已在 `ui/printSheet.ts` 里筛掉（用户要「不带挂图」），所以这里不会去取 blob。
 */
import EntryForm from './EntryForm.vue'
import type { PrintSheet, PrintTable } from '../../ui/printSheet'

defineProps<{
  sheet: PrintSheet
  pageName: string
}>()

/** 单元格对齐（列声明里是 `left` / `center` / `right`，认不出就左对齐）。 */
function cellAlign(table: PrintTable, index: number): 'left' | 'center' | 'right' {
  const raw = table.columns[index]?.align ?? 'left'
  return raw === 'center' || raw === 'right' ? raw : 'left'
}
</script>

<template>
  <div class="sheet">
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
      />

      <table v-if="item.table" class="tbl">
        <colgroup>
          <col
            v-for="column in item.table.columns"
            :key="column.key"
            :style="{ width: `${column.width}%` }"
          />
        </colgroup>
        <thead>
          <tr>
            <th
              v-for="(column, columnIndex) in item.table.columns"
              :key="column.key"
              :style="{ textAlign: cellAlign(item.table, columnIndex) }"
            >
              {{ column.label }}<small v-if="column.unit">（{{ column.unit }}）</small>
            </th>
          </tr>
        </thead>
        <tbody>
          <tr v-for="(row, rowIndex) in item.table.rows" :key="rowIndex">
            <td
              v-for="(cell, cellIndex) in row"
              :key="cellIndex"
              :style="{ textAlign: cellAlign(item.table, cellIndex) }"
            >
              {{ cell }}
            </td>
          </tr>
        </tbody>
      </table>
    </article>
  </div>
</template>

<!--
  这里**不能加 scoped**：打印时要把应用外壳（`#app` 里的标题栏、侧栏、工具栏）整个藏掉，
  那是组件外面的东西，scoped 够不着。所以类名一律挂在 `.print-overlay` 下面，不污染别处。
-->
<style>
/* 屏幕上：一张白纸居中，扫一眼就知道 PDF 会长什么样 */
.print-overlay {
  position: fixed;
  inset: 0;
  z-index: 4000;
  overflow: auto;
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

.print-overlay .sheet {
  box-sizing: border-box;
  width: 210mm;
  min-height: 297mm;
  margin: 16px auto;
  padding: 14mm 15mm;
  background: #fff;
  box-shadow: 0 6px 24px rgb(0 0 0 / 18%);
  font-size: 12px;
  line-height: 1.65;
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

/* 「正在生成 PDF…」：只看屏幕，不上纸 */
.print-overlay .print-busy {
  position: fixed;
  right: 24px;
  bottom: 24px;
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
    position: static;
    overflow: visible;
    background: #fff;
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
}
</style>
