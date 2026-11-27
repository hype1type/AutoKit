/**
 * 分组树的纯逻辑。
 *
 * 守五条真会出事的规则：
 * 1. 老数据（组名字符串数组 + 名字引用）能迁到 id 引用，且组的父子关系不丢；
 * 2. `assign` 指向不存在的组时条目落回未分组 —— 否则它在侧栏里凭空消失；
 * 3. 删父组只上提，不级联删除（级联删数据太狠）；
 * 4. 深度最多 5 层，且不能把组挂到自己的子孙下（环）；
 * 5. 父组计数含所有子组（收起来时也要看得出这一支有多少条）。
 */
import { describe, expect, it } from 'vitest'

import {
  MAX_DEPTH,
  buildTree,
  canMove,
  childrenOf,
  depthOf,
  filterTree,
  nextId,
  nextName,
  normalizeGroups,
  pathOf,
  removeNode,
  sortByTitle,
  sortTreeByTitle,
  subtreeIds,
  type GroupNode,
  type GroupTreeNode
} from '../src/ui/groupTree'

const node = (id: string, name: string, parent: string | null = null): GroupNode => ({
  id,
  name,
  parent
})

describe('迁移老数据', () => {
  it('组名数组 → 生成 id，parent 全是根；assign 里的组名换成 id', () => {
    const { nodes, assign } = normalizeGroups({
      groups: ['第一批', '第二批'],
      assign: { e1: '第一批', e2: '第二批' }
    })
    expect(nodes).toEqual([
      { id: 'g1', name: '第一批', parent: null },
      { id: 'g2', name: '第二批', parent: null }
    ])
    expect(assign).toEqual({ e1: 'g1', e2: 'g2' })
  })

  it('已经是新形状时原样保留父子关系', () => {
    const { nodes } = normalizeGroups({
      v: 2,
      groups: [node('g1', '总成'), node('g2', '支架', 'g1')],
      assign: {}
    })
    expect(nodes).toHaveLength(2)
    expect(nodes[1].parent).toBe('g1')
  })

  it('父组已经不在了 → 拉回根，不让节点半悬着', () => {
    const { nodes } = normalizeGroups({ groups: [node('g1', '孤儿', 'g9')] })
    expect(nodes[0].parent).toBeNull()
  })

  it('assign 指向不存在的组 → 丢掉（buildTree 会把它当未分组）', () => {
    const { assign } = normalizeGroups({ groups: [node('g1', '在的')], assign: { e1: '没了的组' } })
    expect(assign).toEqual({})
  })

  it('重名组自动加序号（名字全局唯一是「按名字找」的老调用方的底线）', () => {
    const { nodes } = normalizeGroups({ groups: [node('g1', '第一批'), node('g2', '第一批')] })
    expect(nodes.map((item) => item.name)).toEqual(['第一批', '第一批 2'])
  })

  it('深度已经超过上限的节点拉回根', () => {
    const groups: GroupNode[] = []
    for (let i = 1; i <= MAX_DEPTH + 1; i += 1) {
      groups.push(node(`g${i}`, `第 ${i} 层`, i === 1 ? null : `g${i - 1}`))
    }
    const { nodes } = normalizeGroups({ groups })
    // 第 6 层（g6）的父组在第 5 层，已经等于上限 → 它被拉回根
    expect(nodes.find((item) => item.id === `g${MAX_DEPTH + 1}`)?.parent).toBeNull()
  })
})

describe('树的查询', () => {
  const nodes = [node('g1', '总成'), node('g2', '支架', 'g1'), node('g3', '螺栓', 'g2')]

  it('深度从 1 开始，找不到是 0', () => {
    expect(depthOf(nodes, 'g1')).toBe(1)
    expect(depthOf(nodes, 'g3')).toBe(3)
    expect(depthOf(nodes, '没有')).toBe(0)
  })

  it('子节点保持数组顺序', () => {
    expect(childrenOf(nodes, 'g1').map((item) => item.id)).toEqual(['g2'])
    expect(childrenOf(nodes, null).map((item) => item.id)).toEqual(['g1'])
  })

  it('子树 = 自己 + 所有子孙', () => {
    expect(subtreeIds(nodes, 'g1').sort()).toEqual(['g1', 'g2', 'g3'])
    expect(subtreeIds(nodes, 'g3')).toEqual(['g3'])
  })

  it('路径是从根到自己的名字', () => {
    expect(pathOf(nodes, 'g3')).toEqual(['总成', '支架', '螺栓'])
    expect(pathOf(nodes, '没有')).toEqual([])
  })
})

describe('能不能移动', () => {
  const nodes = [node('g1', 'A'), node('g2', 'B', 'g1'), node('g3', 'C', 'g2')]

  it('不能挂到自己身上', () => {
    expect(canMove(nodes, 'g1', 'g1').ok).toBe(false)
  })

  it('不能挂到自己的子孙下面（成环）', () => {
    expect(canMove(nodes, 'g1', 'g3').ok).toBe(false)
    expect(canMove(nodes, 'g1', 'g3').reason).toContain('子组')
  })

  it('目标不存在时拒绝', () => {
    expect(canMove(nodes, 'g3', '没有').ok).toBe(false)
  })

  it('超过 5 层拒绝，并说清会变成几层', () => {
    // 目标支已经在第 2 层、要搬的这一支高 4 层 → 2 + 4 = 6 > 5
    const deep = [
      node('x1', 'X1'),
      node('x2', 'X2', 'x1'),
      node('g1', '1'),
      node('g2', '2', 'g1'),
      node('g3', '3', 'g2'),
      node('g4', '4', 'g3')
    ]
    const result = canMove(deep, 'g1', 'x2')
    expect(result.ok).toBe(false)
    expect(result.reason).toContain('6 层')
  })

  it('根（parent = null）永远可以', () => {
    expect(canMove(nodes, 'g3', null).ok).toBe(true)
  })
})

describe('删除', () => {
  it('删父组：子组上提一层，兄弟关系不变', () => {
    const nodes = [node('g1', 'A'), node('g2', 'B', 'g1'), node('g3', 'C', 'g2'), node('g4', 'D')]
    const next = removeNode(nodes, 'g2')
    expect(next.map((item) => item.id)).toEqual(['g1', 'g3', 'g4'])
    expect(next.find((item) => item.id === 'g3')?.parent).toBe('g1')
  })

  it('删根组：子组变成根', () => {
    const next = removeNode([node('g1', 'A'), node('g2', 'B', 'g1')], 'g1')
    expect(next).toEqual([{ id: 'g2', name: 'B', parent: null }])
  })

  it('删不存在的组不改任何东西', () => {
    const nodes = [node('g1', 'A')]
    expect(removeNode(nodes, '没有')).toEqual(nodes)
  })
})

describe('切成渲染树', () => {
  const entries = [{ id: 'e1' }, { id: 'e2' }, { id: 'e3' }]
  const nodes = [node('g1', '总成'), node('g2', '支架', 'g1'), node('g3', '空组')]

  it('父组计数含子组，条目按 assign 落位', () => {
    const tree = buildTree(nodes, entries, { e1: 'g1', e2: 'g2', e3: 'g2' })
    const root = tree[0]
    expect(root.entries.map((item) => item.id)).toEqual(['e1'])
    expect(root.total).toBe(3)
    expect(root.children[0].total).toBe(2)
    expect(root.depth).toBe(1)
    expect(root.children[0].depth).toBe(2)
  })

  it('未分组永远排最后，id 是空串', () => {
    const tree = buildTree(nodes, entries, { e1: 'g1' })
    const last = tree.at(-1)!
    expect(last.id).toBe('')
    expect(last.entries.map((item) => item.id)).toEqual(['e2', 'e3'])
  })

  it('assign 指向不存在的组 → 落回未分组，条目不消失', () => {
    const tree = buildTree(nodes, entries, { e1: '没有的组' })
    const all = tree.flatMap((item) => [
      ...item.entries.map((entry) => entry.id),
      ...item.children.flatMap((child) => child.entries.map((entry) => entry.id))
    ])
    expect(all.sort()).toEqual(['e1', 'e2', 'e3'])
  })

  it('空组也留着（归组时可以先建空组再往里拖）', () => {
    const tree = buildTree(nodes, entries, {})
    expect(tree.map((item) => item.id)).toEqual(['g1', 'g3', ''])
  })
})

describe('id 与名字', () => {
  it('id 取最大编号 +1', () => {
    expect(nextId([])).toBe('g1')
    expect(nextId([node('g2', 'A'), node('g7', 'B')])).toBe('g8')
    // 手工改过的非 gN 形式不影响计数
    expect(nextId([node('custom', 'A'), node('g3', 'B')])).toBe('g4')
  })

  it('重名时加「 2」「 3」，不覆盖已有的那个', () => {
    const nodes = [node('g1', '第一批'), node('g2', '第一批 2')]
    expect(nextName(nodes, '第一批')).toBe('第一批 3')
    expect(nextName(nodes, '第二批')).toBe('第二批')
  })
})

describe('搜索过滤（侧栏搜索框）', () => {
  type Row = { id: string; name: string }
  const nodes = [node('g1', '总成'), node('g2', '支架', 'g1'), node('g3', '螺栓')]
  const rows: Row[] = [
    { id: 'a', name: '前围板' },
    { id: 'b', name: '螺母' },
    { id: 'c', name: '后围板' }
  ]
  // a 在根组「总成」，b 在子组「支架」，c 在另一个根组「螺栓」
  const tree = buildTree(nodes, rows, { a: 'g1', b: 'g2', c: 'g3' })
  const hit = (row: Row, kw: string) => row.name.toLowerCase().includes(kw)

  it('空关键字原样返回（同一个数组，不重建）', () => {
    expect(filterTree(tree, '', hit)).toBe(tree)
    expect(filterTree(tree, '   ', hit)).toBe(tree)
  })

  it('组名命中 → 整组留下，包括名字里没有关键字的条目', () => {
    const out = filterTree(tree, '支架', hit)
    expect(out.map((item) => item.id)).toEqual(['g1'])
    expect(out[0].children.map((item) => item.id)).toEqual(['g2'])
    // 「螺母」不含「支架」，但它在支架组里，得跟着留下
    expect(out[0].children[0].entries.map((entry) => entry.id)).toEqual(['b'])
  })

  it('只命中条目 → 祖先组跟着留下，total 按筛完的条数算', () => {
    const out = filterTree(tree, '前围', hit)
    expect(out).toHaveLength(1)
    expect(out[0].id).toBe('g1')
    expect(out[0].entries.map((entry) => entry.id)).toEqual(['a'])
    // 原来是 2（自己的 a + 子组的 b），筛完只剩 1，标题上的数字不能对不上
    expect(out[0].total).toBe(1)
  })

  it('什么都没命中 → 空数组（视图据此显示「没有匹配」）', () => {
    expect(filterTree(tree, '不存在的词', hit)).toEqual([])
  })

  it('关键字不区分大小写、前后空格不算', () => {
    const latin = buildTree(nodes, [{ id: 'x', name: 'Front Panel' }], { x: 'g1' })
    expect(filterTree(latin, '  front  ', hit)).toHaveLength(1)
  })
})

/**
 * 按名称排序。
 *
 * 三条都踩过坑或者有实际后果：中文按码位排是「张」在「安」前面（看着像没排）；
 * 按字符比会让「第 10 章」排到「第 2 章」前；空标题要是混在中间，界面上全是
 * 「（无标题）」，用户根本找不到东西。
 */
describe('sortByTitle', () => {
  const titleOf = (item: { 标题?: string }) => item.标题 ?? ''

  it('中文按拼音排，不是按码位', () => {
    const list = [{ 标题: '张' }, { 标题: '安' }, { 标题: '李' }]
    expect(sortByTitle(list, titleOf).map(titleOf)).toEqual(['安', '李', '张'])
  })

  it('标题里的数字按数值比：第 2 章在第 10 章前面', () => {
    const list = [{ 标题: '第10章' }, { 标题: '第2章' }, { 标题: '第1章' }]
    expect(sortByTitle(list, titleOf).map(titleOf)).toEqual(['第1章', '第2章', '第10章'])
  })

  it('没标题的排最后，不管它原本在第几个', () => {
    const list = [{ 标题: '' }, { 标题: '螺栓' }, { 标题: '  ' }, { 标题: '支架' }]
    expect(sortByTitle(list, titleOf).map(titleOf)).toEqual(['螺栓', '支架', '', '  '])
  })

  it('只有空标题时不报错、原样返回', () => {
    const list = [{ 标题: '' }, { 标题: '' }]
    expect(sortByTitle(list, titleOf)).toHaveLength(2)
  })

  it('不修改入参数组（computed 里直接调，改了会污染源数据）', () => {
    const list = [{ 标题: 'B' }, { 标题: 'A' }]
    sortByTitle(list, titleOf)
    expect(list.map(titleOf)).toEqual(['B', 'A'])
  })

  it('大小写和全半角不影响顺序（sensitivity: base）', () => {
    const list = [{ 标题: 'bolt' }, { 标题: 'Apple' }, { 标题: 'ＢＯＬＴ' }]
    const out = sortByTitle(list, titleOf).map(titleOf)
    // Apple 在 bolt 前面就够；ＢＯＬＴ 与 bolt 视为同名，谁先都行
    expect(out[0]).toBe('Apple')
    expect(out.slice(1).every((title) => title.toLowerCase() !== 'apple')).toBe(true)
  })
})

/**
 * 侧栏排序实际调的是它：把树里每个节点的条目重排。
 *
 * 守三条：**组的先后不动**（用户手建的，按名字重排等于白排）、**子组也要排**
 * （漏了递归就只排了第一层，深层看着像没生效）、**total 不变**（那是条数，
 * 重排不该改数字，改了会让组头的计数和看到的条目对不上）。
 */
describe('sortTreeByTitle', () => {
  const titleOf = (item: { 标题?: string }) => item.标题 ?? ''

  type Row = { id: string; 标题: string }
  /** 造一个树节点；`total` 按条数算，和 `buildTree` 的口径一致。 */
  const branch = (id: string, name: string, entries: Row[], children: GroupTreeNode<Row>[] = []): GroupTreeNode<Row> => ({
    id,
    name,
    depth: 1,
    entries,
    children,
    total: entries.length + children.reduce((sum, child) => sum + child.total, 0)
  })

  const tree: GroupTreeNode<Row>[] = [
    branch('g1', '第二批', [{ id: 'a', 标题: '张' }, { id: 'b', 标题: '安' }]),
    branch('g2', '第一批', [], [
      branch('g2a', '子组', [{ id: 'c', 标题: '李' }, { id: 'd', 标题: '白' }])
    ])
  ]

  it('组内按拼音序', () => {
    const out = sortTreeByTitle(tree, titleOf)
    expect(out[0].entries.map(titleOf)).toEqual(['安', '张'])
  })

  it('递归到子组（深层不排会看着像没生效）', () => {
    const out = sortTreeByTitle(tree, titleOf)
    expect(out[1].children[0].entries.map(titleOf)).toEqual(['白', '李'])
  })

  it('组的先后和名字都不动', () => {
    const out = sortTreeByTitle(tree, titleOf)
    expect(out.map((item) => item.name)).toEqual(['第二批', '第一批'])
    expect(out[1].children.map((item) => item.name)).toEqual(['子组'])
  })

  it('total 不变（组头数字要和看到的条目对得上）', () => {
    const out = sortTreeByTitle(tree, titleOf)
    expect(out.map((item) => item.total)).toEqual(tree.map((item) => item.total))
  })

  it('不修改入参', () => {
    sortTreeByTitle(tree, titleOf)
    expect(tree[0].entries.map(titleOf)).toEqual(['张', '安'])
  })
})
