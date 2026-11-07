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

import { uiExtraGet, uiExtraSet } from '../api/uiExtra'
import { useAppStore } from '../stores/app'
import { confirmAction, promptText, toastError } from '../ui/feedback'

/** 存进 `ui_extra.json` 的形状。 */
interface SavedGroups {
  groups?: string[]
  assign?: Record<string, string>
}

/** 这一套分组功能既给条目用也给模板用，只有存盘键前缀与文案里的名词不同。 */
export interface GroupOptions {
  /** `ui_extra.json` 里的键前缀：条目 `entryGroups`、模板 `templateGroups`。 */
  keyPrefix?: string
  /** 文案里的名词（「条目」/「模板」），出现在提示与确认框里。 */
  noun?: string
}

export function useEntryGroups<T extends { id: string }>(
  pageName: () => string,
  entries: () => T[],
  options: GroupOptions = {}
) {
  const app = useAppStore()
  const keyPrefix = options.keyPrefix ?? 'entryGroups'
  const noun = options.noun ?? '条目'

  /** 组的顺序（侧栏按这个顺序排）。 */
  const entryGroups = ref<string[]>([])
  /** 条目 → 组名；没有条目就没这个键（= 未分组）。 */
  const entryAssign = ref<Record<string, string>>({})
  /** 哪个组收起来了。只影响这一眼，不落盘。 */
  const collapsedGroups = ref<Record<string, boolean>>({})

  const groupsKey = computed(() => `${keyPrefix}:${pageName()}`)

  /** 按组切好的条目（'' 表示未分组，永远排最后）。 */
  const groupedEntries = computed(() => {
    const buckets = new Map<string, T[]>()
    for (const group of entryGroups.value) buckets.set(group, [])
    // 认得的组名。分配表里出现「组已经不存在」的名字时按未分组处理：
    // 否则这条会进一个永远不被渲染的桶，从侧栏里凭空消失（数据还在，只是看不见）。
    const known = new Set(entryGroups.value)
    for (const entry of entries()) {
      const raw = entryAssign.value[entry.id] ?? ''
      const group = raw && known.has(raw) ? raw : ''
      if (!buckets.has(group)) buckets.set(group, [])
      buckets.get(group)?.push(entry)
    }
    const out: { name: string; entries: T[] }[] = []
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

  /**
   * 剔掉已经不存在的条目 / 不存在的组 留下的分组记录。
   *
   * 条目删掉之后 `assign` 里那一项不会自己消失，攒久了 `ui_extra.json` 会越滚越大
   * （而且组计数不会变，只有文件在长）。**只在 `entries` 已经有内容时裁**：
   * 页面还在加载时 `entries()` 是空的，那时候裁等于把整页分组全清掉。
   */
  function pruneAssign(): Record<string, string> {
    const list = entries()
    if (list.length === 0) return entryAssign.value
    const alive = new Set(list.map((entry) => entry.id))
    const groups = new Set(entryGroups.value)
    const out: Record<string, string> = {}
    for (const [id, group] of Object.entries(entryAssign.value)) {
      if (alive.has(id) && groups.has(group)) out[id] = group
    }
    return out
  }

  async function saveGroups() {
    entryAssign.value = pruneAssign()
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
    const ok = await confirmAction(`删掉组「${name}」？组里的${noun}会回到未分组。`, {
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

  /**
   * 把某一条归到某个组（空串 = 移出分组）。
   *
   * 拖拽和右键菜单都走这一个写入口。拖拽的落点判定在视图里
   * （`PageView.vue` 的 `startDrag`：压在组标题上 → 调这里；压在条目行上 → 排序）。
   * 这里**不**维护「正在拖谁」——那是视图的事，放进来只会多一份要同步的状态。
   */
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
    assignEntry,
    loadGroups
  }
}
