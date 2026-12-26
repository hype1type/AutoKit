<script setup lang="ts">
/**
 * 线束信息弹窗：编号 / 名称 / 图号 / 备注。
 *
 * 这四项原来在详情头部**就地编辑**（点文字变输入框、图号做成 chip 一个个改）。
 * 改成弹窗的原因：头部那两行是标题区，天天要读、但很少要改 —— 可就地编辑意味着
 * 每个字段都长着一个输入框的边框和 hover 态，读的时候一直在提示「你能改我」，
 * 反而看不出哪个是标题。弹窗把「读」和「改」分开：头部只显示，改按一下。
 *
 * **改的是副本，点「确定」才回写**：四个字段一起改坏无从恢复，取消要能取消干净。
 *
 * 编号是这条线束在图纸上的身份，空的不让提交 —— 后端也会拒，但那是在存盘之后，
 * 中间隔着一堆别的改动，提示落不到「编号」这一格上。
 */
import { computed, ref, watch } from 'vue'

import type { HarnessDoc } from '../../api/harness'

const props = defineProps<{
  modelValue: boolean
  /** 要编辑的那条线束（null = 没有）。 */
  doc: HarnessDoc | null
}>()

const emit = defineEmits<{
  'update:modelValue': [value: boolean]
  /** 确定：四个字段一起回去（父直接写进草稿）。 */
  save: [info: { code: string; name: string; drawings: string[]; remark: string }]
}>()

const form = ref({ code: '', name: '', drawingsText: '', remark: '' })

const visible = computed({
  get: () => props.modelValue,
  set: (value: boolean) => emit('update:modelValue', value)
})

// 每次打开都从那一份重新拷：上次取消后留在表单里的东西不能带过来
watch(
  () => [props.modelValue, props.doc] as const,
  ([open, doc]) => {
    if (!open || !doc) return
    form.value = {
      code: doc.code,
      name: doc.name,
      drawingsText: doc.drawings.join('、'),
      remark: doc.remark
    }
  },
  { immediate: true }
)

const codeMissing = computed(() => !form.value.code.trim())

function submit(): void {
  if (codeMissing.value) return
  const drawings = form.value.drawingsText
    .split(/[,，、;；\s]+/)
    .map((text) => text.trim())
    .filter(Boolean)
  emit('save', {
    code: form.value.code.trim(),
    name: form.value.name.trim(),
    drawings,
    remark: form.value.remark
  })
  visible.value = false
}
</script>

<template>
  <el-dialog v-model="visible" title="线束信息" width="520px" append-to-body>
    <div class="form">
      <label class="field">
        <span>线束号 <em>必填</em></span>
        <el-input v-model="form.code" size="small" placeholder="EN / CA / IP（见设置 → 线束代号）" />
      </label>
      <label class="field">
        <span>名称</span>
        <el-input v-model="form.name" size="small" placeholder="前舱线束" />
      </label>
      <label class="field">
        <span>图号</span>
        <el-input
          v-model="form.drawingsText"
          size="small"
          placeholder="图号/页次，多个用、分隔，如 HX-0101-00/2"
        />
      </label>
      <label class="field">
        <span>备注</span>
        <el-input v-model="form.remark" size="small" type="textarea" :rows="2" />
      </label>
    </div>

    <p v-if="codeMissing" class="warn">线束号不能为空：它是这条线束在图纸上的身份。</p>

    <template #footer>
      <el-button size="small" @click="visible = false">取消</el-button>
      <el-button size="small" type="primary" :disabled="codeMissing" @click="submit">
        确定
      </el-button>
    </template>
  </el-dialog>
</template>

<style scoped>
.form {
  display: flex;
  flex-direction: column;
  gap: 10px;
}

.field {
  display: flex;
  flex-direction: column;
  gap: 3px;
  min-width: 0;
}

.field > span {
  font-size: var(--font-size-sm);
  color: var(--muted);
}

.field em {
  font-style: normal;
  color: var(--card-warn);
}

.warn {
  margin: 12px 0 0;
  padding: 6px 8px;
  font-size: var(--font-size-sm);
  line-height: 1.6;
  color: var(--card-warn);
  background: var(--panel);
  border: 1px solid var(--border);
  border-radius: var(--radius-sm);
}
</style>
