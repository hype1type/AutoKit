<script setup lang="ts">
/**
 * 新建工具页向导（旧版 tools/pages/wizard.rs）。
 *
 * 旧版的规矩：**工具页的模板在建成的那一刻就锁定**（`Template::locked`），
 * 之后「数据模板」页只能看不能改 —— 字段中途变了，之前录的条目就有一半对不上
 * 表单。所以字段只能在这里定一次，界面把这句话写在按钮旁边。
 *
 * 提交后后端 `create_tool_page` 一次建好：页面 + 随页锁定的模板。
 */
import { computed, onMounted, ref } from 'vue'
import { Delete, Plus } from '@element-plus/icons-vue'

import { blockKinds, createToolPage, type BlockDef } from '../../api/pages'
import { useAppStore } from '../../stores/app'
import { toast, toastError, toastOk } from '../../ui/feedback'
import { PAGE_PREFIX } from '../../views/registry'

const props = defineProps<{ modelValue: boolean }>()
const emit = defineEmits<{ (e: 'update:modelValue', value: boolean): void }>()

const app = useAppStore()
const visible = computed({
  get: () => props.modelValue,
  set: (value: boolean) => emit('update:modelValue', value)
})

interface FieldDraft {
  label: string
  kind: string
  required: boolean
  width: string
  /** 下拉候选值（逗号分隔） */
  options: string
}

const pageName = ref('')
const note = ref('')
const withTable = ref(false)
const submitting = ref(false)
const kinds = ref<string[]>([])
const fields = ref<FieldDraft[]>([
  { label: '名称', kind: '文字', required: true, width: '半栏', options: '' },
  { label: '备注', kind: '长文本', required: false, width: '整栏', options: '' }
])

/** 各类型块的默认占宽 —— 与 core 的 `BlockDef::with_layout_defaults` 一致。 */
function defaultWidth(kind: string): string {
  if (['小标题', '分隔线', '长文本', '图片', '附件', '标签', 'BOM清单', '三维线束'].includes(kind)) {
    return '整栏'
  }
  return '半栏'
}

function onKindChange(field: FieldDraft) {
  field.width = defaultWidth(field.kind)
}

function addField(kind = '文字') {
  fields.value.push({ label: '', kind, required: false, width: defaultWidth(kind), options: '' })
}

function removeField(index: number) {
  fields.value.splice(index, 1)
}

function moveField(index: number, delta: number) {
  const next = index + delta
  if (next < 0 || next >= fields.value.length) return
  const list = fields.value
  const [item] = list.splice(index, 1)
  list.splice(next, 0, item)
}

const hasInput = computed(() =>
  fields.value.some((field) => !['小标题', '分隔线'].includes(field.kind))
)

async function submit() {
  const name = pageName.value.trim()
  if (!name) {
    toast('先给工具页起个名字', 'error')
    return
  }
  if (!hasInput.value) {
    toast('至少加一个要录入的字段（小标题、分隔线只是排版）', 'error')
    return
  }
  submitting.value = true
  try {
    // 键就是显示名（重名的加序号）——与旧版 wizard_confirm 一致
    const used: string[] = []
    const blocks: BlockDef[] = fields.value.map((field) => {
      const base = field.label.trim() || field.kind
      let key = base
      let n = 2
      while (used.includes(key)) {
        key = `${base}${n}`
        n += 1
      }
      used.push(key)
      return {
        键: key,
        显示名: base,
        类型: field.kind,
        分组: '',
        占宽: field.width,
        必填: field.required,
        单位: '',
        选项: field.options
          .split(/[、,，]/)
          .map((item) => item.trim())
          .filter(Boolean),
        说明: '',
        对齐: field.kind === '数值' ? '居右' : '居左',
        字号: field.kind === '小标题' ? '大' : '正常'
      }
    })

    // 带表＝一张「列不固定」的空表：列多少、列叫什么由每个条目自己定
    const table = withTable.value
      ? {
          键: '尺寸',
          行键列: '',
          列不固定: true,
          列: [] as never[],
          统一列宽: 0,
          行高: 0
        }
      : null

    const landed = await createToolPage({
      name,
      note: note.value.trim(),
      blocks,
      table
    })
    await app.loadPageTools()
    app.setTool(`${PAGE_PREFIX}${landed}`)
    toastOk(`已建好工具页「${landed}」（模板已锁定）`)
    reset()
    visible.value = false
  } catch (err) {
    toastError(err, '新建工具页失败')
  } finally {
    submitting.value = false
  }
}

function reset() {
  pageName.value = ''
  note.value = ''
  withTable.value = false
  fields.value = [
    { label: '名称', kind: '文字', required: true, width: '半栏', options: '' },
    { label: '备注', kind: '长文本', required: false, width: '整栏', options: '' }
  ]
}

onMounted(async () => {
  kinds.value = await blockKinds().catch(() => [
    '文字',
    '长文本',
    '数值',
    '日期',
    '下拉',
    '链接',
    '图片',
    '附件',
    '标签',
    'BOM清单',
    '三维线束',
    '小标题',
    '分隔线'
  ])
})
</script>

<template>
  <el-dialog
    v-model="visible"
    title="新建工具页"
    width="720px"
    align-center
    append-to-body
    destroy-on-close
  >
    <div class="head-fields">
      <label class="field">
        <span>页面名 <b class="req">*</b></span>
        <el-input v-model="pageName" placeholder="例如：检验记录 / 供应商价格" clearable />
      </label>
      <label class="field wide">
        <span>说明</span>
        <el-input v-model="note" placeholder="一句话说明这一页收什么（可空）" clearable />
      </label>
    </div>

    <div class="section-head">
      <span>字段 {{ fields.length }}</span>
      <span class="fill" />
      <el-dropdown trigger="click" @command="addField">
        <el-button size="small" :icon="Plus">加字段</el-button>
        <template #dropdown>
          <el-dropdown-menu>
            <el-dropdown-item v-for="kind in kinds" :key="kind" :command="kind">
              {{ kind }}
            </el-dropdown-item>
          </el-dropdown-menu>
        </template>
      </el-dropdown>
    </div>

    <div class="fields scroll">
      <div v-for="(field, index) in fields" :key="index" class="field-row">
        <el-input v-model="field.label" size="small" class="w-label" placeholder="显示名（也是键）" />
        <el-select
          v-model="field.kind"
          size="small"
          class="w-kind"
          @change="onKindChange(field)"
        >
          <el-option v-for="kind in kinds" :key="kind" :label="kind" :value="kind" />
        </el-select>
        <el-select v-model="field.width" size="small" class="w-width">
          <el-option label="半栏" value="半栏" />
          <el-option label="整栏" value="整栏" />
        </el-select>
        <el-checkbox v-model="field.required">必填</el-checkbox>
        <el-input
          v-if="field.kind === '下拉'"
          v-model="field.options"
          size="small"
          class="w-options"
          placeholder="候选值，用「、」分隔"
        />
        <span v-else class="fill" />
        <el-button size="small" text :disabled="index === 0" @click="moveField(index, -1)">↑</el-button>
        <el-button
          size="small"
          text
          :disabled="index === fields.length - 1"
          @click="moveField(index, 1)"
        >
          ↓
        </el-button>
        <el-button size="small" text type="danger" :icon="Delete" @click="removeField(index)" />
      </div>
      <el-empty v-if="fields.length === 0" description="还没有字段" :image-size="50" />
    </div>

    <div class="table-opt">
      <el-checkbox v-model="withTable">带一张表（尺寸表那种多行数据；列由每个条目自己定）</el-checkbox>
    </div>

    <el-alert type="warning" :closable="false" show-icon>
      建完之后，这一页的模板就「锁定」了：字段不能再改（改键等于迁移存量数据）。
      想换字段请新建一个工具页。
    </el-alert>

    <template #footer>
      <span class="hint">字段至少要有一个是「文字 / 长文本 / 数值 / 日期 / 下拉 / 链接 / 图片」</span>
      <span class="fill" />
      <el-button @click="visible = false">取消</el-button>
      <el-button type="primary" :loading="submitting" @click="submit">建好这一页</el-button>
    </template>
  </el-dialog>
</template>

<style scoped>
.head-fields {
  display: flex;
  flex-wrap: wrap;
  gap: 8px 16px;
  align-items: flex-end;
}

.field {
  display: flex;
  flex-direction: column;
  gap: 2px;
  min-width: 180px;
}

.field > span {
  font-size: var(--font-size-xs);
  color: var(--muted);
}

.field.wide {
  flex: 1;
  min-width: 240px;
}

.req {
  color: var(--danger);
}

.section-head {
  display: flex;
  align-items: center;
  gap: 8px;
  margin: 12px 0 6px;
  font-size: var(--font-size-sm);
  color: var(--muted);
}

.fields {
  max-height: 38vh;
  overflow: auto;
  display: flex;
  flex-direction: column;
  gap: 4px;
  border: 1px solid var(--border);
  border-radius: var(--radius-sm);
  padding: 6px;
}

.field-row {
  display: flex;
  align-items: center;
  gap: 6px;
}

.w-label {
  width: 150px;
  flex: none;
}

.w-kind {
  width: 96px;
  flex: none;
}

.w-width {
  width: 86px;
  flex: none;
}

.w-options {
  flex: 1;
}

.table-opt {
  margin: 10px 0;
}

.fill {
  flex: 1;
}

:deep(.el-alert) {
  margin-top: 4px;
}
</style>

