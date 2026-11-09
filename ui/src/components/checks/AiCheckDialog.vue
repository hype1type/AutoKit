<script setup lang="ts">
/**
 * AI 识别规格图 → 校核文件（弹窗）。
 *
 * 流程就是 4 步：**选编号 → 选槽位 → 识别 → 看一眼改两处 → 保存**。
 * 这一层只持 UI 状态：能不能识别看 `checkAiConfig`，草稿结构与「覆盖要不要确认」
 * 全靠 Rust 那边给信号（`NEED_OVERWRITE|` 前缀），换算逻辑在 `ui/checkAi.ts`。
 *
 * 为什么表格能改：识别错的往往是某一格（`6.9` 认成 `69`、上下限颠倒）。
 * 整张重来一次要钱要时间，允许双击就地改最省事。
 */
import { computed, nextTick, ref, watch } from 'vue'
import { Connection, Document, MagicStick, Refresh, Upload } from '@element-plus/icons-vue'

import { slotImages, type SlotInfo } from '../../api/image'
import {
  checkAiConfig,
  checkAiRecognize,
  checkAiSave,
  checkAiImportText,
  checkAiTest,
  type AiConfigView,
  type AiRecognizeResult
} from '../../api/checksAi'
import type { CheckRow } from '../../api/checks'
import { confirmAction, toastError, toastOk } from '../../ui/feedback'
import { isCancelled } from '../../api/jobs'
import { useAppStore } from '../../stores/app'
import { runJob } from '../../composables/useJob'
import {
  blankNote,
  cellFromText,
  defaultSlot,
  draftColumns,
  draftRows,
  isNeedOverwrite,
  overwriteMessage,
  savedText,
  slotOptions,
  summarize,
  warningText
} from '../../ui/checkAi'

const props = defineProps<{
  modelValue: boolean
  /** 打开时带的编号（总览行给的是组里第一个编号） */
  code?: string
  /** 组键（展示用：保存会落到 `<组键>.json`） */
  group?: string
  /** 组里是否已经有校核文件（决定按钮文案） */
  hasFile?: boolean
}>()

const emit = defineEmits<{
  (e: 'update:modelValue', value: boolean): void
  (e: 'saved', row: CheckRow): void
}>()

const visible = computed({
  get: () => props.modelValue,
  set: (value: boolean) => emit('update:modelValue', value)
})

const config = ref<AiConfigView | null>(null)
const codeInput = ref('')
const slots = ref<SlotInfo[]>([])
const slot = ref('')
const note = ref('')
const result = ref<AiRecognizeResult | null>(null)
const recognizing = ref(false)
const saving = ref(false)
const loadingSlots = ref(false)
const testing = ref(false)

const options = computed(() => slotOptions(slots.value))
const columns = computed(() => draftColumns(result.value?.file ?? null))
const rows = computed(() => draftRows(result.value?.file ?? null))
const warnings = computed(() => warningText(result.value?.warnings ?? []))
const blankHint = computed(() => blankNote(result.value?.file ?? null))

/** 能不能点「识别」：配置齐 + 有编号 + 选到有图的槽位。 */
const canRecognize = computed(
  () => Boolean(config.value?.ready && codeInput.value.trim() && slot.value) && !recognizing.value
)

/** 不能识别的原因（按钮旁边直接说，省得用户点一次看一次报错）。 */
const blockReason = computed(() => {
  if (!config.value) return ''
  if (!config.value.ready) return config.value.message || '还没配置 AI 识别（设置 → AI）'
  if (!codeInput.value.trim()) return '先填一个编号'
  if (!slot.value) return '这个编号还没有可用的槽位图'
  return ''
})

async function loadSlots() {
  const code = codeInput.value.trim()
  slots.value = []
  slot.value = ''
  if (!code) return
  loadingSlots.value = true
  try {
    const bundle = await slotImages(code)
    slots.value = bundle.slots
    slot.value = defaultSlot(bundle.slots)
  } catch (err) {
    toastError(err, '读槽位图失败')
  } finally {
    loadingSlots.value = false
  }
}

/** 打开时：读配置 + 按编号取槽位。 */
watch(visible, async (open) => {
  if (!open) return
  result.value = null
  note.value = ''
  codeInput.value = (props.code ?? '').trim()
  await Promise.all([
    checkAiConfig()
      .then((value) => (config.value = value))
      .catch(() => (config.value = null)),
    loadSlots()
  ])
})

async function recognize() {
  const code = codeInput.value.trim()
  if (!code || !slot.value) return
  recognizing.value = true
  editing.value = null
  try {
    result.value = await runJob('ai', '正在识别规格图…', (id) =>
      checkAiRecognize(code, slot.value, note.value.trim(), id)
    )
    toastOk(`识别完成：${result.value.file.rows.length} 行 / ${result.value.file.columns.length} 列`)
  } catch (err) {
    // 取消不是失败：状态栏说一句就够，别弹红条吓人
    if (isCancelled(err)) useAppStore().setStatus('已取消识别', 'info')
    else toastError(err, '识别失败')
  } finally {
    recognizing.value = false
  }
}

// ---- 粘贴 JSON（网页端 AI / 手工写好的）----
const pasteOpen = ref(false)
const pasteText = ref('')
const parsing = ref(false)

/**
 * 直接把 JSON 贴进来当草稿。
 *
 * 这不是「退路」而是**另一条正路**：网页端 AI 一次就给对的时候，比在这里等
 * 两分钟强得多；贴进来之后照样走「预览 → 改格 → 保存」，落盘口径完全一样。
 */
async function importText() {
  const code = codeInput.value.trim()
  const text = pasteText.value.trim()
  if (!code || !text) return
  parsing.value = true
  try {
    result.value = await checkAiImportText(code, text)
    pasteOpen.value = false
    pasteText.value = ''
    toastOk(`已解析：${result.value.file.rows.length} 行 / ${result.value.file.columns.length} 列`)
  } catch (err) {
    toastError(err, '这段 JSON 解析不了')
  } finally {
    parsing.value = false
  }
}

/** 真发一次最小请求：地址 / key / 模型名 任一处不对，这里就能看出来，不用等识别。 */
async function testLink() {
  testing.value = true
  try {
    const text = await checkAiTest()
    toastOk(text)
  } catch (err) {
    toastError(err, '连接测试失败')
  } finally {
    testing.value = false
  }
}

// ---- 单元格就地编辑（双击进入，回车 / 失焦提交） ----
const editing = ref<{ row: number; key: string; text: string } | null>(null)

const editingText = computed({
  get: () => editing.value?.text ?? '',
  set: (value: string) => {
    if (editing.value) editing.value.text = value
  }
})

function isEditing(row: number, key: string): boolean {
  return editing.value?.row === row && editing.value?.key === key
}

async function startEdit(row: number, key: string) {
  const file = result.value?.file
  if (!file) return
  editing.value = { row, key, text: rows.value[row - 1]?.cells[key] ?? '' }
  await nextTick()
  // 同一个弹窗里只会有一个编辑框（v-if 只留当前格），直接按类名聚焦最省事
  const input = document.querySelector<HTMLInputElement>('.ai-cell-edit input')
  input?.focus()
  input?.select()
}

function commitEdit() {
  const current = editing.value
  const file = result.value?.file
  if (!current || !file) return
  const column = file.columns.find((item) => item.key === current.key)
  if (!column) {
    editing.value = null
    return
  }
  file.rows[current.row - 1][current.key] = cellFromText(current.text, column.kind)
  editing.value = null
}

function cancelEdit() {
  editing.value = null
}

// ---- 保存 ----
async function save(overwrite = false) {
  const file = result.value?.file
  const code = codeInput.value.trim()
  if (!file || !code) return
  saving.value = true
  try {
    const row = await checkAiSave(code, file, overwrite)
    toastOk(savedText(row))
    emit('saved', row)
    visible.value = false
  } catch (err) {
    // 已有文件：先问，确认后再带上 overwrite 重发
    if (!overwrite && isNeedOverwrite(err)) {
      const ok = await confirmAction(overwriteMessage(err), {
        title: '覆盖校核文件',
        danger: true,
        confirmText: '覆盖'
      })
      if (ok) await save(true)
      return
    }
    toastError(err, '保存校核文件失败')
  } finally {
    saving.value = false
  }
}
</script>

<template>
  <el-dialog
    v-model="visible"
    :title="`AI 识别校核文件${props.group ? ` · ${props.group} 组` : ''}`"
    width="960px"
    top="6vh"
    append-to-body
    :close-on-click-modal="false"
  >
    <div class="head">
      <div class="field">
        <span class="label">编号</span>
        <el-input
          v-model="codeInput"
          size="small"
          placeholder="用哪个编号的图（换编号会重新读槽位）"
          class="code"
          @change="loadSlots"
        >
          <template #append>
            <el-button :icon="Refresh" :loading="loadingSlots" @click="loadSlots" />
          </template>
        </el-input>
      </div>
      <div class="field grow">
        <span class="label">槽位</span>
        <el-radio-group v-model="slot" size="small">
          <el-radio-button
            v-for="item in options"
            :key="item.slot"
            :value="item.slot"
            :disabled="item.disabled"
          >
            {{ item.label }}<span class="hint">{{ item.hint }}</span>
          </el-radio-button>
        </el-radio-group>
      </div>
    </div>

    <div class="field note">
      <span class="label">补充说明</span>
      <el-input
        v-model="note"
        size="small"
        placeholder="可不填：例如「表格在下半部分，上方是示意图」「单位是 mm」"
      />
    </div>

    <div class="actions">
      <el-button
        type="primary"
        size="small"
        :icon="MagicStick"
        :loading="recognizing"
        :disabled="!canRecognize"
        @click="recognize"
      >
        {{ recognizing ? '识别中…' : result ? '重新识别' : '识别' }}
      </el-button>
      <el-button size="small" :icon="Connection" :loading="testing" @click="testLink">
        {{ testing ? '测试中…' : '测试连接' }}
      </el-button>
      <el-button size="small" :icon="Document" @click="pasteOpen = !pasteOpen">
        粘贴 JSON
      </el-button>
      <span v-if="blockReason" class="hint warn">{{ blockReason }}</span>
      <span v-else-if="recognizing" class="hint">
        长图会切片后分批送，几十秒到两分钟都正常；关掉弹窗也不会中断请求
      </span>
      <span v-else-if="result" class="hint">{{ summarize(result) }}</span>
    </div>

    <div v-if="pasteOpen" class="paste">
      <el-input
        v-model="pasteText"
        type="textarea"
        :rows="8"
        resize="vertical"
        placeholder="把 JSON 整段贴进来 —— 带 ``` 围栏、前后带解释、末尾多逗号都能认出来"
      />
      <div class="paste-actions">
        <span class="hint">解析口径和模型输出同一套；贴完照样能双击改格子，再保存</span>
        <span class="fill" />
        <el-button
          size="small"
          type="primary"
          :icon="MagicStick"
          :loading="parsing"
          :disabled="!pasteText.trim() || !codeInput.trim()"
          @click="importText"
        >
          解析这段 JSON
        </el-button>
      </div>
    </div>

    <template v-if="result">
      <el-alert
        v-if="warnings.length > 0"
        type="warning"
        :closable="false"
        show-icon
        class="alerts"
        title="有几处需要人看一眼"
      >
        <ul class="warn-list">
          <li v-for="(text, index) in warnings" :key="index">{{ text }}</li>
        </ul>
      </el-alert>
      <el-alert
        v-if="blankHint"
        type="info"
        :closable="false"
        show-icon
        class="alerts"
        :title="blankHint"
      />

      <div class="meta">
        <el-input v-model="result.file.meta.standard" size="small" placeholder="标准号（GB/T …）">
          <template #prepend>标准</template>
        </el-input>
        <el-input v-model="result.file.meta.part_name" size="small" placeholder="零件名">
          <template #prepend>名称</template>
        </el-input>
        <el-input v-model="result.file.meta.table_title" size="small" placeholder="表名（原图上的标题）">
          <template #prepend>表名</template>
        </el-input>
      </div>

      <div class="table-head">
        <span>{{ columns.length }} 列 · {{ rows.length }} 行</span>
        <span class="hint">双击格子可以改；空着的格子标黄，保存后这些参数判 unknown</span>
      </div>
      <el-table :data="rows" size="small" height="330" border class="preview">
        <el-table-column prop="index" label="#" width="44" align="right" />
        <el-table-column
          v-for="column in columns"
          :key="column.key"
          :label="column.title"
          min-width="104"
        >
          <template #default="{ row }">
            <el-input
              v-if="isEditing(row.index, column.key)"
              v-model="editingText"
              class="ai-cell-edit"
              size="small"
              @keydown.enter.prevent="commitEdit"
              @keydown.esc.prevent="cancelEdit"
              @blur="commitEdit"
            />
            <span
              v-else
              class="cell"
              :class="{ blank: row.blanks.includes(column.key) }"
              @dblclick="startEdit(row.index, column.key)"
            >
              {{ row.cells[column.key] || '—' }}
            </span>
          </template>
        </el-table-column>
      </el-table>
    </template>

    <template #footer>
      <div class="foot">
        <span class="hint">
          <template v-if="props.group">保存到 {{ props.group }}.json（同页共用一份）</template>
          <template v-else>保存到「编号所在组」的 json（同页共用一份）</template>
        </span>
        <span class="fill" />
        <el-button size="small" @click="visible = false">关闭</el-button>
        <el-button
          type="primary"
          size="small"
          :icon="Upload"
          :disabled="!result"
          :loading="saving"
          @click="save()"
        >
          {{ props.hasFile ? '覆盖保存' : '保存' }}
        </el-button>
      </div>
    </template>
  </el-dialog>
</template>

<style scoped>
.head {
  display: flex;
  gap: 12px;
  align-items: flex-end;
  flex-wrap: wrap;
}

.field {
  display: flex;
  flex-direction: column;
  gap: 4px;
}

.field.grow {
  flex: 1;
  min-width: 0;
}

.field.note {
  margin-top: 10px;
}

.label {
  font-size: 11.5px;
  color: var(--hint-text);
}

.code {
  width: 300px;
}

.hint {
  margin-left: 6px;
  font-size: 11px;
  color: var(--hint-text);
}

.hint.warn {
  margin-left: 10px;
  color: var(--warning-text, #b8860b);
}

.actions {
  display: flex;
  align-items: center;
  margin-top: 12px;
}

.paste {
  margin-top: 10px;
  padding: 10px;
  border: 1px solid var(--line);
  border-radius: 8px;
  background: var(--panel);
}

.paste-actions {
  display: flex;
  align-items: center;
  margin-top: 8px;
}

.fill {
  flex: 1;
}

.actions .hint {
  margin-left: 10px;
}

.alerts {
  margin-top: 10px;
}

.warn-list {
  margin: 4px 0 0;
  padding-left: 18px;
  font-size: 12px;
  line-height: 1.7;
  max-height: 96px;
  overflow: auto;
}

.meta {
  display: flex;
  gap: 8px;
  margin-top: 10px;
}

.meta :deep(.el-input) {
  flex: 1;
}

.table-head {
  display: flex;
  justify-content: space-between;
  margin: 12px 0 4px;
  font-size: 11.5px;
  color: var(--muted);
}

.preview .cell {
  display: inline-block;
  width: 100%;
  padding: 1px 2px;
  border-radius: 2px;
  cursor: text;
}

.preview .cell.blank {
  background: var(--warning-bg, rgba(230, 162, 60, 0.18));
}

.foot {
  display: flex;
  align-items: center;
  gap: 6px;
}

.fill {
  flex: 1;
}
</style>
