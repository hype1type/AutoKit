import { describe, expect, it } from 'vitest'

import { clampLevel, maxTreeLevel, openToLevel } from '../src/ui/expandLevel'

interface Node {
  name: string
  children?: Node[]
}

const tree: Node[] = [
  {
    name: 'A',
    children: [
      {
        name: 'B',
        children: [{ name: 'C' }]
      },
      { name: 'D' }
    ]
  },
  { name: 'E' }
]

const children = (node: Node) => node.children

describe('展开级别纯逻辑', () => {
  it('clampLevel 把非法值 / 越界值夹到 [1, max]', () => {
    expect(clampLevel(0, 4)).toBe(1)
    expect(clampLevel(-3, 4)).toBe(1)
    expect(clampLevel(99, 4)).toBe(4)
    expect(clampLevel(2.8, 4)).toBe(2)
    expect(clampLevel('x', 4)).toBe(1)
    expect(clampLevel(3, 0)).toBe(1)
  })

  it('maxTreeLevel 按根算第 1 层统计整棵树的最大深度', () => {
    expect(maxTreeLevel(tree, children)).toBe(3)
    expect(maxTreeLevel([{ name: 'only' }], children)).toBe(1)
    expect(maxTreeLevel([], children)).toBe(1)
  })

  it('openToLevel 只展开到目标层级：第 1 层只露根，第 2 层露直接子件，第 3 层露孙件', () => {
    // 层级 1：不展开任何节点
    expect(openToLevel(tree, children, 1)).toEqual({})

    // 层级 2：只展开根节点（位置 0），露出 B / D / E
    expect(openToLevel(tree, children, 2)).toEqual({ '0': true })

    // 层级 3：根和它的直接子件都展开（B 有子件），D / E 没有子件不记
    expect(openToLevel(tree, children, 3)).toEqual({ '0': true, '0/0': true })

    // 超过最大深度与第 3 层一致（不会凭空多出叶子键）
    expect(openToLevel(tree, children, 99)).toEqual({ '0': true, '0/0': true })
  })
})