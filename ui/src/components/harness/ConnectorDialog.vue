<script setup lang="ts">
/**
 * 接插件属性弹窗：编号 / 名称 / 型号 / 孔数 / 角色 / 器件 / 配对件 / 孔号映射 / 图页 / 备注。
 *
 * 这九项以前只有「图页」在界面上有入口，其余只能直接改文件。做成弹窗而不是常驻
 * 表单：它们不是每次都要看的（改一次管很久），常驻会把孔位表挤下去 —— 而孔位表
 * 才是这一页每天要看的东西。
 *
 * **改的是副本，点「确定」才回写**。九个字段一次改坏无从恢复，取消要能取消干净。
 *
 * 器件与配对件是**选择器**，不是文本框：这两个值都是内部 id（`d-0003` /
 * `h-0002/c-0001`），要人背 id 就是把人当索引 —— 填错了不报错，只在追路径时
 * 表现为「这根线就到这儿」。候选与兜底在 `ui/harnessPick.ts`（纯函数，可单测）。
 *
 * 唯一的例外是「新建器件」：器件是全局实体，落在 `devices.json`，**不随本弹窗
 * 取消**。所以它放在表单的框外面，并写明立即生效。
 */
import { computed, ref, watch } from 'vue'

import type { PartRow } from '../../api/electric'
import type { ConnectorRow, DeviceRow, MateRow } from '../../api/harness'
import { deviceOptions, mateHint, mateOptions } from '../../ui/harnessPick'
import { sheetsText } from '../../ui/harnessIndex'

const props = defineProps<{
  modelValue: boolean
  /** 要编辑的那一条（null = 没选）。 */
  connector: ConnectorRow | null
  /** 电器库里的护套。 */
  housings: PartRow[]
  /** 这条接插件所属线束的 id：配对件的值是 `线束id/接插件id`，要它才拼得出来。 */
  harnessId: string
  /** 器件表（全局）。 */
  devices: DeviceRow[]
  /** 全部线束的接插件（配对要跨线束选，所以不能只给本束的）。 */
  mates: MateRow[]
  /**
   * 新建一台器件，返回建好的那条（失败返回 null，由它自己提示）。
   *
   * 以函数形式传下来：弹窗只调用、不持器件表，也不自己调命令 ——
   * 和块表单的 `EntryFieldApi` 一个口径。
   */
  createDevice: (tag: string, name: string) => Promise<DeviceRow | null>
}>()

const emit = defineEmits<{
  'update:modelValue': [value: boolean]
  /** 确定：回写这条（父按索引替换草稿里那一项）。 */
  save: [row: ConnectorRow]
}>()

const ROLES = ['插头', '插座', '无线']

const form = ref<ConnectorRow>(empty())
const sheetsTextValue = ref('')

/** 新建器件那一小段（只在动手时才展开，不占常态版面）。 */
const newDevice = ref(false)
const deviceTag = ref('')
const deviceName = ref('')

function empty(): ConnectorRow {
  return {
    id: '',
    code: '',
    name: '',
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

/**
 * 自己这条的配对键（`h-0001/c-0003`）。
 *
 * 用 props 里的 id，不用表单里的：id 在弹窗里改不了，而新加的接插件还没有 id ——
 * 那时拼不出键，候选里也就没有「自己」需要排除。
 */
const selfKey = computed(() => {
  const id = props.connector?.id.trim() ?? ''
  const harness = props.harnessId.trim()
  return id && harness ? `${harness}/${id}` : ''
})

const deviceItems = computed(() => deviceOptions(props.devices, form.value.deviceId))
const mateItems = computed(() => mateOptions(props.mates, selfKey.value, form.value.mate))
const mateNote = computed(() => mateHint(props.mates, selfKey.value, form.value.mate))

// 每次打开都从那一份重新拷：上一次取消后留在表单里的东西不能带过来
watch(
  () => [props.modelValue, props.connector] as const,
  ([open, item]) => {
    if (!open || !item) return
    form.value = { ...item, sheets: [...item.sheets] }
    sheetsTextValue.value = item.sheets.join('、')
    newDevice.value = false
    deviceTag.value = ''
    deviceName.value = ''
  },
  { immediate: true }
)

/** 选型号时把孔数带过来 —— 但只在用户主动改型号时，打开弹窗不能覆盖手填的孔数。 */
function onModelChange(model: string): void {
  const part = props.housings.find((item) => item.code === model)
  if (part?.cavities) form.value.cavities = part.cavities
}

async function saveNewDevice(): Promise<void> {
  const saved = await props.createDevice(deviceTag.value, deviceName.value)
  if (!saved) return
  // 建完就挂上：人点「新建器件」就是为了给这一条用
  form.value.deviceId = saved.id
  newDevice.value = false
  deviceTag.value = ''
  deviceName.value = ''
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
        <span>名称</span>
        <el-input v-model="form.name" size="small" placeholder="图纸上显示，如 顶灯 1；空 = 显示型号" />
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
        <el-select
          v-model="form.deviceId"
          size="small"
          filterable
          clearable
          placeholder="空 = 对接件 / 悬空端"
        >
          <el-option
            v-for="item in deviceItems"
            :key="item.value"
            :label="item.label"
            :value="item.value"
            :disabled="item.gone"
          />
        </el-select>
      </label>
      <div class="field">
        <span>配对件</span>
        <el-select
          v-model="form.mate"
          size="small"
          filterable
          clearable
          placeholder="跨线束选另一头的接插件"
        >
          <el-option
            v-for="item in mateItems"
            :key="item.value"
            :label="item.label"
            :value="item.value"
            :disabled="item.gone"
          />
        </el-select>
      </div>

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

    <p v-if="mateNote" class="tip">{{ mateNote }}</p>
    <p v-if="cavitiesChanged" class="warn">
      孔数从 {{ connector?.cavities }} 改成了 {{ form.cavities }}：保存后孔位表按新孔数重铺，
      多出来的孔是「空置」，删掉的孔连同里面的信号名一起去掉。
    </p>
    <p v-if="form.sheets.length" class="tip">
      现有 {{ form.sheets.length }} 张图页：{{ sheetsText(form.sheets) }}
    </p>

    <div class="create">
      <template v-if="newDevice">
        <el-input v-model="deviceTag" size="small" placeholder="位号 A1 / K3 / M12" />
        <el-input v-model="deviceName" size="small" placeholder="名称（可空）" />
        <el-button size="small" type="primary" @click="saveNewDevice">建</el-button>
        <el-button size="small" link @click="newDevice = false">取消</el-button>
        <p class="create-note">会立即存进器件表：本弹窗点「取消」不撤销它。</p>
      </template>
      <el-button v-else size="small" link @click="newDevice = true">
        器件表里没有这台电器？新建一条
      </el-button>
    </div>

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

.create {
  display: flex;
  align-items: center;
  gap: 6px;
  flex-wrap: wrap;
  margin-top: 12px;
  padding-top: 10px;
  border-top: 1px dashed var(--border);
}

.create :deep(.el-input) {
  width: 150px;
}

.create-note {
  flex-basis: 100%;
  margin: 2px 0 0;
  font-size: 11px;
  color: var(--hint-text);
}
</style>
