<script setup lang="ts">
/**
 * 配电盒 / 保险丝盒管理弹窗（方案 A 左栏「管理」入口）。
 *
 * 只画 + emit：盒体的增删改都归 `PowerView`，这里不持副本。
 * 上游下拉 = 常电/点火/附件 + 其它盒体 + 本盒里的保险丝（与旧版选项一致）。
 */
import type { BoxRow, FuseRow } from '../../api/harness'
import { SOURCE_CONSTANTS, sourceText } from '../../ui/power'

const props = defineProps<{
  modelValue: boolean
  boxes: BoxRow[]
  fuses: FuseRow[]
}>()

const emit = defineEmits<{
  'update:modelValue': [value: boolean]
  add: []
  patch: [index: number, patch: Partial<BoxRow>]
  remove: [index: number]
}>()

function supplyOptions(box: BoxRow): Array<{ value: string; label: string }> {
  const out = SOURCE_CONSTANTS.map((value) => ({
    value,
    label: sourceText(value, props.fuses)
  }))
  for (const other of props.boxes) {
    if (other === box || !other.id) continue
    if (out.some((item) => item.value === other.id)) continue
    out.push({ value: other.id, label: `上游盒体 ${other.code || '未编号'}` })
  }
  if (box.id) {
    for (const fuse of props.fuses) {
      if (fuse.boxId !== box.id || !fuse.id) continue
      out.push({ value: fuse.id, label: `上游保险丝 ${fuse.code || '未编号'}` })
    }
  }
  const raw = (box.supply ?? '').trim()
  if (raw && !out.some((item) => item.value === raw)) {
    out.push({ value: raw, label: sourceText(raw, props.fuses) })
  }
  return out
}

function fuseCount(box: BoxRow): number {
  if (!box.id) return 0
  return props.fuses.filter((fuse) => fuse.boxId === box.id).length
}
</script>

<template>
  <el-dialog
    :model-value="modelValue"
    width="720px"
    append-to-body
    :show-close="false"
    class="pw-box-dialog"
    @update:model-value="(value: boolean) => emit('update:modelValue', value)"
  >
    <template #header>
      <div class="dlg-head">
        <div>
          <b>配电盒 / 保险丝盒</b>
          <span>盒体是整车的一个零件；保险丝用「配电盒 + 槽位」落槽</span>
        </div>
        <span class="fill" />
        <button type="button" class="add-btn" @click="emit('add')">+ 新增配电盒</button>
      </div>
    </template>

    <div v-if="boxes.length" class="box-list">
      <div class="box-cols">
        <span>编号</span>
        <span>名称</span>
        <span>上游进线</span>
        <span>落槽</span>
        <span />
      </div>
      <div v-for="(box, index) in boxes" :key="box.id || `new-${index}`" class="box-row">
        <el-input
          :model-value="box.code"
          size="small"
          placeholder="IP-1"
          @update:model-value="(value: string) => emit('patch', index, { code: value })"
        />
        <el-input
          :model-value="box.name"
          size="small"
          placeholder="仪表板保险丝盒"
          @update:model-value="(value: string) => emit('patch', index, { name: value })"
        />
        <el-select
          :model-value="box.supply"
          size="small"
          filterable
          allow-create
          default-first-option
          placeholder="上游进线"
          @update:model-value="(value: string) => emit('patch', index, { supply: value })"
        >
          <el-option
            v-for="item in supplyOptions(box)"
            :key="item.value"
            :label="item.label"
            :value="item.value"
          />
        </el-select>
        <span class="slot-count">
          {{ box.id ? `${fuseCount(box)} 条保险丝` : '保存后挂保险丝' }}
        </span>
        <button
          type="button"
          class="del-btn"
          title="删除配电盒"
          @click="emit('remove', index)"
        >
          ✕
        </button>
      </div>
    </div>
    <div v-else class="dlg-empty">
      还没有配电盒。点「新增配电盒」建一个（比如 IP-1 仪表板保险丝盒），保险丝的配电盒字段才有得选。
    </div>

    <template #footer>
      <el-button size="small" @click="emit('update:modelValue', false)">关闭</el-button>
    </template>
  </el-dialog>
</template>

<style scoped>
.dlg-head {
  display: flex;
  align-items: center;
  gap: 10px;
  min-width: 0;
}

.dlg-head > div {
  display: flex;
  flex-direction: column;
  gap: 2px;
  min-width: 0;
}

.dlg-head b {
  font-size: 14px;
  color: var(--color-text);
}

.dlg-head span {
  font-size: 11px;
  color: var(--color-text-muted);
}

.fill {
  flex: 1;
}

.add-btn {
  height: 28px;
  padding: 0 10px;
  border-radius: 6px;
  border: 1px solid var(--color-border);
  background: var(--color-surface);
  color: var(--color-text);
  font-size: 11.5px;
  cursor: pointer;
  white-space: nowrap;
}

.add-btn:hover {
  border-color: var(--color-accent-border);
  color: var(--color-accent-soft-fg);
  background: var(--color-accent-soft);
}

.box-list {
  display: flex;
  flex-direction: column;
  gap: 5px;
}

.box-cols,
.box-row {
  display: grid;
  grid-template-columns: 78px minmax(120px, 1fr) minmax(130px, 1fr) 92px 28px;
  gap: 6px;
  align-items: center;
}

.box-cols {
  padding: 0 2px 3px;
  font-size: 10px;
  color: var(--color-text-faint);
}

.box-row {
  padding: 6px;
  border: 1px solid var(--color-border-subtle);
  border-radius: 8px;
  background: var(--color-surface-subtle);
}

.box-row :deep(.el-input__wrapper),
.box-row :deep(.el-select__wrapper) {
  border-radius: 6px;
  min-height: 27px;
  font-size: 11.5px;
}

.box-row :deep(.el-select) {
  width: 100%;
}

.slot-count {
  font-size: 10px;
  color: var(--color-text-muted);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}

.del-btn {
  width: 26px;
  height: 26px;
  border-radius: 6px;
  border: 1px solid var(--color-border);
  background: var(--color-surface);
  color: var(--color-text-faint);
  font-size: 11px;
  cursor: pointer;
}

.del-btn:hover {
  color: var(--color-danger);
  border-color: var(--color-danger);
  background: var(--color-danger-soft);
}

.dlg-empty {
  padding: 20px 14px;
  border: 1px dashed var(--color-border);
  border-radius: 9px;
  background: var(--color-surface-subtle);
  color: var(--color-text-muted);
  font-size: 11.5px;
  line-height: 1.7;
  text-align: center;
}
</style>