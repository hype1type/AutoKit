<script setup lang="ts">
/**
 * 批量导入接插件物料：粘一段件号清单，一行一条，先看解析结果再写库。
 *
 * 为什么先预览再写：这一步是往用户的库里灌数据，写错了要一条条删回去。
 * 预览走的是**同一个函数、同一个 `dry_run` 开关**，所以「看到的」和「写进去的」
 * 不会是两套逻辑算出来的东西。
 *
 * 边界：解析规则和合并规则都在后端（`carre_core::connector_library::guess`），这里只负责
 * 排版和三个按钮。认不出的行照样列出来（红标 + 理由），不静默丢掉 —— 「粘了 40 行
 * 只成了 32 行」这时候最需要知道少的是哪 8 行。
 */
import { computed, ref, watch } from 'vue'

import { connectorLibraryImport, type ImportResult } from '../../api/connectorLibrary'
import { DEFAULT_GROUP } from '../../ui/connectorLibraryForm'
import { toastError, toastOk } from '../../ui/feedback'

const props = withDefaults(
  defineProps<{
    modelValue: boolean
    /** 库里已有的分组（下拉候选）；也可以直接输入新的，如「安普」。 */
    groupOptions?: string[]
    /** 打开时默认选中的分组（当前正在筛的那个；空则用第一个候选或 DG）。 */
    defaultGroup?: string
  }>(),
  { groupOptions: () => [], defaultGroup: '' }
)
const emit = defineEmits<{
  (e: 'update:modelValue', value: boolean): void
  /** 已经写进库了（父组件刷新列表）。 */
  (e: 'imported'): void
}>()

/** 这一批新条目归哪个分组（覆盖已有条目时保留原分组）。必填。 */
const group = ref(props.defaultGroup || props.groupOptions[0] || DEFAULT_GROUP)
const text = ref('')
/** 关着时：库里已有的跳过；开着时：已有条目按件号重算（覆盖已有值）。 */
const overwrite = ref(false)
const result = ref<ImportResult | null>(null)
const busy = ref(false)
/** 这一批已经写过了：改写文本之前不许再点第二次（防重复写）。 */
const written = ref(false)

/** 有几行（给按钮和空态用）。 */
const lines = computed(() => text.value.split('\n').filter((line) => line.trim()).length)
/** 这一批会写几条：新增 + 覆盖。 */
const writable = computed(() => (result.value ? result.value.added + result.value.updated : 0))

watch(
  () => props.modelValue,
  (open) => {
    if (!open) return
    group.value = props.defaultGroup || props.groupOptions[0] || DEFAULT_GROUP
    text.value = ''
    overwrite.value = false
    result.value = null
    written.value = false
  }
)

function close(): void {
  emit('update:modelValue', false)
}

/** 文本或开关变了：旧结果就不再代表现在的输入，清掉等下一次预览。 */
function invalidate(): void {
  result.value = null
  written.value = false
}

watch(group, invalidate)

async function preview(): Promise<void> {
  if (busy.value) return
  if (!group.value.trim()) {
    toastError('先填写分组：用来区分 DG / 安普等接插件体系', '预览导入')
    return
  }
  if (!lines.value) {
    result.value = null
    return
  }
  busy.value = true
  try {
    result.value = await connectorLibraryImport(text.value, overwrite.value, true, group.value.trim())
    written.value = false
  } catch (err) {
    toastError(err, '预览导入')
  } finally {
    busy.value = false
  }
}

async function commit(): Promise<void> {
  if (busy.value || written.value) return
  if (!result.value) {
    await preview()
    // 预览失败（比如后端报错）就别往下写了
    if (!result.value) return
  }
  if (writable.value === 0) return
  busy.value = true
  try {
    const done = await connectorLibraryImport(text.value, overwrite.value, false, group.value.trim())
    result.value = done
    written.value = true
    emit('imported')
    toastOk(`已写入：新增 ${done.added} 条，覆盖 ${done.updated} 条，跳过 ${done.skipped} 条`)
  } catch (err) {
    toastError(err, '批量导入')
  } finally {
    busy.value = false
  }
}

/** 状态标签的颜色：新增绿、覆盖黄、未识别 / 无效红，其余灰。 */
function tagType(status: string): 'success' | 'warning' | 'danger' | 'info' {
  if (status === '新增') return 'success'
  if (status === '覆盖') return 'warning'
  if (status === '未识别' || status === '无效') return 'danger'
  return 'info'
}
</script>

<template>
  <el-dialog
    :model-value="props.modelValue"
    title="批量导入接插件物料"
    width="780px"
    append-to-body
    @update:model-value="(open: boolean) => emit('update:modelValue', open)"
  >
    <div class="batch">
      <div class="hint">
        一行一个件号（从 Excel 粘过来也行，只认第一列）。只解析 DJ 接插件：
        护套读得出孔数 / 系列 / 公母，端子读得出系列 / 公母 / 线径；
        认不出的行或缺少当前类别必填项的行（如护套没孔数、端子没线径下限）会列出来但不入库。
      </div>

      <div class="group-line">
        <span class="group-label">分组 <b>*</b></span>
        <el-select
          v-model="group"
          size="small"
          filterable
          allow-create
          default-first-option
          placeholder="选择或输入：DG / 安普 …"
          class="group-select"
        >
          <el-option v-for="item in props.groupOptions" :key="item" :label="item" :value="item" />
        </el-select>
        <span class="group-hint">区分不同厂家的接插件体系；覆盖已有条目时保留原分组</span>
      </div>

      <el-input
        v-model="text"
        type="textarea"
        :rows="6"
        resize="vertical"
        placeholder="DJ7021-6.3-21&#10;DJ7041-6.3-11&#10;DJ621-E6.3B"
        @update:model-value="invalidate"
      />

      <div class="options">
        <el-checkbox v-model="overwrite" @change="invalidate">
          覆盖已存在的条目（不勾：库里已有的跳过）
        </el-checkbox>
        <span class="fill" />
        <span class="count">{{ lines }} 行</span>
        <el-button size="small" :loading="busy" :disabled="!lines" @click="preview">预览</el-button>
      </div>

      <div v-if="result" class="preview">
        <div class="summary">
          <span>新增 <b class="add">{{ result.added }}</b></span>
          <span>覆盖 <b class="upd">{{ result.updated }}</b></span>
          <span>跳过 <b class="skip">{{ result.skipped }}</b></span>
          <span class="fill" />
          <span v-if="written" class="done">已写入库</span>
        </div>
        <el-table :data="result.rows" size="small" max-height="300" class="table">
          <el-table-column prop="code" label="件号" width="170">
            <template #default="{ row }">
              <span class="mono">{{ row.code }}</span>
            </template>
          </el-table-column>
          <el-table-column prop="kind" label="类别" width="72" />
          <el-table-column prop="name" label="名称" min-width="150" show-overflow-tooltip />
          <el-table-column prop="note" label="说明" min-width="170" show-overflow-tooltip />
          <el-table-column label="状态" width="80">
            <template #default="{ row }">
              <el-tag size="small" effect="plain" :type="tagType(row.status)">{{ row.status }}</el-tag>
            </template>
          </el-table-column>
        </el-table>
      </div>
      <el-empty
        v-else
        :description="lines ? '点「预览」看看这批会写进去什么' : '还没有件号'"
        :image-size="50"
      />
    </div>

    <template #footer>
      <div class="foot">
        <span class="fill" />
        <el-button size="small" @click="close">{{ written ? '关闭' : '取消' }}</el-button>
        <el-button
          size="small"
          type="primary"
          :disabled="!result || writable === 0 || written"
          :loading="busy"
          @click="commit"
        >
          导入 {{ writable }} 条
        </el-button>
      </div>
    </template>
  </el-dialog>
</template>

<style scoped>
.batch {
  display: flex;
  flex-direction: column;
  gap: 10px;
}

.hint {
  font-size: var(--font-size-sm);
  line-height: 1.6;
  color: var(--muted);
}

.group-line {
  display: flex;
  align-items: center;
  gap: 8px;
  flex-wrap: wrap;
}

.group-label {
  font-size: var(--font-size-sm);
  color: var(--muted);
  white-space: nowrap;
}

.group-label b {
  color: var(--accent-deep, var(--accent));
}

.group-select {
  width: 170px;
}

.group-hint {
  font-size: var(--font-size-xs);
  color: var(--hint-text, var(--muted));
}

.options {
  display: flex;
  align-items: center;
  gap: 10px;
}

.count {
  font-size: var(--font-size-sm);
  color: var(--muted);
}

.fill {
  flex: 1;
}

.preview {
  display: flex;
  flex-direction: column;
  gap: 6px;
}

.summary {
  display: flex;
  align-items: center;
  gap: 14px;
  font-size: var(--font-size-sm);
  color: var(--muted);
}

.summary b {
  font-weight: var(--font-weight-semibold);
}

.add {
  color: var(--accent);
}

.upd {
  color: var(--card-warn);
}

.skip {
  color: var(--muted);
}

.done {
  color: var(--accent);
}

.mono {
  font-family: var(--font-mono);
  font-size: var(--font-size-sm);
}

.foot {
  display: flex;
  align-items: center;
}
</style>
