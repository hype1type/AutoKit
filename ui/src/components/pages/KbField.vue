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
import { computed, ref } from 'vue'
import { Refresh } from '@element-plus/icons-vue'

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
    <!-- 空的时候才需要一句说明；有数据就不要占地方了 -->
    <div v-if="parts.length === 0" class="head">
      <span class="hint">还没有参数：点右边「读取」从 CATIA 当前打开的零件里读</span>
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
    <div v-else class="head">
      <span class="fill" />
      <el-button
        v-if="!readonly"
        size="small"
        text
        :icon="Refresh"
        :loading="busy"
        title="重读 CATIA 里当前打开的所有 CATPart"
        @click="readNow"
      >
        重读
      </el-button>
    </div>

    <!-- 每个零件：加粗文件名 + 参数横向铺开（不折叠、不显示路径/个数） -->
    <section v-for="part in parts" :key="part.文件名" class="part">
      <div class="part-head mono">{{ part.文件名 }}</div>
      <div class="rows">
        <div v-for="[name, value] in paramRows(part)" :key="name" class="cell">
          <span class="key">{{ name }}</span>
          <span class="val mono" :title="value">{{ value === '' ? '—' : value }}</span>
        </div>
      </div>
    </section>
  </div>
</template>

<style scoped>
.kb {
  display: flex;
  flex-direction: column;
  gap: 6px;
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
  gap: 4px;
  min-width: 0;
}

/* 加粗文件名 —— 一个零件就一行，别的都不要 */
.part-head {
  font-size: 13px;
  font-weight: 600;
  color: var(--text);
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

/* 参数横向铺开：一格里「名字 + 值」，格子多就自动换行，省纵向空间 */
.rows {
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(132px, 1fr));
  gap: 2px 14px;
}

.cell {
  display: flex;
  align-items: baseline;
  gap: 6px;
  min-width: 0;
}

.cell .key {
  flex: none;
  font-size: 11px;
  color: var(--hint-text);
  max-width: 6.5em;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.cell .val {
  font-size: 12px;
  color: var(--text);
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  min-width: 0;
}
</style>
