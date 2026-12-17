<script setup lang="ts">
/**
 * 数据模板页「预览 + 检查器」布局里的表单预览。
 *
 * 按 Demo D 方案的纸面表单还原：12 栏栅格、每块状态占位、底部表占位。
 * 只画预览，不改草稿：点字段 / 点表只 emit 选中或打开表设置，真正的改动在检查器。
 * 占宽和类型图标两边共用 `blockWidth` 与 `TemplateFieldIcon`，避免和检查器口径不一致。
 */
import { computed } from 'vue'
import { InfoFilled, Paperclip, Picture, Plus, Tickets, View } from '@element-plus/icons-vue'

import type { BlockDef, TableDef } from '../../api/pages'
import { layoutCols, widthOf } from '../../ui/blockWidth'
import { widthLabel } from '../../ui/templateVisual'
import TemplateFieldIcon from './TemplateFieldIcon.vue'

const props = defineProps<{
  blocks: BlockDef[]
  table: TableDef | null
  activeIndex: number
  readonly: boolean
}>()

const emit = defineEmits<{
  (e: 'select', index: number): void
  (e: 'create-table'): void
  (e: 'edit-table'): void
}>()

const columns = computed(() => props.table?.列 ?? [])

/** 预览里块名：和录入表单一致，空显示名退回键。 */
function labelOf(block: BlockDef): string {
  return block.显示名 || block.键
}

/** 类型里有专用控件的：预览里给一块带图标的占位，别硬画成普通输入框。 */
const SPECIAL_TYPES = new Set([
  '分组',
  '选型',
  '原理图',
  '线束',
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
  if (block.类型 === '分组' || block.类型 === '选型' || block.类型 === '原理图' || block.类型 === '线束') {
    return `${block.类型} · ${block.子块?.length ?? 0} 个字段`
  }
  if (block.类型 === '表格') return `表格 · ${block.选项?.length ?? 0} 列`
  if (block.类型 === 'BOM清单') return `BOM清单 · ${block.选项?.[0] || '未配置列'}`
  return `${block.类型}专用控件`
}

function fieldCols(block: BlockDef): number {
  return layoutCols(block)
}

function tipText(block: BlockDef): string {
  return `${block.类型} · 占宽 ${widthLabel(widthOf(block))}`
}

function tagPreview(block: BlockDef): string[] {
  const options = (block.选项 ?? []).filter(Boolean).slice(0, 2)
  return options.length > 0 ? options : ['标签']
}
</script>

<template>
  <div class="form-sheet">
    <div class="sheet-head d-sheet-head">
      <div class="d-preview-cap">
        <View class="cap-ico" />
        <b>录入表单预览</b>
        <span>点字段选中，右侧直接改属性</span>
      </div>
      <div class="sh-badges">
        <span class="tag green">实时预览</span>
        <span class="tag">{{ blocks.length }} 个字段</span>
      </div>
    </div>

    <div class="sheet-body">
      <div v-if="blocks.length === 0" class="sheet-no-fields">
        还没有字段，点右上角「加一块」开始定义
      </div>

      <div
        v-for="(block, index) in blocks"
        :key="block.键"
        class="fld"
        :class="{ sel: activeIndex === index, 'fld-hr': block.类型 === '分隔线' }"
        :style="{ gridColumn: `span ${fieldCols(block)}` }"
        @click="emit('select', index)"
      >
        <template v-if="block.类型 === '分隔线'">
          <div class="preview-hr">
            <span v-if="block.显示名">{{ block.显示名 }}</span>
          </div>
        </template>

        <template v-else>
          <div class="fld-label">
            <span :class="{ 'key-fallback': !block.显示名 }">{{ labelOf(block) }}</span>
            <span v-if="block.必填" class="star">*</span>
            <span v-if="block.单位" class="unit">（{{ block.单位 }}）</span>
            <span class="fld-tip">{{ tipText(block) }}</span>
          </div>

          <template v-if="block.类型 === '小标题'">
            <div class="sheet-subtitle">{{ labelOf(block) || '（小标题）' }}</div>
          </template>

          <template v-else-if="block.类型 === '长文本'">
            <div class="inp area">
              <span>请输入{{ labelOf(block) }}…</span>
            </div>
          </template>

          <template v-else-if="block.类型 === '图片'">
            <div class="inp img">
              <Picture class="pic-ico" />
              <span>上传或粘贴{{ labelOf(block) }}</span>
              <small>支持 PNG / JPG，可拖入</small>
            </div>
          </template>

          <template v-else-if="block.类型 === '标签'">
            <div class="inp tags">
              <span v-for="(item, index) in tagPreview(block)" :key="`${item}-${index}`" class="tag-pill">
                {{ item }} <b>×</b>
              </span>
              <span class="tag-add">+ 添加标签</span>
            </div>
          </template>

          <template v-else-if="block.类型 === '附件'">
            <div class="inp att">
              <span class="att-left">
                <Paperclip class="att-ico" />
                <span>拖入文件，或点击选择</span>
              </span>
              <span class="att-act">选择文件</span>
            </div>
          </template>

          <template v-else-if="block.类型 === '数值'">
            <div class="inp">
              <span>{{ block.单位 ? `0.00 ${block.单位}` : '0.00' }}</span>
            </div>
          </template>

          <template v-else-if="block.类型 === '日期'">
            <div class="inp"><span>选择日期</span></div>
          </template>

          <template v-else-if="block.类型 === '下拉'">
            <div class="inp"><span>{{ block.选项?.[0] || '（未选）' }}</span></div>
          </template>

          <template v-else-if="block.类型 === '链接'">
            <div class="inp"><span>https://… 或本地路径</span></div>
          </template>

          <template v-else-if="isSpecial(block)">
            <div class="inp special">
              <TemplateFieldIcon :type="block.类型" class="special-ico" />
              <span>{{ specialText(block) }}</span>
            </div>
          </template>

          <template v-else>
            <div class="inp">
              <span>{{ block.必填 ? `请输入${labelOf(block)}` : `可选：${labelOf(block)}` }}</span>
            </div>
          </template>
        </template>
      </div>

      <div class="sheet-table">
        <div class="sheet-table-head">
          <Tickets class="table-ico" />
          <span>表{{ table ? ` · ${table.键 || '未命名'}` : '' }}</span>
          <span class="hint">{{ table ? `${columns.length} 列` : '可选 · 尺寸 / 参数表' }}</span>
          <button
            v-if="table"
            type="button"
            class="soft-btn"
            :disabled="readonly"
            @click.stop="emit('edit-table')"
          >
            配置表
          </button>
          <button
            v-else
            type="button"
            class="soft-btn"
            :disabled="readonly"
            @click.stop="emit('create-table')"
          >
            <Plus class="btn-ico" />
            <span>加一张表</span>
          </button>
        </div>

        <div
          v-if="table && columns.length"
          class="sheet-grid"
          :style="{ gridTemplateColumns: `repeat(${columns.length}, minmax(0, 1fr))` }"
        >
          <div class="sg-row head">
            <span v-for="column in columns" :key="column.键">
              {{ column.表头?.join(' / ') || column.键 }}
            </span>
          </div>
          <div class="sg-row">
            <span v-for="column in columns" :key="column.键">
              {{ column.类型 === '数值' ? '0.00' : '—' }}
            </span>
          </div>
        </div>

        <div v-else class="sheet-empty">
          <InfoFilled class="empty-ico" />
          <span v-if="table">表还没有列，点「配置表」加列</span>
          <span v-else>这个模板没有配置表格，只用上面的字段录文字 / 数值</span>
        </div>
      </div>
    </div>
  </div>
</template>

<style scoped src="./TemplatePreviewSheet.css"></style>