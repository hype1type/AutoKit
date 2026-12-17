<script setup lang="ts">
/**
 * 检查器「更多属性」里的通用字段：键 / 分组 / 单位 / 精确占宽 / 对齐 / 字号 / 加粗 / 说明。
 *
 * 这些原来都在 BlockEditDialog 弹窗里；搬到检查器后边改边看预览。
 * 键的查重沿用 `blockFormError`，错误就地显示，保存时 core 还会再校验一遍。
 */
import { computed } from 'vue'

import type { BlockDef } from '../../api/pages'
import { COLUMNS, MIN_COLS, setWidth, widthOf } from '../../ui/blockWidth'
import { blockFormError } from '../../ui/templateForms'

const props = defineProps<{
  block: BlockDef
  blocks: BlockDef[]
  activeIndex: number
  readonly: boolean
}>()

const emit = defineEmits<{
  (e: 'changed'): void
}>()

const ALIGN_OPTIONS = ['居左', '居中', '居右']
const SIZE_OPTIONS = ['小', '正常', '大']

const cols = computed(() => widthOf(props.block))
const otherKeys = computed(() =>
  props.blocks.filter((_item, index) => index !== props.activeIndex).map((item) => item.键)
)
const keyError = computed(() =>
  blockFormError({ ...props.block, 键: props.block.键.trim() }, otherKeys.value)
)

function onKeyInput(event: Event) {
  if (props.readonly) return
  props.block.键 = (event.target as HTMLInputElement).value
}

function commitKey() {
  if (props.readonly) return
  props.block.键 = props.block.键.trim()
  emit('changed')
}

function onTextInput(field: '分组' | '单位' | '说明', event: Event) {
  if (props.readonly) return
  props.block[field] = (event.target as HTMLInputElement).value
}

function commit() {
  if (!props.readonly) emit('changed')
}

function onWidthNumber(event: Event) {
  if (props.readonly) return
  const value = Number((event.target as HTMLInputElement).value)
  if (!Number.isFinite(value)) return
  setWidth(props.block, Math.round(value))
  emit('changed')
}

function setAlign(value: string) {
  if (props.readonly) return
  props.block.对齐 = value
  emit('changed')
}

function setSize(value: string) {
  if (props.readonly) return
  props.block.字号 = value
  emit('changed')
}

function toggleBold() {
  if (props.readonly) return
  props.block.加粗 = !props.block.加粗
  emit('changed')
}
</script>

<template>
  <div class="extra-body">
    <div class="insp-field">
      <label>键</label>
      <div class="insp-input" :class="{ invalid: !!keyError }">
        <input
          class="mono"
          :value="block.键"
          :disabled="readonly"
          placeholder="数据的落点，模板内唯一"
          @input="onKeyInput"
          @change="commitKey"
        />
      </div>
      <span v-if="keyError" class="field-err">{{ keyError }}</span>
    </div>

    <div class="insp-field">
      <label>分组</label>
      <div class="insp-input">
        <input
          :value="block.分组"
          :disabled="readonly"
          placeholder="分节标题，同组排在一起（可空）"
          @input="onTextInput('分组', $event)"
          @change="commit"
        />
      </div>
    </div>

    <div class="insp-field">
      <label>单位</label>
      <div class="insp-input">
        <input
          :value="block.单位"
          :disabled="readonly"
          placeholder="mm / °（可空）"
          @input="onTextInput('单位', $event)"
          @change="commit"
        />
      </div>
    </div>

    <div class="insp-field">
      <label>精确占宽</label>
      <div class="width-row">
        <div class="insp-input width-input">
          <input
            type="number"
            :min="MIN_COLS"
            :max="COLUMNS"
            step="1"
            :value="cols"
            :disabled="readonly"
            @change="onWidthNumber"
          />
        </div>
        <span class="width-unit">/ {{ COLUMNS }} 栏</span>
      </div>
    </div>

    <div class="insp-field">
      <label>对齐</label>
      <div class="seg">
        <button
          v-for="item in ALIGN_OPTIONS"
          :key="item"
          type="button"
          :class="{ on: block.对齐 === item }"
          :disabled="readonly"
          @click="setAlign(item)"
        >
          {{ item }}
        </button>
      </div>
    </div>

    <div class="insp-field">
      <label>字号</label>
      <div class="seg">
        <button
          v-for="item in SIZE_OPTIONS"
          :key="item"
          type="button"
          :class="{ on: block.字号 === item }"
          :disabled="readonly"
          @click="setSize(item)"
        >
          {{ item }}
        </button>
      </div>
    </div>

    <div class="toggle-row">
      <span class="tr-copy">
        <span>加粗</span>
        <small>录入和预览时正文加粗</small>
      </span>
      <button
        type="button"
        class="switch"
        :class="{ on: block.加粗 }"
        :disabled="readonly"
        role="switch"
        :aria-checked="block.加粗"
        aria-label="切换加粗"
        @click="toggleBold"
      />
    </div>

    <div class="insp-field">
      <label>说明</label>
      <div class="insp-input">
        <input
          :value="block.说明"
          :disabled="readonly"
          placeholder="输入框下面的灰色小字（可空）"
          @input="onTextInput('说明', $event)"
          @change="commit"
        />
      </div>
    </div>
  </div>
</template>

<style scoped src="./TemplateInspector.css"></style>