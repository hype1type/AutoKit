<!--
  「CATIA宏」块：模板里配「哪个宏 + 目标值取哪个块 + 状态写回哪个块」。

  和「脚本」块的区别在出口：脚本块跑的是 Python 子进程（stdout 原样拿回来），
  这一块跑的是 **CATIA 进程内的 .catvbs 宏** —— Rust 只发一次 COM 调用，
  搜索和 Center Graph 都在 CATIA 里完成，整车环境下比跨进程的方案快一个量级。

  宏的入口固定是 `CATMain(target)`，结果由宏写进 %TEMP% 的一个小文件，
  后端读完再回给这里（见 crates/carre-tauri/src/catia.rs）。
-->
<script setup lang="ts">
import { computed, onMounted, ref } from 'vue'
import { Aim, Refresh } from '@element-plus/icons-vue'

import { catiaCenter, catiaStatus } from '../../api/catia'
import { errorText } from '../../api/ipc'
import { toastError, toastOk } from '../../ui/feedback'

const props = defineProps<{
  /** 模板里的默认配置：[宏文件名, 目标值来源块键, 状态写回块键] */
  options: string[]
  /** 条目里的覆盖值（`{宏}`）：这一条可以换宏 */
  override?: unknown
  /** 宏目录里的 CATIA 宏（.catvbs / .CATScript，下拉框用） */
  macros?: string[]
  /** 覆盖值变化时回写条目（传 null = 清掉覆盖，回到模板默认） */
  onOverride?: (value: unknown) => void
  /** 正在重新读宏目录 */
  reloading?: boolean
  /** 取某个块当前值 */
  valueOf: (key: string) => string
  readonly?: boolean
}>()

const emit = defineEmits<{
  /** 把状态写回目标块 */
  write: [key: string, text: string]
  /** 重新读一次宏目录（往目录里新拷了 .catvbs 时用） */
  reload: []
}>()

const busy = ref(false)
const result = ref('')
/** 最近一次是否成功（决定状态文字的颜色）。 */
const ok = ref(true)
/** CATIA 在不在：null = 还没探测。只在编辑态探一次，查看态别去碰 COM。 */
const catiaRunning = ref<boolean | null>(null)

onMounted(async () => {
  // 查看态也要探测：那块地方现在也有「定位并居中」按钮，得让人知道 CATIA 开没开。
  // 探测走后台线程（catia_status 是 async），不会再把界面线程的 COM 公寓改掉。
  try {
    catiaRunning.value = (await catiaStatus()).running
  } catch {
    catiaRunning.value = false
  }
})

/** 实际用哪个宏：条目覆盖优先，否则用模板默认。 */
const script = computed(() => {
  const raw = props.override
  if (raw && typeof raw === 'object' && !Array.isArray(raw)) {
    const picked = (raw as Record<string, unknown>).宏
    if (typeof picked === 'string' && picked.trim()) return picked.trim()
  }
  return props.options[0] ?? ''
})

/** 改这一条的宏（不影响别的条目、也不改模板）。 */
function pickMacro(name: string) {
  const text = name.trim()
  // 清空下拉 = 丢掉覆盖，回到模板默认（否则会存一个 {宏: ""} 把模板值挡掉）
  if (!text) {
    props.onOverride?.(null)
    return
  }
  props.onOverride?.({ 宏: text })
}

/** 这一条是否单独换过宏 —— 有覆盖值时给一个「恢复模板」的出口。 */
const overridden = computed(() => {
  const raw = props.override
  if (!raw || typeof raw !== 'object' || Array.isArray(raw)) return false
  const picked = (raw as Record<string, unknown>).宏
  return typeof picked === 'string' && picked.trim() !== ''
})

/** 丢掉这一条的宏覆盖，回到模板里的配置。 */
function resetToTemplate() {
  props.onOverride?.(null)
}

const targetKey = computed(() => props.options[1] ?? '')
const writeKey = computed(() => props.options[2] ?? '')

/** 将要拿去查的值 —— 空的时候按钮该禁用，省得白跑一次 COM。 */
const targetValue = computed(() => (targetKey.value ? props.valueOf(targetKey.value).trim() : ''))

async function run() {
  if (busy.value) return
  if (!script.value) {
    toastError(new Error('模板里还没选宏'), '执行失败')
    return
  }
  // 目标为空也允许执行：自己写的宏可能不需要参数（`Sub CATMain()`），
  // 这时后端会传一个空数组。所以这里不再硬拦。
  busy.value = true
  try {
    const info = await catiaCenter(script.value, targetValue.value)
    ok.value = true
    result.value = info.message
    // 查看态只做「定位」，不往回写状态块（那是编辑态的事）
    if (writeKey.value && !props.readonly) {
      emit('write', writeKey.value, info.message)
    }
    toastOk(info.message)
  } catch (err) {
    ok.value = false
    result.value = errorText(err)
    toastError(err, '定位失败')
  } finally {
    busy.value = false
  }
}
</script>

<template>
  <div class="catia">
    <div class="head">
      <!-- 编辑态：这一条可以单独换宏（只影响本条，不动模板） -->
      <template v-if="!readonly">
        <el-select
          :model-value="script"
          size="small"
          filterable
          clearable
          allow-create
          placeholder="选宏（.catvbs / .CATScript）"
          class="macro-pick"
          @update:model-value="pickMacro(String($event ?? ''))"
        >
          <el-option v-for="name in macros ?? []" :key="name" :label="name" :value="name" />
        </el-select>
        <el-button
          size="small"
          text
          :icon="Refresh"
          :loading="reloading"
          title="重新读取宏目录（新拷进去的宏会出现在下拉里）"
          @click="emit('reload')"
        />
        <el-button
          v-if="overridden"
          size="small"
          text
          title="丢掉这一条的单独设置，回到模板里的宏"
          @click="resetToTemplate"
        >
          恢复模板
        </el-button>
      </template>
      <!-- 查看态：直接显示用哪个宏，别给一个点不动的灰下拉 -->
      <span v-else class="hint mono">宏：{{ script || '（模板里没选）' }}</span>
      <span v-if="targetKey" class="hint">
        目标 ← {{ targetKey }}<template v-if="targetValue">（{{ targetValue }}）</template>
        <template v-else>（空，不传参）</template>
      </span>
      <span v-if="writeKey" class="hint">状态 → {{ writeKey }}</span>
      <span v-if="catiaRunning === false" class="hint warn">CATIA 未运行</span>
      <span class="fill" />
      <el-button
        size="small"
        :icon="Aim"
        :loading="busy"
        :disabled="!script"
        @click="run"
      >
        定位并居中
      </el-button>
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
  width: 190px;
}

.fill {
  flex: 1;
}

.warn {
  color: var(--danger, #c0392b);
}

.out {
  margin: 0;
  padding: 8px 10px;
  border: 1px solid var(--line);
  border-radius: 6px;
  background: var(--panel);
  font-size: 12px;
  max-height: 160px;
  overflow: auto;
  white-space: pre-wrap;
  word-break: break-all;
  user-select: text;
}

/* 失败时整段标红：宏的错误信息常常很长，靠 toast 会漏看 */
.out.bad {
  color: var(--danger, #c0392b);
  border-color: currentColor;
}
</style>
