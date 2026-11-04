<!--
  「脚本」块：**每个条目自己配**——选哪个脚本、参数取哪个块、结果写回哪个块。

  为什么配置放在条目里（不在模板里）：同一条模板下的条目可能对应不同零件/不同工况，
  脚本和参数来源经常不一样；模板只管「这里有一个能跑脚本的块」。
-->
<script setup lang="ts">
import { computed, ref } from 'vue'
import { VideoPlay } from '@element-plus/icons-vue'

import { runScript } from '../../api/kb'
import { errorText } from '../../api/ipc'
import { toastError, toastOk } from '../../ui/feedback'

/** 块的值：配置 + 上次的结果。 */
interface ScriptValue {
  脚本?: string
  参数块?: string
  目标块?: string
  结果?: string
}

const props = defineProps<{
  modelValue: unknown
  /** 其它块（可选参数来源 / 写回目标） */
  blocks: { 键: string; 显示名: string }[]
  /** 脚本目录里的 .py */
  scripts: string[]
  /** 取某个块当前值（当参数） */
  valueOf: (key: string) => string
  readonly?: boolean
}>()

const emit = defineEmits<{
  'update:modelValue': [value: unknown]
  /** 把结果写回目标块 */
  write: [key: string, text: string]
}>()

const busy = ref(false)

const data = computed<ScriptValue>(() => {
  const raw = props.modelValue
  if (!raw || typeof raw !== 'object' || Array.isArray(raw)) return {}
  return raw as ScriptValue
})

function patch(next: Partial<ScriptValue>) {
  emit('update:modelValue', { ...data.value, ...next })
}

async function run() {
  if (props.readonly || busy.value) return
  if (!data.value.脚本) {
    toastError(new Error('先选一个脚本'), '执行失败')
    return
  }
  busy.value = true
  try {
    const args = data.value.参数块 ? [props.valueOf(data.value.参数块)] : []
    const text = await runScript(data.value.脚本, args)
    patch({ 结果: text })
    if (data.value.目标块) {
      emit('write', data.value.目标块, text)
      toastOk(`执行完成，结果已写入「${data.value.目标块}」`)
    } else {
      toastOk('执行完成')
    }
  } catch (err) {
    patch({ 结果: errorText(err) })
    toastError(err, '脚本执行失败')
  } finally {
    busy.value = false
  }
}
</script>

<template>
  <div class="script">
    <div class="row">
      <el-select
        :model-value="data.脚本 ?? ''"
        size="small"
        filterable
        allow-create
        placeholder="脚本"
        class="pick script-pick"
        :disabled="readonly"
        @update:model-value="patch({ 脚本: String($event ?? '') })"
      >
        <el-option v-for="name in scripts" :key="name" :label="name" :value="name" />
      </el-select>
      <el-select
        :model-value="data.参数块 ?? ''"
        size="small"
        clearable
        placeholder="参数取哪个块"
        class="pick"
        :disabled="readonly"
        @update:model-value="patch({ 参数块: String($event ?? '') })"
      >
        <el-option v-for="block in blocks" :key="block.键" :label="block.显示名" :value="block.键" />
      </el-select>
      <el-select
        :model-value="data.目标块 ?? ''"
        size="small"
        clearable
        placeholder="结果写回哪个块"
        class="pick"
        :disabled="readonly"
        @update:model-value="patch({ 目标块: String($event ?? '') })"
      >
        <el-option v-for="block in blocks" :key="block.键" :label="block.显示名" :value="block.键" />
      </el-select>
      <span class="fill" />
      <el-button v-if="!readonly" size="small" :icon="VideoPlay" :loading="busy" @click="run">
        执行
      </el-button>
    </div>
    <pre v-if="data.结果" class="out mono selectable">{{ data.结果 }}</pre>
  </div>
</template>

<style scoped>
.script {
  display: flex;
  flex-direction: column;
  gap: 6px;
  min-width: 0;
}

.row {
  display: flex;
  align-items: center;
  gap: 6px;
  flex-wrap: wrap;
  min-width: 0;
}

.pick {
  width: 150px;
}

.script-pick {
  width: 190px;
}

.fill {
  flex: 1;
}

.out {
  margin: 0;
  padding: 8px 10px;
  border: 1px solid var(--line);
  border-radius: 6px;
  font-size: 12px;
  max-height: 200px;
  overflow: auto;
  white-space: pre-wrap;
  word-break: break-all;
  user-select: text;
}
</style>
