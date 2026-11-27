<!--
  「BOM 清单」块：读 CATIA 当前激活产品的件，按零件号合并数量。

  口径（和用户确认过）：
  * 两种读法：**含子零件**（默认，钻到最底层零件，子件数量按实例数累计）/
    只看顶层（子装配算一行）；
  * 按零件号合并、数量相加，**不记录路径**（出处不进表，也不存进值）；
  * 四列：序号 / 零件号 / 名称 / 数量；实例名挂在数量的悬停上；
  * 装配行在名称后标「装配」，合计零件数时不算它 —— 它的零件已经单独数过。

  名称 = **CATIA 树里的名字**（实例名去掉末尾 `.N`，`支架.1` → `支架`）；
  能**解析成某一类标准件**的行换成标准件库里的名称，右边再多一个「产品」按钮（看那一类的图）。

  零件号由后端按「`Product.PartNumber` → 引用件编号 → 引用件名」读，
  都读不到时后端会报一条警告（否则界面上分不清「编号本来叫这个」和「没读到」）。

  值是快照：头部写清读取时间，超过一天标黄 —— 判的是「现在装的还是不是这些件」。
  块宽按内容自适应（不撑满整行），另有一个「已校对」勾选框（跟着数据存）。
-->
<script setup lang="ts">
import { computed, onBeforeUnmount, ref, watch } from 'vue'
import { Refresh } from '@element-plus/icons-vue'

import { bomRead } from '../../api/bom'
import { partInfos, type PartAssist } from '../../api/parts'
import KbProductButton from './KbProductButton.vue'
import {
  bomAssemblyPieces,
  bomParts,
  bomTotals,
  bomValueFrom,
  bomValueOf,
  displayName,
  instanceTitle,
  resolvedCode,
  type BomPart
} from '../../ui/bom'
import { toastError, toastOk } from '../../ui/feedback'
import { readTimeNote } from '../../ui/readTime'

const props = defineProps<{
  modelValue: unknown
  /** 只读（查看视图）：不给「读取」按钮，表照样能看 */
  readonly?: boolean
}>()

const emit = defineEmits<{
  'update:modelValue': [value: unknown]
}>()

const value = computed(() => bomValueOf(props.modelValue))
const parts = computed(() => bomParts(value.value))
const totals = computed(() => bomTotals(parts.value))
/** 装配的件数：展开子件时「共 N 件」要把它扣掉，否则同一批零件数了两遍。 */
const assemblyPieces = computed(() => bomAssemblyPieces(parts.value))

/**
 * 「N 个零件」这个数字：展开时扣掉装配（装配下面还有零件，已经单独数过）；
 * 只看顶层时不扣 —— 那时子装配本身就是「顶层装的件」之一。
 */
const partPieces = computed(() =>
  value.value.含子零件 === false ? totals.value.pieces : totals.value.pieces - assemblyPieces.value
)
const extraAssemblies = computed(() =>
  value.value.含子零件 === false ? 0 : assemblyPieces.value
)
const busy = ref(false)

/**
 * 读不读子零件。默认读 —— 用户要的就是「这个总成里到底有哪些零件」；
 * 老数据没有 `含子零件` 字段，按「只看顶层」算，免得一份旧清单的合计口径被改掉。
 */
const expand = ref(value.value.含子零件 !== false)
watch(
  () => value.value.含子零件,
  (next) => {
    if (next !== undefined) expand.value = next
  },
  { immediate: true }
)

// ---- 读取时间：快照有多旧，得让人一眼看见 ----

const now = ref(new Date())
const clock = window.setInterval(() => {
  now.value = new Date()
}, 60_000)
onBeforeUnmount(() => window.clearInterval(clock))
const readNote = computed(() => readTimeNote(value.value.读取时间, now.value))

// ---- 名称：标准件行换成库名，其余用 CATIA 实例名 ----

/** 零件号 → 目录信息（名称 / 品种 / 标准）。 */
const infos = ref<Record<string, PartAssist>>({})

/**
 * 查目录 —— **每一行都查**。
 *
 * 两件事都要它：① 能不能解析成标准件（决定挂不挂「产品」按钮）；② 标准件行
 * 的名称要换成库里对应条目的名字（实例名的 `Q32005` 不能当名称显示）。
 *
 * 失败不弹窗：名称退回 CATIA 实例名、按钮不挂，表照样能看能导出。
 */
async function loadInfos() {
  const codes = [...new Set(parts.value.map((part) => part.零件号))].filter((code) => code !== '')
  if (codes.length === 0) {
    infos.value = {}
    return
  }
  try {
    const list = await partInfos(codes)
    const next: Record<string, PartAssist> = {}
    codes.forEach((code, index) => {
      if (list[index]) next[code] = list[index]
    })
    infos.value = next
  } catch {
    infos.value = {}
  }
}

watch(
  () => parts.value.map((part) => `${part.零件号}:${part.名称}`).join('|'),
  () => void loadInfos(),
  { immediate: true }
)

/** 名称列：标准件用库里的名字，其余用 CATIA 实例名（去 `.N`）。 */
function nameOf(part: BomPart): string {
  return displayName(part, infos.value[part.零件号])
}

/**
 * 行上「产品」按钮要看的**品种编号**（空 = 不挂）。
 *
 * 判据是标准件解析：这个零件号能不能落到目录里的某一类（`Q32005` → `Q320`）。
 * 能——点开就是这一类标准件挂的图；不能——自研件，目录里没有，挂上也只会弹空。
 */
function productCode(part: BomPart): string {
  return resolvedCode(infos.value[part.零件号])
}

/** 已校对（跟着块值存；查看态也能勾，勾完记得保存）。 */
const checked = computed(() => value.value.已校对 === true)

function toggleChecked(next: boolean) {
  if (next === checked.value) return
  emit('update:modelValue', { ...value.value, 已校对: next })
}

/** 读一次：写回**当前条目**的这个块（不新建条目）。 */
async function readNow() {
  if (props.readonly || busy.value) return
  busy.value = true
  try {
    const result = await bomRead(expand.value)
    if (result.rows.length === 0) {
      toastError(new Error(expand.value ? '这个产品下面没有件' : '这个产品的顶层没有件'), '读取 BOM 失败')
      return
    }
    emit('update:modelValue', bomValueFrom(result, expand.value))
    toastOk(`已读入 ${result.rows.length} 个品种 · ${result.rows.reduce((sum, row) => sum + row.quantity, 0)} 件 —— 记得保存`)
  } catch (err) {
    toastError(err, '读取 BOM 失败')
  } finally {
    busy.value = false
  }
}
</script>

<template>
  <div class="bom">
    <div class="head">
      <span v-if="parts.length === 0" class="hint">
        还没有清单：在 CATIA 里打开装配，点「读取 BOM」读顶层件
      </span>
      <template v-else>
        <span class="hint count-text">
          共 {{ totals.kinds }} 个品种 · {{ partPieces }} 个零件<template v-if="extraAssemblies > 0">（另有 {{ extraAssemblies }} 个子装配）</template>
        </span>
        <span class="product mono" :title="value.产品">{{ value.产品 }}</span>
      </template>
      <span
        v-if="readNote.text"
        class="hint read-time"
        :class="{ stale: readNote.stale }"
        :title="readNote.stale ? '这份清单是超过一天前读的，CATIA 里的装配可能已经改过了' : ''"
      >
        {{ readNote.text }}
      </span>
      <span class="fill" />
      <!-- 校对标记跟着数据存：和知识工程块同一套做法，查看态也能勾 -->
      <el-checkbox
        v-if="parts.length > 0"
        class="done"
        size="small"
        :model-value="checked"
        title="校对完就勾上（查看态也能勾，勾完记得保存）"
        @update:model-value="toggleChecked(Boolean($event))"
      >
        已校对
      </el-checkbox>
      <el-button
        v-if="!readonly"
        size="small"
        :icon="Refresh"
        :loading="busy"
        :text="parts.length > 0"
        title="读 CATIA 里当前激活产品的件（先激活装配）"
        @click="readNow"
      >
        {{ parts.length === 0 ? '读取 BOM' : '重读' }}
      </el-button>
      <!-- 读法开关：默认钻到子装配里；只看顶层时子装配算一行 -->
      <el-tooltip
        v-if="!readonly"
        content="钻到子装配里面，把它的零件也列出来（大装配会慢一些）"
        placement="top"
      >
        <el-checkbox v-model="expand" size="small" class="expand" :disabled="busy">
          含子零件
        </el-checkbox>
      </el-tooltip>
    </div>

    <!-- 读取 / 合并时发现的问题（同名不同件、读不出的实例）：一条一行，别咽掉 -->
    <div v-for="note in value.警告 ?? []" :key="note" class="warn" :title="note">{{ note }}</div>

    <div v-if="parts.length > 0" class="rows">
      <div class="row">
        <span class="head-cell no">序号</span>
        <span class="head-cell code">零件号</span>
        <span class="head-cell name">名称</span>
        <span class="head-cell qty">数量</span>
      </div>
      <div v-for="(part, index) in parts" :key="`${part.零件号}-${index}`" class="row">
        <span class="no">{{ index + 1 }}</span>
        <span class="code mono" :title="part.零件号">{{ part.零件号 || '—' }}</span>
        <!-- 名称 + 「产品」按钮同一格：按钮给**能解析成标准件**的行（点开是那一类标准件的图） -->
        <span class="name-cell">
          <span class="name" :title="nameOf(part)">{{ nameOf(part) || '—' }}</span>
          <span v-if="part.装配" class="asm" title="子装配：下面还有零件，合计零件数时不算它">装配</span>
          <KbProductButton v-if="productCode(part)" :code="productCode(part)" />
        </span>
        <!-- 实例名不进列，挂在数量上：追溯单个件时才需要 -->
        <span class="qty mono" :title="instanceTitle(part)">{{ part.数量 }}</span>
      </div>
    </div>
  </div>
</template>

<style scoped>
.bom {
  display: flex;
  flex-direction: column;
  gap: 6px;
  min-width: 0;
  /* 按内容自适应：四列都短的时候不必撑满整行（整栏 = 和窗口一样宽，空得很） */
  width: fit-content;
  max-width: min(100%, 680px);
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

.count-text,
.product {
  flex: none;
}

/* 产品名是这份清单的出处，等宽字；太长就省略，悬停看全名 */
.product {
  font-size: 11px;
  color: var(--muted);
  max-width: 240px;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

/* 读取时间：快照，超过一天标黄提醒 */
.read-time {
  flex: none;
  font-size: 10px;
  white-space: nowrap;
}

.read-time.stale {
  color: #b8860b;
}

/* 警告：整条，左侧一条提示色竖线（和知识工程块的「对不上」同一套视觉） */
.warn {
  font-size: 11px;
  color: #b8860b;
  border-left: 2px solid #b8860b;
  padding-left: 6px;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  min-width: 0;
}

/* 四列网格：序号窄、名称宽；数量靠右（跟图纸表格的习惯一致） */
.rows {
  display: flex;
  flex-direction: column;
  border: 1px solid var(--line);
  border-radius: 4px;
  overflow: hidden;
  min-width: 0;
}

.row {
  display: grid;
  grid-template-columns: 40px minmax(90px, 1fr) minmax(120px, 1.6fr) 64px;
  align-items: center;
  gap: 6px;
  padding: 0 8px;
  min-height: 24px;
  font-size: 12px;
  border-top: 1px solid var(--line);
}

/* 第一行是表头：不画上边框，用面板色和数据行区分 */
.row:first-child {
  border-top: 0;
  background: var(--panel);
}

/* 隔行浅底：BOM 常有几十行，不隔行很容易串行 */
.row:nth-child(even) {
  background: var(--sheet-bg);
}

.head-cell {
  font-size: 11px;
  color: var(--muted);
}

.no,
.qty {
  text-align: right;
}

.code,
.name {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  min-width: 0;
}

/* 名称格：文字省略 + 右边一张「产品」按钮（只给能解析成标准件的行） */
.name-cell {
  display: flex;
  align-items: center;
  gap: 2px;
  min-width: 0;
}

.name-cell .name {
  flex: 1;
}

.name-cell :deep(.el-button) {
  padding: 0 4px;
  height: 20px;
  font-size: 11px;
}

/* 已校对：勾选框小一号，挤在工具栏里不撑高 */
.head .done {
  flex: none;
}

/* 「含子零件」开关：和「已校对」一样，别把工具栏撑高 */
.head .expand {
  flex: none;
  font-size: 11px;
}

/* 装配标记：小标签，跟在名称后面（不是列，不占宽度） */
.asm {
  flex: none;
  font-size: 9px;
  line-height: 1;
  padding: 2px 4px;
  border-radius: 3px;
  color: var(--muted);
  background: color-mix(in srgb, var(--border) 45%, transparent);
  white-space: nowrap;
}

.head :deep(.el-checkbox) {
  height: 20px;
  margin-right: 0;
}

.head :deep(.el-checkbox__label) {
  font-size: 11px;
  padding-left: 4px;
}

.qty {
  font-weight: 600;
  color: var(--text);
}
</style>
