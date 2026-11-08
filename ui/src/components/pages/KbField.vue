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
import { Check, CircleClose, Delete, Refresh } from '@element-plus/icons-vue'

import { checkVerify } from '../../api/checks'
import { kbRead } from '../../api/kb'
import KbMatchSelect from './KbMatchSelect.vue'
import KbProductButton from './KbProductButton.vue'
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
  /**
   * 校核结果（**存进条目**，不是只放内存）：文件名 → 上一次校核的结论。
   * 这样重新打开条目还能看到上次的绿勾/红叹号，不用每次重跑。
   */
  校核?: Record<string, KbCheckRecord>
  /** 第一版的老数据（一条条目一个零件）在这里兼容。 */
  文件名?: string
  路径?: string
  参数?: Record<string, string>
}

/** 一个零件上一次的校核结论（持久化在块值里）。 */
interface KbCheckRecord {
  时间?: string
  说明?: string
  /** 参数名 → 结论（status: ok / bad / unknown） */
  参数?: Record<string, { label?: string; status: string; expected: string; actual: string }>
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
/** 有没有校核列（有校核文件、或者至少跑过一次）：决定要不要画「范围 / 是否符合」两列。 */
const checkColumns = computed(() =>
  parts.value.some((part) => Boolean(savedCheck.value[part.文件名]?.说明))
)

/** 某个参数的标准范围（没有校核结论 / 表里没这一项就空串）。 */
function rangeOf(part: KbPart, name: string): string {
  return savedCheck.value[part.文件名]?.参数?.[name]?.expected ?? ''
}

/** 校核文件里这一项叫什么（`label`）：悬停时显示它，方便和 CATIA 参数名对照。 */
function checkLabelOf(part: KbPart, name: string): string {
  return savedCheck.value[part.文件名]?.参数?.[name]?.label ?? ''
}

/** 「范围」那一格的悬停说明：校核表里的参数名 + 标准值（两个都给，方便对照）。 */
function rangeTitle(part: KbPart, name: string): string {
  const expected = rangeOf(part, name)
  if (!expected) return '校核表里没有这一项'
  const label = checkLabelOf(part, name)
  const head = label && label !== name ? `校核表参数：${label}\n（这里叫 ${name}）` : `校核表参数：${label || name}`
  return `${head}`
}

/** 上一次校核的结论（从块值里读，持久化）。 */
const savedCheck = computed(() => data.value.校核 ?? {})
/** 正在算哪些零件（避免重复算）。 */
const checking = ref<Record<string, boolean>>({})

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

/**
 * 这个零件属于哪个编号（校核文件、匹配参数都按它对）。
 *
 * 从**文件名**来：`Q32005.CATPart` → `Q32005`；文件名不像编号时才退回 `零件编号` 参数。
 */
function codeOf(part: KbPart): string {
  const fromFile = part.文件名.replace(/\.[^.]+$/, '').trim()
  return fromFile || (part.参数?.['零件编号'] ?? '').trim()
}

/** 这个零件能拿来当匹配参数的参数名（空 = 没有参数，不画「匹配」下拉）。 */
function paramNames(part: KbPart): string[] {
  return Object.keys(part.参数 ?? {})
}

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

/**
 * 跑校核：拿「零件编号」解析出品种代号，再按品种找校核文件，逐参数给出 ok/bad。
 *
 * 结果是「显示用」的，不写进条目：校核文件改了、CATIA 数据改了，重新进来就应该重算。
 */
async function runCheck(part: KbPart) {
  const code = codeOf(part)
  if (!code || checking.value[part.文件名]) return
  checking.value[part.文件名] = true
  try {
    const result = await checkVerify(code, part.参数 ?? {})
    const params: Record<string, { label: string; status: string; expected: string; actual: string }> = {}
    for (const item of result.verified) {
      params[item.name] = {
        label: item.label ?? item.name,
        status: item.status,
        expected: item.expected,
        actual: item.actual
      }
    }
    const 说明 = result.found
      ? result.row
        ? `校核 ${result.standard || '标准'} · 规格 ${result.row}`
        : result.matchNote || '校核表里找不到这个规格行'
      : '没有这个品种的校核文件'
    // 写回块值 → 条目变脏 → 保存后长期留存
    emit('update:modelValue', {
      ...withParts(parts.value.map((item) => ({ ...item }))),
      校核: {
        ...(data.value.校核 ?? {}),
        [part.文件名]: {
          时间: new Date().toLocaleString('zh-CN', { hour12: false }),
          说明,
          参数: params
        }
      }
    })
  } catch {
    // 校核失败不影响参数显示
  } finally {
    checking.value[part.文件名] = false
  }
}

/**
 * 整份值回写前统一处理一遍。
 *
 * **必须带上 `校核`**：绿勾/红叹号是拿 `校核[文件名].参数[name].status` 画的，
 * 回写时漏掉它，勾一下「已校对」整块结论就被抹掉了（以前的 bug）。
 * 顺带清掉第一版的老字段（`零件[]` 才是唯一来源），免得多份数据打架。
 */
function withParts(list: KbPart[]): KbValue {
  const next: KbValue = {
    ...data.value,
    读取时间: data.value.读取时间,
    零件: list
  }
  delete next.文件名
  delete next.路径
  delete next.参数
  return next
}

/** 勾「已校对」：只改这一块，整份值回写（触发条目的「未保存」提示）。 */
function toggleChecked(part: KbPart, checked: boolean) {
  emit(
    'update:modelValue',
    withParts(
      parts.value.map((item) =>
        item.文件名 === part.文件名 ? { ...item, 已校对: checked } : { ...item }
      )
    )
  )
}

/** 已校对几个（头部统计用）。 */
const doneCount = computed(() => parts.value.filter((part) => part.已校对 === true).length)

/** 删掉一个零件（只删这一块，不动整个条目）。 */
function removePart(part: KbPart) {
  emit(
    'update:modelValue',
    withParts(parts.value.filter((item) => item.文件名 !== part.文件名).map((item) => ({ ...item })))
  )
}



/** 有正在跑的校核（按钮转圈用）。 */
const checkingAny = computed(() => Object.values(checking.value).some(Boolean))

/** 手动校核：把每个零件都跑一遍。 */
async function checkAll() {
  for (const part of parts.value) await runCheck(part)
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
        还没有参数：点「读取」从 CATIA 当前打开的零件里读
      </span>
      <!-- 统计：像标准件块的「已挂 N 个」一样，一眼看出读到几个、校对几个 -->
      <span v-else class="hint count-text">
        共 {{ parts.length }} 个零件 · 已校对 {{ doneCount }} 个
      </span>
      <span class="fill" />
      <el-button
        v-if="parts.length > 0"
        size="small"
        :loading="checkingAny"
        title="拿参数和这个品种的校核文件比对（绿色勾=符合，红色叹号=超差）"
        @click="checkAll"
      >
        校核
      </el-button>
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
          <div class="head-row">
            <el-checkbox
              :model-value="part.已校对 === true"
              size="small"
              class="done"
              title="校对完就勾上（状态直接存进条目，查看态也能勾）"
              @update:model-value="toggleChecked(part, Boolean($event))"
            >
              已校对
            </el-checkbox>
            <span class="fill" />
            <el-button
              v-if="!readonly"
              size="small"
              text
              :icon="Delete"
              title="从这条条目里去掉这个零件（不影响 CATIA 里的文件）"
              @click="removePart(part)"
            />
          </div>
          <div class="name-row">
            <span class="name mono" :class="{ done: part.已校对 === true }">{{ part.文件名 }}</span>
            <!-- 名字旁边看这个编号挂的产品图：同一行的 text 按钮，不额外占高度 -->
            <KbProductButton :code="codeOf(part)" />
          </div>
          <span v-if="savedCheck[part.文件名]?.说明" class="check-line hint">
            {{ savedCheck[part.文件名]?.说明 }}
          </span>
          <!-- 找不到规格行时，这里指定「用哪个参数去对」；按编号记住，换零件不用再点 -->
          <KbMatchSelect
            v-if="!readonly && paramNames(part).length > 0"
            :code="codeOf(part)"
            :params="part.参数 ?? {}"
            @changed="() => runCheck(part)"
          />
        </header>
        <div class="rows" :class="{ 'with-range': checkColumns }">
          <!-- 一行 = 参数 / 数值 / 范围 / 是否符合。范围直接写出来（不是只在悬停里），
               悬停提示照旧，方便一眼对照：da  5mm  5~5.75  ✓ -->
          <div class="row">
            <span class="head-cell key">参数</span>
            <span class="head-cell val">数值</span>
            <span v-if="checkColumns" class="head-cell range">范围</span>
            <span v-if="checkColumns" class="head-cell mark">判定</span>
          </div>
          <div v-for="[name, value] in paramRows(part)" :key="name" class="row">
            <span class="key">{{ name }}</span>
            <span class="val mono" :title="value">{{ value === '' ? '—' : value }}</span>
            <!-- 悬停显示「校核表里的参数名」，方便和 CATIA 参数名对照 -->
            <span v-if="checkColumns" class="range mono" :title="rangeTitle(part, name)">
              {{ rangeOf(part, name) || '—' }}
            </span>
            <!-- 符合标准打绿勾、不符合打红叉，一眼挑出来 -->
            <el-icon
              v-if="checkColumns && savedCheck[part.文件名]?.参数?.[name]?.status === 'ok'"
              class="mark ok"
              :title="`符合：${savedCheck[part.文件名]?.参数?.[name]?.expected ?? ''}`"
            >
              <Check />
            </el-icon>
            <el-icon
              v-else-if="checkColumns && savedCheck[part.文件名]?.参数?.[name]?.status === 'bad'"
              class="mark bad"
              :title="`不符合：标准 ${savedCheck[part.文件名]?.参数?.[name]?.expected ?? ''}，实际 ${value}`"
            >
              <CircleClose />
            </el-icon>
            <span v-else-if="checkColumns" class="mark" />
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

/* 单个零件：宽度按**内容**自适应（横向文本多长就多宽），不撑满整行 ——
   否则绿勾/红叹号会被顶到最右端，跟参数名离得老远。给个上限，太长就省略。 */
.parts:not(.multi) .part {
  flex: 0 1 auto;
  width: fit-content;
  max-width: min(100%, 520px);
}

.parts:not(.multi) .rows {
  /* 值 / 范围列也按内容宽（1fr 会把它撑开，勾叉跑到角落） */
  grid-template-columns: max-content max-content max-content max-content;
}

.parts:not(.multi) .rows:not(.with-range) {
  /* 只有 参数 + 数值 两个格子：列数必须跟着格子数走，否则网格会把下一行排歪 */
  grid-template-columns: max-content max-content;
}

.parts:not(.multi) .row .val {
  max-width: 320px;
}

/* 勾选框在最上面一行（右边还能放删除按钮），文件名单独一行 */
.part-head {
  display: flex;
  flex-direction: column;
  align-items: stretch;
  gap: 0;
  min-width: 0;
}

.head-row {
  display: flex;
  align-items: center;
  gap: 2px;
  min-width: 0;
}

.head-row .fill {
  flex: 1;
}


.head-row :deep(.el-button) {
  padding: 0 2px;
  height: 18px;
}

.check-line {
  font-size: 10px;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  min-width: 0;
}

.mark {
  flex: none;
  width: 12px;
  height: 12px;
  font-size: 12px;
}

.mark.ok {
  color: #2f9e6f;
}

.mark.bad {
  color: var(--danger, #d93b30);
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

/* 文件名 + 「产品」按钮同一行：按钮靠右贴着名字，名字负责省略 */
.name-row {
  display: flex;
  align-items: center;
  gap: 4px;
  min-width: 0;
}

.name-row .name {
  flex: 1;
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

/* 参数竖排：名字 / 值 / 范围 / 勾叉，逐行对下来最省劲 */
.rows {
  display: grid;
  /* 参数 | 数值 | 范围 | 是否符合 */
  grid-template-columns: max-content minmax(0, 1fr) max-content max-content;
  gap: 1px 12px;
  align-items: baseline;
}

/* 没校核过（没有范围 / 判定列）：一行只有 参数 + 数值 两个格子。
   列数必须跟格子数一致 —— 空出来的那一列会把下一行的「参数」顶到第 3 列，
   表现就是「读取后排版乱掉、一行变好几列」。 */
.rows:not(.with-range) {
  grid-template-columns: max-content minmax(0, 1fr);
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

/* 表头一行：参数 / 数值 / 范围（浅色小字，别抢数据） */
.row .head-cell {
  font-size: 10px;
  color: var(--hint-text);
  letter-spacing: 0.04em;
  padding-bottom: 2px;
  border-bottom: 1px solid var(--border);
  white-space: nowrap;
}

/* 范围：直接写出来，不用悬停（悬停提示保留，鼠标停上去还是能看到原文） */
.row .range {
  font-size: 11px;
  color: var(--accent-deep, var(--accent));
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
  max-width: 220px;
}
</style>
