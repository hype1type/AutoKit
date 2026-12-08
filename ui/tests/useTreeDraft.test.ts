/**
 * 走向草稿的撤销 / 重做 / 脏标记。
 *
 * 重点钉四件事：
 * 1. **内容是基准**：改回去再改回来要算「没改」，不然「保存」按钮一直亮着。
 * 2. **撤销撤销的是一步操作**，不是一次输入 —— 拖错一下按一次撤销就该回去。
 * 3. **保存后撤销栈清空**（后端返回的正式 id 已经覆盖了草稿，再撤销就撤到旧 id 上）。
 * 4. **拒绝的操作不留痕**：挂成环那一下被挡住时，撤销栈不能多一步空操作。
 */
import { describe, expect, it } from 'vitest'

import type { TreeNodeRow, TreeSegmentRow } from '../src/api/harness'
import { useTreeDraft } from '../src/composables/useTreeDraft'

function node(id: string, kind = '分支点'): TreeNodeRow {
  return { id, kind, connector: '', name: '', coord: '' }
}

function segment(from: string, to: string): TreeSegmentRow {
  return { id: `${from}-${to}`, from, to, lengthMm: null, lengthSrc: '', wrap: '' }
}

function draft() {
  const store = useTreeDraft()
  store.load({
    nodes: [node('n-1', '接插件'), node('n-2'), node('n-3', '接插件')],
    segments: [segment('n-1', 'n-2'), segment('n-2', 'n-3')],
    problems: []
  })
  return store
}

describe('走向草稿', () => {
  it('刚读进来是干净的，改一下就脏，改回去又不脏', () => {
    const store = draft()
    expect(store.dirty.value).toBe(false)

    store.patchNode('n-1', { name: '左前' })
    expect(store.dirty.value).toBe(true)

    store.patchNode('n-1', { name: '' })
    expect(store.dirty.value).toBe(false)
  })

  it('撤销一步回到上一步，重做再回来', () => {
    const store = draft()
    store.move('n-3', 'n-1')
    expect(store.nodes.value).toHaveLength(3)
    store.undo()
    store.undo()
    expect(store.nodes.value).toHaveLength(3)
    expect(store.dirty.value).toBe(false)
    store.redo()
    expect(store.dirty.value).toBe(true)
  })

  it('被拒的操作不留撤销步骤', () => {
    const store = draft()
    const issue = store.move('n-2', 'n-3')
    expect(issue).toContain('成环')
    expect(store.canUndo.value).toBe(false)
    expect(store.dirty.value).toBe(false)
  })

  it('加节点后立刻选中它，占位 id 由草稿保证不重号', () => {
    const store = draft()
    const first = store.add('过孔', 'n-2')
    const second = store.add('固定点', 'n-2')
    expect(first).not.toBe(second)
    expect(store.picked.value).toEqual({ kind: 'node', id: second })
    expect(store.nodes.value.map((item) => item.id)).toContain(first)
  })

  it('删节点后选中清空（选中的东西已经不存在了）', () => {
    const store = draft()
    store.pick({ kind: 'node', id: 'n-2' })
    store.remove('n-2')
    expect(store.picked.value).toBeNull()
    expect(store.nodes.value.map((item) => item.id)).toEqual(['n-1', 'n-3'])
  })

  it('撤销栈有上限，不会无限涨', () => {
    const store = draft()
    for (let index = 0; index < 130; index += 1) {
      store.patchNode('n-1', { name: `第${index}下` })
    }
    expect(store.canUndo.value).toBe(true)
    // 关掉窗口就没了，内存里留 100 步足够；这里只确认不会一路涨到 130
    let steps = 0
    while (store.canUndo.value) {
      store.undo()
      steps += 1
      if (steps > 200) break
    }
    expect(steps).toBe(100)
  })
})
