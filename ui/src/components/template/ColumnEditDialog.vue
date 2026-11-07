<script setup lang="ts">
/**
 * 「加一列 / 编辑列」的弹窗（从 `TemplateView.vue` 拆出来的）。
 *
 * 与块弹窗同一个套路：打开时克隆成内部草稿，确定才回传，取消就扔。
 * 「表头」在界面上写一行、多段用 `/` 分隔（旧版就是这么录的），
 * 存进 core 的 `表头` 是字符串数组。
 */
import { computed, ref, watch } from 'vue'

import type { ColumnDef } from '../../api/pages'
import { useAppStore } from '../../stores/app'
import {
  blankColumnForm,
  columnFormError,
  columnFormOf,
  columnFromForm,
  type ColumnForm
} from '../../ui/templateForms'

const props = defineProps<{
  modelValue: boolean
  /** 要编辑的列；`null` = 新增。 */
  column: ColumnDef | null
  /** 表里已经用掉的键（**不含**正在编辑的这一列），用来查重。 */
  takenKeys: string[]
}>()

const emit = defineEmits<{
  (e: 'update:modelValue', value: boolean): void
  (e: 'confirm', column: ColumnDef): void
}>()

const app = useAppStore()

const visible = computed({
  get: () => props.modelValue,
  set: (value: boolean) => emit('update:modelValue', value)
})

const alignOptions = ['居左', '居中', '居右']

const form = ref<ColumnForm | null>(null)

watch(
  () => props.modelValue,
  (open) => {
    if (!open) {
      form.value = null
      return
    }
    form.value = props.column ? columnFormOf(props.column) : blankColumnForm(props.takenKeys)
  },
  { immediate: true }
)

function confirm() {
  const target = form.value
  if (!target) return
  const column = columnFromForm(target)
  const error = columnFormError(column, props.takenKeys)
  if (error) {
    app.setStatus(error, 'error')
    return
  }
  emit('confirm', column)
  visible.value = false
}
</script>

<template>
  <el-dialog v-model="visible" :title="column ? '编辑列' : '加一列'" width="460px" align-center>
    <el-form v-if="form" label-width="72px" size="small" class="form">
      <el-form-item label="键">
        <el-input v-model="form.键" class="mono" placeholder="数据的落点，表内唯一" />
      </el-form-item>
      <el-form-item label="表头">
        <el-input v-model="form.表头文本" placeholder="多段用 / 分隔，如：对边 / s max" />
      </el-form-item>
      <el-form-item label="单位">
        <el-input v-model="form.单位" placeholder="mm（可空）" />
      </el-form-item>
      <el-form-item label="类型">
        <el-radio-group v-model="form.类型">
          <el-radio value="文字">文字</el-radio>
          <el-radio value="数值">数值</el-radio>
        </el-radio-group>
      </el-form-item>
      <el-form-item label="对齐">
        <el-radio-group v-model="form.对齐">
          <el-radio value="">跟随表</el-radio>
          <el-radio v-for="item in alignOptions" :key="item" :value="item">{{ item }}</el-radio>
        </el-radio-group>
      </el-form-item>
      <el-form-item label="宽度">
        <el-input-number v-model="form.宽度" :min="0" :step="10" controls-position="right" />
        <span class="hint inline">0 = 用统一列宽 / 默认 90px</span>
      </el-form-item>
    </el-form>
    <template #footer>
      <el-button @click="visible = false">取消</el-button>
      <el-button type="primary" @click="confirm">确定</el-button>
    </template>
  </el-dialog>
</template>

<style scoped>
.form :deep(.el-form-item) {
  margin-bottom: 10px;
}

.inline {
  margin-left: 8px;
}
</style>
