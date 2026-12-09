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
 *   出错的标记与存盘操作留在右侧。
 * - **第二行是图号**：一条一个只读 chip。
 *
 * **改都走弹窗（`HarnessDialog`）**。这两行天天要读、很少要改，就地编辑会让每个
 * 字段都长着输入框的边框与 hover 态 —— 读的时候一直在提示「你能改我」，反而看不出
 * 哪个是标题。标题本身也能点开弹窗，给「不知道点编辑」的人留一条路。
 */
import { ref } from 'vue'
import { Edit } from '@element-plus/icons-vue'

import type { HarnessDoc } from '../../api/harness'
import HarnessDialog from './HarnessDialog.vue'

const props = defineProps<{
  /** 打开着的线束草稿（弹窗确定后直接写进它）。 */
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

const showInfo = ref(false)

/** 弹窗确定：四个字段一起写回草稿（图号是整份替换，不是逐条改）。 */
function applyInfo(info: {
  code: string
  name: string
  drawings: string[]
  remark: string
}): void {
  props.doc.code = info.code
  props.doc.name = info.name
  props.doc.drawings = info.drawings
  props.doc.remark = info.remark
}
</script>

<template>
  <header class="head">
    <div class="row ident">
      <span class="code mono" title="点一下改线束信息" @click="showInfo = true">
        {{ doc.code || '新手线束' }}
      </span>
      <span class="sep">·</span>
      <span class="name" :class="{ blank: !doc.name }" @click="showInfo = true">
        {{ doc.name || '未命名线束' }}
      </span>
      <span class="fill" />
      <span v-if="dirty" class="dirty">未保存</span>
      <el-button size="small" text :icon="Edit" @click="showInfo = true">编辑</el-button>
      <el-button size="small" type="primary" :loading="busy" @click="emit('save')">保存</el-button>
      <el-button size="small" @click="emit('remove')">删除</el-button>
    </div>

    <div class="row drawings">
      <span class="label">图号</span>
      <span v-for="(sheet, index) in doc.drawings" :key="index" class="chip mono">{{ sheet }}</span>
      <span v-if="!doc.drawings.length" class="hint">还没有图号：导线按接插件的图页继承</span>
    </div>

    <HarnessDialog v-model="showInfo" :doc="doc" @save="applyInfo" />
  </header>
</template>

<style scoped>
.head {
  flex: none;
  padding: 8px 16px 7px;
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
  cursor: pointer;
}

.name {
  color: var(--muted);
  max-width: 320px;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  cursor: pointer;
}

.name.blank {
  color: var(--hint-text);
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

/* 图号只是标注，不是控件：去边框、浅底，比一排白底 chip 安静 */
.chip {
  padding: 0 7px;
  border-radius: 4px;
  font-size: 11px;
  line-height: 17px;
  color: var(--muted);
  background: var(--row-hover);
}

.hint {
  color: var(--hint-text);
}
</style>
