<!--
  「脚本」块：模板里配「哪个脚本 + 参数取哪个块 + 结果写回哪个块」，运行一次执行。

  为什么参数取自别的块：脚本基本都是在处理这一条数据里的某个值（型号、编号、尺寸），
  让模板里绑一下，条目里就只剩一颗按钮，不用每次手填。

  输出即块值：脚本 stdout 原样写进目标块（模板里不配目标块就只在本块里显示）。
-->
<script setup lang="ts">
import { computed, ref } from 'vue'
import { VideoPlay } from '@element-plus/icons-vue'

import { runScript } from '../../api/kb'
import { errorText } from '../../api/ipc'
import { toastError, toastOk } from '../../ui/feedback'

const props = defineProps<{
  /** 块的配置（选项）：[脚本文件名, 参数来源块键, 结果写回块键] */
  options: string[]
  /** 取某个块当前值（参数 / 目标都用它） */
  valueOf: (key: string) => string
  readonly?: boolean
}>()

const emit = defineEmits<{
  /** 把结果写回目标块 */
  write: [key: string, text: string]
}>()

const busy = ref(false)
const result = ref('')

const script = computed(() => props.options[0] ?? '')
const paramKey = computed(() => props.options[1] ?? '')
const targetKey = computed(() => props.options[2] ?? '')

async function run() {
  if (props.readonly || busy.value) return
  if (!script.value) {
    toastError(new Error('模板里还没选脚本'), '执行失败')
    return
  }
  busy.value = true
  try {
    const args = paramKey.value ? [props.valueOf(paramKey.value)] : []
    const text = await runScript(script.value, args)
    result.value = text
    if (targetKey.value) {
      emit('write', targetKey.value, text)
      toastOk(`脚本执行完成，结果已写入「${targetKey.value}」`)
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
      <span class="mono name">{{ script || '（模板里没选脚本）' }}</span>
      <span v-if="paramKey" class="hint">参数 ← {{ paramKey }}</span>
      <span v-if="targetKey" class="hint">结果 → {{ targetKey }}</span>
      <span class="fill" />
      <el-button
        v-if="!readonly"
        size="small"
        :icon="VideoPlay"
        :loading="busy"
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

.name {
  font-size: 12px;
  font-weight: 600;
}

.fill {
  flex: 1;
}

.out {
  margin: 0;
  padding: 8px 10px;
  border: 1px solid var(--line);
  border-radius: 6px;
  background: var(--panel);
  font-size: 12px;
  max-height: 220px;
  overflow: auto;
  white-space: pre-wrap;
  word-break: break-all;
  user-select: text;
}
</style>
