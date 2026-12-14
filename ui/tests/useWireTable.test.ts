/**
 * 导线草稿的撤销 / 重做。
 *
 * 重点钉三件事：
 * 1. **内容是基准，不是「有没有改过」的标志位** —— 改回去再改回来要算「没改」。
 * 2. **重复的 checkpoint 只占一步** —— 焦点在格子间跳来跳去不能把撤销栈灌满。
 * 3. **保存后撤销栈清空** —— 存过之后再撤销会把「已存的内容」和「历史快照」
 *    搅在一起，那比不能撤销更危险。
 */
import { describe, expect, it } from 'vitest'

import type { WireRow, WireStatsRow } from '../src/api/harness'
import { useWireTable } from '../src/composables/useWireTable'
import { emptyWire } from '../src/ui/harnessWire'

const stats: WireStatsRow = {
  total: 0,
  noWire: 0,
  noLength: 0,
  noLengthSrc: 0,
  dangling: 0,
  duplicateNo: 0
}

function row(no: string): WireRow {
  return { ...emptyWire(), id: `w-${no}`, no }
}

function table() {
  const store = useWireTable()
  store.load([row('W0001')], [], stats, [])
  return store
}

describe('草稿基准', () => {
  it('读进来不算脏', () => {
    const store = table()
    expect(store.dirty.value).toBe(false)
    expect(store.canUndo.value).toBe(false)
  })

  it('改回去再改回来要算「没改」', () => {
    const store = table()
    store.rows.value[0].color = '红'
    store.touch()
    expect(store.dirty.value).toBe(true)

    store.rows.value[0].color = ''
    store.touch()
    expect(store.dirty.value).toBe(false)
  })
})

describe('撤销 / 重做', () => {
  it('加一行能撤掉，脏标记跟着回去', () => {
    const store = table()
    store.add()
    expect(store.rows.value).toHaveLength(2)
    expect(store.dirty.value).toBe(true)

    expect(store.undo()).toBe(true)
    expect(store.rows.value).toHaveLength(1)
    expect(store.dirty.value).toBe(false)

    expect(store.redo()).toBe(true)
    expect(store.rows.value).toHaveLength(2)
    expect(store.dirty.value).toBe(true)
  })

  it('删一行能撤回 —— 误删一整行是最常见的操作', () => {
    const store = table()
    store.add()
    store.remove(0)
    expect(store.rows.value.map((item) => item.no)).toEqual([''])

    store.undo()
    expect(store.rows.value.map((item) => item.no)).toEqual(['W0001', ''])
  })

  it('没有可撤的时候就返回 false，不抛', () => {
    const store = table()
    expect(store.undo()).toBe(false)
    expect(store.redo()).toBe(false)
  })

  it('内容没变的 checkpoint 不占一步', () => {
    const store = table()
    store.checkpoint()
    store.checkpoint()
    store.checkpoint()
    expect(store.undoDepth.value).toBe(1)
  })

  it('改一格算一步：撤销回到改之前的内容', () => {
    const store = table()
    store.checkpoint()
    store.rows.value[0].remark = '双绞'
    store.touch()

    store.undo()
    expect(store.rows.value[0].remark).toBe('')
    expect(store.dirty.value).toBe(false)
  })

  it('撤销之后再做新改动，redo 分支要丢掉', () => {
    const store = table()
    store.add()
    store.undo()
    expect(store.canRedo.value).toBe(true)

    store.add()
    expect(store.canRedo.value).toBe(false)
  })
})

describe('保存后', () => {
  it('用后端那份替换并清空撤销栈', () => {
    const store = table()
    store.add()
    expect(store.dirty.value).toBe(true)

    // 后端补了 id 与线号，前端必须用它的那份
    store.commit([row('W0001'), row('W0002')], [], stats, [])
    expect(store.rows.value.map((item) => item.no)).toEqual(['W0001', 'W0002'])
    expect(store.dirty.value).toBe(false)
    expect(store.canUndo.value).toBe(false)
  })

  it('读进来的行不能和后端共用同一个数组（改草稿不该改到缓存）', () => {
    const store = useWireTable()
    const source = [row('W0001')]
    store.load(source, [], stats, [])
    store.rows.value[0].remark = '双绞'
    expect(source[0].remark).toBe('')
  })
})

describe('并接点草稿（§23）', () => {
  const splice = (id: string, name: string) => ({ id, name })

  it('新建时给一个没被占用的默认名', () => {
    const store = useWireTable()
    store.load([], [splice('n-0001', 'J1')], null, [])
    store.addSplice()
    expect(store.splices.value.map((row) => row.name)).toEqual(['J1', 'J2'])
    expect(store.dirty.value).toBe(true)
  })

  it('并接点改名也进撤销栈（和导线一套）', () => {
    const store = useWireTable()
    store.load([], [splice('n-0001', 'J1')], null, [])
    store.checkpoint()
    store.splices.value[0].name = '466'
    store.touch()
    expect(store.dirty.value).toBe(true)
    store.undo()
    expect(store.splices.value[0].name).toBe('J1')
  })

  it('存完用后端那份替换（它补了 id）', () => {
    const store = useWireTable()
    store.load([], [splice('', 'J1')], null, [])
    store.commit([], [splice('n-0007', 'J1')], stats, [])
    expect(store.splices.value[0].id).toBe('n-0007')
    expect(store.dirty.value).toBe(false)
  })

  it('删并接点能撤回来', () => {
    const store = useWireTable()
    store.load([], [splice('n-0001', '466')], null, [])
    store.removeSplice(0)
    expect(store.splices.value).toHaveLength(0)
    store.undo()
    expect(store.splices.value).toHaveLength(1)
  })

  it('只存并接点：并接点落地了，导线草稿的改动还得算脏', () => {
    const store = table()
    store.load([row('W0001')], [splice('', 'J1')], stats, [])
    // 导线页改了一格没存
    store.rows.value[0].remark = '双绞'
    store.touch()

    store.adoptSplices([splice('n-0007', 'J1')], stats, [])
    // 并接点换成后端那份
    expect(store.splices.value[0].id).toBe('n-0007')
    // 导线那半还没存，不能显示成「与磁盘一致」
    expect(store.dirty.value).toBe(true)
    // 导线草稿不能被顺手覆盖掉
    expect(store.rows.value[0].remark).toBe('双绞')

    // 导线也存掉之后才干净
    store.commit([row('W0001')], [splice('n-0007', 'J1')], stats, [])
    expect(store.dirty.value).toBe(false)
  })

  it('只存并接点：导线本来就干净时不留下假脏', () => {
    const store = table()
    store.load([row('W0001')], [splice('', 'J1')], stats, [])
    store.adoptSplices([splice('n-0007', 'J1')], stats, [])
    expect(store.dirty.value).toBe(false)
  })
})
