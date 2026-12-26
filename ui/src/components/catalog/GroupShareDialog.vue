<script setup lang="ts">
/**
 * 组共用（旧版 catalog/group.rs 的「组共用」面板）。
 *
 * 一个分组（同页 / 并组的编号）共用同一套图与表。默认规则是「自己优先、
 * 没有才借」；这里的「组共用」把规则**钉死**：指定某个用途整组都读谁的图。
 * 给组里任意一个编号裁图、挂图，整组立刻跟着变。
 */
import { computed, ref, watch } from 'vue'

import { groupContext, setGroupShare, clearGroupShare, type GroupContext } from '../../api/catalogGroup'
import { toastError, toastOk } from '../../ui/feedback'

const props = defineProps<{ modelValue: boolean; code: string }>()
const emit = defineEmits<{
  (e: 'update:modelValue', value: boolean): void
  (e: 'changed'): void
}>()

const visible = computed({
  get: () => props.modelValue,
  set: (value: boolean) => emit('update:modelValue', value)
})

/** 可共用的用途：三个图片槽位 + 表。 */
const PURPOSES = ['标准件', '技术条件', '规格', '表'] as const

const context = ref<GroupContext | null>(null)
const busy = ref(false)

async function reload() {
  if (!props.code) return
  try {
    context.value = await groupContext(props.code)
  } catch (err) {
    toastError(err, '读取分组信息失败')
  }
}

async function apply(purpose: string, source: string | null) {
  if (!source) {
    try {
      busy.value = true
      await clearGroupShare(props.code, purpose)
      await reload()
      emit('changed')
      toastOk(`已取消「${purpose}」的组共用`)
    } catch (err) {
      toastError(err, '取消组共用失败')
    } finally {
      busy.value = false
    }
    return
  }
  try {
    busy.value = true
    await setGroupShare(source, purpose)
    await reload()
    emit('changed')
    toastOk(`组内「${purpose}」统一用 ${source} 的`)
  } catch (err) {
    toastError(err, '设置组共用失败')
  } finally {
    busy.value = false
  }
}

watch(
  () => [props.modelValue, props.code],
  () => {
    if (props.modelValue) void reload()
  }
)
</script>

<template>
  <el-dialog v-model="visible" title="组共用" width="560px" align-center append-to-body>
    <template v-if="context">
      <div class="head">
        <el-tag size="small" effect="plain">分组 {{ context.group }}</el-tag>
        <el-tag v-if="context.manual" size="small" type="warning" effect="plain">手动并组</el-tag>
        <span class="hint">{{ context.members.length }} 个编号共用一套图与表</span>
      </div>
      <div class="members mono">{{ context.members.join('  ') }}</div>

      <el-table :data="PURPOSES.map((purpose) => ({ purpose }))" size="small" class="table">
        <el-table-column label="用途" width="120">
          <template #default="{ row }">{{ row.purpose }}</template>
        </el-table-column>
        <el-table-column label="整组统一用谁的">
          <template #default="{ row }">
            <el-select
              :model-value="context.shares[row.purpose] ?? ''"
              size="small"
              clearable
              placeholder="按默认规则（自己优先，没有才借）"
              :disabled="busy"
              @update:model-value="apply(row.purpose, $event ? String($event) : null)"
            >
              <el-option
                v-for="member in context.members"
                :key="member"
                :label="member"
                :value="member"
              />
            </el-select>
          </template>
        </el-table-column>
      </el-table>
    </template>
    <el-skeleton v-else :rows="3" animated />

    <template #footer>
      <span class="hint">指定之后，给组里任意一个编号挂图 / 裁图，整组立刻跟着变</span>
      <el-button @click="visible = false">关闭</el-button>
    </template>
  </el-dialog>
</template>

<style scoped>
.head {
  display: flex;
  align-items: center;
  gap: 8px;
  margin-bottom: 6px;
}

.members {
  font-size: var(--font-size-sm);
  color: var(--muted);
  word-break: break-all;
  margin-bottom: 8px;
  line-height: 1.6;
}

.table {
  width: 100%;
}
</style>
