/**
 * 「当前用哪一册接插件代号表」—— 全库一份，设置页与接插件属性弹窗共用。
 *
 * 和 `useHarnessCodes` 同一套约定：模块级缓存、只加载一次、失败不抛
 * （读不到就退回空列表，手输编号仍能保存），设置页改完必须 `reload`。
 *
 * 并发约定（三套代号册 composable 相同）：
 * 1. 所有加载 / 切换都排进同一条串行队列，后发起的操作一定最后落地；
 * 2. `load` 带请求序号，排队前就已作废的旧请求即使晚回来也会被丢弃 ——
 *    否则「刚点设为当前，启动时那次慢加载回来把旧册写回去」，界面就一直是老数据；
 * 3. `switchTo` 写后端与重读放在同一项队列任务里，不会被中途插进来的 reload 读到旧当前册。
 */
import { computed, ref, type Ref } from 'vue'

import * as api from '../api/connectorCode'
import type {
  ConnectorCodeBook,
  ConnectorCodeBookSummary,
  ConnectorCodeEntry
} from '../api/connectorCode'
import { sortedEntries } from '../ui/connectorCode'

const summaries = ref<ConnectorCodeBookSummary[]>([])
const currentId = ref('')
const currentBook = ref<ConnectorCodeBook | null>(null) as Ref<ConnectorCodeBook | null>
const error = ref('')
const loading = ref(false)

let pending: Promise<void> | null = null
let loaded = false
let seq = 0
let queue: Promise<unknown> = Promise.resolve()

const entries = computed<ConnectorCodeEntry[]>(() => sortedEntries(currentBook.value))

/** 同一时刻只跑一件事：读盘、切换当前册按调用顺序逐个落地。 */
function enqueue<T>(task: () => Promise<T>): Promise<T> {
  const run = queue.then(task, task)
  queue = run.catch(() => undefined)
  return run
}

async function load(): Promise<void> {
  const ticket = ++seq
  loading.value = true
  try {
    const [list, id] = await Promise.all([api.books(), api.currentBook()])
    const book = id ? await api.book(id) : null
    if (ticket !== seq) return
    summaries.value = list
    currentId.value = id
    currentBook.value = book
    error.value = ''
    loaded = true
  } catch (err) {
    if (ticket === seq) error.value = String(err)
  } finally {
    if (ticket === seq) loading.value = false
  }
}

/** 把一次 load 记成当前待完成的那次（供 ensure 复用）。 */
function trackLoad(): Promise<void> {
  const p = load()
  const settled = p.finally(() => {
    if (pending === settled) pending = null
  })
  pending = settled
  return settled
}

export function ensureConnectorCodes(): Promise<void> {
  if (loaded) return Promise.resolve()
  if (pending) return pending
  return enqueue(trackLoad)
}

export function reloadConnectorCodes(): Promise<void> {
  loaded = false
  return enqueue(trackLoad)
}

export async function switchConnectorCodeBook(id: string): Promise<void> {
  await enqueue(async () => {
    const next = await api.setCurrentBook(id)
    currentId.value = next
    loaded = false
    await trackLoad()
  })
}

export function useConnectorCodes() {
  void ensureConnectorCodes()
  return {
    summaries,
    currentId,
    currentBook,
    entries,
    error,
    loading,
    reload: reloadConnectorCodes,
    switchTo: switchConnectorCodeBook
  }
}