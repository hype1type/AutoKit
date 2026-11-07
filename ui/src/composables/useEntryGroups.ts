/**
 * 条目的侧栏分组（建组 / 改名 / 删组 / 拖条目归类）。
 *
 * 从 `PageView.vue` 里提出来的一块，因为那会儿它已经 1900 行了。
 * 这一块的边界很干净：只认「条目数组」和「页名」，其余全是自己的状态。
 *
 * 存哪儿：`ui_extra.json` 的 `entryGroups:<页名>` =
 * `{ groups: string[], assign: { entryId: 组名 } }`。
 * core 的 `Entry` 没有组字段，塞进条目会在保存时被丢掉，所以单独存。
 */
import { computed, ref } from 'vue'

import type { Entry } from '../api/pages'
import { uiExtraGet, uiExtraSet } from '../api/uiExtra'
import { useAppStore } from '../stores/app'
import { confirmAction, promptText, toastError } from '../ui/feedback'

/** 存进 `ui_extra.json` 的形状。 */
interface SavedGroups {
  groups?: string[]
  assign?: Record<string, string>
}

export function useEntryGroups(pageName: () => string, entries: () => Entry[]) {
  const app = useAppStore()

  /** 组的顺序（侧栏按这个顺序排）。 */
  const entryGroups = ref<string[]>([])
  /** 条目 → 组名；没有条目就没这个键（= 未分组）。 */
  const entryAssign = ref<Record<string, string>>({})
  /** 哪个组收起来了。只影响这一眼，不落盘。 */
  const collapsedGroups = ref<Record<string, boolean>>({})

  const groupsKey = computed(() => `entryGroups:${pageName()}`)

  /** 按组切好的条目（'' 表示未分组，永远排最后）。 */
  const groupedEntries = computed(() => {
    const buckets = new Map<string, Entry[]>()
    for (const group of entryGroups.value) buckets.set(group, [])
    for (const entry of entries()) {
      const group = entryAssign.value[entry.id] ?? ''
      if (!buckets.has(group)) buckets.set(group, [])
      buckets.get(group)?.push(entry)
    }
    const out: { name: string; entries: Entry[] }[] = []
    for (const name of entryGroups.value) out.push({ name, entries: buckets.get(name) ?? [] })
    out.push({ name: '', entries: buckets.get('') ?? [] })
    return out
  })

  async function loadGroups() {
    try {
      const saved = await uiExtraGet<SavedGroups>(groupsKey.value)
      entryGroups.value = saved?.groups ?? []
      entryAssign.value = saved?.assign ?? {}
    } catch {
      entryGroups.value = []
      entryAssign.value = {}
    }
  }

  async function saveGroups() {
    try {
      await uiExtraSet(groupsKey.value, {
        groups: entryGroups.value,
        assign: entryAssign.value
      })
    } catch (err) {
      toastError(err, '保存分组失败')
    }
  }

  /** 新建组。 */
  async function addGroup() {
    const name = await promptText('新组名（例如：第一批）')
    const trimmed = (name ?? '').trim()
    if (!trimmed) return
    if (entryGroups.value.includes(trimmed)) {
      app.setStatus('已经有同名组了', 'error')
      return
    }
    entryGroups.value = [...entryGroups.value, trimmed]
    await saveGroups()
  }

  /** 组改名 / 删组。 */
  async function renameGroup(name: string) {
    const next = await promptText('组名', name)
    const trimmed = (next ?? '').trim()
    if (!trimmed || trimmed === name) return
    entryGroups.value = entryGroups.value.map((item) => (item === name ? trimmed : item))
    const assign = { ...entryAssign.value }
    for (const [id, group] of Object.entries(assign)) if (group === name) assign[id] = trimmed
    entryAssign.value = assign
    await saveGroups()
  }

  async function removeGroup(name: string) {
    const ok = await confirmAction(`删掉组「${name}」？组里的条目会回到未分组。`, {
      title: '删除组',
      confirmText: '删除'
    })
    if (!ok) return
    entryGroups.value = entryGroups.value.filter((item) => item !== name)
    const assign = { ...entryAssign.value }
    for (const [id, group] of Object.entries(assign)) if (group === name) delete assign[id]
    entryAssign.value = assign
    await saveGroups()
  }

  /** 正在拖的条目（拖拽过组的都是它）。 */
  const draggingEntry = ref('')

  /**
   * 拖到某个组（空串 = 未分组）就归进去。
   *
   * **注意：拖拽这条路目前是断的**。侧栏条目上写的是 `draggable="false"`（为了让位给
   * 自定义的指针拖拽排序），浏览器的 `drop` 事件根本不会触发，所以 `draggingEntry`
   * 永远是空的，这里会直接 return。现在能用的入口是右键菜单的「加入分组」
   * （`assignGroup` → `assignEntry`）。
   *
   * 要修的话得先想清楚两套拖拽怎么共存（HTML5 drag 会吃掉 pointer 事件），
   * 不是把这个函数接上就完事。
   */
  async function dropIntoGroup(name: string) {
    const id = draggingEntry.value
    draggingEntry.value = ''
    if (!id) return
    await assignEntry(id, name)
  }

  /** 把某一条归到某个组（空串 = 移出分组）。拖动和右键菜单都走它。 */
  async function assignEntry(entryId: string, name: string) {
    const assign = { ...entryAssign.value }
    if (name) assign[entryId] = name
    else delete assign[entryId]
    entryAssign.value = assign
    await saveGroups()
  }

  return {
    entryGroups,
    entryAssign,
    collapsedGroups,
    groupedEntries,
    addGroup,
    renameGroup,
    removeGroup,
    draggingEntry,
    dropIntoGroup,
    assignEntry,
    loadGroups
  }
}
