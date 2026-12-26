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
import { computed, onBeforeUnmount, ref, watch } from 'vue'
import { Delete, Refresh } from '@element-plus/icons-vue'

import { checkVerify } from '../../api/checks'
import { errorText } from '../../api/ipc'
import { kbRead } from '../../api/kb'
import { partInfos, type PartAssist } from '../../api/parts'
import KbMatchSelect from './KbMatchSelect.vue'
import KbParamTable from './KbParamTable.vue'
import KbProductButton from './KbProductButton.vue'
import { toastError, toastOk } from '../../ui/feedback'
import {
  modelOfLine,
  orderParams,
  partsMissingInStandard,
  readTimeNote,
  type KbPart,
  type KbValue
} from '../../ui/kb'

const props = withDefaults(defineProps<{
  modelValue: unknown
  /** 只读（查看视图）：不给「读取」按钮，勾选框也不能点 */
  readonly?: boolean
  /**
   * 同一条目里「标准件」块的值（`型号` 或 `型号<Tab>名称`），用来做交叉校验。
   *
   * 不传就不校验：这两块本来就是两套数据，只在同一页都有的时候才有「对不上」这回事。
   */
  standardParts?: string[]
  /** Android 没有独立窗口：false 时隐藏零件行上的「产品」大图按钮。 */
  allowProductWindow?: boolean
}>(), { allowProductWindow: true })

const emit = defineEmits<{
  'update:modelValue': [value: unknown]
}>()

const busy = ref(false)
/** 有没有校核列（有校核文件、或者至少跑过一次）：决定要不要画「范围 / 是否符合」两列。 */
const checkColumns = computed(() =>
  parts.value.some((part) => Boolean(savedCheck.value[part.文件名]?.说明))
)

/** 上一次校核的结论（从块值里读，持久化）。 */
const savedCheck = computed(() => data.value.校核 ?? {})
/** 正在算哪些零件（避免重复算）。 */
const checking = ref<Record<string, boolean>>({})
/** 校核失败的原因（文件名 → 一句话）。以前这里静默，界面看起来像「全部合格」。 */
const checkError = ref<Record<string, string>>({})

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

// ---- 目录信息：标准件名称 + 与「标准件」块对账 ----

/** 型号 → 目录里的那一条（名称 / 品种 / 标准）。读不到就是没有。 */
const infos = ref<Record<string, PartAssist>>({})

/** 名称行：目录里的产品名（目录里没这个编号就空着，不瞎猜）。 */
function nameOf(part: KbPart): string {
  return infos.value[codeOf(part)]?.name ?? ''
}

/** 型号 → 品种代号（`Q32005` → `Q320`）；查不到就退回原串。 */
function varietyOf(model: string): string {
  return infos.value[model]?.code || model
}

/** 标准件块里的型号（`型号<Tab>名称` 只取型号那一段）。 */
const standardModels = computed(() =>
  (props.standardParts ?? []).map(modelOfLine).filter((model) => model !== '')
)

/**
 * 读目录信息：知识工程里的零件 + 标准件块里的型号，一次问完。
 *
 * 失败不弹窗：目录读不到时名称行空着、交叉校验不做，参数照样能看能校核 ——
 * 这些是「锦上添花」的信息，不该挡住主流程。
 */
async function loadInfos() {
  const models = [...new Set([...parts.value.map(codeOf), ...standardModels.value])]
    .map((model) => model.trim())
    .filter((model) => model !== '')
  if (models.length === 0) {
    infos.value = {}
    return
  }
  try {
    const list = await partInfos(models)
    const next: Record<string, PartAssist> = {}
    models.forEach((model, index) => {
      const info = list[index]
      if (info) next[model] = info
    })
    infos.value = next
  } catch {
    infos.value = {}
  }
}

watch(
  () => [...parts.value.map(codeOf), ...standardModels.value].join('|'),
  () => void loadInfos(),
  { immediate: true }
)

/**
 * 和「标准件」块对不上的零件编号（**比品种，不比完整编号**）。
 *
 * 两块是同一件东西的两份录入，对不上就是有人只改了一边 —— 这种错人对不出来，
 * 机器一眼就能挑出来。判定规则在 `ui/kb.ts`（`partsMissingInStandard`）。
 */
const unmatched = computed(() =>
  partsMissingInStandard(
    parts.value.map(codeOf).filter((code) => code !== ''),
    standardModels.value,
    varietyOf
  )
)

// ---- 读取时间：块里存的是快照，得让人知道多旧 ----

const now = ref(new Date())
const clock = window.setInterval(() => {
  now.value = new Date()
}, 60_000)
onBeforeUnmount(() => window.clearInterval(clock))
const readNote = computed(() => readTimeNote(data.value.读取时间, now.value))

/**
 * 参数排成竖行：`零件编号` → **校核表的列顺序** → 其余。
 *
 * 后端给的是字典序（`BTreeMap`），中文参数名排出来是乱的；校对时按图纸的列序看
 * 才顺着眼走。规则本身在 `ui/kb.ts`（`orderParams`），那里有单测。
 */
function paramRows(part: KbPart): [string, string][] {
  const values = new Map(
    Object.entries(part.参数 ?? {}).map(([key, value]) => [key, String(value ?? '')])
  )
  const ordered = orderParams([...values.keys()], savedCheck.value[part.文件名]?.参数)
  return ordered.map((name) => [name, values.get(name) ?? ''])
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
    if (checkError.value[part.文件名]) {
      const next = { ...checkError.value }
      delete next[part.文件名]
      checkError.value = next
    }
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
  } catch (err) {
    // 以前这里是静默的：界面上「一个红叉都没有」，看着像全部合格 ——
    // 实际可能是校核文件坏了 / 后端报错。现在说清楚，参数照常显示。
    checkError.value = { ...checkError.value, [part.文件名]: errorText(err) }
    toastError(err, '校核失败')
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
      <!-- 数据是快照：不写「什么时候读的」，隔天还在对也不知道对的是旧数据 -->
      <span
        v-if="readNote.text"
        class="hint read-time"
        :class="{ stale: readNote.stale }"
        :title="readNote.stale ? '这份参数是超过一天前读的，CATIA 里可能已经改过了' : ''"
      >
        {{ readNote.text }}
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

    <!-- 两块数据是同一件东西的两份录入：对不上就是有人只改了一边 -->
    <div v-if="unmatched.length > 0" class="mismatch" :title="`标准件块里没有：${unmatched.join('、')}`">
      与「标准件」块对不上：{{ unmatched.join('、') }}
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
              title="校对完就勾上（查看态也能勾，勾完记得保存）"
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
            <KbProductButton :code="codeOf(part)" :allow-window="allowProductWindow !== false" />
          </div>
          <!-- 目录里的标准件名称：块头的一行小字（文件名的注解），比塞进表格里当一行更像回事 -->
          <span v-if="nameOf(part)" class="part-name" :title="nameOf(part)">{{ nameOf(part) }}</span>
          <span v-if="savedCheck[part.文件名]?.说明" class="check-line hint">
            {{ savedCheck[part.文件名]?.说明 }}
          </span>
          <!-- 校核没跑成时说清楚：不然「一个红叉都没有」会被当成全部合格 -->
          <span v-if="checkError[part.文件名]" class="check-line error-line" :title="checkError[part.文件名]">
            校核未完成：{{ checkError[part.文件名] }}
          </span>
          <!-- 找不到规格行时，这里指定「用哪个参数去对」；按编号记住，换零件不用再点 -->
          <KbMatchSelect
            v-if="!readonly && paramNames(part).length > 0"
            :code="codeOf(part)"
            :params="part.参数 ?? {}"
            @changed="() => runCheck(part)"
          />
        </header>
        <KbParamTable
          :rows="paramRows(part)"
          :check="savedCheck[part.文件名]"
          :columns="checkColumns"
          :multi="parts.length > 1"
        />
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
  border-radius: var(--radius-control);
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
  font-size: var(--font-size-2xs);
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  min-width: 0;
}

/* 校核没跑成：红字，别和「符合」混在一起 */
.error-line {
  color: var(--color-danger);
}

/* 读取时间：一份参数是快照，超过一天标黄提醒 */
.read-time {
  flex: none;
  font-size: var(--font-size-2xs);
  white-space: nowrap;
}

.read-time.stale {
  color: var(--color-warning);
}

/* 与「标准件」块对不上：整条提示，跨所有零件 */
.mismatch {
  font-size: var(--font-size-xs);
  color: var(--color-warning);
  border-left: 2px solid var(--color-warning);
  padding-left: 6px;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  min-width: 0;
}

.part-head :deep(.el-checkbox) {
  height: 18px;
  margin-right: 0;
}

.part-head :deep(.el-checkbox__label) {
  font-size: var(--font-size-xs);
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
  font-size: var(--font-size-md);
  font-weight: var(--font-weight-semibold);
  color: var(--text);
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  min-width: 0;
}

/* 标准件名称：文件名下面一行小字，颜色压淡（是注解，不是主角）；超长末尾省略，悬停看全称。
   放在表头外面而不是表格第一行 —— 表格里那一行会把「参数 / 数值」表头和数据隔开，很突兀。
   `--muted` 而不是 `--hint-text`：浅色主题下后者太淡，产品名是要读的。 */
.part-head .part-name {
  font-size: var(--font-size-sm);
  color: var(--muted);
  /* 单个零件时整块宽度是 fit-content：不限宽的话长名字会把块撑到 520px，表只有 200px */
  max-width: 320px;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  min-width: 0;
  margin-top: 1px;
}

</style>
