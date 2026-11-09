/**
 * 条目草稿的「唯一一套」保存语义。
 *
 * 全应用只有三条保存路径，这里把它们收在一处，视图里不再自己判断：
 *
 * 1. **Ctrl + S / 点「保存」** —— 显式保存，用户说了算；
 * 2. **离开时问一句** —— 切条目、切页、切工具页、关窗口，统一弹「保存 / 不保存 / 别走」；
 * 3. **标脏** —— 改动只把 `dirty` 置上，界面显示「未保存」，其余什么都不做。
 *
 * 以前还有第四条：**查看态的改动静默写盘**（知识工程块的「已校对」那类快速标记）。
 * 它让「查看 = 只读」这条最基本的预期失效了，也让用户分不清哪些改动已经落盘、
 * 哪些还在草稿里，所以彻底去掉 —— 查看态改动同样只标脏，保存与否由用户决定。
 */
import { ref, type Ref } from 'vue'

import { saveEntry, type Entry, type PagePayload } from '../api/pages'
import { askSaveChanges, toastError, toastOk } from '../ui/feedback'

export type PageMode = 'view' | 'edit'

interface Options {
  /** 当前页名。切页那一刻它已经是新页，所以落盘时用 `payload` 里的页名。 */
  pageName: () => string
  payload: Ref<PagePayload | null>
  /** 这一页的条目（来自 `payload`，用来取「盘上那一份」和判断条目还在不在）。 */
  entries: () => Entry[]
  /** 条目标题从哪个块取（整页统一）。 */
  titleFrom: (entry: Entry) => string
  /** 状态栏一句话。 */
  status: (text: string, kind?: 'info' | 'ok' | 'error') => void
}

export function usePageDraft(options: Options) {
  const draft = ref<Entry | null>(null)
  const dirty = ref(false)
  const mode = ref<PageMode>('view')
  /** 保存请求正在飞：防连点「保存」把同一条写两遍。 */
  const saving = ref(false)

  function markDirty(): void {
    if (dirty.value) return
    dirty.value = true
    // 只在「刚变脏」那一下提示一次：每次按键都刷状态栏比不提示还吵
    options.status('有未保存的改动 · Ctrl+S 保存', 'info')
  }

  /**
   * 内容变了。**不区分模式，也不落盘** —— 只标脏。
   *
   * 唯一需要处理的是「查看态下的改动」：那种控件（比如知识工程块的「已校对」）
   * 在查看态也能点，改完同样要由用户按保存，否则又回到静默写盘。
   */
  function onEntryChange(): void {
    if (!draft.value) return
    markDirty()
  }

  /** 盘上那一份（用来「放弃改动」和判断条目是否还在）。 */
  function storedEntry(id: string | undefined): Entry | null {
    if (!id) return null
    const found = options.entries().find((item) => item.id === id)
    return found ? (JSON.parse(JSON.stringify(found)) as Entry) : null
  }

  /**
   * 把草稿写回磁盘。
   *
   * - `pageName` 默认当前页；切页时必须显式传旧页名 —— 那一刻 `props.pageName`
   *   已经是新页了，拿它去存会把旧页的草稿写进新页。
   * - `replacePayload = false` 时只落盘、不动 `payload`（切页时它马上要被覆盖）。
   *
   * 返回是否成功：失败时调用方**必须停止后续动作**（比如别切条目），否则草稿就丢了。
   */
  async function persistDraft(pageName = options.pageName(), replacePayload = true): Promise<boolean> {
    if (!draft.value) return true
    if (saving.value) return false
    saving.value = true
    try {
      const derived = options.titleFrom(draft.value)
      if (derived) draft.value.标题 = derived
      else if (!draft.value.标题.trim()) {
        options.status('标题来源块还没有内容，这条暂时叫「未命名」', 'error')
        draft.value.标题 = '未命名'
      }
      const next = await saveEntry(pageName, draft.value)
      if (replacePayload) {
        options.payload.value = next
        const fresh = next.page.条目.find((entry) => entry.id === draft.value?.id)
        if (fresh) draft.value = JSON.parse(JSON.stringify(fresh)) as Entry
      }
      dirty.value = false
      return true
    } catch (err) {
      toastError(err, '保存失败')
      return false
    } finally {
      saving.value = false
    }
  }

  /** Ctrl+S / 点「保存」：落盘并说一声（`silent` 给离开流程用，免得弹两遍）。 */
  async function commit(silent = false): Promise<void> {
    if (!(await persistDraft())) return
    if (!silent && draft.value) toastOk(`已保存：${draft.value.标题}`)
  }

  /**
   * 离开草稿：有改动就问「保存 / 不保存 / 别走」。
   *
   * 返回 `false` 表示**别走**（用户选了取消，或保存失败）——调用方必须停下。
   * `what` 要能读进句子里：`切换条目` / `关闭窗口` / `刷新`。
   */
  async function leaveDraft(what: string): Promise<boolean> {
    if (!dirty.value || !draft.value) return true
    const page = options.payload.value?.page
    // 条目已经被删掉了（删除流程会先把 dirty 清掉，这里是兜底）：没什么可存的
    if (page && !page.条目.some((entry) => entry.id === draft.value?.id)) {
      dirty.value = false
      return true
    }
    const choice = await askSaveChanges(what)
    if (choice === 'cancel') return false
    if (choice === 'discard') {
      dirty.value = false
      return true
    }
    return persistDraft(page?.名称 ?? options.pageName(), true)
  }

  /** 打开某一条。切之前先过 `leaveDraft`：草稿一换，没保存的改动就没了。
   *  返回 `false` 表示被「别走」拦下了。 */
  async function selectEntry(id: string): Promise<boolean> {
    if (id !== draft.value?.id && !(await leaveDraft('切换条目'))) return false
    mode.value = 'view'
    dirty.value = false
    draft.value = storedEntry(id)
    return true
  }

  function startEdit(): void {
    if (!draft.value) return
    mode.value = 'edit'
  }

  /** 放弃这一轮的改动（回到盘上那一份）。 */
  function cancelEdit(): void {
    if (!draft.value) return
    draft.value = storedEntry(draft.value.id)
    dirty.value = false
    mode.value = 'view'
  }

  /** 保存并回到查看态；保存失败就留在编辑态，别让用户以为存上了。 */
  async function saveAndView(): Promise<void> {
    await commit()
    if (!dirty.value) mode.value = 'view'
  }

  /** 历史还原 / 外部重读之后：草稿由调用方重新赋值，脏标记清掉。 */
  function reset(next: Entry | null): void {
    draft.value = next
    dirty.value = false
    mode.value = 'view'
  }

  return {
    draft,
    dirty,
    mode,
    saving,
    markDirty,
    onEntryChange,
    persistDraft,
    commit,
    leaveDraft,
    selectEntry,
    startEdit,
    cancelEdit,
    saveAndView,
    reset
  }
}
