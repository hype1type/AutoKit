import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'

import { useEntryDrag } from '../src/composables/useEntryDrag'

/**
 * 这些用例钉的是「拖动到底落到哪儿」的判定：
 *
 * - 阈值（按一下不算拖）
 * - 组标题优先于条目行
 * - `null`（没压到组）与 `''`（压在「未分组」标题上）必须分得开
 * - 落在别的组的条目上要**先归组再排序**，否则条目会从眼睛里消失
 * - 拖完那一下 click 要吞掉，否则会顺手打开条目
 */

const fromPoint = vi.fn()

beforeEach(() => {
  // jsdom 没有 elementFromPoint（那是布局相关的），这里直接按坐标「指定」命中元素
  ;(document as unknown as { elementFromPoint: unknown }).elementFromPoint = fromPoint
  document.body.innerHTML = ''
})

afterEach(() => {
  fromPoint.mockReset()
  vi.useRealTimers()
})

/** 造一个条目行，`getBoundingClientRect` 给固定值（jsdom 不做布局，全是 0）。 */
function row(id: string, top = 0, height = 40) {
  const el = document.createElement('div')
  el.className = 'entry'
  el.dataset.id = id
  el.getBoundingClientRect = () =>
    ({ top, height, bottom: top + height, left: 0, right: 100, width: 100, x: 0, y: top }) as DOMRect
  document.body.appendChild(el)
  return el
}

/** 造一个组标题，`data-group` 就是组名（空串 = 「未分组」）。 */
function head(group: string) {
  const el = document.createElement('div')
  el.className = 'group-head'
  el.dataset.group = group
  document.body.appendChild(el)
  return el
}

function setup(groups: Record<string, string> = {}, options: { disabled?: () => boolean } = {}) {
  const onMoveToGroup = vi.fn(() => {})
  const onReorder = vi.fn(() => {})
  const drag = useEntryDrag<{ id: string }>({
    disabled: options.disabled,
    groupOf: (id) => groups[id] ?? '',
    onMoveToGroup,
    onReorder
  })
  const press = (id: string, target: Element, x = 0, y = 0) =>
    drag.startDrag(
      { id },
      { button: 0, target, clientX: x, clientY: y } as unknown as PointerEvent
    )
  const move = (x: number, y: number) =>
    window.dispatchEvent(new MouseEvent('pointermove', { clientX: x, clientY: y }))
  const release = () => window.dispatchEvent(new MouseEvent('pointerup'))
  return { drag, press, move, release, onMoveToGroup, onReorder }
}

describe('useEntryDrag', () => {
  it('只是按一下（没超过阈值）不算拖动，松手也什么都不做', async () => {
    const b = row('b', 0)
    const { drag, press, move, release, onReorder, onMoveToGroup } = setup()

    press('a', b)
    move(2, 2)
    expect(drag.dragId.value).toBe('')
    release()

    await Promise.resolve()
    expect(onReorder).not.toHaveBeenCalled()
    expect(onMoveToGroup).not.toHaveBeenCalled()
  })

  it('移动超过 5px 才算开始拖', () => {
    const b = row('b', 0)
    const { drag, press, move } = setup()

    press('a', b)
    move(0, 4)
    expect(drag.dragId.value).toBe('')
    move(0, 8)
    expect(drag.dragId.value).toBe('a')
  })

  it('压到别的条目下半截 = 排到它后面', async () => {
    const b = row('b', 100, 40)
    const { press, move, release, onReorder } = setup()
    fromPoint.mockReturnValue(b)

    press('a', b)
    move(10, 200) // 超过 b 的中线（100 + 20）
    release()

    await vi.waitFor(() => expect(onReorder).toHaveBeenCalledWith('a', 'b', true))
  })

  it('压到上半截 = 排在它前面', async () => {
    const b = row('b', 100, 40)
    const { press, move, release, onReorder } = setup()
    fromPoint.mockReturnValue(b)

    press('a', b)
    move(10, 105)
    release()

    await vi.waitFor(() => expect(onReorder).toHaveBeenCalledWith('a', 'b', false))
  })

  it('压到自己身上不产生落点（松手什么都不发生）', async () => {
    const a = row('a', 0)
    const { drag, press, move, release, onReorder } = setup()
    fromPoint.mockReturnValue(a)

    press('a', a)
    move(10, 100)
    expect(drag.dragOverId.value).toBe('')
    release()

    await Promise.resolve()
    expect(onReorder).not.toHaveBeenCalled()
  })

  it('压到组标题 = 整条归组，不再算排序', async () => {
    const g = head('车身')
    const a = row('a', 0)
    const { drag, press, move, release, onMoveToGroup, onReorder } = setup()
    // 从条目行上按下（组标题上按是不许拖的），但指针移到了组标题上
    fromPoint.mockReturnValue(g)

    press('a', a, 0, 0)
    move(10, 10)
    expect(drag.dragOverGroup.value).toBe('车身')
    release()

    await vi.waitFor(() => expect(onMoveToGroup).toHaveBeenCalledWith({ id: 'a' }, '车身'))
    expect(onReorder).not.toHaveBeenCalled()
  })

  it('压在「未分组」标题上是归到空串那一组，不是「没落点」', async () => {
    const none = head('')
    const a = row('a', 0)
    const { drag, press, move, release, onMoveToGroup } = setup()
    fromPoint.mockReturnValue(none)

    press('a', a)
    move(10, 12)
    // 关键：空串不是 null
    expect(drag.dragOverGroup.value).toBe('')
    release()

    await vi.waitFor(() => expect(onMoveToGroup).toHaveBeenCalledWith({ id: 'a' }, ''))
  })

  it('落在别的组的条目上：先归组再排序', async () => {
    const b = row('b', 0)
    const { press, move, release, onMoveToGroup, onReorder } = setup({ b: '车身' })
    fromPoint.mockReturnValue(b)

    press('a', b) // a 在「未分组」
    move(10, 35)
    release()

    await vi.waitFor(() => expect(onReorder).toHaveBeenCalledWith('a', 'b', true))
    expect(onMoveToGroup).toHaveBeenCalledWith({ id: 'a' }, '车身')
    // 顺序不能反：先归组，再算位置
    expect(onMoveToGroup.mock.invocationCallOrder[0]).toBeLessThan(
      onReorder.mock.invocationCallOrder[0]
    )
  })

  it('同一个组里拖动不重复归组', async () => {
    const b = row('b', 0)
    const { press, move, release, onMoveToGroup, onReorder } = setup({ a: '车身', b: '车身' })
    fromPoint.mockReturnValue(b)

    press('a', b)
    move(10, 35)
    release()

    await vi.waitFor(() => expect(onReorder).toHaveBeenCalled())
    expect(onMoveToGroup).not.toHaveBeenCalled()
  })

  it('多选模式下按不动', () => {
    const b = row('b', 0)
    const { drag, press, move } = setup({}, { disabled: () => true })

    press('a', b)
    move(10, 40)
    expect(drag.dragId.value).toBe('')
  })

  it('按在复选框 / 选择框 / 组标题自己不启动拖动', () => {
    const { drag, press, move } = setup()
    for (const cls of ['pick', 'el-checkbox', 'group-head']) {
      const el = document.createElement('div')
      el.className = cls
      document.body.appendChild(el)
      press('a', el)
      move(10, 40)
      expect(drag.dragId.value).toBe('')
      window.dispatchEvent(new MouseEvent('pointerup'))
    }
  })

  it('拖完那一下 click 被吞掉，120ms 后恢复', async () => {
    vi.useFakeTimers()
    const b = row('b', 0)
    const { drag, press, move, release } = setup()
    fromPoint.mockReturnValue(b)

    press('a', b)
    move(10, 40)
    release()
    // flush 掉 async 的 drop
    await vi.runAllTimersAsync()

    expect(drag.clickSuppressed()).toBe(false)
  })

  it('拖动过程中 clickSuppressed 为真（松手瞬间不会打开条目）', async () => {
    const b = row('b', 0)
    const { drag, press, move, release } = setup()
    fromPoint.mockReturnValue(b)

    press('a', b)
    move(10, 40)
    release()
    // release 之后同步就已经标记上了，setTimeout 只是延后清掉
    expect(drag.clickSuppressed()).toBe(true)
    await new Promise((resolve) => setTimeout(resolve, 150))
    expect(drag.clickSuppressed()).toBe(false)
  })

  it('松手后拖动状态无条件清空', async () => {
    const b = row('b', 0)
    const { drag, press, move, release } = setup()
    fromPoint.mockReturnValue(b)

    press('a', b)
    move(10, 40)
    expect(drag.dragId.value).toBe('a')
    release()

    await vi.waitFor(() => expect(drag.dragId.value).toBe(''))
    expect(drag.dragOverId.value).toBe('')
    expect(drag.dragOverGroup.value).toBeNull()
  })
})
