import { describe, expect, it } from 'vitest'

import { buildTreeMindmap } from '../src/ui/harnessMindmap'

const nodes = [
  { id: 'n1', kind: '接插件', connector: 'c1', name: '起点护套', remark: '', coord: '' },
  { id: 'n2', kind: '分支点', connector: '', name: '分支点 A', remark: '', coord: '' },
  { id: 'n3', kind: '分支点', connector: '', name: '分支点 B', remark: '', coord: '' },
  { id: 'n4', kind: '接插件', connector: 'c2', name: '左前灯', remark: '', coord: '' },
  { id: 'n5', kind: '接插件', connector: 'c3', name: '右前灯', remark: '', coord: '' }
]

const segments = [
  { id: 's1', from: 'n1', to: 'n2', lengthMm: 300, lengthSrc: '图纸', wrap: '' },
  { id: 's2', from: 'n2', to: 'n3', lengthMm: 200, lengthSrc: '图纸', wrap: '' },
  { id: 's3', from: 'n3', to: 'n4', lengthMm: 100, lengthSrc: '图纸', wrap: '' },
  { id: 's4', from: 'n3', to: 'n5', lengthMm: 100, lengthSrc: '图纸', wrap: '' }
]

describe('线束树上下级思维导图', () => {
  it('从当前分支点向上带出完整上级链，向下展开下级子树', () => {
    const tree = buildTreeMindmap('n2', nodes, segments)
    expect(tree?.id).toBe('n1')
    expect(tree?.relation).toBe('ancestor')
    expect(tree?.children.map((item) => item.id)).toEqual(['n2'])
    const current = tree!.children[0]
    expect(current.relation).toBe('current')
    expect(current.label).toBe('分支点 A')
    expect(current.children.map((item) => item.id)).toEqual(['n3'])
    expect(current.children[0].relation).toBe('descendant')
    expect(current.children[0].children.map((item) => item.id)).toEqual(['n4', 'n5'])
  })

  it('当前节点有同级时一并列出，当前节点保留子树，同级只显示自己', () => {
    const withSibling = [...nodes, { id: 'n6', kind: '接插件', connector: 'c4', name: '同级的灯', remark: '', coord: '' }]
    const withSiblingSegments = [
      ...segments,
      { id: 's5', from: 'n2', to: 'n6', lengthMm: 50, lengthSrc: '图纸', wrap: '' }
    ]
    const tree = buildTreeMindmap('n3', withSibling, withSiblingSegments)
    expect(tree?.id).toBe('n1')
    const parent = tree!.children[0]
    expect(parent.id).toBe('n2')
    expect(parent.relation).toBe('ancestor')
    expect(parent.children.map((item) => [item.id, item.relation])).toEqual([
      ['n3', 'current'],
      ['n6', 'sibling']
    ])
    const current = parent.children[0]
    expect(current.children.map((item) => item.id)).toEqual(['n4', 'n5'])
    const sibling = parent.children[1]
    expect(sibling.label).toBe('同级的灯')
    expect(sibling.children).toEqual([])
  })

  it('选中根节点时没有上级，选中不存在节点返回 null，环数据不死循环', () => {
    const root = buildTreeMindmap('n1', nodes, segments)
    expect(root?.relation).toBe('current')
    expect(root?.children.map((item) => item.id)).toEqual(['n2'])
    expect(buildTreeMindmap('missing', nodes, segments)).toBeNull()
    const cyclic = buildTreeMindmap('n2', nodes, [
      ...segments,
      { id: 's5', from: 'n4', to: 'n2', lengthMm: 10, lengthSrc: '', wrap: '' }
    ])
    expect(cyclic?.children[0].children[0]?.children[0]?.children).toEqual([])
  })
})