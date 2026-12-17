<script setup lang="ts">
/**
 * 模板字段的类型图标。
 *
 * 预览表、检查器、字段条共用一套映射：换类型时图标跟着变，不在三个地方各写一遍。
 * 认不出的类型退回「文字」图标（core 的未知类型按文字显示，口径一致）。
 */
import { computed, type Component } from 'vue'
import {
  Aim,
  ArrowDown,
  Box,
  Calendar,
  CollectionTag,
  Connection,
  Cpu,
  Document,
  DocumentCopy,
  EditPen,
  Files,
  Grid,
  Guide,
  Histogram,
  Link,
  List,
  MagicStick,
  Memo,
  Minus,
  Notebook,
  Operation,
  Picture,
  Select,
  Share,
  Tickets
} from '@element-plus/icons-vue'

const props = defineProps<{ type: string }>()

const ICONS: Record<string, Component> = {
  文字: Document,
  长文本: Memo,
  数值: Histogram,
  日期: Calendar,
  下拉: ArrowDown,
  链接: Link,
  图片: Picture,
  附件: Files,
  标签: CollectionTag,
  选型: Operation,
  原理图: Connection,
  线束: Guide,
  分组: Grid,
  表格: Tickets,
  交叉引用: Share,
  BOM清单: List,
  小标题: EditPen,
  分隔线: Minus,
  判断: Select,
  复制: DocumentCopy,
  脚本: Cpu,
  CATIA宏: MagicStick,
  知识工程: Notebook,
  标准件: Box,
  附件盒: Aim
}

const icon = computed(() => ICONS[props.type] ?? Document)
</script>

<template>
  <component :is="icon" />
</template>