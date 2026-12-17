/**
 * 条目的侧栏分组（建组 / 建子组 / 改名 / 删组 / 拖条目归类）。
 *
 * 从 `PageView.vue` 里提出来的一块，因为那会儿它已经 1900 行了。
 * 这一块的边界很干净：只认「条目数组」和「页名」，其余全是自己的状态。
 *
 * 存哪儿：`ui_extra.json` 的 `entryGroups:<页名>` =
 * `{ v: 2, groups: [{ id, name, parent }], assign: { entryId: 组id } }`。
 * core 的 `Entry` 没有组字段，塞进条目会在保存时被丢掉，所以单独存。
 *
 * **引用一律用组 id**：名字会改，嵌套之后父子引用更多，用名字做键迟早串。
 * 老数据（组名数组 + 名字引用）在 `ui/groupTree` 的 `normalizeGroups` 里一次性迁移。
 *
 * `nested` 只控制界面给不给建子组（模板侧栏保持平铺）；数据结构两边一样，
 * 老模板下次保存时会顺带升到 v2。
 */
import { computed, ref } from 'vue'

import { uiExtraGet, uiExtraSet } from '../api/uiExtra'
import { useAppStore } from '../stores/app'
import { confirmAction, promptText, toastError } from '../ui/feedback'
import {
  MAX_DEPTH,
  buildTree,
  childrenOf,
  depthOf,
  nextId,
  nextName,
  normalizeGroups,
  pathOf,
  removeNode,
  type GroupNode,
  type GroupTreeNode,
  type SavedGroups
} from '../ui/groupTree'

/** 这一套分组功能既给条目用也给模板用，只有存盘键前缀与文案里的名词不同。 */
export interface GroupOptions {
  /** `ui_extra.json` 里的键前缀：条目 `entryGroups`、模板 `templateGroups`。 */
  keyPrefix?: string
  /** 文案里的名词（「条目」/「模板」），出现在提示与确认框里。 */
  noun?: string
  /** 允许建子组（条目开，模板关）。 */
  nested?: boolean
}

export function useEntryGroups<T extends { id: string }>(
  pageName: () => string,
  entries: () => T[],
  options: GroupOptions = {}
) {
  const app = useAppStore()
  const keyPrefix = options.keyPrefix ?? 'entryGroups'
  const noun = options.noun ?? '条目'

  /** 全部组（扁平数组，顺序即同级顺序）。父子关系看 `parent`。 */
  const groupNodes = ref<GroupNode[]>([])
  /** 条目 id → 组 id；没有这个键 = 未分组。 */
  const entryAssign = ref<Record<string, string>>({})
  /** 哪个组收起来了（按 id）。只影响这一眼，不落盘。 */
  const collapsedGroups = ref<Record<string, boolean>>({})

  const groupsKey = computed(() => `${keyPrefix}:${pageName()}`)

  /**
   * 按树切好的条目（未分组永远排最后，`id` 是空串）。
   *
   * 这里**不管排序**：传进来的 `entries` 是什么顺序，每组就按什么顺序排
   * （分桶是按数组顺序 push 的）。侧栏的「按名称」是建完树之后由
   * `ui/groupTree.sortTreeByTitle` 重排每个节点的（见 `EntryList`）——
   * 「分组」和「排序」是两件事，混在一个 composable 里，两边都得读一遍才敢改。
   */
  const groupedTree = computed<GroupTreeNode<T>[]>(() =>
    buildTree(groupNodes.value, entries(), entryAssign.value)
  )

  /** 兼容老消费方（模板侧栏）：只看根层，条目直接挂在自己组上。 */
  const groupedEntries = computed(() =>
    groupedTree.value
      .filter((node) => node.id !== '')
      .map((node) => ({ name: node.name, entries: node.entries }))
      .concat([{ name: '', entries: groupedTree.value.at(-1)?.entries ?? [] }])
  )

  /** 兼容老消费方：根组名。 */
  const entryGroups = computed(() => childrenOf(groupNodes.value, null).map((node) => node.name))

  async function loadGroups() {
    try {
      const saved = await uiExtraGet<SavedGroups>(groupsKey.value)
      const normalized = normalizeGroups(saved)
      groupNodes.value = normalized.nodes
      entryAssign.value = normalized.assign
    } catch {
      groupNodes.value = []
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
    const groups = new Set(groupNodes.value.map((node) => node.id))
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
        v: 2,
        groups: groupNodes.value,
        assign: entryAssign.value
      })
    } catch (err) {
      toastError(err, '保存分组失败')
    }
  }

  /** 新组重名就加序号，不拒绝 —— 建子组时更常见，弹窗解释反而打断。 */
  function uniqueName(name: string): string {
    return nextName(groupNodes.value, name)
  }

  /**
   * 新建组 / 子组。`parentId` 为空 = 根组。
   *
   * 深度在 `canMove` 里算（含这一支已经有几层），超了直接把原因说给用户。
   */
  async function addGroup(parentId: string | null = null) {
    if (parentId !== null) {
      if (!options.nested) {
        app.setStatus('这一栏不支持子组', 'error')
        return
      }
      const depth = depthOf(groupNodes.value, parentId)
      if (depth === 0) {
        app.setStatus('目标组已经不在了', 'error')
        return
      }
      if (depth >= MAX_DEPTH) {
        app.setStatus(`最多 ${MAX_DEPTH} 层：这一组已经在第 ${depth} 层了`, 'error')
        return
      }
    }
    const name = await promptText(parentId ? '新子组名' : '新组名（例如：第一批）')
    const trimmed = (name ?? '').trim()
    if (!trimmed) return
    const node: GroupNode = {
      id: nextId(groupNodes.value),
      name: uniqueName(trimmed),
      parent: parentId
    }
    groupNodes.value = [...groupNodes.value, node]
    if (parentId) collapsedGroups.value[parentId] = false
    await saveGroups()
  }

  /** 按 id 或名字找组（老调用方传的是名字）。 */
  function findGroup(target: string): GroupNode | undefined {
    return (
      groupNodes.value.find((node) => node.id === target) ??
      groupNodes.value.find((node) => node.name === target)
    )
  }

  /** 组改名 / 删组。 */
  async function renameGroup(target: string) {
    const node = findGroup(target)
    if (!node) return
    const next = await promptText('组名', node.name)
    const trimmed = (next ?? '').trim()
    if (!trimmed || trimmed === node.name) return
    const taken = groupNodes.value.some((item) => item.id !== node.id && item.name === trimmed)
    groupNodes.value = groupNodes.value.map((item) =>
      item.id === node.id ? { ...item, name: taken ? nextName(groupNodes.value, trimmed) : trimmed } : item
    )
    await saveGroups()
  }

  async function removeGroup(target: string) {
    const node = findGroup(target)
    if (!node) return
    const kids = childrenOf(groupNodes.value, node.id).length
    const hint = kids > 0
      ? `子组会上提一层，组里的${noun}回到上一层。`
      : `组里的${noun}回到上一层。`
    const ok = await confirmAction(`删掉组「${node.name}」？${hint}`, {
      title: '删除组',
      confirmText: '删除'
    })
    if (!ok) return
    const parent = node.parent
    groupNodes.value = removeNode(groupNodes.value, node.id)
    const assign = { ...entryAssign.value }
    for (const [entryId, groupId] of Object.entries(assign)) {
      if (groupId !== node.id) continue
      if (parent) assign[entryId] = parent
      else delete assign[entryId]
    }
    entryAssign.value = assign
    await saveGroups()
  }

  /** 把某一条归到某个组（空串 = 移出分组）。 */
  async function assignEntry(entryId: string, groupId: string) {
    const target = groupId ? findGroup(groupId) : undefined
    const assign = { ...entryAssign.value }
    if (target) assign[entryId] = target.id
    else delete assign[entryId]
    entryAssign.value = assign
    await saveGroups()
  }

  /** 批量归组（多选时右键「归入分组」）。一次落盘，不按条循环写文件。 */
  async function assignMany(entryIds: string[], groupId: string) {
    const target = groupId ? findGroup(groupId) : undefined
    const assign = { ...entryAssign.value }
    for (const entryId of entryIds) {
      if (target) assign[entryId] = target.id
      else delete assign[entryId]
    }
    entryAssign.value = assign
    await saveGroups()
  }

  /** 这一条现在在哪个组（id；未分组是空串）。 */
  function groupOf(entryId: string): string {
    const id = entryAssign.value[entryId] ?? ''
    return groupNodes.value.some((node) => node.id === id) ? id : ''
  }

  /** 这一条所在组的名字路径（`总成 / 支架`），未分组是空数组。 */
  function groupPath(entryId: string): string[] {
    const id = groupOf(entryId)
    return id ? pathOf(groupNodes.value, id) : []
  }

  /** 展开一个组（含所有祖先）；空串为「未分组」。 */
  function expandGroup(groupId: string) {
    if (groupId === '') {
      const next = { ...collapsedGroups.value }
      delete next['']
      collapsedGroups.value = next
      return
    }
    const expand = (id: string) => {
      if (!id) return
      collapsedGroups.value[id] = false
      const node = groupNodes.value.find((item) => item.id === id)
      if (node?.parent) expand(node.parent)
    }
    expand(groupId)
  }
  /** 折叠 / 展开某一组；空 id 的「未分组」也能折叠隐藏。 */
  function toggleCollapse(groupId: string) {
    collapsedGroups.value = { ...collapsedGroups.value, [groupId]: !collapsedGroups.value[groupId] }
  }
  /** 全部展开：清空折叠表。 */
  function expandAll() { collapsedGroups.value = {} }
  /** 全部收起：连根组和未分组一起收，只剩组标题。 */
  function collapseAll() {
    const next: Record<string, boolean> = { '': true }
    for (const node of groupNodes.value) next[node.id] = true
    collapsedGroups.value = next
  }
  return {
    groupNodes,
    groupedTree,
    groupedEntries,
    entryGroups,
    entryAssign,
    collapsedGroups,
    addGroup,
    renameGroup,
    removeGroup,
    assignEntry,
    assignMany,
    groupOf,
    groupPath,
    expandGroup,
    toggleCollapse,
    expandAll,
    collapseAll,
    loadGroups
  }
}
