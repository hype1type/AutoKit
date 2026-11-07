/**
 * 表格行拖动排序（`ui/src/composables/useRowDrag.ts`）。
 *
 * 这套逻辑以前只活在 `TemplateView.vue` 里，且因为「HTML5 拖放在 WebView2 里
 * 从 `<tr>` 起拖触发不了 dragstart」而反复返工过，所以行为要钉住：
 *  - 松手落在哪一行，就把起始行挪到哪一行；
 *  - 落在自己身上 / 落在表格外，什么都不做；
 *  - 锁定模板时连拖动态都不进（不然把手会变色骗人）。
 */
import { mount } from '@vue/test-utils'
import { defineComponent } from 'vue'
import { afterEach, describe, expect, it, vi } from 'vitest'

import { useRowDrag } from '../src/composables/useRowDrag'

const ROWS = 4

/** 造一张 `ROWS` 行的表，每行带一个 `.grip`（拖动把手）。 */
function buildTable() {
  const rows = Array.from(
    { length: ROWS },
    (_item, index) => `<tr><td><span class="grip" id="g${index}">⠿</span></td></tr>`
  ).join('')
  document.body.innerHTML = `<table><tbody>${rows}</tbody></table>`
}

/** jsdom 没有 PointerEvent，用 MouseEvent 顶上（事件名与坐标够用了）。 */
function pointerEvent(type: string, x = 0, y = 0): PointerEvent {
  return new MouseEvent(type, { clientX: x, clientY: y, bubbles: true, cancelable: true }) as unknown as PointerEvent
}

/** 让 `elementFromPoint` 指向第 `row` 行的把手。 */
function aimAt(row: number) {
  document.elementFromPoint = () => document.getElementById(`g${row}`)
}

function setup(options: { canDrag?: () => boolean } = {}) {
  const onDrop = vi.fn()
  // 把 composable 的返回值直接抓出来（`wrapper.vm` 上的是解包后的快照，读不到拖动中的状态）
  let api: ReturnType<typeof useRowDrag> | null = null
  const Comp = defineComponent({
    setup() {
      api = useRowDrag({ onDrop, canDrag: options.canDrag })
      return () => null
    }
  })
  const wrapper = mount(Comp)
  const state = api as unknown as ReturnType<typeof useRowDrag>
  return {
    wrapper,
    onDrop,
    begin: state.begin,
    rowClassOf: state.rowClassOf,
    /** 拖动状态（ref 要现取，每次都是替换成新对象）。 */
    drag: () => state.drag.value
  }
}

afterEach(() => {
  document.body.innerHTML = ''
  vi.restoreAllMocks()
})

describe('松手落位', () => {
  it('把起始行挪到松手时的那一行', () => {
    buildTable()
    const { begin, onDrop } = setup()

    aimAt(0)
    begin(0, pointerEvent('pointerdown'))

    aimAt(2)
    window.dispatchEvent(pointerEvent('pointermove'))
    window.dispatchEvent(pointerEvent('pointerup'))

    expect(onDrop).toHaveBeenCalledWith(0, 2)
  })

  it('落在自己身上什么都不做（不然会白校验一遍）', () => {
    buildTable()
    const { begin, onDrop } = setup()

    aimAt(1)
    begin(1, pointerEvent('pointerdown'))
    window.dispatchEvent(pointerEvent('pointerup'))

    expect(onDrop).not.toHaveBeenCalled()
  })

  it('落在表格外面什么都不做', () => {
    buildTable()
    const { begin, onDrop } = setup()

    begin(0, pointerEvent('pointerdown'))
    document.elementFromPoint = () => null
    window.dispatchEvent(pointerEvent('pointerup'))

    expect(onDrop).not.toHaveBeenCalled()
  })

  it('松手后清空拖动态，并摘掉 window 上的监听', () => {
    buildTable()
    const { begin, drag, onDrop } = setup()

    begin(0, pointerEvent('pointerdown'))
    expect(drag()).toEqual({ from: 0, over: 0 })

    aimAt(3)
    window.dispatchEvent(pointerEvent('pointerup'))
    expect(drag()).toEqual({ from: -1, over: -1 })

    // 再甩一次 move 不应该有任何反应（监听已摘）
    window.dispatchEvent(pointerEvent('pointermove'))
    expect(onDrop).toHaveBeenCalledTimes(1)
  })
})

describe('锁定模板', () => {
  it('不能拖时连拖动态都不进', () => {
    buildTable()
    const { begin, drag } = setup({ canDrag: () => false })

    begin(0, pointerEvent('pointerdown'))

    expect(drag()).toEqual({ from: -1, over: -1 })
  })
})

describe('高亮', () => {
  it('落点行标 drag-over，正在拖的行标 drag-self', () => {
    buildTable()
    const { begin, drag, rowClassOf } = setup()

    begin(0, pointerEvent('pointerdown'))
    aimAt(2)
    window.dispatchEvent(pointerEvent('pointermove'))

    expect(rowClassOf({ rowIndex: 2 })).toBe('drag-over')
    expect(rowClassOf({ rowIndex: 0 })).toBe('drag-self')
    expect(rowClassOf({ rowIndex: 1 })).toBe('')
    expect(drag().over).toBe(2)
  })

  it('没在拖时不高亮', () => {
    buildTable()
    const { rowClassOf } = setup()
    expect(rowClassOf({ rowIndex: 0 })).toBe('')
  })
})
