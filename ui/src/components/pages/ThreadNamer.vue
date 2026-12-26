<script setup lang="ts">
/**
 * 螺纹名生成器：公称直径 + 螺距 + 件名 → `螺母-M05*0.8`。
 *
 * 从 `PartsField.vue` 拆出来的：一行输入、一排螺距、一个预览，状态全在父组件
 * （直径还会被「自动」改写），所以这里只做输入与事件。
 */
import type { PitchOption } from '../../api/parts'

/** 直径和件名是双向的（父组件选件时会自动改写直径），所以用 `defineModel`。 */
const dia = defineModel<string>('dia', { required: true })
const noun = defineModel<string>('noun', { required: true })

defineProps<{
  diaManual: boolean
  pitches: PitchOption[]
  pitch: string
  preview: string
}>()

const emit = defineEmits<{
  (e: 'manual-dia'): void
  (e: 'pick-pitch', pitch: string): void
  (e: 'use'): void
}>()
</script>

<template>
<div class="thread">
  <div class="thread-line">
    <span class="hint">公称直径</span>
    <el-input
      v-model="dia"
      size="small"
      class="dia"
      placeholder="如 5"
      @input="emit('manual-dia')"
    />
    <span class="hint small">{{ diaManual ? '手填' : '自动' }}</span>
    <span class="hint">件名</span>
    <el-input v-model="noun" size="small" class="noun" placeholder="取这一件的产品名称" />
  </div>
  <div class="pitches">
    <el-tag
      v-for="item in pitches"
      :key="item.pitch"
      size="small"
      :type="item.pitch === pitch ? 'primary' : 'info'"
      :effect="item.pitch === pitch ? 'dark' : 'plain'"
      class="pitch"
      @click="emit('pick-pitch', item.pitch)"
    >
      {{ item.pitch }}<template v-if="item.coarse">（粗）</template>
    </el-tag>
    <span v-if="pitches.length === 0" class="hint small">
      {{ dia ? '这个直径没有螺距档位' : '型号里看不出直径，手填一个（如 5）' }}
    </span>
  </div>
  <div class="preview mono">{{ preview || '—' }}</div>
  <div class="thread-actions">
    <el-button size="small" type="primary" :disabled="!preview" @click="emit('use')">
      用这个名称
    </el-button>
    <span class="hint small">只改这一行的叫法，不动目录</span>
  </div>
</div>
</template>

<style scoped>
.thread {
  display: flex;
  flex-direction: column;
  gap: 4px;
  padding-top: 6px;
  border-top: 1px solid var(--border);
}

.thread-line {
  display: flex;
  align-items: center;
  gap: 6px;
}

.dia {
  width: 82px;
  flex: none;
}

.noun {
  flex: 1;
  min-width: 0;
}

.pitches {
  display: flex;
  flex-wrap: wrap;
  gap: 4px;
}

.pitch {
  cursor: pointer;
}

.preview {
  font-weight: var(--font-weight-bold);
  font-size: var(--font-size-sm);
  color: var(--text);
}

.thread-actions {
  display: flex;
  align-items: center;
  gap: 8px;
}
</style>
