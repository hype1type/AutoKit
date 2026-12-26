<script setup lang="ts">
/**
 * 编辑目录条目（旧版 detail.rs 的「编辑目录条目」弹窗）。
 *
 * 四个字段一次改完：产品名称 / 采用标准 / 备注 / 页次。
 * 以前这里是三个连续 prompt，而且备注那一格因为「不能为空」的校验根本清不掉。
 */
import { computed, ref, watch } from 'vue'

import type { CatalogRow } from '../../api/catalog'
import { updateCatalogEntry } from '../../api/catalogGroup'
import { toastError, toastOk } from '../../ui/feedback'

const props = defineProps<{ modelValue: boolean; row: CatalogRow | null }>()
const emit = defineEmits<{
  (e: 'update:modelValue', value: boolean): void
  (e: 'saved', code: string): void
}>()

const visible = computed({
  get: () => props.modelValue,
  set: (value: boolean) => emit('update:modelValue', value)
})

const name = ref('')
const standard = ref('')
const remark = ref('')
const page = ref(0)
const busy = ref(false)

watch(
  () => [props.modelValue, props.row?.code],
  () => {
    if (!props.modelValue || !props.row) return
    name.value = props.row.name
    standard.value = props.row.standard
    remark.value = props.row.remark
    page.value = props.row.page
  }
)

async function submit() {
  if (!props.row) return
  if (!name.value.trim()) {
    toastError('产品名称不能为空', '保存目录条目')
    return
  }
  busy.value = true
  try {
    await updateCatalogEntry({
      code: props.row.code,
      name: name.value.trim(),
      standard: standard.value.trim(),
      remark: remark.value.trim(),
      page: Number.isFinite(page.value) ? page.value : 0
    })
    toastOk(`已更新目录条目：${props.row.code}`)
    visible.value = false
    emit('saved', props.row.code)
  } catch (err) {
    toastError(err, '保存目录条目失败')
  } finally {
    busy.value = false
  }
}
</script>

<template>
  <el-dialog v-model="visible" title="编辑目录条目" width="520px" align-center append-to-body>
    <el-form label-width="80px" label-position="left" size="small">
      <el-form-item label="编号">
        <span class="mono code">{{ row?.code }}</span>
      </el-form-item>
      <el-form-item label="产品名称" required>
        <el-input v-model="name" placeholder="产品名称" clearable />
      </el-form-item>
      <el-form-item label="采用标准">
        <el-input v-model="standard" placeholder="例如 QC/T 857—2011" clearable />
      </el-form-item>
      <el-form-item label="备注">
        <el-input v-model="remark" placeholder="可空" clearable />
      </el-form-item>
      <el-form-item label="页次">
        <el-input-number v-model="page" :min="0" :controls="false" style="width: 120px" />
        <span class="hint" style="margin-left: 8px">0 = 没记页次</span>
      </el-form-item>
    </el-form>

    <template #footer>
      <el-button @click="visible = false">取消</el-button>
      <el-button type="primary" :loading="busy" @click="submit">保存</el-button>
    </template>
  </el-dialog>
</template>

<style scoped>
.code {
  color: var(--accent-deep);
  font-weight: var(--font-weight-semibold);
}
</style>
