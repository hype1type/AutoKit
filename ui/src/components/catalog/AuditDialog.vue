<script setup lang="ts">
/**
 * 体检面板（旧版 catalog/history/audit.rs）：列出分组共用、缺文件这类问题。
 *
 * 判定全在 core（`audit::audit`）；这里只负责显示与「一键修」的两个动作
 * （取消组共用 / 摘掉指向缺失文件的声明）。
 */
import { computed, ref, watch } from 'vue'
import { Refresh, WarningFilled } from '@element-plus/icons-vue'

import { catalogAudit, type Issue } from '../../api/catalog'
import { clearGroupShare, splitGroup } from '../../api/catalogGroup'
import { detachImage } from '../../api/image'
import { confirmAction, toastError, toastOk } from '../../ui/feedback'

const props = defineProps<{ modelValue: boolean }>()
const emit = defineEmits<{
  (e: 'update:modelValue', value: boolean): void
  (e: 'changed'): void
  (e: 'locate', code: string): void
}>()

const visible = computed({
  get: () => props.modelValue,
  set: (value: boolean) => emit('update:modelValue', value)
})

const issues = ref<Issue[]>([])
const loading = ref(false)

async function reload() {
  loading.value = true
  try {
    issues.value = await catalogAudit()
  } catch (err) {
    toastError(err, '体检失败')
  } finally {
    loading.value = false
  }
}

async function fix(issue: Issue) {
  const ok = await confirmAction(`${issue.title}\n\n${issue.detail}\n\n执行「${issue.fix}」？`, {
    title: '修复',
    confirmText: issue.fix ?? '修复'
  })
  if (!ok) return
  try {
    if (issue.fix?.includes('摘掉')) {
      // 「DetachMissing{code, slot}」：从标题里取槽位（core 的 label 就在标题里）
      const slot = ['标准件', '技术条件', '规格'].find((name) => issue.title.includes(name))
      if (!slot) throw new Error('这条问题里没写是哪个槽位，请手动处理')
      await detachImage(issue.code, slot)
    } else if (issue.fix?.includes('取消')) {
      await clearGroupShare(issue.code)
    } else {
      await splitGroup([issue.code])
    }
    await reload()
    emit('changed')
    toastOk(`已处理：${issue.code}`)
  } catch (err) {
    toastError(err, '修复失败')
  }
}

watch(visible, (open) => {
  if (open) void reload()
})
</script>

<template>
  <el-dialog v-model="visible" title="目录体检" width="720px" align-center append-to-body>
    <div class="bar">
      <span class="hint">共 {{ issues.length }} 条问题</span>
      <span class="fill" />
      <el-button size="small" :icon="Refresh" :loading="loading" @click="reload">重新体检</el-button>
    </div>

    <div class="list scroll">
      <div v-for="issue in issues" :key="`${issue.code}-${issue.title}`" class="issue">
        <el-icon class="icon"><WarningFilled /></el-icon>
        <div class="body">
          <div class="title">
            <b class="mono">{{ issue.code }}</b>
            <span>{{ issue.title }}</span>
          </div>
          <div class="detail hint">{{ issue.detail }}</div>
        </div>
        <div class="ops">
          <el-button size="small" text @click="emit('locate', issue.code)">定位</el-button>
          <el-button v-if="issue.fix" size="small" type="primary" plain @click="fix(issue)">
            {{ issue.fix }}
          </el-button>
        </div>
      </div>
      <el-empty
        v-if="issues.length === 0 && !loading"
        description="没有发现问题：分组共用和图片声明都对得上"
        :image-size="70"
      />
    </div>

    <template #footer>
      <el-button @click="visible = false">关闭</el-button>
    </template>
  </el-dialog>
</template>

<style scoped>
.bar {
  display: flex;
  align-items: center;
  gap: 8px;
  margin-bottom: 8px;
}

.list {
  max-height: 56vh;
  overflow: auto;
  display: flex;
  flex-direction: column;
  gap: 6px;
}

.issue {
  display: flex;
  align-items: flex-start;
  gap: 10px;
  padding: 8px 10px;
  border: 1px solid var(--card-warn);
  border-radius: var(--radius-sm);
  background: var(--card-bg-warn);
}

.icon {
  color: var(--card-warn);
  margin-top: 2px;
}

.body {
  flex: 1;
  min-width: 0;
}

.title {
  display: flex;
  gap: 8px;
  font-size: var(--font-size-md);
  align-items: baseline;
}

.detail {
  margin-top: 2px;
  line-height: 1.6;
}

.ops {
  display: flex;
  gap: 4px;
  flex: none;
}

.fill {
  flex: 1;
}
</style>
