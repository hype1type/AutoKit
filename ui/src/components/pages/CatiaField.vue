<!--
  「CATIA宏」块：模板里配「哪个宏 + 目标值取哪个块 + 状态写回哪个块」。

  和「脚本」块的区别在出口：脚本块跑的是 Python 子进程（stdout 原样拿回来），
  这一块跑的是 **CATIA 进程内的 .catvbs 宏** —— Rust 只发一次 COM 调用，
  搜索和 Center Graph 都在 CATIA 里完成，整车环境下比跨进程的方案快一个量级。

  宏的接口由宏自己声明（写在宏头的注释里，不用改程序）：
  ```
  ' @param target 目标零件号
  ' @param length 长度(mm)
  ' @out 重量 单件重量
  ```
  有 `@param` 就按声明顺序生成参数行（值可以是 `@块键`，也可以直接输入字面量）；
  没有就按老规矩只传一个 target。宏写回结果文件里的 `键=值`，除协议字段外
  都会按「同名块」写回条目（见 crates/carre-tauri/src/catia.rs）。
-->
<script setup lang="ts">
import { computed, onMounted, ref, watch } from 'vue'
import { Aim, Refresh } from '@element-plus/icons-vue'

import { catiaCenter, catiaMacroSchema, catiaStatus, type MacroSchema } from '../../api/catia'
import { errorText } from '../../api/ipc'
import { toastError, toastOk } from '../../ui/feedback'

const props = defineProps<{
  /** 模板里的默认配置：[宏文件名, 目标值来源块键, 状态写回块键] */
  options: string[]
  /** 条目里的覆盖值（`{宏, 参数, 回写}`）：这一条可以换宏、改参数 */
  override?: unknown
  /** 宏目录里的 CATIA 宏（.catvbs / .CATScript，下拉框用） */
  macros?: string[]
  /** 覆盖值变化时回写条目（传 null = 清掉覆盖，回到模板默认） */
  onOverride?: (value: unknown) => void
  /** 正在重新读宏目录 */
  reloading?: boolean
  /** 取某个块当前值 */
  valueOf: (key: string) => string
  /** 条目里可以承接宏输出的块键（同名块自动写回；也是参数下拉的候选） */
  blockKeys?: string[]
  readonly?: boolean
}>()

const emit = defineEmits<{
  /** 把状态写回目标块 */
  write: [key: string, text: string]
  /** 宏回写的多个键值（块键 → 值），一次写回多个块 */
  outputs: [map: Record<string, string>]
  /** 重新读一次宏目录（往目录里新拷了 .catvbs 时用） */
  reload: []
}>()

const busy = ref(false)
const result = ref('')
/** 最近一次是否成功（决定状态文字的颜色）。 */
const ok = ref(true)
/** 查看态临时选的宏：只影响这一眼的执行，不写回条目（查看态不落盘）。 */
const localPick = ref('')
/** 查看态临时填的参数值（同上，不落盘）。 */
const localArgs = ref<Record<string, string>>({})
/** CATIA 在不在：null = 还没探测。 */
const catiaRunning = ref<boolean | null>(null)
/** 宏声明的接口（`@param` / `@out`）；null = 还没读到 / 没有宏。 */
const schema = ref<MacroSchema | null>(null)

onMounted(async () => {
  // 查看态也要探测：那块地方现在也有「定位并居中」按钮，得让人知道 CATIA 开没开。
  // 探测走后台线程（catia_status 是 async），不会再把界面线程的 COM 公寓改掉。
  try {
    catiaRunning.value = (await catiaStatus()).running
  } catch {
    catiaRunning.value = false
  }
})

/** 实际用哪个宏：查看态临时选择 > 条目覆盖 > 模板默认。 */
const script = computed(() => {
  if (props.readonly && localPick.value) return localPick.value
  const picked = overrideObject()['宏']
  if (typeof picked === 'string' && picked.trim()) return picked.trim()
  return props.options[0] ?? ''
})

/** 覆盖值当普通对象看（条目里的值是可序列化的 JS 对象）。 */
function overrideObject(): Record<string, unknown> {
  const raw = props.override
  if (raw && typeof raw === 'object' && !Array.isArray(raw)) {
    return { ...(raw as Record<string, unknown>) }
  }
  return {}
}

// 换宏（或切条目）时重新读一次宏头：参数表单跟着宏走
watch(
  script,
  async (name) => {
    schema.value = null
    if (!name) return
    try {
      schema.value = await catiaMacroSchema(name)
    } catch {
      // 宏文件被删 / 改名：按「没声明」处理，至少还能按老方式跑
      schema.value = null
    }
  },
  { immediate: true }
)

/** 换宏：编辑态写回条目，查看态只在本地切（能换着跑，但不改数据）。 */
function pickMacro(name: string) {
  const text = name.trim()
  if (props.readonly) {
    localPick.value = text
    return
  }
  // 换宏要保留这一条已填的参数，不能整份盖掉
  const next = overrideObject()
  if (text) next.宏 = text
  else delete next.宏
  props.onOverride?.(Object.keys(next).length ? next : null)
}

/** 这一条是否单独配过（换过宏或改过参数）—— 有就显示「恢复模板」。 */
const overridden = computed(() => {
  const current = overrideObject()
  const picked = current.宏
  const args = current.参数
  return (
    (typeof picked === 'string' && picked.trim() !== '') ||
    (!!args && typeof args === 'object' && Object.keys(args as object).length > 0)
  )
})

/** 丢掉这一条的单独配置，回到模板里的设置。 */
function resetToTemplate() {
  props.onOverride?.(null)
}

// 换条目（模板配置或覆盖值变了）时把查看态的临时值清掉，别带到下一条身上
watch(
  () => [props.options[0], props.override],
  () => {
    localPick.value = ''
    localArgs.value = {}
  }
)

const targetKey = computed(() => props.options[1] ?? '')
const writeKey = computed(() => props.options[2] ?? '')

/** 将要拿去查的值 —— 空的时候按钮该禁用，省得白跑一次 COM。 */
const targetValue = computed(() => (targetKey.value ? props.valueOf(targetKey.value).trim() : ''))

/** 宏声明的参数 / 输出（没声明就是空数组 = 老宏）。 */
const declaredParams = computed(() => schema.value?.params ?? [])
const declaredOutputs = computed(() => schema.value?.outputs ?? [])

/**
 * 某个参数的「来源」：`@块键` 表示取那个块的值，其它文本就是字面量。
 *
 * 第一个参数没单独填时，默认接模板里的「目标值取哪个块」——
 * 这样一个定位宏不用在条目里再配一遍。
 */
function sourceOf(name: string, index: number): string {
  const fromLocal = localArgs.value[name]
  if (props.readonly && fromLocal !== undefined) return fromLocal
  const fromOverride = overrideObject().参数
  if (fromOverride && typeof fromOverride === 'object') {
    const picked = (fromOverride as Record<string, unknown>)[name]
    if (typeof picked === 'string') return picked
  }
  return index === 0 && targetKey.value ? `@${targetKey.value}` : ''
}

/** 改某个参数：编辑态写回条目，查看态只临时生效。 */
function setArg(name: string, value: string) {
  const text = value.trim()
  if (props.readonly) {
    localArgs.value = { ...localArgs.value, [name]: text }
    return
  }
  const next = overrideObject()
  const args: Record<string, string> = { ...((next.参数 as Record<string, string>) ?? {}) }
  // 空串也要存下来：它表示「这个参数就是要空着」，
  // 直接删键会让第一个参数又回落到默认的 @目标块，清不干净。
  args[name] = text
  next.参数 = args
  props.onOverride?.(next)
}

/** `@块键` → 那个块的实际值；其它原样传。 */
function resolveSource(source: string): string {
  const text = source.trim()
  if (text.startsWith('@')) return props.valueOf(text.slice(1)).trim()
  return text
}

/** 按宏声明的顺序攒实参；没声明接口的老宏最多一个 target。 */
function buildArgs(): string[] {
  // 声明过接口就完全按声明走 —— 包括「声明了但一个参数都没有」的零参宏。
  // 这类宏绝不能收到多余实参：VBScript 参数个数严格，多给一个 CATIA 会弹模态框。
  if (schema.value?.declared) {
    return declaredParams.value.map((field, index) => resolveSource(sourceOf(field.name, index)))
  }
  return targetValue.value ? [targetValue.value] : []
}

/** 宏回写的键值 → 要写回的块（显式映射优先，其次同名块）。 */
function outputMapping(outputs: Record<string, string>): Record<string, string> {
  const explicit = overrideObject().回写
  const mapping: Record<string, string> = {}
  for (const [key, value] of Object.entries(outputs)) {
    const picked =
      explicit && typeof explicit === 'object'
        ? (explicit as Record<string, unknown>)[key]
        : undefined
    const target = typeof picked === 'string' && picked.trim() ? picked.trim() : key
    // 只写「条目里真的有这个块」的键，别凭空造块出来
    if (props.blockKeys?.includes(target)) mapping[target] = value
  }
  return mapping
}

async function run() {
  if (busy.value) return
  if (!script.value) {
    toastError(new Error('模板里还没选宏'), '执行失败')
    return
  }
  // 参数为空也允许执行：宏可能自己从选择集取对象，不需要入参。
  busy.value = true
  try {
    const info = await catiaCenter(script.value, buildArgs())
    ok.value = true
    result.value = info.message
    // 查看态只做执行，不往回写块（那是编辑态的事）
    if (!props.readonly) {
      if (writeKey.value) emit('write', writeKey.value, info.message)
      const mapping = outputMapping(info.outputs ?? {})
      if (Object.keys(mapping).length > 0) emit('outputs', mapping)
    }
    toastOk(info.message)
  } catch (err) {
    ok.value = false
    result.value = errorText(err)
    toastError(err, '执行宏失败')
  } finally {
    busy.value = false
  }
}
</script>

<template>
  <div class="catia">
    <div class="head">
      <!-- 两种状态都能换宏：编辑态写回条目，查看态只在本次执行里临时生效 -->
      <el-select
        :model-value="script"
        size="small"
        filterable
        allow-create
        placeholder="宏"
        class="macro-pick"
        @update:model-value="pickMacro(String($event ?? ''))"
      >
        <el-option v-for="name in macros ?? []" :key="name" :label="name" :value="name" />
      </el-select>
      <!-- 纸面隐藏下拉框后，宏名仍是内容：只在打印 / PDF 预览里显示 -->
      <span class="print-name mono">{{ script || '（未选宏）' }}</span>
      <!-- 老宏（没声明参数）只认一个 target，照旧显示它从哪个块取 -->
      <span v-if="!declaredParams.length && targetKey" class="hint">
        目标 ← {{ targetKey }}<template v-if="targetValue">（{{ targetValue }}）</template>
        <template v-else>（空，不传参）</template>
      </span>
      <span v-if="writeKey" class="hint">状态 → {{ writeKey }}</span>
      <el-button
        size="small"
        text
        :icon="Refresh"
        :loading="reloading"
        title="重新读取宏目录（新拷进去的宏会出现在下拉里）"
        @click="emit('reload')"
      />
      <el-button
        v-if="!readonly && overridden"
        size="small"
        text
        title="丢掉这一条的单独设置，回到模板里的宏"
        @click="resetToTemplate"
      >
        恢复模板
      </el-button>
      <span v-if="catiaRunning === false" class="hint warn">CATIA 未运行</span>
      <span class="fill" />
      <el-button
        size="small"
        :icon="Aim"
        :loading="busy"
        :disabled="!script"
        @click="run"
      >
        执行宏
      </el-button>
    </div>

    <!-- 宏自己声明了参数：每个参数一行，值可以是 @块键 也可以直接输入 -->
    <div v-if="declaredParams.length" class="params">
      <div v-for="(field, index) in declaredParams" :key="field.name" class="param">
        <span class="param-name" :title="`${field.label}（宏里的形参名：${field.name}）`">
          {{ field.label }}
        </span>
        <el-select
          :model-value="sourceOf(field.name, index)"
          size="small"
          filterable
          allow-create
          clearable
          placeholder="选块（@键）或直接输入值"
          class="param-input"
          @update:model-value="setArg(field.name, String($event ?? ''))"
        >
          <el-option
            v-for="key in blockKeys ?? []"
            :key="key"
            :label="`@${key}`"
            :value="`@${key}`"
          />
        </el-select>
        <span class="print-param mono">{{ sourceOf(field.name, index) || '—' }}</span>
      </div>
      <span v-if="declaredOutputs.length" class="hint">
        输出 → {{ declaredOutputs.map((item) => item.label).join('、') }}（同名块自动写回）
      </span>
    </div>

    <pre v-if="result" class="out mono selectable" :class="{ bad: !ok }">{{ result }}</pre>
  </div>
</template>

<style scoped>
.catia {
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
  flex-wrap: wrap;
}

.macro-pick {
  width: 170px;
}

.print-name,
.print-param {
  display: none;
}

/* 参数区：宏声明几个就几行，多了就滚动，别把条目顶下去 */
.params {
  display: flex;
  flex-direction: column;
  gap: 4px;
  max-height: 148px;
  overflow: auto;
}

.param {
  display: flex;
  align-items: center;
  gap: 8px;
  min-width: 0;
}

.param-name {
  flex: 0 0 auto;
  min-width: 76px;
  max-width: 148px;
  font-size: var(--font-size-sm);
  color: var(--color-text-muted);
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.param-input {
  flex: 1;
  min-width: 120px;
}

.fill {
  flex: 1;
}

.warn {
  color: var(--color-danger);
}

.out {
  margin: 0;
  padding: 8px 10px;
  border: 1px solid var(--line);
  border-radius: var(--radius-control);
  background: var(--panel);
  font-size: var(--font-size-sm);
  max-height: 160px;
  overflow: auto;
  white-space: pre-wrap;
  word-break: break-all;
  user-select: text;
}

/* 失败时整段标红：宏的错误信息常常很长，靠 toast 会漏看 */
.out.bad {
  color: var(--color-danger);
  border-color: currentColor;
}
</style>
