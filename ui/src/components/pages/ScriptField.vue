<!--
  「脚本」块：模板里配「哪个脚本 + 参数取哪个块 + 结果写回哪个块」，运行一次执行。

  为什么参数取自别的块：脚本基本都是在处理这一条数据里的某个值（型号、编号、尺寸），
  让模板里绑一下，条目里就只剩一颗按钮，不用每次手填。

  输出即块值：脚本 stdout 原样写进目标块（模板里不配目标块就只在本块里显示）。
-->
<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import { Refresh, VideoPlay } from '@element-plus/icons-vue'

import { runScript } from '../../api/kb'
import { errorText } from '../../api/ipc'
import { toastError, toastOk } from '../../ui/feedback'

const props = defineProps<{
  /** 模板里的默认配置：[脚本文件名, 参数来源块键, 结果写回块键] */
  options: string[]
  /** 条目里的覆盖值（`{脚本}`）：条目里可以把脚本换掉 */
  override?: unknown
  /** 脚本目录里的 .py（给下拉框用） */
  scripts?: string[]
  /** 覆盖值变化时回写条目 */
  onOverride?: (value: unknown) => void
  /** 取某个块当前值（参数 / 目标都用它） */
  valueOf: (key: string) => string
  /** 正在重新读取脚本目录（按钮转圈用） */
  reloading?: boolean
  readonly?: boolean
}>()

const emit = defineEmits<{
  /** 把结果写回目标块 */
  write: [key: string, text: string]
  /** 重新读取脚本目录（刚往目录里拷了 .py，不用重开条目） */
  reload: []
}>()

const busy = ref(false)
const result = ref('')
/** 查看态临时选的脚本：只影响这一眼的执行，不写回条目（查看态不落盘）。 */
const localPick = ref('')

/** 实际用哪个脚本：查看态临时选择 > 条目覆盖 > 模板默认。 */
const script = computed(() => {
  if (props.readonly && localPick.value) return localPick.value
  const raw = props.override
  if (raw && typeof raw === 'object' && !Array.isArray(raw)) {
    const picked = (raw as Record<string, unknown>).脚本
    if (typeof picked === 'string' && picked.trim()) return picked.trim()
  }
  return props.options[0] ?? ''
})

/** 这一条是否单独换过脚本 —— 有覆盖值时给一个「恢复模板」的出口。 */
const overridden = computed(() => {
  const raw = props.override
  if (!raw || typeof raw !== 'object' || Array.isArray(raw)) return false
  const picked = (raw as Record<string, unknown>).脚本
  return typeof picked === 'string' && picked.trim() !== ''
})

/** 换脚本：编辑态写回条目，查看态只在本地切（跑起来能换，但不改数据）。 */
function pickScript(name: string) {
  const text = name.trim()
  if (props.readonly) {
    localPick.value = text
    return
  }
  // 清空 = 丢掉覆盖，回到模板默认（否则会存一个 {脚本: ""} 把模板值挡掉）
  props.onOverride?.(text ? { 脚本: text } : null)
}

/** 丢掉这一条的脚本覆盖，回到模板里的配置。 */
function resetToTemplate() {
  props.onOverride?.(null)
}

// 换条目（模板配置或覆盖值变了）时把查看态的临时选择清掉，别带到下一条身上
watch(
  () => [props.options[0], props.override],
  () => {
    localPick.value = ''
  }
)
const paramKey = computed(() => props.options[1] ?? '')
const targetKey = computed(() => props.options[2] ?? '')

async function run() {
  if (busy.value) return
  if (!script.value) {
    toastError(new Error('模板里还没选脚本'), '执行失败')
    return
  }
  busy.value = true
  try {
    const args = paramKey.value ? [props.valueOf(paramKey.value)] : []
    const text = await runScript(script.value, args)
    result.value = text
    // 查看态只跑、不往回写：写回属于编辑，查看态改了也保存不了
    if (targetKey.value && !props.readonly) {
      emit('write', targetKey.value, text)
      toastOk(`脚本执行完成，结果已写入「${targetKey.value}」`)
    } else if (targetKey.value) {
      toastOk('脚本执行完成（查看态不写回结果块）')
    } else {
      toastOk('脚本执行完成')
    }
  } catch (err) {
    result.value = errorText(err)
    toastError(err, '脚本执行失败')
  } finally {
    busy.value = false
  }
}
</script>

<template>
  <div class="script">
    <div class="head">
      <!-- 两种状态都能换脚本：编辑态写回条目，查看态只在本次执行里临时生效 -->
      <el-select
        :model-value="script"
        size="small"
        filterable
        allow-create
        placeholder="脚本"
        class="script-pick"
        @update:model-value="pickScript(String($event ?? ''))"
      >
        <el-option v-for="name in scripts ?? []" :key="name" :label="name" :value="name" />
      </el-select>
      <!-- 纸面隐藏下拉框后，脚本名仍是内容：只在打印 / PDF 预览里显示 -->
      <span class="print-name mono">{{ script || '（未选脚本）' }}</span>
      <span v-if="paramKey" class="hint">参数 ← {{ paramKey }}</span>
      <span v-if="targetKey" class="hint">结果 → {{ targetKey }}</span>
      <!-- 往脚本目录里新拷了 .py 时不用重开条目：点一下重新列目录 -->
      <el-button
        size="small"
        text
        :icon="Refresh"
        :loading="reloading"
        title="重新读取脚本目录（新拷进去的 .py 会出现在下拉里）"
        @click="emit('reload')"
      />
      <el-button
        v-if="!readonly && overridden"
        size="small"
        text
        title="丢掉这一条的单独设置，回到模板里的脚本"
        @click="resetToTemplate"
      >
        恢复模板
      </el-button>
      <span class="fill" />
      <!-- 查看态也给按钮：跑脚本属于读取操作，不该非得进编辑态 -->
      <el-button
        size="small"
        :icon="VideoPlay"
        :loading="busy"
        :disabled="!script"
        @click="run"
      >
        执行脚本
      </el-button>
    </div>
    <pre v-if="result" class="out mono selectable">{{ result }}</pre>
  </div>
</template>

<style scoped>
.script {
  display: flex;
  flex-direction: column;
  gap: 6px;
  min-width: 0;
}

.head {
  display: flex;
  align-items: center;
  gap: 8px;
  min-width: 0;
  flex-wrap: wrap;
}

.script-pick {
  width: 170px;
}

.print-name {
  display: none;
}

.name {
  font-size: var(--font-size-sm);
  font-weight: var(--font-weight-semibold);
}

.fill {
  flex: 1;
}

.out {
  margin: 0;
  padding: 8px 10px;
  border: 1px solid var(--line);
  border-radius: var(--radius-control);
  background: var(--panel);
  font-size: var(--font-size-sm);
  max-height: 220px;
  overflow: auto;
  white-space: pre-wrap;
  word-break: break-all;
  user-select: text;
}
</style>
