<script setup lang="ts">
/**
 * 线束的身份信息：编号 / 名称 / 图号，以及保存、删除。
 *
 * 为什么单独拆出来：这三项原来挤在详情头部一行裸输入框里，和「保存 / 删除」
 * 混在同一条线上 —— 看不出哪个是标题、哪个是按钮，图号还是一个 220px 的
 * 「多个用、分隔」长条（改中间那个要数逗号）。
 *
 * 现在分两层：
 *
 * - **第一行是身份**：`HX-0101 · 前舱线束`，等宽字体 + 正常字体，读起来像标题；
 *   出错/存盘操作留在右侧。
 * - **第二行是图号**：一条一个 chip，点开就地改、✕ 删、＋ 加。
 *
 * **就地改父给的草稿**（与 `PinTable` 同一套口径）：这些字段只属于这条线束，
 * 复制一份副本再回写，只会多一处「忘了同步」。草稿的未保存状态是父那边
 * 用 JSON 比对算的，这里不需要额外通知。
 */
import type { HarnessDoc } from '../../api/harness'
import InlineText from '../common/InlineText.vue'

const props = defineProps<{
  /** 打开着的线束草稿（就地改）。 */
  doc: HarnessDoc
  /** 有未保存的改动。 */
  dirty: boolean
  /** 正在存盘。 */
  busy?: boolean
}>()

const emit = defineEmits<{
  save: []
  remove: []
}>()

/** 改一张图号。清空 = 删掉这条，不留空串（空串在保存时会被后端当非法图号拒掉）。 */
function setSheet(index: number, value: string): void {
  if (!value) {
    props.doc.drawings.splice(index, 1)
    return
  }
  props.doc.drawings[index] = value
}

/**
 * 加一张。**先塞空串**让人看见「这里多了一个待填的」，而不是开个输入框。
 *
 * 空串在保存前必须补上：后端会拒「没图号的图页」，而且拒绝的时候不说哪一条，
 * 所以这里用 placeholder 把人往那儿引。
 */
function addSheet(): void {
  props.doc.drawings.push('')
}
</script>

<template>
  <header class="head">
    <div class="row ident">
      <InlineText v-model="doc.code" mono placeholder="线束号" class="code" />
      <span class="sep">·</span>
      <InlineText v-model="doc.name" placeholder="未命名线束" class="name" />
      <span class="fill" />
      <span v-if="dirty" class="dirty">未保存</span>
      <el-button size="small" type="primary" :loading="busy" @click="emit('save')">保存</el-button>
      <el-button size="small" @click="emit('remove')">删除</el-button>
    </div>

    <div class="row drawings">
      <span class="label">图号</span>
      <span v-for="(sheet, index) in doc.drawings" :key="index" class="chip">
        <InlineText
          :model-value="sheet"
          mono
          placeholder="填图号"
          @update:model-value="setSheet(index, $event)"
        />
        <span class="chip-del" title="删掉这张图号" @click="setSheet(index, '')">✕</span>
      </span>
      <span class="chip-add" title="加一张图号" @click="addSheet">＋</span>
      <span v-if="!doc.drawings.length" class="hint">还没有图号：导线按接插件的图页继承</span>
    </div>
  </header>
</template>

<style scoped>
.head {
  flex: none;
  padding: 7px 10px 6px;
  border-bottom: 1px solid var(--border);
}

.row {
  display: flex;
  align-items: center;
  gap: 6px;
  min-width: 0;
}

.ident {
  font-size: 14px;
}

.code {
  font-weight: 600;
}

.name {
  color: var(--muted);
  max-width: 320px;
}

.sep {
  color: var(--hint-text);
}

.fill {
  flex: 1;
}

.dirty {
  font-size: 11px;
  color: var(--card-warn);
}

.drawings {
  margin-top: 4px;
  gap: 4px;
  flex-wrap: wrap;
  font-size: 11px;
}

.label {
  color: var(--hint-text);
}

.chip {
  display: inline-flex;
  align-items: center;
  gap: 2px;
  padding: 0 4px 0 5px;
  border: 1px solid var(--border);
  border-radius: 999px;
  font-family: var(--font-mono);
  font-size: 11px;
  background: var(--panel);
}

.chip-del {
  color: var(--hint-text);
  font-size: 9px;
  padding: 0 1px;
  cursor: pointer;
}

.chip-del:hover {
  color: var(--danger);
}

.chip-add {
  padding: 0 6px;
  border: 1px dashed var(--border);
  border-radius: 999px;
  color: var(--hint-text);
  cursor: pointer;
  line-height: 16px;
}

.chip-add:hover {
  color: var(--accent);
  border-color: var(--accent);
}

.hint {
  color: var(--hint-text);
}
</style>
