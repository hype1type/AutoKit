/**
 * 「当前用哪一册线束代号表」—— 全库一份，新建线束下拉与设置页共用。
 *
 * 和 `useTerminalBooks` 同一套约定：模块级缓存、只加载一次、失败不抛
 * （读不到就退回空列表，手输线束号仍能新建线束），设置页改完必须 `reload`。
 * 并发规则见 `useConnectorCodes` 顶部注释（串行队列 + 请求序号）。
 */
import { computed, ref, type Ref } from 'vue'

import * as api from '../api/harnessCode'
import type { HarnessCodeBook, HarnessCodeBookSummary, HarnessCodeEntry } from '../api/harnessCode'
import { sortedEntries } from '../ui/harnessCode'

const summaries = ref<HarnessCodeBookSummary[]>([])
const currentId = ref('')
const currentBook = ref<HarnessCodeBook | null>(null) as Ref<HarnessCodeBook | null>
const error = ref('')
const loading = ref(false)

let pending: Promise<void> | null = null
let loaded = false
let seq = 0
let queue: Promise<unknown> = Promise.resolve()

const entries = computed<HarnessCodeEntry[]>(() => sortedEntries(currentBook.value))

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

function trackLoad(): Promise<void> {
  const p = load()
  const settled = p.finally(() => {
    if (pending === settled) pending = null
  })
  pending = settled
  return settled
}

export function ensureHarnessCodes(): Promise<void> {
  if (loaded) return Promise.resolve()
  if (pending) return pending
  return enqueue(trackLoad)
}

export function reloadHarnessCodes(): Promise<void> {
  loaded = false
  return enqueue(trackLoad)
}

export async function switchHarnessCodeBook(id: string): Promise<void> {
  await enqueue(async () => {
    const next = await api.setCurrentBook(id)
    currentId.value = next
    loaded = false
    await trackLoad()
  })
}

export function useHarnessCodes() {
  void ensureHarnessCodes()
  return {
    summaries,
    currentId,
    currentBook,
    entries,
    error,
    loading,
    reload: reloadHarnessCodes,
    switchTo: switchHarnessCodeBook
  }
}