<script setup lang="ts">
/**
 * 「加一个块 / 编辑块」的弹窗（从 `TemplateView.vue` 拆出来的）。
 *
 * 边界：打开时把父给的块**克隆**成内部草稿，点确定才回传一份干净的 `BlockDef`；
 * 取消就直接扔掉。父那边不用管输入框里的半成品，校验（键空 / 键重名）也留在这。
 *
 * 块类型决定了要配什么：下拉要候选值、判断要挑两个块比、复制要勾块、
 * 脚本 / CATIA宏 要挑脚本与写回块。这些选项都以字符串数组存进 `选项`
 * （core 不管 `选项` 里是什么，只保证顺序），所以下面按类型分别拼。
 */
import { computed, ref, watch } from 'vue'
import { Refresh } from '@element-plus/icons-vue'

import type { BlockDef } from '../../api/pages'
import { useAppStore } from '../../stores/app'
import { subsOf } from '../../ui/blockPresets'
import {
  blankBlockForm,
  blockFormError,
  blockFormOf,
  blockFromForm,
  type BlockForm
} from '../../ui/templateForms'

const props = defineProps<{
  modelValue: boolean
  /** 要编辑的块；`null` = 新增。 */
  block: BlockDef | null
  /** 模板里已经用掉的键（**不含**正在编辑的这块），用来查重。 */
  takenKeys: string[]
  /** core 认得的所有块类型（顺序即下拉顺序）。 */
  kinds: string[]
  /** 可以被「判断 / 复制 / 脚本 / CATIA宏」引用的块（已排除它自己）。 */
  candidates: BlockDef[]
  /** 脚本目录里的 `.py`。 */
  scripts: string[]
  scriptsLoading: boolean
  /** 宏目录里的 `.catvbs` / `.CATScript`。 */
  macros: string[]
  macrosLoading: boolean
}>()

const emit = defineEmits<{
  (e: 'update:modelValue', value: boolean): void
  (e: 'confirm', block: BlockDef): void
  (e: 'reload-scripts'): void
  (e: 'reload-macros'): void
}>()

const app = useAppStore()

const visible = computed({
  get: () => props.modelValue,
  set: (value: boolean) => emit('update:modelValue', value)
})

const form = ref<BlockForm | null>(null)

/** 每次打开都从父给的那份重新克隆，关掉就丢掉（不留上一次的半成品）。 */
watch(
  () => props.modelValue,
  (open) => {
    if (!open) {
      form.value = null
      return
    }
    form.value = props.block ? blockFormOf(props.block) : blankBlockForm(props.takenKeys)
  },
  { immediate: true }
)

const alignOptions = ['居左', '居中', '居右']
const sizeOptions = ['小', '正常', '大']

/** 写块的第 n 个选项（判断块 = [块A, 块B]；脚本块 = [脚本, 参数块, 写回块]）。 */
function setOption(index: number, value: string) {
  const target = form.value
  if (!target) return
  const next = [...(target.选项 ?? [])]
  while (next.length <= index) next.push('')
  next[index] = value
  target.选项 = next
}

/**
 * 宏都来自宏目录（程序里不再内置）。切到「CATIA宏」时，如果目录里有宏就预填第一个，
 * 省得人以为「还得自己去放一个文件」；目录是空的就留空，让人自己去放。
 */
/** 组类型（选型 / 原理图 / 线束 / 分组）：切过去时要铺开出厂子字段。 */
const GROUP_KINDS = ['选型', '原理图', '线束', '分组']

async function onTypeChange(kind: string) {
  const target = form.value
  if (!target) return
  if (kind === 'CATIA宏' && !target.选项?.[0] && props.macros[0]) setOption(0, props.macros[0])
  // 组：里面还空着就铺一套——**已经有子块的不动**，否则从「选型」切到「原理图」
  // 会把用户改过的字段全冲掉
  if (GROUP_KINDS.includes(kind)) {
    target.占宽 = '整栏'
    if (!(target.子块?.length ?? 0)) target.子块 = await subsOf(kind)
  }
  if (kind === '表格' && !(target.选项?.length ?? 0)) {
    // 一张空表没法录入：先给四列常见的，跟「选型」一样是省一次输入
    target.选项 = ['序号', '项目', '内容', '备注']
    target.占宽 = '整栏'
  }
}

// ---------------------------------------------------------------------------
// 组里的子字段
// ---------------------------------------------------------------------------

/** 能进组的类型（和 core 的 `BlockKind::is_group_child` 一致）。 */
const SUB_KINDS = ['文字', '长文本', '数值', '日期', '下拉', '链接', '标签', '附件']

/** 「字段」「字段2」…里第一个没被占用的。 */
function subKey(list: { 键: string }[]): string {
  const taken = list.map((sub) => sub.键)
  let index = 1
  let key = '字段'
  while (taken.includes(key)) {
    index += 1
    key = `字段${index}`
  }
  return key
}

function addSub() {
  const target = form.value
  if (!target) return
  const list = target.子块 ?? (target.子块 = [])
  list.push({
    键: subKey(list),
    显示名: '',
    类型: '文字',
    分组: '',
    占宽: '半栏',
    必填: false,
    单位: '',
    选项: [],
    说明: '',
    对齐: '居左',
    字号: '正常',
    加粗: false
  })
}

/** 表格块的初始列名：一行顿号分隔，存回 `选项`（core 约定：表格块的选项就是列名）。 */
function setBlockColumns(text: string) {
  const target = form.value
  if (!target) return
  target.选项 = text
    .split(/[、,，]/)
    .map((item) => item.trim())
    .filter(Boolean)
}

/** 下拉子字段的候选值：弹窗里写一行顿号分隔，存回数组。 */
function setSubOptions(sub: BlockDef, text: string) {
  sub.选项 = text
    .split(/[、,，]/)
    .map((item) => item.trim())
    .filter(Boolean)
}

function removeSub(index: number) {
  form.value?.子块?.splice(index, 1)
}

/**
 * 确定前：还叫「字段 / 字段2」的子键，用显示名重算。
 *
 * 只在键还是自动名时改 —— 用户改显示名不该偷偷搬数据落点（键定了就不改，
 * 见 `AGENTS.md`）。自动名是「刚加还没起名」的状态，这时候改名最安全。
 */
function settleSubKeys() {
  const list = form.value?.子块 ?? []
  for (const sub of list) {
    if (!/^字段\d*$/.test(sub.键)) continue
    const name = sub.显示名.trim().replace(/[\\/:.*?"<>|\s]/g, '')
    if (!name) continue
    if (!list.some((other) => other !== sub && other.键 === name)) sub.键 = name
  }
}

function confirm() {
  const target = form.value
  if (!target) return
  settleSubKeys()
  const block = blockFromForm(target)
  const error = blockFormError(block, props.takenKeys)
  if (error) {
    app.setStatus(error, 'error')
    return
  }
  emit('confirm', block)
  visible.value = false
}
</script>

<template>
  <el-dialog v-model="visible" :title="block ? '编辑块' : '加一个块'" width="520px" align-center>
    <el-form v-if="form" label-width="72px" size="small" class="form">
      <el-form-item label="显示名">
        <el-input v-model="form.显示名" placeholder="表单上写什么，空则用键" />
      </el-form-item>
      <el-form-item label="键">
        <el-input v-model="form.键" class="mono" placeholder="数据的落点，模板内唯一" />
      </el-form-item>
      <el-form-item label="类型">
        <el-select v-model="form.类型" class="fill-w" @change="onTypeChange">
          <el-option v-for="kind in kinds" :key="kind" :label="kind" :value="kind" />
        </el-select>
      </el-form-item>
      <el-form-item label="分组">
        <el-input v-model="form.分组" placeholder="分节标题，同组排在一起（可空）" />
      </el-form-item>
      <el-form-item label="占宽">
        <el-radio-group v-model="form.占宽">
          <el-radio value="半栏">半栏</el-radio>
          <el-radio value="整栏">整栏</el-radio>
        </el-radio-group>
      </el-form-item>
      <el-form-item label="单位">
        <el-input v-model="form.单位" placeholder="mm / °（可空）" />
      </el-form-item>
      <el-form-item v-if="form.类型 === '下拉'" label="候选值">
        <el-input v-model="form.选项文本" placeholder="用「、」或逗号分隔" />
      </el-form-item>

      <!-- 表格块：这几列是「新建条目时预填什么」，条目里还能自己加删改 -->
      <el-form-item v-if="form.类型 === '表格'" label="初始列">
        <el-input
          :model-value="(form.选项 ?? []).join('、')"
          placeholder="顿号分隔，如「线号、起点、终点、线径」"
          @update:model-value="(text: string) => setBlockColumns(String(text ?? ''))"
        />
      </el-form-item>

      <!-- 附件：文件怎么管（只记路径 / 拷一份进数据目录） -->
      <el-form-item v-if="form.类型 === '附件'" label="文件怎么管">
        <div class="attach-mode">
          <el-radio-group
            :model-value="form.选项[0] || '链接'"
            @update:model-value="setOption(0, String($event || '链接'))"
          >
            <el-radio value="链接">只记路径</el-radio>
            <el-radio value="复制">复制进数据目录</el-radio>
          </el-radio-group>
          <div class="hint attach-tip">
            <template v-if="form.选项[0] === '复制'">
              文件拷进 <code>data/pages/media/&lt;页名&gt;/</code>，块里只存相对路径：
              数据能跟着数据目录走，代价是占空间。
            </template>
            <template v-else>
              文件留在原处，块里只存绝对路径：省空间，但文件挪走 / 换台机器就断
              （断了会标红，不会点了没反应）。
            </template>
          </div>
        </div>
      </el-form-item>

      <!-- 判断块：选两个块比较内容是否相同 -->
      <el-form-item v-if="form.类型 === '判断'" label="比较哪两个块">
        <div class="judge-pick">
          <el-select
            :model-value="form.选项[0] ?? ''"
            size="small"
            placeholder="块 A"
            @update:model-value="setOption(0, String($event ?? ''))"
          >
            <el-option
              v-for="other in candidates"
              :key="other.键"
              :label="other.显示名"
              :value="other.键"
            />
          </el-select>
          <span class="hint">vs</span>
          <el-select
            :model-value="form.选项[1] ?? ''"
            size="small"
            placeholder="块 B"
            @update:model-value="setOption(1, String($event ?? ''))"
          >
            <el-option
              v-for="other in candidates"
              :key="other.键"
              :label="other.显示名"
              :value="other.键"
            />
          </el-select>
        </div>
      </el-form-item>

      <!-- 复制块：勾选要复制哪些块 -->
      <el-form-item v-if="form.类型 === '复制'" label="复制哪些块">
        <el-select
          v-model="form.选项"
          multiple
          collapse-tags
          placeholder="选要复制的块"
          style="width: 100%"
        >
          <el-option
            v-for="other in candidates"
            :key="other.键"
            :label="`${other.显示名}（${other.键}）`"
            :value="other.键"
          />
        </el-select>
      </el-form-item>

      <!-- CATIA宏：宏文件 / 目标值来源块 / 状态写回块 -->
      <template v-if="form.类型 === 'CATIA宏'">
        <el-form-item label="宏">
          <div class="row-fill">
            <el-select
              :model-value="form.选项[0] ?? ''"
              filterable
              allow-create
              placeholder="宏目录里的 .catvbs / .CATScript"
              style="flex: 1"
              @update:model-value="setOption(0, String($event ?? ''))"
            >
              <el-option v-for="name in macros" :key="name" :label="name" :value="name" />
            </el-select>
            <el-button
              text
              :icon="Refresh"
              :loading="macrosLoading"
              title="重新读取宏目录"
              @click="emit('reload-macros')"
            />
          </div>
        </el-form-item>
        <el-form-item label="目标值取哪个块">
          <el-select
            :model-value="form.选项[1] ?? ''"
            clearable
            placeholder="（零件号 / 实例名所在的块）"
            style="width: 100%"
            @update:model-value="setOption(1, String($event ?? ''))"
          >
            <el-option
              v-for="other in candidates"
              :key="other.键"
              :label="`${other.显示名}（${other.键}）`"
              :value="other.键"
            />
          </el-select>
        </el-form-item>
        <el-form-item label="状态写回哪个块">
          <el-select
            :model-value="form.选项[2] ?? ''"
            clearable
            placeholder="（不写回，只在块里显示）"
            style="width: 100%"
            @update:model-value="setOption(2, String($event ?? ''))"
          >
            <el-option
              v-for="other in candidates"
              :key="other.键"
              :label="`${other.显示名}（${other.键}）`"
              :value="other.键"
            />
          </el-select>
        </el-form-item>
        <el-form-item label="宏的参数">
          <div class="hint block-tip">
            宏里写 <code>' @param 名字 说明</code> 就能多带参数（按声明顺序传），
            写 <code>' @out 键 说明</code> 声明输出；
            执行时「宏块的参数」里填 <code>@块键</code> 取那个块的值，
            输出按同名块自动写回条目。<br />
            没写 <code>@param</code> 的老宏只认上面这一个目标值。
          </div>
        </el-form-item>
      </template>

      <!-- 脚本块：脚本 / 参数来源块 / 结果写回块 -->
      <template v-if="form.类型 === '脚本'">
        <el-form-item label="脚本">
          <div class="row-fill">
            <el-select
              :model-value="form.选项[0] ?? ''"
              filterable
              allow-create
              placeholder="脚本目录里的 .py"
              style="width: 100%"
              @update:model-value="setOption(0, String($event ?? ''))"
            >
              <el-option v-for="name in scripts" :key="name" :label="name" :value="name" />
            </el-select>
            <el-button
              text
              :icon="Refresh"
              :loading="scriptsLoading"
              title="重新读取脚本目录（新拷进去的 .py 会出现在下拉里）"
              @click="emit('reload-scripts')"
            />
          </div>
        </el-form-item>
        <el-form-item label="参数取哪个块">
          <el-select
            :model-value="form.选项[1] ?? ''"
            clearable
            placeholder="（不传参）"
            style="width: 100%"
            @update:model-value="setOption(1, String($event ?? ''))"
          >
            <el-option
              v-for="other in candidates"
              :key="other.键"
              :label="`${other.显示名}（${other.键}）`"
              :value="other.键"
            />
          </el-select>
        </el-form-item>
        <el-form-item label="结果写回哪个块">
          <el-select
            :model-value="form.选项[2] ?? ''"
            clearable
            placeholder="（只在本块显示）"
            style="width: 100%"
            @update:model-value="setOption(2, String($event ?? ''))"
          >
            <el-option
              v-for="other in candidates"
              :key="other.键"
              :label="`${other.显示名}（${other.键}）`"
              :value="other.键"
            />
          </el-select>
        </el-form-item>
      </template>

      <el-form-item v-if="GROUP_KINDS.includes(form.类型)" label="里面的字段">
        <div class="subs">
          <div v-for="(sub, index) in form.子块 ?? []" :key="index" class="sub-row">
            <el-input v-model="sub.显示名" size="small" class="sub-name" placeholder="字段名" />
            <el-select v-model="sub.类型" size="small" class="sub-kind">
              <el-option v-for="item in SUB_KINDS" :key="item" :label="item" :value="item" />
            </el-select>
            <el-input
              v-if="sub.类型 === '下拉'"
              :model-value="(sub.选项 ?? []).join('、')"
              size="small"
              class="sub-options"
              placeholder="候选值，顿号分隔"
              @update:model-value="(text: string) => setSubOptions(sub, String(text ?? ''))"
            />
            <el-input v-else v-model="sub.单位" size="small" class="sub-unit" placeholder="单位" />
            <el-button size="small" text type="danger" @click="removeSub(index)">×</el-button>
          </div>
          <el-button size="small" @click="addSub">＋ 加一个字段</el-button>
          <div class="hint">
            这些字段只按组内重名查重，和外面的块键不冲突；手机上导出时按顺序排。
          </div>
        </div>
      </el-form-item>
      <el-form-item label="说明">
        <el-input v-model="form.说明" placeholder="输入框下面的灰色小字（可空）" />
      </el-form-item>
      <el-form-item label="对齐">
        <el-radio-group v-model="form.对齐">
          <el-radio v-for="item in alignOptions" :key="item" :value="item">{{ item }}</el-radio>
        </el-radio-group>
      </el-form-item>
      <el-form-item label="字号">
        <el-radio-group v-model="form.字号">
          <el-radio v-for="item in sizeOptions" :key="item" :value="item">{{ item }}</el-radio>
        </el-radio-group>
      </el-form-item>
      <el-form-item label="加粗">
        <el-checkbox v-model="form.加粗">显示时加粗</el-checkbox>
      </el-form-item>
      <el-form-item label="必填">
        <el-checkbox v-model="form.必填">没填就不让存</el-checkbox>
      </el-form-item>
    </el-form>
    <template #footer>
      <el-button @click="visible = false">取消</el-button>
      <el-button type="primary" @click="confirm">确定</el-button>
    </template>
  </el-dialog>
</template>

<style scoped>
/* 宏参数说明：两行以内，别把弹窗撑高 */
.block-tip {
  line-height: 1.6;
}

.block-tip code {
  padding: 0 4px;
  border-radius: 3px;
  background: var(--panel-2, rgba(0, 0, 0, 0.05));
  font-family: var(--font-mono);
}

/* 判断块：两个块下拉并排 */
.judge-pick {
  display: flex;
  align-items: center;
  gap: 6px;
  width: 100%;
}

/* 附件模式：单选 + 下面一行解释（说清代价，别让人凭感觉选） */
.attach-mode {
  display: flex;
  flex-direction: column;
  gap: 2px;
  width: 100%;
}

/* 组里的子字段：一行一个，宽度按「名字 / 类型 / 参数」分 */
.subs {
  display: flex;
  flex-direction: column;
  gap: 4px;
  width: 100%;
}

.sub-row {
  display: flex;
  align-items: center;
  gap: 4px;
}

.sub-name {
  flex: 1 1 34%;
}

.sub-kind {
  flex: 0 0 84px;
}

.sub-options,
.sub-unit {
  flex: 1 1 30%;
}

.attach-tip {
  line-height: 1.6;
  font-size: 11px;
}

.attach-tip code {
  padding: 0 3px;
  font-family: var(--font-mono);
}

.judge-pick :deep(.el-select) {
  flex: 1;
}

.form :deep(.el-form-item) {
  margin-bottom: 10px;
}

.fill-w {
  width: 100%;
}

/* 下拉框 + 旁边一颗小按钮（脚本下拉旁的「重新加载」） */
.row-fill {
  display: flex;
  align-items: center;
  gap: 6px;
  width: 100%;
}
</style>
