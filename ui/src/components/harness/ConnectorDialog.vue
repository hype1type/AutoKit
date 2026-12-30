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

import type { PartRow } from '../../api/connectorLibrary'
import type { ConnectorRow, DeviceRow, MateRow, PinRow, WireRow } from '../../api/harness'
import { checkPinTrim } from '../../ui/connectorBind'
import { alertText, confirmAction } from '../../ui/feedback'
import { deviceOptions, mateHint, mateOptions } from '../../ui/harnessPick'
import { sheetsText } from '../../ui/harnessIndex'
import { useConnectorCodes } from '../../composables/useConnectorCodes'
import { useHarnessCodes } from '../../composables/useHarnessCodes'
import { findCodeEntry } from '../../ui/connectorCode'
import ConnectorCodePicker from './ConnectorCodePicker.vue'

const props = defineProps<{
  modelValue: boolean
  /** 要编辑的那一条（null = 没选）。 */
  connector: ConnectorRow | null
  /** 接插件库里的护套。 */
  housings: PartRow[]
  /** 这条接插件所属线束的 id：配对件的值是 `线束id/接插件id`，要它才拼得出来。 */
  harnessId: string
  /** 器件表（全局）。 */
  devices: DeviceRow[]
  /** 全部线束的接插件（配对要跨线束选，所以不能只给本束的）。 */
  mates: MateRow[]
  /** 这条接插件当前的孔位行：缩孔 / 绑定更少孔型号时检查哪些孔还在用。 */
  pins?: PinRow[]
  /** 本束导线：被裁掉的孔如果还有导线引用，要拦下来。 */
  wires?: WireRow[]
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
const VIEW_SIDES = ['插合面', '接线面']
const PIN_STARTS = ['左上', '右上', '左下', '右下']
const LATCHES = ['上', '下', '左', '右', '无']

const form = ref<ConnectorRow>(empty())
const sheetsTextValue = ref('')

/** 当前接插件代号册（设置 → 接插件代号）：编号大选择器的候选与名称回填来源。 */
const { entries: codeEntries, currentBook: codeBook } = useConnectorCodes()
const { entries: harnessCodeEntries } = useHarnessCodes()
const selectedCodeEntry = computed(() => findCodeEntry(codeEntries.value, form.value.code))

/** 大选择器是否打开（方案 C：编号字段本身保持只读触发器，不动弹窗高度）。 */
const codePickerOpen = ref(false)

/** 名称是否由代号自动带出：是的话换代号时跟着更新，用户手改过就不再覆盖。 */
const nameAuto = ref(false)

/** 不在代号册里的自定义编号：切回普通输入框手输，避免选择器只认册内节点。 */
const manualCode = ref(false)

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
    remark: '',
    viewSide: '',
    pinStart: '',
    latch: ''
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
    form.value = {
      ...item,
      sheets: [...item.sheets],
      viewSide: item.viewSide ?? '',
      pinStart: item.pinStart ?? '',
      latch: item.latch ?? ''
    }
    sheetsTextValue.value = item.sheets.join('、')
    const hit = findCodeEntry(codeEntries.value, item.code)
    manualCode.value = Boolean(item.code.trim()) && !hit
    // 名称为空、或与当前代号的册内名称一致 → 视为自动带出，换号时继续跟着更新
    nameAuto.value = !item.name.trim() || (hit?.name ?? '').trim() === item.name.trim()
    codePickerOpen.value = false
    newDevice.value = false
    deviceTag.value = ''
    deviceName.value = ''
  },
  { immediate: true }
)

/**
 * 选型号时把孔数带过来，并补空着的角色。
 * 只在用户主动改型号时触发；打开弹窗不能覆盖手填的孔数。
 */
function onModelChange(model: string): void {
  const part = props.housings.find((item) => item.code === model)
  if (!part) return
  if (part.cavities) form.value.cavities = part.cavities
  if (!form.value.role.trim() && part.gender) form.value.role = part.gender
}

/** 当前绑定的护套（用于提示孔数与接插件库不一致）。 */
const selectedPart = computed(() => props.housings.find((item) => item.code === form.value.model) ?? null)
const modelCavityMismatch = computed(() => {
  const part = selectedPart.value
  return Boolean(part?.cavities && form.value.cavities !== part.cavities)
})

/** 大选择器确认：回填编号；名称空着或仍是自动带出的，就跟着带出用途，手改过不覆盖。 */
function onCodeChange(code: string): void {
  form.value.code = code
  const hit = findCodeEntry(codeEntries.value, code)
  if (hit && (!form.value.name.trim() || nameAuto.value)) {
    form.value.name = hit.name ?? ''
    nameAuto.value = true
  }
}

function clearCode(): void {
  form.value.code = ''
  codePickerOpen.value = false
}

function onNameInput(): void {
  nameAuto.value = false
}

function toggleManualCode(): void {
  manualCode.value = !manualCode.value
  codePickerOpen.value = false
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

/** 和打开时相比孔数是否变了（只用于提示增加孔数的结果）。 */
const cavitiesChanged = computed(
  () => props.connector !== null && form.value.cavities !== props.connector.cavities
)

/** 比打开时少了孔：检查会被裁掉的孔还在不在用（填过内容 / 有导线引用）。 */
const trimCheck = computed(() => {
  if (!props.connector || form.value.cavities >= props.connector.cavities) {
    return { removed: [] as string[], problems: [] as string[] }
  }
  return checkPinTrim(props.connector.id, props.pins ?? [], props.wires ?? [], form.value.cavities)
})

async function submit(): Promise<void> {
  if (trimCheck.value.problems.length) {
    await alertText(
      `不能把孔数缩到 ${form.value.cavities}：\n${trimCheck.value.problems.join('\n')}\n\n先把这些孔清空 / 解除导线引用，再缩孔。`,
      '多余孔位还在使用'
    )
    return
  }
  if (trimCheck.value.removed.length) {
    const ok = await confirmAction(
      `保存后会裁掉 ${trimCheck.value.removed.join('、')} 号孔（均为空置 / 预留，且没有导线引用）。继续吗？`,
      { title: '确认缩小孔数', danger: true, confirmText: '裁掉并保存' }
    )
    if (!ok) return
  }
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
      <div class="field code-field">
        <span>编号</span>
        <template v-if="!manualCode">
          <div class="code-control">
            <button
              type="button"
              class="code-trigger"
              :class="{ empty: !form.code, 'has-code': Boolean(form.code) }"
              aria-haspopup="dialog"
              @click="codePickerOpen = true"
            >
              <span v-if="form.code" class="code-pill">{{ form.code }}</span>
              <span class="code-text">
                {{ form.code ? selectedCodeEntry?.name || '（未填名称）' : '按分组 → 接插件选择' }}
              </span>
              <span class="code-action">选择</span>
            </button>
            <button
              v-if="form.code"
              type="button"
              class="code-clear"
              aria-label="清除编号"
              title="清除编号"
              @click="clearCode"
            >
              ×
            </button>
          </div>
        </template>
        <el-input
          v-else
          v-model="form.code"
          size="small"
          placeholder="手输编号（如 EN03、CA-01）或留空自动编号"
        />
        <span class="code-mode">
          <el-button link size="small" type="primary" @click="toggleManualCode">
            {{ manualCode ? '从代号册选择' : '手动输入新编号' }}
          </el-button>
        </span>
        <span class="code-note" :title="selectedCodeEntry?.note || ''">
          {{ selectedCodeEntry?.note ? `车型 / 配置：${selectedCodeEntry.note}` : '' }}
        </span>
      </div>
      <label class="field">
        <span>名称</span>
        <el-input
          v-model="form.name"
          size="small"
          placeholder="图纸上显示，如 顶灯 1；空 = 显示型号"
          @input="onNameInput"
        />
      </label>
      <label class="field">
        <span>孔数</span>
        <el-input-number v-model="form.cavities" size="small" :min="0" :max="200" controls-position="right" />
      </label>
      <label class="field">
        <span>型号</span>
        <el-select
          v-model="form.model"
          size="small"
          filterable
          clearable
          placeholder="暂不绑定型号"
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
        <span>角色</span>
        <el-select v-model="form.role" size="small" clearable placeholder="公 / 母">
          <el-option v-for="role in ROLES" :key="role" :label="role" :value="role" />
        </el-select>
      </label>

      <label class="field">
        <span>图纸视角</span>
        <el-select v-model="form.viewSide" size="small" clearable placeholder="未填（图上不猜）">
          <el-option v-for="item in VIEW_SIDES" :key="item" :label="item" :value="item" />
        </el-select>
      </label>
      <label class="field">
        <span>孔号起始</span>
        <el-select v-model="form.pinStart" size="small" clearable placeholder="默认左上起">
          <el-option v-for="item in PIN_STARTS" :key="item" :label="item" :value="item" />
        </el-select>
      </label>
      <label class="field">
        <span>锁扣</span>
        <el-select v-model="form.latch" size="small" clearable placeholder="未填">
          <el-option v-for="item in LATCHES" :key="item" :label="item" :value="item" />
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

    <p v-if="codeEntries.length" class="tip">
      编号候选来自 设置 → 接插件代号 的当前册「{{ codeBook?.name || codeBook?.id }}」（{{ codeEntries.length }} 条）；
      选中后会带出名称（已有自定义名称不覆盖），手动输入新编号也可以。
    </p>
    <p v-if="mateNote" class="tip">{{ mateNote }}</p>
    <p v-if="!form.model.trim()" class="tip">
      未绑定型号：当前按孔数 {{ form.cavities }} 生成孔位；之后可在这里选护套型号，
      同号孔会保留，多出 / 缺少的孔按型号孔数调整。
    </p>
    <p v-if="modelCavityMismatch" class="warn">
      型号 {{ form.model }} 在接插件库是 {{ selectedPart?.cavities }} 孔，当前填了 {{ form.cavities }} 孔
      （同型号有多孔数规格时可以这样填）。
    </p>
    <p v-if="cavitiesChanged && form.cavities > (connector?.cavities ?? 0)" class="warn">
      孔数从 {{ connector?.cavities }} 增加到了 {{ form.cavities }}：已有孔位保留，新增的孔按「空置」追加。
    </p>
    <div v-if="trimCheck.problems.length" class="warn danger">
      <p>不能把孔数缩到 {{ form.cavities }}：以下孔位还在使用</p>
      <ul>
        <li v-for="item in trimCheck.problems" :key="item">{{ item }}</li>
      </ul>
      <p>先把这些孔清空 / 解除导线引用，再缩孔。</p>
    </div>
    <p v-else-if="trimCheck.removed.length" class="warn">
      保存后会裁掉 {{ trimCheck.removed.join('、') }} 号孔（均为空置 / 预留，且没有导线引用）。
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

  <ConnectorCodePicker
    v-model="codePickerOpen"
    :entries="codeEntries"
    :harness-entries="harnessCodeEntries"
    :book-name="codeBook?.name || codeBook?.id"
    :current-code="form.code"
    @confirm="onCodeChange"
  />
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
  font-size: var(--font-size-sm);
  color: var(--muted);
}

.code-field {
  min-width: 0;
}

.code-control {
  position: relative;
  display: flex;
  height: 24px;
}

.code-trigger {
  position: relative;
  flex: 1;
  min-width: 0;
  height: 24px;
  padding: 0 34px 0 7px;
  display: flex;
  align-items: center;
  gap: 6px;
  border: 1px solid var(--border);
  border-radius: var(--radius-sm);
  background: var(--color-surface);
  color: var(--color-text);
  font: inherit;
  font-size: var(--font-size-sm);
  text-align: left;
  cursor: pointer;
  user-select: none;
  transition: border-color var(--transition-fast), box-shadow var(--transition-fast);
}

.code-trigger.has-code {
  padding-right: 54px;
}

.code-trigger:hover {
  border-color: var(--color-border-strong);
}

.code-trigger:focus-visible {
  outline: none;
  border-color: var(--accent);
  box-shadow: 0 0 0 2px var(--accent-soft);
}

.code-pill {
  flex: none;
  padding: 0 4px;
  border: 1px solid var(--color-accent-border);
  border-radius: var(--radius-micro);
  background: var(--accent-soft);
  color: var(--color-accent-soft-fg);
  font-family: var(--font-mono);
  font-size: var(--font-size-xs);
  font-weight: var(--font-weight-bold);
  line-height: 16px;
}

.code-text {
  flex: 1;
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  font-size: var(--font-size-sm);
  color: var(--color-text);
}

.code-trigger.empty .code-text {
  font-size: var(--font-size-sm);
  color: var(--color-text-placeholder);
}

.code-action {
  position: absolute;
  right: 7px;
  top: 0;
  height: 22px;
  display: inline-flex;
  align-items: center;
  font-size: var(--font-size-xs);
  font-weight: var(--font-weight-medium);
  color: var(--accent);
  pointer-events: none;
}

.code-clear {
  position: absolute;
  right: 32px;
  top: 50%;
  width: 16px;
  height: 16px;
  padding: 0;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  border: none;
  border-radius: 50%;
  background: transparent;
  color: var(--hint-text);
  font-size: var(--font-size-lg);
  line-height: 1;
  cursor: pointer;
  transform: translateY(-50%);
}

.code-clear:hover {
  background: var(--color-surface-muted);
  color: var(--color-text);
}

.code-note {
  display: block;
  height: 16px;
  line-height: 16px;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  font-size: var(--font-size-xs);
  color: var(--hint-text);
}

.code-mode {
  display: flex;
  align-items: center;
  height: 18px;
  line-height: 18px;
}

.code-mode :deep(.el-button) {
  padding: 0;
  height: auto;
  font-size: var(--font-size-xs);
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

.warn p {
  margin: 0;
}

.warn ul {
  margin: 4px 0;
  padding-left: 18px;
}

.warn.danger {
  color: var(--danger);
  border-color: var(--danger);
}

.tip {
  margin: 8px 0 0;
  font-size: var(--font-size-sm);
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
  font-size: var(--font-size-xs);
  color: var(--hint-text);
}
</style>
