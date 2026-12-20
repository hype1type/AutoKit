<script setup lang="ts">
/**
 * 数据模板页的白色纸面（方案 A）。
 *
 * 只画预览、只 emit：点字段 / 点表选中，点「添加字段」「配置表」抛给 Designer，
 * 真正的改动都在右侧检查器或 TableSection 弹窗里。
 */
import { computed } from 'vue'
import { InfoFilled, Paperclip, Picture, Plus, Tickets } from '@element-plus/icons-vue'

import type { BlockDef, TableDef } from '../../api/pages'
import { layoutCols, widthOf } from '../../ui/blockWidth'
import { widthLabel } from '../../ui/templateVisual'
import TemplateFieldIcon from './TemplateFieldIcon.vue'

const props = defineProps<{
  blocks: BlockDef[]
  table: TableDef | null
  activeIndex: number
  tableActive: boolean
  readonly: boolean
}>()

const emit = defineEmits<{
  (e: 'select', index: number): void
  (e: 'select-table'): void
  (e: 'add-field'): void
  (e: 'create-table'): void
  (e: 'edit-table'): void
}>()

const columns = computed(() => props.table?.列 ?? [])

function labelOf(block: BlockDef): string {
  return block.显示名 || block.键
}

const SPECIAL_TYPES = new Set([
  '组合块',
  'BOM清单',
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

function fieldCols(block: BlockDef): number {
  return layoutCols(block)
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
  <div class="dw-paper form-sheet">
    <div v-if="blocks.length === 0" class="paper-empty">
      <InfoFilled class="pe-ico" />
      <b>这张纸目前是空的</b>
      <span>点下面的「添加字段」开始定义这一份模板</span>
    </div>

    <div v-else class="dw-fgrid">
      <div
        v-for="(block, index) in blocks"
        :key="block.键"
        class="fblock"
        :class="{
          on: !tableActive && activeIndex === index,
          sep: block.类型 === '分隔线',
          subtitle: block.类型 === '小标题'
        }"
        :style="{ gridColumn: `span ${block.类型 === '分隔线' || block.类型 === '小标题' ? 12 : fieldCols(block)}` }"
        @click="emit('select', index)"
      >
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