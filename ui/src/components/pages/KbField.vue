<!--
  「知识工程」块：读 CATIA 参数，**就地**显示在当前条目里。

  为什么就地而不是新建条目：这个块是条目的一部分，读回来的是「这一条数据对应的零件
  参数」，新建条目会把校对的对象拆散（用户实测反馈）。

  参数**竖着排**（一行一个「名字 + 值」）：横向卡片看起来省地方，但校对时眼睛要来回
  横跳；竖排像规格表，一行一行对下来最省劲。

  一次可能读到多个 CATPart（CATIA 里同时开了好几个），所以一个块里按零件分段显示，
  `el-collapse` 折叠：一个零件时直接平铺，多个时每个零件一段，默认全展开。
-->
<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import { Document, Refresh } from '@element-plus/icons-vue'

import { kbRead } from '../../api/kb'
import { toastError, toastOk } from '../../ui/feedback'

/** 一个 CATPart 的参数（脚本原样返回的）。 */
interface KbPart {
  文件名: string
  路径?: string
  参数: Record<string, string>
}

/** 块的值：读取时间 + 零件数组。 */
interface KbValue {
  读取时间?: string
  零件?: KbPart[]
  /** 旧数据（第一版是「一条条目一个零件」）在这里兼容一下。 */
  文件名?: string
  路径?: string
  参数?: Record<string, string>
}

const props = defineProps<{
  modelValue: unknown
  /** 只读（查看视图）：不给「读取」按钮 */
  readonly?: boolean
}>()

const emit = defineEmits<{
  'update:modelValue': [value: unknown]
}>()

const busy = ref(false)

const data = computed<KbValue>(() => {
  const raw = props.modelValue
  if (!raw || typeof raw !== 'object' || Array.isArray(raw)) return {}
  return raw as KbValue
})

/** 零件列表（把第一版「单零件」的老数据也认成一条）。 */
const parts = computed<KbPart[]>(() => {
  const list = data.value.零件
  if (Array.isArray(list) && list.length > 0) return list
  if (data.value.文件名 || data.value.参数) {
    return [
      {
        文件名: data.value.文件名 ?? '',
        路径: data.value.路径,
        参数: data.value.参数 ?? {}
      }
    ]
  }
  return []
})

/** 一个零件的参数排成竖行；`零件编号` 提到最前（它是身份）。 */
function paramRows(part: KbPart): [string, string][] {
  const rows = Object.entries(part.参数 ?? {}).map(
    ([key, value]) => [key, String(value ?? '')] as [string, string]
  )
  rows.sort((a, b) => {
    const rank = (name: string) => (name === '零件编号' ? 0 : 1)
    return rank(a[0]) - rank(b[0])
  })
  return rows
}

function codeOf(part: KbPart): string {
  return part.参数?.['零件编号'] ?? part.文件名.replace(/\.catpart$/i, '')
}

/** 折叠面板：只有一个零件时不留折叠壳子，界面干净一点。 */
const opened = ref<string[]>([])

// 数据一到就默认全展开：校对时不该先挨个点「展开」
watch(
  () => parts.value,
  (list) => {
    opened.value = list.map((part) => part.文件名)
  },
  { immediate: true }
)

/** 读一次：写回**当前条目**的这个块。 */
async function readNow() {
  if (props.readonly || busy.value) return
  busy.value = true
  try {
    const snapshot = await kbRead()
    if (snapshot.parts.length === 0) {
      toastError(new Error('CATIA 里没有可读的 CATPart'), '读取知识工程失败')
      return
    }
    const next: KbValue = {
      读取时间: new Date().toLocaleString('zh-CN', { hour12: false }),
      零件: snapshot.parts.map((part) => ({
        文件名: part.fileName,
        路径: part.fullPath ?? '',
        参数: part.parameters
      }))
    }
    opened.value = next.零件?.map((part) => part.文件名) ?? []
    emit('update:modelValue', next)
    const parts = next.零件?.length ?? 0
    const skipped = snapshot.skipped.length
    toastOk(
      `已读入 ${parts} 个 CATPart${skipped ? `（跳过 ${skipped} 个非 CATPart）` : ''} —— 记得保存`
    )
  } catch (err) {
    toastError(err, '读取知识工程失败')
  } finally {
    busy.value = false
  }
}
</script>

<template>
  <div class="kb">
    <div class="head">
      <span class="hint">
        <template v-if="parts.length === 0">
          还没有参数：点右边「读取」从 CATIA 当前打开的零件里读
        </template>
        <template v-else>
          {{ parts.length }} 个零件 · 读取于 {{ data.读取时间 || '—' }}
        </template>
      </span>
      <span class="fill" />
      <el-button
        v-if="!readonly"
        size="small"
        :icon="Refresh"
        :loading="busy"
        title="读取 CATIA 里当前打开的所有 CATPart（先打开零件）"
        @click="readNow"
      >
        读取知识工程
      </el-button>
    </div>

    <div v-if="parts.length === 1" class="part">
      <div class="part-head">
        <el-icon class="icon"><Document /></el-icon>
        <span class="code mono">{{ codeOf(parts[0]) }}</span>
        <span class="file mono hint">{{ parts[0].文件名 }}</span>
        <span class="fill" />
        <span class="hint count">{{ paramRows(parts[0]).length }} 个参数</span>
      </div>
      <div class="rows">
        <div v-for="[name, value] in paramRows(parts[0])" :key="name" class="row">
          <span class="key">{{ name }}</span>
          <span class="val mono" :title="value">{{ value === '' ? '—' : value }}</span>
        </div>
      </div>
      <div v-if="parts[0].路径" class="path hint mono" :title="parts[0].路径">
        {{ parts[0].路径 }}
      </div>
    </div>

    <el-collapse v-else-if="parts.length > 1" v-model="opened" class="collapse">
      <el-collapse-item v-for="part in parts" :key="part.文件名" :name="part.文件名">
        <template #title>
          <span class="code mono">{{ codeOf(part) }}</span>
          <span class="file mono hint">{{ part.文件名 }}</span>
          <span class="hint count">{{ paramRows(part).length }} 个参数</span>
        </template>
        <div class="rows">
          <div v-for="[name, value] in paramRows(part)" :key="name" class="row">
            <span class="key">{{ name }}</span>
            <span class="val mono" :title="value">{{ value === '' ? '—' : value }}</span>
          </div>
        </div>
        <div v-if="part.路径" class="path hint mono" :title="part.路径">{{ part.路径 }}</div>
      </el-collapse-item>
    </el-collapse>
  </div>
</template>

<style scoped>
.kb {
  display: flex;
  flex-direction: column;
  gap: 8px;
  border: 1px solid var(--line);
  border-radius: 8px;
  padding: 8px 12px 10px;
  background: var(--panel);
  min-width: 0;
}

.head {
  display: flex;
  align-items: center;
  gap: 8px;
  min-width: 0;
}

.fill {
  flex: 1;
}

.part {
  display: flex;
  flex-direction: column;
  gap: 6px;
  min-width: 0;
}

.part-head :deep(.el-icon),
.part-head .icon {
  color: var(--accent);
}

.part-head {
  display: flex;
  align-items: center;
  gap: 8px;
  min-width: 0;
}

.code {
  font-size: 13px;
  font-weight: 600;
  flex: none;
}

.file {
  font-size: 11px;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  min-width: 0;
}

.count {
  font-size: 11px;
  flex: none;
}

/* 参数竖排：名字一列、值一列，逐行对下来最省劲（校对用） */
.rows {
  display: grid;
  grid-template-columns: max-content 1fr;
  gap: 2px 14px;
  align-items: baseline;
}

.row {
  display: contents;
}

.row .key {
  font-size: 11px;
  color: var(--hint-text);
  white-space: nowrap;
}

.row .val {
  font-size: 12px;
  color: var(--text);
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  border-bottom: 1px dashed var(--line);
  padding-bottom: 2px;
}

.path {
  font-size: 11px;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  min-width: 0;
}

.collapse :deep(.el-collapse-item__header) {
  gap: 8px;
  height: auto;
  line-height: 1.6;
  padding: 4px 0;
}

.collapse :deep(.el-collapse-item__content) {
  padding-bottom: 6px;
}
</style>
