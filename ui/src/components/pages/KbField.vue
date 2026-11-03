<!--
  「知识工程」块：读 CATIA 参数，**就地**显示在当前条目里。

  排版约定（用户实测定下来的）：
  * 单个零件：一块竖着排，参数一行一个「名字 + 值」（校对时逐行对最省劲）；
  * 多个零件：每块竖排不变，块与块**横着排**，外层加横向滚动条；
  * 每块右上角一个「已校对」勾选框，状态跟着数据存（换机器 / 重开也在）；
  * 文件名加粗一行搞定，路径 / 参数个数不显示（占地方）。

  读取按钮在块里（不是「更多」菜单），读到的参数写回**当前条目**，不新建条目。
-->
<script setup lang="ts">
import { computed, ref } from 'vue'
import { Refresh } from '@element-plus/icons-vue'

import { kbRead } from '../../api/kb'
import { toastError, toastOk } from '../../ui/feedback'

/** 一个 CATPart 的参数（脚本原样返回的 + 我们的「已校对」标记）。 */
interface KbPart {
  文件名: string
  路径?: string
  参数: Record<string, string>
  已校对?: boolean
}

/** 块的值：读取时间 + 零件数组。 */
interface KbValue {
  读取时间?: string
  零件?: KbPart[]
  /** 第一版的老数据（一条条目一个零件）在这里兼容。 */
  文件名?: string
  路径?: string
  参数?: Record<string, string>
}

const props = defineProps<{
  modelValue: unknown
  /** 只读（查看视图）：不给「读取」按钮，勾选框也不能点 */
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

/** 参数排成竖行；`零件编号` 提到最前（它是身份）。 */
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

/** 勾「已校对」：只改这一块，整份值回写（触发条目的「未保存」提示）。 */
function toggleChecked(part: KbPart, checked: boolean) {
  const next: KbValue = {
    读取时间: data.value.读取时间,
    零件: parts.value.map((item) =>
      item.文件名 === part.文件名 ? { ...item, 已校对: checked } : { ...item }
    )
  }
  emit('update:modelValue', next)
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
        参数: part.parameters,
        // 重新读就是新数据了：校对标记清掉，免得张冠李戴
        已校对: false
      }))
    }
    emit('update:modelValue', next)
    const count = next.零件?.length ?? 0
    const skipped = snapshot.skipped.length
    toastOk(
      `已读入 ${count} 个 CATPart${skipped ? `（跳过 ${skipped} 个非 CATPart）` : ''} —— 记得保存`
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
      <span v-if="parts.length === 0" class="hint">
        还没有参数：点右边「读取」从 CATIA 当前打开的零件里读
      </span>
      <span class="fill" />
      <el-button
        v-if="!readonly"
        size="small"
        :icon="Refresh"
        :loading="busy"
        :text="parts.length > 0"
        title="读取 CATIA 里当前打开的所有 CATPart（先打开零件）"
        @click="readNow"
      >
        {{ parts.length === 0 ? '读取知识工程' : '重读' }}
      </el-button>
    </div>

    <!-- 单块：竖着排；多块：每块竖排、整排横向滚动 -->
    <div class="parts" :class="{ multi: parts.length > 1 }">
      <section v-for="part in parts" :key="part.文件名" class="part">
        <header class="part-head">
          <el-checkbox
            :model-value="part.已校对 === true"
            size="small"
            class="done"
            title="校对完就勾上（状态直接存进条目，查看态也能勾）"
            @update:model-value="toggleChecked(part, Boolean($event))"
          >
            已校对
          </el-checkbox>
          <span class="name mono" :class="{ done: part.已校对 === true }">{{ part.文件名 }}</span>
        </header>
        <div class="rows">
          <div v-for="[name, value] in paramRows(part)" :key="name" class="row">
            <span class="key">{{ name }}</span>
            <span class="val mono" :title="value">{{ value === '' ? '—' : value }}</span>
          </div>
        </div>
      </section>
    </div>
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

.parts {
  display: flex;
  gap: 10px;
  min-width: 0;
  align-items: flex-start;
}

/* 多个零件：一块块横着排，排不下就横向滚动（不折行，保持「一块一列」） */
.parts.multi {
  overflow-x: auto;
  padding-bottom: 6px;
}

.part {
  display: flex;
  flex-direction: column;
  gap: 6px;
  min-width: 0;
}

.parts.multi .part {
  flex: 0 0 230px;
  border: 1px solid var(--line);
  border-radius: 8px;
  padding: 8px 10px;
  background: var(--panel);
}

.parts:not(.multi) .part {
  flex: 1;
}

/* 勾选框在文件名**上面**一行：不跟文件名抢横向空间，块可以更窄 */
.part-head {
  display: flex;
  flex-direction: column;
  align-items: flex-start;
  gap: 0;
  min-width: 0;
}

.part-head :deep(.el-checkbox) {
  height: 18px;
  margin-right: 0;
}

.part-head :deep(.el-checkbox__label) {
  font-size: 11px;
  padding-left: 4px;
}

/* 已校对之后文件名变淡：一眼能看出哪块还没对 */
.part-head .name.done {
  color: var(--hint-text);
}

/* 加粗文件名；超长省略 */
.part-head .name {
  font-size: 13px;
  font-weight: 600;
  color: var(--text);
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  min-width: 0;
}

/* 参数竖排：名字一列、值一列，逐行对下来最省劲 */
.rows {
  display: grid;
  grid-template-columns: max-content 1fr;
  gap: 1px 12px;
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
  min-width: 0;
}
</style>
