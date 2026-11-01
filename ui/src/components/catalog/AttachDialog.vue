<script setup lang="ts">
/**
 * 导入图片对话框（旧版 attach.rs 的「导入图片」）。
 *
 * 挂图前可以定三件事：**文件名 / 页次 / 说明**。文件名留空就用 core 的默认名
 * （`Q676-规格.png` 这种），页次与说明会写进规格分片的「图」段里，之后
 * 详情页和 PDF 取图都能看到。
 */
import { computed, ref, watch } from 'vue'

import { attachImageFile, defaultImageName } from '../../api/image'
import { toastError, toastOk } from '../../ui/feedback'

const props = defineProps<{
  modelValue: boolean
  code: string
  slot: string
  /** 选好的源文件（绝对路径）。 */
  source: string
  /** 当前槽位已有的页次（预填，旧版就是这么做的）。 */
  currentPage: number
  /** 当前槽位已有的说明。 */
  currentNote: string
}>()

const emit = defineEmits<{
  (e: 'update:modelValue', value: boolean): void
  (e: 'done'): void
}>()

const visible = computed({
  get: () => props.modelValue,
  set: (value: boolean) => emit('update:modelValue', value)
})

const fileName = ref('')
const page = ref<number | undefined>(undefined)
const note = ref('')
const busy = ref(false)

async function reset() {
  fileName.value = ''
  note.value = props.currentNote ?? ''
  page.value = props.currentPage > 0 ? props.currentPage : undefined
  if (props.source) {
    try {
      fileName.value = await defaultImageName(props.code, props.slot, props.source)
    } catch {
      fileName.value = ''
    }
  }
}

watch(
  () => [props.modelValue, props.source],
  () => {
    if (props.modelValue) void reset()
  }
)

async function submit() {
  if (!props.source) return
  busy.value = true
  try {
    const name = await attachImageFile(
      props.code,
      props.slot,
      props.source,
      fileName.value.trim() || undefined,
      typeof page.value === 'number' && Number.isFinite(page.value) ? page.value : undefined,
      note.value.trim() || undefined
    )
    toastOk(`${props.code} · ${props.slot} 已挂图：${name}`)
    visible.value = false
    emit('done')
  } catch (err) {
    toastError(err, '挂图失败')
  } finally {
    busy.value = false
  }
}
</script>

<template>
  <el-dialog v-model="visible" title="导入图片" width="520px" align-center append-to-body>
    <el-form label-width="72px" label-position="left" size="small">
      <el-form-item label="挂到">
        <span class="mono">{{ code }} · {{ slot }}</span>
      </el-form-item>
      <el-form-item label="源文件">
        <span class="mono ellipsis" :title="source">{{ source }}</span>
      </el-form-item>
      <el-form-item label="文件名">
        <el-input v-model="fileName" placeholder="留空就用默认名（Q676-规格.png）" clearable />
      </el-form-item>
      <el-form-item label="页次">
        <el-input-number v-model="page" :min="0" :controls="false" placeholder="可选，例如 12" />
      </el-form-item>
      <el-form-item label="说明">
        <el-input v-model="note" placeholder="可选，例如 表 3" clearable />
      </el-form-item>
    </el-form>

    <template #footer>
      <span class="hint">页次和说明会写进规格分片，详情页与 PDF 取图都能看到</span>
      <el-button @click="visible = false">取消</el-button>
      <el-button type="primary" :loading="busy" @click="submit">导入</el-button>
    </template>
  </el-dialog>
</template>

<style scoped>
.ellipsis {
  max-width: 380px;
  overflow: hidden;
  white-space: nowrap;
  text-overflow: ellipsis;
}
</style>
