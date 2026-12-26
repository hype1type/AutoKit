<script setup lang="ts">
/**
 * 一个块：标签 + 控件。
 *
 * 从 `EntryForm.vue` 里拆出来的（那个文件 670 多行，模板里光这一块就占了
 * 一百多行）。职责很窄：**怎么画一块**，不碰条目的存读。
 *
 * 三段判定顺序不能变：
 *
 * 1. 小标题 —— 占一整行，只有文字；
 * 2. 专用控件（判断 / 复制 / 脚本 / CATIA宏 / 知识工程 / 标准件）—— 走注册表；
 * 3. 通用控件 —— 查看态出文字、编辑态按类型出输入框。
 *
 * 查看态与编辑态共用同一条链，区别只在 `readonly`。别再为某个类型补一段
 * 并列的 `v-if`：漏改过一次（查看视图里脚本块、CATIA宏块没有执行按钮），
 * 见 AGENTS.md §2。
 */
import { computed } from 'vue'
import { Files, Plus } from '@element-plus/icons-vue'

import type { BlockDef } from '../../api/pages'
import DraftInput from '../common/DraftInput.vue'
import { blockIcon } from '../../ui/blockIcons'
import { specialField } from '../../ui/blockKinds'
import { blockStyleVars } from '../../ui/blockStyle'
import { FULL, layoutCols } from '../../ui/blockWidth'
import type { EntryFieldApi } from './entryFieldApi'

const props = defineProps<{
  block: BlockDef
  /** 只读（「查看」视图）：只渲染值，不给输入框。 */
  readonly: boolean
  /** 图片块已经做好的缩略图（媒体路径 → blob URL，空串表示读不出来）。 */
  thumbs: Record<string, string>
  api: EntryFieldApi
  /**
   * 临时覆盖的栏数（拖分隔条时父级塞进来的实时值）。
   *
   * 拖动过程中只改这个，不碰模板 —— 松手才提交；松手后模板一更新，这里就空了。
   * 没有它拖动会一格一格跳（每次都等模板往返）。
   */
  span?: number
  /** 右侧给不给拖拽手柄（只有模板的排版预览里给，录入界面不给）。 */
  resizable?: boolean
}>()

const emit = defineEmits<{ (e: 'resizeDown', event: PointerEvent): void }>()

/** 这类块有没有专用控件（有就走注册表，没有走通用分支）。 */
const special = computed(() => specialField(props.block.类型)?.component ?? null)

/**
 * 在 12 栏栅格里跨几栏。父级 `.fields` 是 `repeat(12, 1fr)`，这里只负责
 * `grid-column: span N` —— 栅格的轨数只有父级一处定义。
 */
const cols = computed(() => props.span ?? layoutCols(props.block))

/** 整栏：块与块之间的分隔线要横着画，竖线没意义。 */
const wide = computed(() => cols.value >= FULL)

/** 块根元素的类型修饰类：方案 D 用它们区分小标题 / 分隔线 / 普通字段。 */
const kindClass = computed(() =>
  props.block.类型 === '小标题'
    ? 'blk-heading'
    : props.block.类型 === '分隔线'
      ? 'blk-divider'
      : 'blk-field'
)

/** 下拉值 → 状态标签色调（通过 / 待定 / 异常 / 普通），让查看态一眼分出状态。 */
function selectTone(text: string): 'ok' | 'warn' | 'bad' | 'accent' {
  if (/超差|不合格|失败|异常|停用|否|断链/.test(text)) return 'bad'
  if (/待|草稿|暂|未|停用前/.test(text)) return 'warn'
  if (/通过|合格|已校核|正常|是|完成|有效|启用/.test(text)) return 'ok'
  return 'accent'
}
</script>

<template>
  <div
    class="field"
    :class="[wide && 'wide', kindClass, { 'is-readonly': readonly }]"
    :data-block="block.键"
    :data-kind="block.类型"
    :style="[blockStyleVars(block), { gridColumn: `span ${cols}` }]"
  >
    <!--
      拖拽手柄：骑在块右侧的栏间空隙上（`right: -8px` 正好压在 14px 的 gap 里）。
      只有排版预览里才给 —— 录入界面拖不动模板。
    -->
    <span
      v-if="resizable"
      class="resizer"
      title="拖动改宽：左右两块此消彼长"
      @pointerdown="(event: PointerEvent) => emit('resizeDown', event)"
    />

    <label class="label">
      <span class="blk-ico" aria-hidden="true">{{ blockIcon(block.类型) }}</span>
      <!--
        没填显示名时这里显示的是**键**（`txt01` 这种）。标成等宽体 + 虚线底，
        让录入的人知道「这不是给我看的字段名，是模板里没起名」——
        以前两者长得一模一样，界面上没法区分。
      -->
      <span
        :class="{ 'key-fallback': !block.显示名 }"
        :title="block.显示名 ? '' : '这个块没填显示名，表单上直接用键（可在数据模板里补一个）'"
      >
        {{ block.显示名 || block.键 }}
      </span>
      <span v-if="block.必填" class="req">*</span>
      <span v-if="block.单位" class="unit">（{{ block.单位 }}）</span>
      <el-tooltip v-if="block.说明" :content="block.说明" placement="top">
        <span class="q">?</span>
      </el-tooltip>
    </label>

    <div v-if="block.类型 === '小标题'" class="sub-title">
      {{ api.textOf(block.键) || block.显示名 || '（小标题）' }}
    </div>

    <!-- 分隔线：查看态和编辑态都只画一条线；以前查看态会落到通用分支显示一个「—」 -->
    <div v-else-if="block.类型 === '分隔线'" class="hr-block">
      <span v-if="block.显示名" class="hint">{{ block.显示名 }}</span>
    </div>

    <component :is="special" v-else-if="special" v-bind="api.specialProps(block)" />

    <!-- 通用块 · 查看视图：值直接排出来，不给输入框 -->
    <template v-else-if="readonly">
      <div v-if="block.类型 === '图片'" class="images">
        <div
          v-for="(stored, index) in api.listOf(block.键)"
          :key="stored"
          class="thumb"
        >
          <el-image
            v-if="thumbs[stored]"
            :src="thumbs[stored]"
            :preview-src-list="[thumbs[stored]]"
            fit="contain"
            class="thumb-img"
            preview-teleported
          />
          <div v-else class="thumb-empty hint">无预览</div>
          <span class="thumb-name mono" :title="stored">
            <b>{{ String(index + 1).padStart(2, '0') }}</b>{{ stored.split('/').pop() }}
          </span>
        </div>
        <span v-if="api.listOf(block.键).length === 0" class="value">—</span>
      </div>

      <div v-else-if="block.类型 === '数值'" class="num-line">
        <span class="value">{{ api.textOf(block.键) || '—' }}</span>
        <span v-if="block.单位" class="unit">{{ block.单位 }}</span>
      </div>

      <div v-else-if="block.类型 === '下拉'" class="select-value">
        <span v-if="api.textOf(block.键)" class="d-select-tag" :class="selectTone(api.textOf(block.键))">
          <span class="tdot" />
          {{ api.textOf(block.键) }}
        </span>
        <span v-else class="value">—</span>
      </div>

      <div v-else class="value" :class="{ pre: block.类型 === '长文本' }">
        {{ api.textOf(block.键) || '—' }}
      </div>
    </template>

    <el-select
      v-else-if="block.类型 === '下拉'"
      :model-value="api.textOf(block.键)"
      clearable
      filterable
      placeholder="（未选）"
      @update:model-value="api.setText(block.键, String($event ?? ''))"
    >
      <el-option v-for="option in block.选项" :key="option" :label="option" :value="option" />
    </el-select>

    <el-input
      v-else-if="block.类型 === '长文本'"
      :model-value="api.textOf(block.键)"
      type="textarea"
      :autosize="{ minRows: 2, maxRows: 8 }"
      @update:model-value="api.setText(block.键, String($event ?? ''))"
    />

    <DraftInput
      v-else-if="block.类型 === '数值'"
      :model-value="api.textOf(block.键)"
      inputmode="decimal"
      @update:model-value="(value: string) => api.setNumber(block.键, value)"
    />

    <el-date-picker
      v-else-if="block.类型 === '日期'"
      :model-value="api.textOf(block.键)"
      type="date"
      value-format="YYYY-MM-DD"
      placeholder="选日期"
      @update:model-value="api.setText(block.键, String($event ?? ''))"
    />

    <div v-else-if="block.类型 === '图片'" class="images">
      <div v-for="stored in api.listOf(block.键)" :key="stored" class="thumb">
        <el-image
          v-if="thumbs[stored]"
          :src="thumbs[stored]"
          :preview-src-list="[thumbs[stored]]"
          fit="contain"
          class="thumb-img"
          preview-teleported
        />
        <div v-else class="thumb-empty hint">无预览</div>
        <el-button
          class="thumb-del"
          size="small"
          circle
          type="danger"
          text
          title="从条目里去掉这张图（文件仍留在页面目录）"
          @click="api.removeImage(block, stored)"
        >
          ×
        </el-button>
        <span class="thumb-name mono" :title="stored">{{ stored.split('/').pop() }}</span>
      </div>
      <el-button size="small" :icon="Plus" @click="api.addImage(block)">选图</el-button>
      <el-button
        size="small"
        :icon="Files"
        title="把剪贴板里的图片贴进来（先截图或复制图片）"
        @click="api.pasteImageInto(block)"
      >
        粘贴
      </el-button>
    </div>

    <el-input
      v-else
      :model-value="api.textOf(block.键)"
      :placeholder="block.类型 === '链接' ? 'https://… 或本地路径' : ''"
      @update:model-value="api.setText(block.键, String($event ?? ''))"
    />
  </div>
</template>

<style scoped>
.field {
  display: flex;
  flex-direction: column;
  gap: 3px;
  min-width: 0;
  /* 拖拽手柄靠它定位（父级 `.fields` 里也有一条，两处都写是为了单独用时不塌） */
  position: relative;
}

/*
 * 拖拽手柄：骑在两个块中间那道 14px 的空隙上（`right: -8px`）。
 * 平时全透明，hover / 拖动时才冒出强调色 —— 预览里满屏竖条会很吵。
 */
.resizer {
  position: absolute;
  top: 0;
  bottom: 0;
  right: -8px;
  width: 12px;
  cursor: col-resize;
  z-index: 2;
  /* 触摸端别把拖动当成滚动 */
  touch-action: none;
}

.resizer::before {
  content: '';
  position: absolute;
  inset: 0 5px;
  border-radius: var(--radius-micro);
  background: transparent;
}

.resizer:hover::before,
.resizer:active::before {
  background: var(--accent);
}

/* 块之间一条淡淡的分隔线：一屏下来好几块，没线看着是糊在一起的一坨 */
.hr-block {
  grid-column: 1 / -1;
  border-top: 1px solid var(--border);
  padding-top: 2px;
  min-height: 1px;
}

.blk-ico {
  display: none;
}

.label {
  font-size: var(--block-label-size, 11px);
  color: var(--muted);
  display: flex;
  align-items: center;
  gap: 4px;
}

/* 键兜底的标签：等宽体 + 虚线底，和「人起的显示名」区分开 */
.key-fallback {
  font-family: var(--font-mono);
  border-bottom: 1px dashed color-mix(in srgb, var(--muted) 50%, transparent);
  cursor: help;
}

.req {
  color: var(--danger);
}

.unit {
  color: var(--hint-text);
}

.q {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  width: 13px;
  height: 13px;
  border-radius: 50%;
  border: 1px solid var(--border);
  color: var(--hint-text);
  font-size: var(--font-size-2xs);
  cursor: help;
}

.sub-title {
  font-size: var(--block-size, 13px);
  font-weight: var(--block-weight, 600);
  text-align: var(--block-align, left);
  padding: 2px 0;
}

/* 只读视图里的值：和输入框同一行高，看起来仍是「一格」 */
.value {
  min-height: 24px;
  padding: 3px 8px;
  border: 1px solid transparent;
  border-radius: var(--radius-sm);
  background: var(--sheet-bg);
  font-size: var(--block-size, 12.5px);
  font-weight: var(--block-weight, 400);
  text-align: var(--block-align, left);
  color: var(--text);
  word-break: break-word;
}

.value.pre {
  white-space: pre-wrap;
}

/*
 * 模板里配的「对齐 / 字号 / 加粗」落到输入框上。
 *
 * 变量由 `:style` 挂在 `.field` 上（见 `ui/blockStyle.ts`），这里是唯一的消费点：
 * 输入框、多行框、日期框的内层都用同一组变量，否则「改了字号只有查看态变」。
 * 下拉的候选项是 flex 排的，text-align 对它没意义，所以只给输入类元素。
 */
.field :deep(.el-input__inner),
.field :deep(.el-textarea__inner) {
  text-align: var(--block-align, left);
  font-size: var(--block-size, inherit);
  font-weight: var(--block-weight, 400);
}

.chips {
  display: flex;
  flex-wrap: wrap;
  gap: 4px;
  align-items: center;
}

.chip {
  font-size: var(--font-size-sm);
}

.parts-select {
  width: 100%;
}

.images {
  display: flex;
  gap: 8px;
  flex-wrap: wrap;
  align-items: flex-start;
}

.thumb {
  position: relative;
  width: 100px;
  display: flex;
  flex-direction: column;
  align-items: center;
  gap: 2px;
  border: 1px solid var(--border);
  border-radius: var(--radius-sm);
  padding: 4px;
  background: var(--sheet-bg);
}

.thumb-img {
  width: 90px;
  height: 90px;
  background: var(--color-surface);
}

.thumb-empty {
  width: 90px;
  height: 90px;
  display: flex;
  align-items: center;
  justify-content: center;
}

.thumb-name {
  font-size: 9px;
  color: var(--muted);
  max-width: 90px;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.thumb-del {
  position: absolute;
  top: -6px;
  right: -6px;
  width: 18px;
  height: 18px;
  min-height: 18px;
  padding: 0;
  border-radius: 50%;
  background: var(--panel);
}
</style>
