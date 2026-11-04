<!--
  「复制」块：模板里勾选要复制哪些块，条目里点一下把它们的内容拷走。

  默认格式：
  ```
  块名：值
  ```
  一个块一行；标准件块本来就是多行文本（每行「型号 名称」），原样带上。
-->
<script setup lang="ts">
import { computed, ref } from 'vue'
import { DocumentCopy } from '@element-plus/icons-vue'

import { copyText } from '../../api/clipboard'
import { toastError, toastOk } from '../../ui/feedback'

const props = defineProps<{
  /** 要复制的块键（模板里勾的） */
  keys: string[]
  /** 取块当前值 */
  valueOf: (key: string) => string
  /** 块键 → 显示名（提示里用，读不到就用键） */
  labelOf: (key: string) => string
}>()

const busy = ref(false)

/** 拼出来的文本（也显示在块里，方便看清楚会拷什么） */
const text = computed(() =>
  props.keys
    .map((key) => {
      const value = props.valueOf(key).trim()
      if (!value) return ''
      // 只复制值，不带「块名：」前缀（用户要求）
      return value
    })
    .filter(Boolean)
    .join('\n')
)

async function doCopy() {
  if (!text.value) {
    toastError(new Error('勾选的块都还没有内容'), '没东西可复制')
    return
  }
  busy.value = true
  try {
    await copyText(text.value)
    toastOk(`已复制 ${props.keys.length} 个块`)
  } catch (err) {
    toastError(err, '复制失败')
  } finally {
    busy.value = false
  }
}
</script>

<template>
  <div class="copy">
    <div class="head">
      <span class="hint">复制：{{ keys.map(labelOf).join(' / ') || '（模板里没勾块）' }}</span>
      <span class="fill" />
      <el-button size="small" :icon="DocumentCopy" :loading="busy" @click="doCopy">
        复制
      </el-button>
    </div>
    <pre v-if="text" class="preview mono selectable">{{ text }}</pre>
  </div>
</template>

<style scoped>
.copy {
  display: flex;
  flex-direction: column;
  gap: 4px;
  min-width: 0;
}

.head {
  display: flex;
  align-items: center;
  gap: 8px;
  min-width: 0;
}

.fill {
  flex: 1;
}

.preview {
  margin: 0;
  padding: 6px 10px;
  border: 1px dashed var(--line);
  border-radius: 6px;
  font-size: 12px;
  color: var(--muted);
  max-height: 120px;
  overflow: auto;
  white-space: pre-wrap;
  user-select: text;
}
</style>
