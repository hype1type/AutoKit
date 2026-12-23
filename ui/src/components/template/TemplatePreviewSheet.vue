<script setup lang="ts">
/**
 * 数据模板页的白色纸面（方案 A）。
 *
 * 只画预览、只 emit：点字段 / 点表选中，点「添加字段」「配置表」抛给 Designer，
 * 真正的改动都在右侧检查器或 TableSection 弹窗里。
 */
import { computed, ref } from 'vue'
import { InfoFilled, Paperclip, Picture, Plus, Tickets } from '@element-plus/icons-vue'

import type { BlockDef, TableDef } from '../../api/pages'
import { isSameRow, layoutCols, rowLayoutOf, splitByDrag, widthOf } from '../../ui/blockWidth'
import { widthLabel } from '../../ui/templateVisual'
import TemplateFieldIcon from './TemplateFieldIcon.vue'

const props = defineProps<{
  blocks: BlockDef[]
  table: TableDef | null
  activeIndex: number
  tableActive: boolean
  readonly: boolean
  /** 排版预览弹窗里打开：块之间给拖宽手柄（和旧版 EntryForm 预览一样能拖）。 */
  resizable?: boolean
}>()

const emit = defineEmits<{
  (e: 'select', index: number): void
  (e: 'select-table'): void
  (e: 'add-field'): void
  (e: 'create-table'): void
  (e: 'edit-table'): void
  (e: 'resize', pairs: { 键: string; cols: number }[]): void
}>()

const columns = computed(() => props.table?.列 ?? [])

function labelOf(block: BlockDef): string {
  return block.显示名 || block.键
}

const SPECIAL_TYPES = new Set([
  '组合块',
  'BOM清单',
  '三维线束',
  '表格',
  '脚本',
  'CATIA宏',
  '判断',
  '复制',
  '知识工程',
  '标准件',
  '交叉引用'
])

function isSpecial(block: BlockDef): boolean {
  return SPECIAL_TYPES.has(block.类型)
}

function specialText(block: BlockDef): string {
  if (block.类型 === '组合块') {
    return `组合块 · ${block.子块?.length ?? 0} 个字段`
  }
  if (block.类型 === '表格') return `表格 · ${block.选项?.length ?? 0} 列`
  if (block.类型 === 'BOM清单') return `BOM清单 · ${block.选项?.[0] || '未配置列'}`
  return `${block.类型}专用控件`
}

function isFullRow(block: BlockDef): boolean {
  return block.类型 === '分隔线' || block.类型 === '小标题'
}

function fieldCols(block: BlockDef): number {
  return layoutCols(block)
}

/** 拖动中的实时栏数覆盖：块键 → 栏数。松手提交后清空。 */
const spanOverride = ref<Record<string, number>>({})
const resizing = ref(false)

/** 分隔线 / 小标题固定整行，算相邻关系时按整栏算，和实际渲染一致。 */
const layoutBlocks = computed(() =>
  props.blocks.map((block) => (isFullRow(block) ? { ...block, 占宽: '整栏' } : block))
)
const rowLayout = computed(() => rowLayoutOf(layoutBlocks.value))

function spanOf(block: BlockDef): number {
  if (isFullRow(block)) return 12
  return spanOverride.value[block.键] ?? fieldCols(block)
}

function canResize(block: BlockDef, hasNext: boolean): boolean {
  if (props.resizable !== true || !hasNext || isFullRow(block)) return false
  return rowLayout.value.ends.has(block.键) !== true
}

/** 拖手柄改左右两块的栏数；逻辑与 EntryForm 拖动一致，只是这里画的是纸面预览块。 */
function startResize(left: BlockDef, right: BlockDef | undefined, event: PointerEvent) {
  if (!right || !canResize(left, true)) return
  const handle = event.currentTarget as HTMLElement | null
  const leftEl = handle?.closest('.fblock') as HTMLElement | null
  const list = leftEl?.parentElement
  if (!leftEl || !list) return
  const rightEl = list.querySelector<HTMLElement>(`[data-block="${CSS.escape(right.键)}"]`)
  if (!rightEl) return

  const a = leftEl.getBoundingClientRect()
  const b = rightEl.getBoundingClientRect()
  if (!isSameRow(a, b)) return

  const total = layoutCols(left) + layoutCols(right)
  const width = b.right - a.left
  if (width <= 0 || splitByDrag(total, 0.5) === null) return

  resizing.value = true
  event.preventDefault()

  const onMove = (moveEvent: PointerEvent) => {
    const pair = splitByDrag(total, (moveEvent.clientX - a.left) / width)
    if (!pair) return
    spanOverride.value = { ...spanOverride.value, [left.键]: pair[0], [right.键]: pair[1] }
  }

  const onUp = () => {
    window.removeEventListener('pointermove', onMove)
    resizing.value = false
    const final = spanOverride.value
    spanOverride.value = {}
    const leftCols = final[left.键]
    const rightCols = final[right.键]
    if (leftCols === undefined || rightCols === undefined) return
    if (leftCols === layoutCols(left) && rightCols === layoutCols(right)) return
    emit('resize', [
      { 键: left.键, cols: leftCols },
      { 键: right.键, cols: rightCols }
    ])
  }

  window.addEventListener('pointermove', onMove)
  window.addEventListener('pointerup', onUp, { once: true })
}

function typeLine(block: BlockDef): string {
  return `${block.类型} · ${widthLabel(widthOf(block))}`
}

function tagPreview(block: BlockDef): string[] {
  const options = (block.选项 ?? []).filter(Boolean).slice(0, 2)
  return options.length > 0 ? options : ['标签']
}
</script>

<template>
  <div class="dw-paper form-sheet" :class="{ resizing }">
    <div v-if="blocks.length === 0" class="paper-empty">
      <InfoFilled class="pe-ico" />
      <b>这张纸目前是空的</b>
      <span>点下面的「添加字段」开始定义这一份模板</span>
    </div>

    <div v-else class="dw-fgrid">
      <div
        v-for="(block, index) in blocks"
        :key="block.键"
        :data-block="block.键"
        class="fblock"
        :class="{
          on: !tableActive && activeIndex === index,
          sep: block.类型 === '分隔线',
          subtitle: block.类型 === '小标题'
        }"
        :style="{ gridColumn: `span ${spanOf(block)}` }"
        @click="emit('select', index)"
      >
        <span
          v-if="canResize(block, index + 1 < blocks.length)"
          class="resizer"
          title="拖动调整宽度"
          @pointerdown.stop="startResize(block, blocks[index + 1], $event)"
        />
        <template v-if="block.类型 === '分隔线'">
          <div class="preview-hr">
            <span v-if="block.显示名">{{ block.显示名 }}</span>
          </div>
        </template>

        <template v-else-if="block.类型 === '小标题'">
          <div class="paper-subtitle">
            <b>{{ labelOf(block) }}</b>
            <span class="fmeta">{{ typeLine(block) }}</span>
          </div>
        </template>

        <template v-else>
          <label class="flabel">
            <span class="fname">
              {{ labelOf(block) }}<i v-if="block.必填" class="req">*</i>
              <em v-if="block.单位" class="unit">（{{ block.单位 }}）</em>
            </span>
            <span class="fmeta">{{ typeLine(block) }}</span>
          </label>

          <div v-if="block.类型 === '长文本'" class="dw-ctrl tall">
            请输入{{ labelOf(block) }}…
          </div>

          <div v-else-if="block.类型 === '图片'" class="dw-ctrl img ctrl-img">
            <Picture class="pic-ico" />
            <span>上传或粘贴{{ labelOf(block) }}</span>
            <small>PNG / JPG · 可拖入</small>
          </div>

          <div v-else-if="block.类型 === '标签'" class="dw-ctrl tags ctrl-tags">
            <span v-for="(item, i) in tagPreview(block)" :key="`${item}-${i}`" class="tag-pill">
              {{ item }} <b>×</b>
            </span>
            <span class="tag-add">+ 添加标签</span>
          </div>

          <div v-else-if="block.类型 === '附件'" class="dw-ctrl att ctrl-att">
            <span class="att-left">
              <Paperclip class="att-ico" />
              <span>拖入文件，或点击选择</span>
            </span>
            <span class="att-act">选择文件</span>
          </div>

          <div v-else-if="block.类型 === '数值'" class="dw-ctrl num">
            {{ block.单位 ? `0.00 ${block.单位}` : '0.00' }}
          </div>

          <div v-else-if="block.类型 === '日期'" class="dw-ctrl">
            <span>选择日期</span>
            <span class="chev">▾</span>
          </div>

          <div v-else-if="block.类型 === '下拉'" class="dw-ctrl">
            <span>{{ block.选项?.[0] || '请选择…' }}</span>
            <span class="chev">▾</span>
          </div>

          <div v-else-if="block.类型 === '链接'" class="dw-ctrl">
            <span>https://… 或本地路径</span>
          </div>

          <div v-else-if="isSpecial(block)" class="dw-ctrl special">
            <TemplateFieldIcon :type="block.类型" class="special-ico" />
            <span>{{ specialText(block) }}</span>
          </div>

          <div v-else class="dw-ctrl">
            <span>{{ block.必填 ? `请输入${labelOf(block)}` : `可选：${labelOf(block)}` }}</span>
          </div>
        </template>
      </div>
    </div>

    <button
      v-if="!readonly"
      type="button"
      class="add-field"
      @click.stop="emit('add-field')"
    >
      <Plus />
      <span>添加字段</span>
    </button>

    <!-- 底部表格块 -->
    <div
      v-if="table"
      class="tblock"
      :class="{ on: tableActive }"
      @click="emit('select-table')"
    >
      <div class="tblock-head">
        <Tickets class="table-ico" />
        <b>表 · {{ table.键 || '未命名' }}</b>
        <span class="tblock-tag">表格块</span>
        <span class="tblock-meta">{{ columns.length }} 列</span>
        <button
          type="button"
          class="tblock-act"
          :disabled="readonly"
          @click.stop="emit('edit-table')"
        >
          配置表
        </button>
      </div>

      <div
        v-if="columns.length"
        class="tblock-grid"
        :style="{ gridTemplateColumns: `repeat(${columns.length}, minmax(0, 1fr))` }"
      >
        <div class="tg-row head">
          <span v-for="column in columns" :key="column.键">
            {{ column.表头?.join(' / ') || column.键 }}
          </span>
        </div>
        <div v-for="row in 2" :key="row" class="tg-row">
          <span v-for="column in columns" :key="`${row}-${column.键}`">
            {{ column.类型 === '数值' ? '0.00' : '—' }}
          </span>
        </div>
      </div>
      <div v-else class="tblock-empty">表还没有列，点「配置表」加列</div>
    </div>

    <button
      v-else
      type="button"
      class="add-table"
      :disabled="readonly"
      @click.stop="emit('create-table')"
    >
      <Plus />
      <span>加一张表</span>
    </button>
  </div>
</template>

<style scoped src="./TemplatePreviewSheet.css"></style>
