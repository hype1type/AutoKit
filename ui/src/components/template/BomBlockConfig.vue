<!--
  「BOM清单」块在模板弹窗里的配置：下拉列标题 + 候选值。

  只画 + emit，草稿仍归 `BlockEditDialog` 持有（§1.2.1）。选项最终存进块定义的
  `选项 = [列标题, 候选值...]`：老模板没有候选项时结构页不显示这一列。
-->
<script setup lang="ts">
defineProps<{
  title: string
  optionsText: string
}>()

const emit = defineEmits<{
  'update:title': [value: string]
  'update:optionsText': [value: string]
}>()
</script>

<template>
  <el-form-item label="列标题">
    <el-input
      :model-value="title"
      placeholder="下拉列的标题，空则用「分类」"
      @update:model-value="(text: string) => emit('update:title', String(text ?? ''))"
    />
  </el-form-item>
  <el-form-item label="候选值">
    <el-input
      :model-value="optionsText"
      placeholder="顿号分隔，如「自制、外购、借用」（填了才显示这一列）"
      @update:model-value="(text: string) => emit('update:optionsText', String(text ?? ''))"
    />
  </el-form-item>
</template>