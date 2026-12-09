<script setup lang="ts">
/**
 * 接插件属性弹窗：编号 / 型号 / 孔数 / 角色 / 器件 / 配对件 / 孔号映射 / 图页 / 备注。
 *
 * 这九项以前只有「图页」在界面上有入口，其余只能直接改文件。做成弹窗而不是常驻
 * 表单：它们不是每次都要看的（改一次管很久），常驻会把孔位表挤下去 —— 而孔位表
 * 才是这一页每天要看的东西。
 *
 * **改的是副本，点「确定」才回写**。九个字段一次改坏无从恢复，取消要能取消干净。
 *
 * 型号和外键（器件 / 配对件）现在都是**自由文本 + 提示**：器件库和跨线束配对
 * 还没有可搜索的选择器，与其编一个假的，不如写清该填什么。
 */
import { computed, ref, watch } from 'vue'

import type { PartRow } from '../../api/electric'
import type { ConnectorRow } from '../../api/harness'
import { sheetsText } from '../../ui/harnessIndex'

const props = defineProps<{
  modelValue: boolean
  /** 要编辑的那一条（null = 没选）。 */
  connector: ConnectorRow | null
  /** 电器库里的护套。 */
  housings: PartRow[]
}>()

const emit = defineEmits<{
  'update:modelValue': [value: boolean]
  /** 确定：回写这条（父按索引替换草稿里那一项）。 */
  save: [row: ConnectorRow]
}>()

const ROLES = ['插头', '插座', '无线']

const form = ref<ConnectorRow>(empty())
const sheetsTextValue = ref('')

function empty(): ConnectorRow {
  return {
    id: '',
    code: '',
    deviceId: '',
    role: '',
    model: '',
    cavities: 0,
    mate: '',
    pinMap: '',
    sheets: [],
    remark: ''
  }
}

const visible = computed({
  get: () => props.modelValue,
  set: (value: boolean) => emit('update:modelValue', value)
})

// 每次打开都从那一份重新拷：上一次取消后留在表单里的东西不能带过来
watch(
  () => [props.modelValue, props.connector] as const,
  ([open, item]) => {
    if (!open || !item) return
    form.value = { ...item, sheets: [...item.sheets] }
    sheetsTextValue.value = item.sheets.join('、')
  },
  { immediate: true }
)

/** 选型号时把孔数带过来 —— 但只在用户主动改型号时，打开弹窗不能覆盖手填的孔数。 */
function onModelChange(model: string): void {
  const part = props.housings.find((item) => item.code === model)
  if (part?.cavities) form.value.cavities = part.cavities
}

/** 孔数变了，原来的孔位表就不作数了：这一句必须在保存前就看到。 */
const cavitiesChanged = computed(
  () => props.connector !== null && form.value.cavities !== props.connector.cavities
)

function submit(): void {
  const sheets = sheetsTextValue.value
    .split(/[,，、;；\s]+/)
    .map((text) => text.trim())
    .filter(Boolean)
  emit('save', { ...form.value, sheets })
  visible.value = false
}
</script>

<template>
  <el-dialog v-model="visible" title="接插件属性" width="560px" append-to-body>
    <div class="grid">
      <label class="field">
        <span>编号</span>
        <el-input v-model="form.code" size="small" placeholder="保存后自动分配 HX-0101.C01" />
      </label>
      <label class="field">
        <span>型号</span>
        <el-select
          v-model="form.model"
          size="small"
          filterable
          clearable
          placeholder="电器库里的护套"
          @change="onModelChange"
        >
          <el-option
            v-for="part in housings"
            :key="part.code"
            :label="`${part.code}（${part.cavities ?? '?'} 孔）`"
            :value="part.code"
          />
        </el-select>
      </label>

      <label class="field">
        <span>孔数</span>
        <el-input-number v-model="form.cavities" size="small" :min="0" :max="200" controls-position="right" />
      </label>
      <label class="field">
        <span>角色</span>
        <el-select v-model="form.role" size="small" clearable placeholder="公 / 母">
          <el-option v-for="role in ROLES" :key="role" :label="role" :value="role" />
        </el-select>
      </label>

      <label class="field">
        <span>器件</span>
        <el-input v-model="form.deviceId" size="small" placeholder="器件 id，空 = 对接件 / 悬空端" />
      </label>
      <label class="field">
        <span>配对件</span>
        <el-input v-model="form.mate" size="small" placeholder="线束 id/接插件 id，如 h-0002/c-0001" />
      </label>

      <label class="field wide">
        <span>孔号映射</span>
        <el-input v-model="form.pinMap" size="small" placeholder="非 1-1 才填，如 1-2,2-1" />
      </label>

      <label class="field wide">
        <span>所在图页</span>
        <el-input v-model="sheetsTextValue" size="small" placeholder="图号/页次，多个用、分隔，如 HX-0101-00/2" />
      </label>

      <label class="field wide">
        <span>备注</span>
        <el-input v-model="form.remark" size="small" type="textarea" :rows="2" />
      </label>
    </div>

    <p v-if="cavitiesChanged" class="warn">
      孔数从 {{ connector?.cavities }} 改成了 {{ form.cavities }}：保存后孔位表按新孔数重铺，
      多出来的孔是「空置」，删掉的孔连同里面的信号名一起去掉。
    </p>
    <p v-if="form.sheets.length" class="tip">
      现有 {{ form.sheets.length }} 张图页：{{ sheetsText(form.sheets) }}
    </p>

    <template #footer>
      <el-button size="small" @click="visible = false">取消</el-button>
      <el-button size="small" type="primary" @click="submit">确定</el-button>
    </template>
  </el-dialog>
</template>

<style scoped>
.grid {
  display: grid;
  grid-template-columns: 1fr 1fr;
  gap: 10px 14px;
}

.field {
  display: flex;
  flex-direction: column;
  gap: 3px;
  min-width: 0;
}

.field.wide {
  grid-column: 1 / -1;
}

.field > span {
  font-size: 12px;
  color: var(--muted);
}

.warn {
  margin: 12px 0 0;
  padding: 6px 8px;
  font-size: 12px;
  line-height: 1.6;
  color: var(--card-warn);
  background: var(--panel);
  border: 1px solid var(--border);
  border-radius: var(--radius-sm);
}

.tip {
  margin: 8px 0 0;
  font-size: 12px;
  color: var(--hint-text);
}
</style>
