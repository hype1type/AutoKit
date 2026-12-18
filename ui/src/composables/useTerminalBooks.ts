/**
 * 「当前用哪一册端子代号表」—— 全库一份，谁要用谁来取。
 *
 * 为什么是模块级缓存而不是 store：它只有一个读者群（孔位表那次归一 + 查询页 +
 * 设置页），而 store 里那些是「界面状态」（要落 `ui.json`）。这一册的选择在后端
 * `config/terminal.json` 里，前端这份只是**进程内的一份镜像**，刷新一次就够，
 * 不该混进 store 的持久化逻辑。
 *
 * 三条约定：
 *
 * 1. **只加载一次**（`pending` 复用进行中的那一次）：孔位表每个接插件都会挂一次
 *    `PinTable`，每挂一次读一次盘，切接插件就卡一下。
 * 2. **失败不抛**：读不到代号表时退回内置 DIN（`rules` 给 `BUILTIN_RULES`），
 *    界面照常能用 —— 一本表读不出来不该让整张孔位表打不开。错误留在 `error` 里给
 *    设置页显示。
 * 3. **改了要 `reload`**：设置页存盘 / 切换当前册之后必须调它，否则孔位表还在用
 *    旧的那份（这是唯一会让「改了没反应」的地方）。
 */
import { computed, ref } from 'vue'

import * as api from '../api/terminal'
import type { TerminalBook, TerminalBookSummary } from '../api/terminal'
import { BUILTIN_RULES, type SignalRule } from '../ui/signalRules'
import { rulesOf } from '../ui/terminalBook'

const summaries = ref<TerminalBookSummary[]>([])
const currentId = ref('')
const currentBook = ref<TerminalBook | null>(null)
const error = ref('')
const loading = ref(false)

let pending: Promise<void> | null = null
let loaded = false

/** 当前那册的规则表（前面是这册的条目，后面接内置 DIN 兜底）。 */
const rules = computed<SignalRule[]>(() => rulesOf(currentBook.value))

async function load(): Promise<void> {
  loading.value = true
  try {
    const [list, id] = await Promise.all([api.books(), api.currentBook()])
    summaries.value = list
    currentId.value = id
    // 当前册可能刚好被删掉（`currentBook` 后端会退回第一册），以返回的 id 为准
    currentBook.value = id ? await api.book(id) : null
    error.value = ''
    loaded = true
  } catch (err) {
    error.value = String(err)
  } finally {
    loading.value = false
  }
}

/** 第一次用到时加载；已经加载过就直接返回。进行中的那一次会被复用。 */
export function ensureTerminalBooks(): Promise<void> {
  if (loaded) return Promise.resolve()
  if (pending) return pending
  pending = load().finally(() => {
    pending = null
  })
  return pending
}

/** 强制作废重读（存盘、切册、导入、删除之后调）。 */
export function reloadTerminalBooks(): Promise<void> {
  loaded = false
  pending = null
  return ensureTerminalBooks()
}

/** 切换当前册：写后端 → 重读（别只改本地 ref，否则下次启动又回去了）。 */
export async function switchTerminalBook(id: string): Promise<void> {
  currentId.value = await api.setCurrentBook(id)
  await reloadTerminalBooks()
}

export function useTerminalBooks() {
  void ensureTerminalBooks()
  return {
    summaries,
    currentId,
    currentBook,
    rules,
    error,
    loading,
    reload: reloadTerminalBooks,
    switchTo: switchTerminalBook
  }
}

/** 孔位表那只读规则（不关心列表的调用方用这个）。 */
export function useTerminalRules() {
  void ensureTerminalBooks()
  return { rules, currentId, currentBook, error, reload: reloadTerminalBooks }
}

/** 不在组件里（比如纯函数调用点）拿当前规则：加载过才有值，没加载过给内置。 */
export function currentRules(): SignalRule[] {
  return rules.value.length ? rules.value : BUILTIN_RULES
}