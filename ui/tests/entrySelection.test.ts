/**
 * 多选状态与点击语义（composable）。
 *
 * 一套界面两种点击：平时点一条是打开，多选模式下是勾选。这两条混起来就是
 * 「多选时点一下把条目换掉了」或者「退出多选之后再点还是勾选」。
 */
import { describe, expect, it } from 'vitest'
import { ref } from 'vue'

import type { Entry } from '../src/api/pages'
import { useEntrySelection } from '../src/composables/useEntrySelection'

function entry(id: string): Entry {
  return { id, 标题: id, 块: {}, 更新时间: '' }
}

function setup(active = 'a', suppressed = false) {
  const entries = ref<Entry[]>([entry('a'), entry('b'), entry('c')])
  const opened: string[] = []
  const selection = useEntrySelection({
    entries: () => entries.value,
    activeId: () => active,
    suppressed: () => suppressed,
    open: (id) => opened.push(id)
  })
  return { entries, opened, ...selection }
}

/** 只造出用得到的那一个字段：这几个用例不关心坐标和 target。 */
function click(shiftKey = false): MouseEvent {
  return { shiftKey } as MouseEvent
}

describe('useEntrySelection', () => {
  it('平时点一条 = 打开它，不勾选', () => {
    const s = setup()
    s.onEntryClick(entry('b'), click())
    expect(s.opened).toEqual(['b'])
    expect(s.selected.value.size).toBe(0)
  })

  it('刚拖完的那一下 click 被吞掉（否则拖拽会顺手打开条目）', () => {
    const s = setup('a', true)
    s.onEntryClick(entry('b'), click())
    expect(s.opened).toEqual([])
  })

  it('多选模式下点一条是勾选，不换当前条目', () => {
    const s = setup()
    s.toggleMulti()
    s.onEntryClick(entry('b'), click())
    s.onEntryClick(entry('b'), click())
    expect(s.opened).toEqual([])
    // 点两下 = 勾上又取消
    expect([...s.selected.value]).toEqual([])
  })

  it('Shift 连选：从当前条目拉到点的那条（含两端）', () => {
    const s = setup('a')
    s.toggleMulti()
    s.onEntryClick(entry('c'), click(true))
    expect([...s.selected.value].sort()).toEqual(['a', 'b', 'c'])
  })

  it('退出多选把勾选清掉（不然「删除所选」会在看不见勾时删东西）', () => {
    const s = setup()
    s.toggleMulti()
    s.toggleAll(true)
    expect(s.allOn.value).toBe(true)
    s.toggleMulti()
    expect(s.selected.value.size).toBe(0)
    expect(s.multiMode.value).toBe(false)
  })

  it('空列表不算全选', () => {
    const s = setup()
    s.entries.value = []
    expect(s.allOn.value).toBe(false)
  })

  it('删完收尾：一起退多选 + 清勾选', () => {
    const s = setup()
    s.toggleMulti()
    s.toggleAll(true)
    s.reset()
    expect(s.multiMode.value).toBe(false)
    expect(s.selected.value.size).toBe(0)
  })
})
