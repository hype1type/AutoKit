<!--
  「标签」块：一段文字按空格拆成一个个标签按钮，**点一下就复制那一个**。

  为什么要这个块：长串「可选规格 / 适用机型」这类值，录进一个输入框里就是一大坨，
  要用的时候还得手动选中再复制。拆成标签以后点哪个复制哪个，不会多选一个空格。

  值的形态仍是**一段纯文本**（空格分隔，core 里就是文字块那份值）：不另造数据格式，
  导出、搜索、存盘、老模板都照旧。全角空格也算分隔符（中文输入法默认打全角）。
-->
<script setup lang="ts">
import { computed } from 'vue'
import { CopyDocument } from '@element-plus/icons-vue'

import { copyText } from '../../api/clipboard'
import { toast, toastError, toastOk } from '../../ui/feedback'

const props = defineProps<{
  /** 原值（空格分隔的一段文字）。 */
  value: string
  readonly?: boolean
  /** 写回原值（编辑态输入框用）。 */
  onChange: (text: string) => void
}>()

/** 拆标签：空白 + 全角空格都算分隔符，空串不要。 */
const tags = computed(() => props.value.split(/[\s\u3000]+/).filter((tag) => tag !== ''))

async function copy(tag: string) {
  try {
    await copyText(tag)
    toastOk(`已复制「${tag}」`)
  } catch (err) {
    toastError(err, '复制标签失败')
  }
}

function edit(text: string) {
  props.onChange(text)
}

/** 编辑态敲空格时顺手提示一句：空格就是「分标签」的那一下。 */
function onKeydown(event: KeyboardEvent) {
  if (event.key === ' ' && props.value.trim() === '') {
    toast('用空格分隔，每段一个标签', 'info')
  }
}
</script>

<template>
  <div class="tags">
    <div v-if="tags.length" class="list">
      <button
        v-for="tag in tags"
        :key="tag"
        type="button"
        class="tag"
        :title="`点一下复制「${tag}」`"
        @click="copy(tag)"
      >
        <span class="text">{{ tag }}</span>
        <el-icon class="icon"><CopyDocument /></el-icon>
      </button>
    </div>
    <span v-else-if="readonly" class="value">—</span>

    <el-input
      v-if="!readonly"
      class="editor"
      :model-value="value"
      placeholder="空格分隔，每段一个标签（如：A型 B型 加长）"
      @update:model-value="edit(String($event ?? ''))"
      @keydown="onKeydown"
    />
  </div>
</template>

<style scoped>
.tags {
  display: flex;
  flex-direction: column;
  gap: 4px;
  min-width: 0;
}

.list {
  display: flex;
  flex-wrap: wrap;
  gap: 4px;
}

/*
 * 直角矩形，不是胶囊：标签要像「一块一块的格子」，圆角会让一排排在一起显得软、
 * 也容易和顶部那排操作按钮（都是直角的）打架。
 */
.tag {
  display: inline-flex;
  align-items: center;
  gap: 4px;
  max-width: 100%;
  padding: 1px 7px;
  border: 1px solid var(--border);
  border-radius: 0;
  background: var(--sheet-bg);
  color: var(--text);
  font-size: var(--font-size-sm);
  line-height: 18px;
  cursor: pointer;
}

.tag:hover {
  border-color: var(--accent);
  background: var(--accent-soft, var(--sheet-bg));
  color: var(--accent-deep);
}

/* 复制图标平时淡一点，别让一排标签看着像一排按钮 */
.icon {
  font-size: var(--font-size-xs);
  color: var(--muted);
  opacity: 0.55;
}

.tag:hover .icon {
  opacity: 1;
  color: var(--accent-deep);
}

.text {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.value {
  min-height: 24px;
  padding: 3px 8px;
  font-size: var(--block-size, 12.5px);
  color: var(--text);
}

.editor {
  max-width: 100%;
}
</style>
